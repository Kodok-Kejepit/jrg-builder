// src/llvm/codegen_arena_penjaga.rs — penjaga tingkat program untuk pemulihan arena (arena-rancangan E3, langkah 3):
// badan yang memanggil lewat NILAI fungsi tidak tahu siapa yang dipanggilnya, jadi tiap fungsi yang pernah jadi nilai
// dan tiap closure di program harus lolos aturan badan bersih, dan program tidak boleh punya goroutine/channel/tugas.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::parser::*;

use super::codegen::Codegen;
use super::types::JrgType;

/// Kunci memo penjaga di `fungsi_bersih_memo` (`\0` tidak bisa ditulis di nama JRG).
const KUNCI: &str = "\u{0}penjaga-program";

/// Namespace yang menyimpan nilai di luar putaran atau berbagi keadaan antar-korutin.
const RUANG_TERLARANG: &[&str] = &["future", "task", "Future", "Task", "ptr", "atomic", "mutex", "Atomic", "Mutex", "chan"];

fn bawaan() -> &'static HashSet<String> {
    static B: OnceLock<HashSet<String>> = OnceLock::new();
    B.get_or_init(|| crate::vm::daftar_builtin().into_iter().collect())
}

/// Nama bawaan (bukan fungsi milik program): panggilan atasnya tidak pernah lewat nilai fungsi.
pub(crate) fn nama_bawaan(n: &str) -> bool { bawaan().contains(n) }

/// Hasil pindaian satu badan.
#[derive(Default)]
struct Pindai {
    terlarang: bool,
    /// Nama telanjang di posisi NILAI (bukan yang dipanggil).
    nilai: Vec<String>,
    /// `ns::item` di posisi nilai.
    jalur: Vec<Vec<String>>,
    closure: Vec<(Vec<FnParam>, Expr)>,
    /// Nama yang diikat (parameter, `let`/`var`, variabel `for`, pola) per lingkup leksikal, urut tulis: nama di posisi
    /// nilai cuma lokal kalau terikat di lingkup yang AKTIF di titik itu (dulu satu himpunan datar — `let f` di blok anak
    /// membuat fungsi `f` di luarnya lolos tanpa diperiksa).
    lingkup: Vec<HashSet<String>>,
    /// Tiap pengikatan nama di badan ini, sekali per pengikatan (termasuk pengikat berhuruf kapital dan `const`).
    semua: Vec<String>,
    /// Nama telanjang bukan-lokal yang DIPANGGIL, dan nama method yang dipanggil.
    panggil: Vec<String>,
    metode: Vec<String>,
    /// Ada bentuk yang pasti mengalokasi: literal larik, templat, sambung teks literal, `str(..)`, bawaan pembuat wadah.
    alok: bool,
}

/// Method bawaan yang hasilnya penyangga baru (untuk `Pindai::alok`).
const METODE_ALOK: &[&str] = &["push", "concat", "insert", "upper", "lower", "repeat", "replace", "split", "join", "map", "filter",
    "to_string", "chars", "reverse", "sort", "sort_by", "sort_desc", "substr", "trim", "set", "keys", "values"];

impl Pindai {
    fn deklarasi(&mut self, n: &str) {
        self.semua.push(n.to_string());
        if self.lingkup.is_empty() { self.lingkup.push(HashSet::new()); }
        if let Some(l) = self.lingkup.last_mut() { l.insert(n.to_string()); }
    }

    fn ikat(&mut self, p: &Pattern) {
        let mut n = Vec::new();
        crate::parser::kumpul_nama_pola(p, &mut n);
        let mut kapital = Vec::new();
        crate::parser::nama_ekspor_let_else(p, &mut kapital);
        self.semua.extend(kapital.into_iter().filter(|x| !n.contains(x)));
        for x in n { self.deklarasi(&x); }
    }

    fn lokal(&self, n: &str) -> bool { self.lingkup.iter().any(|l| l.contains(n)) }

