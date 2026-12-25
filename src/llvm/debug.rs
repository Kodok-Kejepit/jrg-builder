// src/llvm/debug.rs — `-g`: info debug (DWARF) dari IR yang sudah jadi. Codegen cuma menempelkan komentar IR
// (`; jrg-fn` di kepala fungsi, ` ;@lo:berkas` di ujung instruksi); di sini komentar itu jadi metadata.
// Tanpa `isi_debug` IR-nya tetap sah, dan tanpa `-g` tidak satu komentar pun ditulis.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

use crate::diag::SourceMap;
use crate::lexer::{BytePos, Span};

use super::debug_jenis::KEPALA_JENIS;

const KEPALA: &str = "; jrg-fn ";
const TANDA: &str = " ;@";
/// Variabel: di ujung baris yang melahirkan tempatnya, atau baris sendiri di kepala untuk yang tempatnya register masuk.
const VAR: &str = " ;$";
const KEPALA_VAR: &str = "; jrg-var ";
/// Rentang sumber sebuah blok: nama yang lahir di dalamnya tidak terlihat di luarnya.
const KEPALA_BLOK: &str = "; jrg-blok ";
/// Slot buatan `isi_debug` yang memegang alamat kotak heap sebuah variabel.
const SLOT: &str = "%jrg.dbg.";
/// Nomor metadata pertama: jauh di atas nomor yang dipakai codegen (`!prof`).
const AWAL: usize = 1_000_000;

/// Komentar kepala fungsi: nama yang ditulis pemakai, berkasnya, dan awal deklarasinya. `None` = buatan kompilator atau lapis.
pub(crate) fn kepala(nama: &str, berkas: u32, lo: Option<u32>) -> String {
    format!("{}{} {} {}\n", KEPALA, lo.unwrap_or(u32::MAX), berkas, nama.replace(['\n', '\r'], " "))
}

pub(crate) fn tanda(lo: u32, berkas: u32) -> String { format!("{}{}:{}", TANDA, lo, berkas) }

/// Satu variabel JRG: nama yang ditulis, nomor jenisnya, tempat deklarasinya, dan nomor parameternya (0 = bukan parameter).
pub(crate) struct Var<'a> { pub nama: &'a str, pub jenis: usize, pub tempat: Option<(u32, u32)>, pub arg: usize }

pub(crate) fn var(v: &Var) -> String {
    let (lo, berkas) = v.tempat.unwrap_or((u32::MAX, 0));
    format!("{}{}\t{}\t{}\t{}\t{}", VAR, lo, berkas, v.arg, v.jenis, crate::ruang_tipe::bersih(v.nama))
}

pub(crate) fn var_kepala(reg: &str, v: &Var) -> String { format!("{}{}{}\n", KEPALA_VAR, reg, var(v)) }

pub(crate) fn blok(berkas: u32, lo: u32, hi: u32) -> String { format!("{}{} {} {}\n", KEPALA_BLOK, berkas, lo, hi) }

/// Blok sebuah berkas, urut awalnya (yang luar dulu), masing-masing dengan induknya. Yang bersilangan dibuang.
fn susun_blok(mut isi: Vec<(u32, u32)>) -> Vec<(u32, u32, Option<usize>)> {
    isi.sort_by_key(|(lo, hi)| (*lo, std::cmp::Reverse(*hi)));
    isi.dedup();
    let mut h: Vec<(u32, u32, Option<usize>)> = Vec::new();
    for (lo, hi) in isi {
        let induk = terdalam(&h, h.len(), lo);
        if induk.is_none_or(|i| hi <= h[i].1) { h.push((lo, hi, induk)); }
    }
    h
}

/// Blok terdalam di antara `n` pertama yang memuat posisi `lo`.
fn terdalam(blok: &[(u32, u32, Option<usize>)], n: usize, lo: u32) -> Option<usize> {
    let mut i = n.checked_sub(1);
    while let Some(k) = i {
        if lo < blok[k].1 { return Some(k); }
        i = blok[k].2;
    }
    None
}

