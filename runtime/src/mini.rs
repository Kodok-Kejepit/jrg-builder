// runtime/src/mini.rs — jembatan mini: builtin murni yang intinya bersama `jrgc` (`numerik_inti`, `teks_inti`,
// `semver_inti`, `gzip_inti`, `xml_inti`, `url_inti`, `toml_inti`) dilayani di runtime sendiri, dengan ABI `jrg_jembatan` yang sama; `primitif.c`
// mencobanya lebih dulu, dan yang bukan miliknya atau tak ia kenali utuh diserahkan ke jembatan `jrgc` (`TIDAK`).
use alloc::string::String;
use alloc::vec::Vec;

use crate::json_llvm::{bocorkan, seragamkan, Dua, KotakAny, KATA_ARRAY, KATA_DICT, LANGKAH};
use crate::nilai_k::{Keluar, NilaiK};
use crate::{borrow_str, jrg_alloc};

/// Bukan milik jembatan mini: `jrg_jembatan` meneruskannya ke pustaka jembatan.
const TIDAK: i32 = -100;

/// Sarang paling dalam yang dibaca, sama dengan `dok::numeric::SARANG_NILAI`; di bawahnya diserahkan ke jembatan.
const SARANG_NILAI: usize = 512;

/// Kotak sebagai `NilaiK`, atau `None` kalau isinya butuh jembatan untuk dibaca utuh (struct, rune, titipan, ..).
unsafe fn ke_nilai(a: &KotakAny) -> Option<NilaiK> { ke_nilai_di(a, 0) }

unsafe fn ke_nilai_di(a: &KotakAny, dalam: usize) -> Option<NilaiK> {
    if dalam >= SARANG_NILAI && matches!(a.tag & 255, 6 | 7) { return None; }
    Some(match a.tag & 255 {
        0 => NilaiK::Nil,
        1 => NilaiK::Bool(a.a & 255 != 0),
        2 => NilaiK::Int(a.a as i64 as i128),
        3 => NilaiK::Float(f64::from_bits(a.a)),
        5 => NilaiK::Str(String::from(borrow_str(a.a as *const u8, a.b as i64))),
        8 => NilaiK::Unit,
        6 => {
            let s = seragamkan(a, KATA_ARRAY);
            let p = s.a as *const KotakAny;
            let isi = (0..s.b as usize).map(|i| ke_nilai_di(&*p.add(i), dalam + 1)).collect::<Option<Vec<_>>>()?;
            NilaiK::Larik { isi, tampil: String::new() }
        }
        7 => {
            let s = seragamkan(a, KATA_DICT);
            let p = s.a as *const u8;
            let field = (0..s.b as usize).map(|i| {
                let pas = p.add(i * LANGKAH as usize);
                let k = *(pas as *const [u64; 2]);
                let kunci = String::from(borrow_str(k[0] as *const u8, k[1] as i64));
                Some((kunci, ke_nilai_di(&*(pas.add(16) as *const KotakAny), dalam + 1)?))
            }).collect::<Option<Vec<_>>>()?;
            NilaiK::Struktur { nama: String::from("dict"), field, tampil: String::new() }
        }
        _ => return None,
    })
}

extern "C" {
    fn jrg_dict_tempat(d: *mut Dua, langkah: i64, jajar: i64, kp: *const u8, kl: i64) -> *mut u8;
    fn jrg_dict_find(p: *const u8, len: i64, langkah: i64, kp: *const u8, kl: i64) -> i64;
    fn jrg_panic_field_dict(p: *const u8, len: i64, langkah: i64, ap: *const u8, al: i64, bp: *const u8, bl: i64) -> !;
}

/// `::field` (`d.k` atas nilai bertag) yang isinya dict: kunci yang hilang dilaporkan dengan kalimat acuan yang
/// disusun saat kompilasi (`depan`, `belakang`); selain dict (tuple, titipan) milik jembatan.
unsafe fn field_dict(a: *const KotakAny, out: *mut KotakAny) -> i32 {
    let (d, k, depan, belakang) = (&*a, &*a.add(1), &*a.add(2), &*a.add(3));
    if d.tag != KATA_DICT || k.tag & 255 != 5 { return TIDAK; }
    let i = jrg_dict_find(d.a as *const u8, d.b as i64, LANGKAH, k.a as *const u8, k.b as i64);
    if i < 0 {
        jrg_panic_field_dict(d.a as *const u8, d.b as i64, LANGKAH, depan.a as *const u8, depan.b as i64, belakang.a as *const u8, belakang.b as i64);
    }
    out.write(*((d.a as *const u8).add(i as usize * LANGKAH as usize + 16) as *const KotakAny));
    0
}