    fn dalam<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        self.lingkup.push(HashSet::new());
        let r = f(self);
        self.lingkup.pop();
        r
    }

    fn blok(&mut self, b: &Block) {
        self.dalam(|t| {
            for s in &b.stmts { t.stmt(s); }
            if let Some(x) = &b.tail { t.expr(x, false); }
        })
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let(l) => { self.expr(&l.init, false); self.ikat(&l.pattern); }
            Stmt::Var(v) => { if let Some(x) = &v.init { self.expr(x, false); } self.deklarasi(&v.name); }
            Stmt::Const(c) => { self.expr(&c.value, false); self.semua.push(c.name.clone()); }
            Stmt::Expr(e) => self.expr(e, false),
            Stmt::Assign(a) => { for e in a.targets.iter().chain(&a.values) { self.expr(e, false); } }
            Stmt::ShortDecl(d) => { for e in &d.values { self.expr(e, false); } for n in &d.names { self.deklarasi(n); } }
            Stmt::If(i) => self.jika(i),
            Stmt::For(ForStmt::Classic { init, cond, post, body, .. }) => self.dalam(|t| {
                if let Some(s) = init { t.stmt(s); }
                if let Some(c) = cond { t.expr(c, false); }
                if let Some(s) = post { t.stmt(s); }
                t.blok(body);
            }),
            Stmt::For(ForStmt::Range { vars, iter, body, .. }) => {
                self.expr(iter, false);
                self.dalam(|t| { for v in vars { t.deklarasi(v); } t.blok(body); });
            }
            Stmt::While(w) => { self.expr(&w.cond, false); self.blok(&w.body); }
            Stmt::Loop(l) => self.blok(&l.body),
            Stmt::Match(m) => { self.expr(&m.scrutinee, false); for a in &m.arms { self.lengan(a); } }
            Stmt::Return(r) => { for e in &r.values { self.expr(e, false); } }
            Stmt::Defer(d) => self.expr(&d.expr, false),
            Stmt::Block(b) => self.blok(b),
            // `fn` bersarang: badannya tidak ikut diperiksa di tempat lain, jadi nilainya tidak bisa dijamin.
            Stmt::Spawn(p) => { self.terlarang = true; self.blok(&p.body); }
            Stmt::Select(_) | Stmt::Fn(_) | Stmt::Error(_) => self.terlarang = true,
            Stmt::Break(_) | Stmt::Continue(_) => {}
        }
    }

    fn jika(&mut self, i: &IfStmt) {
        self.dalam(|t| {
            if let Some(s) = &i.init { t.stmt(s); }
            t.expr(&i.cond, false);
            t.blok(&i.then);
            for (init, c, b) in &i.else_ifs {
                if let Some(s) = init { t.stmt(s); }
                t.expr(c, false);
                t.blok(b);
            }
            if let Some(b) = &i.else_ { t.blok(b); }
        })
    }

    fn lengan(&mut self, a: &MatchArm) {
        self.dalam(|t| {
            for p in &a.patterns { t.ikat(p); }
            if let Some(g) = &a.guard { t.expr(g, false); }
            match &a.body {
                MatchBody::Expr(e) => t.expr(e, false),
                MatchBody::Block(b) => t.blok(b),
            }
        })
    }

    fn expr(&mut self, e: &Expr, dipanggil: bool) {
        match e {
            Expr::Ident(n, _) => {
                if !self.lokal(n) { if dipanggil { self.panggil.push(n.clone()) } else { self.nilai.push(n.clone()) } }
                self.alok |= dipanggil && n == "str";
            }
            Expr::PathExpr { segments, .. } => {
                let s = super::infer::tanpa_awalan_bawaan(segments);
                if s.first().is_some_and(|ns| RUANG_TERLARANG.contains(&ns.as_str())) { self.terlarang = true; }
                if !dipanggil { self.jalur.push(s.to_vec()); }
                self.alok |= dipanggil && s.first().is_some_and(|ns| matches!(ns.as_str(), "str" | "arr" | "dict" | "json"));
            }
            Expr::Literal(..) | Expr::Error(_) => {}
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::Propagate { expr, .. } => self.expr(expr, false),
            // Isinya tetap ditelusuri: nama yang disebut di sana menentukan tipe tebakannya (`peek_badan`).
            Expr::Await { expr, .. } | Expr::Recv { chan: expr, .. } => { self.terlarang = true; self.expr(expr, false); }
            Expr::Send { chan, val, .. } => { self.terlarang = true; self.expr(chan, false); self.expr(val, false); }
            Expr::MakeChan { cap, .. } => { self.terlarang = true; if let Some(c) = cap { self.expr(c, false); } }
            Expr::Binary { lhs, rhs, .. } => {
                self.alok |= [lhs, rhs].iter().any(|x| matches!(&***x, Expr::Literal(LitKind::Str(_) | LitKind::RawStr(_), _)));
                self.expr(lhs, false);
                self.expr(rhs, false);
            }
            // `x |> f` memanggil `f`, tapi `f` di sana bisa nilai apa pun: dianggap nilai.
            Expr::Pipe { lhs, rhs, .. } => { self.expr(lhs, false); self.expr(rhs, false); }
            Expr::Ternary { cond, then, else_, .. } => { self.expr(cond, false); self.expr(then, false); self.expr(else_, false); }
            Expr::Field { obj, .. } => self.expr(obj, false),
            Expr::Method { obj, method, args, .. } => {
                self.alok |= METODE_ALOK.contains(&method.as_str());
                self.metode.push(method.clone());
                self.expr(obj, false);
                for a in args { self.expr(a, false); }
            }
            Expr::Index { obj, idx, .. } => { self.expr(obj, false); self.expr(idx, false); }
            Expr::Slice { obj, lo, hi, .. } => {
                self.expr(obj, false);
                if let Some(x) = lo { self.expr(x, false); }
                if let Some(x) = hi { self.expr(x, false); }
            }
            Expr::Call { func, args, .. } => { self.expr(func, true); for a in args { self.expr(a, false); } }
            Expr::Closure { params, body, .. } => {
                self.closure.push((params.clone(), (**body).clone()));
                self.dalam(|t| {
                    for p in params { if let Some(d) = &p.default { t.expr(d, false); } }
                    for p in params { t.ikat(&p.pattern); }
                    t.expr(body, false);
                });
            }
            Expr::Block(b) => self.blok(b),
            Expr::Struct { fields, spread, .. } => {
                for f in fields { self.expr(&f.value, false); }
                if let Some(s) = spread { self.expr(s, false); }
            }
            Expr::Array { elems, .. } | Expr::Tuple { elems, .. } => {
                self.alok |= matches!(e, Expr::Array { .. });
                for x in elems { self.expr(x, false); }
            }
            Expr::ArrayRepeat { elem, count, .. } => { self.alok = true; self.expr(elem, false); self.expr(count, false); }
            Expr::Range { lo, hi, .. } => {
                if let Some(x) = lo { self.expr(x, false); }
                if let Some(x) = hi { self.expr(x, false); }
            }
            Expr::Match { scrutinee, arms, .. } => { self.expr(scrutinee, false); for a in arms { self.lengan(a); } }
            Expr::If(i) => self.jika(i),
            Expr::Template { parts, .. } => {
                self.alok = true;
                for p in parts { if let TemplatePart::Expr(x) = p { self.expr(x, false); } }
            }
        }
    }
}

