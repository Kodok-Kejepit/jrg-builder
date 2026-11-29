// runtime/src/mini.rs — jembatan mini: builtin murni yang intinya bersama `jrgc` (`numerik_inti`, `teks_inti`) dilayani
// di runtime sendiri, dengan ABI `jrg_jembatan` yang sama. `jrg_jembatan` di `primitif.c` mencobanya lebih dulu; yang bukan
// miliknya, atau nilai yang tak ia kenali utuh, diserahkan ke jembatan `jrgc` (`TIDAK`), jadi jawabannya tidak berubah.
use alloc::string::String;
use alloc::vec::Vec;

use crate::json_llvm::{bocorkan, seragamkan, KotakAny, KATA_ARRAY};
use crate::nilai_k::NilaiK;
use crate::{borrow_str, jrg_alloc};

/// Bukan milik jembatan mini: `jrg_jembatan` meneruskannya ke pustaka jembatan.
const TIDAK: i32 = -100;

/// Kotak sebagai `NilaiK`, atau `None` kalau isinya butuh jembatan untuk dibaca utuh (struct, rune, titipan, ..).
unsafe fn ke_nilai(a: &KotakAny) -> Option<NilaiK> {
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
            let isi = (0..s.b as usize).map(|i| ke_nilai(&*p.add(i))).collect::<Option<Vec<_>>>()?;
            NilaiK::Larik { isi, tampil: String::new() }
        }
        _ => return None,
    })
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
        NilaiK::Struktur { .. } | NilaiK::Kanvas(_) | NilaiK::Lain { .. } => return None,
    })
}

/// Apakah `nama` dilayani jembatan mini (dipakai `jrgc` lewat salinan daftar yang sama).
fn milik(nama: &str) -> bool { crate::numerik_inti::NAMA.contains(&nama) || crate::teks_inti::NAMA.contains(&nama) }

/// ABI `jrg_jembatan_panggil` tanpa kait: 0 nilai biasa, -1 galat (kalimatnya di `out`), `TIDAK` bukan milik ini.
/// # Safety
/// `nama`/`args` menunjuk `nl` bita dan `n` kotak yang sah; `out` boleh ditulis.
#[no_mangle]
pub unsafe extern "C" fn jrg_jembatan_mini(nama: *const u8, nl: i64, args: *const KotakAny, n: i64, out: *mut KotakAny) -> i32 {
    let nama = borrow_str(nama, nl);
    if !milik(nama) { return TIDAK; }
    let Some(masuk) = (0..n as usize).map(|i| ke_nilai(&*args.add(i))).collect::<Option<Vec<_>>>() else { return TIDAK };
    match crate::numerik_inti::panggil(nama, &masuk).or_else(|| crate::teks_inti::panggil(nama, &masuk)) {
        None => TIDAK,
        Some(Err(e)) => { let (p, l) = bocorkan(e); out.write(KotakAny { tag: 5, sela: 0, a: p, b: l }); -1 }
        Some(Ok(v)) => match ke_kotak(&v) { Some(x) => { out.write(x); 0 } None => TIDAK },
    }
}
