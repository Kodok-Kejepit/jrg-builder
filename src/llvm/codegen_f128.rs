// src/llvm/codegen_f128.rs — `f128` di LLVM: nilai `fp128` di IR; `+ - * /` dan bandingan `fadd fp128` dkk. di sasaran
// ber-builtins TF (`fp128_bawaan`, bit-identik dengan pecahan128.c), selain itu dan operasi lain `@jrg_f128_*_p` atas
// PENUNJUK (`pecahan128.c`). Rancangannya di `dokumentasi/src/llvm/rencana-pecahan-simd.md` (P4).

use super::codegen::{Codegen, Val};
use super::types::JrgType;
use crate::interpreter::konversi as k;
use crate::lexer::Span;
use crate::parser::BinaryOp;
use super::codegen_any::{TAG_F128, TAG_F32, TAG_FLOAT, TAG_INT};

/// Bit tanda `f128` sebagai konstanta `i128` IR (bertanda).
const BIT_TANDA: &str = "-170141183460469231731687303715884105728";

/// Konstanta `fp128` IR dari pola bit: `0xL` lalu 64 bit bawah, lalu 64 bit atas (format AsmWriter LLVM).
pub fn konstanta_f128(bit: u128) -> String {
    format!("0xL{:016X}{:016X}", bit as u64, (bit >> 64) as u64)
}

/// Literal pecahan ke `f128`, dibulatkan SEKALI dari teksnya (aturan L) lewat C yang sama dengan acuan.
pub fn literal_f128(v: f64, teks: Option<&str>) -> String {
    let t = teks.map(|t| t.replace('_', "")).unwrap_or_else(|| format!("{:e}", v));
    konstanta_f128(crate::pecahan_c::urai_f128(&t).unwrap_or_else(|| panic!("literal pecahan `{t}` tak terurai C")))
}

/// Satu definisi dengan acuan (`crate::f128`).
pub use crate::f128::bit_bulat_tepat;

impl Codegen {
    fn tempat_f128(&mut self, v: &Val) -> String {
        let p = self.alloca_raw("f128.", "fp128", Some(16));
        self.emit(format!("store fp128 {}, ptr {}, align 16", v.text, p));
        p
    }

    fn muat_f128(&mut self, p: &str) -> Val {
        let r = self.fresh("f128.");
        self.emit(format!("{} = load fp128, ptr {}, align 16", r, p));
        Val { text: r, ty: JrgType::F128 }
    }

    /// Bilangan lain ke `f128`: pecahan tepat, bulat dibulatkan ke terdekat-genap (di atas 113 bit). `None` = bukan
    /// bilangan.
    pub(crate) fn ke_f128(&mut self, v: &Val) -> Option<Val> {
        let keluar = self.alloca_raw("f128.", "fp128", Some(16));
        match &v.ty {
            JrgType::F128 => return Some(v.clone()),
            t if t.is_int() && v.text.parse::<i128>().ok().and_then(bit_bulat_tepat).is_some() => {
                let bit = v.text.parse::<i128>().ok().and_then(bit_bulat_tepat).expect("diperiksa");
                return Some(Val { text: konstanta_f128(bit), ty: JrgType::F128 });
            }
            JrgType::F64 => {
                self.ensure_extern("declare void @jrg_f128_dari_f64_p(ptr, double)", "jrg_f128_dari_f64_p");
                self.emit(format!("call void @jrg_f128_dari_f64_p(ptr {}, double {})", keluar, v.text));
            }
            JrgType::F32 => {
                self.ensure_extern("declare void @jrg_f128_dari_f32_p(ptr, float)", "jrg_f128_dari_f32_p");
                self.emit(format!("call void @jrg_f128_dari_f32_p(ptr {}, float {})", keluar, v.text));
            }
            t if t.is_int() => {
                let bertanda = t.is_signed_int();
                let w = if t.int_bits() == Some(128) { v.text.clone() } else {
                    let r = self.fresh("f128w.");
                    self.emit(format!("{} = {} {} {} to i128", r, if bertanda { "sext" } else { "zext" }, t.llvm_ty(), v.text));
                    r
                };
                let p = self.alloca_raw("f128i.", "i128", Some(16));
                self.emit(format!("store i128 {}, ptr {}, align 16", w, p));
                let f = if bertanda { "jrg_f128_dari_i128_p" } else { "jrg_f128_dari_u128_p" };
                self.ensure_extern(&format!("declare void @{}(ptr, ptr)", f), f);
                self.emit(format!("call void @{}(ptr {}, ptr {})", f, keluar, p));
            }
            _ => return None,
        }
        Some(self.muat_f128(&keluar))
    }