/// Tulisan closure ke nama di LUAR dirinya. Deklarasi dilacak per lingkup dan urut tulis (`let x` di blok anak tidak
/// melindungi `x = ..` di luarnya — AGI-20261215-01), dan tiap bentuk ekspresi ditelusuri; yang tidak dikenal dianggap
/// menulis ke luar, jadi kesalahan penjaga ini menolak pemulihan, tidak pernah meloloskan nilai berumur putaran.
struct Tulisan { luar: bool, lingkup: Vec<HashSet<String>> }

impl Tulisan {
    fn baru(params: &[FnParam]) -> Self {
        let mut t = Tulisan { luar: false, lingkup: vec![HashSet::new()] };
        for p in params { t.ikat(&p.pattern); }
        t
    }

    fn deklarasi(&mut self, n: &str) { if let Some(l) = self.lingkup.last_mut() { l.insert(n.to_string()); } }

    /// Nama yang diikat pola. `kumpul_nama_pola` cuma bisa KURANG (nama kapital, alternatif `|`), tidak pernah lebih:
    /// nama yang terlewat membuat tulisannya dianggap ke luar — menolak, bukan meloloskan.
    fn ikat(&mut self, p: &Pattern) {
        let mut nama = Vec::new();
        crate::parser::kumpul_nama_pola(p, &mut nama);
        for n in nama { self.deklarasi(&n); }
    }

