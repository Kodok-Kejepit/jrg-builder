// src/llvm/tulis_modul.rs — "bisakah ekspresi ini menulis `var` modul?", untuk nilai milik
// `var` modul yang dibaca LEWAT penunjuk (penerima method, operan kiri). Konservatif: ragu = ya.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::parser::Expr;

use super::codegen::Codegen;

/// `var` modul yang ditulis.
pub(crate) type Tulisan = HashSet<String>;

/// Simpul semu di graf panggilan. `NILAI`: semua yang bisa dipanggil lewat NILAI (badan closure, `spawn`, `fn`
/// bersarang, fungsi yang disebut tanpa dipanggil). `TUNGGU`: yang berjalan selama program ini menunggu.
const NILAI: &str = "<nilai>";
const TUNGGU: &str = "<tunggu>";

/// Dipanggil tanpa disebut namanya: operator, tampilan, dan nilai default field.
const KAIT: &[&str] = &["add", "sub", "mul", "div", "rem", "pow", "bit_and", "bit_or", "bit_xor", "shl", "shr", "neg", "not",
    "bit_not", "eq", "cmp", "to_string", DEFAULT];
const DEFAULT: &str = "<default>";

/// Bawaan yang tidak memanggil fungsi pemakai dan tidak pernah menunggu; sisanya dianggap keduanya.
const BEBAS: &[&str] = &["len", "str", "int", "uint", "float", "rune", "typeof", "wok", "wok_", "eprint", "abs", "min", "max",
    "range", "assert", "assert_eq", "panik", "exit", "Some", "Ok", "Err", "unwrap", "unwrap_or", "is_some", "is_none", "is_ok",
    "is_err", "ok_value", "err_value", "expect"];

/// Nama yang disebut sebuah teks AST, dan `var` modul yang ditulisnya secara langsung.
struct Jejak { sebut: HashSet<String>, tulis: Tulisan }

fn ambil(dari: &str, awalan: &str) -> Vec<String> {
    dari.match_indices(awalan).filter_map(|(i, _)| {
        let sisa = &dari[i + awalan.len()..];
        sisa.find('"').map(|t| sisa[..t].to_string())
    }).collect()
}

fn segmen(sisa: &str) -> Vec<&str> {
    let akhir = sisa.find(']').unwrap_or(sisa.len());
    sisa[..akhir].split('"').skip(1).step_by(2).filter(|s| !s.is_empty()).collect()
}

/// Bawaan `arr::`/`str::`/`math::`/`dict::` yang bukan fungsi tingkat tinggi.
fn bawaan_murni(ns: &str, n: &str) -> bool {
    matches!(ns, "arr" | "str" | "math" | "dict") && !crate::vm::Vm::NAMA_HOF.contains(&n)
        && crate::vm::ada_builtin(&format!("{}::{}", ns, n))
}

/// Dibaca dari bentuk `Debug` AST, seperti `berkonkurensi` di `llvm::generate_ir`: murah, dan
/// kesalahannya cuma ke satu arah — nama yang tersebut lebih banyak berarti salinan lebih banyak.
fn jejak(teks: &str, var_modul: &HashSet<String>, fungsi: &HashSet<String>) -> Jejak {
    let mut sebut: HashSet<String> = ambil(teks, "Ident(\"").into_iter().collect();
    sebut.extend(KAIT.iter().map(|s| s.to_string()));
    // Closure, HOF, dan titik tunggu: yang jalan di sana tidak disebut namanya di sini.
    let mut lepas = ["Recv { ", "Send { ", "Await { ", "Select(SelectStmt", "Pipe { "].iter().any(|k| teks.contains(k));
    for m in ambil(teks, "method: \"") {
        lepas |= !BEBAS.contains(&m.as_str()) && !["arr", "str", "math", "dict"].iter().any(|ns| bawaan_murni(ns, &m))
            && !(fungsi.contains(&m) && !crate::vm::Vm::NAMA_HOF.contains(&m.as_str()));
        sebut.insert(m);
    }
    for (i, _) in teks.match_indices("PathExpr { segments: [") {
        let seg = segmen(&teks[i + "PathExpr { segments: ".len()..]);
        // Segmen TERAKHIR `["a", "f"]` adalah nama fungsinya.
        let Some(n) = seg.last() else { continue };
        lepas |= match seg[..] {
            [n] => !BEBAS.contains(&n) && !fungsi.contains(n),
            [ns, n] => !bawaan_murni(ns, n) && crate::vm::ada_builtin(&format!("{}::{}", ns, n)),
            _ => false,
        };
        sebut.insert(n.to_string());
    }
    let mut tulis = Tulisan::new();
    for (i, _) in teks.match_indices("Assign(AssignStmt { targets: [") {
        let sisa = &teks[i..];
        let akhir = sisa.find("], op: ").unwrap_or(sisa.len());
        tulis.extend(ambil(&sisa[..akhir], "Ident(\"").into_iter().filter(|n| var_modul.contains(n)));
    }
    // Pemanggilan atas sesuatu yang bukan nama fungsi (closure di variabel, field, hasil pemanggilan).
    lepas |= teks.match_indices("Call { func: ").any(|(i, _)| {
        let sisa = &teks[i + "Call { func: ".len()..];
        if let Some(n) = sisa.strip_prefix("Ident(\"") {
            let n = &n[..n.find('"').unwrap_or(0)];
            !fungsi.contains(n) && !BEBAS.contains(&n)
        } else { !sisa.starts_with("PathExpr") }
    });
    if lepas { sebut.extend([NILAI.to_string(), TUNGGU.to_string()]); }
    Jejak { sebut, tulis }
}