    /// `f128` ke `f64`/`f32`, dibulatkan sekali ke terdekat-genap — HANYA dari konversi tertulis (`as`, `float()`).
    pub(crate) fn f128_sempit(&mut self, v: &Val, ke: &JrgType) -> Val {
        let p = self.tempat_f128(v);
        let (f, ll) = if *ke == JrgType::F32 { ("jrg_f128_ke_f32_p", "float") } else { ("jrg_f128_ke_f64_p", "double") };
        self.ensure_extern(&format!("declare {} @{}(ptr)", ll, f), f);
        let r = self.fresh("f128s.");
        self.emit(format!("{} = call {} @{}(ptr {})", r, ll, f, p));
        Val { text: r, ty: ke.clone() }
    }

    /// Urutan dua `f128`: -1, 0, 1, atau 2 kalau ada NaN.
    pub(crate) fn banding_f128(&mut self, a: &Val, b: &Val) -> String {
        if self.options.fp128_bawaan {
            self.pastikan_fp128_bawaan();
            let c = self.fresh("f128c.");
            self.emit(format!("{} = call i32 @jrg.fp128.banding(fp128 {}, fp128 {})", c, a.text, b.text));
            return c;
        }
        let (pa, pb) = (self.tempat_f128(a), self.tempat_f128(b));
        self.ensure_extern("declare i32 @jrg_f128_banding_p(ptr, ptr)", "jrg_f128_banding_p");
        let c = self.fresh("f128c.");
        self.emit(format!("{} = call i32 @jrg_f128_banding_p(ptr {}, ptr {})", c, pa, pb));
        c
    }