    fn lokal(&self, n: &str) -> bool { self.lingkup.iter().any(|l| l.contains(n)) }

    fn dalam<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        self.lingkup.push(HashSet::new());
        let r = f(self);
        self.lingkup.pop();
        r
    }

    fn blok(&mut self, b: &Block) {
        self.dalam(|t| {
            for s in &b.stmts { t.stmt(s); }
            if let Some(x) = &b.tail { t.expr(x); }
        })
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            // Nilai awal dulu: `let x = x` membaca `x` luar.
            Stmt::Let(l) => { self.expr(&l.init); self.ikat(&l.pattern); }
            Stmt::Var(v) => { if let Some(x) = &v.init { self.expr(x); } self.deklarasi(&v.name); }
            Stmt::Const(c) => { self.expr(&c.value); self.deklarasi(&c.name); }
            Stmt::ShortDecl(d) => { for e in &d.values { self.expr(e); } for n in &d.names { self.deklarasi(n); } }
            Stmt::Assign(a) => {
                for e in a.targets.iter().chain(&a.values) { self.expr(e); }
                for t in &a.targets {
                    let mut x = t;
                    loop {
                        match x {
                            Expr::Field { obj, .. } | Expr::Index { obj, .. } => x = obj,
                            Expr::Ident(n, _) => { if n != "_" && !self.lokal(n) { self.luar = true; } break; }
                            _ => { self.luar = true; break; }
                        }
                    }
                }
            }
            Stmt::Expr(e) => self.expr(e),
            Stmt::If(i) => self.jika(i),
            Stmt::For(ForStmt::Classic { init, cond, post, body, .. }) => self.dalam(|t| {
                if let Some(s) = init { t.stmt(s); }
                if let Some(c) = cond { t.expr(c); }
                if let Some(s) = post { t.stmt(s); }
                t.blok(body);
            }),
            Stmt::For(ForStmt::Range { vars, iter, body, .. }) => {
                self.expr(iter);
                self.dalam(|t| { for v in vars { t.deklarasi(v); } t.blok(body); });
            }
            Stmt::While(w) => { self.expr(&w.cond); self.blok(&w.body); }
            Stmt::Loop(l) => self.blok(&l.body),
            Stmt::Match(m) => { self.expr(&m.scrutinee); for a in &m.arms { self.lengan(a); } }
            Stmt::Return(r) => { for e in &r.values { self.expr(e); } }
            Stmt::Defer(d) => self.expr(&d.expr),
            Stmt::Block(b) => self.blok(b),
            Stmt::Spawn(_) | Stmt::Select(_) | Stmt::Fn(_) | Stmt::Error(_) => self.luar = true,
            Stmt::Break(_) | Stmt::Continue(_) => {}
        }
    }

    fn jika(&mut self, i: &IfStmt) {
        self.dalam(|t| {
            if let Some(s) = &i.init { t.stmt(s); }
            t.expr(&i.cond);
            t.blok(&i.then);
            for (init, c, b) in &i.else_ifs {
                if let Some(s) = init { t.stmt(s); }
                t.expr(c);
                t.blok(b);
            }
            if let Some(b) = &i.else_ { t.blok(b); }
        })
    }

    fn lengan(&mut self, a: &MatchArm) {
        self.dalam(|t| {
            for p in &a.patterns { t.ikat(p); }
            if let Some(g) = &a.guard { t.expr(g); }
            match &a.body {
                MatchBody::Expr(e) => t.expr(e),
                MatchBody::Block(b) => t.blok(b),
            }
        })
    }

    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Ident(..) | Expr::PathExpr { .. } | Expr::Literal(..) | Expr::Error(_) => {}
            Expr::Block(b) => self.blok(b),
            Expr::If(i) => self.jika(i),
            Expr::Match { scrutinee, arms, .. } => { self.expr(scrutinee); for a in arms { self.lengan(a); } }
            Expr::Closure { params, body, .. } => self.dalam(|t| {
                for p in params { if let Some(d) = &p.default { t.expr(d); } }
                for p in params { t.ikat(&p.pattern); }
                t.expr(body);
            }),
            Expr::Call { func, args, .. } => { self.expr(func); for a in args { self.expr(a); } }
            Expr::Method { obj, args, .. } => { self.expr(obj); for a in args { self.expr(a); } }
            Expr::Binary { lhs, rhs, .. } | Expr::Pipe { lhs, rhs, .. } => { self.expr(lhs); self.expr(rhs); }
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::Propagate { expr, .. } => self.expr(expr),
            Expr::Ternary { cond, then, else_, .. } => { self.expr(cond); self.expr(then); self.expr(else_); }
            Expr::Array { elems, .. } | Expr::Tuple { elems, .. } => { for x in elems { self.expr(x); } }
            Expr::ArrayRepeat { elem, count, .. } => { self.expr(elem); self.expr(count); }
            Expr::Struct { fields, spread, .. } => {
                for f in fields { self.expr(&f.value); }
                if let Some(s) = spread { self.expr(s); }
            }
            Expr::Field { obj, .. } => self.expr(obj),
            Expr::Index { obj, idx, .. } => { self.expr(obj); self.expr(idx); }
            Expr::Slice { obj, lo, hi, .. } => {
                self.expr(obj);
                if let Some(x) = lo { self.expr(x); }
                if let Some(x) = hi { self.expr(x); }
            }
            Expr::Range { lo, hi, .. } => {
                if let Some(x) = lo { self.expr(x); }
                if let Some(x) = hi { self.expr(x); }
            }
            Expr::Template { parts, .. } => { for p in parts { if let TemplatePart::Expr(x) = p { self.expr(x); } } }
            // Channel dan `await` menyerahkan nilai ke luar putaran: luar.
            Expr::Await { .. } | Expr::MakeChan { .. } | Expr::Send { .. } | Expr::Recv { .. } => self.luar = true,
        }
    }
}

