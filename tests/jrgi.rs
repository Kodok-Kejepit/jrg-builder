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

/// `jrgi jalan` atas gdb sungguhan: keluaran dan kode keluar tetap milik program, jejaknya menyebut baris dan isi variabel
/// SEBELUM `defer` jalan, dan galat yang ditangkap `tangkap` tidak dilaporkan.
#[test]
#[cfg(target_os = "linux")]
fn jalan_menjelaskan_kegagalan() {
    let ada = |p: &str| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success());
    if !ada(&std::env::var("JRGC_CLANG").unwrap_or_else(|_| "clang".into())) || !ada("gdb") { eprintln!("lewati: clang/gdb tidak ada"); return; }
    let d = bersama::dir_unik("jrg-jrgi-jalan");
    std::fs::create_dir_all(&d).unwrap();
    let jalan = |nama: &str, isi: &str, arg: &[&str]| {
        let p = d.join(nama);
        std::fs::write(&p, isi).unwrap();
        Command::new(env!("CARGO_BIN_EXE_jrgi")).env("JRG_BAHASA", "id").arg("jalan").arg(&p).arg("--").args(arg).output().unwrap()
    };
    let o = jalan("p.jrg", "package main\nimport \"env\"\nstruct Titik { pub x: int, pub y: float }\nenum Bentuk { Kosong, Kotak(int) }\n\
        fn ambil(daftar: []int, ke: int) -> int {\n    let nama = \"Budi\"\n    if ke < 0 {\n        let salah = 1\n        wok(salah)\n    }\n\
        \x20   let isi = daftar[ke]\n    return isi + nama.len()\n}\npub fn main() {\n    let titik = Titik { x: 3, y: 1.0 }\n    let bentuk = Bentuk::Kotak(7)\n    var peta = {\"a\": 5}\n    \
        let r = tangkap(|| ambil([1], 4))\n    wok(\"dulu\", env::args()[1], r.is_err())\n    var hasil = 0\n    hasil = ambil([1, 2], 9)\n    \
        wok(hasil, titik, bentuk, peta)\n}\n", &["dua kata"]);
    let galat = String::from_utf8_lossy(&o.stderr).into_owned();
    assert_eq!((o.status.code(), String::from_utf8_lossy(&o.stdout).as_ref()), (Some(1), "dulu dua kata true\n"), "{}", galat);
    let jejak = galat.split("jejak panggilan").nth(1).unwrap_or_else(|| panic!("tanpa jejak: {}", galat));
    assert_eq!(galat.matches("jejak panggilan").count(), 1, "yang ditangkap ikut dilaporkan: {}", galat);
    for ada in ["ambil  p.jrg:11\n    | let isi = daftar[ke]\n", "    daftar = [1, 2]\n", "    ke = 9\n", "    nama = \"Budi\"\n",
                "main  p.jrg:21\n", "    titik = Titik { x: 3, y: 1.0 }\n", "    bentuk = Kotak(7)\n", "    peta = {\"a\": 5}\n", "    hasil = 0\n"] {
        assert!(jejak.contains(ada), "`{}` tidak ada: {}", ada, galat);
    }
    // Belum berisi di titik gagalnya: tidak ditampilkan.
    assert!(!jejak.contains("\n    isi = ") && !jejak.contains("\n    salah = "), "{}", galat);

    let o = jalan("q.jrg", "package main\nfn beres() { wok(\"beres\") }\npub fn main() {\n    defer beres()\n    exit(3)\n}\n", &[]);
    assert_eq!((o.status.code(), teks(&o).contains("jejak")), (Some(3), false), "{}", teks(&o));
    let o = jalan("r.jrg", "package main\npub fn main() { wok(tidak_ada) }\n", &[]);
    assert!(!o.status.success() && teks(&o).contains("tidak_ada") && !teks(&o).contains("jejak"), "{}", teks(&o));
    let o = Command::new(env!("CARGO_BIN_EXE_jrgi")).envs([("JRG_BAHASA", "id"), ("JRGI_GDB", "/tidak/ada/gdb")]).arg("jalan").arg(d.join("q.jrg")).output().unwrap();
    assert!(o.status.code() == Some(1) && teks(&o).contains("butuh gdb"), "{}", teks(&o));
    let _ = std::fs::remove_dir_all(&d);
}