/// Pisahkan penanda variabel dari ujung sebuah baris (sesudah tanda posisinya dibuang).
fn pisah_var(baris: &str) -> (&str, Option<&str>) {
    match baris.rfind(VAR) { Some(i) if baris[i..].matches('\t').count() == 4 => (&baris[..i], Some(&baris[i + VAR.len()..])), _ => (baris, None) }
}

/// Pisahkan tanda posisi dari ujung sebuah baris instruksi.
fn pisah(baris: &str) -> (&str, Option<(u32, u32)>) {
    let Some(i) = baris.rfind(TANDA) else { return (baris, None) };
    let Some((a, b)) = baris[i + TANDA.len()..].split_once(':') else { return (baris, None) };
    match (a.parse(), b.parse()) { (Ok(a), Ok(b)) => (&baris[..i], Some((a, b))), _ => (baris, None) }
}

struct Info<'a> {
    map: &'a mut SourceMap,
    nomor: usize,
    simpul: String,
    berkas: HashMap<u32, usize>,
    tempat: HashMap<(u32, u32), Option<(usize, usize)>>,
    lokasi: HashMap<(usize, usize, usize), usize>,
    /// Tabel jenis dari codegen (`debug_jenis::tabel`), dan simpul yang sudah dibuat.
    tabel: Vec<&'a str>,
    jenis: HashMap<usize, usize>,
    /// Blok tiap berkas (`susun_blok`), dan simpul (fungsi, berkas, blok) yang sudah dibuat.
    blok: HashMap<u32, Vec<(u32, u32, Option<usize>)>>,
    cakupan: HashMap<(usize, u32, usize), usize>,
    /// Fungsi yang sedang dibaca: subprogramnya, berkasnya, awalnya di sumber (`None` = buatan kompilator).
    fungsi: (usize, u32, Option<u32>),
}