impl Codegen {
    /// Jalankan `f` dengan `unit_kini` = `u`: nama di badan milik unit itu diselesaikan di tabel unitnya.
    pub(crate) fn dengan_unit<T>(&mut self, u: usize, f: impl FnOnce(&mut Self) -> T) -> T {
        let lama = self.unit_kini;
        self.unit_kini = u;
        let r = f(self);
        self.unit_kini = lama;
        r
    }

    /// Boleh memanggil lewat nilai fungsi di badan yang dipulihkan? Sekali per program.
    pub(crate) fn penjaga_program(&mut self) -> bool {
        if let Some(&b) = self.fungsi_bersih_memo.get(KUNCI) {
            if self.fungsi_tulis_modul.contains(KUNCI) { self.tulis_modul = true; }
            if self.fungsi_pakai_ko.contains(KUNCI) { self.pakai_ko = true; }
            return b;
        }
        // Dianggap benar selama dihitung (fungsi yang sedang diperiksa memanggil lewat nilai fungsi juga); kalau
        // akhirnya salah, memo fungsi yang mungkin bersandar padanya dibuang.
        self.fungsi_bersih_memo.insert(KUNCI.to_string(), true);
        let modul_pemanggil = std::mem::take(&mut self.tulis_modul);
        let ko_pemanggil = std::mem::take(&mut self.pakai_ko);
        let ok = self.hitung_penjaga();
        // Ada nilai fungsi yang menulis `var` modul: tiap panggilan lewat nilai fungsi mungkin menulisnya.
        if self.tulis_modul { self.fungsi_tulis_modul.insert(KUNCI.to_string()); }
        if self.pakai_ko { self.fungsi_pakai_ko.insert(KUNCI.to_string()); }
        if !ok || self.tulis_modul || self.pakai_ko { self.fungsi_bersih_memo.clear(); }
        self.tulis_modul |= modul_pemanggil;
        self.pakai_ko |= ko_pemanggil;
        self.fungsi_bersih_memo.insert(KUNCI.to_string(), ok);
        ok
    }

