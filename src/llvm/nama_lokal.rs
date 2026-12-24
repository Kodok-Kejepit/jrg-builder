// src/llvm/nama_lokal.rs — satu nama internal per variabel lokal, sebelum semua analisis `--emit-llvm`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::parser::*;
use crate::ruang_tipe::PENANDA;

/// Lokal yang namanya sudah dipakai di fungsi yang sama, atau membayangi nama tingkat atas dan bawaan, diberi nama
/// `v` + `PENANDA` + nomor beserta semua sebutannya. Nomornya dibuang `ruang_tipe::bersih` sebelum sampai ke pembaca.
pub fn olah(file: &mut ParsedFile) {
    let mut p = Penama::default();
    p.varian.extend(["Some", "None", "Ok", "Err"].map(String::from));
    for it in &file.items {
        match it {
            Item::Fn(f) => { p.atas.insert(f.name.clone()); }
            Item::Const(c) => { p.atas.insert(c.name.clone()); }
            Item::Var(v) => { p.atas.insert(v.name.clone()); }
            Item::Extern(b) => for x in &b.items {
                let (ExternItem::Fn { name, .. } | ExternItem::Static { name, .. }) = x;
                p.atas.insert(name.clone());
            },
            Item::Enum(e) => p.varian.extend(e.variants.iter().map(|v| v.name.clone())),
            _ => {}
        }
    }
    for it in &mut file.items { p.item(it); }
}

#[derive(Default)]
struct Penama {
    atas: HashSet<String>,
    /// Nama yang di posisi pola MENGUJI, bukan mengikat.
    varian: HashSet<String>,
    /// Berapa kali tiap nama sudah dideklarasikan di fungsi tingkat atas yang sedang ditelusuri.
    dipakai: HashMap<String, usize>,
    lingkup: Vec<HashMap<String, String>>,
}

impl Penama {
    fn item(&mut self, it: &mut Item) {
        match it {
            Item::Fn(f) => self.akar(|p| p.fungsi(f)),
            Item::Const(c) => self.akar(|p| p.expr(&mut c.value)),
            Item::Var(v) => if let Some(e) = &mut v.value { self.akar(|p| p.expr(e)) },
            Item::Impl(i) => for x in &mut i.items {
                match x {
                    ImplItem::Method(f) => self.akar(|p| p.fungsi(f)),
                    ImplItem::Const(c) => self.akar(|p| p.expr(&mut c.value)),
                    ImplItem::TypeAlias(_) => {}
                }
            },
            Item::Trait(t) => for x in &mut t.items {
                let (TraitItem::Method(f) | TraitItem::DefaultMethod(f)) = x;
                self.akar(|p| p.fungsi(f));
            },
            Item::Struct(s) => self.bawaan_field(&mut s.fields),
            Item::Enum(e) => for v in &mut e.variants {
                if let EnumVariantKind::Struct(fs) = &mut v.kind { self.bawaan_field(fs); }
            },
            _ => {}
        }
    }

    fn bawaan_field(&mut self, fs: &mut [StructField]) {
        for f in fs {
            if let Some(d) = &mut f.default { self.akar(|p| p.expr(d)); }
        }
    }

    /// Satu badan tingkat atas: hitungan namanya mulai dari nol.
    fn akar(&mut self, f: impl FnOnce(&mut Self)) {
        self.dipakai.clear();
        self.lingkup = vec![HashMap::new()];
        f(self);
    }

    fn dalam(&mut self, f: impl FnOnce(&mut Self)) {
        self.lingkup.push(HashMap::new());
        f(self);
        self.lingkup.pop();
    }

    fn dilewati(nama: &str) -> bool {
        nama == "self" || nama == "_" || !nama.starts_with(|c: char| c == '_' || c.is_alphabetic())
    }

    fn ikat(&mut self, nama: &mut String) {
        if Self::dilewati(nama) { return; }
        let bayang = self.atas.contains(nama.as_str()) || crate::vm::bawaan::bawaan(nama).is_some();
        let n = self.dipakai.entry(nama.clone()).or_insert(0);
        let nomor = if bayang { *n + 1 } else { *n };
        *n += 1;
        let baru = if nomor == 0 { nama.clone() } else { format!("{}{}{}", nama, PENANDA, nomor) };
        if let Some(l) = self.lingkup.last_mut() { l.insert(nama.clone(), baru.clone()); }
        *nama = baru;
    }

