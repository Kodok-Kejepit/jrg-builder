// src/jrgi/modul.rs — ukuran kode per modul dan builtin berbahasa JRG yang ikut, dari catatan `.jrgi` di biner `-g`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use super::elf::Elf;
use super::{asal, json, ukuran, Asal};
use crate::kutip_inti::lolos_utuh;
use crate::llvm::{debug::SEKSI_CATATAN, modul::NAMA_LAPIS};
use crate::terjemah::pilih;

#[derive(Debug, PartialEq)]
pub(super) struct Isi {
    /// Berkas sumber (kosong = buatan kompilator), byte, jumlah fungsi; terbesar dulu.
    modul: Vec<(String, u64, usize)>,
    builtin: BTreeSet<String>,
}

fn urai(b: &[u8]) -> HashMap<String, String> {
    let (mut h, mut kini) = (HashMap::new(), String::new());
    for l in String::from_utf8_lossy(b).lines() {
        match l.strip_prefix("m\t") { Some(m) => kini = m.to_string(), None => { h.insert(l.to_string(), kini.clone()); } }
    }
    h
}

/// Berkas pemilik simbol; clang menambah akhiran (`.llvm.7`, `.cold`) di fungsi yang dipecahnya.
fn pemilik<'a>(milik: &'a HashMap<String, String>, simbol: &str) -> Option<&'a str> {
    let mut s = simbol;
    loop {
        if let Some(m) = milik.get(s) { return Some(m); }
        s = s.rsplit_once('.')?.0;
    }
}

/// `m3$arr_flatten__datar$i64` jadi `arr::flatten`; yang tidak ada di daftar builtin (pembantu lapis, closure di dalamnya) dilewati.
fn builtin(simbol: &str) -> Option<String> {
    let nama = simbol.split_once('$')?.1.split(['$', '.']).next()?;
    let (ns, item) = nama.split_once('_')?;
    let item = match item.strip_prefix("metode__") { Some(m) => m, None => item.split("__").next()? };
    let penuh = format!("{}::{}", ns, item);
    (matches!(ns, "Option" | "Result") || crate::vm::daftar_builtin().contains(&penuh)).then_some(penuh)
}

pub(super) fn baca(e: &Elf) -> Result<Option<Isi>, String> {
    let Some(b) = e.seksi(SEKSI_CATATAN)? else { return Ok(None) };
    if !e.ada_simbol { return Ok(None); }
    let milik = urai(b);
    let (mut m, mut bawaan): (BTreeMap<&str, (u64, usize)>, _) = (BTreeMap::new(), BTreeSet::new());
    for f in e.fungsi.iter().filter(|f| asal(e, f) == Asal::Program) {
        let dari = pemilik(&milik, &f.nama).unwrap_or("");
        let x = m.entry(dari).or_default();
        *x = (x.0.saturating_add(f.uk), x.1 + 1);
        if dari == NAMA_LAPIS { bawaan.extend(builtin(&f.nama)); }
    }
    let mut modul: Vec<_> = m.into_iter().map(|(n, (b, j))| (n.to_string(), b, j)).collect();
    modul.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(Some(Isi { modul, builtin: bawaan }))
}

pub(super) fn sebagai_teks(i: Option<&Isi>) -> String {
    let Some(i) = i else {
        return pilih("\nukuran per modul tidak tercatat di biner ini (bangun dengan `--emit-llvm -g`)\n",
            "\nsizes per module are not recorded in this binary (build with `--emit-llvm -g`)\n").into();
    };
    let pendek = |n: &str| Path::new(n).file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut s = String::from(pilih("\nkode program per modul\n", "\nprogram code by module\n"));
    for (n, b, j) in &i.modul {
        let p = pendek(n);
        let nama = match n.as_str() {
            "" => pilih("<buatan kompilator>", "<made by the compiler>").to_string(),
            NAMA_LAPIS => pilih("<builtin JRG>", "<JRG builtins>").to_string(),
            // Dua modul bernama sama di folder berbeda ditulis utuh.
            _ if i.modul.iter().filter(|x| pendek(&x.0) == p).count() > 1 => n.clone(),
            _ => p,
        };
        s.push_str(&format!("  {:<22}{:>10}  {} {}\n", lolos_utuh(&nama), ukuran(*b), j, pilih("fungsi", "functions")));
    }
    if !i.builtin.is_empty() {
        s.push_str(pilih("\nbuiltin berbahasa JRG yang ikut\n", "\nbuiltins written in JRG that are included\n"));
        for baris in i.builtin.iter().collect::<Vec<_>>().chunks(4) {
            s.push_str(format!("  {}", baris.iter().map(|b| format!("{:<24}", lolos_utuh(b))).collect::<String>()).trim_end());
            s.push('\n');
        }
    }
    s
}

pub(super) fn sebagai_json(i: Option<&Isi>) -> String {
    let Some(i) = i else { return "\"modul\":null,\"builtin\":null".into() };
    let modul: Vec<String> = i.modul.iter().map(|(n, b, j)| format!("{{\"berkas\":{},\"byte\":{},\"fungsi\":{}}}", json(n), b, j)).collect();
    format!("\"modul\":[{}],\"builtin\":[{}]", modul.join(","), i.builtin.iter().map(|b| json(b)).collect::<Vec<_>>().join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simbol_dikembalikan_ke_berkas_dan_builtinnya() {
        let m = urai(b"m\tp.jrg\nmain\nTitik.geser\nm\t<lapis>\nm2$arr_flatten__datar$i64\n");
        assert_eq!((pemilik(&m, "main"), pemilik(&m, "Titik.geser.llvm.77"), pemilik(&m, "tampil.1")), (Some("p.jrg"), Some("p.jrg"), None));
        assert_eq!(pemilik(&m, "m2$arr_flatten__datar$i64"), Some(NAMA_LAPIS));
    }

    /// Tiap fungsi `ns_nama` di lapis terbaca sebagai builtin; yang tidak, cuma pembantu yang disebut di sini.
    #[test]
    fn nama_lapis_jadi_nama_builtin() {
        let (mut n, mut lain) = (0, Vec::new());
        for l in include_str!("../llvm/lapis.jrg").lines() {
            let Some(f) = l.strip_prefix("pub fn ").or_else(|| l.strip_prefix("fn ")) else { continue };
            let f = f.split(['<', '(']).next().unwrap();
            match builtin(&format!("m2${}$i64", f)) { Some(_) => n += 1, None if !f.starts_with('_') => lain.push(f), None => {} }
        }
        assert_eq!(lain, ["arr_metode__starts_with", "arr_metode__ends_with", "json_tulis__larik", "json_tulis__dict"]);
        assert!(n > 100, "cuma {} fungsi lapis terbaca", n);
        assert_eq!((builtin("closure.4"), builtin("m2$Option_unwrap_or$i64")), (None, Some("Option::unwrap_or".into())));
    }
}
