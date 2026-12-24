// src/interpreter/urut.rs — satu definisi pengurutan untuk dua mesin

use std::cmp::Ordering;

/// Urutkan STABIL dengan pembanding yang boleh GAGAL.
pub fn urut_stabil<T: Clone, E>(
    v: Vec<T>,
    mut banding: impl FnMut(&T, &T) -> Result<Ordering, E>,
) -> Result<Vec<T>, E> {
    let n = v.len();
    if n < 2 {
        return Ok(v);
    }
    let mut kini = v;
    let mut sisi: Vec<T> = Vec::with_capacity(n);
    let mut lebar = 1usize;
    while lebar < n {
        sisi.clear();
        let mut i = 0usize;
        while i < n {
            let tengah = (i + lebar).min(n);
            let akhir = (i + 2 * lebar).min(n);
            let (mut a, mut b) = (i, tengah);
            while a < tengah && b < akhir {
                // Kanan diambil HANYA kalau tegas lebih kecil: itu yang membuat
                // gabungnya stabil, dan itu pula yang membuat `sort_desc` stabil
                // waktu pembandingnya dibalik.
                if banding(&kini[b], &kini[a])? == Ordering::Less {
                    sisi.push(kini[b].clone());
                    b += 1;
                } else {
                    sisi.push(kini[a].clone());
                    a += 1;
                }
            }
            sisi.extend_from_slice(&kini[a..tengah]);
            sisi.extend_from_slice(&kini[b..akhir]);
            i = akhir;
        }
        std::mem::swap(&mut kini, &mut sisi);
        lebar *= 2;
    }
    Ok(kini)
}

/// Urutkan STABIL dengan pembanding buatan pemakai (`|a, b| ...` yang menjawab angka): urut gabung, `banding(kanan,
/// kiri) < 0` = kanan dulu. Bagian yang sudah urut (kanan pertama lawan kiri terakhir) dilewati, jadi masukan urut
/// linear. Urutan panggilannya terlihat pemakai: harus sama dengan `arr_sort_by` di `src/llvm/lapis.jrg`.
pub fn urut_pembanding<T, E>(
    v: Vec<T>,
    mut banding: impl FnMut(&T, &T) -> Result<i128, E>,
) -> Result<Vec<T>, E> {
    let n = v.len();
    let mut kini: Vec<usize> = (0..n).collect();
    let mut sisi: Vec<usize> = Vec::with_capacity(n);
    let mut lebar = 1usize;
    while lebar < n {
        sisi.clear();
        let mut i = 0usize;
        while i < n {
            let (tengah, akhir) = ((i + lebar).min(n), (i + 2 * lebar).min(n));
            let (mut a, mut b) = (i, tengah);
            if b < akhir && banding(&v[kini[b]], &v[kini[b - 1]])? < 0 {
                // Lebar satu: pasangan itu baru saja dibandingkan.
                if lebar == 1 { sisi.push(kini[b]); b += 1; }
                while a < tengah && b < akhir {
                    if banding(&v[kini[b]], &v[kini[a]])? < 0 { sisi.push(kini[b]); b += 1; }
                    else { sisi.push(kini[a]); a += 1; }
                }
            }
            sisi.extend_from_slice(&kini[a..tengah]);
            sisi.extend_from_slice(&kini[b..akhir]);
            i = akhir;
        }
        std::mem::swap(&mut kini, &mut sisi);
        lebar *= 2;
    }
    let mut isi: Vec<Option<T>> = v.into_iter().map(Some).collect();
    Ok(kini.into_iter().filter_map(|i| isi[i].take()).collect())
}

/// Kunci tabel untuk nilai yang `==`-nya sama dengan kesamaan kuncinya: bilangan bulat dan teks saja. Pecahan
/// (`1 == 1.0`, `0.0 == -0.0`, NaN), rune dan isi bersarang tidak punya kunci.
#[derive(PartialEq, Eq, Hash, Clone, Copy)]
pub enum KunciNilai<'a> { Bulat(i128), Teks(&'a str) }

