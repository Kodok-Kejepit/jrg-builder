// tests/jrgi.rs — perintah `jrgi` atas biner `--emit-llvm` sungguhan.

mod bersama;

/// Baris terakhir sebuah keluaran, dan itu harus JSON yang sah.
fn json_akhir(b: &[u8]) -> String {
    let s = String::from_utf8_lossy(b);
    let j = s.lines().last().unwrap_or_default().to_string();
    assert!(jrgc::json_inti::urai(&j).is_ok(), "bukan JSON: {}", s);
    j
}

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
    std::fs::write(d.join("bantu.jrg"), "package bantu\npub struct Titik { pub x: int }\nimpl Titik { pub fn dua(self) -> int { return self.x * 2 } }\n\
        pub fn tiga(n: int) -> int { return Titik { x: n }.dua() + n }\n").unwrap();
    std::fs::write(&sumber, "package main\nimport \"bantu\"\nfn faktorial(n: int) -> int {\n    if n < 2 { return 1 }\n    return n * faktorial(n - 1)\n}\n\
        pub fn main() { wok(faktorial(5), bantu::tiga(4), arr::count_if([1, 2, 3], |x| x > 1)) }\n").unwrap();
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

    // Kode program terbagi habis ke modulnya, dan method milik modul ikut modul itu.
    let modul = j.split("\"modul\":[").nth(1).and_then(|m| m.split(']').next()).unwrap_or_else(|| panic!("tanpa modul: {}", j));
    let program = angka(j.split("\"asal\":{\"program\":").nth(1).unwrap(), "byte");
    assert_eq!(modul.split('{').skip(1).map(|m| angka(m, "byte")).sum::<u64>(), program, "{}", j);
    let bantu = modul.split('{').find(|m| m.contains("/bantu.jrg\"")).unwrap_or_else(|| panic!("{}", modul));
    assert_eq!(angka(bantu, "fungsi"), 2, "{}", modul);
    assert!(modul.contains("/p.jrg\"") && j.contains("\"builtin\":[\"arr::count_if\"]"), "{}", j);
    let t = teks(&jrgi(&g, &[]));
    assert!(t.contains("kode program per modul\n") && t.contains("  bantu.jrg  ") && t.contains("yang ikut\n  arr::count_if\n"), "{}", t);

    let polos = teks(&jrgi(&bangun("polos", &[]), &[]));
    assert!(polos.contains("per modul tidak tercatat"), "{}", polos);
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

    let berjson = |arg: &[&str]| Command::new("timeout").args(["-k", "5", "90", env!("CARGO_BIN_EXE_jrgi"), "jalan", "--json"]).args(arg).output().unwrap();
    let o = berjson(&[d.join("p.jrg").to_str().unwrap(), "--", "dua kata"]);
    let j = json_akhir(&o.stderr);
    assert_eq!((o.status.code(), String::from_utf8_lossy(&o.stdout).as_ref()), (Some(1), "dulu dua kata true\n"), "{}", teks(&o));
    for ada in ["{\"kode\":1,\"sinyal\":null,\"gagal\":[[{\"fungsi\":\"ambil\",\"berkas\":\"", "/p.jrg\",\"baris\":11,\"sumber\":\"let isi = daftar[ke]\",\"variabel\":[",
                "{\"nama\":\"nama\",\"nilai\":\"\\\"Budi\\\"\"}", "{\"nama\":\"bentuk\",\"nilai\":\"Kotak(7)\"}", "\"terpotong\":false}"] {
        assert!(j.contains(ada), "`{}` tidak ada: {}", ada, j);
    }
    assert!(!j.contains("\"nama\":\"isi\"") && !j.contains("\"nama\":\"salah\""), "{}", j);

    let o = jalan("q.jrg", "package main\nfn beres() { wok(\"beres\") }\npub fn main() {\n    defer beres()\n    exit(3)\n}\n", &[]);
    assert_eq!((o.status.code(), teks(&o).contains("jejak")), (Some(3), false), "{}", teks(&o));
    let o = berjson(&[d.join("q.jrg").to_str().unwrap()]);
    assert_eq!((o.status.code(), json_akhir(&o.stderr).as_str()), (Some(3), "{\"kode\":3,\"sinyal\":null,\"gagal\":[],\"terpotong\":false}"));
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