    /// Operator biner dengan sedikitnya satu sisi `f128`; sisi lain bilangan apa pun, dinaikkan ke `f128` (prinsip 4–5).
    pub(crate) fn biner_f128(&mut self, op: &BinaryOp, lv: &Val, rv: &Val, span: Span) -> Result<Val, String> {
        let tolak = |op: &BinaryOp| super::galat::tandai(span, crate::interpreter::pesan_op_biner(
            crate::interpreter::operator::simbol_biner(op), &lv.ty.nama_typeof(), &rv.ty.nama_typeof()));
        let (Some(a), Some(b)) = (self.ke_f128(lv), self.ke_f128(rv)) else { return Err(tolak(op)) };
        let f = match op {
            BinaryOp::Add => "jrg_f128_add_p", BinaryOp::Sub => "jrg_f128_sub_p",
            BinaryOp::Mul => "jrg_f128_mul_p", BinaryOp::Div => "jrg_f128_div_p",
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                let c = self.banding_f128(&a, &b);
                // Bulat 128 bit lawan `f128` dibandingkan TEPAT (`f128::urutan_angka`), bukan lewat pembulatannya.
                let c = if lv.ty == JrgType::I128 { self.banding_bulat_tepat(&c, lv, &b, false) }
                        else if rv.ty == JrgType::I128 { self.banding_bulat_tepat(&c, rv, &a, true) }
                        // `u128` juga tepat (AGI-20261215-04): dulu lewat pembulatannya, `2^120 + 1 == 2^120 as f128`.
                        else if lv.ty == JrgType::U128 { self.banding_u128_tepat(&c, lv, &b, false, span)? }
                        else if rv.ty == JrgType::U128 { self.banding_u128_tepat(&c, rv, &a, true, span)? } else { c };
                return Ok(self.jawab_banding_f128(op, &c));
            }
            BinaryOp::Rem | BinaryOp::Pow => {
                let apa = if *op == BinaryOp::Rem { "%" } else { "**" };
                return Err(super::galat::tandai(span, k::pesan_f128_belum(apa)));
            }
            _ => return Err(tolak(op)),
        };
        if self.options.fp128_bawaan {
            self.pastikan_fp128_bawaan();
            let r = self.fresh("f128.");
            let nama = &f["jrg_f128_".len()..f.len() - 2];
            self.emit(format!("{} = call fp128 @jrg.fp128.{}(fp128 {}, fp128 {})", r, nama, a.text, b.text));
            return Ok(Val { text: r, ty: JrgType::F128 });
        }
        let (pa, pb) = (self.tempat_f128(&a), self.tempat_f128(&b));
        let keluar = self.alloca_raw("f128.", "fp128", Some(16));
        self.ensure_extern(&format!("declare void @{}(ptr, ptr, ptr)", f), f);
        self.emit(format!("call void @{}(ptr {}, ptr {}, ptr {})", f, keluar, pa, pb));
        Ok(self.muat_f128(&keluar))
    }

    /// `-x` tepat: bit tanda dibalik (juga untuk NaN dan nol).
    pub(crate) fn negasi_f128(&mut self, v: &Val) -> Val {
        let (i, x, r) = (self.fresh("f128n."), self.fresh("f128n."), self.fresh("f128n."));
        self.emit(format!("{} = bitcast fp128 {} to i128", i, v.text));
        self.emit(format!("{} = xor i128 {}, {}", x, i, BIT_TANDA));
        self.emit(format!("{} = bitcast i128 {} to fp128", r, x));
        Val { text: r, ty: JrgType::F128 }
    }

    /// Kebenaran seperti pecahan lain: nol (±0) dan NaN salah, selain itu benar.
    pub(crate) fn benar_f128(&mut self, v: &Val) -> Val {
        let nol = Val { text: konstanta_f128(0), ty: JrgType::F128 };
        let c = self.banding_f128(v, &nol);
        let (a, h) = (self.fresh("f128t."), self.fresh("f128t."));
        self.emit(format!("{} = and i32 {}, 1", a, c));
        self.emit(format!("{} = icmp ne i32 {}, 0", h, a));
        self.from_i1(&h)
    }

    pub(crate) fn cetak_f128(&mut self, v: &Val, se: &str) {
        let p = self.tempat_f128(v);
        self.ensure_extern("declare void @jrg_print_f128(ptr, i32)", "jrg_print_f128");
        self.emit(format!("call void @jrg_print_f128(ptr {}, i32 {})", p, se));
    }

    pub(crate) fn teks_f128(&mut self, v: &Val) -> Result<Val, String> {
        let p = self.tempat_f128(v);
        let outp = self.alloca_raw("f128sp.", "ptr", None);
        let outl = self.alloca_raw("f128sl.", "i64", None);
        self.ensure_extern("declare void @jrg_f128_to_str(ptr, ptr, ptr)", "jrg_f128_to_str");
        self.emit(format!("call void @jrg_f128_to_str(ptr {}, ptr {}, ptr {})", p, outp, outl));
        self.join_str(&outp, &outl)
    }

    /// Koersi yang menyentuh `f128` (dari `coerce`). Tempat `f128` melebarkan pecahan lain tepat dan menerima bulat
    /// yang TEPAT (bulat yang tidak tepat gagal keras, aturan `f32`); `f128` keluar cuma ke `bool` (kebenaran).
    pub(crate) fn koersi_f128(&mut self, v: &Val, target: &JrgType) -> Option<Val> {
        let tolak = |cg: &mut Self, pesan: String| {
            cg.lapor_koersi(pesan);
            Val { text: "undef".to_string(), ty: target.clone() }
        };
        if v.ty == JrgType::Never { return None; }
        // Tempat bertag (`TAG_F128`): masuk dikotak; keluar ke `f128` cuma dari kotak `f128`, diperiksa saat jalan seperti
        // `float` (`buka_terperiksa`).
        if *target == JrgType::Any { return None; }
        if v.ty == JrgType::Any { return self.buka_terperiksa(v, target); }
        if v.ty == JrgType::F128 {
            return Some(match target {
                // Pintu `float` lain (`math::` dsb.) yang memakai koersi longgar TIDAK menyempitkan diam-diam.
                JrgType::Bool if self.koersi_longgar => self.benar_f128(v),
                // Ke pecahan lain: kalimat bersama tiga mesin (`konversi::pesan_f128_menyempit`).
                t if t.is_float() => tolak(self, crate::interpreter::konversi::pesan_f128_menyempit(&t.nama_typeof())),
                _ => tolak(self, super::codegen_access::pesan_ganti_jenis("f128", &target.nama_typeof())),
            });
        }
        // `target` = `f128`
        if v.ty.is_float() { return self.ke_f128(v); }
        if v.ty.is_int() {
            if self.koersi_longgar || v.ty.int_bits().is_some_and(|b| b <= 64) { return self.ke_f128(v); }
            return Some(self.bulat_ke_f128_tepat(v));
        }
        Some(tolak(self, super::codegen_access::pesan_ganti_jenis(&v.ty.nama_typeof(), "f128")))
    }

    /// Bulat 128 bit ke tempat `f128`: tepat kalau bit pentingnya paling banyak 113 (mantisa `f128`); selain itu gagal
    /// keras saat jalan, kalimat `pesan_bulat_tak_tepat` (keluarga `f32`).
    fn bulat_ke_f128_tepat(&mut self, v: &Val) -> Val {
        if v.text.parse::<i128>().ok().and_then(bit_bulat_tepat).is_some() { return self.ke_f128(v).expect("bulat"); }
        let f = self.ke_f128(v).expect("bulat");
        let m = if v.ty.is_signed_int() {
            let (neg, min, pilih) = (self.fresh("bft."), self.fresh("bft."), self.fresh("bft."));
            self.emit(format!("{} = icmp slt i128 {}, 0", neg, v.text));
            self.emit(format!("{} = sub i128 0, {}", min, v.text));
            self.emit(format!("{} = select i1 {}, i128 {}, i128 {}", pilih, neg, min, v.text));
            pilih
        } else { v.text.clone() };
        self.ensure_extern("declare i128 @llvm.ctlz.i128(i128, i1)", "llvm.ctlz.i128");
        self.ensure_extern("declare i128 @llvm.cttz.i128(i128, i1)", "llvm.cttz.i128");
        let (lz, tz, a, gagal) = (self.fresh("bft."), self.fresh("bft."), self.fresh("bft."), self.fresh("bft."));
        self.emit(format!("{} = call i128 @llvm.ctlz.i128(i128 {}, i1 false)", lz, m));
        self.emit(format!("{} = call i128 @llvm.cttz.i128(i128 {}, i1 false)", tz, m));
        self.emit(format!("{} = add i128 {}, {}", a, lz, tz));
        // bit penting = 128 − lz − tz > 113 ⇔ lz + tz < 15 (nol: 256, lolos)
        self.emit(format!("{} = icmp ult i128 {}, 15", gagal, a));
        let (vv, ff) = (v.clone(), f.clone());
        self.gagal_bila(&gagal, |cg| cg.panik_bulat_tak_tepat(&vv, &ff, "f128"));
        f
    }

    /// Kalimat `pesan_bulat_tak_tepat` dengan dua angka UTUH (seperti acuan, tanpa `kutip`): dirakit saat jalan dan
    /// diserahkan ke `jrg_panic`. Dipakai tempat `f32` dan `f128`.
    pub(crate) fn panik_bulat_tak_tepat(&mut self, bulat: &Val, hasil: &Val, tipe: &str) {
        let pola = k::pesan_bulat_tak_tepat("\u{E003}", "\u{E004}", tipe);
        let (pre, sisa) = pola.split_once('\u{E003}').unwrap_or((&pola, ""));
        let (tengah, suf) = sisa.split_once('\u{E004}').unwrap_or((sisa, ""));
        let nol = Span { lo: crate::lexer::BytePos(0), hi: crate::lexer::BytePos(0), file_id: 0 };
        let isi = (|| {
            let mut x = self.intern_string(pre);
            for (i, bagian) in [Some(bulat), None, Some(hasil), None].into_iter().enumerate() {
                let y = match bagian {
                    Some(v) if v.ty == JrgType::F128 => self.teks_f128(v)?,
                    Some(v) => self.do_cast(v, &JrgType::Str, nol)?,
                    None => self.intern_string(if i == 1 { tengah } else { suf }),
                };
                x = self.str_concat(&x, &y)?;
            }
            Ok::<Val, String>(x)
        })();
        match isi {
            Ok(t) => {
                let (p, l) = self.split_str(&t);
                self.ensure_extern("declare void @jrg_panic(ptr, i64) cold nounwind noreturn", "jrg_panic");
                self.emit(format!("call void @jrg_panic(ptr {}, i64 {})", p, l));
                self.terminate("unreachable");
            }
            Err(_) => self.panik(&k::pesan_bulat_tak_tepat("?", "?", tipe)),
        }
    }

    fn bit_f128(&mut self, v: &Val) -> String {
        let i = self.fresh("f128i.");
        self.emit(format!("{} = bitcast fp128 {} to i128", i, v.text));
        i
    }

    /// `math::abs` tepat: bit tanda dinolkan.
    pub(crate) fn abs_f128(&mut self, v: &Val) -> Val {
        let (i, r) = (self.bit_f128(v), self.fresh("f128a."));
        let x = self.fresh("f128a.");
        self.emit(format!("{} = and i128 {}, {}", x, i, i128::MAX));
        self.emit(format!("{} = bitcast i128 {} to fp128", r, x));
        Val { text: r, ty: JrgType::F128 }
    }

    /// `math::is_nan` (`nan` = benar) dan `math::is_inf` dari pola bit: eksponen penuh, mantisa bukan/nol.
    pub(crate) fn kelas_f128(&mut self, v: &Val, nan: bool) -> Val {
        let i = self.bit_f128(v);
        let (m, h) = (self.fresh("f128k."), self.fresh("f128k."));
        self.emit(format!("{} = and i128 {}, {}", m, i, i128::MAX));
        let inf = 0x7fffu128 << 112;
        self.emit(format!("{} = icmp {} i128 {}, {}", h, if nan { "ugt" } else { "eq" }, m, inf));
        self.from_i1(&h)
    }

    /// `math::min`/`max` atas dua `f128`, rumus acuan `a < b $ a : b` (NaN ikut apa adanya). Campur jenis ditolak:
    /// acuan menjawab argumen ASLINYA, dan `f128` belum punya bentuk bertag.
    pub(crate) fn minmax_f128(&mut self, a: &Val, b: &Val, min: bool, nama: &str, span: Span) -> Result<Val, String> {
        if a.ty != b.ty {
            let apa = format!("{}` atas `{}` dan `{}", nama, a.ty.nama_typeof(), b.ty.nama_typeof());
            return Err(super::galat::tandai(span, k::pesan_f128_belum(&apa)));
        }
        let c = self.banding_f128(a, b);
        let (p, r) = (self.fresh("f128m."), self.fresh("f128m."));
        self.emit(format!("{} = icmp eq i32 {}, {}", p, c, if min { -1 } else { 1 }));
        self.emit(format!("{} = select i1 {}, fp128 {}, fp128 {}", r, p, a.text, b.text));
        Ok(Val { text: r, ty: JrgType::F128 })
    }

    /// `math::` satu argumen atas `f128`: yang tepat (sqrt, pembulatan) lewat C; transendental ditolak keras.
    pub(crate) fn math1_f128(&mut self, fname: &str, v: &Val, span: Span) -> Result<Val, String> {
        if !matches!(fname, "sqrt" | "floor" | "ceil" | "round" | "trunc") {
            let jrg = if fname == "log" { "ln" } else { fname };
            return Err(super::galat::tandai(span, k::pesan_f128_belum(&format!("math::{}", jrg))));
        }
        let f = format!("jrg_f128_{}_p", fname);
        let p = self.tempat_f128(v);
        let keluar = self.alloca_raw("f128.", "fp128", Some(16));
        self.ensure_extern(&format!("declare void @{}(ptr, ptr)", f), &f);
        self.emit(format!("call void @{}(ptr {}, ptr {})", f, keluar, p));
        Ok(self.muat_f128(&keluar))
    }
}