    /// Nama yang diikat sebuah badan dan tipenya: bertipe cuma kalau SEMUA pengikatannya beranotasi tipe yang sama, selain
    /// itu `None` (tidak diketahui). Tanpa ini nama yang dibayangi dibaca bertipe lokal luar atau `var` modul yang kebetulan
    /// senama, method tipe yang SALAH yang diperiksa, dan loop yang menyimpan teksnya dipulihkan (#1541).
    fn nama_terikat(p: &Pindai, anotasi: Vec<(String, Option<JrgType>)>) -> HashMap<String, Option<JrgType>> {
        let mut hasil: HashMap<String, Option<JrgType>> = HashMap::new();
        for n in &p.semua {
            if hasil.contains_key(n) { continue; }
            let ikat = p.semua.iter().filter(|x| *x == n).count();
            let mut tipe = anotasi.iter().filter(|(x, _)| x == n).map(|(_, t)| t.clone());
            let ty = match tipe.next().flatten() {
                Some(t) if t != JrgType::Any && anotasi.iter().filter(|(x, _)| x == n).count() == ikat
                    && tipe.all(|x| x.as_ref() == Some(&t)) => Some(t),
                _ => None,
            };
            hasil.insert(n.clone(), ty);
        }
        hasil
    }

    pub(crate) fn nama_badan_blok(&self, b: &Block) -> HashMap<String, Option<JrgType>> {
        let mut p = Pindai::default();
        p.blok(b);
        let mut a = Vec::new();
        self.anotasi_lokal(b, &mut a);
        Self::nama_terikat(&p, a)
    }

    fn anotasi_param(&self, params: &[FnParam], keluar: &mut Vec<(String, Option<JrgType>)>) {
        for p in params {
            if let Some(n) = super::codegen::pattern_simple_name(&p.pattern) {
                let ty = if p.is_variadic { None } else { self.tipe_dari_anotasi(&p.ty, &Default::default()) };
                keluar.push((n, ty));
            }
        }
    }

    /// Parameter dan lokal sebuah fungsi. Fungsi generik: tak satu pun bertipe (`T` bisa senama dengan sebuah struct).
    pub(crate) fn nama_badan_fungsi(&self, f: &FnDecl) -> HashMap<String, Option<JrgType>> {
        let mut a = Vec::new();
        if f.generics.params.is_empty() {
            self.anotasi_param(&f.params, &mut a);
            if let FnBody::Block(b) = &*f.body { self.anotasi_lokal(b, &mut a); }
        }
        let mut r = Self::nama_terikat(&Self::pindai_fungsi(f), a);
        r.insert("self".to_string(), None);
        r
    }

    /// Closure. `tangkapan`: nama bebasnya milik fungsi yang tidak sedang diturunkan, jadi tipenya tidak diketahui.
    pub(crate) fn nama_badan_closure(&self, params: &[FnParam], body: &Expr, tangkapan: bool) -> HashMap<String, Option<JrgType>> {
        let mut p = Pindai::default();
        p.dalam(|t| { for x in params { t.ikat(&x.pattern); } t.expr(body, false); });
        let mut a = Vec::new();
        self.anotasi_param(params, &mut a);
        if let Expr::Block(b) = body { self.anotasi_lokal(b, &mut a); }
        let mut r = Self::nama_terikat(&p, a);
        if tangkapan { for n in &p.nilai { r.entry(n.clone()).or_insert(None); } }
        r
    }

