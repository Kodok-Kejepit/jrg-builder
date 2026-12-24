// src/llvm/codegen_statis.rs — kondisi `if` yang jawabannya sudah pasti saat kompilasi.
// Fungsi tanpa anotasi diturunkan per susunan tipe argumen, jadi di satu instans `typeof(x) == "string"`
// sudah pasti; cabang yang tidak mungkin diambil tidak diturunkan (isinya bisa tidak sah untuk tipe itu).

use crate::parser::*;

use super::codegen::Codegen;
use super::types::JrgType;
use super::sema::TypeSubst;

/// Kunci `lokal` untuk alias `let t = typeof(x)`: tipe `x` disimpan di bawah `ALIAS_TYPEOF + "t"`.
/// Jawaban `nama_typeof_statis` untuk nilai fungsi: keluarganya pasti, namanya (`function`/`closure`) belum.
const KELUARGA_FN: &str = "\u{1}fungsi";

/// Nilai bertag dijawab saat jalan (tag); nilai fungsi cuma keluarganya (ada/tidaknya lingkungan saat jalan).
fn nama_statis(t: &JrgType) -> Option<String> {
    match t {
        JrgType::Any | JrgType::Never => None,
        JrgType::Fn(..) => Some(KELUARGA_FN.to_string()),
        JrgType::Kotak(d) if matches!(**d, JrgType::Any) => None,
        JrgType::Kotak(d) if matches!(**d, JrgType::Fn(..)) => Some(KELUARGA_FN.to_string()),
        lain => Some(lain.nama_typeof()),
    }
}

pub(crate) const ALIAS_TYPEOF: &str = "\u{1}typeof ";

impl Codegen {
    /// `typeof` di sini memang bawaan: tidak dibayangi lokal maupun fungsi milik program.
    /// `panik` yang dipanggil adalah bawaan (tidak dibayangi fungsi/closure program) — cuma itu yang menyimpang.
    pub(crate) fn panik_bawaan(&self, ada_lokal: &dyn Fn(&str) -> bool) -> bool {
        !ada_lokal("panik") && self.cari_fn_bersarang("panik").is_none()
            && !self.tables.functions.contains_key(&self.k("panik"))
            && !self.tables.extern_desk.contains_key("panik")
    }

    fn typeof_bawaan(&self, ada_lokal: &dyn Fn(&str) -> bool) -> bool {
        !ada_lokal("typeof") && self.cari_fn_bersarang("typeof").is_none()
            && !self.tables.functions.contains_key(&self.k("typeof"))
            && !self.tables.extern_desk.contains_key("typeof")
    }

    /// `Some(b)` kalau `e` pasti bernilai `b`; `tipe` menjawab tipe statis sebuah nama lokal.
    pub(crate) fn kondisi_statis(&self, e: &Expr, tipe: &dyn Fn(&str) -> Option<JrgType>) -> Option<bool> {
        match e {
            Expr::Unary { op: UnaryOp::Not, expr, .. } => self.kondisi_statis(expr, tipe).map(|b| !b),
            // Ruas kanan cuma dilipat kalau ruas kiri sudah memutuskan atau ikut pasti.
            Expr::Binary { op: BinaryOp::And, lhs, rhs, .. } => match self.kondisi_statis(lhs, tipe)? {
                false => Some(false),
                true => self.kondisi_statis(rhs, tipe),
            },
            Expr::Binary { op: BinaryOp::Or, lhs, rhs, .. } => match self.kondisi_statis(lhs, tipe)? {
                true => Some(true),
                false => self.kondisi_statis(rhs, tipe),
            },
            Expr::Binary { op: op @ (BinaryOp::Eq | BinaryOp::Ne), lhs, rhs, .. } => {
                let (nama, lit) = match (self.nama_typeof_statis(lhs, tipe), teks_literal(rhs)) {
                    (Some(n), Some(l)) => (n, l),
                    _ => (self.nama_typeof_statis(rhs, tipe)?, teks_literal(lhs)?),
                };
                // Nilai fungsi: `function`/`closure`/`native_fn`/`enum_ctor:..` baru pasti saat jalan, nama lain pasti tidak.
                if nama == KELUARGA_FN {
                    let fungsi = matches!(lit, "function" | "closure" | "native_fn") || lit.starts_with("enum_ctor:");
                    return if fungsi { None } else { Some(*op == BinaryOp::Ne) };
                }
                Some((nama == lit) == (*op == BinaryOp::Eq))
            }
            _ => None,
        }
    }

    /// Jawaban `typeof(nama)` kalau sudah pasti dari tipe statis nama itu.
    fn nama_typeof_statis(&self, e: &Expr, tipe: &dyn Fn(&str) -> Option<JrgType>) -> Option<String> {
        // `t` dari `let t = typeof(x)` yang jawabannya pasti: `tipe` menjawab tipe `x` di kunci `ALIAS_TYPEOF + "t"`.
        if let Expr::Ident(n, _) = e { return tipe(&format!("{}{}", ALIAS_TYPEOF, n)).and_then(|t| nama_statis(&t)); }
        let Expr::Call { func, args, .. } = e else { return None };
        let Expr::Ident(f, _) = &**func else { return None };
        if f != "typeof" || args.len() != 1 || !self.typeof_bawaan(&|n| tipe(n).is_some()) { return None; }
        let Expr::Ident(n, _) = &args[0] else { return None };
        let t = tipe(n)?;
        // `var x: T` tanpa nilai awal yang dijaga saat jalan: pembacaannya bisa gagal, jadi tidak dilipat (AGI-20261202-12).
        if self.lookup_local(n).is_some_and(|(p, _)| self.bendera_isi.contains_key(&p)) { return None; }
        nama_statis(&t)
    }