impl Codegen {
    /// `i1`: dua kotak bilangan (bulat, pecahan, `i128` buram, `f128`) dengan paling sedikit satu `f128` — jalurnya
    /// dinaikkan ke `f128` dengan aturan telanjang (keputusan Agus 2026-12-12). `None` selama `f128` mati (IR tetap).
    pub(crate) fn pakai_f128_bertag(&mut self, l: &Val, r: &Val, lt: &Val, rt: &Val) -> Option<String> {
        if !k::f128_diterima() { return None; }
        let mut bagian = Vec::new();
        for (v, t) in [(l, lt), (r, rt)] {
            let n = self.kotak_bilangan(v, t);
            let (q, b) = (self.fresh("anyq."), self.fresh("anyq."));
            self.emit(format!("{} = icmp eq i32 {}, {}", q, t.text, TAG_F128));
            self.emit(format!("{} = or i1 {}, {}", b, n, q));
            bagian.push((q, b));
        }
        let (a, b, h) = (self.fresh("anyq."), self.fresh("anyq."), self.fresh("anyq."));
        self.emit(format!("{} = and i1 {}, {}", a, bagian[0].1, bagian[1].1));
        self.emit(format!("{} = or i1 {}, {}", b, bagian[0].0, bagian[1].0));
        self.emit(format!("{} = and i1 {}, {}", h, a, b));
        Some(h)
    }

