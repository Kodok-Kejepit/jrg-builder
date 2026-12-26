// src/llvm/infer.rs — llvm/infer.rs — menyimpulkan tipe return fungsi yang tidak beranotasi.

use std::collections::HashMap;

use crate::parser::*;

use super::codegen::Codegen;
use super::sema::{resolve_type_expr, TypeResolveCtx, TypeSubst};
use super::types::JrgType;

/// Segmen sebuah jalur tanpa penanda bawaan: `::dict::from_pairs` dibaca `dict::from_pairs`.
pub(crate) fn tanpa_awalan_bawaan(segments: &[String]) -> &[String] {
    match segments.first() {
        Some(s) if s.is_empty() => &segments[1..],
        _ => segments,
    }
}

// Dipecah ke dua berkas tetangga; `pub use` menjaga jalur `infer::X` yang
// sudah dipakai pemanggilnya tetap persis seperti sebelumnya.
pub use super::infer_tumbuh::*;

/// Kunci titipan di tabel lokal penyimpul: tipe sebuah lokal yang tumbuh (`$` tak bisa ditulis).
const AWALAN_TUMBUH: &str = "$tumbuh:";
pub use super::infer_bentrok::*;

/// Tipe variabel lokal yang sudah terbaca selama penelusuran.
pub type Lokal = HashMap<String, JrgType>;

/// Kunci `Lokal` untuk lokal yang diisi panggilan rekursif (`let r = f(..)` di dalam `f`).
const AWALAN_REKURSI: &str = "\u{2}rekursi ";

impl Codegen {
    /// Tipe return `decl`, disimpulkan dari badannya. `None` = tidak yakin.
    pub fn simpulkan_tipe_return(&self, decl: &FnDecl, subst: &TypeSubst) -> Option<JrgType> {
        self.simpulkan_tipe_return_dgn(decl, subst, &[])
    }

    /// Sama, dengan lokal yang sudah diketahui lebih dulu.
    pub fn simpulkan_tipe_return_dgn(
        &self, decl: &FnDecl, subst: &TypeSubst, awal: &[(String, JrgType)],
    ) -> Option<JrgType> {
        // `fn f() = e` dibaca sebagai blok berekor `e`; dulu tidak tersimpulkan sama sekali (nilainya "dibuang").
        let blok_ekspr;
        let body = match &*decl.body {
            FnBody::Block(b) => b,
            FnBody::Expr(e) => {
                blok_ekspr = crate::parser::Block { stmts: vec![], tail: Some(e.clone()), span: e.span() };
                &blok_ekspr
            }
            FnBody::Abstrak => return None,
        };

        let mut lokal = Lokal::new();
        // `var` tingkat modul dulu: parameter dan tangkapan boleh membayanginya,
        // jadi keduanya ditulis SESUDAH ini.
        for (n, (_, t)) in &self.var_global {
            lokal.insert(n.clone(), t.clone());
        }
        for (n, t) in awal {
            lokal.insert(n.clone(), t.clone());
        }
        for (i, p) in decl.params.iter().enumerate() {
            let Some(nama) = pola_nama(&p.pattern) else { continue };
            // Dua sumber tipe parameter, dan yang kedua yang penting:
            let t = self.tipe_dari_anotasi(&p.ty, subst)
                .or_else(|| subst.get(&format!("$param{}", i)).cloned())
                .or_else(|| subst.get(&format!("$arrparam{}", i)).cloned()
                    .map(|elem| JrgType::Slice(Box::new(elem))));
            // Tipe yang tidak diketahui tetap membayangi `var` modul bernama sama.
            match t { Some(t) => { lokal.insert(nama, t); } None => { lokal.remove(&nama); } }
        }

        // `?` mengikat tipe galat fungsi ini ke tipe galat operandnya — itu aturan
        // bahasanya, bukan tebakan.
        let subst_ralat;
        let subst = match self.ralat_dari_propagasi(body, &lokal, subst) {
            Some(e) => {
                let mut m = subst.clone();
                m.insert("$ralat".to_string(), e);
                subst_ralat = m;
                &subst_ralat
            }
            None => subst,
        };

        // Closure melihat tangkapan dan `var` modul, sama dengan saat badannya diturunkan (`pancarkan_closure`).
        let benih = if decl.name == "$closure" { lokal.clone() } else { Lokal::new() };
        // Yang dikenal penentu lokal berganti sama dengan di `codegen_fungsi`: parameter, dan untuk closure tangkapannya.
        let mut dikenal = benih.clone();
        for (i, p) in decl.params.iter().enumerate() {
            let Some(n) = pola_nama(&p.pattern) else { continue };
            let t = self.tipe_dari_anotasi(&p.ty, subst).or_else(|| subst.get(&format!("$param{}", i)).cloned());
            if let Some(t) = t { dikenal.insert(n, t); }
        }
        let berganti = self.lokal_berganti_disimpul(body, subst, &dikenal);
        for (n, t) in self.lokal_yang_tumbuh(decl, subst, benih).into_iter().chain(berganti) {
            lokal.insert(format!("{}{}", AWALAN_TUMBUH, n), t);
        }
        let mut ketemu: Option<JrgType> = None;
        self.telusuri_blok(body, &mut lokal, subst, &mut ketemu, &decl.name);
        ketemu
    }

    /// Tipe galat dari operand `?` pertama yang bertipe `Result` di sebuah badan.
    pub(crate) fn ralat_dari_propagasi(
        &self, b: &Block, lokal: &Lokal, subst: &TypeSubst,
    ) -> Option<JrgType> {
        use crate::parser::Expr;
        fn cari(b: &Block, keluar: &mut Vec<Expr>) {
            fn e(x: &Expr, keluar: &mut Vec<Expr>) {
                if let Expr::Propagate { expr, .. } = x { keluar.push((**expr).clone()); }
                match x {
                    Expr::Propagate { expr, .. } | Expr::Unary { expr, .. }
                    | Expr::Cast { expr, .. } => e(expr, keluar),
                    Expr::Binary { lhs, rhs, .. } => { e(lhs, keluar); e(rhs, keluar); }
                    Expr::Call { func, args, .. } => { e(func, keluar); for a in args { e(a, keluar) } }
                    Expr::Method { obj, args, .. } => { e(obj, keluar); for a in args { e(a, keluar) } }
                    Expr::Block(bb) => cari(bb, keluar),
                    _ => {}
                }
            }
            for s in &b.stmts {
                match s {
                    crate::parser::Stmt::Let(l) => e(&l.init, keluar),
                    crate::parser::Stmt::Expr(x) => e(x, keluar),
                    crate::parser::Stmt::Return(r) => { for x in &r.values { e(x, keluar) } }
                    _ => {}
                }
            }
            if let Some(t) = &b.tail { e(t, keluar); }
        }
        let mut kandidat = Vec::new();
        cari(b, &mut kandidat);
        for k in kandidat {
            if let Some(JrgType::Enum(n)) = self.tipe_ekspresi(&k, lokal, subst, "") {
                if let Some((_, e)) = self.result_args.get(&n) {
                    return Some(e.clone());
                }
            }
        }
        None
    }

    /// Tipe variabel PERTAMA sebuah `for … in …`.
    pub(crate) fn tipe_var_loop_pertama(
        &self, iter: &Expr, lokal: &Lokal, subst: &TypeSubst, nama_diri: &str,
    ) -> Option<JrgType> {
        // Rentang (`0..n`, `range(..)`) selalu bulat; yang lain tak terbaca bisa kunci dict (teks) atau
        // indeks (bulat) — tidak ditebak.
        let rentang = match iter {
            Expr::Range { .. } => true,
            Expr::Call { func, .. } => matches!(&**func, Expr::Ident(n, _) if n == "range" || n == "range_inclusive"),
            _ => false,
        };
        if rentang { return Some(JrgType::int_bawaan()); }
        match self.tipe_ekspresi(iter, lokal, subst, nama_diri)? {
            JrgType::Dict(_) | JrgType::DictCampur(_) => Some(JrgType::Str),
            // Nilai bertag diiterasi sebagai array (penurunnya membukanya begitu): indeks bulat.
            _ => Some(JrgType::int_bawaan()),
        }
    }

    pub(crate) fn tipe_dari_anotasi(&self, te: &TypeExpr, subst: &TypeSubst) -> Option<JrgType> {
        if matches!(te, TypeExpr::Inferred) { return None; }
        let ctx = TypeResolveCtx { tables: &self.tables, subst };
        let t = resolve_type_expr(te, &ctx).ok()?;
        // Anotasi cuma MENAMAI `Option<..>`/`Result<..>`; yang tata letaknya belum ada dicatat untuk `wujudkan_opsi`
        // (#1552: `tangkap(|| f(1))` dengan `f -> Option<[]int>`, "enum tidak dikenal").
        if self.memuat_enum_baru(&t) {
            self.anotasi_tertunda.borrow_mut().entry(t.mangle_frag()).or_insert_with(|| (te.clone(), subst.clone()));
        }
        Some(t)
    }