    /// Penebak tipe dengan nama badan yang sedang diperiksa di atas lokal yang sudah ada. Ekspresi yang menyebut nama badan
    /// bertipe tak diketahui (atau berbeda dari lokal luar senama: `x` bisa dibaca sebelum dibayangi) tidak ditebak.
    pub(crate) fn peek_badan(&mut self, e: &Expr) -> Option<JrgType> {
        if self.tipe_lokal_badan.is_empty() { return self.peek_expr_type(e); }
        let mut p = Pindai::default();
        p.expr(e, false);
        let mut lingkup = HashMap::new();
        for n in p.nilai.iter().chain(&p.panggil) {
            let Some(t) = self.tipe_lokal_badan.get(n) else { continue };
            let t = t.clone()?;
            if self.lookup_local(n).is_some_and(|(_, l)| l != t) { return None; }
            lingkup.insert(n.clone(), ("%badan".to_string(), t));
        }
        self.locals.push(lingkup);
        let r = self.peek_expr_type(e);
        self.locals.pop();
        r
    }

    /// Badan ini PASTI mengalokasi, langsung atau lewat fungsi milik program yang dipanggilnya? Salah menjawab "tidak" aman.
    pub(crate) fn pasti_mengalokasi(&self, b: &Block) -> bool {
        let mut p = Pindai::default();
        p.blok(b);
        let mut antre = vec![(self.unit_kini, p)];
        let mut sudah: HashSet<String> = HashSet::new();
        while let Some((u, p)) = antre.pop() {
            if p.alok { return true; }
            for n in &p.panggil {
                let k = super::modul::kunci(u, n);
                if let Some(f) = self.tables.functions.get(&k) {
                    if sudah.insert(k) { antre.push((u, Self::pindai_fungsi(f))); }
                }
            }
            for (t, m) in &self.tables.impls {
                for n in &p.metode {
                    let Some(f) = m.get(n) else { continue };
                    if sudah.insert(format!("{}::{}", t, n)) {
                        antre.push((self.tables.unit_tipe.get(super::generik::dasar(t)).copied().unwrap_or(0), Self::pindai_fungsi(f)));
                    }
                }
            }
        }
        false
    }

    fn hitung_penjaga(&mut self) -> bool {
        // Lokal fungsi yang kebetulan sedang diturunkan bukan lokal closure yang diperiksa di sini.
        let lokal = std::mem::replace(&mut self.locals, vec![HashMap::new()]);
        let r = self.hitung_penjaga_inti();
        self.locals = lokal;
        r
    }

    fn hitung_penjaga_inti(&mut self) -> bool {
        // Method default trait tidak terlihat dari sini: program bertrait tidak dijaga.
        if !self.tables.traits.is_empty() { super::codegen_arena::catat_pulih(|| "penjaga: program bertrait".into()); return false; }
        let lapis = self.unit_lapis;
        let mut badan: Vec<(usize, Pindai)> = Vec::new();
        let fungsi: Vec<(String, std::rc::Rc<FnDecl>)> = self.tables.functions.iter().map(|(k, f)| (k.clone(), f.clone())).collect();
        for (k, f) in &fungsi {
            let u = super::modul::unit_dari(k);
            if Some(u) == lapis { continue; }
            badan.push((u, Self::pindai_fungsi(f)));
        }
        let metode: Vec<(String, std::rc::Rc<FnDecl>)> = self.tables.impls.iter()
            .flat_map(|(t, m)| m.values().map(move |f| (t.clone(), f.clone()))).collect();
        for (t, f) in &metode {
            let u = self.tables.unit_tipe.get(super::generik::dasar(t)).copied().unwrap_or(0);
            if Some(u) == lapis { continue; }
            badan.push((u, Self::pindai_fungsi(f)));
        }
        for (k, c) in &self.tables.consts {
            let mut p = Pindai::default();
            p.expr(&c.value, false);
            badan.push((super::modul::unit_dari(k), p));
        }
        for v in &self.tables.vars {
            let mut p = Pindai::default();
            if let Some(x) = &v.value { p.expr(x, false); }
            badan.push((super::modul::unit_dari(&v.name), p));
        }
        for (n, s) in &self.tables.structs {
            let mut p = Pindai::default();
            for f in &s.fields { if let Some(d) = &f.default { p.expr(d, false); } }
            badan.push((self.tables.unit_tipe.get(n.as_str()).copied().unwrap_or(0), p));
        }
        for (u, p) in badan {
            if Some(u) == lapis { continue; }
            if p.terlarang { super::codegen_arena::catat_pulih(|| format!("penjaga: konstruksi terlarang di unit {}", u)); return false; }
            let ok = self.dengan_unit(u, |cg| {
                p.nilai.iter().all(|n| { let b = cg.nilai_nama_aman(n); if !b { super::codegen_arena::catat_pulih(|| format!("penjaga: nilai `{}` (unit {})", n, u)); } b })
                    && p.jalur.iter().all(|j| { let b = cg.nilai_jalur_aman(j); if !b { super::codegen_arena::catat_pulih(|| format!("penjaga: jalur {:?} (unit {})", j, u)); } b })
                    && p.closure.iter().all(|(ps, b)| { let k = cg.closure_aman(ps, b); if !k { super::codegen_arena::catat_pulih(|| format!("penjaga: closure (unit {})", u)); } k })
            });
            if !ok { return false; }
        }
        true
    }

