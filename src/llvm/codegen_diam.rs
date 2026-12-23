// Tunggu yang diam: goroutine `spawn` yang seluruh badannya bersih menurut Juru Kunci tidak menahan pembersihan memori
// `dok::serve` (`jrg_layan_akhir`) selagi tidur atau menunggu channel; lokal yang masih dipakainya dititipkan dulu.
use std::collections::{HashMap, HashSet};
use super::codegen::Codegen;
use super::types::JrgType;
use crate::interpreter::capture::kumpul_nama_blok;
use crate::parser::*;

/// Keadaan analisis badan `spawn` yang sedang dipancarkan.
#[derive(Default, Clone)]
pub(crate) struct Diam {
    /// Letak pernyataan tunggu → nama milik badan yang masih disebut sesudahnya.
    tidur: HashMap<u32, HashSet<String>>,
    /// Jumlah scope saat putaran berwilayah pribadi terluar dibuka: lokal di scope sesudahnya hidup paling lama satu putaran.
    pub(crate) dasar: Option<usize>,
    /// Blok bangun yang ditulis di akhir fungsi (daftar slot kapasitasnya baru lengkap di sana): (blok bangun, lanjut).
    bangun: Vec<(String, String)>,
}

/// Tunggu yang sedang diturunkan: slot handle titipannya (1 = tidak diam) dan lokal yang dititipkan (slot, titipan, tipe).
pub(crate) struct Tunggu { h: String, tahan: Vec<(String, String, JrgType)> }

/// Ekspresi tunggu sebuah pernyataan: `time::sleep(..)`, `<-c`, `let x = <-c`, `x := <-c`.
fn tunggu_stmt(s: &Stmt) -> Option<&Expr> {
    let terima = |e: &'_ Expr| matches!(e, Expr::Recv { .. });
    match s {
        Stmt::Expr(e) => Some(e),
        Stmt::Let(l) if terima(&l.init) => Some(&l.init),
        Stmt::ShortDecl(d) if d.values.len() == 1 && terima(&d.values[0]) => Some(&d.values[0]),
        _ => None,
    }
}

/// Argumen durasi yang tidak bisa memindah giliran atau mengalokasi.
fn durasi_sederhana(e: &Expr) -> bool {
    match e {
        Expr::Literal(..) | Expr::Ident(..) | Expr::PathExpr { .. } => true,
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => durasi_sederhana(expr),
        Expr::Binary { lhs, rhs, .. } => durasi_sederhana(lhs) && durasi_sederhana(rhs),
        _ => false,
    }
}

fn nama_ekspr(e: &Expr, keluar: &mut HashSet<String>) { keluar.extend(crate::interpreter::capture::names_mentioned(e)); }

fn nama_stmt(s: &Stmt, keluar: &mut HashSet<String>) {
    kumpul_nama_blok(&Block { stmts: vec![s.clone()], tail: None, span: s.span() }, keluar);
}

struct Pencari<'a> { tidur: HashMap<u32, HashSet<String>>, apa_tidur: &'a dyn Fn(&Expr) -> bool, milik: &'a HashSet<String> }