    /// Badan `decl` untuk tipe argumen `subst` pasti `panik` sebelum apa pun lain (`_wajib_fungsi(.., 5)`: `let t =
    /// typeof(v)` lalu `if t != "function" { panik(..) }`). Penelusurnya sempit: cuma `let` alias `typeof`, `if` statis,
    /// dan `panik` bawaan; bentuk lain menyerah (`false`).
    pub(crate) fn selalu_panik(&self, decl: &FnDecl, subst: &TypeSubst) -> bool {
        let FnBody::Block(b) = &*decl.body else { return false };
        let mut lokal = super::infer::Lokal::new();
        for (i, p) in decl.params.iter().enumerate() {
            let Pattern::Ident { name, .. } = &p.pattern else { continue };
            let t = self.tipe_dari_anotasi(&p.ty, subst).or_else(|| subst.get(&format!("$param{}", i)).cloned());
            if let Some(t) = t { lokal.insert(name.clone(), t); }
        }
        if !self.panik_bawaan(&|n| lokal.contains_key(n)) { return false; }
        let panik = |e: &Expr| matches!(e, Expr::Call { func, .. } if matches!(&**func, Expr::Ident(n, _) if n == "panik"));
        for s in &b.stmts {
            match s {
                Stmt::Let(l) if !l.is_mut => {
                    let Pattern::Ident { name, .. } = &l.pattern else { return false };
                    let Expr::Call { args, .. } = &*l.init else { return false };
                    if self.nama_typeof_statis(&l.init, &|n| lokal.get(n).cloned()).is_none() { return false; }
                    let Some(Expr::Ident(x, _)) = args.first() else { return false };
                    let t = lokal[x].clone();
                    lokal.insert(format!("{}{}", ALIAS_TYPEOF, name), t);
                }
                Stmt::Expr(e) if panik(e) => return true,
                _ => {
                    let i = match s { Stmt::If(i) => i, Stmt::Expr(e) => match &**e { Expr::If(i) => i, _ => return false }, _ => return false };
                    if i.init.is_some() { return false; }
                    match self.cabang_statis(i, &lokal) {
                        // Cabang pasti yang isinya CUMA `panik`: `return` di mana pun di dalamnya berarti bisa KEMBALI.
                        Some(Some(blok)) => return match (blok.tail.as_deref(), blok.stmts.as_slice()) {
                            (Some(t), []) => panik(t),
                            (None, [Stmt::Expr(t)]) => panik(t),
                            _ => false,
                        },
                        Some(None) => {}
                        None => return false,
                    }
                }
            }
        }
        b.tail.as_deref().is_some_and(panik)
    }

    pub(crate) fn nama_typeof_statis_kini(&self, e: &Expr) -> Option<String> {
        self.nama_typeof_statis(e, &|n| self.tipe_lokal_kini(n))
    }

    /// Kondisi statis dengan tipe dari lokal yang sedang terlihat di codegen.
    pub(crate) fn kondisi_statis_kini(&self, e: &Expr) -> Option<bool> {
        self.kondisi_statis(e, &|n| self.tipe_lokal_kini(n))
    }

    /// Tipe lokal yang sedang terlihat; kunci `ALIAS_TYPEOF` dijawab dari `typeof_lokal` tempat lokal itu.
    fn tipe_lokal_kini(&self, n: &str) -> Option<JrgType> {
        match n.strip_prefix(ALIAS_TYPEOF) {
            Some(a) => self.lookup_local(a).and_then(|(p, _)| self.typeof_lokal.get(&p).cloned()),
            None => self.lookup_local(n).map(|(_, t)| t),
        }
    }
}

/// Blok yang berakhir `return` atau `panik(..)`: tidak pernah jatuh ke ujungnya. `panik` diturunkan
/// dengan blok mati sesudahnya, jadi cabang pasti yang menyimpang harus diakhiri pemanggilnya.
pub(crate) fn blok_menyimpang(b: &Block) -> bool {
    let panik = |e: &Expr| matches!(e, Expr::Call { func, .. } if matches!(&**func, Expr::Ident(n, _) if n == "panik"));
    match (b.tail.as_deref(), b.stmts.last()) {
        (Some(t), _) => panik(t),
        (None, Some(Stmt::Return(_))) => true,
        (None, Some(Stmt::Expr(e))) => panik(e),
        _ => false,
    }
}

fn teks_literal(e: &Expr) -> Option<&str> {
    match e {
        Expr::Literal(LitKind::Str(s), _) | Expr::Literal(LitKind::RawStr(s), _) => Some(s),
        _ => None,
    }
}