/// Potongan `teks` dari `{` pertama sesudah `awal` sampai pasangannya; teks dan karakter dilewati.
fn kurawal(teks: &str, awal: usize) -> &str {
    let b = teks.as_bytes();
    let (mut i, mut dalam, mut mulai) = (awal, 0usize, awal);
    while i < b.len() {
        match b[i] {
            b'{' => { if dalam == 0 { mulai = i; } dalam += 1; }
            b'}' => { dalam = dalam.saturating_sub(1); if dalam == 0 { return &teks[mulai..=i]; } }
            q @ (b'"' | b'\'') => {
                i += 1;
                while i < b.len() && b[i] != q { i += if b[i] == b'\\' { 2 } else { 1 }; }
            }
            _ => {}
        }
        i += 1;
    }
    &teks[mulai..]
}

/// Yang bisa dipanggil lewat nilai menurut `teks`: badan-badannya, dan nama fungsi yang disebut tanpa dipanggil.
fn nilai_fungsi(teks: &str, fungsi: &HashSet<String>) -> (Vec<String>, HashSet<String>) {
    let mut badan = Vec::new();
    for k in ["Closure { params", "Spawn(SpawnStmt", "Fn(FnDecl"] {
        badan.extend(teks.match_indices(k).map(|(i, _)| kurawal(teks, i).to_string()));
    }
    let mut nama = HashSet::new();
    for awalan in ["Ident(\"", "PathExpr { segments: ["] {
        for (i, _) in teks.match_indices(awalan) {
            if teks[..i].ends_with("Call { func: ") { continue; }
            let sisa = &teks[i + awalan.len() - 1..];
            let n = if awalan.starts_with('I') { sisa[1..].split('"').next() } else { segmen(sisa).last().copied() };
            if let Some(n) = n.filter(|n| fungsi.contains(*n)) { nama.insert(n.to_string()); }
        }
    }
    (badan, nama)
}

impl Codegen {
    /// Fungsi dan method milik program -> `var` modul yang bisa ditulisnya, juga lewat panggilan berikutnya. Dihitung
    /// sekali per program.
    fn penulis_modul(&mut self) -> Rc<HashMap<String, Tulisan>> {
        if let Some(p) = &self.penulis_modul { return p.clone(); }
        let var_modul: HashSet<String> = self.tables.vars.iter()
            .map(|v| super::modul::tampil(&v.name).to_string()).collect();
        let mut badan: HashMap<String, Vec<String>> = HashMap::new();
        for (k, d) in &self.tables.functions {
            badan.entry(super::modul::tampil(k).to_string()).or_default().push(format!("{:?} {:?}", d.body, d.params));
        }
        for ms in self.tables.impls.values() {
            for (n, d) in ms { badan.entry(n.clone()).or_default().push(format!("{:?} {:?}", d.body, d.params)); }
        }
        let fungsi: HashSet<String> = badan.keys().cloned().collect();
        let mut panggil: HashMap<String, HashSet<String>> = HashMap::new();
        let mut penulis: HashMap<String, Tulisan> = HashMap::new();
        let awal: Vec<String> = self.tables.vars.iter().map(|v| format!("{:?}", v))
            .chain(self.tables.consts.values().map(|c| format!("{:?}", c))).collect();
        let default: Vec<String> = self.tables.structs.values().map(|d| format!("{:?}", d)).collect();
        let (mut tertitip, mut disebut) = (Vec::new(), HashSet::new());
        for t in badan.values().flatten().chain(&awal).chain(&default) {
            let (b, n) = nilai_fungsi(t, &fungsi);
            tertitip.extend(b);
            disebut.extend(n);
        }
        // Selama menunggu, korutin lain (juga `main`) berjalan: apa saja bisa ditulisnya.
        if self.berkonkurensi || badan.values().flatten().any(|t| t.contains("\"serve\"")) {
            panggil.insert(TUNGGU.to_string(), fungsi.iter().cloned().chain([NILAI.to_string()]).collect());
        }
        panggil.insert(NILAI.to_string(), disebut);
        badan.insert(NILAI.to_string(), tertitip);
        badan.insert(DEFAULT.to_string(), default);
        let semu = |s: &String| [NILAI, TUNGGU, DEFAULT].contains(&s.as_str());
        for (n, teks) in &badan {
            for t in teks {
                let j = jejak(t, &var_modul, &fungsi);
                if !j.tulis.is_empty() { penulis.entry(n.clone()).or_default().extend(j.tulis); }
                panggil.entry(n.clone()).or_default().extend(j.sebut.into_iter().filter(|s| fungsi.contains(s) || semu(s)));
            }
        }
        loop {
            let mut berubah = false;
            for (n, cs) in &panggil {
                let baru: Vec<String> = cs.iter().filter_map(|c| penulis.get(c)).flatten()
                    .filter(|v| !penulis.get(n).is_some_and(|p| p.contains(*v))).cloned().collect();
                if !baru.is_empty() { berubah = true; penulis.entry(n.clone()).or_default().extend(baru); }
            }
            if !berubah { break; }
        }
        let p = Rc::new(penulis);
        self.penulis_modul = Some(p.clone());
        p
    }