    fn sebut(&self, nama: &mut String) {
        if let Some(b) = self.lingkup.iter().rev().find_map(|l| l.get(nama.as_str())) {
            if b != nama { *nama = b.clone(); }
        }
    }

    /// `fn` bersarang di-hoist per blok dan namanya tetap; lokal bernama sama sesudahnya yang diganti.
    fn daftar_fn(&mut self, b: &Block) {
        for s in &b.stmts {
            let Stmt::Fn(f) = s else { continue };
            *self.dipakai.entry(f.name.clone()).or_insert(0) += 1;
            if let Some(l) = self.lingkup.last_mut() { l.insert(f.name.clone(), f.name.clone()); }
        }
    }

    /// `fn` tidak melihat lokal di luarnya, jadi lingkupnya mulai kosong.
    fn fungsi(&mut self, f: &mut FnDecl) {
        let luar = std::mem::replace(&mut self.lingkup, vec![HashMap::new()]);
        self.param(&mut f.params);
        if let Some(t) = &mut f.ret_type { self.tipe(t); }
        match Arc::make_mut(&mut f.body) {
            FnBody::Block(b) => self.blok(b),
            FnBody::Expr(e) => self.expr(e),
            FnBody::Abstrak => {}
        }
        self.lingkup = luar;
    }

    fn param(&mut self, ps: &mut [FnParam]) {
        for p in ps {
            self.tipe(&mut p.ty);
            if let Some(d) = &mut p.default { self.expr(d); }
            self.pola(&mut p.pattern);
        }
    }

    fn blok(&mut self, b: &mut Block) {
        self.dalam(|p| {
            p.daftar_fn(b);
            for s in &mut b.stmts { p.stmt(s); }
            if let Some(e) = &mut b.tail { p.expr(e); }
        });
    }

    fn pola(&mut self, p: &mut Pattern) { self.pola_setara(std::slice::from_mut(p)); }

    /// Alternatif satu lengan (`a | b`) mengikat nama yang SAMA: nama barunya dibagi.
    fn pola_setara(&mut self, ps: &mut [Pattern]) {
        let mut baru = HashMap::new();
        for p in ps { self.pola_dalam(p, &mut baru); }
    }

    fn ikat_pola(&mut self, nama: &mut String, baru: &mut HashMap<String, String>) {
        if let Some(b) = baru.get(nama.as_str()) { *nama = b.clone(); return; }
        let lama = nama.clone();
        self.ikat(nama);
        baru.insert(lama, nama.clone());
    }

    fn pola_dalam(&mut self, p: &mut Pattern, baru: &mut HashMap<String, String>) {
        match p {
            Pattern::Ident { name, .. } => if !self.varian.contains(name.as_str()) { self.ikat_pola(name, baru) },
            Pattern::Binding { name, inner, .. } => { self.ikat_pola(name, baru); self.pola_dalam(inner, baru); }
            Pattern::Tuple { elems, .. } | Pattern::Or { pats: elems, .. } =>
                for e in elems { self.pola_dalam(e, baru); },
            Pattern::Struct { fields, .. } => for f in fields { self.pola_dalam(&mut f.pat, baru); },
            Pattern::Enum { inner, .. } => if let Some(i) = inner { self.pola_dalam(i, baru); },
            Pattern::Ref { inner, .. } => self.pola_dalam(inner, baru),
            Pattern::Array { before, rest, after, .. } => {
                for e in before { self.pola_dalam(e, baru); }
                if let Some(Some(n)) = rest { self.ikat_pola(n, baru); }
                for e in after { self.pola_dalam(e, baru); }
            }
            // Batas rentang adalah nilai, bukan pengikat.
            Pattern::Range { .. } | Pattern::Literal { .. } | Pattern::Wildcard(_) => {}
        }
    }

    fn let_(&mut self, l: &mut LetStmt) {
        if let Some(t) = &mut l.ty { self.tipe(t); }
        self.expr(&mut l.init);
        self.pola(&mut l.pattern);
    }