    /// Isi kotak bilangan sebagai `f128` (prasyarat `pakai_f128_bertag`): pecahan melebar tepat, bulat 64 bit tepat,
    /// `i128` buram dibulatkan ke terdekat seperti telanjang (acuan `f128::naik`); plus tempat `i1` "isinya bulat 128
    /// bit" dan tempat `i128` isinya, untuk bandingan TEPAT.
    fn any_ke_f128_rinci(&mut self, v: &Val, tag: &Val, span: Span) -> Result<(Val, String, String), String> {
        let slot = self.alloca_raw("anyf128.", "fp128", Some(16));
        let lebar = self.alloca_raw("anyf128l.", "i1", Some(1));
        let isi = self.alloca_raw("anyf128n.", "i128", Some(16));
        let l = |cg: &mut Codegen, s: &str| cg.fresh_label(s);
        let (l14, lflt, lint, llbr, gab) =
            (l(self, "akf.f128."), l(self, "akf.flt."), l(self, "akf.int."), l(self, "akf.lbr."), l(self, "akf.gab."));
        self.terminate(format!("switch i32 {}, label %{} [ i32 {}, label %{} i32 {}, label %{} i32 {}, label %{} \
             i32 {}, label %{} ]", tag.text, llbr, TAG_F128, l14, TAG_FLOAT, lflt, TAG_F32, lflt, TAG_INT, lint));
        for (blok, ty) in [(l14, JrgType::F128), (lflt, JrgType::pecahan_bawaan()), (lint, JrgType::int_bawaan()), (llbr, JrgType::I128)] {
            self.start_block(blok);
            let x = self.buka_any(v, &ty, span)?;
            let f = self.ke_f128(&x).expect("bilangan");
            self.emit(format!("store fp128 {}, ptr {}, align 16", f.text, slot));
            let bulat = ty == JrgType::I128;
            self.emit(format!("store i1 {}, ptr {}", bulat, lebar));
            if bulat { self.emit(format!("store i128 {}, ptr {}, align 16", x.text, isi)); }
            self.terminate(format!("br label %{}", gab));
        }
        self.start_block(gab);
        Ok((self.muat_f128(&slot), lebar, isi))
    }