impl Info<'_> {
    fn baru(&mut self, isi: &str) -> usize {
        self.nomor += 1;
        let _ = writeln!(self.simpul, "!{} = {}", self.nomor, isi);
        self.nomor
    }

    fn di(&mut self, lo: u32, berkas: u32) -> Option<(usize, usize)> {
        if let Some(t) = self.tempat.get(&(lo, berkas)) { return *t; }
        self.map.ensure_module(berkas);
        let t = self.map.baris_kolom(Span::new(BytePos(lo), BytePos(lo), berkas));
        self.tempat.insert((lo, berkas), t);
        t
    }

    fn berkas(&mut self, id: u32) -> usize {
        if let Some(n) = self.berkas.get(&id) { return *n; }
        self.map.ensure_module(id);
        let nama = self.map.nama_berkas(id).unwrap_or("<jrg>").to_string();
        // Modul tertanam (`<std>/..`) tidak ada di disk; namanya dibiarkan apa adanya.
        let utuh = std::fs::canonicalize(&nama).ok();
        let (dir, n) = match &utuh {
            Some(p) => (p.parent().map(|d| d.display().to_string()).unwrap_or_default(),
                        p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()),
            None => (String::new(), nama),
        };
        let no = self.baru(&format!("!DIFile(filename: {}, directory: {})", kutip(&n), kutip(&dir)));
        self.berkas.insert(id, no);
        no
    }

    /// Cakupan posisi `lo` di fungsi yang sedang dibaca: blok terdalam yang DIBUKA di fungsi itu, atau fungsinya sendiri.
    fn cakupan(&mut self, lo: u32, berkas: u32) -> usize {
        let (sp, milik, Some(awal)) = self.fungsi else { return self.fungsi.0 };
        if berkas != milik || lo < awal { return sp; }
        let blok = self.blok.get(&berkas).map(Vec::as_slice).unwrap_or(&[]);
        let k = terdalam(blok, blok.partition_point(|b| b.0 <= lo), lo);
        self.simpul_blok(k, berkas, awal)
    }

    fn simpul_blok(&mut self, k: Option<usize>, berkas: u32, awal: u32) -> usize {
        let sp = self.fungsi.0;
        let Some(k) = k else { return sp };
        if let Some(n) = self.cakupan.get(&(sp, berkas, k)) { return *n; }
        let (lo, _, induk) = self.blok[&berkas][k];
        if lo <= awal { return sp; }
        let atas = self.simpul_blok(induk, berkas, awal);
        let (f, (l, c)) = (self.berkas(berkas), self.di(lo, berkas).unwrap_or((0, 0)));
        let c = if c > u16::MAX as usize { 0 } else { c };
        let n = self.baru(&format!("distinct !DILexicalBlock(scope: !{atas}, file: !{f}, line: {l}, column: {c})"));
        self.cakupan.insert((sp, berkas, k), n);
        n
    }

    fn lokasi(&mut self, baris: usize, kolom: usize, fungsi: usize) -> usize {
        if let Some(n) = self.lokasi.get(&(baris, kolom, fungsi)) { return *n; }
        // LLVM menyimpan kolom 16 bit; yang lebih besar ditulis nol (tidak diketahui), bukan dipotong.
        let k = if kolom > u16::MAX as usize { 0 } else { kolom };
        let n = self.baru(&format!("!DILocation(line: {}, column: {}, scope: !{})", baris, k, fungsi));
        self.lokasi.insert((baris, kolom, fungsi), n);
        n
    }

    /// Simpul metadata jenis nomor `n` di `tabel`. Nomornya dipesan sebelum isinya: tipe rekursif menunjuk dirinya.
    fn jenis(&mut self, n: usize) -> usize {
        if let Some(m) = self.jenis.get(&n) { return *m; }
        self.nomor += 1;
        let m = self.nomor;
        self.jenis.insert(n, m);
        let baris = self.tabel.get(n).copied().unwrap_or("x\t0\t?");
        let p: Vec<&str> = baris.split('\t').collect();
        let (gol, bit, nama) = (p[0], p[1], kutip(p[2]));
        let angka = |i: usize| p.get(i).and_then(|x| x.parse().ok()).unwrap_or(usize::MAX);
        let dasar = |kode: &str| format!("!DIBasicType(name: {nama}, size: {bit}, encoding: {kode})");
        let isi = match gol {
            "s" => dasar("DW_ATE_signed"),
            "u" => dasar("DW_ATE_unsigned"),
            "f" => dasar("DW_ATE_float"),
            "b" => dasar("DW_ATE_boolean"),
            // gdb mengenali huruf 32 bit dari NAMA `char32_t`; selain itu `'A'` tampil `'A\000\000\000'`.
            "c" => {
                let d = self.baru("!DIBasicType(name: \"char32_t\", size: 32, encoding: DW_ATE_UTF)");
                format!("!DIDerivedType(tag: DW_TAG_typedef, name: {nama}, baseType: !{d})")
            }
            "p" => format!("!DIDerivedType(tag: DW_TAG_pointer_type, baseType: !{}, size: {bit})", self.jenis(angka(3))),
            "a" | "v" => {
                let e = self.jenis(angka(3));
                format!("!DICompositeType(tag: DW_TAG_array_type, baseType: !{e}, size: {bit}{}, elements: !{{!DISubrange(count: {})}})",
                    if gol == "v" { ", flags: DIFlagVector" } else { "" }, angka(4))
            }
            "g" | "o" | "n" => {
                let mut isi = Vec::new();
                for b in &p[3..] {
                    let mut q = b.splitn(if gol == "n" { 2 } else { 3 }, ';');
                    let awal = q.next().unwrap_or("0");
                    let teks = if gol == "n" {
                        format!("!DIEnumerator(name: {}, value: {})", kutip(q.next().unwrap_or("")), awal)
                    } else {
                        let k: usize = q.next().and_then(|x| x.parse().ok()).unwrap_or(usize::MAX);
                        let bit = self.tabel.get(k).and_then(|l| l.split('\t').nth(1)).unwrap_or("0");
                        format!("!DIDerivedType(tag: DW_TAG_member, name: {}, baseType: !{}, size: {}, offset: {})",
                            kutip(q.next().unwrap_or("")), self.jenis(k), bit, awal)
                    };
                    isi.push(format!("!{}", self.baru(&teks)));
                }
                let tag = match gol { "g" => "structure", "o" => "union", _ => "enumeration" };
                format!("!DICompositeType(tag: DW_TAG_{tag}_type, name: {nama}, size: {bit}, elements: !{{{}}})", isi.join(", "))
            }
            _ => format!("!DICompositeType(tag: DW_TAG_structure_type, name: {nama}, flags: DIFlagFwdDecl)"),
        };
        let _ = writeln!(self.simpul, "!{} = {}", m, isi);
        m
    }

    /// Baris `llvm.dbg.declare` untuk variabel di `reg` (`dalam`: `reg` memegang ALAMATNYA); `v` isi penandanya.
    fn variabel(&mut self, reg: &str, dalam: bool, v: &str, (fungsi, baku, garis): (usize, usize, usize)) -> Option<String> {
        let p: Vec<&str> = v.splitn(5, '\t').collect();
        let [lo, berkas, arg, jenis, nama] = p[..] else { return None };
        let (lo, id): (u32, u32) = (lo.parse().ok()?, berkas.parse().ok()?);
        let t = if lo == u32::MAX { None } else { self.di(lo, id) };
        let f = self.berkas(id);
        let jenis = self.jenis(jenis.parse().ok()?);
        let ruang = if arg == "0" && t.is_some() { self.cakupan(lo, id) } else { fungsi };
        let arg = if arg == "0" { String::new() } else { format!("arg: {}, ", arg) };
        let n = self.baru(&format!("!DILocalVariable(name: {}, {}scope: !{}, file: !{}, line: {}, type: !{})",
            kutip(nama), arg, ruang, f, t.map_or(garis, |t| t.0), jenis));
        let lok = t.map_or(baku, |(l, k)| self.lokasi(l, k, ruang));
        Some(format!("  call void @llvm.dbg.declare(metadata ptr {}, metadata !{}, metadata !DIExpression({})), !dbg !{}\n",
            reg, n, if dalam { "DW_OP_deref" } else { "" }, lok))
    }
}

