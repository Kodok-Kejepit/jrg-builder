// tests/jrgi.rs — `jrgi biner`, `jalan`, dan `debug` atas biner `--emit-llvm` sungguhan.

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
        Command::new("timeout").args(["-k", "5", "90", env!("CARGO_BIN_EXE_jrgi")]).env("JRG_BAHASA", "id").arg("jalan").arg(&p).arg("--").args(arg).output().unwrap()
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
    // Nama yang diikat pola tampil dengan isinya; yang membayangi di blok dalam menang.
    let o = jalan("s.jrg", "package main\nenum E { A(int), B }\npub fn main() {\n    let e = E::A(9)\n    let b = 1\n    match e {\n        E::A(z) => {\n\
        \x20           let b = 0\n            wok(z / b)\n        }\n        E::B => wok(b)\n    }\n}\n", &[]);
    assert!(teks(&o).contains("  main  s.jrg:9\n") && teks(&o).contains("    z = 9\n") && teks(&o).contains("    b = 0\n") && !teks(&o).contains("    b = 1\n"), "{}", teks(&o));
    let o = jalan("r.jrg", "package main\npub fn main() { wok(tidak_ada) }\n", &[]);
    assert!(!o.status.success() && teks(&o).contains("tidak_ada") && !teks(&o).contains("jejak"), "{}", teks(&o));
    let o = Command::new(env!("CARGO_BIN_EXE_jrgi")).envs([("JRG_BAHASA", "id"), ("JRGI_GDB", "/tidak/ada/gdb")]).arg("jalan").arg(d.join("q.jrg")).output().unwrap();
    assert!(o.status.code() == Some(1) && teks(&o).contains("butuh gdb"), "{}", teks(&o));
    let _ = std::fs::remove_dir_all(&d);
}

/// Sesi `jrgi debug` lewat pipa: titik henti, langkah, nilai, jejak, galat, dan sisa stdin tetap milik program.
#[test]
#[cfg(target_os = "linux")]
fn sesi_debug_menjawab_perintah() {
    let ada = |p: &str| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success());
    if !ada(&std::env::var("JRGC_CLANG").unwrap_or_else(|_| "clang".into())) || !ada("gdb") { eprintln!("lewati: clang/gdb tidak ada"); return; }
    let d = bersama::dir_unik("jrg-jrgi-debug");
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("p.jrg");
    std::fs::write(&p, "package main\nstruct Titik { pub x: int }\nfn bagi(a: int, b: int) -> int {\n    let hasil = a / b\n    return hasil\n}\n\
        pub fn main() {\n    let t = Titik { x: 3 }\n    var peta = {\"satu\": [4, 5]}\n    let nama = tok()\n    wok(\"halo\", nama)\n    \
        let s = bagi(6, 2)\n    wok(s, t, peta)\n    wok(bagi(1, 0))\n}\n").unwrap();
    // Dikirim bertahap seperti orang mengetik: `tok()` membaca pipa berpenyangga dan akan menelan perintah berikutnya.
    let sesi = |awal: &str, tunggu: &str, sisa: &str| {
        use std::io::{BufRead, BufReader, Read, Write};
        // Berbatas waktu: sesi yang macet harus merah dengan keluarannya, bukan menggantung suite.
        let mut a = Command::new("timeout").args(["-k", "5", "90", env!("CARGO_BIN_EXE_jrgi")]).env("JRG_BAHASA", "id").arg("debug").arg(&p)
            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
        let (mut tulis, mut baca, mut keluar) = (a.stdin.take().unwrap(), BufReader::new(a.stdout.take().unwrap()), String::new());
        tulis.write_all(awal.as_bytes()).unwrap();
        while !tunggu.is_empty() && !keluar.contains(tunggu) && baca.read_line(&mut keluar).unwrap() > 0 {}
        let _ = tulis.write_all(sisa.as_bytes());
        drop(tulis);
        baca.read_to_string(&mut keluar).unwrap();
        let mut o = a.wait_with_output().unwrap();
        o.stdout = keluar.into_bytes();
        o
    };
    let o = sesi("lihat t\nhenti 4\nbreak tidak_ada\nhenti 99\nlangkah\nlihat t.x\nn\nlihat peta[\"satu\"][-1]\nlihat peta[\"dua\"]\nn\nBudi\n", "p.jrg:11\n", "lanjut\n\
        lihat a\nlihat hasil\nlangkah\nprint hasil\nnaik\nlihat nama\nnaik\nturun\nhapus 1\nhapus 1\nngawur\nkeluar\nlanjut\nlokal\nlanjut\n");
    let s = String::from_utf8_lossy(&o.stdout).into_owned();
    let mut sisa = s.as_str();
    for cari in ["  main  p.jrg:8\n", "`t` tidak ada atau belum berisi", "titik henti 1: 4\n", "tidak ada kode program di `tidak_ada`",
        "tidak ada kode program di `99`", "  main  p.jrg:9\n", "t.x = 3\n", "  main  p.jrg:10\n", "peta[\"satu\"][-1] = 5\n", "kunci itu tidak ada",
        "  main  p.jrg:11\n", "halo Budi\n", "  bagi  p.jrg:4\n", "a = 6\n", "`hasil` tidak ada atau belum berisi", "  bagi  p.jrg:5\n", "hasil = 3\n",
        "  main  p.jrg:12\n", "nama = \"Budi\"\n", "sudah di ujung", "  bagi  p.jrg:5\n", "titik henti nomor 1 tidak ada", "perintah `ngawur` tidak dikenal",
        "  main  p.jrg:12\n", "3 Titik {x: 3} dict {satu: [4, 5]}\n", "program gagal di sini:\n  bagi  p.jrg:4\n", "    a = 1\n    b = 0\n", "program selesai (kode 1)\n"] {
        let i = sisa.find(cari).unwrap_or_else(|| panic!("`{}` tidak ada sesudahnya:\n{}\n{}", cari, s, String::from_utf8_lossy(&o.stderr)));
        sisa = &sisa[i + cari.len()..];
    }
    assert_eq!(o.status.code(), Some(1), "{}", s);
    let o = sesi("selesai\n", "", "");
    assert!(o.status.success() && !teks(&o).contains("halo"), "{}", teks(&o));
    let _ = std::fs::remove_dir_all(&d);
}