impl Pencari<'_> {
    /// `luar`: nama yang dideklarasikan di luar loop terdalam; `sesudah`: nama yang disebut sesudah blok ini selesai.
    fn blok(&mut self, b: &Block, luar: &HashSet<String>, sesudah: &HashSet<String>) {
        let mut ada = luar.clone();
        for (i, s) in b.stmts.iter().enumerate() {
            let mut sisa = sesudah.clone();
            for t in &b.stmts[i + 1..] { nama_stmt(t, &mut sisa); }
            if let Some(t) = &b.tail { nama_ekspr(t, &mut sisa); }
            self.stmt(s, &ada, &sisa);
            deklarasi(s, &mut ada);
        }
        if let Some(t) = &b.tail { self.ekspr(t, &ada, sesudah); }
    }

    fn stmt(&mut self, s: &Stmt, ada: &HashSet<String>, sisa: &HashSet<String>) {
        match s {
            Stmt::Expr(_) | Stmt::Let(_) | Stmt::ShortDecl(_) => if let Some(e) = tunggu_stmt(s) { self.ekspr(e, ada, sisa) },
            Stmt::Block(b) => self.blok(b, ada, sisa),
            Stmt::If(i) => self.jika(i, ada, sisa),
            Stmt::Loop(l) => self.putaran(&l.body, s, ada, sisa),
            Stmt::While(w) => self.putaran(&w.body, s, ada, sisa),
            // `for i in 0..n` tidak memegang wadah; bentuk lain memegang yang diiterasinya.
            Stmt::For(ForStmt::Range { vars, iter, body, .. }) if matches!(**iter, Expr::Range { .. }) => {
                let mut ada = ada.clone();
                ada.extend(vars.iter().map(|v| v.to_string()));
                self.putaran(body, s, &ada, sisa)
            }
            _ => {}
        }
    }

    /// Badan loop: yang dideklarasikan di luarnya dan disebut di mana pun di dalamnya masih dipakai putaran berikutnya.
    fn putaran(&mut self, body: &Block, seluruh: &Stmt, ada: &HashSet<String>, sisa: &HashSet<String>) {
        let mut disebut = HashSet::new();
        nama_stmt(seluruh, &mut disebut);
        let mut sisa = sisa.clone();
        sisa.extend(disebut.into_iter().filter(|n| ada.contains(n)));
        self.blok(body, ada, &sisa);
    }

    fn jika(&mut self, i: &IfStmt, ada: &HashSet<String>, sisa: &HashSet<String>) {
        if i.init.is_some() || i.else_ifs.iter().any(|(a, _, _)| a.is_some()) { return; }
        self.blok(&i.then, ada, sisa);
        for (_, _, b) in &i.else_ifs { self.blok(b, ada, sisa); }
        if let Some(b) = &i.else_ { self.blok(b, ada, sisa); }
    }

    fn ekspr(&mut self, e: &Expr, ada: &HashSet<String>, sisa: &HashSet<String>) {
        match e {
            Expr::If(i) => self.jika(i, ada, sisa),
            Expr::Block(b) => self.blok(b, ada, sisa),
            _ if (self.apa_tidur)(e) => {
                self.tidur.insert(e.span().lo.0, sisa.intersection(self.milik).cloned().collect());
            }
            _ => {}
        }
    }
}

/// Nama yang diikat pernyataan ini di blok tempatnya berdiri.
fn deklarasi(s: &Stmt, keluar: &mut HashSet<String>) {
    match s {
        // Pola: semua nama yang bisa diikatnya, lewat teksnya sendiri di `nama_badan_blok` milik pemanggil.
        Stmt::Let(l) => { if let Some(n) = super::codegen::pattern_simple_name(&l.pattern) { keluar.insert(n); } }
        Stmt::Var(v) => { keluar.insert(v.name.clone()); }
        Stmt::Const(c) => { keluar.insert(c.name.clone()); }
        Stmt::ShortDecl(d) => keluar.extend(d.names.iter().map(|n| n.to_string())),
        _ => {}
    }
}

/// `let` berpola (tuple, struct) di mana pun di badan: namanya tidak dilacak, jadi badannya tidak dianalisis.
fn ada_let_berpola(b: &Block) -> bool {
    let e = |x: &Expr| match x {
        Expr::Block(b) => ada_let_berpola(b),
        Expr::If(i) => ada_let_berpola_if(i),
        _ => false,
    };
    b.tail.as_ref().is_some_and(|t| e(t)) || b.stmts.iter().any(|s| match s {
        Stmt::Let(l) => super::codegen::pattern_simple_name(&l.pattern).is_none(),
        Stmt::Expr(x) => e(x),
        Stmt::Block(b) => ada_let_berpola(b),
        Stmt::If(i) => ada_let_berpola_if(i),
        Stmt::Loop(l) => ada_let_berpola(&l.body),
        Stmt::While(w) => ada_let_berpola(&w.body),
        Stmt::For(ForStmt::Range { body, .. }) => ada_let_berpola(body),
        _ => false,
    })
}