    fn stmt(&mut self, s: &mut Stmt) {
        match s {
            Stmt::Let(l) => self.let_(l),
            Stmt::Var(v) => {
                if let Some(t) = &mut v.ty { self.tipe(t); }
                if let Some(e) = &mut v.init { self.expr(e); }
                self.ikat(&mut v.name);
            }
            Stmt::Const(c) => {
                if let Some(t) = &mut c.ty { self.tipe(t); }
                self.expr(&mut c.value);
                self.ikat(&mut c.name);
            }
            Stmt::Expr(e) => self.expr(e),
            Stmt::Assign(a) => {
                for e in a.targets.iter_mut().chain(&mut a.values) { self.expr(e); }
                if let Some(t) = a.bentuk_f32.get_mut() { self.tipe(t); }
            }
            Stmt::ShortDecl(d) => {
                for e in &mut d.values { self.expr(e); }
                for n in &mut d.names { self.ikat(n); }
            }
            Stmt::If(i) => self.jika(i),
            Stmt::For(ForStmt::Classic { init, cond, post, body, .. }) => self.dalam(|p| {
                if let Some(s) = init { p.stmt(s); }
                if let Some(e) = cond { p.expr(e); }
                if let Some(s) = post { p.stmt(s); }
                p.blok(body);
            }),
            Stmt::For(ForStmt::Range { vars, iter, body, .. }) => {
                self.expr(iter);
                self.dalam(|p| { for v in vars { p.ikat(v); } p.blok(body); });
            }
            Stmt::While(w) => { self.expr(&mut w.cond); self.blok(&mut w.body); }
            Stmt::Loop(l) => self.blok(&mut l.body),
            Stmt::Match(m) => { self.expr(&mut m.scrutinee); self.lengan(&mut m.arms); }
            Stmt::Return(r) => for e in &mut r.values { self.expr(e); },
            Stmt::Spawn(sp) => self.dalam(|p| {
                // `spawn |i: int, c| ..` menyebut lokal yang DITANGKAP, bukan parameter baru.
                for q in sp.params.iter_mut().flatten() {
                    p.tipe(&mut q.ty);
                    if let Pattern::Ident { name, .. } = &mut q.pattern { p.sebut(name); }
                }
                p.blok(&mut sp.body);
            }),
            Stmt::Select(sel) => {
                for c in &mut sel.cases { self.dalam(|p| p.pilih(c)); }
                if let Some(b) = &mut sel.default { self.blok(b); }
            }
            Stmt::Defer(d) => self.expr(&mut d.expr),
            Stmt::Block(b) => self.blok(b),
            Stmt::Fn(f) => self.fungsi(f),
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Error(_) => {}
        }
    }

    fn pilih(&mut self, c: &mut SelectCase) {
        match c {
            SelectCase::Send { chan, val, body, .. } => { self.expr(chan); self.expr(val); self.blok(body); }
            SelectCase::Recv { names, is_decl, chan, body, .. } => {
                self.expr(chan);
                for n in names { if *is_decl { self.ikat(n) } else { self.sebut(n) } }
                self.blok(body);
            }
            SelectCase::Let { stmt, body, .. } => { self.let_(stmt); self.blok(body); }
        }
    }

    fn jika(&mut self, i: &mut IfStmt) {
        self.dalam(|p| {
            if let Some(s) = &mut i.init { p.stmt(s); }
            p.expr(&mut i.cond);
            p.blok(&mut i.then);
            for (init, cond, blok) in &mut i.else_ifs {
                p.dalam(|p| {
                    if let Some(s) = init { p.stmt(s); }
                    p.expr(cond);
                    p.blok(blok);
                });
            }
            if let Some(b) = &mut i.else_ { p.blok(b); }
        });
    }

    fn lengan(&mut self, arms: &mut [MatchArm]) {
        for a in arms {
            self.dalam(|p| {
                p.pola_setara(&mut a.patterns);
                if let Some(g) = &mut a.guard { p.expr(g); }
                match &mut a.body {
                    MatchBody::Expr(e) => p.expr(e),
                    MatchBody::Block(b) => p.blok(b),
                }
            });
        }
    }

    /// Panjang `[N]T` adalah ekspresi yang boleh menyebut nama.
    fn tipe(&mut self, t: &mut TypeExpr) {
        match t {
            TypeExpr::Array(a) => { self.expr(&mut a.len); self.tipe(&mut a.elem); }
            TypeExpr::Slice(s) => self.tipe(&mut s.elem),
            TypeExpr::Pointer(p) => self.tipe(&mut p.inner),
            TypeExpr::Ownership(o) => self.tipe(&mut o.inner),
            TypeExpr::Map(m) => { self.tipe(&mut m.key); self.tipe(&mut m.val); }
            TypeExpr::Chan(c) => self.tipe(&mut c.elem),
            TypeExpr::Fn(f) => {
                for x in &mut f.params { self.tipe(x); }
                if let Some(r) = &mut f.ret { self.tipe(r); }
            }
            TypeExpr::Tuple(ts) => for x in ts { self.tipe(x); },
            TypeExpr::Named(n) => for x in &mut n.args { self.tipe(x); },
            TypeExpr::Primitive(_) | TypeExpr::Never | TypeExpr::Inferred | TypeExpr::Error(_) => {}
        }
    }