/// Klien DAP kecil: tiap pesan yang datang disimpan urut, dan `sampai` menunggu yang memuat potongan tertentu.
#[cfg(target_os = "linux")]
struct Klien { anak: std::process::Child, tulis: Option<std::process::ChildStdin>, baca: std::io::BufReader<std::process::ChildStdout>, seq: usize, semua: Vec<String>, dilihat: usize }

#[cfg(target_os = "linux")]
impl Klien {
    /// `d` jadi folder sementaranya, jadi proses dan berkas yang tertinggal pasti miliknya.
    fn baru(d: &Path) -> Self {
        // Berbatas waktu: sesi yang macet harus merah dengan pesan-pesannya, bukan menggantung suite.
        let mut anak = Command::new("timeout").args(["-k", "5", "120", env!("CARGO_BIN_EXE_jrgi"), "dap"]).env("JRG_BAHASA", "id").env("TMPDIR", d)
            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let (tulis, baca) = (anak.stdin.take(), std::io::BufReader::new(anak.stdout.take().unwrap()));
        Klien { anak, tulis, baca, seq: 0, semua: Vec::new(), dilihat: 0 }
    }
    fn kirim(&mut self, perintah: &str, a: &str) {
        self.seq += 1;
        let j = format!("{{\"seq\":{},\"type\":\"request\",\"command\":\"{}\",\"arguments\":{}}}", self.seq, perintah, a);
        std::io::Write::write_all(self.tulis.as_mut().unwrap(), format!("Content-Length: {}\r\n\r\n{}", j.len(), j).as_bytes()).unwrap();
    }
    fn terima(&mut self) -> Option<String> {
        use std::io::{BufRead, Read};
        let mut l = String::new();
        self.baca.read_line(&mut l).ok().filter(|n| *n > 0)?;
        let n = l.trim().strip_prefix("Content-Length: ").unwrap_or_else(|| panic!("bukan DAP: {}", l)).parse().unwrap();
        self.baca.read_line(&mut l).unwrap();
        let mut b = vec![0u8; n];
        self.baca.read_exact(&mut b).unwrap();
        Some(json_akhir(&b))
    }
    /// Pesan berikutnya (sesudah yang terakhir ditunggu) yang memuat `cari`.
    fn sampai(&mut self, cari: &str) -> String {
        loop {
            while self.dilihat < self.semua.len() {
                self.dilihat += 1;
                if self.semua[self.dilihat - 1].contains(cari) { return self.semua[self.dilihat - 1].clone(); }
            }
            let Some(m) = self.terima() else { panic!("`{}` tidak datang:\n{}", cari, self.semua.join("\n")) };
            self.semua.push(m);
        }
    }
    /// Mengirim permintaan dan menunggu jawabannya sendiri.
    fn minta(&mut self, perintah: &str, a: &str) -> String {
        self.kirim(perintah, a);
        self.sampai(&format!("\"request_seq\":{},", self.seq))
    }
    fn mulai(&mut self, p: &Path, lain: &str) {
        assert!(self.minta("initialize", "{\"adapterID\":\"jrg\"}").contains("\"supportsConfigurationDoneRequest\":true"));
        let m = self.minta("launch", &format!("{{\"program\":\"{}\"{}}}", p.display(), lain));
        assert!(m.contains("\"success\":true"), "{}\n{}", m, self.semua.join("\n"));
        self.sampai("\"initialized\"");
    }
    fn henti(&mut self, p: &Path, baris: &str) -> String {
        self.minta("setBreakpoints", &format!("{{\"source\":{{\"path\":\"{}\"}},\"breakpoints\":[{}]}}", p.display(), baris))
    }
    /// Baris paling atas di tumpukan.
    fn di(&mut self) -> String { self.minta("stackTrace", "{\"threadId\":1}") }
    /// Nomor `variablesReference` milik `nama` di jawaban `m`.
    fn rujukan(m: &str, nama: &str) -> usize {
        let m = m.split(&format!("\"name\":\"{}\"", nama)).nth(1).unwrap_or_else(|| panic!("`{}` tidak ada: {}", nama, m));
        m.split("\"variablesReference\":").nth(1).unwrap().split([',', '}']).next().unwrap().parse().unwrap()
    }
    fn lokal(&mut self, bingkai: usize) -> String {
        let m = self.minta("scopes", &format!("{{\"frameId\":{}}}", bingkai));
        let n = Self::rujukan(&m, "Lokal");
        self.isi(n)
    }
    fn isi(&mut self, n: usize) -> String { self.minta("variables", &format!("{{\"variablesReference\":{}}}", n)) }
    fn tutup(mut self) {
        self.kirim("disconnect", "{}");
        self.sampai("\"command\":\"disconnect\",\"success\":true");
        self.tulis = None;
        while self.terima().is_some() {}
        assert_eq!(self.anak.wait().unwrap().code(), Some(0), "{}", self.semua.join("\n"));
    }
}