    fn memuat_enum_baru(&self, t: &JrgType) -> bool {
        match t {
            JrgType::Enum(n) => !self.types.enums.contains_key(n),
            JrgType::Slice(e) | JrgType::Array(e, _) | JrgType::Dict(e) => self.memuat_enum_baru(e),
            JrgType::Tuple(ts) => ts.iter().any(|t| self.memuat_enum_baru(t)),
            _ => false,
        }
    }

    /// Telusuri satu blok, mencatat lokal dan mengumpulkan kandidat tipe.
    pub(crate) fn telusuri_blok(
        &self,
        b: &Block,
        lokal: &mut Lokal,
        subst: &TypeSubst,
        ketemu: &mut Option<JrgType>,
        nama_diri: &str,
    ) {
        for s in &b.stmts {
            self.telusuri_stmt(s, lokal, subst, ketemu, nama_diri);
            if self.sisa_mati(s, lokal) { return; }
        }
        // Ekor blok fungsi juga menghasilkan nilai return.
        if let Some(t) = &b.tail {
            if let Some(ty) = self.tipe_ekspresi(t, lokal, subst, nama_diri) {
                pilih(ketemu, ty);
            }
        }
    }

    /// Badan perulangan: ekornya bukan nilai kembalian fungsi, jadi cuma pernyataannya yang ditelusuri.
    fn telusuri_ulang(&self, b: &Block, lokal: &mut Lokal, subst: &TypeSubst, ketemu: &mut Option<JrgType>, nama_diri: &str) {
        for s in &b.stmts {
            self.telusuri_stmt(s, lokal, subst, ketemu, nama_diri);
            if self.sisa_mati(s, lokal) { return; }
        }
    }