    fn opsi(&mut self, e: &mut Option<Box<Expr>>) {
        if let Some(x) = e { self.expr(x); }
    }

    fn expr(&mut self, e: &mut Expr) {
        match e {
            Expr::Ident(n, _) => self.sebut(n),
            // `alias::nama` dan `::nama` tidak pernah berarti lokal.
            Expr::Literal(..) | Expr::PathExpr { .. } | Expr::Error(_) => {}
            Expr::Cast { expr, ty, .. } => { self.expr(expr); self.tipe(ty); }
            Expr::Unary { expr, .. } | Expr::Field { obj: expr, .. } | Expr::Await { expr, .. }
            | Expr::Propagate { expr, .. } | Expr::Recv { chan: expr, .. } => self.expr(expr),
            Expr::Binary { lhs, rhs, .. } | Expr::Pipe { lhs, rhs, .. }
            | Expr::Index { obj: lhs, idx: rhs, .. } | Expr::Send { chan: lhs, val: rhs, .. }
            | Expr::ArrayRepeat { elem: lhs, count: rhs, .. } => { self.expr(lhs); self.expr(rhs); }
            Expr::Ternary { cond, then, else_, .. } => { self.expr(cond); self.expr(then); self.expr(else_); }
            Expr::Method { obj, args, .. } | Expr::Call { func: obj, args, .. } => {
                self.expr(obj);
                for a in args { self.expr(a); }
            }
            Expr::Slice { obj, lo, hi, .. } => { self.expr(obj); self.opsi(lo); self.opsi(hi); }
            Expr::Closure { params, ret, body, .. } => self.dalam(|p| {
                p.param(params);
                if let Some(t) = ret { p.tipe(t); }
                p.expr(Arc::make_mut(body));
            }),
            Expr::Block(b) => self.blok(b),
            Expr::Struct { fields, spread, .. } => {
                for f in fields { self.expr(&mut f.value); }
                self.opsi(spread);
            }
            Expr::Array { elems, .. } | Expr::Tuple { elems, .. } => for x in elems { self.expr(x); },
            Expr::Range { lo, hi, .. } => { self.opsi(lo); self.opsi(hi); }
            Expr::MakeChan { ty, cap, .. } => { self.tipe(ty); self.opsi(cap); }
            Expr::Match { scrutinee, arms, .. } => { self.expr(scrutinee); self.lengan(arms); }
            Expr::If(i) => self.jika(i),
            Expr::Template { parts, .. } => for p in parts {
                if let TemplatePart::Expr(x) = p { self.expr(x); }
            },
        }
    }
}

#[cfg(test)]
mod uji {
    use super::*;

    fn olahan(src: &str) -> String {
        let sf = crate::lexer::SourceFile { id: 0, name: "uji".into(), src: src.into() };
        let (mut f, g) = parse(crate::lexer::lex(&sf).ok().unwrap(), false);
        assert!(g.is_empty());
        olah(&mut f);
        format!("{:?}", f.items)
    }

    #[test]
    fn tanpa_nama_ganda_tidak_disentuh() {
        assert!(!olahan("package main\npub fn main() { let v = 1\n for i in 0..v { wok(i) } }\n").contains(PENANDA));
    }

    #[test]
    fn sisi_kanan_membaca_nama_lama() {
        let t = olahan("package main\npub fn main() { let v = 1\n let v = v + 2\n wok(v) }\n");
        let baru = format!("{:?}", format!("v{}1", PENANDA));
        // Dideklarasikan sekali dan disebut sekali; `v + 2` tetap menunjuk yang lama.
        assert_eq!(t.matches(baru.as_str()).count(), 2, "{}", t);
    }

    #[test]
    fn varian_dan_self_bukan_pengikat() {
        let t = olahan("package main\nstruct S { n: int }\nimpl S { fn a(self) -> int { let f = |x| self.n + x\n return f(1) } }\n\
                        pub fn main() { match Some(1) { None => wok(0), Some(q) => wok(q) }\n match Some(2) { None => wok(1), _ => wok(2) } }\n");
        assert!(!t.contains(&format!("None{}", PENANDA)) && !t.contains(&format!("self{}", PENANDA)));
    }
}