fn ada_let_berpola_if(i: &IfStmt) -> bool {
    ada_let_berpola(&i.then) || i.else_ifs.iter().any(|(_, _, b)| ada_let_berpola(b)) || i.else_.as_ref().is_some_and(ada_let_berpola)
}

impl Codegen {
    fn panggilan_tidur(&self, e: &Expr) -> bool {
        if let Expr::Recv { chan, .. } = e { return matches!(**chan, Expr::Ident(..)); }
        let Expr::Call { func, args, .. } = e else { return false };
        let [a] = args.as_slice() else { return false };
        if !durasi_sederhana(a) { return false; }
        match &**func {
            Expr::PathExpr { segments, .. } => matches!(segments.as_slice(), [ns, f] if ns == "time" && (f == "sleep" || f == "sleep_ms"))
                && self.unit_alias("time").is_none(),
            Expr::Ident(n, _) => n == "sleep" && self.lookup_local(n).is_none() && self.cari_fn_bersarang(n).is_none()
                && !self.tables.functions.contains_key(&self.k(n)) && !self.var_global.contains_key(&self.k(n)),
            _ => false,
        }
    }

    /// Awal badan `spawn` (tangkapannya sudah terikat): kalau seluruh badannya bersih, goroutine-nya ditandai jinak dan
    /// letak tidurnya dicatat. Badan yang membuat goroutine/tugas/kunci sendiri tidak.
    pub(crate) fn siapkan_diam(&mut self, body: &Expr) {
        self.diam = Diam::default();
        let Expr::Block(b) = body else { return };
        if !self.badan_spawn || self.options.ptr32 || self.types.lebar_ptr != 8
            || std::env::var_os("JRGC_TANPA_PULIH_ARENA").is_some() || std::env::var_os("JRGC_TANPA_DIAM").is_some() { return; }
        let milik = self.nama_badan_blok(b);
        let nama: HashSet<String> = milik.keys().cloned().collect();
        let apa = |e: &Expr| self.panggilan_tidur(e);
        let mut p = Pencari { tidur: HashMap::new(), apa_tidur: &apa, milik: &nama };
        if !ada_let_berpola(b) { p.blok(b, &HashSet::new(), &HashSet::new()); }
        let tidur = p.tidur;
        if tidur.is_empty() { return; }
        let pembawa = self.kumpul_pembawa.take();
        let tipe = std::mem::replace(&mut self.tipe_lokal_badan, milik);
        let modul = std::mem::take(&mut self.tulis_modul);
        let ko = std::mem::take(&mut self.pakai_ko);
        let bersih = self.blok_bersih(b, true);
        let jinak = bersih && !std::mem::replace(&mut self.pakai_ko, ko);
        self.tulis_modul = modul;
        self.tipe_lokal_badan = tipe;
        self.kumpul_pembawa = pembawa;
        if !jinak { return; }
        self.diam.tidur = tidur;
        self.ensure_extern("declare void @jrg_ko_jinak()", "jrg_ko_jinak");
        self.emit("call void @jrg_ko_jinak()".to_string());
    }

    /// Lokal berpenyangga yang masih dipakai sesudah tunggu ini; `None` kalau ada yang tidak bisa dititipkan.
    fn lokal_ditahan(&self, e: &Expr) -> Option<Vec<(String, JrgType)>> {
        let nama = self.diam.tidur.get(&e.span().lo.0)?;
        if !self.panggilan_tidur(e) { return None; }
        let mut nama: Vec<&String> = nama.iter().collect();
        nama.sort();
        let mut hasil = Vec::new();
        for n in nama {
            for (i, scope) in self.locals.iter().enumerate() {
                let Some((slot, t)) = scope.get(n) else { continue };
                // Slot yang bukan `alloca` (kotak tangkapan closure) sendiri tinggal di arena, juga untuk angka.
                if !self.entry_allocas.iter().any(|l| l.starts_with(&format!("  {} =", slot))) { return None; }
                if !self.evakuabel(t) || self.ada_fn_atau_bertag(t) { return None; }
                if !self.perlu_jelajah(t) { continue; }
                // Di dalam putaran berwilayah, titipan kembali ke wilayahnya: cuma untuk lokal yang mati bersama putaran itu.
                if self.diam.dasar.is_some_and(|d| i < d) { return None; }
                if !hasil.iter().any(|(s, _)| s == slot) { hasil.push((slot.clone(), t.clone())); }
            }
        }
        Some(hasil)
    }