    /// Sama dengan `biner_any_f128`, lewat pembantu `@jrg_any_f128_<op>` yang dipancarkan sekali per modul: situsnya
    /// cuma pemeriksaan tag dan satu panggilan (dulu badannya terpancar di tiap situs operator bertag).
    pub(crate) fn panggil_any_f128(&mut self, op: &BinaryOp, l: &Val, r: &Val, span: Span) -> Result<Option<Val>, String> {
        if matches!(op, BinaryOp::Rem | BinaryOp::Pow) {
            self.panik(&k::pesan_f128_belum(if *op == BinaryOp::Rem { "%" } else { "**" }));
            return Ok(None);
        }
        let _ = span;
        let nama = format!("jrg_any_f128_{}", nama_op(op));
        if !self.is_fn_emitted_or_queued(&nama) {
            self.tandai_fn_terpakai(&nama);
            self.antre_fn(super::codegen::KerjaFn::AnyF128 { op: op.clone() });
        }
        let (pa, pb) = (self.alloca_typed("af128a.", &JrgType::Any), self.alloca_typed("af128b.", &JrgType::Any));
        self.emit(format!("store %JrgAny {}, ptr {}", l.text, pa));
        self.emit(format!("store %JrgAny {}, ptr {}", r.text, pb));
        let ty = if hitung_op(op) { JrgType::F128 } else { JrgType::Bool };
        let h = self.fresh("af128.");
        self.emit(format!("{} = call {} @\"{}\"(ptr {}, ptr {})", h, ty.llvm_ty(), nama, pa, pb));
        Ok(Some(Val { text: h, ty }))
    }

    /// Badan `@jrg_any_f128_<op>`; galatnya (bulat `i128` tak tepat) membawa situs pemanggil (`warisi_situs`).
    pub(crate) fn pancarkan_any_f128(&mut self, op: &BinaryOp) -> Result<(), String> {
        let ty = if hitung_op(op) { JrgType::F128 } else { JrgType::Bool };
        self.mulai_fungsi_kosong(ty.clone());
        let nol = Span { lo: crate::lexer::BytePos(0), hi: crate::lexer::BytePos(0), file_id: 0 };
        let (a, b) = (self.load_place("%a", &JrgType::Any), self.load_place("%b", &JrgType::Any));
        let (lt, rt) = (self.tag_any(&a), self.tag_any(&b));
        let lama = std::mem::replace(&mut self.warisi_situs, true);
        let r = self.biner_any_f128(op, &a, &b, &lt, &rt, nol);
        self.warisi_situs = lama;
        let h = r?.ok_or("jalur f128 bertag tanpa hasil")?;
        self.terminate(format!("ret {} {}", ty.llvm_ty(), h.text));
        let badan = self.take_function_body();
        self.tambah_definisi(format!("define internal {} @\"jrg_any_f128_{}\"(ptr %a, ptr %b) {{\n{}}}\n",
            ty.llvm_ty(), nama_op(op), badan));
        self.selesai_fungsi_kosong();
        Ok(())
    }

    /// `op` atas dua kotak yang dinaikkan ke `f128` (`pakai_f128_bertag`): `+ - * /` dan bandingan seperti telanjang,
    /// `%`/`**` gagal keras saat jalan dengan kalimat yang sama. `None` = blok sudah ditutup oleh kegagalan.
    pub(crate) fn biner_any_f128(&mut self, op: &BinaryOp, l: &Val, r: &Val, lt: &Val, rt: &Val, span: Span)
        -> Result<Option<Val>, String>
    {
        let ((a, la, na), (b, lb, nb)) = (self.any_ke_f128_rinci(l, lt, span)?, self.any_ke_f128_rinci(r, rt, span)?);
        match op {
            BinaryOp::Rem | BinaryOp::Pow => {
                self.panik(&k::pesan_f128_belum(if *op == BinaryOp::Rem { "%" } else { "**" }));
                Ok(None)
            }
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                // Sisi yang isinya bulat 128 bit dibandingkan TEPAT (`f128::urutan_angka`).
                let slot = self.alloca_raw("abk.", "i32", Some(4));
                let c0 = self.banding_f128(&a, &b);
                self.emit(format!("store i32 {}, ptr {}", c0, slot));
                for (pl, pn, lawan, balik) in [(la, na, &b, false), (lb, nb, &a, true)] {
                    let (q, ya, lanjut) = (self.fresh("abk."), self.fresh_label("abk.ya."), self.fresh_label("abk.lj."));
                    self.emit(format!("{} = load i1, ptr {}", q, pl));
                    self.terminate(format!("br i1 {}, label %{}, label %{}", q, ya, lanjut));
                    self.start_block(ya);
                    let n = self.fresh("abk.");
                    self.emit(format!("{} = load i128, ptr {}, align 16", n, pn));
                    let kini = self.fresh("abk.");
                    self.emit(format!("{} = load i32, ptr {}", kini, slot));
                    let c = self.banding_bulat_tepat(&kini, &Val { text: n, ty: JrgType::I128 }, lawan, balik);
                    self.emit(format!("store i32 {}, ptr {}", c, slot));
                    self.terminate(format!("br label %{}", lanjut));
                    self.start_block(lanjut);
                }
                let c = self.fresh("abk.");
                self.emit(format!("{} = load i32, ptr {}", c, slot));
                Ok(Some(self.jawab_banding_f128(op, &c)))
            }
            _ => self.biner_f128(op, &a, &b, span).map(Some),
        }
    }
}