/// Teks metadata LLVM: yang bukan ASCII polos jadi `\XX`.
fn kutip(s: &str) -> String {
    let mut h = String::from("\"");
    for b in s.bytes() {
        if (0x20..0x7f).contains(&b) && b != b'"' && b != b'\\' { h.push(b as char) } else { let _ = write!(h, "\\{:02X}", b); }
    }
    h.push('"');
    h
}

/// Simbol sebuah baris `define … @nama(` tanpa kutipnya.
fn simbol(def: &str) -> &str {
    let Some(i) = def.find('@') else { return "" };
    let s = &def[i + 1..];
    match s.strip_prefix('"') { Some(q) => q.split('"').next().unwrap_or(""), None => s.split('(').next().unwrap_or("") }
}

/// Seksi catatan di biner `-g` untuk `jrgi biner`: `m<TAB>berkas`, lalu simbol tiap fungsinya. Tidak dimuat ke memori.
pub(crate) const SEKSI_CATATAN: &str = ".jrgi";

fn catatan(modul: &BTreeMap<u32, Vec<String>>, map: &mut SourceMap) -> String {
    let mut baris = |isi: String| {
        let mut h = String::from(".ascii \"");
        for b in isi.bytes() {
            if (0x20..0x7f).contains(&b) && b != b'"' && b != b'\\' { h.push(b as char) } else { let _ = write!(h, "\\{:03o}", b); }
        }
        format!("module asm {}\n", kutip(&(h + "\"")))
    };
    let mut out = format!("module asm {}\n", kutip(&format!(".section {},\"\",@progbits", SEKSI_CATATAN)));
    for (id, simbol) in modul {
        map.ensure_module(*id);
        out.push_str(&baris(format!("m\t{}\n", map.nama_berkas(*id).unwrap_or("<jrg>").replace('\n', " "))));
        for s in simbol { out.push_str(&baris(format!("{}\n", s))); }
    }
    out + "module asm \".text\"\n"
}