    fn salin_mentah(&mut self, dari: &str, ke: &str, t: &JrgType) {
        let v = self.fresh("dtr.");
        self.emit(format!("{} = load {}, ptr {}", v, t.llvm_ty(), dari));
        self.emit(format!("store {} {}, ptr {}", t.llvm_ty(), v, ke));
    }

    /// Sebelum pernyataan tunggu: kalau pelayanan `dok::serve` sedang berjalan, lokal yang masih dipakai disalin ke arena
    /// pesan dan goroutine-nya ditandai diam. `None`: pernyataan ini bukan tunggu yang diam.
    pub(crate) fn mulai_diam(&mut self, s: &Stmt) -> Option<Tunggu> {
        if self.diam.tidur.is_empty() { return None; }
        self.mulai_diam_ekspr(tunggu_stmt(s)?)
    }

    /// Sama, untuk ekspresi ekor blok yang nilainya dibuang (`loop { ..; time::sleep_ms(3) }`).
    pub(crate) fn mulai_diam_ekspr(&mut self, e: &Expr) -> Option<Tunggu> {
        if self.diam.tidur.is_empty() { return None; }
        let ditahan = self.lokal_ditahan(e)?;
        for (d, n) in [("declare i32 @jrg_ko_diam_mau(i32)", "jrg_ko_diam_mau"), ("declare void @jrg_ko_diam(i64)", "jrg_ko_diam"),
                       ("declare i32 @jrg_ko_diam_bangun()", "jrg_ko_diam_bangun")] { self.ensure_extern(d, n); }
        let h = self.alloca_raw("dth.", "i64", Some(8));
        self.emit(format!("store i64 1, ptr {}", h));
        let (m, c) = (self.fresh("dtm."), self.fresh("dtc."));
        let (titip, diam, tunggu) = (self.fresh_label("diam.titip."), self.fresh_label("diam.mulai."), self.fresh_label("diam.tunggu."));
        self.emit(format!("{} = call i32 @jrg_ko_diam_mau(i32 {})", m, self.diam.dasar.is_some() as i32));
        self.emit(format!("{} = icmp ne i32 {}, 0", c, m));
        self.terminate(format!("br i1 {}, label %{}, label %{}", c, titip, tunggu));
        self.start_block(titip);
        let mut tahan = Vec::new();
        let hv = if ditahan.is_empty() { "0".to_string() } else {
            for (d, n) in [("declare void @jrg_pesan_mulai()", "jrg_pesan_mulai"), ("declare i64 @jrg_pesan_selesai()", "jrg_pesan_selesai")] { self.ensure_extern(d, n); }
            for (slot, t) in ditahan {
                let salin = self.alloca_typed("dts.", &t);
                self.salin_mentah(&slot, &salin, &t);
                tahan.push((slot, salin, t));
            }
            self.emit("call void @jrg_pesan_mulai()".to_string());
            for (_, salin, t) in &tahan { self.evak_tempat(salin, t); }
            self.kuras_evak_kotak();
            let hv = self.fresh("dtv.");
            self.emit(format!("{} = call i64 @jrg_pesan_selesai()", hv));
            hv
        };
        self.emit(format!("store i64 {}, ptr {}", hv, h));
        let g = self.fresh("dtg.");
        self.emit(format!("{} = icmp eq i64 {}, 1", g, hv));
        self.terminate(format!("br i1 {}, label %{}, label %{}", g, tunggu, diam));
        self.start_block(diam);
        self.emit(format!("call void @jrg_ko_diam(i64 {})", hv));
        self.terminate(format!("br label %{}", tunggu));
        self.start_block(tunggu);
        Some(Tunggu { h, tahan })
    }