/// `NilaiK` sebagai kotak, bentuk yang sama dengan `ke_any` jembatan; `None` untuk yang di sana jadi titipan.
fn ke_kotak(n: &NilaiK) -> Option<KotakAny> {
    let k = |tag: i32, a: u64, b: u64| KotakAny { tag, sela: 0, a, b };
    Some(match n {
        NilaiK::Nil => k(0, 0, 0),
        NilaiK::Unit => k(8, 0, 0),
        NilaiK::Bool(b) => k(1, *b as u64, 0),
        NilaiK::Int(i) => k(2, i64::try_from(*i).ok()? as u64, 0),
        NilaiK::Float(f) => k(3, f.to_bits(), 0),
        NilaiK::Str(s) => { let (p, l) = bocorkan(s.clone()); k(5, p, l) }
        NilaiK::Larik { isi, .. } => {
            let kotak = isi.iter().map(ke_kotak).collect::<Option<Vec<_>>>()?;
            let buf = jrg_alloc((kotak.len().max(1) * 24) as i64, 8) as *mut KotakAny;
            for (i, x) in kotak.iter().enumerate() { unsafe { buf.add(i).write(*x); } }
            k(KATA_ARRAY, buf as u64, kotak.len() as u64)
        }
        // Dict dari inti bersama (`semver::parse`): kunci urut seperti dict mana pun di runtime.
        NilaiK::Struktur { nama, field, .. } if nama == "dict" => {
            let mut d = Dua { ptr: core::ptr::null_mut(), len: 0 };
            for (kunci, v) in field {
                let x = ke_kotak(v)?;
                let (kp, kl) = bocorkan(kunci.clone());
                unsafe { (jrg_dict_tempat(&mut d, LANGKAH, 8, kp as *const u8, kl as i64).add(16) as *mut KotakAny).write(x); }
            }
            k(KATA_DICT, d.ptr as u64, d.len as u64)
        }
        NilaiK::Struktur { .. } | NilaiK::Kanvas(_) | NilaiK::Lain { .. } => return None,
    })
}

/// Apakah `nama` dilayani jembatan mini (dipakai `jrgc` lewat salinan daftar yang sama).
fn milik(nama: &str) -> bool {
    [crate::numerik_inti::NAMA, crate::teks_inti::NAMA, crate::semver_inti::NAMA, crate::gzip_inti::NAMA, crate::xml_inti::NAMA, crate::url_inti::NAMA, crate::toml_inti::NAMA].iter().any(|d| d.contains(&nama))
}

/// ABI `jrg_jembatan_panggil` tanpa kait: 0 nilai biasa, 1 `Ok`, 3 `Err`, -1 galat (kalimatnya di `out`), `TIDAK` bukan milik ini.
/// # Safety
/// `nama`/`args` menunjuk `nl` bita dan `n` kotak yang sah; `out` boleh ditulis.
#[no_mangle]
pub unsafe extern "C" fn jrg_jembatan_mini(nama: *const u8, nl: i64, args: *const KotakAny, n: i64, out: *mut KotakAny) -> i32 {
    let nama = borrow_str(nama, nl);
    if nama == "::field" && n == 4 { return field_dict(args, out); }
    if !milik(nama) { return TIDAK; }
    let Some(masuk) = (0..n as usize).map(|i| ke_nilai(&*args.add(i))).collect::<Option<Vec<_>>>() else { return TIDAK };
    let jawab = crate::numerik_inti::panggil(nama, &masuk).or_else(|| crate::teks_inti::panggil(nama, &masuk))
        .map(|r| r.map(Keluar::Nilai)).or_else(|| crate::semver_inti::panggil(nama, &masuk))
        .or_else(|| crate::gzip_inti::panggil(nama, &masuk))
        .or_else(|| crate::xml_inti::panggil(nama, &masuk))
        .or_else(|| crate::url_inti::panggil(nama, &masuk))
        .or_else(|| crate::toml_inti::panggil(nama, &masuk));
    let (kode, v) = match jawab {
        None => return TIDAK,
        Some(Err(e)) => { let (p, l) = bocorkan(e); out.write(KotakAny { tag: 5, sela: 0, a: p, b: l }); return -1; }
        Some(Ok(Keluar::Nilai(v))) => (0, v),
        Some(Ok(Keluar::Ok(v))) => (1, v),
        Some(Ok(Keluar::Err(v))) => (3, v),
    };
    match ke_kotak(&v) { Some(x) => { out.write(x); kode } None => TIDAK }
}