/// `elf`: catatan `jrgi` cuma ditulis di format yang bisa dibacanya.
pub fn isi_debug(ir: String, map: &mut SourceMap, optimasi: bool, elf: bool) -> String {
    if !ir.contains(KEPALA) { return ir; }
    let tabel = ir.lines().filter_map(|l| l.strip_prefix(KEPALA_JENIS)?.split_once('\t')).map(|(_, l)| l).collect();
    let mut blok: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
    for l in ir.lines().filter_map(|l| l.strip_prefix(KEPALA_BLOK)) {
        let a: Vec<u32> = l.split(' ').filter_map(|x| x.parse().ok()).collect();
        if let [berkas, lo, hi] = a[..] { blok.entry(berkas).or_default().push((lo, hi)); }
    }
    let mut i = Info { map, nomor: AWAL, simpul: String::new(), berkas: HashMap::new(), tempat: HashMap::new(), lokasi: HashMap::new(), tabel, jenis: HashMap::new(),
        blok: blok.into_iter().map(|(b, isi)| (b, susun_blok(isi))).collect(), cakupan: HashMap::new(), fungsi: (0, 0, None) };
    let utama = i.berkas(0);
    let cu = i.baru(&format!("distinct !DICompileUnit(language: DW_LANG_C11, file: !{}, producer: \"jrgc {}\", \
        isOptimized: {}, runtimeVersion: 0, emissionKind: FullDebug)", utama, env!("CARGO_PKG_VERSION"), optimasi));
    let jenis = i.baru("!DISubroutineType(types: !{null})");
    let mut out = String::with_capacity(ir.len() + ir.len() / 4);
    let mut baris = ir.split_inclusive('\n').peekable();
    // Fungsi yang sedang dibaca: nomor subprogramnya, lokasi bakunya, dan barisnya.
    let mut kini: Option<(usize, usize, usize)> = None;
    // Variabel di register masuk, ditulis sebelum instruksi pertama fungsinya.
    let mut tunggu = String::new();
    let mut modul: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    // Slot alamat kotak heap: disisipkan di awal blok `entry` saat fungsinya habis dibaca.
    let (mut awal, mut slot, mut n_slot) = (0, String::new(), 0usize);
    while let Some(b) = baris.next() {
        if b.starts_with(KEPALA_JENIS) || b.starts_with(KEPALA_BLOK) { continue; }
        if b.starts_with("define ") {
            kini = None;
            let kepala = baris.peek().and_then(|k| k.strip_prefix(KEPALA)).map(str::to_string);
            if let Some(k) = kepala {
                baris.next();
                let mut p = k.trim_end().splitn(3, ' ');
                let lo: u32 = p.next().and_then(|x| x.parse().ok()).unwrap_or(u32::MAX);
                let id: u32 = p.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                let nama = p.next().unwrap_or("");
                let t = if lo == u32::MAX { None } else { i.di(lo, id) };
                modul.entry(id).or_default().push(simbol(b).to_string());
                let f = i.berkas(if t.is_some() { id } else { 0 });
                let l = t.map_or(0, |t| t.0);
                let sp = i.baru(&format!("distinct !DISubprogram(name: {}, linkageName: {}, scope: !{f}, file: !{f}, line: {l}, \
                    type: !{jenis}, scopeLine: {l}, {}spFlags: DISPFlagLocalToUnit | DISPFlagDefinition{}, unit: !{cu})",
                    kutip(nama), kutip(simbol(b)), if t.is_none() { "flags: DIFlagArtificial, " } else { "" },
                    if optimasi { " | DISPFlagOptimized" } else { "" }));
                let baku = i.lokasi(l, 0, sp);
                kini = Some((sp, baku, l));
                i.fungsi = (sp, id, t.map(|_| lo));
                tunggu.clear();
                while let Some(v) = baris.peek().and_then(|k| k.strip_prefix(KEPALA_VAR)) {
                    if let (reg, Some(v)) = pisah_var(v.trim_end_matches('\n')) {
                        if let Some(d) = i.variabel(reg, false, v, (sp, baku, l)) { tunggu.push_str(&d); }
                    }
                    baris.next();
                }
                let _ = writeln!(out, "{} !dbg !{} {{", b.trim_end().trim_end_matches('{').trim_end(), sp);
                if let Some(l) = baris.next_if(|l| l.trim_end().ends_with(':')) { out.push_str(l); }
                awal = out.len();
                continue;
            }
        } else if b.starts_with('}') {
            kini = None;
            out.insert_str(awal.min(out.len()), &std::mem::take(&mut slot));
        }
        let Some((sp, baku, garis)) = kini else { out.push_str(b); continue };
        let (isi, tempat) = pisah(b.trim_end_matches('\n'));
        let lok = tempat.and_then(|(lo, id)| i.di(lo, id).map(|t| (t, i.cakupan(lo, id)))).map(|((l, k), c)| i.lokasi(l, k, c));
        let (isi, var) = pisah_var(isi);
        if isi.starts_with("  ") { out.push_str(&std::mem::take(&mut tunggu)); }
        out.push_str(isi);
        // Panggilan tanpa posisi tetap wajib berlokasi: pemeriksa LLVM menuntutnya untuk callee yang bisa disisipkan.
        match lok {
            Some(n) => { let _ = write!(out, ", !dbg !{}", n); }
            None if isi.contains("call ") => { let _ = write!(out, ", !dbg !{}", baku); }
            None => {}
        }
        out.push('\n');
        if let (Some(v), Some((reg, asal))) = (var, isi.trim_start().split_once(" = ")) {
            // Kotak heap: registernya hilang begitu pengalokasinya disisipkan clang, jadi alamatnya disimpan di slot.
            let kotak = !asal.starts_with("alloca ");
            let tempat = if kotak { n_slot += 1; format!("{}{}", SLOT, n_slot) } else { reg.to_string() };
            if let Some(d) = i.variabel(&tempat, kotak, v, (sp, baku, garis)) {
                if kotak {
                    let _ = write!(slot, "  {tempat} = alloca ptr, align 8\n  store ptr null, ptr {tempat}\n");
                    let _ = writeln!(out, "  store ptr {}, ptr {}", reg, tempat);
                }
                out.push_str(&d);
            }
        }
    }
    let dwarf = i.baru("!{i32 7, !\"Dwarf Version\", i32 5}");
    let versi = i.baru("!{i32 2, !\"Debug Info Version\", i32 3}");
    let _ = write!(out, "\n!llvm.dbg.cu = !{{!{cu}}}\ndeclare void @llvm.dbg.declare(metadata, metadata, metadata)\n!llvm.module.flags = !{{!{dwarf}, !{versi}}}\n{}", i.simpul);
    if elf { out.push_str(&catatan(&modul, i.map)); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blok_bersarang_menurut_rentangnya() {
        let b = susun_blok(vec![(50, 60), (10, 90), (20, 40), (30, 70), (20, 40), (25, 35)]);
        assert_eq!(b, vec![(10, 90, None), (20, 40, Some(0)), (25, 35, Some(1)), (50, 60, Some(0))]);
        let di = |lo: u32| terdalam(&b, b.partition_point(|x| x.0 <= lo), lo);
        assert_eq!([5, 10, 24, 25, 35, 40, 59, 60, 90].map(di), [None, Some(0), Some(1), Some(2), Some(1), Some(0), Some(3), Some(0), None]);
    }

    #[test]
    fn tanda_dipisah_cuma_kalau_utuh() {
        assert_eq!(pisah("  ret void ;@12:3"), ("  ret void", Some((12, 3))));
        assert_eq!(pisah("  ret void"), ("  ret void", None));
        assert_eq!(pisah("  x ;@a:b"), ("  x ;@a:b", None));
        assert_eq!(simbol("define internal i64 @\"m1$a b\"(i64 %x) {"), "m1$a b");
        let v = var(&Var { nama: "n", jenis: 3, tempat: Some((7, 0)), arg: 1 });
        let baris = format!("  %local.1 = alloca i64, align 8{}", v);
        assert_eq!(pisah_var(&baris), ("  %local.1 = alloca i64, align 8", Some("7\t0\t1\t3\tn")));
        assert_eq!(pisah_var("  ret void ;$x"), ("  ret void ;$x", None));
        assert_eq!(kutip("a\"é"), "\"a\\22\\C3\\A9\"");
    }
}