    /// Sesudah pernyataan tunggu. Kalau arena bersama sempat dibersihkan selagi ia diam, titik loop pembawa diambil ulang dan
    /// lokal titipan disalin kembali; kalau tidak, semua yang lama masih sah.
    pub(crate) fn selesai_diam(&mut self, t: Tunggu) {
        let (b, c) = (self.fresh("dtb."), self.fresh("dtc."));
        let (bangun, pulih, usai) = (self.fresh_label("diam.bangun."), self.fresh_label("diam.pulih."), self.fresh_label("diam.usai."));
        self.emit(format!("{} = call i32 @jrg_ko_diam_bangun()", b));
        self.emit(format!("{} = icmp ne i32 {}, 0", c, b));
        self.terminate(format!("br i1 {}, label %{}, label %{}", c, bangun, usai));
        self.start_block(pulih.clone());
        let mut titik: Vec<(String, String, Option<&'static str>)> = self.titik_pembawa.values().cloned().collect();
        titik.sort();
        if !titik.is_empty() { self.ensure_extern("declare i64 @jrg_titik_ulang(ptr)", "jrg_titik_ulang"); }
        for (t, sah, kata3) in titik {
            let s = self.fresh("dtt.");
            self.emit(format!("{} = call i64 @jrg_titik_ulang(ptr {})", s, t));
            self.emit(format!("store i64 {}, ptr {}", s, sah));
            if let Some(k) = kata3 {
                let (x, q) = (self.fresh("dtx."), self.fresh("dtq."));
                self.emit(format!("{} = load i64, ptr @{}", x, k));
                self.emit(format!("{} = getelementptr [3 x i64], ptr {}, i64 0, i64 2", q, t));
                self.emit(format!("store i64 {}, ptr {}", x, q));
            }
        }
        if !t.tahan.is_empty() {
            self.ensure_extern("declare void @jrg_pesan_masuk_mulai(i64)", "jrg_pesan_masuk_mulai");
            let hv = self.fresh("dtv.");
            self.emit(format!("{} = load i64, ptr {}", hv, t.h));
            self.emit(format!("call void @jrg_pesan_masuk_mulai(i64 {})", hv));
            for (slot, salin, ty) in &t.tahan {
                self.salin_mentah(salin, slot, ty);
                self.evak_tempat(slot, ty);
            }
            self.kuras_evak_kotak();
        }
        self.terminate(format!("br label %{}", usai));
        self.diam.bangun.push((bangun, pulih));
        self.start_block(usai);
        if !t.tahan.is_empty() {
            self.ensure_extern("declare void @jrg_pesan_lepas(i64)", "jrg_pesan_lepas");
            let hv = self.fresh("dtv.");
            self.emit(format!("{} = load i64, ptr {}", hv, t.h));
            self.emit(format!("call void @jrg_pesan_lepas(i64 {})", hv));
        }
    }

    /// Akhir badan: blok bangun tiap tidur yang diam. Alamat lama bisa sudah dipakai ulang, jadi memo teks, kursor UTF-8
    /// dan catatan kapasitas semua larik lokal dilupakan.
    pub(crate) fn pancarkan_diam(&mut self) {
        let d = std::mem::take(&mut self.diam);
        if d.bangun.is_empty() { return; }
        let ada = |cg: &Self, k: &str| cg.entry_allocas.iter().any(|l| l.starts_with(&format!("  {} =", k)));
        let mut baris: Vec<String> = Vec::new();
        if let Some(m) = self.memo_teks_lokal.clone().filter(|m| ada(self, &m.0)) {
            baris.push(format!("store ptr null, ptr {}", m.0));
            baris.push(format!("store i64 -1, ptr {}", m.1));
        }
        if let Some(k) = self.kursor_teks_lokal.clone().filter(|k| ada(self, k)) { baris.push(format!("store ptr null, ptr {}", k)); }
        let mut kap: Vec<String> = self.kap_tumbuh.values().filter(|k| !k.starts_with('@') && ada(self, k)).cloned().collect();
        kap.sort();
        for k in kap { baris.push(format!("store {{ ptr, i64 }} zeroinitializer, ptr {}", k)); }
        for (bangun, lanjut) in d.bangun {
            self.start_block(bangun);
            for b in &baris { self.emit(b.clone()); }
            self.terminate(format!("br label %{}", lanjut));
        }
    }
}