/// `jrgi dap` dari sudut editor: titik henti, tumpukan, isi nilai bertingkat, langkah, galat program, jeda, dan akhir sesi.
#[test]
#[cfg(target_os = "linux")]
fn dap_melayani_editor() {
    let ada = |p: &str| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success());
    if !ada(&std::env::var("JRGC_CLANG").unwrap_or_else(|_| "clang".into())) || !ada("gdb") { eprintln!("lewati: clang/gdb tidak ada"); return; }
    let d = bersama::dir_unik("jrg-jrgi-dap");
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("p.jrg");
    std::fs::write(&p, "package main\nimport \"env\"\nstruct Titik { pub x: int, pub y: (int, bool) }\nfn bagi(a: int, b: int) -> int {\n    let hasil = a / b\n    return hasil\n}\n\n\
        pub fn main() {\n    let t = Titik { x: 3, y: (4, true) }\n    let peta = {\"satu\": [4, 5], \"dua\": []}\n    wok(\"halo\", env::args()[1])\n    eprint(\"awas\")\n    \
        let s = bagi(6, 2)\n    wok(s, t, peta)\n    wok(bagi(1, 0))\n    akhir()\n}\nfn akhir() {\n    wok(1)\n\n    wok(2)\n}\n").unwrap();
    let mut k = Klien::baru(&d);
    k.mulai(&p, ",\"args\":[\"dua kata\"]");
    // Baris 21 kosong di dalam fungsi: bergeser dan dikabarkan. Baris 8 di luar fungsi: ditolak, tidak dipindah ke fungsi lain.
    let m = k.henti(&p, "{\"line\":5},{\"line\":21},{\"line\":8},{\"line\":999},{\"line\":6,\"condition\":\"a > 1\"}");
    assert!(m.contains("\"verified\":true,\"line\":5}") && m.contains("\"verified\":true,\"line\":22}") && m.matches("tidak ada kode program di tempat ini").count() == 2
        && m.contains("bersyarat belum didukung"), "{}", m);
    k.henti(&p, "{\"line\":5}");
    k.minta("configurationDone", "{}");
    // Keluaran program sampai SEBELUM kabar bahwa ia berhenti.
    k.sampai("\"output\":\"halo dua kata\\n\"");
    k.sampai("{\"category\":\"stderr\",\"output\":\"awas\\n\"}");
    k.sampai("\"reason\":\"breakpoint\"");
    let m = k.di();
    assert!(m.contains("[{\"id\":1,\"name\":\"bagi\",\"line\":5,") && m.contains("{\"id\":2,\"name\":\"main\",\"line\":14,") && m.contains("/p.jrg\"}") && m.contains("\"totalFrames\":2"), "{}", m);
    let m = k.lokal(1);
    assert!(m.contains("[{\"name\":\"a\",\"value\":\"6\",\"variablesReference\":0},{\"name\":\"b\",\"value\":\"2\",\"variablesReference\":0}]"), "{}", m);
    let m = k.lokal(2);
    assert!(!m.contains("\"name\":\"s\""), "belum berisi: {}", m);
    let (t, peta) = (Klien::rujukan(&m, "t"), Klien::rujukan(&m, "peta"));
    let m = k.isi(t);
    assert!(m.contains("[{\"name\":\"x\",\"value\":\"3\",\"variablesReference\":0},{\"name\":\"y\",\"value\":\"(4, true)\""), "{}", m);
    let y = Klien::rujukan(&m, "y");
    assert!(k.isi(y).contains("[{\"name\":\"0\",\"value\":\"4\",\"variablesReference\":0},{\"name\":\"1\",\"value\":\"true\",\"variablesReference\":0}]"));
    let m = k.isi(peta);
    assert_eq!(Klien::rujukan(&m, "\\\"dua\\\""), 0, "{}", m);
    let satu = Klien::rujukan(&m, "\\\"satu\\\"");
    assert!(k.isi(satu).contains("{\"name\":\"[1]\",\"value\":\"5\",\"variablesReference\":0}]"));
    assert!(k.minta("evaluate", "{\"expression\":\"peta[\\\"satu\\\"][-1]\",\"frameId\":2}").contains("\"result\":\"5\""));
    let m = k.minta("evaluate", "{\"expression\":\"hasil\",\"frameId\":1}");
    assert!(m.contains("\"success\":false") && m.contains("belum berisi"), "{}", m);
    k.minta("next", "{\"threadId\":1}");
    k.sampai("\"reason\":\"step\"");
    let m = k.isi(satu);
    assert!(m.contains("\"success\":false") && m.contains("sudah bergerak"), "rujukan lama dijawab: {}", m);
    assert!(k.lokal(1).contains("{\"name\":\"hasil\",\"value\":\"3\""));
    k.minta("stepOut", "{\"threadId\":1}");
    k.sampai("\"reason\":\"step\"");
    assert!(k.di().contains("[{\"id\":1,\"name\":\"main\""));
    k.henti(&p, "");
    k.minta("continue", "{\"threadId\":1}");
    k.sampai("\"reason\":\"exception\"");
    assert!(k.di().contains("[{\"id\":1,\"name\":\"bagi\",\"line\":5,"));
    assert!(k.minta("ngawur", "{}").contains("permintaan `ngawur` belum didukung"));
    k.minta("continue", "{\"threadId\":1}");
    k.sampai("\"event\":\"exited\",\"body\":{\"exitCode\":1}");
    k.sampai("\"terminated\"");
    k.tutup();

    // Titik henti di baris pertama `main`, tempat program sudah berdiri saat sesi disiapkan; lalu titik henti fungsi.
    let mut k = Klien::baru(&d);
    k.mulai(&p, ",\"args\":[\"x\"]");
    k.henti(&p, "{\"line\":10}");
    assert!(k.minta("setFunctionBreakpoints", "{\"breakpoints\":[{\"name\":\"bagi\"},{\"name\":\"tidak_ada\"}]}").contains("\"verified\":false"));
    k.minta("configurationDone", "{}");
    k.sampai("\"reason\":\"breakpoint\"");
    assert!(k.di().contains("\"name\":\"main\",\"line\":10,") && !k.semua.iter().any(|m| m.contains("halo")));
    k.minta("continue", "{\"threadId\":1}");
    k.sampai("\"reason\":\"breakpoint\"");
    assert!(k.di().contains("[{\"id\":1,\"name\":\"bagi\""));
    k.tutup();

    // Program tanpa akhir: titik henti dipasang selagi ia jalan, dijeda, dan dihentikan.
    let q = d.join("q.jrg");
    std::fs::write(&q, "package main\npub fn main() {\n    var i = 0\n    while true {\n        i = (i * 31 + 7) % 1000003\n    }\n}\n").unwrap();
    let mut k = Klien::baru(&d);
    k.mulai(&q, ",\"stopOnEntry\":true");
    k.minta("configurationDone", "{}");
    k.sampai("\"reason\":\"entry\"");
    k.minta("continue", "{\"threadId\":1}");
    assert!(k.di().contains("jeda dulu"));
    k.minta("pause", "{\"threadId\":1}");
    k.sampai("\"reason\":\"pause\"");
    assert!(k.di().contains("\"name\":\"main\""));
    k.minta("continue", "{\"threadId\":1}");
    let sebelum = k.semua.len();
    assert!(k.henti(&q, "{\"line\":5}").contains("\"verified\":true,\"line\":5"));
    k.sampai("\"reason\":\"breakpoint\"");
    assert!(!k.semua[sebelum..].iter().any(|m| m.contains("\"reason\":\"pause\"")), "jeda dalam ikut dikabarkan: {}", k.semua.join("\n"));
    k.henti(&q, "");
    k.minta("continue", "{\"threadId\":1}");
    k.minta("terminate", "{}");
    k.sampai("\"terminated\"");
    k.tutup();
    // Diputus selagi program jalan: `jrgi` selesai dan programnya ikut mati.
    let mut k = Klien::baru(&d);
    k.mulai(&q, ",\"noDebug\":true");
    k.minta("configurationDone", "{}");
    k.tutup();
    let ps = Command::new("ps").args(["-eo", "args"]).output().unwrap();
    let sisa: Vec<String> = String::from_utf8_lossy(&ps.stdout).lines().filter(|l| l.contains(&*d.to_string_lossy())).map(str::to_string)
        .chain(std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("jrgi-"))).collect();
    assert!(sisa.is_empty(), "tertinggal: {:?}", sisa);

    let r = d.join("r.jrg");
    std::fs::write(&r, "package main\npub fn main() { wok(tidak_ada) }\n").unwrap();
    let mut k = Klien::baru(&d);
    k.minta("initialize", "{}");
    let m = k.minta("launch", &format!("{{\"program\":\"{}\"}}", r.display()));
    assert!(m.contains("\"success\":false") && m.contains("tidak bisa dikompilasi") && k.semua.iter().any(|m| m.contains("\"stderr\"") && m.contains("tidak_ada")), "{}", k.semua.join("\n"));
    k.tutup();
    let _ = std::fs::remove_dir_all(&d);
}