    /// Cabang `if` yang pasti diambil menurut tipe statis (`typeof(x) == ".."`): `Some(None)` = tidak ada.
    pub(crate) fn cabang_statis<'a>(&self, i: &'a IfStmt, lokal: &Lokal) -> Option<Option<&'a Block>> {
        let tipe = |n: &str| lokal.get(n).cloned();
        if self.kondisi_statis(&i.cond, &tipe)? { return Some(Some(&i.then)); }
        for (init, c, b) in &i.else_ifs {
            if init.is_some() { return None; }
            if self.kondisi_statis(c, &tipe)? { return Some(Some(b)); }
        }
        Some(i.else_.as_ref())
    }

    /// Pernyataan ini `if` yang pasti mengambil cabang yang selalu `return`: sisa bloknya mati.
    fn sisa_mati(&self, s: &Stmt, lokal: &Lokal) -> bool {
        let i = match s { Stmt::If(i) => i, Stmt::Expr(e) => match &**e { Expr::If(i) => i, _ => return false }, _ => return false };
        // `return` atau `panik(..)` di ujung cabang yang pasti diambil: blok sesudahnya tidak tercapai.
        matches!(self.cabang_statis(i, lokal), Some(Some(b)) if super::codegen_statis::blok_menyimpang(b)
            && self.panik_bawaan(&|n| lokal.contains_key(n)))
    }

    pub(crate) fn telusuri_stmt(
        &self,
        s: &Stmt,
        lokal: &mut Lokal,
        subst: &TypeSubst,
        ketemu: &mut Option<JrgType>,
        nama_diri: &str,
    ) {
        match s {
            Stmt::Let(l) => {
                let t = self.tipe_dari_anotasi(&l.ty.clone().unwrap_or(TypeExpr::Inferred), subst)
                    .or_else(|| self.tipe_ekspresi(&l.init, lokal, subst, nama_diri));
                match (pola_nama(&l.pattern), t) {
                    (Some(nama), Some(t)) => { lokal.insert(nama, t); }
                    // `let r = f(..)` di dalam `f`: tipenya tipe kembalian `f` sendiri (lihat `Stmt::Return`).
                    (Some(nama), None) if self.dari_rekursi(&l.init, lokal, nama_diri) => {
                        lokal.insert(format!("{}{}", AWALAN_REKURSI, nama), JrgType::Never);
                    }
                    (Some(nama), None) => { lokal.remove(&nama); }
                    _ => {}
                }
            }
            Stmt::Var(v) => {
                // Lokal yang tumbuh bertipe hasil analisisnya, bukan tipe nilai awalnya.
                let t = self.tipe_dari_anotasi(&v.ty.clone().unwrap_or(TypeExpr::Inferred), subst)
                    .or_else(|| lokal.get(&format!("{}{}", AWALAN_TUMBUH, v.name)).cloned())
                    .or_else(|| v.init.as_ref().and_then(|e| self.tipe_ekspresi(e, lokal, subst, nama_diri)))
                    // `var x = None` tanpa anotasi: penurunannya `Option<any>` (diisi `Some(..)` apa pun belakangan),
                    // jadi `return x` tersimpulkan sama — dulu tak terbaca dan nilainya ditolak sebagai "dibuang".
                    .or_else(|| v.init.as_deref().filter(|e| match e {
                        Expr::Ident(n, _) => n == "None",
                        Expr::PathExpr { segments, .. } => segments.len() == 2 && segments[0] == "Option" && segments[1] == "None",
                        _ => false,
                    }).map(|_| {
                        let nama = crate::llvm::mangle::mangle_option(&JrgType::Any);
                        self.opsi_tertunda.borrow_mut().insert(nama.clone(), JrgType::Any);
                        JrgType::Enum(nama)
                    }));
                // `var v = nil` tanpa anotasi: tempatnya bertag di penurun (`codegen_var`), jadi di sini juga — dulu
                // `nil`, dan `[v, x]` sesudah `v = "a"` bertabrakan (std/yaml).
                let t = match t {
                    Some(JrgType::Nil) if v.ty.is_none() => Some(JrgType::Any),
                    lain => lain,
                };
                match t { Some(t) => { lokal.insert(v.name.clone(), t); } None => { lokal.remove(&v.name); } }
            }
            Stmt::ShortDecl(sd) => {
                // Dihitung sebelum namanya dibayangi: `G := G + 1` membaca `G` yang lama.
                let tipe_sd = sd.values.first().and_then(|v| self.tipe_ekspresi(v, lokal, subst, nama_diri));
                for n in &sd.names { lokal.remove(n); }
                // Bentuk jamak (`a, b := f()`) dilewati: memecah tuple hasil
                // panggilan ke nama-namanya butuh tahu bentuk tuple-nya, dan
                // menebak salah satu nama saja akan mencatat tipe yang keliru.
                if sd.names.len() == 1 && sd.values.len() == 1 {
                    if let Some(t) = tipe_sd {
                        lokal.insert(sd.names[0].clone(), t);
                    }
                }
            }
            Stmt::Return(r) => {
                // `return` telanjang mengembalikan Unit; ia tidak memberi
                // informasi apa pun, jadi tidak mengubah kandidat.
                if r.values.is_empty() { return; }

                // Return multi-nilai membentuk tuple — bentuk yang sama
                // dengan yang dipakai `codegen_return`, jadi kesimpulan di
                // sini tidak bisa berbeda dari yang nanti dihasilkan.
                let mut bagian = Vec::with_capacity(r.values.len());
                for e in &r.values {
                    match self.tipe_ekspresi(e, lokal, subst, nama_diri) {
                        Some(t) => bagian.push(t),
                        // Tak terbaca KARENA rekursi (`return -f(b, a)`, `return -r` dengan `r = f(..)`): nilainya
                        // bertipe kembalian `f` sendiri, jadi `return` lain yang menentukan (golongan N).
                        None if self.dari_rekursi(e, lokal, nama_diri) => return,
                        None => {
                            // Ada `return <expr>` yang tipenya tidak terbaca.
                            // Menganggapnya Unit akan salah, dan memilih
                            // kandidat lain juga salah. Gugurkan.
                            *ketemu = Some(JrgType::Never);
                            return;
                        }
                    }
                }
                let ty = if bagian.len() == 1 {
                    bagian.pop().expect("baru diperiksa tidak kosong")
                } else {
                    JrgType::Tuple(bagian)
                };
                pilih(ketemu, ty);
            }
            Stmt::Block(b) => self.telusuri_blok(b, lokal, subst, ketemu, nama_diri),
            Stmt::If(i) if self.cabang_statis(i, lokal).is_some() => {
                if let Some(Some(b)) = self.cabang_statis(i, lokal) {
                    self.telusuri_blok(b, lokal, subst, ketemu, nama_diri);
                }
            }
            Stmt::If(i) => {
                self.telusuri_blok(&i.then, lokal, subst, ketemu, nama_diri);
                for (_, _, blk) in &i.else_ifs {
                    self.telusuri_blok(blk, lokal, subst, ketemu, nama_diri);
                }
                if let Some(e) = &i.else_ { self.telusuri_blok(e, lokal, subst, ketemu, nama_diri); }
            }
            Stmt::While(w) => self.telusuri_ulang(&w.body, lokal, subst, ketemu, nama_diri),
            Stmt::Loop(l) => self.telusuri_ulang(&l.body, lokal, subst, ketemu, nama_diri),
            Stmt::For(f) => match f {
                ForStmt::Classic { body, .. } =>
                    self.telusuri_ulang(body, lokal, subst, ketemu, nama_diri),
                ForStmt::Range { vars, iter, body, .. } => {
                    // Variabel loop DIIKAT sebelum badannya ditelusuri.
                    for (k, nama) in vars.iter().enumerate() {
                        let t = if k == 0 {
                            match self.tipe_var_loop_pertama(iter, lokal, subst, nama_diri) {
                                Some(t) => t,
                                None => { lokal.remove(nama); continue }
                            }
                        } else {
                            match self.tipe_ekspresi(iter, lokal, subst, nama_diri) {
                                Some(JrgType::Array(e, _)) | Some(JrgType::Slice(e)) => *e,
                                Some(JrgType::Str) => JrgType::Rune,
                                // `for k, v in d`: yang pertama kunci,
                                // yang kedua NILAINYA.
                                Some(JrgType::Dict(v)) => *v,
                                Some(JrgType::DictCampur(_)) => JrgType::Any,
                                _ => continue,
                            }
                        };
                        lokal.insert(nama.clone(), t);
                    }
                    self.telusuri_ulang(body, lokal, subst, ketemu, nama_diri)
                }
            },
            Stmt::Match(m) => {
                for arm in &m.arms {
                    match &arm.body {
                        MatchBody::Block(b) => self.telusuri_blok(b, lokal, subst, ketemu, nama_diri),
                        MatchBody::Expr(_) => {}
                    }
                }
            }
            // `if`/`match` di posisi pernyataan diurai jadi `Stmt::Expr`: `return` di dalamnya
            // ikut dihitung, ekornya tidak (itu bukan nilai kembalian).
            Stmt::Expr(e) => match &**e {
                Expr::If(i) if self.cabang_statis(i, lokal).is_some() => {
                    if let Some(Some(b)) = self.cabang_statis(i, lokal) {
                        self.telusuri_ulang(b, lokal, subst, ketemu, nama_diri);
                    }
                }
                Expr::If(i) => {
                    self.telusuri_ulang(&i.then, lokal, subst, ketemu, nama_diri);
                    for (_, _, b) in &i.else_ifs { self.telusuri_ulang(b, lokal, subst, ketemu, nama_diri); }
                    if let Some(b) = &i.else_ { self.telusuri_ulang(b, lokal, subst, ketemu, nama_diri); }
                }
                Expr::Block(b) => self.telusuri_ulang(b, lokal, subst, ketemu, nama_diri),
                _ => {}
            },
            _ => {}
        }
    }

    /// Tipe sebuah ekspresi, sejauh bisa dipastikan tanpa menurunkannya.
    /// `e` menyebut panggilan ke fungsi yang sedang disimpulkan, atau lokal yang diisi darinya.
    fn dari_rekursi(&self, e: &Expr, lokal: &Lokal, nama_diri: &str) -> bool {
        let diri = nama_diri.strip_prefix('\u{0}').unwrap_or(nama_diri);
        if diri.is_empty() || lokal.contains_key(diri) { return false; }
        // Method juga (`-self.beda(b, a)`): namanya tidak termasuk nama yang disebut, jadi dicari di bentuk pohonnya.
        crate::interpreter::capture::names_mentioned(e).iter()
            .any(|n| n == diri || lokal.contains_key(&format!("{}{}", AWALAN_REKURSI, n)))
            || format!("{:?}", e).contains(&format!("method: {:?}", diri))
    }

    pub(crate) fn tipe_ekspresi(
        &self,
        e: &Expr,
        lokal: &Lokal,
        subst: &TypeSubst,
        nama_diri: &str,
    ) -> Option<JrgType> {
        match e {
            Expr::Literal(LitKind::Int(_, l), _) => Some(JrgType::dari_label(*l)),
            Expr::Literal(LitKind::Float(_, _), _) => Some(JrgType::pecahan_bawaan()),
            Expr::Literal(LitKind::Bool(_), _) => Some(JrgType::Bool),
            Expr::Literal(LitKind::Rune(_), _) => Some(JrgType::Rune),
            Expr::Literal(LitKind::Str(_), _) | Expr::Literal(LitKind::RawStr(_), _) => Some(JrgType::Str),
            Expr::Literal(LitKind::Nil, _) => Some(JrgType::Nil),

            Expr::Ident(n, _) => lokal.get(n).cloned()
                // Sebuah NAMA FUNGSI juga sebuah nilai. Tanpa lengan ini,
                // `var fs = []` yang diisi fungsi bernama tidak bisa
                // menyimpulkan tipe elemennya.
                .or_else(|| self.tipe_fungsi_bernama(n, subst)),

            // Closure: tipe parameter dari anotasinya, tipe hasil dari badannya lewat
            // penyimpul yang sama.
            Expr::Closure { params, body, span, .. } => {
                // Parameter tanpa anotasi boleh datang dari rantai yang dititipkan
                // pembuatnya — itulah `|b|` di `let luar = |a| { return |b| { return a + b } …
                let mut ps = Vec::with_capacity(params.len());
                for (i, p) in params.iter().enumerate() {
                    let t = match self.tipe_dari_anotasi(&p.ty, subst) {
                        Some(t) => t,
                        None => subst.get(&format!("$rantai0param{}", i))?.clone(),
                    };
                    ps.push(t);
                }
                // Badannya dilihat satu tingkat lebih dalam.
                let subst_dalam = geser_rantai(subst);
                let subst = &subst_dalam;
                let palsu = crate::parser::FnDecl {
                    vis: crate::parser::Visibility::Private,
                    is_async: false,
                    name: "$closure".to_string(),
                    generics: Default::default(),
                    params: params.clone(),
                    ret_type: None,
                    where_clause: Vec::new(),
                    body: match &**body {
                        Expr::Block(b) => FnBody::Block(b.clone()).into(),
                        lain => FnBody::Block(crate::parser::Block {
                            stmts: Vec::new(),
                            tail: Some(Box::new(lain.clone())),
                            span: *span,
                        }).into(),
                    },
                    span: *span,
                };
                let awal: Vec<(String, JrgType)> =
                    lokal.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                let ret = self.simpulkan_tipe_return_dgn(&palsu, subst, &awal)
                    .or_else(|| match &*palsu.body {
                        FnBody::Block(b) if b.tail.is_none()
                            && !blok_punya_return_bernilai(b) => Some(JrgType::Unit),
                        _ => None,
                    })?;
                Some(JrgType::Fn(ps, Box::new(ret)))
            }

            // `e?` menghasilkan paruh SUKSES-nya. Tanpa lengan ini
            // `let v = r?` tidak menipekan `v`, dan semua yang memakainya
            // ikut gugur.
            Expr::Propagate { expr, .. } => {
                // `r.map_err(f)?`: `map_err` tidak menyentuh paruh sukses yang dibuka `?`.
                let expr = match &**expr {
                    Expr::Method { obj, method, args, .. } if method == "map_err" && args.len() == 1 => obj,
                    _ => expr,
                };
                let JrgType::Enum(n) = self.tipe_ekspresi(expr, lokal, subst, nama_diri)? else {
                    return None;
                };
                self.result_args.get(&n).map(|(t, _)| t.clone())
                    .or_else(|| self.option_args.get(&n).cloned())
            }

            // `{ let x = a; ekor }` (mis. turunan `a |> f`): ekornya, dengan nama `let` sederhana dikenal.
            Expr::Block(b) if b.tail.is_some() => {
                let mut l = lokal.clone();
                for st in &b.stmts {
                    let Stmt::Let(ls) = st else { return None };
                    let Pattern::Ident { name, .. } = &ls.pattern else { return None };
                    let t = self.tipe_ekspresi(&ls.init, &l, subst, nama_diri)?;
                    l.insert(name.clone(), t);
                }
                self.tipe_ekspresi(b.tail.as_deref()?, &l, subst, nama_diri)
            }

            // Gula `f(...v)`/`f(a: 1)` (`::terap*`) atas fungsi bernama: tipe hasil `f` sendiri.
            Expr::Call { func, args, span }
                if matches!(&**func, Expr::PathExpr { segments, .. } if segments.len() == 2 && segments[0].is_empty()
                    && matches!(segments[1].as_str(), "terap" | "terap_bernama"))
                    && matches!(args.first(), Some(Expr::Ident(..))) =>
            {
                let langsung = Expr::Call { func: Box::new(args[0].clone()), args: Vec::new(), span: *span };
                self.tipe_ekspresi(&langsung, lokal, subst, nama_diri)
            }

            // `Option::Some(x)` berkualifikasi: sama dengan `Some(x)`.
            Expr::Call { func, args, .. }
                if args.len() == 1 && matches!(&**func, Expr::PathExpr { segments, .. }
                    if segments.len() == 2 && segments[0] == "Option" && segments[1] == "Some") =>
            {
                let t = self.tipe_ekspresi(&args[0], lokal, subst, nama_diri)?;
                let nama = crate::llvm::mangle::mangle_option(&t);
                self.opsi_tertunda.borrow_mut().insert(nama.clone(), t);
                Some(JrgType::Enum(nama))
            }

            // `Ok(x)` / `Some(x)`: paruh yang tertulis diambil dari argumennya, paruh
            // galatnya dari `$ralat` — yaitu tipe galat yang sudah diikat `?` di badan …
            Expr::Call { func, args, .. }
                if args.len() == 1
                    && matches!(&**func, Expr::Ident(n, _)
                        if matches!(n.as_str(), "Ok" | "Err" | "Some")) =>
            {
                let Expr::Ident(n, _) = &**func else { return None };
                let t = self.tipe_ekspresi(&args[0], lokal, subst, nama_diri)?;
                match n.as_str() {
                    "Ok" => {
                        let e = subst.get("$ralat")?;
                        Some(JrgType::Enum(crate::llvm::mangle::mangle_result(&t, e)))
                    }
                    "Some" => {
                        let nama = crate::llvm::mangle::mangle_option(&t);
                        self.opsi_tertunda.borrow_mut().insert(nama.clone(), t);
                        Some(JrgType::Enum(nama))
                    }
                    "Err" => {
                        // Paruh suksesnya tidak ada di baris ini. Digugurkan,
                        // bukan ditebak.
                        None
                    }
                    _ => None,
                }
            }

            // Template literal selalu string, apa pun isinya — itu memang
            // gunanya. Tanpa lengan ini `t = t + [«${k}=${v}»]` tidak bisa
            // disimpulkan, dan `t` jatuh ke bawaan `array<int>`.
            Expr::Template { .. } => Some(JrgType::Str),

            Expr::Unary { op: UnaryOp::Neg, expr, .. } => self.tipe_ekspresi(expr, lokal, subst, nama_diri),
            Expr::Unary { op: UnaryOp::Not, .. } => Some(JrgType::Bool),
            // `<-ch`: isi channel-nya; channel yang tak pernah dikirimi menjawab nilai bertag (`codegen_recv`).
            Expr::Recv { chan, .. } => match self.tipe_ekspresi(chan, lokal, subst, nama_diri)? {
                JrgType::Chan(e) if *e == JrgType::Never => Some(JrgType::Any),
                JrgType::Chan(e) => Some(*e),
                _ => None,
            },

            Expr::Binary { op, lhs, rhs, .. } => match op {
                BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le
                | BinaryOp::Gt | BinaryOp::Ge | BinaryOp::And | BinaryOp::Or => Some(JrgType::Bool),
                _ => {
                    let kiri = self.tipe_ekspresi(lhs, lokal, subst, nama_diri);
                    let kanan = self.tipe_ekspresi(rhs, lokal, subst, nama_diri);
                    match (&kiri, &kanan) {
                        (Some(a), _) if *op == BinaryOp::Pow && a.is_int()
                            && super::codegen_expr::eksponen_negatif_tertulis(rhs).is_some() => Some(JrgType::pecahan_bawaan()),
                        // Bulat lawan pecahan menjawab pecahan, di sisi mana pun pecahannya.
                        (Some(a), Some(b)) if a.is_int() && b.is_float() => kanan,
                        // Teks di salah satu sisi `+` menyambung tampilan sisi lainnya (`[1] + "z"`, `1 + "x"`);
                        // struct/enum di kiri bisa punya `add` sendiri, nilai bertag ditentukan saat jalan.
                        (Some(a), Some(b)) if *op == BinaryOp::Add && (*a == JrgType::Str || *b == JrgType::Str)
                            && !matches!(a, JrgType::Struct(_) | JrgType::Enum(_) | JrgType::Any)
                            && *b != JrgType::Any => Some(JrgType::Str),
                        // Larik + larik, sama dengan `gabung_biner_nilai`: panjangnya dijumlah, elemen beda panjang diluruhkan.
                        (Some(JrgType::Array(a, n)), Some(JrgType::Array(b, m))) if *op == BinaryOp::Add && a == b =>
                            Some(JrgType::Array(a.clone(), n + m)),
                        (Some(JrgType::Array(a, _) | JrgType::Slice(a)), Some(JrgType::Array(b, _) | JrgType::Slice(b)))
                            if *op == BinaryOp::Add && a != b && super::codegen_any::luruh(a) == super::codegen_any::luruh(b) =>
                            Some(JrgType::Slice(Box::new(super::codegen_any::luruh(a)))),
                        // Vektor SIMD di salah satu sisi: hasilnya vektor itu (`2 * a`).
                        (Some(JrgType::Vektor(n)), _) | (_, Some(JrgType::Vektor(n))) => Some(JrgType::Vektor(n)),
                        // Kiri berupa panggilan yang tak terbaca (`m::dari(1) + 0.5`): hasilnya bisa struct dengan `add`
                        // sendiri, jadi tak terbaca juga — dulu meminjam jenis kanan (`float`), std/desimal.
                        (None, _) if matches!(**lhs, Expr::Call { .. } | Expr::Method { .. }) => None,
                        _ => kiri.or(kanan),
                    }
                }
            },

            Expr::Cast { expr, ty, .. } if super::codegen_konversi::sasaran_alamat(ty) => {
                let operan = self.tipe_ekspresi(expr, lokal, subst, nama_diri);
                Some(super::codegen_konversi::tipe_cast_alamat(expr, operan.as_ref()))
            }
            Expr::Cast { ty, .. } => self.tipe_dari_anotasi(ty, subst),

            Expr::Array { elems, span: _ } => {
                let first = elems.first()?;
                let et = self.tipe_ekspresi(first, lokal, subst, nama_diri)?;
                // Struct/enum/tuple bercampur dengan tipe lain di satu literal: elemennya bertag,
                // sama dengan penurun literalnya (`[k, Pindah::Tetap]`).
                let buram = |t: &JrgType| matches!(t, JrgType::Struct(_) | JrgType::Enum(_) | JrgType::Tuple(_));
                let golongan = |t: &JrgType| match t {
                    JrgType::Array(..) | JrgType::Slice(_) => 1, JrgType::Dict(_) | JrgType::DictCampur(_) => 2, _ => 0 };
                let isi_beda = |a: &JrgType, b: &JrgType| match (a, b) {
                    (JrgType::Array(x, _) | JrgType::Slice(x), JrgType::Array(y, _) | JrgType::Slice(y)) => {
                        let (x, y) = (super::codegen_any::luruh(x), super::codegen_any::luruh(y));
                        x != y && x != JrgType::Never && y != JrgType::Never
                    }
                    _ => false,
                };
                // Varian enum lewat path (`modul::Enum::V(..)`, `Enum::V`): golongannya sudah jelas
                // walau tipe lengkapnya belum terbaca di sini.
                let varian = |e: &Expr| -> Option<JrgType> {
                    let segs = match e {
                        Expr::Call { func, .. } => match &**func { Expr::PathExpr { segments, .. } => segments, _ => return None },
                        Expr::PathExpr { segments, .. } => segments,
                        _ => return None,
                    };
                    let en = segs.get(segs.len().checked_sub(2)?)?;
                    self.tables.enums.contains_key(en).then(|| JrgType::Enum(en.clone()))
                };
                for e in &elems[1..] {
                    match self.tipe_ekspresi(e, lokal, subst, nama_diri).or_else(|| varian(e)) {
                        Some(t) if t != et && (buram(&t) || buram(&et)) =>
                            return Some(JrgType::Array(Box::new(JrgType::Any), elems.len() as u64)),
                        // Teks dan rune (`['a', "b"]`) juga: dua jenis.
                        Some(t) if matches!((&t, &et), (JrgType::Str, JrgType::Rune) | (JrgType::Rune, JrgType::Str)) =>
                            return Some(JrgType::Array(Box::new(JrgType::Any), elems.len() as u64)),
                        // Teks atau rune bersama angka/bool (`[2, "b"]`, `['a', 1.5]`) juga bertag — sama dengan penurunnya.
                        Some(t) if t != et && [&t, &et].iter().any(|x| matches!(x, JrgType::Str | JrgType::Rune))
                            && [&t, &et].iter().any(|x| x.is_numeric() || **x == JrgType::Bool) =>
                            return Some(JrgType::Array(Box::new(JrgType::Any), elems.len() as u64)),
                        // Bulat bersama pecahan (`[x as float, kini]`): bulatnya tetap bulat, jadi bertag.
                        Some(t) if (t.is_int() && et.is_float()) || (t.is_float() && et.is_int()) =>
                            return Some(JrgType::Array(Box::new(JrgType::Any), elems.len() as u64)),
                        // Wadah bersama yang bukan wadah sejenis (`[[1, 2], "z"]`, `[[1], {"a": 1}]`): bertag.
                        Some(t) if golongan(&t) != golongan(&et) && golongan(&t) + golongan(&et) > 0 =>
                            return Some(JrgType::Array(Box::new(JrgType::Any), elems.len() as u64)),
                        // Dua array berisi jenis lain (`[kol, rupa]`, `[]int` dan `[]string`): bertag, seperti penurunnya.
                        Some(t) if golongan(&t) == 1 && golongan(&et) == 1 && isi_beda(&t, &et) =>
                            return Some(JrgType::Array(Box::new(JrgType::Any), elems.len() as u64)),
                        // Dict beda isi (`[dict { a: "x", n: 1 }, dict { a: "y" }]`): dict bernilai bertag, seperti
                        // `satukan_literal` — dulu elemen pertama (`dict<campur>`) memaksa yang lain.
                        Some(t) if golongan(&t) == 2 && golongan(&et) == 2 && t != et =>
                            return Some(JrgType::Array(Box::new(JrgType::Dict(Box::new(JrgType::Any))), elems.len() as u64)),
                        // Elemen tak terbaca (`[str::slice(..), i]`, `[keluar, h[1]]`): bisa jenis lain, jadi literalnya tak
                        // terbaca — bukan disamakan dengan yang pertama (penurun membuatnya bertag, editor lengkap/sorot).
                        None => return None,
                        _ => {}
                    }
                }
                Some(JrgType::Array(Box::new(et), elems.len() as u64))
            }

            Expr::Tuple { elems, .. } if elems.is_empty() => Some(JrgType::Unit),
            Expr::Tuple { elems, .. } => {
                let mut out = Vec::with_capacity(elems.len());
                for el in elems {
                    out.push(self.tipe_ekspresi(el, lokal, subst, nama_diri)?);
                }
                Some(JrgType::Tuple(out))
            }

            Expr::Struct { ty, .. } => self.tipe_dari_anotasi(ty, subst),

            // Method yang tipenya bisa dijawab tanpa menurunkan apa pun.
            Expr::Method { obj, method, args, .. } => {
                let ot = self.tipe_ekspresi(obj, lokal, subst, nama_diri);
                // Method pemakai atas struct MENANG atas nama bawaan, dan tipenya dari
                // ANOTASI-nya (warisan lewat `find_method`). Tanpa anotasi: gugur.
                if let Some(JrgType::Struct(nama)) = &ot {
                    if let Some(m) = self.tables.find_method(nama, method) {
                        return self.tipe_dari_anotasi(m.ret_type.as_ref()?, subst);
                    }
                }
                if let Some(JrgType::Vektor(n)) = &ot {
                    // `v.store(xs, i)` menjawab larik `xs` sendiri.
                    if method == "store" { return self.tipe_ekspresi(args.first()?, lokal, subst, nama_diri); }
                    return super::codegen_simd::tipe_metode_vektor(n, method, None);
                }
                match (method.as_str(), &ot) {
                    ("len", _) | ("byte_len", _) => Some(JrgType::int_bawaan()),
                    // `find`/`index_of` menjawab `Option<int>`, bukan `int`:
                    // `-1` adalah indeks yang SAH di JRG.
                    ("find", Some(JrgType::Str)) | ("index_of", Some(JrgType::Str)) => {
                        Some(JrgType::Enum(crate::llvm::mangle::mangle_option(&JrgType::int_bawaan())))
                    }
                    ("is_empty", _) | ("contains", Some(JrgType::Str))
                        | ("starts_with", _) | ("ends_with", _) => Some(JrgType::Bool),
                    ("to_uppercase", _) | ("to_lowercase", _) | ("trim", _)
                        | ("trim_start", _) | ("trim_end", _) | ("reverse", Some(JrgType::Str))
                        | ("to_string", _) | ("replace", Some(JrgType::Str))
                        | ("sub", Some(JrgType::Str)) | ("substring", Some(JrgType::Str)) =>
                            Some(JrgType::Str),
                    ("split", Some(JrgType::Str)) => Some(JrgType::Slice(Box::new(JrgType::Str))),
                    ("map", Some(JrgType::Array(_, _))) | ("map", Some(JrgType::Slice(_))) => {
                        // Tipe elemen hasilnya = tipe hasil closure-nya, yang
                        // parameternya bertipe elemen koleksi ini.
                        let el = match ot.as_ref()? {
                            JrgType::Array(e, _) | JrgType::Slice(e) => (**e).clone(),
                            _ => return None,
                        };
                        let mut l2 = lokal.clone();
                        if let Expr::Closure { params, body, span, .. } = args.first()? {
                            if params.len() != 1 { return None; }
                            if let Some(n) = pola_nama(&params[0].pattern) { l2.insert(n, el); }
                            let r = self.tipe_ekspresi(&pembungkus_ekor(body, *span), &l2, subst, nama_diri)?;
                            return Some(JrgType::Slice(Box::new(super::codegen_any::luruh(&r))));
                        }
                        None
                    }
                    // `r.map_err(|e| ..)`: paruh galatnya dari hasil closure, kalau tata letaknya sudah ada.
                    ("map_err", Some(JrgType::Enum(n))) if args.len() == 1 => {
                        let (t, e) = self.result_args.get(n)?.clone();
                        let Expr::Closure { params, body, span, .. } = &args[0] else { return None };
                        if params.len() != 1 { return None; }
                        let mut l2 = lokal.clone();
                        if let Some(nm) = pola_nama(&params[0].pattern) { l2.insert(nm, e); }
                        let r = self.tipe_ekspresi(&pembungkus_ekor(body, *span), &l2, subst, nama_diri)?;
                        let nama = crate::llvm::mangle::mangle_result(&t, &r);
                        self.result_args.contains_key(&nama).then_some(JrgType::Enum(nama))
                    }
                    ("filter", Some(JrgType::Array(e, _))) => Some(JrgType::Slice(e.clone())),
                    ("filter", Some(JrgType::Slice(e))) => Some(JrgType::Slice(e.clone())),
                    // Method array yang mengembalikan array sejenis: `b = b.reverse()[0]` terbaca sebagai pergantian jenis.
                    ("reverse" | "sort" | "sort_desc" | "unique" | "rotate" | "take" | "skip" | "shuffle",
                     Some(JrgType::Array(e, _) | JrgType::Slice(e))) => Some(JrgType::Slice(e.clone())),
                    ("push", Some(JrgType::Array(e, _) | JrgType::Slice(e))) if args.len() == 1 => {
                        let x = self.tipe_ekspresi(&args[0], lokal, subst, nama_diri)?;
                        Some(JrgType::Slice(Box::new(super::codegen_any::satukan_jenis(e, &super::codegen_any::luruh(&x)))))
                    }
                    _ => None,
                }
            }

            // Memotong array atau slice menghasilkan slice — tipe elemennya
            // ikut. Tanpa lengan ini, `fn f() -> array { return a[0:3] }`
            // tidak bisa disimpulkan sama sekali.
            Expr::Slice { obj, .. } => match self.tipe_ekspresi(obj, lokal, subst, nama_diri)? {
                JrgType::Array(e, _) | JrgType::Slice(e) => Some(JrgType::Slice(e)),
                JrgType::Str => Some(JrgType::Str),
                _ => None,
            },

            Expr::Index { obj, .. } => match self.tipe_ekspresi(obj, lokal, subst, nama_diri)? {
                JrgType::Array(e, _) | JrgType::Slice(e) => Some(*e),
                JrgType::Str => Some(JrgType::Rune),
                // `d[k]` atas dict: tipe nilainya — `v = v[k]` lalu terbaca sebagai pergantian jenis `v`.
                JrgType::Dict(v) => Some(*v),
                JrgType::DictCampur(_) => Some(JrgType::Any),
                _ => None,
            },

            Expr::Field { obj, field, .. } => {
                match self.tipe_ekspresi(obj, lokal, subst, nama_diri)? {
                    JrgType::Struct(nama) => self.types.structs.get(&nama)?.field_type(field).map(|t| t.tanpa_kotak()),
                    JrgType::Tuple(ts) => ts.get(field.parse::<usize>().ok()?).cloned(),
                    _ => None,
                }
            }

            // Fungsi `arr::` punya tipe kembalian yang bisa dipastikan dari argumennya.
            Expr::Call { func, args, .. }
                if matches!(func.as_ref(), Expr::PathExpr { segments, .. }
                            if segments.len() == 2 && segments[0] == "arr") =>
            {
                let Expr::PathExpr { segments, .. } = func.as_ref() else { return None };
                let item = segments[1].as_str();
                let pertama = args.first()?;
                match item {
                    "push" => {
                        // Tipe elemennya bisa datang dari koleksinya, atau —
                        // kalau koleksinya belum diketahui, yang justru
                        // kasus yang menarik — dari nilai yang didorong.
                        let el = match self.tipe_ekspresi(pertama, lokal, subst, nama_diri) {
                            Some(JrgType::Array(e, _)) | Some(JrgType::Slice(e)) => Some(*e),
                            _ => None,
                        };
                        let el = el.or_else(|| {
                            self.tipe_ekspresi(args.get(1)?, lokal, subst, nama_diri)
                                .map(|t| super::codegen_any::luruh(&t))
                        })?;
                        Some(JrgType::Slice(Box::new(el)))
                    }
                    "reverse" | "sort" => {
                        match self.tipe_ekspresi(pertama, lokal, subst, nama_diri)? {
                            JrgType::Array(e, _) | JrgType::Slice(e) => Some(JrgType::Slice(e)),
                            _ => None,
                        }
                    }
                    "sum" | "min" | "max" => {
                        match self.tipe_ekspresi(pertama, lokal, subst, nama_diri)? {
                            JrgType::Array(e, _) | JrgType::Slice(e) => Some(*e),
                            _ => None,
                        }
                    }
                    "contains" => Some(JrgType::Bool),
                    _ => None,
                }
            }

            // Literal dict diturunkan parser jadi `dict::from_pairs([[k,v],…])`, jadi
            // tanpa lengan ini `let d = {"a": 1}` tidak punya tipe di mata penyimpul …
            Expr::Call { func, args, .. }
                if matches!(func.as_ref(), Expr::PathExpr { segments, .. }
                    if matches!(tanpa_awalan_bawaan(segments), [a, b] if a == "dict" && b == "from_pairs")) =>
            {
                let pasangan = |e: &Expr| matches!(e, Expr::Array { .. } | Expr::Tuple { .. } | Expr::Literal(..));
                let elems = match args.first()? {
                    Expr::Array { elems, .. } if elems.iter().all(pasangan) => elems,
                    // Bukan literal: `Codegen::dict_dari_nilai` memilih tipenya dari bentuk elemen (#1577).
                    lain => {
                        let e = match self.tipe_ekspresi(lain, lokal, subst, nama_diri)? {
                            JrgType::Array(e, _) | JrgType::Slice(e) => *e,
                            JrgType::Any => JrgType::Any,
                            _ => return None,
                        };
                        return Some(JrgType::Dict(match e {
                            JrgType::Tuple(ts) if ts.len() == 2 => Box::new(super::codegen_any::luruh(&ts[1])),
                            JrgType::Array(t, _) | JrgType::Slice(t) => Box::new(super::codegen_any::luruh(&t)),
                            _ => Box::new(JrgType::Any),
                        }));
                    }
                };
                let mut vt: Option<JrgType> = None;
                for pasang in elems {
                    let Expr::Array { elems: kv, .. } = pasang else { return None };
                    if kv.len() != 2 { return None; }
                    let t = self.tipe_ekspresi(&kv[1], lokal, subst, nama_diri)?;
                    let dict_ = |t: &JrgType| matches!(t, JrgType::Dict(_) | JrgType::DictCampur(_));
                    match &vt {
                        None => vt = Some(t),
                        // Dua dict berlainan isi: dict bernilai bertag, sama dengan penurunnya.
                        Some(x) if *x != t && dict_(x) && dict_(&t) => vt = Some(JrgType::Dict(Box::new(JrgType::Any))),
                        // Campur tipe: nilainya dikotak, jadi tipe nilainya
                        // `Any`. Yang memakai jawaban ini cuma butuh tahu ia
                        // sebuah dict.
                        Some(x) if *x != t => { vt = Some(JrgType::Any); break; }
                        _ => {}
                    }
                }
                Some(JrgType::Dict(Box::new(vt?)))
            }
            // `dict::values(d)` / `dict::keys(d)`: tipe elemennya dari tipe nilai dict-nya.
            Expr::Call { func, args, .. }
                if args.len() == 1 && matches!(func.as_ref(), Expr::PathExpr { segments, .. }
                    if matches!(tanpa_awalan_bawaan(segments), [a, b] if a == "dict" && (b == "values" || b == "keys"))) =>
            {
                let Expr::PathExpr { segments, .. } = func.as_ref() else { return None };
                let kunci = tanpa_awalan_bawaan(segments)[1] == "keys";
                match self.tipe_ekspresi(&args[0], lokal, subst, nama_diri)? {
                    JrgType::Dict(_) | JrgType::DictCampur(_) if kunci => Some(JrgType::Slice(Box::new(JrgType::Str))),
                    JrgType::Dict(v) => Some(JrgType::Slice(v)),
                    JrgType::DictCampur(_) => Some(JrgType::Slice(Box::new(JrgType::Any))),
                    _ => None,
                }
            }
            // `Atomic::new(..)`/`Mutex::new()` dan yang dijawab `atomic::`/`mutex::lock`/`unlock`.
            Expr::Call { func, .. }
                if matches!(func.as_ref(), Expr::PathExpr { segments, .. }
                    if matches!(tanpa_awalan_bawaan(segments), [a, _] if a == "Atomic" || a == "Mutex" || a == "atomic")
                        || matches!(tanpa_awalan_bawaan(segments), [a, b] if a == "mutex" && b != "with_lock")) =>
            {
                let Expr::PathExpr { segments, .. } = func.as_ref() else { return None };
                let [a, b] = tanpa_awalan_bawaan(segments) else { return None };
                Some(match (a.as_str(), b.as_str()) {
                    ("Atomic", "new") => JrgType::Sinkron(false),
                    ("Mutex", "new") => JrgType::Sinkron(true),
                    ("atomic", "get" | "add" | "sub") => JrgType::int_bawaan(),
                    ("atomic", "cas") => JrgType::Bool,
                    ("atomic", "set") | ("mutex", _) => JrgType::Unit,
                    _ => return None,
                })
            }
            // `Future::new(f, ..)`/`Task::spawn(f, ..)` atas fungsi bernama beranotasi: tugas berhasil itu.
            Expr::Call { func, args, .. }
                if matches!(func.as_ref(), Expr::PathExpr { segments, .. }
                    if matches!(tanpa_awalan_bawaan(segments), [a, b]
                        if (a == "Future" && b == "new") || (a == "Task" && b == "spawn"))) =>
            {
                let Expr::PathExpr { segments, .. } = func.as_ref() else { return None };
                let tugas = tanpa_awalan_bawaan(segments)[0] == "Task";
                let Expr::Ident(n, _) = args.first()? else { return None };
                let f = self.tables.functions.get(&self.k(n))?;
                let ret = self.tipe_dari_anotasi(f.ret_type.as_ref()?, subst)?;
                Some(JrgType::Masa(Box::new(ret), tugas))
            }
            // `dict::get_or(d, k, bawaan)` menjawab tipe NILAI dict-nya.
            Expr::Call { func, args, .. }
                if args.len() == 3 && matches!(func.as_ref(), Expr::PathExpr { segments, .. }
                    if matches!(tanpa_awalan_bawaan(segments), [a, b] if a == "dict" && b == "get_or")) =>
            {
                match self.tipe_ekspresi(&args[0], lokal, subst, nama_diri)? {
                    JrgType::Dict(v) => Some(*v),
                    JrgType::DictCampur(_) => Some(JrgType::Any),
                    _ => None,
                }
            }
            // `dict::new()` tanpa petunjuk bernilai bertag; `dict::set`/`remove` menjawab tipe dict-nya.
            Expr::Call { func, args, .. }
                if matches!(func.as_ref(), Expr::PathExpr { segments, .. }
                    if matches!(tanpa_awalan_bawaan(segments), [a, b]
                        if a == "dict" && (b == "new" || b == "set" || b == "remove"))) =>
            {
                match args.first() {
                    None => Some(JrgType::Dict(Box::new(JrgType::Any))),
                    Some(d) => match self.tipe_ekspresi(d, lokal, subst, nama_diri)? {
                        JrgType::Dict(v) if args.len() == 3 && self.tipe_ekspresi(&args[2], lokal, subst, nama_diri)
                            .map_or(false, |t| super::codegen_any::ganti_jenis_isi(&v, &t)) =>
                            Some(JrgType::Dict(Box::new(JrgType::Any))),
                        t @ (JrgType::Dict(_) | JrgType::DictCampur(_)) => Some(t),
                        _ => None,
                    },
                }
            }
            // `ptr::`: pegangannya struct native, isinya nilai bertag.
            Expr::Call { func, args, .. }
                if matches!(func.as_ref(), Expr::PathExpr { segments, .. }
                    if matches!(tanpa_awalan_bawaan(segments), [a, _] if a == "ptr")) =>
            {
                let Expr::PathExpr { segments, .. } = func.as_ref() else { return None };
                let [_, b] = tanpa_awalan_bawaan(segments) else { return None };
                Some(match (b.as_str(), args.len()) {
                    ("new", 0 | 1) | ("null", 0) => JrgType::Struct(super::codegen_ptr::LABEL_PTR.into()),
                    ("get" | "deref" | "inc" | "dec", 1) | ("update", 2) => JrgType::Any,
                    ("is_null", 1) => JrgType::Bool,
                    ("addr", 1) => JrgType::int_bawaan(),
                    ("set", 2) | ("free", 1) => JrgType::Unit,
                    _ => return None,
                })
            }
            // `fmt::sprint(..)`, `str::to_string(..)` dan `str::join(..)` selalu menjawab teks.
            Expr::Call { func, .. }
                if matches!(func.as_ref(), Expr::PathExpr { segments, .. }
                    if matches!(tanpa_awalan_bawaan(segments), [a, b]
                        if (a == "fmt" && b == "sprint") || (a == "str" && (b == "to_string" || b == "join")))) => Some(JrgType::Str),
            // `str::split(s, p)` adalah `s.split(p)`: satu tabel tipe untuk dua bentuknya.
            Expr::Call { func, args, span }
                if !args.is_empty() && matches!(func.as_ref(), Expr::PathExpr { segments, .. }
                    if matches!(tanpa_awalan_bawaan(segments), [a, _] if a == "str"))
                    && self.tipe_ekspresi(&args[0], lokal, subst, nama_diri) == Some(JrgType::Str) =>
            {
                let Expr::PathExpr { segments, .. } = func.as_ref() else { return None };
                let method = tanpa_awalan_bawaan(segments)[1].clone();
                let sebagai = Expr::Method { obj: Box::new(args[0].clone()), method, args: args[1..].to_vec(), span: *span };
                // Bentuk method tak terbaca (`s.to_int()`): tanda tangan `--doc` bentuk namespace-nya.
                self.tipe_ekspresi(&sebagai, lokal, subst, nama_diri)
                    .or_else(|| tipe_hasil_bawaan(&tanpa_awalan_bawaan(segments).join("::")))
            }
            // `Tipe::method(x)`: tipenya dari ANOTASI method itu, seperti fungsi
            // bernama. Namespace bawaan (`math::abs`) tidak punya `impl`, jadi gugur.
            Expr::Call { func, .. }
                if matches!(func.as_ref(), Expr::PathExpr { segments, .. } if segments.len() == 2) =>
            {
                let Expr::PathExpr { segments, .. } = func.as_ref() else { return None };
                match self.tables.find_method(&segments[0], &segments[1]) {
                    Some(m) => self.tipe_dari_anotasi(m.ret_type.as_ref()?, subst),
                    // Builtin bernamespace berhasil skalar (`str::to_int(..)`): dari tanda tangan `--doc`, seperti nama
                    // telanjang — dulu tak terbaca, jadi `[arr::join(..), str::to_int(..)]` disimpulkan `[]string`.
                    None if self.unit_alias(&segments[0]).is_none() =>
                        tipe_hasil_bawaan(&format!("{}::{}", segments[0], segments[1])),
                    None => None,
                }
            }
            Expr::Call { func, .. } => {
                let Expr::Ident(n, _) = func.as_ref() else { return None };
                // NILAI fungsi di lokal (parameter, closure): tipe hasilnya sudah
                // tertulis di tipenya — `fn jalankan(f) { return f() }`.
                if let Some(JrgType::Fn(_, ret)) = lokal.get(n) {
                    return Some((**ret).clone());
                }
                // Rekursi: menyimpulkan tipe `f` dari `return f(..)` butuh
                // tipe `f` itu sendiri. Digugurkan, tidak ditebak.
                if n == nama_diri || nama_diri.strip_prefix('\u{0}') == Some(n.as_str()) { return None; }
                // Bawaan telanjang berhasil skalar (`len(x)`, `str(x)`): dari tanda tangan `--doc`, seperti `closure_bawaan`.
                let Some(f) = self.tables.functions.get(&self.k(n)) else { return tipe_hasil_bawaan(n) };
                if let Some(te) = f.ret_type.as_ref() {
                    return self.tipe_dari_anotasi(te, subst);
                }
                // Fungsi 0-argumen tanpa anotasi (`fn ubah() { return [8] }`): disimpulkan 1 lapis.
                if !nama_diri.starts_with('\u{0}') && f.generics.params.is_empty() && f.params.is_empty() {
                    if let FnBody::Block(b) = &*f.body {
                        let batas = format!("\u{0}{}", f.name);
                        let mut ketemu: Option<JrgType> = None;
                        let mut dalam: Lokal = self.lokal_berganti_disimpul(b, &TypeSubst::new(), &Lokal::new()).into_iter()
                            .map(|(n, t)| (format!("{}{}", AWALAN_TUMBUH, n), t)).collect();
                        self.telusuri_blok(b, &mut dalam, &TypeSubst::new(), &mut ketemu, &batas);
                        return ketemu.filter(|t| *t != JrgType::Never);
                    }
                }
                None
            }

            // Ternary, `if … else`, dan `match`: tipe lengannya, kalau SEMUA lengan terbaca dan
            // sepakat. Dulu tidak dikenal, jadi `fn f(n) { return n == 0 $ true : false }`
            // ditebak `()` dan nilainya dibuang tanpa kata.
            Expr::Ternary { then, else_, .. } => {
                // `c $ Some(x) : None`: `None` sendirian tidak bertipe, sisi lainnya yang memberi.
                let kosong = |e: &Expr| match e {
                    Expr::Ident(n, _) => n == "None",
                    Expr::PathExpr { segments, .. } => segments.len() == 2 && segments[0] == "Option" && segments[1] == "None",
                    _ => false,
                };
                let opsi = |t: &JrgType| matches!(t, JrgType::Enum(n) if n.starts_with("Option$"));
                if kosong(then) || kosong(else_) {
                    let lain = if kosong(then) { else_ } else { then };
                    return self.tipe_ekspresi(lain, lokal, subst, nama_diri).filter(opsi);
                }
                let a = self.tipe_ekspresi(then, lokal, subst, nama_diri)?;
                let b = self.tipe_ekspresi(else_, lokal, subst, nama_diri)?;
                sepakat([Some(a), Some(b)].into_iter())
            }
            // Cabang yang pasti menurut tipe statis (`typeof(d) == "enum:Option"` atas `int`): cuma itu yang diturunkan.
            Expr::If(i) if i.init.is_none() && matches!(self.cabang_statis(i, lokal), Some(Some(_))) => {
                let b = self.cabang_statis(i, lokal)??;
                self.tipe_ekor_murni(b, lokal, subst, nama_diri).filter(|t| *t != JrgType::Never)
            }
            Expr::If(i) => {
                let mut blok = vec![&i.then];
                blok.extend(i.else_ifs.iter().map(|(_, _, b)| b));
                blok.push(i.else_.as_ref()?);
                sepakat(blok.into_iter().map(|b| self.tipe_ekor_murni(b, lokal, subst, nama_diri)))
                    .filter(|t| *t != JrgType::Never)
            }
            // Lengan yang polanya MENGIKAT nama digugurkan: tipe nama itu tidak ada di `lokal`,
            // dan nama luar bernama sama akan dibaca sebagai gantinya.
            Expr::Match { scrutinee, arms, .. } => {
                let ts = self.tipe_ekspresi(scrutinee, lokal, subst, nama_diri);
                // Lengan `None` telanjang tidak bertipe sendiri (seperti ternary): lengan lain yang memberi, dan
                // kalau semuanya menyimpang (`Some(d) => panik(..)`) hasilnya `Option<any>`.
                let kosong = |a: &crate::parser::MatchArm| a.guard.is_none() && match &a.body {
                    MatchBody::Expr(e) => match &**e {
                        Expr::Ident(n, _) => n == "None",
                        Expr::PathExpr { segments, .. } => segments.len() == 2 && segments[0] == "Option" && segments[1] == "None",
                        _ => false,
                    },
                    MatchBody::Block(_) => false,
                };
                let ada_kosong = arms.iter().any(kosong);
                let hasil = sepakat(arms.iter().filter(|a| !kosong(a)).map(|a| {
                    if a.guard.is_some() { return None; }
                    // Lengan yang polanya mengikat nama: tipenya dibaca dari tipe skrutini
                    // (`Some(v)` atas `Option<int>`); pola yang tidak dipahami digugurkan.
                    let dalam = if a.patterns.iter().all(pola_tanpa_ikatan) { None } else {
                        let [p] = a.patterns.as_slice() else { return None };
                        let mut l = lokal.clone();
                        for (n, t) in self.ikatan_pola(p, ts.as_ref()?)? { l.insert(n, t); }
                        Some(l)
                    };
                    let lokal = dalam.as_ref().unwrap_or(lokal);
                    match &a.body {
                        MatchBody::Expr(e) => self.tipe_cabang(e, lokal, subst, nama_diri),
                        MatchBody::Block(b) => self.tipe_ekor_murni(b, lokal, subst, nama_diri),
                    }
                }));
                if !ada_kosong { return hasil.filter(|t| *t != JrgType::Never); }
                match hasil? {
                    JrgType::Never => {
                        let nama = crate::llvm::mangle::mangle_option(&JrgType::Any);
                        self.opsi_tertunda.borrow_mut().insert(nama.clone(), JrgType::Any);
                        Some(JrgType::Enum(nama))
                    }
                    t @ JrgType::Enum(_) if matches!(&t, JrgType::Enum(n) if n.starts_with("Option$")) => Some(t),
                    _ => None,
                }
            }

            _ => None,
        }
    }

    /// Nama yang diikat pola `p` atas nilai bertipe `t`, beserta tipenya. `None` kalau bentuk
    /// polanya tidak dipahami di sini — pemanggilnya menyerah, tidak menebak.
    pub(crate) fn ikatan_pola(&self, p: &crate::parser::Pattern, t: &JrgType) -> Option<Vec<(String, JrgType)>> {
        use crate::parser::Pattern;
        match p {
            Pattern::Wildcard(_) | Pattern::Literal { .. } | Pattern::Range { .. } => Some(Vec::new()),
            Pattern::Ident { name, .. } if name.starts_with(char::is_uppercase) => Some(Vec::new()),
            Pattern::Ident { name, .. } => Some(vec![(name.clone(), t.clone())]),
            Pattern::Enum { inner: None, .. } => Some(Vec::new()),
            Pattern::Enum { variant, inner: Some(dalam), .. } => {
                let JrgType::Enum(en) = t else { return None };
                let muatan = match variant.as_str() {
                    "Some" => self.option_args.get(en).cloned()
                        .or_else(|| self.opsi_tertunda.borrow().get(en).cloned())?,
                    "Ok" => self.result_args.get(en)?.0.clone(),
                    "Err" => self.result_args.get(en)?.1.clone(),
                    _ => return None,
                };
                self.ikatan_pola(dalam, &muatan)
            }
            _ => None,
        }
    }

    /// Tipe ekor sebuah blok yang ISINYA cuma ekor — blok berpernyataan digugurkan.
    fn tipe_ekor_murni(&self, b: &Block, lokal: &Lokal, subst: &TypeSubst, nama_diri: &str)
        -> Option<JrgType>
    {
        // `if` yang pasti TIDAK diambil (`typeof(d) == ".."` atas `int`, tanpa `else`) tidak berefek: dilewati.
        let mati = |st: &Stmt| {
            let i = match st { Stmt::If(i) => i, Stmt::Expr(e) => match &**e { Expr::If(i) => i, _ => return false }, _ => return false };
            i.init.is_none() && matches!(self.cabang_statis(i, lokal), Some(None))
        };
        if !b.stmts.iter().all(mati) { return None; }
        self.tipe_cabang(b.tail.as_ref()?, lokal, subst, nama_diri)
    }

    /// Tipe ekor sebuah CABANG: `panik(..)` bawaan (bukan `fn panik` milik program) `Never`, jadi tidak ikut menentukan
    /// (`Some(d) => panik(..)`, `if c { d } else { panik(..) }`). Cuma di cabang: di tempat lain `Never` jadi `ret void undef`.
    fn tipe_cabang(&self, e: &Expr, lokal: &Lokal, subst: &TypeSubst, nama_diri: &str) -> Option<JrgType> {
        let panik = matches!(e, Expr::Call { func, .. } if matches!(&**func, Expr::Ident(n, _) if n == "panik"))
            && !lokal.contains_key("panik") && !self.tables.functions.contains_key("panik");
        if panik { return Some(JrgType::Never); }
        // `if` di cabang: cabangnya sendiri boleh `Never`, yang memutuskan lengan lain.
        let Expr::If(i) = e else { return self.tipe_ekspresi(e, lokal, subst, nama_diri) };
        if i.init.is_none() {
            if let Some(Some(b)) = self.cabang_statis(i, lokal) { return self.tipe_ekor_murni(b, lokal, subst, nama_diri); }
        }
        let mut blok = vec![&i.then];
        blok.extend(i.else_ifs.iter().map(|(_, _, b)| b));
        blok.push(i.else_.as_ref()?);
        sepakat(blok.into_iter().map(|b| self.tipe_ekor_murni(b, lokal, subst, nama_diri)))
    }
}