    /// Bisakah menurunkan `e` menulis `var` modul yang jadi akar `a`? Yang ditulis `var` LAIN (`arr::get(G, acak())`
    /// dengan `acak` memutar benihnya) tidak menuntut salinan: dulu biayanya ikut ukuran `G` tiap panggilan.
    pub(crate) fn bisa_menulis_akar(&mut self, a: &Expr, e: &Expr) -> bool {
        let t = self.tulisan_modul(e);
        Self::kena(&t, a)
    }

    fn kena(t: &Tulisan, a: &Expr) -> bool {
        Self::nama_akar(a).is_none_or(|n| t.contains(n))
    }

    /// Semua `var` modul yang bisa ditulis saat menurunkan `e`.
    fn tulisan_modul(&mut self, e: &Expr) -> Tulisan {
        let penulis = self.penulis_modul();
        let var_modul: HashSet<String> = self.tables.vars.iter()
            .map(|v| super::modul::tampil(&v.name).to_string()).collect();
        let fungsi: HashSet<String> = self.tables.functions.keys()
            .map(|k| super::modul::tampil(k).to_string())
            .chain(self.tables.impls.values().flat_map(|m| m.keys().cloned()))
            // Dibayangi lokal (`let murni = || { g[0] = 9 }`): bukan fungsi itu, jadi tidak diketahui (AGI-20261120-23).
            .filter(|n| self.lookup_local(n).is_none()).collect();
        let j = jejak(&format!("{:?}", e), &var_modul, &fungsi);
        let mut t = j.tulis;
        t.extend(j.sebut.iter().filter_map(|s| penulis.get(s)).flatten().cloned());
        t
    }

    /// Apakah method `nama` milik program bisa menulis `var` modul yang jadi akar `a`?
    pub(crate) fn metode_menulis_akar(&mut self, nama: &str, a: &Expr) -> bool {
        self.penulis_modul().get(nama).is_some_and(|t| Self::kena(t, a))
    }

    /// Bisakah panggilan ke `decl` menulis `var` modul yang jadi akar `a`? Fungsi yang tidak dikenal analisis = bisa.
    pub(crate) fn callee_menulis_akar(&mut self, decl: &crate::parser::FnDecl, a: &Expr) -> bool {
        let penulis = self.penulis_modul();
        let nama = super::modul::tampil(&decl.name);
        let dikenal = self.tables.functions.keys().any(|k| super::modul::tampil(k) == nama)
            || self.tables.impls.values().any(|m| m.contains_key(nama));
        !dikenal || penulis.get(nama).is_some_and(|t| Self::kena(t, a))
    }

    /// `x`, `x.a`, `x[i]` yang berakar pada `var` modul unit ini, bukan pada lokal.
    pub(crate) fn akar_var_modul(&self, e: &Expr) -> bool {
        let Some(n) = Self::nama_akar(e) else { return false };
        if self.lookup_local(n).is_some() { return false; }
        let kunci = super::modul::kunci(self.unit_kini, n);
        self.tables.vars.iter().any(|v| v.name == kunci)
    }
}