/// `unique`/`union`/`intersect`/`difference` waktu linear: elemen `a` yang pertama muncul, dan kalau `saring` ada, yang
/// keanggotaannya di sana sesuai. `None` = ada elemen tanpa kunci (atau terlalu pendek untuk untung): pakai `==`.
pub fn himpunan_cepat<'a, T: 'a>(
    a: impl Iterator<Item = &'a T> + Clone,
    saring: Option<(&'a [T], bool)>,
    kunci: impl Fn(&'a T) -> Option<KunciNilai<'a>>,
) -> Option<Vec<&'a T>> {
    if a.clone().take(17).count() + saring.map_or(0, |(b, _)| b.len()) < 17 { return None; }
    let lawan = match saring {
        Some((b, mau)) => Some((b.iter().map(&kunci).collect::<Option<std::collections::HashSet<_>>>()?, mau)),
        None => None,
    };
    let mut ada = std::collections::HashSet::new();
    let mut keluar = Vec::new();
    for x in a {
        let k = kunci(x)?;
        if lawan.as_ref().is_some_and(|(b, mau)| b.contains(&k) != *mau) { continue; }
        if ada.insert(k) { keluar.push(x); }
    }
    Some(keluar)
}

#[cfg(test)]
mod tes {
    use super::*;

    fn naik(a: &i32, b: &i32) -> Result<Ordering, ()> { Ok(a.cmp(b)) }

    #[test]
    fn stabil_untuk_yang_dianggap_sama() {
        // Kunci sama, isi beda: urutan asalnya harus bertahan.
        let v = vec![(1, 'a'), (0, 'b'), (1, 'c'), (0, 'd'), (1, 'e')];
        let hasil = urut_stabil(v, |x, y| Ok::<_, ()>(x.0.cmp(&y.0))).unwrap();
        assert_eq!(hasil, vec![(0, 'b'), (0, 'd'), (1, 'a'), (1, 'c'), (1, 'e')]);
    }

    #[test]
    fn stabil_juga_waktu_pembandingnya_dibalik() {
        // `sort_desc` membalik pembandingnya, bukan membalik hasilnya — kalau
        // ia membalik hasilnya, yang dianggap sama ikut terbalik urutannya.
        let v = vec![(1, 'a'), (0, 'b'), (1, 'c'), (0, 'd')];
        let hasil = urut_stabil(v, |x, y| Ok::<_, ()>(x.0.cmp(&y.0).reverse())).unwrap();
        assert_eq!(hasil, vec![(1, 'a'), (1, 'c'), (0, 'b'), (0, 'd')]);
    }

    #[test]
    fn berhenti_di_pasangan_pertama_yang_gagal() {
        let v = vec![3, 1, 2, 9];
        let hasil: Result<Vec<i32>, &str> = urut_stabil(v, |a, b| {
            if *a == 9 || *b == 9 { Err("tak terbanding") } else { Ok(a.cmp(b)) }
        });
        assert_eq!(hasil, Err("tak terbanding"));
    }

    #[test]
    fn panjang_ganjil_dan_genap_tetap_terurut() {
        for n in 0..40usize {
            let v: Vec<i32> = (0..n as i32).rev().collect();
            let hasil = urut_stabil(v, naik).unwrap();
            assert_eq!(hasil, (0..n as i32).collect::<Vec<_>>(), "n={}", n);
        }
    }

    #[test]
    fn pembanding_stabil_dan_urutan_panggilannya_tetap() {
        let mut jejak = Vec::new();
        let hasil = urut_pembanding(vec![2, 1, 3], |a, b| {
            jejak.push((*a, *b));
            Ok::<_, ()>((*a as i128) - (*b as i128))
        }).unwrap();
        assert_eq!(hasil, vec![1, 2, 3]);
        // Dikunci apa adanya, dan diadu dengan interpreter yang sudah jalan:
        // `a.sort_by(...)` atas `[2, 1, 3]` memang memanggil dua kali.
        assert_eq!(jejak, vec![(1, 2), (3, 2)]);
    }

    #[test]
    fn pembanding_sama_dengan_urut_stabil_dan_linear_atas_masukan_urut() {
        for n in 0..70usize {
            let v: Vec<(usize, usize)> = (0..n).map(|i| ((i * 7919 + 13) % 11, i)).collect();
            let a = urut_pembanding(v.clone(), |x, y| Ok::<_, ()>(x.0 as i128 - y.0 as i128)).unwrap();
            let b = urut_stabil(v, |x, y| Ok::<_, ()>(x.0.cmp(&y.0))).unwrap();
            assert_eq!(a, b, "n={}", n);
        }
        let mut panggil = 0;
        urut_pembanding((0..1024).collect(), |a: &i128, b| { panggil += 1; Ok::<_, ()>(a - b) }).unwrap();
        assert_eq!(panggil, 1023);
    }
}