/// Satu tipe kalau semua kandidat terbaca dan sama; selain itu `None`.
/// Lengan `Never` (divergen, atau panggilan rekursif yang tipenya belum diketahui) tidak menyumbang tipe.
fn sepakat(tipe: impl Iterator<Item = Option<JrgType>>) -> Option<JrgType> {
    let mut hasil: Option<JrgType> = None;
    for t in tipe {
        let t = t?;
        match &hasil {
            _ if t == JrgType::Never => {}
            None => hasil = Some(t),
            Some(h) if *h == t => {}
            Some(h) if *h == JrgType::Never => hasil = Some(t),
            _ => return None,
        }
    }
    Some(hasil.unwrap_or(JrgType::Never))
}

/// Pola yang tidak mengikat nama apa pun: literal, `_`, rentang, varian unit, alternasinya.
fn pola_tanpa_ikatan(p: &crate::parser::Pattern) -> bool {
    use crate::parser::Pattern;
    match p {
        Pattern::Literal { .. } | Pattern::Range { .. } | Pattern::Wildcard(_) => true,
        Pattern::Ident { name, .. } => name.starts_with(char::is_uppercase),
        Pattern::Enum { inner: None, .. } => true,
        Pattern::Or { pats, .. } => pats.iter().all(pola_tanpa_ikatan),
        _ => false,
    }
}

/// Tipe hasil skalar sebuah bawaan menurut tanda tangan `--doc`-nya (`len(x) -> int`); selain skalar, `None`.
pub(crate) fn tipe_hasil_bawaan(nama: &str) -> Option<JrgType> {
    // Konstruktor vektor SIMD (`f32x4(..)`, di balik `JRG_SIMD=1`) menjawab vektornya sendiri.
    if crate::simd::simd_sungguhan() {
        let dasar = nama.strip_suffix("::load").or_else(|| nama.strip_suffix("::splat"))
            .or_else(|| nama.strip_suffix("::from")).unwrap_or(nama);
        if let Some((n, _)) = crate::simd::SEMUA.iter().find(|(n, j)| *n == dasar && j.isi != crate::simd::Isi::Penanda) {
            return Some(JrgType::Vektor(n));
        }
    }
    if !crate::vm::ada_builtin(nama) { return None; }
    let t = crate::interpreter::arity::tanda_tangan(nama)?;
    match t.rsplit("->").next()?.trim() {
        "bool" => Some(JrgType::Bool), "int" => Some(JrgType::int_bawaan()), "float" => Some(JrgType::pecahan_bawaan()),
        "string" => Some(JrgType::Str), _ => None,
    }
}