    fn pindai_fungsi(f: &FnDecl) -> Pindai {
        let mut p = Pindai::default();
        for x in &f.params { p.ikat(&x.pattern); if let Some(d) = &x.default { p.expr(d, false); } }
        match &*f.body {
            FnBody::Block(b) => p.blok(b),
            FnBody::Expr(e) => p.expr(e, false),
            FnBody::Abstrak => {}
        }
        p
    }

    /// Nama telanjang yang dipakai sebagai nilai: fungsi milik program harus bersih; bawaan sebagai nilai tidak dijaga.
    fn nilai_nama_aman(&mut self, n: &str) -> bool {
        if let Some(f) = self.tables.functions.get(&self.k(n)).cloned() { return self.fungsi_bersih(n, &f); }
        if matches!(n, "Some" | "Ok" | "Err" | "None" | "self" | "_") { return true; }
        // Lokal atau parameter bernama sama dengan bawaan ikut ditolak: perkiraan yang aman.
        !nama_bawaan(n)
    }

    fn nilai_jalur_aman(&mut self, j: &[String]) -> bool {
        // `alias::E::V`: varian enum milik modul.
        if let [alias, e, v] = j {
            return self.unit_alias(alias).is_some() && self.enum_punya_varian(v, false).iter().chain(self.enum_punya_varian(v, true).iter())
                .any(|n| crate::ruang_tipe::bersih(super::generik::dasar(n)) == e.as_str());
        }
        let [ns, item] = j else { return false };
        if let Some(u) = self.unit_alias(ns) {
            let kunci = super::modul::kunci(u, item);
            // Konstanta dan varian milik modul diperiksa di unitnya sendiri (initializer-nya ikut dipindai).
            return match self.tables.functions.get(&kunci).cloned() {
                Some(f) => self.dengan_unit(u, |cg| cg.fungsi_bersih(item, &f)),
                None => true,
            };
        }
        if self.tables.enums.contains_key(ns.as_str()) || matches!(ns.as_str(), "Option" | "Result") { return true; }
        // Konstanta bawaan (`math::PI`): bukan fungsi, cuma dibaca.
        if ns == "math" && item.chars().all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit()) { return true; }
        // `Tipe::metode` sebagai nilai: badannya diperiksa di unit tipenya. Selain itu bawaan sebagai nilai: tidak dijaga.
        if let Some(f) = self.tables.impls.get(ns.as_str()).and_then(|m| m.get(item.as_str())).cloned() {
            let u = self.tables.unit_tipe.get(super::generik::dasar(ns)).copied().unwrap_or(0);
            return self.dengan_unit(u, |cg| cg.fungsi_bersih(&format!("{}::{}", ns, item), &f));
        }
        false
    }

    /// Closure: tidak menulis nama di luar dirinya (tangkapan), dan badannya bersih.
    fn closure_aman(&mut self, params: &[FnParam], body: &Expr) -> bool {
        let mut t = Tulisan::baru(params);
        t.expr(body);
        if t.luar { return false; }
        let nama = self.nama_badan_closure(params, body, true);
        let lama = std::mem::replace(&mut self.tipe_lokal_badan, nama);
        let r = self.expr_bersih(body);
        self.tipe_lokal_badan = lama;
        r
    }
}
