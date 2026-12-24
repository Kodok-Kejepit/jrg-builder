// tests/jrgi.rs — `jrgi biner` atas biner `--emit-llvm` sungguhan: jumlahnya pas, asalnya benar, yang bukan biner JRG ditolak.

mod bersama;
use std::path::Path;
use std::process::{Command, Output};

fn jrgi(p: &Path, sisa: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_jrgi")).env("JRG_BAHASA", "id").arg("biner").arg(p).args(sisa).output().expect("jrgi")
}

fn teks(o: &Output) -> String { format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)) }

/// Bilangan sesudah `"kunci":` pertama di JSON-nya.
fn angka(j: &str, kunci: &str) -> u64 {
    let i = j.find(&format!("\"{}\":", kunci)).unwrap_or_else(|| panic!("`{}` tidak ada: {}", kunci, j)) + kunci.len() + 3;
    j[i..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or_else(|_| panic!("`{}` bukan angka: {}", kunci, j))
}

#[test]
#[cfg(target_os = "linux")]
fn isi_biner_dibaca_benar() {
    let clang = std::env::var("JRGC_CLANG").unwrap_or_else(|_| "clang".into());
    if !Command::new(clang).arg("--version").output().is_ok_and(|o| o.status.success()) { eprintln!("lewati: clang tidak ada"); return; }
    let d = bersama::dir_unik("jrg-jrgi");
    std::fs::create_dir_all(&d).unwrap();
    let sumber = d.join("p.jrg");
    std::fs::write(&sumber, "package main\nfn faktorial(n: int) -> int {\n    if n < 2 { return 1 }\n    return n * faktorial(n - 1)\n}\n\
        pub fn main() { wok(faktorial(5)) }\n").unwrap();
    let bangun = |nama: &str, opsi: &[&str]| {
        let p = d.join(nama);
        let o = Command::new(env!("CARGO_BIN_EXE_jrgc")).arg(&sumber).args(["--emit-llvm", "--no-run", "-o"]).arg(&p).args(opsi).output().unwrap();
        assert!(p.is_file(), "{}", teks(&o));
        p
    };
    let g = bangun("dbg", &["-g"]);
    let j = teks(&jrgi(&g, &["--json", "--semua"]));
    assert!(j.contains("\"info_debug\":true") && j.contains(&format!("\"versi_jrgc\":\"{}\"", env!("CARGO_PKG_VERSION"))), "{}", j);
    assert!(j.contains("{\"nama\":\"faktorial\",") && j.contains("\"asal\":\"program\"}"), "{}", j);
    // Tiap byte berkas masuk tepat satu bagian.
    let besar = std::fs::metadata(&g).unwrap().len();
    assert_eq!(angka(&j, "byte"), besar);
    assert_eq!(["kode", "data", "debug", "simbol", "lain"].iter().map(|k| angka(&j, k)).sum::<u64>(), besar, "{}", j);

    let polos = teks(&jrgi(&bangun("polos", &[]), &[]));
    assert!(polos.contains("tidak ada (bangun dengan `--emit-llvm -g`)") && polos.contains("runtime JRG"), "{}", polos);
    let strip = teks(&jrgi(&bangun("strip", &["--strip"]), &[]));
    assert!(strip.contains("tabel simbolnya sudah dibuang"), "{}", strip);

    // Lewat `jrgc --jrgi` dan nama Inggrisnya: jawaban yang sama, dalam bahasa yang diminta.
    let o = Command::new(env!("CARGO_BIN_EXE_jrgc")).env("JRG_BAHASA", "en").args(["--jrgi", "binary"]).arg(&g).output().unwrap();
    assert!(o.status.success() && teks(&o).contains("machine code by origin"), "{}", teks(&o));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn yang_bukan_biner_jrg_ditolak() {
    let d = bersama::dir_unik("jrg-jrgi-tolak");
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("p.jrg");
    std::fs::write(&p, "package main\n").unwrap();
    for (jalur, pesan) in [(p.as_path(), "bukan biner"), (d.as_path(), "bukan berkas biasa"), (Path::new("/tidak/ada"), "tidak bisa dibaca")] {
        let o = jrgi(jalur, &[]);
        assert!(o.status.code() == Some(1) && o.stdout.is_empty() && teks(&o).contains(pesan), "{:?}: {}", jalur, teks(&o));
    }
    // Biner orang lain: ditolak, atau disebut tidak bisa dipastikan kalau tabel simbolnya sudah dibuang.
    #[cfg(target_os = "linux")]
    {
        let o = Command::new(env!("CARGO_BIN_EXE_jrgi")).env("JRG_BAHASA", "en").args(["binary", "/bin/sh"]).output().unwrap();
        assert!(teks(&o).contains("not made by `jrgc`") || teks(&o).contains("symbol table was removed"), "{}", teks(&o));
    }
    let _ = std::fs::remove_dir_all(&d);
}