/// `jrgi mati` atas core sungguhan: sinyalnya, jejaknya, dan isi variabelnya; core dari biner lain ditolak.
#[test]
#[cfg(target_os = "linux")]
fn mati_membedah_core() {
    let ada = |p: &str| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success());
    if !ada(&std::env::var("JRGC_CLANG").unwrap_or_else(|_| "clang".into())) || !ada("gdb") { eprintln!("lewati: clang/gdb tidak ada"); return; }
    let d = bersama::dir_unik("jrg-jrgi-mati");
    std::fs::create_dir_all(&d).unwrap();
    let sumber = d.join("p.jrg");
    let isi = "package main\nextern \"C\" {\n    fn abort()\n}\nfn rusak(n: int, xs: []int) {\n    let nama = \"Budi\"\n    if n > 3 {\n        let nama = xs[0] + n\n\
        \x20       abort()\n        wok(nama)\n    }\n    wok(nama)\n}\npub fn main() {\n    let titik = (1, 2.5)\n    rusak(7, [4, 5])\n    wok(titik)\n}\n";
    std::fs::write(&sumber, isi).unwrap();
    let bangun = |nama: &str, opsi: &[&str]| {
        let p = d.join(nama);
        let o = Command::new(env!("CARGO_BIN_EXE_jrgc")).arg(&sumber).args(["--emit-llvm", "--no-run", "-o"]).arg(&p).args(opsi).output().unwrap();
        assert!(p.is_file(), "{}", teks(&o));
        p
    };
    let core_dari = |app: &Path| {
        let c = app.with_extension("core");
        let o = Command::new("timeout").args(["-k", "5", "90", "gdb", "-nx", "-batch", "-ex", "run", "-ex"]).arg(format!("generate-core-file {}", c.display()))
            .arg(app).env("DEBUGINFOD_URLS", "").output().unwrap();
        assert!(c.is_file(), "{}", teks(&o));
        c
    };
    let mati = |app: &Path, core: &Path| Command::new("timeout").args(["-k", "5", "90", env!("CARGO_BIN_EXE_jrgi")]).env("JRG_BAHASA", "id")
        .arg("mati").arg(app).arg(core).output().unwrap();
    let app = bangun("app", &["-g"]);
    let core = core_dari(&app);
    let o = mati(&app, &core);
    let s = teks(&o);
    assert!(o.status.success(), "{}", s);
    for ada in ["program mati oleh sinyal 6 (SIGABRT)\n", "  rusak  p.jrg:9\n    | abort()\n", "    n = 7\n", "    xs = [4, 5]\n", "    nama = 11\n",
                "  main  p.jrg:16\n", "    titik = (1, 2.5)\n"] {
        assert!(s.contains(ada), "`{}` tidak ada: {}", ada, s);
    }
    assert!(!s.contains("Budi") && !s.contains("tidak bisa dipastikan"), "{}", s);

    let berjson = |app: &Path, core: &Path| Command::new("timeout").args(["-k", "5", "90", env!("CARGO_BIN_EXE_jrgi"), "mati", "--json"]).arg(app).arg(core).output().unwrap();
    let o = berjson(&app, &core);
    let j = json_akhir(&o.stdout);
    assert!(o.status.success() && o.stdout.iter().filter(|b| **b == b'\n').count() == 1, "{}", teks(&o));
    for ada in ["{\"sinyal\":6,\"nama\":\"SIGABRT\",\"alamat\":null,", "\"cocok\":true,\"jejak\":[{\"fungsi\":\"rusak\",", "\"baris\":9,\"sumber\":\"abort()\",",
                "{\"nama\":\"xs\",\"nilai\":\"[4, 5]\"}", "\"sumber_berubah\":false}"] {
        assert!(j.contains(ada), "`{}` tidak ada: {}", ada, j);
    }

    // Biner yang sama kodenya tapi beda satu angka: core lama tidak boleh dijelaskan dengannya.
    std::fs::write(&sumber, isi.replace("rusak(7", "rusak(8")).unwrap();
    let lain = bangun("lain", &["-g"]);
    let o = mati(&lain, &core);
    assert!(o.status.code() == Some(1) && o.stdout.is_empty() && teks(&o).contains("bukan dari biner itu"), "{}", teks(&o));
    // Sumbernya sekarang lebih baru dari `app`: barisnya tidak dipercaya, parameternya masih.
    let s = teks(&mati(&app, &core));
    assert!(s.contains("  rusak  p.jrg:9\n    n = 7\n") && !s.contains("nama = ") && s.contains("sumbernya berubah"), "{}", s);
    let j = json_akhir(&berjson(&app, &core).stdout);
    assert!(j.contains("\"sumber\":null,") && j.contains("\"sumber_berubah\":true}") && !j.contains("\"nilai\":\"11\""), "{}", j);
    let o = berjson(&lain, &core);
    assert!(o.status.code() == Some(1) && o.stdout.is_empty(), "{}", teks(&o));
    let o = mati(&app, &sumber);
    assert!(o.status.code() == Some(1) && teks(&o).contains("bukan core dump"), "{}", teks(&o));
    // Tanpa `-g`: alasannya tetap dijawab, jejaknya disebut tidak ada.
    let polos = bangun("polos", &[]);
    let inti = core_dari(&polos);
    assert!(json_akhir(&berjson(&polos, &inti).stdout).contains("\"jejak\":null,"));
    let s = teks(&mati(&polos, &inti));
    assert!(s.contains("sinyal 6 (SIGABRT)") && s.contains("tanpa info debug JRG") && !s.contains("rusak"), "{}", s);
    let _ = std::fs::remove_dir_all(&d);
}

