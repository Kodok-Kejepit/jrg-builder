// src/llvm/debug.rs — `-g`: info debug (DWARF) dari IR yang sudah jadi. Codegen cuma menempelkan komentar IR
// (`; jrg-fn` di kepala fungsi, ` ;@lo:berkas` di ujung instruksi); di sini komentar itu jadi metadata.
// Tanpa `isi_debug` IR-nya tetap sah, dan tanpa `-g` tidak satu komentar pun ditulis.

use std::collections::HashMap;
use std::fmt::Write;

use crate::diag::SourceMap;
use crate::lexer::{BytePos, Span};

const KEPALA: &str = "; jrg-fn ";
const TANDA: &str = " ;@";
/// Nomor metadata pertama: jauh di atas nomor yang dipakai codegen (`!prof`).
const AWAL: usize = 1_000_000;

/// Komentar kepala fungsi: nama yang ditulis pemakai dan tempat deklarasinya. `None` = buatan kompilator.
pub(crate) fn kepala(nama: &str, tempat: Option<(u32, u32)>) -> String {
    let (lo, berkas) = tempat.unwrap_or((u32::MAX, 0));
    format!("{}{} {} {}\n", KEPALA, lo, berkas, nama.replace(['\n', '\r'], " "))
}

pub(crate) fn tanda(lo: u32, berkas: u32) -> String { format!("{}{}:{}", TANDA, lo, berkas) }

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

    fn lokasi(&mut self, baris: usize, kolom: usize, fungsi: usize) -> usize {
        if let Some(n) = self.lokasi.get(&(baris, kolom, fungsi)) { return *n; }
        // LLVM menyimpan kolom 16 bit; yang lebih besar ditulis nol (tidak diketahui), bukan dipotong.
        let k = if kolom > u16::MAX as usize { 0 } else { kolom };
        let n = self.baru(&format!("!DILocation(line: {}, column: {}, scope: !{})", baris, k, fungsi));
        self.lokasi.insert((baris, kolom, fungsi), n);
        n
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

pub fn isi_debug(ir: String, map: &mut SourceMap, optimasi: bool) -> String {
    if !ir.contains(KEPALA) { return ir; }
    let mut i = Info { map, nomor: AWAL, simpul: String::new(), berkas: HashMap::new(), tempat: HashMap::new(), lokasi: HashMap::new() };
    let utama = i.berkas(0);
    let cu = i.baru(&format!("distinct !DICompileUnit(language: DW_LANG_C11, file: !{}, producer: \"jrgc {}\", \
        isOptimized: {}, runtimeVersion: 0, emissionKind: FullDebug)", utama, env!("CARGO_PKG_VERSION"), optimasi));
    let jenis = i.baru("!DISubroutineType(types: !{null})");
    let mut out = String::with_capacity(ir.len() + ir.len() / 4);
    let mut baris = ir.split_inclusive('\n').peekable();
    // Fungsi yang sedang dibaca: nomor subprogramnya dan lokasi bakunya.
    let mut kini: Option<(usize, usize)> = None;
    while let Some(b) = baris.next() {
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
                let f = i.berkas(id);
                let l = t.map_or(0, |t| t.0);
                let sp = i.baru(&format!("distinct !DISubprogram(name: {}, linkageName: {}, scope: !{f}, file: !{f}, line: {l}, \
                    type: !{jenis}, scopeLine: {l}, {}spFlags: DISPFlagLocalToUnit | DISPFlagDefinition{}, unit: !{cu})",
                    kutip(nama), kutip(simbol(b)), if t.is_none() { "flags: DIFlagArtificial, " } else { "" },
                    if optimasi { " | DISPFlagOptimized" } else { "" }));
                let baku = i.lokasi(l, 0, sp);
                kini = Some((sp, baku));
                let _ = writeln!(out, "{} !dbg !{} {{", b.trim_end().trim_end_matches('{').trim_end(), sp);
                continue;
            }
        } else if b.starts_with('}') {
            kini = None;
        }
        let Some((sp, baku)) = kini else { out.push_str(b); continue };
        let (isi, tempat) = pisah(b.trim_end_matches('\n'));
        let lok = tempat.and_then(|(lo, id)| i.di(lo, id)).map(|(l, k)| i.lokasi(l, k, sp));
        out.push_str(isi);
        // Panggilan tanpa posisi tetap wajib berlokasi: pemeriksa LLVM menuntutnya untuk callee yang bisa disisipkan.
        match lok {
            Some(n) => { let _ = write!(out, ", !dbg !{}", n); }
            None if isi.contains("call ") => { let _ = write!(out, ", !dbg !{}", baku); }
            None => {}
        }
        out.push('\n');
    }
    let dwarf = i.baru("!{i32 7, !\"Dwarf Version\", i32 5}");
    let versi = i.baru("!{i32 2, !\"Debug Info Version\", i32 3}");
    let _ = write!(out, "\n!llvm.dbg.cu = !{{!{cu}}}\n!llvm.module.flags = !{{!{dwarf}, !{versi}}}\n{}", i.simpul);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tanda_dipisah_cuma_kalau_utuh() {
        assert_eq!(pisah("  ret void ;@12:3"), ("  ret void", Some((12, 3))));
        assert_eq!(pisah("  ret void"), ("  ret void", None));
        assert_eq!(pisah("  x ;@a:b"), ("  x ;@a:b", None));
        assert_eq!(simbol("define internal i64 @\"m1$a b\"(i64 %x) {"), "m1$a b");
        assert_eq!(kutip("a\"é"), "\"a\\22\\C3\\A9\"");
    }
}