fn hitung_op(op: &BinaryOp) -> bool { matches!(op, BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div) }

fn nama_op(op: &BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "add", BinaryOp::Sub => "sub", BinaryOp::Mul => "mul", BinaryOp::Div => "div",
        BinaryOp::Eq => "eq", BinaryOp::Ne => "ne", BinaryOp::Lt => "lt", BinaryOp::Le => "le",
        BinaryOp::Gt => "gt", BinaryOp::Ge => "ge", _ => "lain",
    }
}

impl Codegen {
    /// `@jrg.fp128.{add,sub,mul,div,banding}`, sekali per modul: `weak_odr` supaya tes pembanding bisa memanggilnya,
    /// `alwaysinline` supaya biayanya nol. LLVM menurunkannya ke `__addtf3`/`__lttf2`… (bit-identik, lihat rancangan).
    pub(crate) fn pastikan_fp128_bawaan(&mut self) {
        if !self.declared_externs.insert("jrg.fp128".to_string()) { return; }
        let mut d = String::new();
        for (op, ins) in [("add", "fadd"), ("sub", "fsub"), ("mul", "fmul"), ("div", "fdiv")] {
            d += &format!("define weak_odr fp128 @jrg.fp128.{op}(fp128 %a, fp128 %b) alwaysinline nounwind readnone {{\n\
                entry:\n  %r = {ins} fp128 %a, %b\n  ret fp128 %r\n}}\n");
        }
        d += "define weak_odr i32 @jrg.fp128.banding(fp128 %a, fp128 %b) alwaysinline nounwind readnone {\n\
            entry:\n  %u = fcmp uno fp128 %a, %b\n  %l = fcmp olt fp128 %a, %b\n  %g = fcmp ogt fp128 %a, %b\n\
            %c1 = select i1 %g, i32 1, i32 0\n  %c2 = select i1 %l, i32 -1, i32 %c1\n  %c = select i1 %u, i32 2, i32 %c2\n\
            ret i32 %c\n}\n";
        self.tambah_definisi(d);
    }
}

impl Codegen {
    /// Kode urutan (-1, 0, 1, 2 = NaN) ke jawaban operator banding, aturan `f128::jawab_banding`.
    pub(crate) fn jawab_banding_f128(&mut self, op: &BinaryOp, c: &str) -> Val {
        let h = self.fresh("f128b.");
        match op {
            BinaryOp::Eq => self.emit(format!("{} = icmp eq i32 {}, 0", h, c)),
            BinaryOp::Ne => self.emit(format!("{} = icmp ne i32 {}, 0", h, c)),
            BinaryOp::Lt => self.emit(format!("{} = icmp eq i32 {}, -1", h, c)),
            BinaryOp::Gt => self.emit(format!("{} = icmp eq i32 {}, 1", h, c)),
            // -1, 0 → 0, 1 setelah +1; 1 dan NaN (2) tidak.
            BinaryOp::Le => {
                let g = self.fresh("f128b.");
                self.emit(format!("{} = add i32 {}, 1", g, c));
                self.emit(format!("{} = icmp ult i32 {}, 2", h, g));
            }
            _ => self.emit(format!("{} = icmp ult i32 {}, 2", h, c)),
        }
        self.from_i1(&h)
    }