/// `jrgi profil` menunjuk fungsi dan baris yang memang memakan waktunya, juga sesudah fungsinya lebur di `-O3`.
#[test]
#[cfg(target_os = "linux")]
fn profil_menunjuk_yang_terpanas() {
    let d = bersama::dir_unik("jrg-jrgi-profil");
    std::fs::create_dir_all(&d).unwrap();
    let bisa = |c: &mut Command| c.output().is_ok_and(|o| o.status.success());
    let perf = bisa(Command::new("perf").args(["record", "-q", "-o"]).arg(d.join("coba")).args(["--", "true"]));
    if !perf || !bisa(Command::new("gdb").arg("--version")) {
        assert!(std::env::var_os("JRG_PERF_WAJIB").is_none(), "perf atau gdb tidak bisa dipakai");
        eprintln!("lewati: perf/gdb tidak ada");
        return;
    }
    let sumber = d.join("p.jrg");
    std::fs::write(&sumber, "package main\nfn berat(n: int) -> int {\n    var h = 7\n    for i in 0..n { h = (h * 31 + i) % 1000003 }\n    return h\n}\n\
        fn ringan(n: int) -> int {\n    return berat(n / 100) + 1\n}\npub fn main() {\n    wok(berat(300000000) > 0, ringan(100) > 0)\n    exit(3)\n}\n").unwrap();
    for (nama, opsi) in [("cepat", &["-g", "-O3"][..]), ("polos", &[])] {
        let app = d.join(nama);
        let o = Command::new(env!("CARGO_BIN_EXE_jrgc")).arg(&sumber).args(["--emit-llvm", "--no-run", "-o"]).arg(&app).args(opsi).output().unwrap();
        assert!(app.is_file(), "{}", teks(&o));
        let o = Command::new("timeout").args(["-k", "5", "120", env!("CARGO_BIN_EXE_jrgi")]).env("JRG_BAHASA", "id").arg("profil").arg(&app).output().unwrap();
        let galat = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!((o.status.code(), String::from_utf8_lossy(&o.stdout).as_ref()), (Some(3), "true true\n"), "{}", galat);
        assert!(galat.trim_start().starts_with("fungsi terpanas"), "perf ikut menulis ke layar: {}", galat);
        let sesudah = |judul: &str| galat.split(judul).nth(1).and_then(|s| s.lines().nth(1)).unwrap_or("").to_string();
        let persen = |l: &str| l.trim().split('%').next().and_then(|p| p.parse::<f64>().ok()).unwrap_or(0.0);
        let (f, b) = (sesudah("fungsi terpanas"), sesudah("baris terpanas"));
        assert!(persen(&f) > 80.0, "{}", galat);
        if opsi.is_empty() { assert!(b.is_empty() && galat.contains("tanpa info debug JRG"), "{}", galat); }
        else { assert!(f.contains("berat") && b.ends_with("p.jrg:4") && persen(&b) > 80.0, "{}", galat); }
    }
    let o = Command::new("timeout").args(["-k", "5", "120", env!("CARGO_BIN_EXE_jrgi"), "profil", "--json"]).arg(d.join("cepat")).output().unwrap();
    let j = json_akhir(&o.stderr);
    assert_eq!((o.status.code(), String::from_utf8_lossy(&o.stdout).as_ref()), (Some(3), "true true\n"), "{}", j);
    let sampel = |s: &str| s.split("\"sampel\":").nth(1).and_then(|x| x.split([',', '}']).next()?.parse::<u64>().ok()).unwrap_or_else(|| panic!("{}", j));
    let (fungsi, baris) = j.split_once("\"baris\":[").unwrap();
    assert!(j.starts_with("{\"kode\":3,") && j.contains("\"info_debug\":true,\"fungsi\":[{\"nama\":\"berat\",\"asal\":\"program\",\"berkas\":\"/"), "{}", j);
    assert!(baris.split('}').next().is_some_and(|b| b.contains("/p.jrg\",\"baris\":4,\"sumber\":\"for i in 0..n")), "{}", j);
    // Tiap sampel terhitung sekali: jumlah per fungsi sama dengan totalnya.
    assert_eq!(fungsi.split("{\"nama\"").skip(1).map(sampel).sum::<u64>(), sampel(&j), "{}", j);
    // Server tidak pernah selesai sendiri: Ctrl-C (ke seluruh kelompok proses, seperti terminal) tetap menampilkan hasilnya.
    std::fs::write(&sumber, "package main\npub fn main() {\n    var i = 0\n    while true { i = (i * 31 + 7) % 1000003 }\n}\n").unwrap();
    let app = d.join("server");
    let o = Command::new(env!("CARGO_BIN_EXE_jrgc")).arg(&sumber).args(["--emit-llvm", "--no-run", "-g", "-o"]).arg(&app).output().unwrap();
    assert!(app.is_file(), "{}", teks(&o));
    let a = std::os::unix::process::CommandExt::process_group(Command::new(env!("CARGO_BIN_EXE_jrgi")).env("JRG_BAHASA", "id").arg("profil").arg(&app), 0)
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    let kelompok = format!("-{}", a.id());
    let (beres, tanda) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let kirim = |s: &str| Command::new("kill").args([s, "--", &kelompok]).status().unwrap();
        std::thread::sleep(std::time::Duration::from_secs(4));
        kirim("-INT");
        // Berbatas waktu: yang macet harus merah, bukan menggantung suite.
        if tanda.recv_timeout(std::time::Duration::from_secs(60)) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) { kirim("-KILL"); }
    });
    let o = a.wait_with_output().unwrap();
    drop(beres);
    let galat = teks(&o);
    assert!(galat.trim_start().starts_with("fungsi terpanas") && galat.contains("p.jrg:4\n") && o.status.code().is_some_and(|k| k != 0), "{:?} {}", o.status, galat);
    let o = Command::new(env!("CARGO_BIN_EXE_jrgi")).envs([("JRG_BAHASA", "id"), ("JRGI_PERF", "/tidak/ada/perf")]).arg("profil").arg(d.join("polos")).output().unwrap();
    assert!(o.status.code() == Some(1) && o.stdout.is_empty() && teks(&o).contains("butuh perf"), "{}", teks(&o));
    let _ = std::fs::remove_dir_all(&d);
}