    /// `u128` lawan `f128` tepat: di bawah 2^127 sama dengan `i128`; di atasnya kedua sisi dikurangi 2^127 (bulatnya
    /// tepat; pecahannya tepat di sekitar 2^127, dan yang jauh lebih besar tetap lebih besar) lalu dibandingkan `i128`.
    fn banding_u128_tepat(&mut self, c: &str, n: &Val, f: &Val, balik: bool, span: Span) -> Result<String, String> {
        let atas = self.fresh("bu.");
        self.emit(format!("{} = icmp slt i128 {}, 0", atas, n.text));
        let slot = self.alloca_raw("bu.", "i32", Some(4));
        let (l_bawah, l_atas, gab) = (self.fresh_label("bu.bawah."), self.fresh_label("bu.atas."), self.fresh_label("bu.gab."));
        self.terminate(format!("br i1 {}, label %{}, label %{}", atas, l_atas, l_bawah));
        self.start_block(l_bawah);
        let r = self.banding_bulat_tepat(c, &Val { text: n.text.clone(), ty: JrgType::I128 }, f, balik);
        self.emit(format!("store i32 {}, ptr {}", r, slot));
        self.terminate(format!("br label %{}", gab));
        self.start_block(l_atas);
        let dua127 = Val { text: konstanta_f128(0x407Eu128 << 112), ty: JrgType::F128 };
        let f2 = self.biner_f128(&BinaryOp::Sub, f, &dua127, span)?;
        let n2 = self.fresh("bu.");
        self.emit(format!("{} = xor i128 {}, {}", n2, n.text, BIT_TANDA));
        let n2 = Val { text: n2, ty: JrgType::I128 };
        let nf = self.ke_f128(&n2).expect("i128 ke f128");
        let c2 = if balik { self.banding_f128(&f2, &nf) } else { self.banding_f128(&nf, &f2) };
        let r2 = self.banding_bulat_tepat(&c2, &n2, &f2, balik);
        self.emit(format!("store i32 {}, ptr {}", r2, slot));
        self.terminate(format!("br label %{}", gab));
        self.start_block(gab);
        let h = self.fresh("bu.");
        self.emit(format!("{} = load i32, ptr {}", h, slot));
        Ok(h)
    }

    /// Urutan TEPAT bulat 128 bit `n` lawan `f128` `f` (`f128::urutan_angka`). `c` urutan pembulatan `n` lawan `f`
    /// (urutan tulis; `balik` = `f` di kiri): pembulatan monoton, jadi `c` ≠ 0 sudah benar; `c` = 0 berarti `f` bulat,
    /// dibandingkan lewat potongannya ke `i128` (di luar 128 bit: `f` lebih besar kalau positif).
    pub(crate) fn banding_bulat_tepat(&mut self, c: &str, n: &Val, f: &Val, balik: bool) -> String {
        let slot = self.alloca_raw("bbt.", "i32", Some(4));
        self.emit(format!("store i32 {}, ptr {}", c, slot));
        let (nol, perbaiki, gab) = (self.fresh("bbt."), self.fresh_label("bbt.fix."), self.fresh_label("bbt.gab."));
        self.emit(format!("{} = icmp eq i32 {}, 0", nol, c));
        self.terminate(format!("br i1 {}, label %{}, label %{}", nol, perbaiki, gab));
        self.start_block(perbaiki);
        let pf = self.tempat_f128(f);
        let r = self.alloca_raw("bbt.", "i128", Some(16));
        self.ensure_extern("declare i32 @jrg_f128_ke_i128_p(ptr, ptr)", "jrg_f128_ke_i128_p");
        let v: Vec<String> = (0..9).map(|_| self.fresh("bbt.")).collect();
        self.emit(format!("{} = call i32 @jrg_f128_ke_i128_p(ptr {}, ptr {})", v[0], r, pf));
        self.emit(format!("{} = load i128, ptr {}, align 16", v[1], r));
        let (a, b) = if balik { (v[1].clone(), n.text.clone()) } else { (n.text.clone(), v[1].clone()) };
        self.emit(format!("{} = icmp slt i128 {}, {}", v[2], a, b));
        self.emit(format!("{} = icmp sgt i128 {}, {}", v[3], a, b));
        self.emit(format!("{} = select i1 {}, i32 1, i32 0", v[4], v[3]));
        self.emit(format!("{} = select i1 {}, i32 -1, i32 {}", v[5], v[2], v[4]));
        // Di luar 128 bit (status bukan 0): `n` < `f` kalau `f` positif.
        let fb = self.fresh("bbt.");
        self.emit(format!("{} = bitcast fp128 {} to i128", fb, f.text));
        self.emit(format!("{} = icmp slt i128 {}, 0", v[6], fb));
        let (kecil, besar) = if balik { ("1", "-1") } else { ("-1", "1") };
        self.emit(format!("{} = select i1 {}, i32 {}, i32 {}", v[7], v[6], besar, kecil));
        let luar = self.fresh("bbt.");
        self.emit(format!("{} = icmp ne i32 {}, 0", luar, v[0]));
        self.emit(format!("{} = select i1 {}, i32 {}, i32 {}", v[8], luar, v[7], v[5]));
        self.emit(format!("store i32 {}, ptr {}", v[8], slot));
        self.terminate(format!("br label %{}", gab));
        self.start_block(gab);
        let h = self.fresh("bbt.");
        self.emit(format!("{} = load i32, ptr {}", h, slot));
        h
    }
}
