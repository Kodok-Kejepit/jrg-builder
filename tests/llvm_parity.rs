// tests/llvm_parity.rs

mod bersama;
use std::process::Command;

/// Tiap biner `--emit-llvm` dari tes ini berbatas `JRGC_BATAS_MEMORI` (bawaan 2048 MiB; `=` kosong mematikannya),
/// supaya kasus yang rakus gagal "memori habis" alih-alih menghabiskan memori mesin.
fn jrgc() -> &'static str {
    static PASANG: std::sync::Once = std::sync::Once::new();
    // `JRG_ARENA_RACUN=1`: arena yang dipulihkan di akhir putaran loop (`codegen_arena`) diisi sampah, jadi nilai yang
    // salah dibebaskan muncul sebagai jawaban rusak di SELURUH tabel ini, bukan benar karena kebetulan.
    PASANG.call_once(|| {
        if std::env::var_os("JRGC_BATAS_MEMORI").is_none() { std::env::set_var("JRGC_BATAS_MEMORI", "2048") }
        std::env::set_var("JRG_ARENA_RACUN", "1");
    });
    env!("CARGO_BIN_EXE_jrgc")
}

/// Apakah `clang` tersedia? Backend LLVM memanggilnya untuk menghasilkan
/// native code, jadi tanpanya tidak ada yang bisa diukur.
fn ada_clang() -> bool {
    let nama = std::env::var("JRGC_CLANG").unwrap_or_else(|_| "clang".to_string());
    Command::new(&nama).arg("--version").output().map(|o| o.status.success()).unwrap_or(false)
}

struct Hasil {
    keluaran: String,
    galat: String,
    sukses: bool,
    /// Kode keluar apa adanya; lewat LLVM itu kode keluar biner hasil kompilasinya.
    kode: Option<i32>,
}

/// Direktori sementara unik per pemanggilan — tes berjalan paralel.
fn dir_uji(tag: &str) -> std::path::PathBuf {
    let d = crate::bersama::dir_unik(&format!("jrg-llvm-{}", tag));
    std::fs::create_dir_all(&d).expect("bikin dir sementara");
    d
}

/// `jrgc` sebagai mesin PEMBANDING, tanpa batas ruang alamat lunak: CI membatasi biner uji (`ulimit -S -v`), sedangkan mesin
/// ber-thread memesan 256 MiB stack per goroutine — 5 GB habis di goroutine ke-19.
fn acuan() -> Command {
    let mut c = Command::new("sh");
    c.arg("-c").arg("ulimit -S -v unlimited 2>/dev/null; exec \"$0\" \"$@\"").arg(jrgc());
    c
}

fn jalankan_interp(src: &str) -> Hasil {
    let dir = dir_uji("interp");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).expect("tulis sumber");
    let out = acuan().arg(&file).env("JRG_SOPAN", "1")
        .env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY")
        .output().expect("jalankan jrgc");
    let _ = std::fs::remove_dir_all(&dir);
    Hasil {
        keluaran: String::from_utf8_lossy(&out.stdout).trim().to_string(),
        galat: String::from_utf8_lossy(&out.stderr).to_string(),
        sukses: out.status.success(),
        kode: out.status.code(),
    }
}

/// Kompilasi lewat `--emit-llvm` lalu jalankan binernya.
fn jalankan_llvm(src: &str) -> Hasil {
    let dir = dir_uji("emit");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).expect("tulis sumber");
    let out = Command::new(jrgc())
        .arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join("uji.bin"))
        .env("JRG_SOPAN", "1").env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY")
        .output().expect("jalankan jrgc --emit-llvm");
    let _ = std::fs::remove_dir_all(&dir);
    Hasil {
        keluaran: String::from_utf8_lossy(&out.stdout).trim().to_string(),
        galat: String::from_utf8_lossy(&out.stderr).to_string(),
        sukses: out.status.success(),
        kode: out.status.code(),
    }
}

/// `jalankan_llvm`, lalu biner yang sama dijalankan langsung dengan `JRG_BAHASA=en` (Fase DWIBAHASA): biner memilih
/// bahasa galatnya sendiri saat jalan. Batas memorinya `JRGC_BATAS_MEMORI` lewat `ulimit`, seperti di `jrgc`.
fn jalankan_llvm_dua_bahasa(src: &str) -> (Hasil, String) {
    let dir = dir_uji("emit2");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).expect("tulis sumber");
    let bin = dir.join("uji.bin");
    let out = Command::new(jrgc())
        .arg(&file).arg("--emit-llvm").arg("-o").arg(&bin)
        .env("JRG_SOPAN", "1").env("JRG_BAHASA", "id").env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY")
        .output().expect("jalankan jrgc --emit-llvm");
    let en = if bin.exists() {
        // Batasnya `JRGC_BATAS_MEMORI` yang sama (kosong = tanpa batas: sapuan ASan butuh ruang alamat bayangannya).
        let mib = std::env::var("JRGC_BATAS_MEMORI").unwrap_or_default();
        let batas = if mib.trim().is_empty() { String::new() } else { format!("ulimit -v {}; ", mib.trim().parse::<u64>().unwrap_or(2048) * 1024) };
        let o = Command::new("sh").arg("-c").arg(format!("{batas}exec \"$0\"")).arg(&bin)
            .env("JRG_BAHASA", "en").env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY")
            .stdin(std::process::Stdio::null()).output().expect("jalankan biner");
        String::from_utf8_lossy(&o.stderr).to_string()
    } else { String::new() };
    let _ = std::fs::remove_dir_all(&dir);
    (Hasil {
        keluaran: String::from_utf8_lossy(&out.stdout).trim().to_string(),
        galat: String::from_utf8_lossy(&out.stderr).to_string(),
        sukses: out.status.success(),
        kode: out.status.code(),
    }, en)
}

/// Kata Indonesia yang tidak mungkin ada di kalimat Inggris (sama dengan `tests/terjemah.rs`).
fn masih_indonesia(baris: &str) -> bool {
    const KATA: [&str; 16] = ["tidak", "bisa", "harus", "yang", "dengan", "belum", "pakai", "untuk", "kalau",
        "cuma", "sudah", "butuh", "dapat", "bukan", "karena", "tanpa"];
    let mut bersih = String::new();
    let mut dalam = false;
    for c in baris.chars() {
        if c == '`' { dalam = !dalam; continue; }
        if !dalam { bersih.push(c.to_ascii_lowercase()); }
    }
    let kata: Vec<&str> = bersih.split(|c: char| !c.is_alphanumeric()).collect();
    KATA.iter().filter(|k| kata.contains(k)).count() >= 2
}

/// `tok()` atas masukan bukan UTF-8 gagal dengan kalimat yang sama di tiga mesin (Fase AMAN-68): LLVM dulu
/// menjawab teks kosong tanpa suara.
#[test]
fn tok_bukan_utf8_sama_di_tiga_mesin() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    use std::io::Write;
    let dir = dir_uji("tok");
    let file = dir.join("t.jrg");
    std::fs::write(&file, "package main\npub fn main() {\n    wok(tok())\n    wok(tok())\n}\n").unwrap();
    let bin = dir.join("t.bin");
    let o = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(&bin).arg("--no-run")
        .env("JRG_SOPAN", "1").output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let jalan = |mut c: Command| {
        let mut anak = c.env("JRG_SOPAN", "1").stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
        anak.stdin.take().unwrap().write_all(b"halo\nx\xffy\n").unwrap();
        let o = anak.wait_with_output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string())
    };
    let mut ci = Command::new(jrgc());
    ci.arg(&file);
    let mut cv = Command::new(jrgc());
    cv.arg(&file).arg("--vm");
    for (nama, (kode, keluar, galat)) in [("interp", jalan(ci)), ("vm", jalan(cv)), ("llvm", jalan(Command::new(&bin)))] {
        assert_eq!((kode, keluar.as_str()), (Some(1), "halo\n"), "{}: {}", nama, galat);
        assert!(galat.contains("tok: masukan bukan teks UTF-8 yang sah"), "{}: {}", nama, galat);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Jalankan lewat `--vm`. Hanya dipakai sapuan tiga-mesin di bawah.
fn jalankan_vm(src: &str) -> Hasil {
    let dir = dir_uji("vm");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).expect("tulis sumber");
    let out = acuan().arg(&file).arg("--vm").env("JRG_SOPAN", "1")
        .output().expect("jalankan jrgc --vm");
    let _ = std::fs::remove_dir_all(&dir);
    Hasil {
        keluaran: String::from_utf8_lossy(&out.stdout).trim().to_string(),
        galat: String::from_utf8_lossy(&out.stderr).to_string(),
        sukses: out.status.success(),
        kode: out.status.code(),
    }
}

/// Nama-nama dari bahasa lain, **dibaca dari sumbernya** alih-alih ditulis
/// ulang.
fn nama_bahasa_lain() -> Vec<String> {
    let src = std::fs::read_to_string(
        concat!(env!("CARGO_MANIFEST_DIR"), "/src/interpreter/value.rs"))
        .expect("baca value.rs");
    let mulai = src.find("pub fn padanan_bahasa_lain").expect("fungsi padanan ada");
    let badan = &src[mulai..];
    let habis = badan.find("\n}").expect("akhir fungsi");
    let badan = &badan[..habis];

    let mut nama = Vec::new();
    for baris in badan.lines() {
        // Tiap lengan berbentuk `"a" | "b" => "penjelasan",` — yang diambil cuma
        // sisi KIRI `=>`, jadi teks penjelasannya tidak ikut terpanen.
        let Some(kiri) = baris.split("=>").next() else { continue };
        if !baris.contains("=>") { continue; }
        let mut sisa = kiri;
        while let Some(a) = sisa.find('"') {
            let sisa2 = &sisa[a + 1..];
            let Some(b) = sisa2.find('"') else { break };
            nama.push(sisa2[..b].to_string());
            sisa = &sisa2[b + 1..];
        }
    }
    nama
}

/// **Sebuah kata dari bahasa lain dijawab kalimat yang SAMA di tiga mesin.**
/// **Bulat lawan pecahan menjawab sama di tiga mesin** (Fase LLVM-16): tiap …
#[test]
fn bulat_lawan_pecahan_sama_di_tiga_mesin() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let operand = ["3", "2.5", "3.0", "bi", "pf", "fb()", "ff()"];
    let operator = ["+", "-", "*", "/", "%", "**", "==", "!=", "<", "<=", ">", ">="];
    let mut badan = String::new();
    for op in operator { for a in operand { for b in operand {
        badan.push_str(&format!("    wok(\"{} {} {} =\", {} {} {})\n", a, op, b, a, op, b));
    } } }
    let src = format!("package main\nfn fb() -> int {{ return 3 }}\nfn ff() -> float {{ return 2.5 }}\n\
                       pub fn main() {{\n    let bi = 3\n    let pf = 2.5\n{}}}\n", badan);
    let (i, v, l) = (jalankan_interp(&src), jalankan_vm(&src), jalankan_llvm(&src));
    assert!(i.sukses, "acuan gagal:\n{}", i.galat);
    assert_eq!(i.keluaran, v.keluaran, "acuan dan --vm beda");
    assert!(l.sukses, "LLVM menolak:\n{}", l.galat);
    let beda: Vec<String> = i.keluaran.lines().zip(l.keluaran.lines())
        .filter(|(a, b)| a != b).map(|(a, b)| format!("  acuan {}  |  llvm {}", a, b)).collect();
    assert!(beda.is_empty(), "{} baris beda:\n{}", beda.len(), beda.join("\n"));
    assert_eq!(i.keluaran.lines().count(), operand.len() * operand.len() * operator.len());
}

/// `zip::` (Fase AMAN-15) sama di tiga mesin: buat, daftar, baca, bongkar; bongkar ulang tidak menimpa,
/// dan arsip zip-slip buatan `zipfile` Python ditolak tanpa satu berkas pun tertulis — juga yang sah di dalamnya.
#[test]
fn zip_sama_di_tiga_mesin_dan_tidak_menulis_ke_luar() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    const SLIP: &str = "UEsDBBQAAAAAAAAAIQBH3dx5AgAAAAIAAAAIAAAAYW1hbi50eHRva1BLAwQUAAAAAAAAACEAzH1w+wUAAAAFAAAAEAAAAC4uLy4uL2tlbHVhci50eHRqYWhhdFBLAQIUAxQAAAAAAAAAIQBH3dx5AgAAAAIAAAAIAAAAAAAAAAAAAACkgQAAAABhbWFuLnR4dFBLAQIUAxQAAAAAAAAAIQDMfXD7BQAAAAUAAAAQAAAAAAAAAAAAAACkgSgAAAAuLi8uLi9rZWx1YXIudHh0UEsFBgAAAAACAAIAdAAAAFsAAAAAAA==";
    let jalan = |mesin: &str, f: fn(&str) -> Hasil| {
        let d = dir_uji(&format!("zip-{}", mesin));
        let src = format!(r#"package main
pub fn main() {{
    let d = "{d}"
    wok(zip::create(d + "/a.zip", {{"baca.md": "halo\n" + str::repeat("ulang ", 50), "data/": "", "data/b.bin": [0, 1, 255]}}))
    for _, e in zip::list(d + "/a.zip")? {{ wok(e.nama, e.ukuran, e.folder, e.mampat <= e.ukuran) }}
    wok(zip::read(d + "/a.zip", "data/b.bin"), str::len(zip::read_text(d + "/a.zip", "baca.md")?))
    wok(zip::read_text(d + "/a.zip", "data/b.bin"))
    wok(zip::extract(d + "/a.zip", d + "/k"), fs::read(d + "/k/baca.md") == zip::read_text(d + "/a.zip", "baca.md")?)
    wok(zip::extract(d + "/a.zip", d + "/k"))
    wok(zip::create(d + "/b.zip", {{"../luar": "x"}}))
    fs::write_base64(d + "/slip.zip", "{SLIP}")?
    wok(zip::extract(d + "/slip.zip", d + "/s"), fs::exists(d + "/s/aman.txt"))
}}
"#, d = d.display());
        let h = f(&src);
        let tak_tertulis = !d.join("../keluar.txt").exists() && !d.join("keluar.txt").exists();
        let _ = std::fs::remove_dir_all(&d);
        (h.sukses, h.galat, h.keluaran.replace(&d.display().to_string(), "D"), tak_tertulis)
    };
    let (i, v, l) = (jalan("i", jalankan_interp), jalan("v", jalankan_vm), jalan("l", jalankan_llvm));
    assert!(i.0, "acuan gagal:\n{}", i.1);
    for kata in ["Result::Ok(3)", "data/b.bin 3 false true", "[0, 1, 255]", "bukan teks UTF-8",
                 "`baca.md`: sudah ada (0 berkas", "zip-slip", "Result::Ok(2) true"] {
        assert!(i.2.contains(kata), "keluaran acuan tidak memuat `{}`:\n{}", kata, i.2);
    }
    assert!(i.2.contains("../../keluar.txt") && i.2.contains("false"), "{}", i.2);
    assert_eq!(i.2, v.2, "acuan dan --vm beda");
    assert!(l.0, "LLVM gagal:\n{}", l.1);
    assert_eq!(i.2, l.2, "acuan dan LLVM beda");
    assert!(i.3 && v.3 && l.3, "arsip zip-slip menulis ke luar foldernya");
}

/// `tar::` (Fase AMAN-22) sama di tiga mesin: buat `.tar.gz`, daftar, baca, bongkar; arsip tar-slip dan arsip
/// bertautan simbolik buatan `tarfile` Python ditolak tanpa satu berkas pun tertulis; `tar` sistem membaca buatan kita.
#[test]
fn tar_sama_di_tiga_mesin_dan_tidak_menulis_ke_luar() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    const SLIP: &str = "H4sIAAAAAAAC/+3UPQrDMAyGYR2lJ3Cc4LTn0RAodX/AlaHHr5Kp7dIphpD3QSChRdMnvek92MtkRdEdU1q6++1u+Jjn/Sn1gxyiNFCfpsVPyj49smDHQui88nStWtb6A//zP37nv4/kv5GLntWIAQAAAAAAAAAAAAAAwGa9AeFNbOwAKAAA";
    const SYM: &str = "H4sIAAAAAAAC/+3RMQrCQBCG0TlKTqBxWdzzLGIhSArdQI7vYhlso0jea/7ppvhanVudYlNjd875vd16P9ylpBJDOl7bJTY2P1t99JexT/d6mw5tab/tf1r3z2mM4StNdt5/CQAAAAAAAAAA4F+9AAlcC88AKAAA";
    let jalan = |mesin: &str, f: fn(&str) -> Hasil| {
        let d = dir_uji(&format!("tar-{}", mesin));
        let src = format!(r#"package main
pub fn main() {{
    let d = "{d}"
    let a = d + "/a.tar.gz"
    wok(tar::create(a, {{"baca.md": "halo\n" + str::repeat("ulang ", 50), "data/": "", "data/b.bin": [0, 1, 255]}}))
    for _, e in tar::list(a)? {{ wok(e.nama, e.ukuran, e.folder, e.jenis) }}
    wok(tar::read(a, "data/b.bin"), str::len(tar::read_text(a, "baca.md")?))
    wok(tar::read_text(a, "data/b.bin"))
    wok(tar::extract(a, d + "/k"), fs::read(d + "/k/baca.md") == tar::read_text(a, "baca.md")?)
    wok(tar::extract(a, d + "/k"))
    wok(tar::create(d + "/b.tar", {{"../luar": "x"}}))
    fs::write_base64(d + "/slip.tgz", "{SLIP}")?
    wok(tar::extract(d + "/slip.tgz", d + "/s"), fs::exists(d + "/s/aman.txt"))
    fs::write_base64(d + "/sym.tgz", "{SYM}")?
    for _, e in tar::list(d + "/sym.tgz")? {{ wok(e) }}
    wok(tar::extract(d + "/sym.tgz", d + "/t"), fs::exists(d + "/t/lain.txt"))
}}
"#, d = d.display());
        let h = f(&src);
        let tak_tertulis = !d.join("../keluar.txt").exists() && !d.join("keluar.txt").exists();
        // `tar` sistem membaca arsip buatan kita dengan isi yang sama.
        let sistem = std::fs::create_dir_all(d.join("x")).is_ok() && Command::new("tar")
            .args(["-xzf", "a.tar.gz", "-C", "x"]).current_dir(&d).status().map_or(true, |s| s.success()
                && std::fs::read(d.join("x/data/b.bin")).ok() == Some(vec![0, 1, 255]));
        let _ = std::fs::remove_dir_all(&d);
        (h.sukses, h.galat, h.keluaran.replace(&d.display().to_string(), "D"), tak_tertulis && sistem)
    };
    let (i, v, l) = (jalan("i", jalankan_interp), jalan("v", jalankan_vm), jalan("l", jalankan_llvm));
    assert!(i.0, "acuan gagal:\n{}", i.1);
    for kata in ["Result::Ok(3)", "data/b.bin 3 false berkas", "data/ 0 true folder", "[0, 1, 255]", "bukan teks UTF-8",
                 "`baca.md`: sudah ada (0 berkas", "Result::Ok(2) true", "../../keluar.txt", "symlink ke `/etc`",
                 "tautan: /etc"] {
        assert!(i.2.contains(kata), "keluaran acuan tidak memuat `{}`:\n{}", kata, i.2);
    }
    assert_eq!(i.2.matches(") false").count(), 2, "arsip jahat menulis sebagian:\n{}", i.2);
    assert_eq!(i.2, v.2, "acuan dan --vm beda");
    assert!(l.0, "LLVM gagal:\n{}", l.1);
    assert_eq!(i.2, l.2, "acuan dan LLVM beda");
    assert!(i.3 && v.3 && l.3, "arsip tar-slip menulis ke luar foldernya, atau `tar` sistem menolak buatan kita");
}

include!("bersama/paritas.rs");

/// Program `PARITAS` yang LLVM JALANKAN tapi menjawab lain — dicatat dengan sebabnya sampai
/// ditutup. Daftar ini swa-retraksi: entri yang sudah sama memerahkan tesnya sebagai kabar baik.
const PARITAS_BEDA_DI_LLVM: &[(&str, &str)] = &[
    // Kosong lagi sejak 2026-12-07: stack habis di `tangkap` berlokasi (panggilan rekursif yang hidup dicatat di
    // `jrg_rekursi`). Entri berikutnya: ("nama kasus PARITAS", "sebabnya").
];

/// Modul yang di-`import` jalan lewat LLVM dan menjawab sama dengan dua mesin lain (Fase
/// MODUL-LLVM): alias ganda atas satu berkas berbagi satu `var`, modul yang mengimpor modul,
/// nama sama di dua berkas, method dan `fn` bersarang milik modul; yang privat ditolak sama.
#[test]
fn modul_pemakai_sama_di_tiga_mesin() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let dir = dir_uji("modul");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    let tulis = |n: &str, isi: &str| std::fs::write(dir.join(n), isi).unwrap();
    tulis("bantu.jrg", "package bantu\nvar HITUNG = 0\nconst BATAS = 10\nlet SALAM = \"halo\"\n\
        fn _rahasia() { return 1 }\nfn naik() { HITUNG = HITUNG + 1; return HITUNG }\n\
        fn dua(x) { return x * 2 + _rahasia() }\nfn batas() { return BATAS }\n");
    tulis("sub/alat.jrg", "package alat\nimport \"bantu\"\nstruct Kotak { pub isi: int = 0 }\n\
        impl Kotak { fn dobel(self) { return self.isi * 2 } }\n\
        fn pakai(n) { let k = Kotak { isi: n }\n return k.dobel() + bantu::dua(n) }\n\
        fn kali(a, b) { fn dalam(x, y) { return x * y }\n return dalam(a, b) }\n\
        fn rusak() { let a = [1]\n return a[5] }\n");
    tulis("utama.jrg", "package main\nimport \"bantu\"\nimport \"bantu\" as b2\nimport \"sub/alat\"\n\
        fn dua(x) { return x + 1000 }\npub fn main() {\n\
        wok(bantu::dua(4), bantu::naik(), b2::naik(), bantu::batas(), bantu::BATAS, bantu::SALAM)\n\
        wok(dua(1), alat::pakai(3), alat::kali(2, 5)) }\n");
    tulis("privat.jrg", "package main\nimport \"bantu\"\npub fn main() { wok(bantu::_rahasia()) }\n");
    tulis("var.jrg", "package main\nimport \"bantu\"\npub fn main() { wok(bantu::HITUNG) }\n");
    tulis("lingkar_a.jrg", "package lingkar_a\nimport \"lingkar_b\"\nfn a() { return 1 }\n");
    tulis("lingkar_b.jrg", "package lingkar_b\nimport \"lingkar_a\"\nfn b() { return 2 }\n");
    tulis("lingkar.jrg", "package main\nimport \"lingkar_a\"\npub fn main() { wok(lingkar_a::a()) }\n");
    let jalan = |berkas: &str, mode: &[&str]| {
        let out = Command::new(jrgc()).arg(dir.join(berkas)).args(mode)
            .env("JRG_SOPAN", "1").current_dir(&dir).output().expect("jalankan jrgc");
        (String::from_utf8_lossy(&out.stdout).trim().to_string(),
         String::from_utf8_lossy(&out.stderr).to_string(), out.status.success())
    };
    let bin = dir.join("uji.bin");
    let llvm: Vec<&str> = vec!["--emit-llvm", "-o", bin.to_str().unwrap()];
    let mut masalah = Vec::new();
    let (i, _, oki) = jalan("utama.jrg", &[]);
    let (v, _, _) = jalan("utama.jrg", &["--vm"]);
    let (l, galat, okl) = jalan("utama.jrg", &llvm);
    if !oki || i != "9 1 2 10 10 halo\n1001 13 10" { masalah.push(format!("interpreter: {:?}", i)); }
    if v != i { masalah.push(format!("--vm beda: {:?}", v)); }
    if !okl || l != i { masalah.push(format!("llvm beda: {:?}\n{}", l, galat)); }
    for (berkas, kunci) in [("privat.jrg", "privat milik modul `bantu`"),
                            ("var.jrg", "adalah `var` milik modul `bantu`"),
                            ("lingkar.jrg", "lingkar_a")] {
        for mode in [&[][..], &llvm[..]] {
            let (_, g, ok) = jalan(berkas, mode);
            if ok || !g.contains(kunci) {
                masalah.push(format!("{} ({}): harus ditolak memuat {:?}, dapat: {}", berkas,
                    if mode.is_empty() { "interpreter" } else { "llvm" }, kunci, g.lines().next().unwrap_or("")));
            }
        }
    }
    // Badan fungsi modul disimpulkan di unitnya sendiri: `tm::dari` memanggil `baru()` milik `tm` (std/trie).
    tulis("tm.jrg", "package tm\npub struct T { isi: array, pub n: int }\npub fn baru() {\n    return T { isi: [], n: 0 }\n}\n\
        impl T {\n    pub fn pasang(self, k) {\n        self.isi = self.isi + [k]\n        self.n = self.n + 1\n        return self\n    }\n}\n\
        pub fn dari(xs) {\n    var t = baru()\n    for _, p in xs { t = t.pasang(p.0) }\n    return t\n}\n");
    tulis("tm_pakai.jrg", "package main\nimport \"tm\"\npub fn main() {\n    let t = tm::dari([(\"a\", 1), (\"b\", 2)])\n    wok(t.n)\n}\n");
    // `m::dari(1) + 0.5` di closure: kiri tak terbaca, jadi hasilnya bukan `float` pinjaman kanan (std/desimal).
    tulis("dm.jrg", "package dm\npub struct D { pub n: int }\nfn _d(x) {\n    let t = typeof(x)\n    if t == \"int\" { return D { n: x } }\n\
        if t == \"float\" { panik(\"tidak tepat\") }\n    return x\n}\npub fn dari(n) { return D { n: n } }\n\
        impl D {\n    pub fn add(self, b) {\n        let o = _d(b)\n        return D { n: self.n + o.n }\n    }\n}\n");
    tulis("dm_pakai.jrg", "package main\nimport \"dm\"\nfn pesan(f) { return tangkap(f).unwrap_err().pesan }\n\
        pub fn main() {\n    wok((dm::dari(1) + 2).n, pesan(|| dm::dari(1) + 0.5))\n}\n");
    let (i, _, oki) = jalan("dm_pakai.jrg", &[]);
    let (l, galat, okl) = jalan("dm_pakai.jrg", &llvm);
    if !oki || i != "3 tidak tepat" || !okl || l != i { masalah.push(format!("dm: interpreter {:?}, llvm {:?}\n{}", i, l, galat)); }
    let (i, _, oki) = jalan("tm_pakai.jrg", &[]);
    let (l, galat, okl) = jalan("tm_pakai.jrg", &llvm);
    if !oki || i != "2" || !okl || l != i { masalah.push(format!("tm: interpreter {:?}, llvm {:?}\n{}", i, l, galat)); }
    // Nilai bawaan field menyebut nama privat modulnya, dan pengimpor punya nama yang sama (#1586).
    tulis("kotak.jrg", "package kotak\nconst RAHASIA = 11\nvar HITUNG = 0\nfn _dalam() -> int { HITUNG = HITUNG + 1\n return 20 + HITUNG }\n\
        pub fn asal() -> int { return 1 }\npub struct Kotak { pub a: int = asal(), pub b: int = RAHASIA, pub c: int = _dalam() }\n\
        pub fn baru() -> Kotak { return Kotak { a: 7 } }\n");
    tulis("kotak_pakai.jrg", "package main\nimport \"kotak\"\nfn asal() -> int { return 2 }\nstruct Anak: Kotak { pub d: int = asal() }\n\
        pub fn main() {\n    let RAHASIA = 99\n    let k = kotak::Kotak { }\n    wok(k.a, k.b, k.c)\n    let j = kotak::baru()\n    wok(j.a, j.b, j.c)\n\
        \u{20}   let p = kotak::Kotak { c: 0, ...k }\n    wok(p.a, p.b, p.c, RAHASIA)\n    let q = Anak { }\n    wok(q.a, q.b, q.c, q.d)\n}\n");
    let (i, gi, oki) = jalan("kotak_pakai.jrg", &[]);
    let (v, gv, _) = jalan("kotak_pakai.jrg", &["--vm"]);
    let (l, gl, okl) = jalan("kotak_pakai.jrg", &llvm);
    if !oki || i != "1 11 21\n7 11 22\n1 11 0 99\n1 11 23 2" { masalah.push(format!("kotak: interpreter {:?}\n{}", i, gi)); }
    if v != i { masalah.push(format!("kotak: --vm {:?}\n{}", v, gv)); }
    if !okl || l != i { masalah.push(format!("kotak: llvm {:?}\n{}", l, gl)); }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(masalah.is_empty(), "{} masalah modul lewat LLVM:\n{}", masalah.len(), masalah.join("\n"));
}

/// Nama tipe dan trait milik berkasnya di TIGA mesin (Fase TRAIT-RUANG): LLVM dulu memegang
/// satu ruang tipe, jadi `Titik` milik dua berkas ditolak dan `impl a::Suara` memakai trait lain.
#[test]
fn tipe_dan_trait_bernama_sama_di_dua_berkas_sama_di_tiga_mesin() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let dir = dir_uji("ruang");
    std::fs::create_dir_all(&dir).unwrap();
    let tulis = |n: &str, isi: &str| std::fs::write(dir.join(n), isi).unwrap();
    tulis("ta.jrg", "pub struct Titik { pub x: int }\npub enum Warna { Merah, Rgb(int) }\npub fn buat() { return Titik { x: 1 } }\npub fn w() { return Warna::Rgb(7) }\npub fn nama(t: Titik) -> string { return typeof(t) }\n");
    tulis("tipe.jrg", "package main\nimport \"ta\"\nstruct Titik { y: int }\nenum Warna { Biru }\npub fn main() {\n    let p = ta::buat()\n    wok(p, p.x, typeof(p), ta::nama(p))\n    let q = Titik { y: 2 }\n    wok(q, typeof(q))\n    wok(ta::w(), Warna::Biru)\n    wok(ta::Titik { x: 9 })\n    wok(str(p))\n}\n");
    tulis("a.jrg", "pub trait Suara { fn bunyi(self) -> string = \"a-default\" }\npub struct A { pub x: int }\nimpl Suara for A {}\npub fn coba() { return A { x: 1 }.bunyi() }\n");
    tulis("b.jrg", "pub trait Suara { fn bunyi(self) -> string = \"b-default\" }\npub struct B { pub x: int }\nimpl Suara for B {}\npub fn coba() { return B { x: 1 }.bunyi() }\n");
    tulis("c.jrg", "pub trait Wajib { fn harus(self) -> string\n  fn sapa(self) -> string = \"halo \" + self.harus() }\n");
    tulis("trait.jrg", "package main\nimport \"a\"\nimport \"b\"\ntrait Suara { fn bunyi(self) -> string = \"main-default\" }\nstruct M { x: int }\nimpl Suara for M {}\npub fn main() {\n    wok(a::coba(), b::coba(), M { x: 1 }.bunyi())\n}\n");
    tulis("impl.jrg", "package main\nimport \"a\"\nimport \"c\"\ntrait Suara { fn bunyi(self) -> string = \"main\" }\nstruct K { x: int }\nstruct L { x: int }\nimpl a::Suara for K {}\nimpl Wajib for L { fn harus(self) -> string = \"L\" }\npub fn main() {\n    wok(K { x: 1 }.bunyi(), L { x: 2 }.sapa())\n}\n");
    let jalan = |berkas: &str, mode: &[&str]| {
        let out = Command::new(jrgc()).arg(dir.join(berkas)).args(mode)
            .env("JRG_SOPAN", "1").current_dir(&dir).output().expect("jalankan jrgc");
        (String::from_utf8_lossy(&out.stdout).trim().to_string(),
         String::from_utf8_lossy(&out.stderr).to_string())
    };
    let bin = dir.join("uji.bin");
    let llvm: Vec<&str> = vec!["--emit-llvm", "-o", bin.to_str().unwrap()];
    let mut masalah = Vec::new();
    for (berkas, harap) in [("tipe.jrg", "Titik {x: 1} 1 struct:Titik struct:Titik"),
                            ("trait.jrg", "a-default b-default main-default"),
                            ("impl.jrg", "a-default halo L")] {
        let (i, _) = jalan(berkas, &[]);
        let (v, _) = jalan(berkas, &["--vm"]);
        let (l, g) = jalan(berkas, &llvm);
        if !i.starts_with(harap) { masalah.push(format!("{}: acuan {:?}", berkas, i)); }
        if v != i { masalah.push(format!("{}: --vm {:?}", berkas, v)); }
        if l != i { masalah.push(format!("{}: llvm {:?}\n{}", berkas, l, g)); }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(masalah.is_empty(), "{} masalah:\n{}", masalah.len(), masalah.join("\n"));
}

/// `Option` bersarang menjawab sama di TIAP kompilasi. Dijalankan berulang karena cacatnya
/// (Fase SIMPUL-2, #559) ada di urutan `HashMap`: `Option<Option<int>>` sesekali didaftarkan
/// sebelum `Option<int>`, dan satu jalan yang kebetulan benar meloloskannya dua pipeline.
#[test]
fn opsi_bersarang_deterministik() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let src = "package main\nfn bungkus(x) { return Some(Some(x)) }\npub fn main() {\n\
        let dua = Some(Some(5))\n if let Some(dalam) = dua { if let Some(v) = dalam { wok(v) } }\n\
        let tiga = Some(Some(Some(\"x\")))\n match tiga { Some(Some(Some(s))) => wok(s), _ => wok(\"tidak\") }\n\
        match bungkus(7) { Some(Some(n)) => wok(n + 1), _ => wok(0) }\n\
        let f = |x| x > 0 $ Some(Some(x * 2)) : None\n wok(f(4), f(-1)) }";
    let harap = jalankan_interp(src);
    assert!(harap.sukses, "acuan gagal:\n{}", harap.galat);
    for putaran in 0..10 {
        let l = jalankan_llvm(src);
        assert!(l.sukses, "putaran {}: LLVM gagal:\n{}", putaran, l.galat);
        assert_eq!(l.keluaran, harap.keluaran, "putaran {}: jawaban LLVM berubah antar-kompilasi", putaran);
    }
}

/// JRG engine (`std/mesin`) di LLVM: ketiga contoh game diputar tanpa jendela dan keluarannya
/// harus sama persis dengan interpreter (Fase MESIN-LLVM).
#[test]
fn contoh_game_mesin_sama_di_llvm() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let akar = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut salah = Vec::new();
    for nama in ["game_tangkap", "game_lompat", "game_menu"] {
        let src = std::fs::read_to_string(akar.join("examples").join(format!("{}.jrg", nama))).expect("baca contoh");
        let (i, l) = (jalankan_interp(&src), jalankan_llvm(&src));
        if !i.sukses || i.keluaran.is_empty() { salah.push(format!("{}: interpreter gagal\n{}", nama, i.galat)); continue; }
        if l.keluaran != i.keluaran || !l.sukses {
            salah.push(format!("{}:\n  acuan: {:?}\n  llvm:  {:?}\n  galat: {}", nama, i.keluaran, l.keluaran,
                l.galat.lines().take(6).collect::<Vec<_>>().join("\n         ")));
        }
    }
    assert!(salah.is_empty(), "contoh game berbeda di LLVM:\n{}", salah.join("\n"));
}

/// Perkakas, bukan tes: `JRG_EKSPOR_PARITAS=<dir> cargo test --test llvm_parity -- --ignored
/// ekspor_paritas` menulis tiap program `PARITAS` ke `<dir>/NNN.jrg` plus `daftar.txt`.
#[test]
#[ignore]
fn ekspor_paritas() {
    let Ok(dir) = std::env::var("JRG_EKSPOR_PARITAS") else { return };
    std::fs::create_dir_all(&dir).expect("buat direktori ekspor");
    let mut daftar = String::new();
    for (i, (nama, src)) in PARITAS.iter().enumerate() {
        std::fs::write(format!("{}/{:03}.jrg", dir, i), src).expect("tulis program");
        daftar.push_str(&format!("{:03}\t{}\n", i, nama));
    }
    std::fs::write(format!("{}/daftar.txt", dir), daftar).expect("tulis daftar");
}

/// Rekursi yang DALAM tapi berhenti dijawab LLVM dengan benar — penjaga stack tidak boleh
/// berupa penghitung kedalaman. Rekursi ekor jalan berapa pun dalamnya; yang bukan ekor
/// memakai stack sungguhan sejak `+` diperiksa (±500 ribu tingkat di stack 8 MiB).
#[test]
fn rekursi_dalam_yang_berhenti_tetap_dijawab_llvm() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let l = jalankan_llvm("package main\nfn d(n: int) -> int { if n == 0 { return 0 }\n return d(n - 1) + 1 }\n\
        fn genap(n: int) -> bool { if n == 0 { return true }\n return ganjil(n - 1) }\n\
        fn ganjil(n: int) -> bool { if n == 0 { return false }\n return genap(n - 1) }\n\
        fn hitung(n: int, a: int) -> int { if n == 0 { a } else { hitung(n - 1, a + 1) } }\n\
        fn turun(n: int) -> int { return n == 0 $ 0 : turun(n - 1) }\n\
        pub fn main() { wok(d(300000), genap(5000000), hitung(10000000, 0), turun(10000000)) }");
    // Panggilan diri di posisi ekor tidak dicatat di `jrg_rekursi`: tulisan sesudahnya menghalangi tail call.
    assert!(l.sukses, "LLVM gagal:\n{}", l.galat);
    assert_eq!(l.keluaran.trim(), "300000 true 10000000 0");
}

/// `jvm::` lewat jembatan menjawab seperti acuan (#1372). Tanpa batas memori: JVM memesan ruang kelas 1 GiB dan di bawah
/// `JRGC_BATAS_MEMORI=2048` mematikan prosesnya sendiri ("Could not allocate compressed class space").
#[test]
fn jvm_lewat_jembatan_seperti_acuan() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let src = "package main\npub fn main() {\n match jvm::baru(\"java.lang.StringBuilder\", \"()V\") {\n  Ok(sb) => {\n   let _ = jvm::panggil(sb, \"append\", \"(Ljava/lang/String;)Ljava/lang/StringBuilder;\", [\"halo \"])\n   let _ = jvm::panggil(sb, \"append\", \"(I)Ljava/lang/StringBuilder;\", [42])\n   wok(jvm::ke_teks(sb), jvm::panggil_statis(\"java.lang.Math\", \"max\", \"(II)I\", [3, 9]))\n   wok(jvm::field_statis(\"java.lang.Integer\", \"MAX_VALUE\", \"I\"), jvm::baru(\"tidak.Ada\", \"()V\").is_err())\n  }\n  Err(_) => wok(\"tanpa jvm\")\n }\n}\n";
    let dir = dir_uji("jvm");
    let f = dir.join("uji.jrg");
    std::fs::write(&f, src).expect("tulis sumber");
    let jalan = |llvm: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&f).env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "");
        if llvm { c.arg("--emit-llvm").arg("-o").arg(dir.join("uji.bin")); }
        let o = c.output().expect("jalankan jrgc");
        (o.status.success(), String::from_utf8_lossy(&o.stdout).trim().to_string(), String::from_utf8_lossy(&o.stderr).to_string())
    };
    let (ia, ka, _) = jalan(false);
    let (il, kl, gl) = jalan(true);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(ia && il && ka == kl, "interpreter {:?} lawan LLVM {:?}\n{}", ka, kl, gl);
}

/// Galat saat jalan keluar dengan kode yang sama di interpreter dan LLVM (dulu 101 di LLVM).
#[test]
fn kode_keluar_galat_sama_dengan_acuan() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    for src in [
        "package main\npub fn main() { let a = [1]\n wok(a[5]) }",
        "package main\npub fn main() { panik(\"x\") }",
        "package main\nfn f(n: int) -> int { return f(n + 1) + 1 }\npub fn main() { wok(f(0)) }",
        "package main\npub fn main() { let x: Option<int> = None\n wok(x.unwrap()) }",
        "package main\npub fn main() { assert(1 == 2) }",
    ] {
        let (i, l) = (jalankan_interp(src), jalankan_llvm(src));
        assert!(i.kode == Some(1) && l.kode == i.kode, "{}: interpreter {:?}, LLVM {:?}\n{}", src, i.kode, l.kode, l.galat);
    }
}

/// `main -> int`: nilainya kode keluar di TIGA mesin (Fase KODE-MAIN), dengan aturan `exit` (di luar 0–255 gagal
/// sesudah `defer`); anotasi lain ditolak satu kalimat; tanpa anotasi nilainya dibuang, tapi `Err`/`None` dilaporkan.
#[test]
fn main_bulat_jadi_kode_keluar_di_tiga_mesin() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    for (src, kode, keluar, galat) in [
        ("package main\npub fn main() -> int { wok(\"a\")\n 3 }", 3, "a", ""),
        // Tanpa anotasi nilai ekornya dibuang — `fs::delete(f)` di baris terakhir bukan kode keluar.
        ("package main\npub fn main() { let x = 5\n x }", 0, "", ""),
        ("package main\npub fn main() { wok(1)\n [1, 2] }", 0, "1", ""),
        ("package main\npub fn main() { let r: Result<int, string> = Err(\"x\")\n r }", 1, "", "`Result::Err` merambat keluar dari `main`"),
        ("package main\npub fn main() -> u8 { return 9 }", 9, "", ""),
        ("package main\npub fn main() -> Option<int> { Some(3) }", 0, "", ""),
        ("package main\npub fn main() -> int { defer wok(\"tunda\")\n 256 }", 1, "tunda", "`main` mengembalikan 256 — kode keluar harus 0 sampai 255"),
        ("package main\npub fn main() -> int { -1 }", 1, "", "`main` mengembalikan -1"),
        ("package main\npub fn main() -> [2]int { [1, 2] }", 1, "", "`main` cuma boleh mengembalikan bilangan bulat 0 sampai 255"),
        ("package main\npub fn main() -> string { \"x\" }", 1, "", "bukan `string`"),
    ] {
        let hasil = [("interpreter", jalankan_interp(src)), ("--vm", jalankan_vm(src)), ("LLVM", jalankan_llvm(src))];
        for (mesin, h) in &hasil {
            assert!(h.kode == Some(kode) && h.keluaran == keluar && h.galat.contains(galat),
                "{} ({}): kode {:?}, keluaran {:?}\n{}", src, mesin, h.kode, h.keluaran, h.galat);
        }
        assert_eq!(hasil[0].1.galat, hasil[1].1.galat, "{}: stderr interpreter lawan --vm", src);
    }
}

/// Rekursi tak berujung lewat callback HOF (rekursi RUST, bukan bingkai JRG) dilaporkan oleh penjaga sisa stack
/// di dua mesin acuan, bukan mematikan proses (Fase REKURSI-LEGA: batas hitungan 10 000 dibuka).
#[test]
fn rekursi_lewat_callback_dilaporkan_bukan_crash() {
    let src = "package main\nfn g(n: int) -> int { return [n].map(|x| g(x + 1))[0] }\npub fn main() { wok(\"m\")\n wok(g(0)) }";
    for (mesin, h) in [("interpreter", jalankan_interp(src)), ("--vm", jalankan_vm(src))] {
        assert!(h.kode == Some(1) && h.keluaran == "m" && h.galat.contains("rekursi terlalu dalam di fungsi"),
            "{}: kode {:?}, keluaran {:?}\n{}", mesin, h.kode, h.keluaran, h.galat);
    }
}

/// Biner yang mati oleh sinyal disebut sinyalnya dan keluar 128+N (#876); dulu kode 1 tanpa pesan.
#[test]
fn biner_yang_mati_oleh_sinyal_disebut() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let l = jalankan_llvm("package main\nextern \"C\" {\n fn abort()\n}\npub fn main() { wok(\"sebelum\")\n abort() }");
    assert_eq!((l.keluaran.as_str(), l.kode), ("sebelum", Some(134)), "{}", l.galat);
    assert!(l.galat.contains("berhenti oleh sinyal 6 (SIGABRT)"), "{}", l.galat);
}

/// `JRGC_BATAS_MEMORI` membatasi biner yang dijalankan `--emit-llvm`: program rakus berhenti "memori habis"
/// sesudah keluarannya, dan nilai yang bukan bilangan MiB positif ditolak sebelum apa pun jalan.
#[test]
fn batas_memori_biner_llvm_ditegakkan() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let dir = dir_uji("batas");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, "package main\npub fn main() { wok(\"mulai\")\n var s = \"x\"\n for i in 0..40 { s = s + s }\n wok(len(s)) }")
        .expect("tulis sumber");
    let jalan = |batas: &str| {
        let out = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join("uji.bin"))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", batas).output().expect("jalankan jrgc");
        (String::from_utf8_lossy(&out.stdout).trim().to_string(), String::from_utf8_lossy(&out.stderr).to_string(),
         out.status.code())
    };
    let (k, g, kode) = jalan("300");
    assert!(k == "mulai" && kode == Some(1) && g.contains("memori habis"), "{:?} {:?}\n{}", k, kode, g);
    for salah in ["0", "abc", "-5", "1.5"] {
        let (k, g, kode) = jalan(salah);
        assert!(k.is_empty() && kode != Some(0) && g.contains("JRGC_BATAS_MEMORI harus bilangan MiB"), "{}: {:?}\n{}", salah, k, g);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--release` (rencana-rilis-nol-overhead N1): -O3 + LTO penuh + strip, portabel; keluarannya sama dengan bawaan,
/// simbolnya dibuang, dan galat saat jalan tetap berkalimat acuan.
#[test]
fn rilis_sama_dengan_bawaan_dan_tanpa_simbol() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let dir = dir_uji("rilis");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, "package main\nfn fib(n: int) -> int { if n < 2 { return n }\n return fib(n - 1) + fib(n - 2) }\n\
pub fn main() {\n var t = 0\n for i in 0..20 { t = t + fib(i) }\n wok(t, str::upper(\"ok\"), [3, 1, 2].sort())\n let a = [1]\n wok(a[5])\n}\n")
        .expect("tulis sumber");
    let bangun = |opsi: &[&str], nama: &str| {
        let b = dir.join(nama);
        let out = Command::new(jrgc()).arg(&file).arg("--emit-llvm").args(opsi).arg("-o").arg(&b)
            .env("JRG_SOPAN", "1").output().expect("jalankan jrgc");
        (String::from_utf8_lossy(&out.stdout).to_string(), String::from_utf8_lossy(&out.stderr).to_string(), out.status.code(), b)
    };
    let (k0, g0, c0, b0) = bangun(&[], "bawaan");
    // N4: info debug pustaka runtime dibuang juga di build bawaan (440 → 145 KB), simbolnya tetap.
    let re = Command::new("readelf").arg("-S").arg(&b0).env("LC_ALL", "C").output().expect("readelf");
    assert!(!String::from_utf8_lossy(&re.stdout).contains(".debug_info"), "biner bawaan masih membawa info debug");
    let (k1, g1, c1, b1) = bangun(&["--release"], "rilis");
    assert_eq!((k0.as_str(), c0), (k1.as_str(), c1), "keluaran --release beda dengan bawaan:\n{}\n{}", g0, g1);
    assert!(k1.starts_with("10945 OK [1, 2, 3]") && g1.contains("di luar batas"), "{:?}\n{}", k1, g1);
    let nm = Command::new("nm").arg(&b1).env("LC_ALL", "C").output().expect("nm");
    assert!(String::from_utf8_lossy(&nm.stderr).contains("no symbols"), "biner --release masih bersimbol");
    // Nilai bertag dari `dict::new()` yang cuma MUNGKIN titipan: jembatan mini tidak tertaut (dulu 901 KB).
    let dict = dir.join("dict.jrg");
    std::fs::write(&dict, "package main\npub fn main() {\n var d = dict::new()\n d[\"a\"] = 1\n wok(typeof(d[\"a\"]), d[\"a\"], d == d)\n}\n")
        .expect("tulis sumber");
    let b2 = dir.join("dict");
    let out = Command::new(jrgc()).arg(&dict).arg("--emit-llvm").arg("-o").arg(&b2).env("JRG_SOPAN", "1").output().expect("jrgc");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "int 1 true\n", "{}", String::from_utf8_lossy(&out.stderr));
    let nm = Command::new("nm").arg(&b2).env("LC_ALL", "C").output().expect("nm");
    assert!(!String::from_utf8_lossy(&nm.stdout).contains("jrg_jembatan_mini"), "jembatan mini tertaut tanpa dipakai");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--uji` di `--emit-llvm` melapor persis seperti interpreter: baris hasil, `(baris N)` dari situs galat (tanpa
/// baris untuk galat di modul lain), `defer` sebelum laporannya, filter, berkas tanpa tes, kode keluar.
#[test]
fn uji_di_llvm_seperti_acuan() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let dir = dir_uji("ujillvm");
    let tes = "package main\nimport \"std/base32\"\nfn dua(x) { return x * 2 }\nfn main() { wok(\"main tidak jalan\") }\n\
        fn test_lulus() { assert_eq(dua(2), 4) }\nfn test_gagal() {\n wok(\"sebelum\")\n assert_eq(dua(2), 5)\n}\n\
        fn uji_panik() { panik(\"meledak\") }\nfn test_indeks() {\n let a = [1, 2]\n wok(a[5])\n}\n\
        fn test_defer() {\n defer wok(\"defer jalan\")\n assert(false)\n}\n\
        fn test_goroutine() {\n let c = make_chan(int, 1)\n spawn { c <- 42 }\n assert_eq(<-c, 42)\n}\n\
        fn test_modul() { base32::encode(3.5) }\nfn test_kembali() { return 7 }\nfn test_akhir() { wok(\"akhir\") }\n";
    std::fs::write(dir.join("t.jrg"), tes).expect("tulis sumber");
    std::fs::write(dir.join("kosong.jrg"), "package main\nfn main() { wok(1) }\n").expect("tulis sumber");
    let jalan = |berkas: &str, llvm: bool, ekstra: &[&str]| {
        let mut c = Command::new(jrgc());
        c.arg(dir.join(berkas)).arg("--uji").args(ekstra).env("JRG_SOPAN", "1");
        if llvm { c.arg("--emit-llvm").arg("-o").arg(dir.join("u.bin")); }
        let o = c.output().expect("jalankan jrgc");
        (String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string(), o.status.code())
    };
    for (berkas, ekstra) in [("t.jrg", &[][..]), ("t.jrg", &["--uji-filter", "lulus"][..]), ("kosong.jrg", &[][..])] {
        let (a, l) = (jalan(berkas, false, ekstra), jalan(berkas, true, ekstra));
        assert_eq!(a, l, "{} {:?}: interpreter (kiri) lawan --emit-llvm (kanan)", berkas, ekstra);
    }
    let (k, _, kode) = jalan("t.jrg", false, &[]);
    assert!(kode == Some(1) && k.contains("  GAGAL test_gagal (baris 8) — assert_eq gagal")
        && k.contains("defer jalan\n  GAGAL test_defer (baris 17)") && k.contains("  GAGAL test_modul — base32::encode")
        && !k.contains("main tidak jalan") && k.ends_with("--- 9 test: 4 lulus, 5 gagal ---\n"), "{}", k);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `proses::tulis` ke anak yang dihentikan menjawab `Err`, bukan SIGPIPE yang mematikan biner (AGI-20261119-30).
#[test]
fn proses_tidak_macet_dan_tidak_mati_sigpipe() {
    if !ada_clang() || !cfg!(unix) { eprintln!("lewati"); return; }
    let l = jalankan_llvm("package main\npub fn main() {\n    let besar = str::repeat(\"x\", 300000)\n    let a = proses::mulai(\"sleep\", [\"5\"], dict { batas_ms: 400 }).unwrap()\n    let r = proses::tulis(a, besar)\n    wok(\"tulis selesai\", r.is_err())\n    let b = proses::mulai(\"sleep\", [\"5\"], dict { batas_ms: 400, masukan: besar }).unwrap()\n    wok(\"mulai kembali\")\n    var s = proses::baca(b).unwrap()\n    while !s.selesai { time::sleep_ms(50); s = proses::baca(b).unwrap() }\n    wok(\"habis waktu\", s.habis_waktu)\n    let c = proses::mulai(\"sh\", [\"-c\", \"sleep 2 & echo hai\"]).unwrap()\n    time::sleep_ms(200)\n    var t = proses::baca(c).unwrap()\n    while !t.selesai { time::sleep_ms(50); t = proses::baca(c).unwrap() }\n    wok(\"cucu\", str::trim(t.keluaran))\n}\n");
    assert!(l.sukses, "{}", l.galat);
    assert_eq!(l.keluaran, "tulis selesai true\nmulai kembali\nhabis waktu true\ncucu hai");
}

/// Stack korutin yang selesai dilepas walau banyak yang selesai beruntun sebelum `spawn` berikutnya: jumlah pemetaan
/// memori tidak ikut jumlah gelombang goroutine (AGI-20261119-12; dulu 2 VMA dan 1 MiB bocor per korutin).
#[test]
fn stack_korutin_selesai_dilepas() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let peta = |gelombang: usize| -> usize {
        let src = format!("package main\npub fn main() {{ let done = Chan::new(10)\n for b in 0..{} {{\n \
            for i in 0..10 {{ go {{ done.send(1) }} }}\n for i in 0..10 {{ <-done }} }}\n \
            wok(len(str::split(fs::read(\"/proc/self/maps\"), \"\\n\"))) }}", gelombang);
        let l = jalankan_llvm(&src);
        assert!(l.sukses, "{}\n{}", src, l.galat);
        l.keluaran.trim().parse().unwrap()
    };
    let (sedikit, banyak) = (peta(5), peta(60));
    assert!(banyak < sedikit + 20, "pemetaan memori naik {} -> {} untuk 50 -> 600 goroutine", sedikit, banyak);
}

/// Kebuntuan yang terlihat dari goroutine `spawn` atau badan Future mengakhiri programnya SEKALI.
/// Dulu goroutine itu saja yang tamat, lalu kebuntuan yang sama ditemukan lagi sampai stack habis.
#[test]
fn kebuntuan_dari_goroutine_dilaporkan_sekali() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    for src in [
        "package main\npub fn main() { let m = Mutex::new()\n let c = make_chan(int)\n m.lock()\n spawn { m.lock()\n c <- 1 }\n wok(\"mulai\")\n wok(<-c) }",
        "package main\npub fn main() { let m = Mutex::new()\n m.lock()\n let f = Future::new(|| { m.lock()\n 1 })\n wok(\"mulai\")\n wok(future::await(f)) }",
    ] {
        let l = jalankan_llvm(src);
        assert!(!l.sukses && l.keluaran == "mulai", "{}\n{}", src, l.galat);
        assert_eq!(l.galat.matches("kebuntuan: semua goroutine sedang menunggu channel atau kunci").count(), 1, "{}\n{}", src, l.galat);
        assert!(!l.galat.contains("goroutine error") && !l.galat.contains("rekursi"), "{}\n{}", src, l.galat);
    }
}

/// **Tiap program `PARITAS` yang LLVM jalankan menjawab sama dengan acuan**
/// (Fase LLVM-16).
/// Bangun biner `--emit-llvm` tanpa menjalankannya. `None` kalau kompilasinya gagal.
fn bangun_llvm(dir: &std::path::Path, nama: &str, src: &str) -> Option<std::path::PathBuf> {
    let file = dir.join(format!("{}.jrg", nama));
    std::fs::write(&file, src).expect("tulis sumber");
    let bin = dir.join(format!("{}.bin", nama));
    let out = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(&bin).arg("--no-run")
        .env("JRG_SOPAN", "1").env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY")
        .output().expect("jalankan jrgc --emit-llvm");
    out.status.success().then_some(bin)
}

/// Waktu tercepat dari `kali` putaran, dengan batas memori: bentuk kuadratik di backend ini
/// juga kuadratik dalam MEMORI, dan tanpa batas ia menghabiskan mesinnya sebelum gagal.
fn tercepat_biner(bin: &std::path::Path, kali: usize) -> Option<f64> {
    let mut terbaik: Option<f64> = None;
    for _ in 0..kali {
        let t = std::time::Instant::now();
        let out = Command::new("sh").arg("-c").arg("ulimit -v 3000000; exec \"$0\"").arg(bin)
            .output().expect("jalankan biner");
        if !out.status.success() { return None; }
        let d = t.elapsed().as_secs_f64();
        terbaik = Some(terbaik.map_or(d, |x: f64| x.min(d)));
    }
    terbaik
}

/// (nama, kepala, badan `main` dengan `N` di tempat ukurannya, N kecil, batas rasio untuk 8x N).
/// Linear berarti sekitar 8x, kuadratik 64x; yang O(1) terhadap N dibatasi 4x.
const BIAYA_LLVM: &[(&str, &str, &str, usize, f64)] = &[
    // #1540: penumpuk tampilan yang diperpanjang arena di tempat (`acc + ", "`) tetap dikenali sebagai pengumpul.
    ("str(larik) yang tumbuh", "fn b(n: int) -> []int { var a: []int = []\n for i in 0..n { a = a.push(i * 7919) }\n return a }\n",
     "for _, k in [N, N] { let a = b(k)\n let s = str(a)\n if len(s) < k { wok(k) } }", 4000, 24.0),
    ("a = a + [x]", "", "var a: []int = []\n var i = 0\n while i < N { a = a + [i]\n i += 1 }\n wok(len(a))", 200_000, 24.0),
    // #1579: larik di dalam dict; `dict::set` berkunci dan bernilai panggilan tetap di tempat.
    ("h[k] = h[k].push(x)", "", "var h = {\"q\": [0]}\n for i in 0..N { h[\"q\"] = h[\"q\"].push(i) }\n wok(len(h[\"q\"]))", 50_000, 24.0),
    ("h[k] = h[k] + [x]", "", "var h = {\"q\": [0]}\n for i in 0..N { h[\"q\"] = h[\"q\"] + [i] }\n wok(len(h[\"q\"]))", 50_000, 24.0),
    ("d = dict::set(d, str(i), f(i))", "fn f(i: int) -> int { return i * 2 }\n",
     "var d = {\"0\": 0}\n for i in 0..N { d = dict::set(d, str(i), f(i)) }\n wok(len(d))", 20_000, 24.0),
    ("a = a + [[x, x]]", "", "var a: [][]int = []\n var i = 0\n while i < N { a = a + [[i, i]]\n i += 1 }\n wok(len(a))", 100_000, 24.0),
    ("var modul dibaca bersama fungsi yang menulis var LAIN", "var G: []int = []\nvar B = 7\nfn acak(n: int) -> int { B = (B * 1103 + 12345) % 1048576\n return B % n }\nfn ambil(a: []int, i: int) -> int { return a[i] }\n",
        "for i in 0..N { G += [i] }\n var s = 0\n for i in 0..N { s += arr::get_or(G, acak(N), 0) + G[acak(N)] + ambil(G, acak(N)) }\n wok(s)", 20_000, 24.0),
    ("arr::sort_by", "", "var a: []int = []\n for i in 0..N { a += [(i * 7919) % 1000003] }\n var s = 0\n s += len(arr::sort_by(a, |x, y| x - y))\n wok(s)", 20_000, 24.0),
    ("arr::sort_by_key", "", "var a: []int = []\n for i in 0..N { a += [(i * 7919) % 1000003] }\n var s = 0\n s += len(arr::sort_by_key(a, |x| x))\n wok(s)", 20_000, 24.0),
    ("arr::unique", "", "var a: []int = []\n for i in 0..N { a += [(i * 7919) % 1000003] }\n var s = 0\n s += len(arr::unique(a))\n wok(s)", 20_000, 24.0),
    ("arr::union/intersect/difference", "", "var a: []int = []\n for i in 0..N { a += [(i * 7919) % 1000003] }\n var s = 0\n s += len(arr::union(a, a)) + len(arr::intersect(a, a)) + len(arr::difference(a, a))\n wok(s)", 20_000, 24.0),
    ("x = f(x) dengan var t = x", "struct T { pub isi: []int, pub j: int }\nfn f(t0: T, i: int) -> T { var t = t0\n t.isi[i] = i\n return t }\n",
        "var x = T { isi: arr::fill(0, N), j: 0 }\n for i in 0..N { x = f(x, i) }\n wok(x.isi[N - 1])", 20_000, 24.0),
    ("x = x.m() dengan var t = self", "struct T { pub isi: []int, pub j: int }\nimpl T { fn m(self, i: int) -> T { var t = self\n t.isi[i] = i\n return t } }\n",
        "var x = T { isi: arr::fill(0, N), j: 0 }\n for i in 0..N { x = x.m(i) }\n wok(x.isi[N - 1])", 20_000, 24.0),
    ("A = A + [x] atas var modul", "var A: []int = []\n", "var i = 0\n while i < N { A = A + [i]\n i += 1 }\n wok(len(A))", 200_000, 24.0),
    ("a = a + [x] lewat tangkapan closure", "",
     "var a: []int = []\n let f = |x: int| { a = a + [x] }\n var i = 0\n while i < N { f(i)\n i += 1 }\n wok(len(a))", 100_000, 24.0),
    ("p.xs = p.xs + [x]", "struct P { pub xs: []int }\n",
     "var p = P { xs: [] }\n var i = 0\n while i < N { p.xs = p.xs + [i]\n i += 1 }\n wok(len(p.xs))", 200_000, 24.0),
    ("q = q.push(x)", "struct Q { pub xs: []int }\nimpl Q { pub fn push(self, x: int) -> Q { self.xs += [x]\n return self } }\n",
     "var q = Q { xs: [] }\n var i = 0\n while i < N { q = q.push(i)\n i += 1 }\n wok(len(q.xs))", 200_000, 24.0),
    ("s = s + \"x\" melewati satu chunk arena", "", "var s = \"\"\n var i = 0\n while i < N { s = s + \"x\"\n i += 1 }\n wok(len(s))", 500_000, 24.0),
    // #1053: `let r = arr::pop(a); a = r[0]` berbagi penyangga — dulu disalin tiap pop dan 20 ribu pop habis 4 GB.
    ("let r = arr::pop(a); a = r[0]", "", "var a = arr::fill(1, N)\n var s = 0\n while len(a) > 0 {\n let r = arr::pop(a)\n a = r[0]\n s += 1 }\n wok(s)", 100_000, 24.0),
    // Fase AMAN-34 (#918): `x = [.., x, ..]` memindahkan `x` — dulu disalin utuh tiap langkah (20 ribu langkah 3 GB).
    ("a = [a, x] membungkus dirinya", "", "var a = []\n var i = 0\n while i < N { a = [a, i]\n i += 1 }\n wok(len(a))", 50_000, 24.0),
    // #1386: `d = L::Isi(i, d)` memindahkan `d` ke kotaknya — dulu dua salinan rantai utuh tiap langkah (8 000 simpul 3 s).
    ("d = L::Isi(i, d) membangun rantai", "enum L { Isi(int, L), Kosong }\n",
     "var d = L::Kosong\n var i = 0\n while i < N { d = L::Isi(i, d)\n i += 1 }\n match d { L::Isi(x, _) => wok(x), L::Kosong => wok(0) }", 50_000, 24.0),
    // `None` di kepala: badan diganti `N` → angka di semua tempat, juga di dalam `None`.
    ("n = S { v: i, next: Some(n) } membangun rantai", "struct S { pub v: int, pub next: Option<S> }\nfn ujung() -> S { return S { v: 0, next: None } }\n",
     "var n = ujung()\n var i = 0\n while i < N { n = S { v: i, next: Some(n) }\n i += 1 }\n wok(n.v)", 50_000, 24.0),
    // #1390: `match c { L::Isi(x, r) => { .. c = r } }` memindahkan ekornya — dulu disalin tiap langkah (8 000 simpul 1,4 s).
    ("c = r menelusuri rantai", "enum L { Isi(int, L), Kosong }\n",
     "var d = L::Kosong\n var i = 0\n while i < N { d = L::Isi(i, d)\n i += 1 }\n var n = 0\n var c = d\n var jalan = true\n while jalan {\n match c {\n L::Isi(x, r) => { n = n + x\n c = r }\n L::Kosong => { jalan = false }\n }\n }\n wok(n)", 50_000, 24.0),
    ("d = E::V { a: i, b: d } membangun rantai", "enum E { V { a: int, b: E }, K }\n",
     "var d = E::K\n var i = 0\n while i < N { d = E::V { a: i, b: d }\n i += 1 }\n match d { E::V { a, b: _ } => wok(a), E::K => wok(0) }", 50_000, 24.0),
    // Fase AMAN-35 (#922): rune ditempel lewat penyangga stack — dulu tiap rune teks arena baru, `s` disalin.
    ("s = s + rune", "", "let cs = str::chars(str::repeat(\"ab,\", N))\n var s = \"\"\n for _, c in cs { s = s + c }\n wok(len(s))", 50_000, 24.0),
    ("x = arr::pop(x)[0] di antara push", "", "var a: []string = []\n for _, i in range(N) { a = arr::push(a, \"a\")\n a = arr::pop(a)[0]\n a = arr::push(a, \"b\") }\n wok(len(a))", 50_000, 24.0),
    // Fase AMAN-35 (#923): `jrg_str_next_char` dulu memvalidasi SELURUH teks tiap langkah.
    ("for c in s atas teks", "", "let s = str::repeat(\"ab,\", N)\n var k = 0\n for _, c in s { if c == 'b' { k += 1 } }\n wok(k)", 100_000, 24.0),
    // Fase AMAN-35 (#923): fungsi yang punya closure dulu menyalin `x` untuk sisi kanan yang memanggil apa pun.
    ("x = arr::push(x, arr::map(.., closure))", "", "var x = [[0]]\n for _, i in range(N) { x = arr::push(x, arr::map([i], |y| y + 1)) }\n wok(len(x))", 20_000, 24.0),
    ("std/csv::parse", "import \"std/csv\"\n", "var b: []string = []\n for _, i in range(N) { b = arr::push(b, «${i},\\\"a,b\\\",x») }\n wok(len(csv::parse(str::join(b, \"\\n\"))))", 5_000, 24.0),
    ("d[k] = v", "", "var d: dict<int> = dict::new()\n var i = 0\n while i < N { d[str(i)] = i\n i += 1 }\n wok(len(d))", 50_000, 24.0),
    // Fase AMAN-38: `x = f(x, ..)` yang cuma mengembalikan `x` tidak lagi menyalin struct berisi dict, juga
    // lewat bongkar dan fungsi modul — dulu tiap panggilan menyalin dict-nya, dan arena tidak membebaskannya.
    ("x = f(x, ..) atas struct berisi dict", "struct P { pub d: dict = dict::new() }\nfn tulis(p, k) {\n p.d[k] = 1\n return p\n}\n",
     "var p = P {}\n for _, i in range(N) { p = tulis(p, str(i)) }\n wok(len(p.d))", 5_000, 24.0),
    // Fase AMAN-38 (#938): lokal di fungsi yang punya closure, tapi tidak disebut closure itu, dipinjamkan.
    ("argumen dari fungsi ber-closure ke parameter yang cuma dibaca", "fn satu(x: []int) -> int { return x[0] }\n",
     "let a = arr::map(arr::fill(0, N), |y| y + 1)\n var i = 0\n var s = 0\n while i < 200000 { s += satu(a)\n i += 1 }\n wok(s)", 2_000, 4.0),
    ("x, _ = m::f(x, ..): std/batas::coba", "import \"std/batas\"\n",
     "var p = batas::baru(5, 0.001, N)\n for _, i in range(N) { p, _ = batas::coba(p, «k${i}», i) }\n wok(batas::jumlah_kunci(p))", 2_000, 24.0),
    // Antrean B butir 4: `var b = a` antar-lokal polos berbagi penyangga — dulu disalin tiap kali (16 ribu × 16 ribu
    // elemen: 1,2 s dan 1,9 GB).
    ("let t = [a] yang cuma dibaca", "",
     "var a = arr::fill(0, N)\n var i = 0\n var s = 0\n while i < 200000 { let t = [a]\n s += len(t[0])\n i += 1 }\n wok(s)", 2_000, 4.0),
    ("var n = m atas larik bersarang yang cuma dibaca", "",
     "var m: [][]int = [arr::fill(0, N)]\n var i = 0\n var s = 0\n while i < 200000 { var n = m\n s += n[0][0]\n i += 1 }\n wok(s)", 2_000, 4.0),
    ("var b = a yang cuma dibaca", "",
     "var a = arr::fill(0, N)\n var i = 0\n var s = 0\n while i < 200000 { var b = a\n s += b[0]\n i += 1 }\n wok(s)", 2_000, 4.0),
    ("array sebagai argumen ke parameter yang cuma dibaca", "fn pjg(x: []int) -> int { return len(x) + x[0] }\n",
     "var a = arr::fill(0, N)\n var i = 0\n var s = 0\n while i < 200000 { s += pjg(a)\n i += 1 }\n wok(s)", 2_000, 4.0),
    ("struct berisi array sebagai argumen", "struct P { pub xs: []int }\nfn pjg(p: P) -> int { return len(p.xs) }\n",
     "var p = P { xs: arr::fill(0, N) }\n var i = 0\n var s = 0\n while i < 200000 { s += pjg(p)\n i += 1 }\n wok(s)", 2_000, 4.0),
    ("array bersarang sebagai argumen, satu elemennya dibaca", "fn satu(x: [][]int, i: int) -> int { return x[i][0] }\n",
     "var a: [][]int = []\n var i = 0\n while i < N { a = a + [[i]]\n i += 1 }\n var s = 0\n i = 0\n while i < 100000 { s += satu(a, i % 1000)\n i += 1 }\n wok(s)", 1_000, 4.0),
    // Teks berkapasitas (`jrg_teks_alok`): pengumpul yang tumbuh di loop yang juga mengalokasi, dua pengumpul
    // bergantian, dan `a = a.push(x)` bentuk method — dulu kuadratik (80 ribu putaran: 2,7 s, >10 s).
    ("teks tumbuh bersama alokasi lain di loop", "",
     "var s = \"\"\n var t = \"\"\n var n = 0\n for i in 0..N { s = s + str::upper(\"a\")\n t += \"abc\"[i % 3]\n let u = str::repeat(\"q\", 40) + str(i)\n n += len(u) }\n wok(len(s) + len(t) + n)", 10_000, 24.0),
    ("x.f = x.f.push(..) dan a[0] = a[0].push(..), elemen struct", "struct T { pub a: int, pub s: string }\nstruct B { pub xs: []int, pub ts: []T }\n",
     "var b = B { xs: [], ts: [] }\n var a: [][]int = [[], []]\n var ys: []T = []\n for i in 0..N { b.xs = b.xs.push(i)\n b.ts = b.ts.push(T { a: i, s: \"t\" })\n a[0] = a[0].push(i)\n ys = ys.push(T { a: i, s: \"u\" }) }\n wok(len(b.xs) + len(b.ts) + len(a[0]) + len(ys))", 5_000, 24.0),
    // #1523: evakuasi menyalin larik field pas panjangnya, jadi tiap putaran sesudah ambang memicu evakuasi lagi.
    ("field larik bertag tumbuh melewati ambang evakuasi", "struct Q { pub isi: array }\n",
     "var q = Q { isi: [] }\n for i in 0..N { q.isi += [i] }\n wok(len(q.isi))", 20_000, 24.0),
    ("a = a.push(x) bentuk method", "",
     "var a: []string = []\n for i in 0..N { a = a.push(str(i)) }\n wok(len(a))", 10_000, 24.0),
    // `s + str(n)` dua operand: digit sementaranya dulu mengisi ujung arena sesudah `s`, jadi `s` disalin tiap
    // putaran (`benchmarks/acuan/teks.jrg` 783 ms, VM 171 ms).
    ("s = s + str(n) dan s += str(n)", "",
     "var s = \"\"\n var t = \"\"\n for i in 0..N { s = s + str(i % 10)\n t += str(i % 7) }\n wok(len(s) + len(t))", 20_000, 24.0),
];

/// Padanan `memory_model.rs`/`vm_complexity.rs` untuk backend LLVM: ukuran dikali 8, lalu
/// rasio waktunya dibandingkan dengan batasnya.
#[test]
fn biaya_di_llvm_tetap_linear() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let dir = dir_uji("biaya");
    let mut temuan = Vec::new();
    for (i, (nama, kepala, badan, n, batas)) in BIAYA_LLVM.iter().enumerate() {
        let sumber = |n: usize| format!("package main\n{}pub fn main() {{\n {}\n}}\n", kepala, badan.replace('N', &n.to_string()));
        let (Some(kecil), Some(besar)) = (bangun_llvm(&dir, &format!("k{}", i), &sumber(*n)),
                                          bangun_llvm(&dir, &format!("b{}", i), &sumber(*n * 8))) else {
            temuan.push(format!("  {}: tidak terkompilasi", nama));
            continue;
        };
        let Some(a) = tercepat_biner(&kecil, 3) else { temuan.push(format!("  {}: gagal di N = {} (batas memori 3 GB)", nama, n)); continue };
        let Some(b) = tercepat_biner(&besar, 3) else {
            temuan.push(format!("  {}: gagal di N = {} (kehabisan memori berarti menyalin tiap langkah)", nama, n * 8));
            continue;
        };
        let rasio = b / a;
        if rasio > *batas {
            temuan.push(format!("  {}: {:.1}x untuk 8x N (batas {}x; {:.1} ms -> {:.1} ms)", nama, rasio, batas, a * 1e3, b * 1e3));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(temuan.is_empty(), "biaya di backend LLVM tumbuh lebih cepat dari ukurannya:\n{}", temuan.join("\n"));
}

/// Sumber yang sama menghasilkan IR yang sama. Dulu penyimpul lokal bertumbuh membaca urutan `HashMap`,
/// jadi pemanggil dan badan `std/csv::from_dicts` bisa sepakat beda tipe: 7 dari 12 kompilasi rusak (#972).
#[test]
fn ir_sama_tiap_kompilasi() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let dir = dir_uji("ir-tetap");
    let bungkus = dir.join("clang");
    std::fs::write(&bungkus, "#!/bin/sh\nfor a; do case $a in *.ll) cp \"$a\" \"$JRG_SALIN_IR\";; esac; done\nexit 1\n")
        .expect("tulis pembungkus");
    let _ = Command::new("chmod").arg("+x").arg(&bungkus).status();
    let mut korpus: Vec<(String, String)> = vec![("csv to_dicts/from_dicts".into(),
        "package main\nimport \"std/csv\"\npub fn main() {\n    let d = csv::to_dicts([[\"nama\"], [\"ani\"]])\n    \
         wok(csv::from_dicts([\"nama\"], d))\n}\n".into())];
    for nama in ["collections", "functions", "semantik_nilai"] {
        let p = format!("{}/tests/conformance/{}.jrg", env!("CARGO_MANIFEST_DIR"), nama);
        korpus.push((nama.into(), std::fs::read_to_string(&p).expect("baca konformans")));
    }
    // Dua larik yang tumbuh di satu loop: slot kapasitasnya dulu dinolkan dalam urutan tabel hash.
    korpus.push(("dua larik tumbuh".into(), "package main\nfn f(n: int) -> int {\n    var j = 0\n    for i in 0..n {\n        \
        var a = [i]\n        var b = [i]\n        var c = [i]\n        for k in 0..3 { a = a + [k]\n b = b + [k]\n c = c + [k] }\n        \
        j = j + len(a) + len(b) + len(c)\n    }\n    return j\n}\npub fn main() { wok(f(4)) }\n".into()));
    let mut temuan = Vec::new();
    for (nama, src) in &korpus {
        let file = dir.join("p.jrg");
        std::fs::write(&file, src).expect("tulis sumber");
        let ir: Vec<Vec<u8>> = (0..3).map(|k| {
            let salin = dir.join(format!("ir{}.ll", k));
            let _ = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join("p.bin")).arg("--no-run")
                .env("JRGC_CLANG", &bungkus).env("JRG_SALIN_IR", &salin).env("JRG_SOPAN", "1").output();
            std::fs::read(&salin).unwrap_or_default()
        }).collect();
        if ir[0].is_empty() { temuan.push(format!("  {}: IR tidak tertulis", nama)); }
        else if ir[0] != ir[1] || ir[0] != ir[2] { temuan.push(format!("  {}: IR berbeda antar kompilasi", nama)); }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(temuan.is_empty(), "IR backend LLVM tidak tetap:\n{}", temuan.join("\n"));
}

/// `d[k] op= v` MEMBACA dulu: kunci yang belum ada gagal seperti `--vm`, sesudah `v` dihitung (#1580). Interpreter juga
/// menolak dengan kalimat lain, jadi pembandingnya di sini `--vm`.
#[test]
fn gabungan_atas_kunci_hilang_ditolak_di_llvm() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    for badan in ["var h = {\"q\": 1}\n h[\"z\"] += f(2)", "var h = {\"q\": 1}\n h.z -= f(2)", "var h = {\"q\": \"a\"}\n h[\"z\"] += f(\"b\")",
                  "var h = {\"q\": [1]}\n h[\"z\"] += [f(2)]", "var h = {\"a\": {\"q\": 1}}\n h[\"a\"][\"z\"] *= f(2)",
                  "var h = {\"q\": 1, \"s\": \"a\"}\n h[\"z\"] += f(2)"] {
        let src = format!("package main\nfn f(x) {{ wok(\"nilai\")\n return x }}\npub fn main() {{\n {}\n wok(\"lewat\", h)\n}}\n", badan);
        let (vm, llvm) = (jalankan_vm(&src), jalankan_llvm(&src));
        let kalimat = |h: &Hasil| h.galat.lines().find(|l| l.contains("error")).unwrap_or("").to_string();
        assert!(!vm.sukses && !llvm.sukses, "{}: harus gagal di dua mesin\n{}\n{}", badan, vm.keluaran, llvm.keluaran);
        assert_eq!((vm.keluaran.as_str(), kalimat(&vm)), (llvm.keluaran.as_str(), kalimat(&llvm)), "{}", badan);
        assert!(kalimat(&llvm).contains("`z`"), "{}: {}", badan, kalimat(&llvm));
    }
}

/// Tempat yang cuma DIBACA lewat kunci dict yang belum ada gagal seperti acuan, bukan menyisipkan kuncinya (#1581).
#[test]
fn membaca_kunci_hilang_tidak_menyisipkannya_di_llvm() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    for (isi, badan) in [
        ("{\"a\": [1]}", "wok(d[\"z\"].len())"), ("{\"a\": [1]}", "wok(d.z.first())"), ("{\"a\": [1]}", "wok(d[\"z\"][0:0])"),
        ("{\"a\": {\"b\": 1}}", "wok(dict::get(d[\"z\"], \"b\"))"), ("{\"a\": {\"b\": 1}}", "wok(d[\"z\"].has(\"b\"), d[\"z\"].keys())"),
        ("{\"a\": S { n: 1 }}", "wok(d[\"z\"].ambil())"), ("{\"a\": S { n: 1 }}", "wok(S::ambil(d[\"z\"]))"),
        ("{\"a\": S { n: 1 }}", "wok(S { ...d[\"z\"] })"), ("{\"a\": {\"b\": {\"c\": 1}}}", "wok(d[\"z\"][\"b\"][\"c\"])"),
        ("{\"a\": {\"b\": {\"c\": 1}}}", "d[\"z\"][\"b\"][\"c\"] = 1"), ("{\"a\": {\"b\": {\"c\": 1}}}", "d[\"z\"][\"b\"][\"c\"] += 1"),
        ("{\"a\": [1], \"s\": \"x\"}", "wok(d[\"z\"].len())"), ("{\"a\": [1]}", "d[\"a\"] = d[\"a\"] + d[\"z\"]"),
    ] {
        let src = format!("package main\nstruct S {{ pub n: int }}\nimpl S {{ fn ambil(self) {{ return self.n }} }}\n\
            pub fn main() {{\n var d = {}\n wok(\"dulu\")\n {}\n wok(\"lewat\", d)\n}}\n", isi, badan);
        let (acuan, vm, llvm) = (jalankan_interp(&src), jalankan_vm(&src), jalankan_llvm(&src));
        let ringkas = |h: &Hasil| (h.sukses, h.keluaran.clone(), h.galat.lines().find(|l| l.contains("error")).unwrap_or("").to_string());
        assert!(!acuan.sukses && acuan.keluaran == "dulu", "{}: {:?}", badan, ringkas(&acuan));
        assert_eq!(ringkas(&vm), ringkas(&acuan), "{} (vm)", badan);
        assert_eq!(ringkas(&llvm), ringkas(&acuan), "{} (llvm)", badan);
    }
}

/// IR `-g` tanpa penanda dan metadata debugnya: harus persis IR tanpa `-g`.
fn buang_debug(ir: &str) -> String {
    let badan = ir.split("\n!llvm.dbg.cu").next().unwrap_or(ir);
    badan.lines().filter(|l| !l.starts_with("  call void @llvm.dbg.declare(") && !l.contains("%jrg.dbg.")).map(|l| match l.split_once(" !dbg !").filter(|(_, x)| x.trim_end_matches(" {").bytes().all(|b| b.is_ascii_digit())) {
        Some((k, x)) => format!("{}{}", k.trim_end_matches(','), if x.ends_with('{') { " {" } else { "" }),
        None => l.to_string(),
    }).collect::<Vec<_>>().join("\n").trim_end().to_string()
}

/// `-g` cuma menambah: instruksi yang dihasilkan sama persis, dan IR-nya diterima pemeriksa LLVM.
#[test]
fn info_debug_tidak_mengubah_kode() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let dir = dir_uji("debug-ir");
    let kerja = std::sync::Mutex::new(PARITAS_LLVM.iter().enumerate().collect::<Vec<_>>());
    let temuan = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| loop {
        let Some((i, (nama, src))) = kerja.lock().unwrap().pop() else { break };
        let file = dir.join(format!("{}.jrg", i));
        std::fs::write(&file, src).expect("tulis sumber");
        let ir = |g: &[&str]| {
            let ll = dir.join(format!("{}{}.ll", i, g.len()));
            let _ = Command::new(jrgc()).arg(&file).arg("--emit-llvm").args(g).arg("-o").arg(&ll).output();
            (std::fs::read_to_string(&ll).unwrap_or_default(), ll)
        };
        let ((polos, a), (debug, b)) = (ir(&[]), ir(&["-g"]));
        if polos.is_empty() || !debug.contains("!llvm.dbg.cu") { temuan.lock().unwrap().push(format!("  {}: IR tidak tertulis", nama)); }
        else if polos.trim_end() != buang_debug(&debug) { temuan.lock().unwrap().push(format!("  {}: `-g` mengubah kodenya", nama)); }
        else if i % 6 == 0 {
            let c = Command::new("clang").args(["-Wno-override-module", "-O0", "-c", "-x", "ir"]).arg(&b).arg("-o").arg(dir.join(format!("{}.o", i)))
                .output().expect("clang");
            if !c.status.success() || !c.stderr.is_empty() {
                temuan.lock().unwrap().push(format!("  {}: {}", nama, String::from_utf8_lossy(&c.stderr)));
            }
        }
        for f in [a, b, file, dir.join(format!("{}.o", i))] { let _ = std::fs::remove_file(f); }
    }); });
    let _ = std::fs::remove_dir_all(&dir);
    let temuan = temuan.into_inner().unwrap();
    assert!(temuan.is_empty(), "{} program:\n{}", temuan.len(), temuan.join("\n"));
}

/// Nama variabel JRG (parameter, `self`, lokal, tangkapan closure) dan jenisnya ada di info debug biner `-g`.
#[test]
fn info_debug_memuat_variabel() {
    if !ada_clang() || !Command::new("readelf").arg("--version").output().is_ok_and(|o| o.status.success()) {
        eprintln!("lewati: clang/readelf tidak ada"); return;
    }
    let dir = dir_uji("debug-var");
    let file = dir.join("p.jrg");
    std::fs::write(&file, "package main\nstruct Titik { pub x: int }\nimpl Titik {\n    fn dua(self) -> int { return self.x * 2 }\n}\n\
        fn hitung(panjang: int, lebar: float) -> float {\n    let luas = lebar * 2.0\n    var teks = \"a\"\n    teks = teks + str(panjang)\n    \
        wok(teks)\n    return luas\n}\n\
        pub fn main() {\n    var jumlah = 0\n    let tambah = |besar: int| { jumlah = jumlah + besar }\n    tambah(3)\n    \
        wok(hitung(2, 1.5), Titik { x: 4 }.dua(), jumlah)\n}\n").expect("tulis sumber");
    let bin = dir.join("p.bin");
    let o = Command::new(jrgc()).arg(&file).args(["--emit-llvm", "-g", "-o"]).arg(&bin).output().expect("jrgc");
    assert!(String::from_utf8_lossy(&o.stdout).contains("a2\n3.0 8 3"), "{:?}", o);
    let re = Command::new("readelf").arg("--debug-dump=info").arg(&bin).env("LC_ALL", "C").output().expect("readelf");
    let info = String::from_utf8_lossy(&re.stdout).into_owned();
    // Tiap entri: golongannya di baris `Abbrev Number`, namanya di baris `DW_AT_name` sesudahnya.
    let mut golongan = "";
    let mut ada = Vec::new();
    for l in info.lines() {
        if let Some((_, g)) = l.split_once("(DW_TAG_") { golongan = g.trim_end_matches(')'); }
        else if l.contains("DW_AT_name") { ada.push((golongan, l.rsplit(": ").next().unwrap_or("").trim())); }
    }
    for cari in [("formal_parameter", "panjang"), ("formal_parameter", "lebar"), ("formal_parameter", "besar"), ("formal_parameter", "self"),
                 ("variable", "luas"), ("variable", "teks"), ("variable", "jumlah"), ("variable", "tambah"), ("structure_type", "Titik")] {
        assert!(ada.contains(&cari), "{:?} tidak ada di info debug", cari);
    }
    // `jumlah` dua kali: di `main` (kotak heap) dan sebagai tangkapan di closure-nya.
    assert!(ada.iter().filter(|x| **x == ("variable", "jumlah")).count() >= 2, "`jumlah` milik `main` hilang");
    let _ = std::fs::remove_dir_all(&dir);
}

/// gdb sungguhan membaca NILAI tiap jenis dari biner `-g`: ofset, tag varian, dan isi kotak heap, bukan cuma namanya.
#[test]
fn info_debug_nilainya_dibaca_gdb() {
    if !ada_clang() || !Command::new("gdb").arg("--version").output().is_ok_and(|o| o.status.success()) {
        eprintln!("lewati: clang/gdb tidak ada"); return;
    }
    let dir = dir_uji("debug-gdb");
    let file = dir.join("p.jrg");
    std::fs::write(&file, SUMBER_GDB).expect("tulis sumber");
    let bin = dir.join("p.bin");
    let o = Command::new(jrgc()).arg(&file).args(["--emit-llvm", "-g", "-o"]).arg(&bin).output().expect("jrgc");
    assert!(String::from_utf8_lossy(&o.stdout).contains("selesai 15"), "{:?}", o);
    let baris = SUMBER_GDB.lines().position(|l| l.contains("selesai")).unwrap() + 1;
    let harap = [("titik", "{aktif = true, x = 3, y = 1.5}"), ("bentuk.varian", "Kotak"), ("bentuk.isi.Kotak.lebar", "7"),
        ("lingkar.varian", "Lingkar"), ("lingkar.isi.Lingkar._0", "9"), ("larik", "{1, 2, 3}"), ("daftar.len", "2"),
        ("*daftar.ptr@daftar.len", "{40, 50}"), ("peta.len", "1"), ("peta.ptr[0].nilai", "5"), ("pasang._0", "4"),
        ("/s *nama.ptr@nama.len", "\"Budi\""), ("campur.golongan", "string"),
        ("/s *campur.isi.teks.ptr@campur.isi.teks.len", "\"ab\""), ("jumlah", "15"), ("huruf", "65 U'A'")];
    let mut c = Command::new("gdb");
    c.args(["-nx", "-batch", "-ex", "set pagination off", "-ex", &format!("break p.jrg:{}", baris), "-ex", "run"]);
    for (i, (e, _)) in harap.iter().enumerate() {
        let (f, e) = e.strip_prefix("/s ").map_or(("", *e), |e| ("/s", e));
        c.args(["-ex", &format!("echo \\n#{}=", i), "-ex", &format!("output{} {}", f, e)]);
    }
    let o = c.arg(&bin).env("DEBUGINFOD_URLS", "").env("LC_ALL", "C.UTF-8").output().expect("gdb");
    let teks = String::from_utf8_lossy(&o.stdout).into_owned();
    let beda: Vec<String> = harap.iter().enumerate().filter_map(|(i, (e, h))| {
        let awal = format!("#{}=", i);
        let d = teks.lines().find_map(|l| l.strip_prefix(awal.as_str())).unwrap_or("<tidak ada>");
        (d != *h).then(|| format!("{}: {} (harusnya {})", e, d, h))
    }).collect();
    assert!(beda.is_empty(), "{:#?}\n{}\n{}", beda, teks, String::from_utf8_lossy(&o.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Nama yang lahir di sebuah blok, kepala `for`, atau lengan `match` cuma terlihat gdb di dalamnya, dan yang membayangi menang.
#[test]
fn info_debug_mengenal_cakupan_blok() {
    if !ada_clang() || !Command::new("gdb").arg("--version").output().is_ok_and(|o| o.status.success()) {
        eprintln!("lewati: clang/gdb tidak ada"); return;
    }
    let dir = dir_uji("debug-blok");
    let file = dir.join("p.jrg");
    let sumber = "package main\nenum E { A(int), B }\nfn coba(n: int, e: E) -> int {\n    let x = 1\n    if n > 0 {\n        let x = 2.5\n        \
        wok(\"satu\", x)\n    }\n    for i in 0..1 {\n        let y = i + 40\n        wok(\"dua\", y)\n    }\n    match e {\n        \
        E::A(z) => {\n            wok(\"tiga\", z)\n        }\n        E::B => wok(\"b\")\n    }\n    wok(\"empat\", x)\n    return x\n}\n\
        pub fn main() { wok(coba(3, E::A(9))) }\n";
    std::fs::write(&file, sumber).expect("tulis sumber");
    let bin = dir.join("p.bin");
    let o = Command::new(jrgc()).arg(&file).args(["--emit-llvm", "-g", "-o"]).arg(&bin).output().expect("jrgc");
    assert!(String::from_utf8_lossy(&o.stdout).contains("satu 2.5\ndua 40\ntiga 9\nempat 1\n1"), "{:?}", o);
    // Kosong = gdb tidak mengenal namanya di sana.
    let harap = [("satu", ["2.5", "", "", "", "3"]), ("dua", ["1", "0", "40", "", "3"]), ("tiga", ["1", "", "", "9", "3"]), ("empat", ["1", "", "", "", "3"])];
    let mut c = Command::new("gdb");
    c.args(["-nx", "-batch", "-ex", "set pagination off"]);
    for (kata, _) in &harap {
        let b = sumber.lines().position(|l| l.contains(&format!("\"{}\"", kata))).unwrap() + 1;
        c.args(["-ex", &format!("break p.jrg:{}", b)]);
    }
    c.args(["-ex", "run"]);
    for (kata, _) in &harap {
        for nama in ["x", "i", "y", "z", "n"] { c.args(["-ex", &format!("echo \\n#{}.{}=", kata, nama), "-ex", &format!("output {}", nama)]); }
        c.args(["-ex", "echo \\n", "-ex", "continue"]);
    }
    let o = c.arg(&bin).env("DEBUGINFOD_URLS", "").env("LC_ALL", "C.UTF-8").output().expect("gdb");
    let teks = String::from_utf8_lossy(&o.stdout).into_owned();
    let mut beda = Vec::new();
    for (kata, isi) in &harap {
        for (nama, h) in ["x", "i", "y", "z", "n"].iter().zip(isi) {
            let awal = format!("#{}.{}=", kata, nama);
            let d = teks.lines().find_map(|l| l.strip_prefix(awal.as_str())).unwrap_or("<tidak ada>");
            if d != *h { beda.push(format!("{}{} (harusnya `{}`)", awal, d, h)); }
        }
    }
    assert!(beda.is_empty(), "{:#?}\n{}\n{}", beda, teks, String::from_utf8_lossy(&o.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

const SUMBER_GDB: &str = r#"package main
struct Titik { pub aktif: bool, pub x: int, pub y: float }
enum Bentuk { Kosong, Lingkar(int), Kotak { lebar: int } }
pub fn main() {
    let titik = Titik { aktif: true, x: 3, y: 1.5 }
    let bentuk = Bentuk::Kotak { lebar: 7 }
    let lingkar = Bentuk::Lingkar(9)
    let larik = [1, 2, 3]
    var daftar: []int = []
    daftar = daftar + [40]
    daftar = daftar + [50]
    let peta = {"satu": 5}
    let pasang = (4, "x")
    let nama = "Budi"
    let huruf = 'A'
    var campur = 1
    campur = "ab"
    var jumlah = 0
    let tambah = |besar: int| { jumlah = jumlah + besar }
    tambah(15)
    wok("selesai", jumlah)
    wok(titik, bentuk, lingkar, larik, daftar, peta, pasang, nama, huruf, campur)
}
"#;

/// Nama fungsi dan baris JRG terbaca dari biner `-g` lewat `addr2line`; tanpa `-g` tidak ada.
#[test]
fn info_debug_menunjuk_baris_jrg() {
    let ada = |p: &str| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success());
    if !ada_clang() || !ada("nm") || !ada("addr2line") { eprintln!("lewati: clang/nm/addr2line tidak ada"); return; }
    let dir = dir_uji("debug-baris");
    let file = dir.join("p.jrg");
    std::fs::write(&file, "package main\nstruct T { pub x: int }\nimpl T {\n    fn dua(self) -> int { return self.x * 2 }\n}\n\
        fn faktorial(n: int) -> int {\n    if n < 2 { return 1 }\n    return n * faktorial(n - 1)\n}\n\
        pub fn main() { wok(faktorial(5), T { x: 4 }.dua()) }\n").expect("tulis sumber");
    let bin = dir.join("p.bin");
    let o = Command::new(jrgc()).arg(&file).args(["--emit-llvm", "-g", "-o"]).arg(&bin).output().expect("jrgc");
    assert!(String::from_utf8_lossy(&o.stdout).contains("120 8"), "{:?}", o);
    let nm = Command::new("nm").arg(&bin).output().expect("nm");
    let nm = String::from_utf8_lossy(&nm.stdout).into_owned();
    for (simbol, baris) in [("faktorial", "p.jrg:6"), ("T.dua", "p.jrg:4")] {
        let alamat = nm.lines().find(|l| l.split_whitespace().last() == Some(simbol)).and_then(|l| l.split_whitespace().next())
            .unwrap_or_else(|| panic!("simbol `{}` tidak ada:\n{}", simbol, nm));
        let a = Command::new("addr2line").args(["-f", "-e"]).arg(&bin).arg(format!("0x{}", alamat)).output().expect("addr2line");
        let a = String::from_utf8_lossy(&a.stdout).into_owned();
        assert!(a.lines().next() == Some(simbol) && a.contains(baris), "`{}` harus di {}, dapat: {}", simbol, baris, a);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tiap_program_paritas_yang_jalan_di_llvm_menjawab_sama() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let kerja = std::sync::Mutex::new(PARITAS.iter().collect::<Vec<_>>());
    let temuan = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let Some((nama, src)) = kerja.lock().unwrap().pop() else { break };
                let l = jalankan_llvm(src);
                let tercatat = PARITAS_BEDA_DI_LLVM.iter().any(|(n, _)| n == nama);
                // Ditolak LLVM: celah backend yang keras, boleh — tapi entri tercatatnya basi. Biner yang MATI
                // karena cacat jrgc (tag sampah, ukuran karangan) bukan penolakan: itu jawaban rusak.
                if !l.sukses {
                    let rusak = l.galat.contains("bug di jrgc")
                        || (l.galat.contains("memori habis") && jalankan_interp(src).sukses);
                    if rusak {
                        temuan.lock().unwrap().push(format!("  RUSAK di LLVM: {}\n    {}", nama,
                            l.galat.lines().find(|b| b.contains("error")).unwrap_or("").trim()));
                    }
                    if tercatat {
                        temuan.lock().unwrap().push(format!(
                            "  KABAR BAIK, sekarang DITOLAK LLVM — hapus dari PARITAS_BEDA_DI_LLVM: {}", nama));
                    }
                    continue;
                }
                let i = jalankan_interp(src);
                let sama = i.sukses && i.keluaran == l.keluaran;
                if sama == tercatat {
                    temuan.lock().unwrap().push(if sama {
                        format!("  KABAR BAIK, sekarang sama — hapus dari PARITAS_BEDA_DI_LLVM: {}", nama)
                    } else {
                        format!("  {}\n    acuan: {:?}\n    llvm:  {:?}", nama, i.keluaran, l.keluaran)
                    });
                }
            });
        }
    });
    let mut temuan = temuan.into_inner().unwrap();
    temuan.sort();
    assert!(temuan.is_empty(), "{} program PARITAS lewat LLVM:\n{}", temuan.len(), temuan.join("\n"));
}

#[test]
fn kata_bahasa_lain_dijawab_sama_di_tiga_mesin() {
    if !ada_clang() {
        eprintln!("LEWAT: `clang` tidak ada, sapuan tiga mesin tidak bisa dijalankan");
        return;
    }
    let nama = nama_bahasa_lain();
    assert!(nama.len() >= 20,
        "pemanenan nama dari `padanan_bahasa_lain` mengecil ({} nama) — \
         sebuah sapuan yang tidak menyapu apa pun lulus dengan sempurna", nama.len());

    let mut beda = Vec::new();
    for n in &nama {
        // Nama yang berakhiran `_` adalah ejaan yang memang tidak bisa ditulis
        // sebagai kata kunci JRG di posisi ini; dilewati dengan sebab itu.
        if n.ends_with('_') { continue; }
        let src = format!("package main\npub fn main() {{ wok({}) }}\n", n);
        let i = jalankan_interp(&src);
        let v = jalankan_vm(&src);
        let l = jalankan_llvm(&src);
        let baris = |h: &Hasil| h.galat.lines().next().unwrap_or("").to_string();
        let (bi, bv, bl) = (baris(&i), baris(&v), baris(&l));
        if i.sukses || v.sukses || l.sukses {
            beda.push(format!("  `{}` DITERIMA di salah satu mesin", n));
        } else if bi != bv || bi != bl {
            beda.push(format!("  `{}`\n    int : {}\n    vm  : {}\n    llvm: {}", n, bi, bv, bl));
        }
    }
    assert!(beda.is_empty(),
        "{} kata dari bahasa lain dijawab berbeda antar-mesin:\n{}",
        beda.len(), beda.join("\n"));
}

// ─── Tabel 1: harus identik
// ────────────────────────────────────────────────

include!("bersama/paritas_llvm.rs");

// ─── Tabel 2: gap yang diketahui
// ───────────────────────────────────────────

const BELUM_DIDUKUNG_LLVM: &[(&str, &str, &str)] = &[
    // Keputusan Agus 2026-12-05: isi dalam `Task`/`Future` (`t._ch`) bukan bagian bahasa, sengaja tidak ditiru.
    ("isi dalam Task", "package main\npub fn main() {\n let t = Task::spawn(|| 5)\n wok(typeof(t._ch))\n}",
     "backend LLVM sengaja tidak menirunya"), // SENGAJA: `t._ch` bukan bagian bahasa (keputusan Agus 2026-12-05)
    // #1300: fungsi di parameter tanpa anotasi dipanggil — dulu "nilai bertipe `<any: ...>` bukan fungsi".
    // AGI-20261120-05 (#1110): argumen bulat `u64`/`i128` di luar 64 bit bertanda — dulu dibaca -1/0 diam-diam.
    // AGI-20261119-49 (#1106): `**` yang hasilnya tidak muat tipe sempitnya, dan operand di luar 64 bit — dulu dipotong diam-diam.
    ("pangkat uint di atas 64 bit", "package main\npub fn main() { let a: uint = 2\n wok(a ** 64) }",
     "hasil `2 ** 64` = 18446744073709551616 tidak muat di bilangan bulat 64 bit tak bertanda"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    ("pangkat yang tidak muat u8", "package main\npub fn main() { wok((2 as u8) ** (8 as u8)) }",
     "hasil `2 ** 8` = 256 tidak muat di bilangan bulat 8 bit tak bertanda"), // SENGAJA: nilai disimpan selebar anotasinya, yang tak muat dilaporkan
    ("pangkat i32 beralas negatif yang tidak muat", "package main\npub fn main() { let a: i32 = -3\n wok(a ** 21) }",
     "hasil `(-3) ** 21` = -10460353203 tidak muat di bilangan bulat 32 bit bertanda"), // SENGAJA: nilai disimpan selebar anotasinya, yang tak muat dilaporkan
    // AGI-20261119-47 (#1105): `u64`/`i128` di wadah campur jalan sejak Fase 7c-3 (buram `i128`); yang di atas `i128::MAX`
    // (`u128`) tidak punya padanan di nilai JRG mana pun.
    // Fase 8c: pangkat tipe sempit yang melewati 64 bit menyebut lebar tipenya, bukan 64 bit.
    ("pangkat i32 melewati 64 bit", "package main\npub fn main() {\n let a: i32 = 3\n wok(a ** 40)\n}",
     "hasil `3 ** 40` = 12157665459056928801 tidak muat di bilangan bulat 32 bit bertanda"), // SENGAJA: nilai disimpan selebar anotasinya, yang tak muat dilaporkan
    // Fase 8c: bulat lebar bertag ke tempat `int` disebut angkanya, kalimat sama dengan aliran bulat lain.
    ("bulat lebar bertag ke tempat int", "package main\npub fn main() {\n let a: i128 = 18446744073709551616\n let xs = [a, \"x\"]\n let n: int = xs[0]\n wok(n)\n}",
     "nilai 18446744073709551616 tidak muat di `int`"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    ("u128 di atas i128::MAX masuk wadah campur", "package main\npub fn main() {\n let b: u128 = 170141183460469231731687303715884105727\n let xs = [b + 1, \"x\"]\n wok(xs)\n}",
     "tidak muat di nilai bertag"), // SENGAJA: tak punya padanan nilai JRG (acuan juga gagal)
    // 655: struct lebih (`json::merge`) berfield tambahan masuk parameter, `self`, kembalian, `let`/`var` beranotasi
    // `P`/`[]P` sejak 2026-12-07 (diturunkan per tipe); field struct, `Option<P>` dan wadah `P` yang ditulisi struct
    // lebih sesudahnya bertata letak tetap.
    ("json::merge berfield tambahan ke field bertipe struct",
     "package main\nstruct P { pub x: int, pub y: int }\nstruct K { pub p: P }\npub fn main() { let m = json::merge(dict { z: 2 }, P { x: 1, y: 3 })\n wok(K { p: m }) }",
     "membawa field selain milik `P`"), // CELAH: tata letak field/`Option`/elemen `P` tetap, field tambahan cuma hidup di struct lebih
    // Fase KEPUTUSAN-1: dulu literalnya diam-diam jadi `2.0` (dua mesin lain menyimpan `2`).
    ("literal bulat di let beranotasi float",
     "package main\npub fn main() { let x: float = 7\n wok(x / 2) }",
     "ditulis `7.0`"), // SENGAJA: KEPUTUSAN-1
    // Fase 9 (Agus 2026-12-05): anotasi lain dibuka jadi bertag, literal bulat di tempat `float` TETAP ditolak.
    ("literal bulat ke parameter dan larik float",
     "package main\nfn f(x: float) { return x / 2 }\nfn g(k: []float) { return k }\npub fn main() { wok(f(7))\n wok(g([1, 2])) }",
     "ditulis `7.0`"), // SENGAJA: KEPUTUSAN-1
    // Fase SUBSTR: eksponen negatif yang baru diketahui saat jalan; `int ** int` bertipe `int`
    // di LLVM, dua mesin lain menjawab `0.5`.
    ("pangkat bulat dengan eksponen negatif dari variabel",
     "package main\npub fn main() { let n = -1\n wok(2 ** n) }",
     "`2 ** -1`: pangkat negatif menjawab pecahan"), // SENGAJA: `int ** int` bertipe `int`, jalan keluarnya `(x as float) ** n`
    // Fase SAPU-29: acuan menjawab `nil`; LLVM dulu menjawab `0`, sekarang menolak saat jalan.
    // Fase UMUM: struct di dalam nilai bertag dibuka sebagai struct LAIN — gagal saat jalan,
    // menyebut kedua tipenya (acuan mengganti tipe variabelnya).
    ("nilai bertag: struct dibuka sebagai struct lain",
     "package main\nstruct P { pub x: int }\nstruct Q { pub y: int }\npub fn main() { var y = nil\n y = P { x: 7 }\n let q: Q = y\n wok(q.y) }",
     "nilai bertipe `struct:P` tidak bisa mengisi tempat yang bertipe `struct:Q`"), // SENGAJA: tempat bertipe tetap, isi bertag yang lain gagal keras menyebut tipe aslinya
    // Fase ISI: kotak bertag mencatat isi array/dict-nya. Dulu dua program ini mencetak sampah
    // tanpa pesan (pemeriksaan tagnya cuma tahu "ini array").
    ("nilai bertag: array<int> dibuka sebagai []string", "package main\npub fn main() {\n    var x = nil\n    x = [1, 2, 3]\n    let a: []string = x\n    wok(len(a))\n    wok(a[0])\n}\n",
     "nilai bertipe `array<int>` tidak bisa mengisi tempat yang bertipe `array<string>`"), // SENGAJA: tempat bertipe tetap, isi bertag yang lain gagal keras menyebut tipe aslinya
    ("nilai bertag: isi dict campur dibuka sebagai []float", "package main\npub fn main() {\n    var d = {\"a\": 1, \"b\": \"teks\"}\n    d[\"c\"] = [1, 2, 3]\n    let a: []float = d[\"c\"]\n    wok(a)\n    let k = \"c\"\n    let b: [][]int = d[k]\n    wok(len(b))\n    wok(b)\n}\n",
     "nilai bertipe `array<int>` tidak bisa mengisi tempat yang bertipe `array<float>`"), // SENGAJA: tempat bertipe tetap, isi bertag yang lain gagal keras menyebut tipe aslinya
    // Fase BUNGKUS: nilai bertag yang tagnya tidak cocok dengan tipe variabelnya gagal saat
    // jalan menyebut tipe aslinya — acuan mengganti tipe variabelnya, backend statis tidak.
    ("nilai bertag ke parameter beranotasi tipe lain", "package main\nstruct Kotak { pub isi: array }\nfn f(n: int) { wok(n) }\npub fn main() { let t = Kotak { isi: [\"a\"] }\n f(t.isi[0]) }",
     "nilai bertipe `string` tidak bisa mengisi tempat yang bertipe `int`"), // SENGAJA: tempat bertipe tetap, isi bertag yang lain gagal keras menyebut tipe aslinya
    // Fase LEBAR-LLVM: `+`/`-`/`*`, negasi, `arr::sum` dan `math::abs` dulu MEMBUNGKUS di
    // lebar tipenya; sekarang gagal saat jalan sambil menyebut hasil yang sebenarnya.
    ("int 64 bit: penjumlahan yang meluap dilaporkan", "package main\npub fn main() { var x = 9223372036854775807\n wok(x + 1) }",
     "= 9223372036854775808 tidak muat di bilangan bulat 64 bit bertanda"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    ("int 64 bit: perkalian dan negasi yang meluap dilaporkan", "package main\npub fn main() { var x = 4000000000\n var m = -9223372036854775807 - 1\n if x > 0 { wok(-m) }\n wok(x * x) }",
     "tidak muat di bilangan bulat 64 bit bertanda"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    ("uint: pengurangan di bawah nol dilaporkan", "package main\npub fn main() { var x: uint = 5\n wok(x - 6) }",
     "= -1 tidak muat di bilangan bulat 64 bit tak bertanda"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    ("arr::sum dan math::abs yang meluap dilaporkan", "package main\npub fn main() { let a = [9223372036854775807, 1]\n wok(arr::sum(a)) }",
     "tidak muat di bilangan bulat 64 bit bertanda"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    // Fase BAGI-LLVM: dulu membungkus diam-diam (`math::lcm` menjawab angka karangan).
    ("math::lcm dan gcd di luar 64 bit dilaporkan", "package main\npub fn main() { var a = 3037000500\n var b = 3037000501\n wok(math::lcm(a, b)) }",
     "hasil `math::lcm(3037000500, 3037000501)` = 9223372040037250500 tidak muat di bilangan bulat 64 bit bertanda"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    // Fase 6 (i64): satu bentuk kalimat untuk semua luapan 64 bit — `-x` dan `math::abs` disebut seperti ditulis.
    ("int 64 bit: negasi MIN menyebut tulisannya", "package main\npub fn main() { var m = -9223372036854775807 - 1\n wok(-m) }",
     "hasil `-(-9223372036854775808)` = 9223372036854775808 tidak muat di bilangan bulat 64 bit bertanda"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    ("int 64 bit: math::abs MIN menyebut tulisannya", "package main\npub fn main() { var m = -9223372036854775807 - 1\n wok(math::abs(m)) }",
     "hasil `math::abs(-9223372036854775808)` = 9223372036854775808 tidak muat di bilangan bulat 64 bit bertanda"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    ("int 64 bit: pangkat dan faktorial sekalimat dengan luapan lain", "package main\npub fn main() { var n = 63\n wok(math::factorial(20))\n if n > 70 { wok(math::factorial(21)) }\n wok(2 ** n) }",
     "hasil `2 ** 63` = 9223372036854775808 tidak muat di bilangan bulat 64 bit bertanda"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    ("int 64 bit: faktorial sekalimat dengan luapan lain", "package main\npub fn main() { var n = 21\n wok(math::factorial(n)) }",
     "hasil `math::factorial(21)` = 51090942171709440000 tidak muat di bilangan bulat 64 bit bertanda"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    // Fase BAGI-LLVM: `sdiv` atas MIN dan -1 tak terdefinisi; dulu menjawab `1`.
    // Fase GESER-LLVM (#831): dulu `1 << 63` menjawab negatif dan `3 << 62` membuang bitnya diam-diam.
    ("int 64 bit: geseran yang membuang bit dilaporkan", "package main\npub fn main() { var k = 62\n wok(1 << k)\n wok(3 << k) }",
     "hasil `3 << 62` = 13835058055282163712 tidak muat di bilangan bulat 64 bit bertanda"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    ("int 64 bit: MIN / -1 dilaporkan", "package main\npub fn main() { var m = -9223372036854775807 - 1\n var n = -1\n wok(m / n) }",
     "= 9223372036854775808 tidak muat di bilangan bulat 64 bit bertanda"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    // Fase 6a (i64): bulat yang MENGALIR ke tempat bertipe bulat lain dulu dipotong atau dibaca ulang tandanya diam-diam
    // (`-1` di `uint` jadi 18446744073709551615, `300` di `u8` jadi 44); dua mesin lain menyimpannya utuh.
    ("bulat negatif ke let beranotasi uint", "package main\npub fn main() { let b = -1\n wok(\"sebelum\")\n let x: uint = b\n wok(x) }",
     "nilai -1 tidak muat di `"), // SENGAJA: nilai disimpan selebar anotasinya, yang tak muat dilaporkan
    ("bulat ke parameter u8", "package main\nfn f(x: u8) -> u8 { x }\npub fn main() { let n = 300\n wok(f(n)) }",
     "nilai 300 tidak muat di `u8`"), // SENGAJA: nilai disimpan selebar anotasinya, yang tak muat dilaporkan
    ("bulat negatif ke kembalian uint", "package main\nfn f(n: int) -> uint { n }\npub fn main() { wok(f(-1)) }",
     "nilai -1 tidak muat di `"), // SENGAJA: nilai disimpan selebar anotasinya, yang tak muat dilaporkan
    ("uint raksasa ke parameter int", "package main\nfn f(x: int) -> int { x }\npub fn main() { let a: uint = 18446744073709551615\n wok(f(a)) }",
     "nilai 18446744073709551615 tidak muat di `"), // SENGAJA: nilai disimpan selebar anotasinya, yang tak muat dilaporkan
    ("bulat ke field dan elemen i32", "package main\nstruct S { pub v: i32 }\npub fn main() { let n = 3000000000\n wok(S { v: n }.v) }",
     "nilai 3000000000 tidak muat di `i32`"), // SENGAJA: nilai disimpan selebar anotasinya, yang tak muat dilaporkan
    // Fase PACU-3: dulu dipotong diam-diam (`-1`, `44`); literalnya sekarang ditolak.
    ("literal di atas 64 bit", "package main\npub fn main() { let m = 170141183460469231731687303715884105727\n wok(m - 1) }",
     "tidak muat di bilangan bulat 64 bit bertanda backend LLVM"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    ("literal tidak muat di anotasinya", "package main\npub fn main() { let x: u8 = 300\n wok(x) }",
     "tidak muat di `u8`"), // SENGAJA: nilai disimpan selebar anotasinya, yang tak muat dilaporkan
    // "var struct/Option/enum tanpa nilai awal" dulu di sini: diterima LLVM sejak #1153/#1309 (`PARITAS_LLVM`).
    // "extern C: fungsi sebagai argumen" (sampai Fase FUNGSI-JEMBATAN) dan
    // "urutan pada array" (sampai Fase UMUM) dulu di sini.

    // "variabel berganti tipe" DULU di sini, dan ia satu-satunya entri di tabel
    // ini yang tidak selalu menolak: `var x = 1; x = 2.5` dikompilasi dan …


    // "goroutine spawn" dulu di sini; sejak Fase KORUTIN `spawn` jalan sebagai korutin.

    // Kesetaraan enum DULU di sini, dengan alasan yang benar: payload berbagi
    // tempat antar variant, jadi membandingkan blobnya langsung menjawab SALAH.

    // Literal dict diturunkan jadi panggilan `dict::from_pairs`, jadi pesannya
    // harus mengakui `dict::` sebagai namespace stdlib yang nyata — bukan …

    // Indeks tuple non-konstan: bukan kemalasan, tapi konsekuensi tipe.

    // Dict bernilai campur tipe DULU di sini, dengan alasan yang benar: satu
    // buffer pasangan `{ %JrgStr, V }` cuma punya satu `V`, jadi nilai campur …

    // K5 (2026-11-18): spread dan argumen bernama ke nilai fungsi dari `var`/parameter pindah ke `PARITAS_LLVM`.


    // Fase SINKRON-LLVM: `Atomic` di backend ini 64 bit, dan luapannya ditolak saat jalan.
    ("atomic::add melewati 64 bit", "package main\npub fn main() { let a = Atomic::new(9223372036854775807)\n wok(atomic::add(a, 1)) }",
     "atomic::add: hasil `9223372036854775807 + 1` = 9223372036854775808 tidak muat di bilangan bulat 64 bit"), // SENGAJA: `int` 64 bit berperiksa (arahan int bawaan), luapan dilaporkan bukan dilebarkan
    // #1407 (Agus 2026-12-11): sisa P3-muat — `store` lajur `u64` ke larik `int` dan `load`/`store` atas larik bertag.
    ("store u64 ke larik int", "package main\npub fn main() {\n var ns = [1, 2, 3]\n ns = u64x2(1, 2).store(ns, 0)\n wok(ns)\n}",
     "`u64x2.store` ke larik `int` belum didukung backend LLVM"),
    ("load atas larik bertag", "package main\npub fn main() {\n let xs = [1, \"a\", 2.0, 3.0]\n wok(f64x2::load(xs, 2))\n}",
     "`f64x2::load` atas larik bertag (elemen campur) belum didukung backend LLVM"),
];

// ─── Tabel 3: harus DITOLAK interpreter DAN LLVM
// ───────────────────────────

/// `(nama, program, kata-kunci-interpreter, kata-kunci-llvm)`
const DITOLAK_INTERP_DAN_LLVM: &[(&str, &str, &str, &str)] = &[
    // #1368: `task::cancel`/`task::id` ditolak semua mesin dengan satu kalimat — LLVM dulu "belum mengimplementasikannya".
    ("task::cancel dengan kalimat bersama", "package main\npub fn main() {\n let t = Task::spawn(|| 1)\n task::cancel(t)\n}\n",
     "tidak pernah benar-benar membatalkan", "tidak pernah benar-benar membatalkan"),
    ("task::id dengan kalimat bersama", "package main\npub fn main() {\n let t = Task::spawn(|| 1)\n wok(task::id(t))\n}\n",
     "tidak menyimpan nomor yang berarti", "tidak menyimpan nomor yang berarti"),
    // AGI-20261202-01: `spawn |x|` atas nama yang belum ada (interpreter dulu menjalankannya dengan `nil`).
    ("spawn menangkap nama yang belum ada", "package main\npub fn main() {\n    spawn |hantu| { wok(hantu) }\n}\n",
     "`hantu` belum ada di sini", "`hantu` belum ada di sini"),
    // AGI-20261201-21: pemeriksa mutabilitas menelusuri `select ... default`, kapasitas `make_chan`, default field.
    ("let ditugasi di select default", "package main\npub fn main() {\n    let x = 1\n    let ch = make_chan(int)\n    select {\n        case _ := <-ch: {}\n        default: { x = 2 }\n    }\n    wok(x)\n}\n",
     "tidak bisa ditugasi ulang", "tidak bisa ditugasi ulang"),
    ("let ditugasi di kapasitas make_chan", "package main\npub fn main() {\n    let x = 1\n    let _ = make_chan(int, { x = 2; 1 })\n    wok(x)\n}\n",
     "tidak bisa ditugasi ulang", "tidak bisa ditugasi ulang"),
    ("let modul ditugasi di default field", "package main\nlet Y = 1\nstruct S { pub a: int = { Y = 2; 3 } }\npub fn main() {\n    wok(S {}, Y)\n}\n",
     "tidak bisa ditugasi ulang", "tidak bisa ditugasi ulang"),
    // Dulu di `BELUM_DIDUKUNG_LLVM`, padahal ditolak PARSER untuk semua mesin: `make(chan T, n)` bukan JRG
    // (`Chan::new(n)`), jadi bukan celah backend (#1192).
    ("make(chan T, n) gaya Go", "package main\npub fn main() {\n    var c: chan int = make(chan int, 1)\n    wok(1)\n}",
     "`Chan::new(n)`", "`Chan::new(n)`"),
    ("kebuntuan: Future membaca pointer di tengah ptr::update yang menunggunya (AGI-20261120-17)", "fn main() {\n    let p = ptr::new(1)\n    ptr::update(p, |x| { let f = Future::new(|| ptr::get(p)); x + future::await(f) })\n    wok(\"tidak sampai\")\n}\n",
     "kebuntuan: semua goroutine sedang menunggu channel", "kebuntuan: semua goroutine sedang menunggu channel"),
    ("kebuntuan: dua kunci AB-BA (AGI-20261119-44)", "fn main() {\n    let m1 = Mutex::new()\n    let m2 = Mutex::new()\n    let siap = Chan::new(0)\n    m1.lock()\n    spawn { m2.lock(); siap <- true; m1.lock() }\n    <-siap\n    m2.lock()\n    wok(\"tidak sampai\")\n}\n",
     "kebuntuan: semua goroutine sedang menunggu channel", "kebuntuan: semua goroutine sedang menunggu channel"),
    ("kebuntuan: goroutine menunggu kunci, main menunggu channel darinya (AGI-20261119-44)", "fn main() {\n    let m = Mutex::new()\n    let ch = Chan::new(0)\n    m.lock()\n    spawn { m.lock(); ch <- 1 }\n    wok(<-ch)\n}\n",
     "kebuntuan: semua goroutine sedang menunggu channel", "kebuntuan: semua goroutine sedang menunggu channel"),
    ("kebuntuan: main selesai memegang kunci yang ditunggu goroutine (AGI-20261119-44)", "fn main() {\n    let m = Mutex::new()\n    m.lock()\n    spawn { m.lock(); wok(\"dapat\") }\n    wok(\"main selesai\")\n}\n",
     "kebuntuan: semua goroutine sedang menunggu channel", "kebuntuan: semua goroutine sedang menunggu channel"),
    ("kebuntuan: select satu case tanpa pengirim (AGI-20261119-52)", "fn main() {\n    let ch = Chan::new(0)\n    wok(\"mulai\")\n    select { case v := <-ch: { wok(\"terima\", v) } }\n}\n",
     "kebuntuan: semua goroutine sedang menunggu channel", "kebuntuan: semua goroutine sedang menunggu channel"),
    ("kebuntuan: select banyak case tanpa pengirim (AGI-20261119-52)", "fn main() {\n    let a = Chan::new(0)\n    let b = Chan::new(0)\n    wok(\"mulai\")\n    select {\n        case v := <-a: { wok(\"a\", v) }\n        case w := <-b: { wok(\"b\", w) }\n    }\n}\n",
     "kebuntuan: semua goroutine sedang menunggu channel", "kebuntuan: semua goroutine sedang menunggu channel"),
    // 2026-11-18: kebuntuan dilaporkan interpreter dan `--vm` juga (`antrean::buntu`).
    ("kebuntuan: main menerima dari channel tanpa pengirim", "package main\npub fn main() { let c = make_chan(int)\n wok(<-c) }",
     "kebuntuan: semua goroutine sedang menunggu channel", "kebuntuan: semua goroutine sedang menunggu channel"),
    ("kebuntuan: main dan goroutine saling menunggu", "package main\npub fn main() { let a = make_chan(int)\n let b = make_chan(int)\n spawn { <-a\n b <- 1 }\n <-b\n a <- 1 }",
     "kebuntuan: semua goroutine sedang menunggu channel", "kebuntuan: semua goroutine sedang menunggu channel"),
    ("kebuntuan: goroutine buntu sesudah main selesai", "package main\npub fn main() { let c = make_chan(int)\n spawn { <-c }\n wok(\"main selesai\") }",
     "kebuntuan: semua goroutine sedang menunggu channel", "kebuntuan: semua goroutine sedang menunggu channel"),
    // 2026-11-18 (surat Bayu–Agus): `var x: T` tanpa nilai nol yang dibaca sebelum diisi — acuan dulu `nil`.
    ("var struct dibaca sebelum diisi", "package main\nstruct D { x: int = 5 }\npub fn main() { var a: D\n wok(a) }",
     "`a` dibaca sebelum diisi", "tidak punya nilai nol"),
    ("var Option dibaca sebelum diisi", "package main\npub fn main() { var a: Option<int>\n wok(a) }",
     "`a` dibaca sebelum diisi", "tidak punya nilai nol"),
    ("var enum dibaca sebelum diisi, lewat closure", "package main\nenum Warna { Merah, Hijau }\npub fn main() { var a: Warna\n let f = || a\n wok(f()) }",
     "`a` dibaca sebelum diisi", "tidak punya nilai nol"),
    // Audit `Result`/`?` 2026-11-18: `?` yang mengubah keluarga kembalian yang DITULIS — acuan saat jalan (dulu
    // diam-diam `None` dari fungsi `-> Result`), LLVM saat kompilasi, satu kalimat (`pesan_sebar_keluarga`).
    ("? atas Option di fungsi -> Result", "package main\nfn f(o: Option<int>) -> Result<int, string> { let v = o?; Ok(v) }\npub fn main() { wok(f(None)) }",
     "`?` pada Option butuh fungsi ini mengembalikan `Option<..>` juga", "`?` pada Option butuh fungsi ini mengembalikan `Option<..>` juga"),
    ("? atas Result di fungsi -> Option", "package main\nfn f(r: Result<int, string>) -> Option<int> { let v = r?; Some(v) }\npub fn main() { wok(f(Err(\"x\"))) }",
     "`?` pada Result butuh fungsi ini mengembalikan `Result<..>` juga", "`?` pada Result butuh fungsi ini mengembalikan `Result<..>` juga"),
    ("? atas bukan Option/Result: satu kalimat yang menyebut tipe", "package main\nfn f() -> int { let v = 5?; v }\npub fn main() { wok(f()) }",
     "operator `?` hanya berlaku untuk Result/Option, dapat `int`", "operator `?` hanya berlaku untuk Result/Option, dapat `int`"),
    ("method prelude: jumlah argumen salah", "package main\npub fn main() { let o: Option<int> = None\n wok(o.or_else()) }",
     "method `or_else` butuh 1 argumen (f), dapat 0", "method `or_else` butuh 1 argumen (f), dapat 0"),
    // Fase ISI-SISIP: penerima `arr::insert` yang bukan larik — satu kalimat (acuan saat jalan, LLVM saat kompilasi).
    ("arr::insert atas bukan larik", "package main\npub fn main() { wok(arr::insert(5, 0, 1)) }",
     "arr::insert: argumen ke-1 harus array, dapat `int`", "arr::insert: argumen ke-1 harus array, dapat `int`"),
    // Fase SEBAR-CLOSURE: nama parameter asing di argumen bernama — acuan gagal saat jalan, LLVM saat kompilasi,
    // satu kalimat (dulu berawalan nama turunan `terap_bernama`).
    ("argumen bernama asing ke closure", "package main\npub fn main() { let f = |a, b| a + b\n wok(f(a: 1, c: 2)) }",
     "tidak ada parameter bernama `c` — yang ada: a, b", "tidak ada parameter bernama `c` — yang ada: a, b"),
    ("argumen bernama asing ke fungsi bernama", "package main\nfn f(a, b) { return a + b }\npub fn main() { wok(f(a: 1, c: 2)) }",
     "tidak ada parameter bernama `c` — yang ada: a, b", "tidak ada parameter bernama `c` — yang ada: a, b"),
    // Keputusan pemilik 2026-11-14: `let`/`const` LOKAL bernama varian telanjang milik berkas ditolak parser,
    // seperti `fn`/`const`/`var` tingkat atas — dulu `let A = E::A` lolos tanpa mengikat, `const` mengikat.
    ("let lokal bernama varian unit milik berkas", "enum E { A, B }\nlet A = E::A\nwok(\"ok\")\n",
     "`A` sudah jadi nama varian `E::A` di berkas ini, sekarang sebagai `let`", "`A` sudah jadi nama varian `E::A` di berkas ini, sekarang sebagai `let`"),
    ("const lokal bernama varian unit milik berkas", "package main\nenum W { Merah, Isi(int) }\npub fn main() { const Merah = 5; wok(Merah) }\n",
     "`Merah` sudah jadi nama varian `W::Merah` di berkas ini, sekarang sebagai `const`", "`Merah` sudah jadi nama varian `W::Merah` di berkas ini, sekarang sebagai `const`"),
    ("let dan const lokal bernama varian ber-payload, di closure dan fungsi bersarang", "package main\nenum W { Merah, Isi(int) }\nfn f() { fn g() { let Isi = 2; Isi }  g() }\npub fn main() { let h = || { const Isi = 1; Isi }\n wok(h(), f()) }\n",
     "`Isi` sudah jadi nama varian `W::Isi` di berkas ini, sekarang sebagai `let`", "`Isi` sudah jadi nama varian `W::Isi` di berkas ini, sekarang sebagai `const`"),
    ("var dan := lokal bernama varian milik berkas (keputusan 2026-11-15, satu aturan untuk semua deklarasi lokal)",
     "package main\nenum E { A, B(int) }\npub fn main() { var A = 5\n B := 7\n wok(A, B) }\n",
     "`A` sudah jadi nama varian `E::A` di berkas ini, sekarang sebagai `var`", "`B` sudah jadi nama varian `E::B` di berkas ini, sekarang sebagai `:=`"),
    // Fase KUNCI-LLVM (#821): path yang tidak ada, dipanggil maupun sebagai nilai, kalimat acuan beserta sarannya.
    ("path: salah ketik builtin disarankan", "package main\npub fn main() {\n wok(math::sqr(4.0))\n}",
     "`math::sqr` tidak ditemukan — maksudnya `math::sqrt`?", "`math::sqr` tidak ditemukan — maksudnya `math::sqrt`?"),
    ("path: salah ketik namespace sebagai nilai", "package main\npub fn main() {\n let x = mathh::PI\n wok(x)\n}",
     "`mathh::PI` tidak ditemukan — maksudnya `math::PI`?", "`mathh::PI` tidak ditemukan — maksudnya `math::PI`?"),
    ("path: nama telanjang milik program", "package main\nfn f() { 1 }\npub fn main() {\n wok(arr::f)\n}",
     "`f` memang ada, tapi bukan sebagai isi `arr`", "`f` memang ada, tapi bukan sebagai isi `arr`"),
    ("path: nama ada di namespace lain", "package main\npub fn main() {\n wok(math::upper)\n}",
     "`math::upper` tidak ditemukan — `upper` memang ada, tapi sebagai `str::upper`", "`math::upper` tidak ditemukan — `upper` memang ada, tapi sebagai `str::upper`"),
    // Fase KUNCI-LLVM (#826): field privat lewat indeks teks.
    ("field privat dibaca lewat indeks teks (llvm)",
     "package main\nstruct P { pub x: int, y: int }\npub fn main() { let p = P { x: 1, y: 2 }\n wok(p[\"y\"]) }",
     "field `y` di `P` bersifat private", "field `y` di `P` bersifat private"),
    // Fase KUNCI-LLVM: field yang tidak ada (baca dan tulis), kalimat acuan; LLVM menolaknya saat kompilasi.
    ("struct: membaca field yang tidak ada", "package main\nstruct T { x: int }\npub fn main() {\n let t = T { x: 1 }\n wok(t.y)\n}",
     "`struct T` tidak punya method atau field bernama `y` (kalau maksudnya field/key, yang ada: x) — cek lagi penulisannya ya", "`struct T` tidak punya method atau field bernama `y` (kalau maksudnya field/key, yang ada: x) — cek lagi penulisannya ya"),
    ("struct: saran dari method warisan", "package main\nstruct A { x: int }\nimpl A { fn hitung(self) -> int { self.x } }\nstruct B: A { y: int }\npub fn main() {\n let b = B { x: 1, y: 2 }\n wok(b.hitng)\n}",
     "`struct B` tidak punya method atau field bernama `hitng` (kalau maksudnya field/key, yang ada: x, y) — maksudnya `hitung`?", "`struct B` tidak punya method atau field bernama `hitng` (kalau maksudnya field/key, yang ada: x, y) — maksudnya `hitung`?"),
    ("struct: menulis field yang tidak ada", "package main\nstruct T { x: int }\npub fn main() {\n var t = T { x: 1 }\n t.z = 3\n wok(t.x)\n}",
     "struct `T` tidak punya field `z` — maksudnya `x`?", "struct `T` tidak punya field `z` — maksudnya `x`?"),
    // Fase KALIMAT: nilai tanpa padanan JSON, kalimat penyandi yang sama di tiga mesin.
    ("json::stringify atas atomic", "package main\npub fn main() {\n let a = Atomic::new(1)\n wok(json::stringify(a))\n}",
     "`atomic` tidak punya padanan di JSON, jadi ia tidak bisa disandikan", "`atomic` tidak punya padanan di JSON, jadi ia tidak bisa disandikan"),
    ("json::stringify atas mutex", "package main\npub fn main() {\n let a = Mutex::new()\n wok(json::stringify(a))\n}",
     "`mutex` tidak punya padanan di JSON, jadi ia tidak bisa disandikan", "`mutex` tidak punya padanan di JSON, jadi ia tidak bisa disandikan"),
    ("json::stringify atas channel", "package main\npub fn main() {\n let a = make_chan(int)\n wok(json::stringify(a))\n}",
     "`channel` tidak punya padanan di JSON, jadi ia tidak bisa disandikan", "`channel` tidak punya padanan di JSON, jadi ia tidak bisa disandikan"),
    ("json::stringify atas fungsi", "package main\npub fn main() {\n let a = |x| x + 1\n wok(json::stringify(a))\n}",
     "`fungsi` tidak punya padanan di JSON, jadi ia tidak bisa disandikan", "`fungsi` tidak punya padanan di JSON, jadi ia tidak bisa disandikan"),
    // Fase SEBAR: kalimat yang sama di tiga mesin.
    ("basis sebar membawa field liar ke struct",
     "package main\nstruct A { pub x: int, pub w: int }\nstruct B { pub x: int, pub y: int = 7 }\npub fn main() {\n let a = A { x: 1, w: 2 }\n wok(B { ...a })\n}", "basis `...` membawa field `w` yang tidak dideklarasikan struct `B`", "basis `...` membawa field `w` yang tidak dideklarasikan struct `B`"),
    ("varian unit telanjang milik dua enum", "package main\nenum E { A(int), K, V { a: int } }\nenum F { A(int), K, V { a: int } }\npub fn main() {\n wok(K)\n}",
     "`K` ambigu — varian bernama itu ada di E dan F", "`K` ambigu — varian bernama itu ada di E dan F"),
    // Fase WAJIB: kalimat field wajib sama di tiga mesin (`galat_index::field_wajib*`).
    ("literal struct tanpa field wajib",
     "package main\nstruct B { x: int, pub y: int }\npub fn main() { wok(1)\n let b = B { x: 1 }\n wok(b) }",
     "struct `B`: field `y` wajib diisi (tidak ada nilai default)", "struct `B`: field `y` wajib diisi (tidak ada nilai default)"),
    ("literal struct tanpa field wajib milik induk",
     "package main\nstruct A { pub x: int }\nstruct B: A { pub y: int }\npub fn main() { wok(B { y: 2 }) }",
     "struct `B`: field `x` wajib diisi (tidak ada nilai default)", "struct `B`: field `x` wajib diisi (tidak ada nilai default)"),
    ("varian ber-field tanpa salah satu field",
     "package main\nenum E { V { a: int, b: int }, W }\npub fn main() { wok(E::V { a: 1 }) }",
     "varian `E::V` butuh field `b`", "varian `E::V` butuh field `b`"),
    ("literal varian telanjang yang melewatkan field",
     "package main\nenum E { V { a: int, b: int }, K }\npub fn main() {\n wok(V { a: 1 })\n}",
     "varian `E::V` butuh field `b`", "varian `E::V` butuh field `b`"),
    // Fase SINKRON-LLVM: kalimat `Atomic`/`Mutex` sama dengan acuan; jenis argumen yang salah pindah ke
    // `GAGAL_SAAT_JALAN` di Fase ATOM-LLVM.
    ("Atomic tidak punya urutan", "package main\npub fn main() { let a = Atomic::new(1)\n wok(a < a) }",
     "tidak bisa membandingkan `atomic` dengan `atomic`", "tidak bisa membandingkan `atomic` dengan `atomic`"),
    // Fase SAPU-29: `rune`, `bool` dan teks dulu dibaca LLVM sebagai angkanya (21 dari 1090).
    ("jenis lain di tempat angka: arr::get (llvm)", "package main\npub fn main() { wok(arr::get([1, 2], 'a')) }",
     "arr::get: butuh bilangan bulat, dapat `rune`", "arr::get: butuh bilangan bulat, dapat `rune`"),
    ("jenis lain di tempat angka: math::gcd (llvm)", "package main\npub fn main() { wok(math::gcd('a', 1)) }",
     "butuh bilangan bulat, dapat `rune`", "butuh bilangan bulat, dapat `rune`"),
    ("jenis lain di tempat angka: math::lcm (llvm)", "package main\npub fn main() { wok(math::lcm(2, 'a')) }",
     "butuh bilangan bulat, dapat `rune`", "butuh bilangan bulat, dapat `rune`"),
    ("jenis lain di tempat angka: str::repeat (llvm)", "package main\npub fn main() { wok(str::repeat(\"ab\", 'a')) }",
     "butuh bilangan bulat, dapat `rune`", "butuh bilangan bulat, dapat `rune`"),
    ("jenis lain di tempat angka: future::timeout (llvm)", "package main\npub fn main() { wok(future::timeout(Future::new(|| 1), 'a')) }",
     "dapat `rune`", "dapat `rune`"),
    ("jenis lain di tempat angka: math::degrees bool (llvm)", "package main\npub fn main() { wok(math::degrees(true)) }",
     "math::degrees: butuh angka, dapat `bool`", "math::degrees: butuh angka, dapat `bool`"),
    ("jenis lain di tempat angka: math::log teks (llvm)", "package main\npub fn main() { wok(math::log(2, \"7\")) }",
     "math::log: butuh angka, dapat `string`", "math::log: butuh angka, dapat `string`"),
    ("jenis lain di tempat angka: math::is_finite teks (llvm)", "package main\npub fn main() { wok(math::is_finite(\"7\")) }",
     "math::is_finite: butuh angka, dapat `string`", "math::is_finite: butuh angka, dapat `string`"),
    // Tahap 5: keenam kasus ini dulu DITERIMA LLVM dengan jawaban karangan (`LLVM_LEBIH_PERMISIF`).
    ("pangkat bulat yang meluap (llvm)", "wok(2 ** 4294967296)\n",
     "kelewat besar buat integer", "kelewat besar buat integer"),
    ("alamat pointer negatif (llvm)", "package main\npub fn main() { wok((-1) as *const int) }",
     "angka negatif tidak punya padanan", "angka negatif tidak punya padanan"),
    ("import std/ yang tidak ada (llvm)", "package main\nimport \"std/hantu\"\npub fn main() { wok(1) }",
     "modul standar 'std/hantu' tidak ada", "modul standar 'std/hantu' tidak ada"),
    ("factorial yang meluap (llvm)", "package main\npub fn main() { wok(math::factorial(40)) }",
     "kelewat besar buat integer 128 bit", "kelewat besar buat integer 128 bit"),
    ("let atas varian unit yang tidak cocok (llvm)", "let None = Option::Some(3)\nwok(\"lolos\")\n",
     "tidak cocok dengan polanya", "tidak cocok dengan polanya"),
    ("tulis lewat key dict yang belum ada (llvm)",
     "package main\npub fn main() { var d = {\"a\": {\"b\": 1}}\n d.zz.b = 5\n wok(d) }",
     "key `zz` belum ada", "key `zz` belum ada"),
    // Fase LLVM-16: `coerce` dulu memotong pecahan dan membaca `bool` sebagai angka.
    // Indeks bool/pecahan pindah ke `GAGAL_SAAT_JALAN` (#825).
    ("pecahan sebagai jumlah ulang (llvm)", "package main\npub fn main() {\n  wok(str::repeat(\"a\", 2.5))\n}",
     "butuh bilangan bulat, dapat pecahan", "str::repeat: butuh bilangan bulat, dapat pecahan `2.5`"),
    ("math::abs atas bool (llvm)", "package main\npub fn main() {\n  wok(math::abs(true))\n}",
     "math::abs: butuh angka, dapat `bool`", "math::abs: butuh angka, dapat `bool`"),
    // Fase SERPIH: `a[0:2] = …` dulu DITERIMA LLVM dan menulis ke salinan — `a` tetap.
    (
        "sasaran: potongan ditolak (llvm)",
        "package main\npub fn main() {\n  var a = [1, 2, 3]\n  a[0:2] = [9, 9]\n  wok(a)\n}",
        "potongan (`x[a:b]`) bukan sesuatu yang bisa di-assign",
        "potongan (`x[a:b]`) bukan sesuatu yang bisa di-assign",
    ),
    (
        "pembuang dibaca (llvm)",
        "package main\npub fn main() {\n  var _ = 1\n  _ = 2\n  wok(_)\n}",
        "`_` cuma untuk membuang nilai",
        "`_` cuma untuk membuang nilai",
    ),
    // Fase TERM: dulu `exit(2.5)` keluar 0 di acuan dan dikoersi ke i32 di LLVM.
    (
        "exit: kode bukan bilangan bulat ditolak (llvm)",
        "package main\npub fn main() {\n  exit(2.5)\n}",
        "kode keluar harus bilangan bulat 0 sampai 255, dapat `float`",
        "kode keluar harus bilangan bulat 0 sampai 255, dapat `float`",
    ),
    // Fase LITERAL: literal di atas `i128::MAX` ditolak PARSER, jadi tiga mesin satu
    // kalimat — dulu acuan membungkusnya jadi angka negatif tanpa sepatah kata.
    (
        "literal integer di luar 128 bit ditolak (llvm)",
        "package main\npub fn main() {\n  wok(170141183460469231731687303715884105728)\n}",
        "di luar jangkauan integer JRG",
        "di luar jangkauan integer JRG",
    ),
    // Fase BANDING-FN: dua nilai yang bisa dipanggil tidak bisa dibandingkan.
    (
        "banding dua fungsi ditolak (llvm)",
        "package main\nfn f(x: int) -> int { return x }\npub fn main() {\n  let a: fn(int) -> int = f\n  let b: fn(int) -> int = f\n  wok(a == b)\n}",
        "tidak bisa membandingkan",
        "tidak bisa membandingkan",
    ),
    (
        "banding dua fungsi: sebabnya disebut (llvm)",
        "package main\nfn f(x: int) -> int { return x }\npub fn main() {\n  let a: fn(int) -> int = f\n  let b: fn(int) -> int = f\n  wok(a != b)\n}",
        "tidak punya identitas",
        "tidak punya identitas",
    ),
    // Fase KURUNG: sebuah callable tanpa `()`. Backend ini dulu DIAM untuk
    // bentuk pernyataan dan menolak referensi method dengan kalimatnya sendiri.
    // Sekarang satu definisi untuk tiga mesin.
    (
        "fungsi sebagai pernyataan ditolak (llvm)",
        "package main\nfn k() { wok(\"EFEK\") }\npub fn main() {\n  k\n  wok(\"akhir\")\n}",
        "berdiri sendiri sebagai satu pernyataan",
        "berdiri sendiri sebagai satu pernyataan",
    ),
    (
        "referensi method tanpa kurung ditolak (llvm)",
        "package main\nstruct P { pub a: int }\nimpl P { fn dua(self) { return self.a * 2 } }\npub fn main() {\n  let p = P { a: 5 }\n  wok(typeof(p.dua))\n}",
        "itu method milik `P`, dan di sini ditulis tanpa `()`",
        "itu method milik `P`, dan di sini ditulis tanpa `()`",
    ),
    // Fase POLA-FIELD: backend ini sudah menolaknya sejak dulu, dengan kalimat
    // MILIKNYA sendiri — dua kalimat untuk satu kesalahan, di tabel yang tidak
    // bisa melihatnya. Sekarang satu definisi untuk tiga mesin.
    (
        "pola field yang tidak ada dijawab kalimat yang sama (llvm)",
        "package main\nstruct P { pub a: int, pub b: int }\npub fn main() {\n  let p = P { a: 1, b: 2 }\n  match p { P { a, zz } => wok(a), _ => wok(\"lain\") }\n}",
        "pola `P` menyebut field `zz` yang tidak ada",
        "pola `P` menyebut field `zz` yang tidak ada",
    ),
    (
        "salah ketik satu huruf disarankan di tiga mesin (llvm)",
        "package main\nstruct P { pub a: int, pub b: int }\npub fn main() {\n  let p = P { a: 1, b: 2 }\n  match p { P { ab } => wok(1), _ => wok(\"lain\") }\n}",
        "maksudnya `a`?", "maksudnya `a`?",
    ),
    // ── Fase MUDAH-2 sampai ke mesin KETIGA (Fase SAPU) ───────────────────
    (
        "null dijawab padanannya, bukan tebakan ejaan (llvm)",
        "package main\npub fn main() { wok(null) }",
        "di JRG namanya `nil`", "di JRG namanya `nil`",
    ),
    (
        "println dijawab padanannya (llvm)",
        "package main\npub fn main() { println(\"x\") }",
        "mencetak pakai `wok", "mencetak pakai `wok",
    ),
    (
        "console dijawab padanannya (llvm)",
        "package main\npub fn main() { console.log(1) }",
        "itu JavaScript", "itu JavaScript",
    ),
    // `"%d" % 5` — kebiasaan Python.
    (
        "modulo dengan string menyebut `%`, bukan koersi (llvm)",
        "package main\npub fn main() { wok(\"%d\" % 5) }",
        "di JRG `%` cuma sisa bagi", "di JRG `%` cuma sisa bagi",
    ),
    // Nama induk warisan yang tidak ada.
    (
        "induk warisan yang namanya tidak ada",
        "package main\nstruct Hewan { pub nama: string }\n\
         struct Anjing: Hewann { pub ras: string }\n\
         pub fn main() { wok(Anjing { nama: \"Bo\", ras: \"b\" }.ras) }",
        "mewarisi `Hewann`",
        "mewarisi `Hewann`",
    ),
    (
        "path method: penerima tipe lain (llvm)",
        "package main\nstruct P { pub n: int }\nstruct Q { pub n: int }\nimpl P { pub fn tambah(self, k: int) -> int { return self.n + k } }\npub fn main() { wok(P::tambah(Q{n:9}, 4)) }",
        "method milik",
        "method milik",
    ),
    // ── `str::format`: dua hasil salah yang diam, ditutup ─────────────────
    (
        "format: {0} ditolak dua-duanya",
        "package main\npub fn main() { wok(str::format(\"{0}\", 1)) }",
        "placeholder berposisi",
        "placeholder berposisi",
    ),
    (
        "format: argumen berlebih ditolak dua-duanya",
        "package main\npub fn main() { wok(str::format(\"{}\", 1, 2)) }",
        "argumen",
        "argumen",
    ),
    (
        "format: spec tak dikenal ditolak dua-duanya",
        "package main\npub fn main() { wok(str::format(\"{:>8}\", 1)) }",
        "tidak dikenal",
        "tidak dikenal",
    ),
    (
        "format: spec di nilai bukan angka ditolak dua-duanya",
        "package main\npub fn main() { wok(str::format(\"{:.2}\", \"teks\")) }",
        "cuma untuk angka",
        "cuma untuk angka",
    ),

    // `rune` sengaja BUKAN `is_int` di backend ini, supaya aritmetika rune
    // tetap ditolak seperti di acuannya. Kalau ia dijadikan int demi
    // memudahkan cast, `'a' + 1` akan diam-diam sah — dan mencetak karakter.
    (
        "aritmetika pada rune ditolak dua-duanya",
        r#"package main
pub fn main() {
    wok('a' + 1)
}"#,
        "tidak bisa `+`",
        "tidak berlaku untuk tipe `rune`",
    ),
    (
        "baca field private dari luar",
        r#"package main
struct Rahasia { nilai: int = 7 }
pub fn main() {
    var r: Rahasia = Rahasia {}
    wok(r.nilai)
}"#,
        "private",
        "private",
    ),
    // Kesetaraan agregat ditambahkan di fase ini; URUTAN sengaja TIDAK.
    (
        "tulis field private dari luar",
        r#"package main
struct Rahasia { nilai: int = 1 }
pub fn main() {
    var r: Rahasia = Rahasia {}
    r.nilai = 9
    wok(1)
}"#,
        "private",
        "private",
    ),
    // `[...5]` dulu dijawab LLVM dengan "`arr::concat` butuh array, diberi `i64`": nama turunan
    // yang tidak ditulis pemakai, dan nama tipe internal.
    (
        "sebar bukan array",
        "package main\npub fn main() { wok([...5]) }",
        "cuma bisa menyebar array — dapat `int`",
        "cuma bisa menyebar array — dapat `int`",
    ),
    // ── Nama yang bukan nilai, dan konstruktor (Fase KONSTRUKTOR) ─────────
    // `E` dan `PI` telanjang dulu konstanta matematika di backend ini saja, jadi
    // `enum E` yang dipakai sebagai nilai mencetak 2.718281828459045.
    (
        "nama enum sebagai nilai dijelaskan, bukan bilangan Euler (llvm)",
        "package main\nenum E { A(int), C }\npub fn main() { wok(E) }",
        "`E` itu nama enum (tipe)", "`E` itu nama enum (tipe)",
    ),
    (
        "PI telanjang ditolak seperti acuannya (llvm)",
        "package main\npub fn main() { wok(PI) }",
        "`PI` belum dikenal", "`PI` tidak ditemukan",
    ),
    (
        "nama struct sebagai nilai dijelaskan (llvm)",
        "package main\nstruct P { pub x: int }\npub fn main() { wok(P) }",
        "`P` itu nama struct (tipe)", "`P` itu nama struct (tipe)",
    ),
    (
        "varian ber-field sebagai nilai dijelaskan, bukan nil (llvm)",
        "package main\nenum E { V { x: int } }\npub fn main() { wok(E::V) }",
        "`E::V` itu varian ber-field", "`E::V` itu varian ber-field",
    ),
    (
        "aritas konstruktor satu kalimat (llvm)",
        "package main\nenum E { A(int), C }\npub fn main() { wok(E::A(1, 2)) }",
        "konstruktor `E::A` butuh 1 argumen, dapat 2", "konstruktor `E::A` butuh 1 argumen, dapat 2",
    ),
    // Fase JAWA-LLVM: LLVM dulu menerima kedua awalan untuk semua nama `jawa::`/`jawir::`.
    (
        "jawa::free bukan nama acuan (llvm)",
        "package main\npub fn main() { let p = jawa::alloc(1)\n jawa::free(p) }",
        "`jawa::free` tidak ditemukan", "`jawa::free` tidak ditemukan",
    ),
    (
        "task::await bukan nama acuan (llvm)",
        "package main\npub fn main() { let t = Task::spawn(|| 5)\n wok(task::await(t)) }",
        "`task::await` tidak ditemukan", "`task::await` tidak ditemukan",
    ),
    (
        "future::join bukan nama acuan (llvm)",
        "package main\npub fn main() { let f = Future::new(|| 5)\n wok(future::join(f)) }",
        "`future::join` tidak ditemukan", "`future::join` tidak ditemukan",
    ),
    (
        "jawir::alloc bukan nama acuan (llvm)",
        "package main\npub fn main() { let p = jawir::alloc(1) }",
        "`jawir::alloc` tidak ditemukan", "`jawir::alloc` tidak ditemukan",
    ),
    // Fase EJAAN-LLVM: dulu "`len` butuh 1 argumen", "konversi tipe butuh 1 argumen".
    (
        "builtin kelebihan argumen satu kalimat (llvm)",
        "package main\npub fn main() { wok(int(1, 9)) }",
        "`int` kebanyakan argumen: paling banyak 1, diberi 2",
        "`int` kebanyakan argumen: paling banyak 1, diberi 2",
    ),
    // `wok(str::upper())` pindah ke `GAGAL_SAAT_JALAN` (AGI-20261203-14): argumen yang kurang gagal SAAT JALAN.
];

// ─── Tabel 4: divergensi yang DIKETAHUI dan tidak bisa ditutup
// ─────────────

// Program yang jalan di DUA mesin dengan jawaban berbeda, ditemukan lewat
// sapuan. Yang salah LLVM-nya (acuan sumber kebenaran); ditutup di fase LLVM.
const DIVERGENSI_LLVM: &[(&str, &str, &str, &str)] = &[
    // (Ditutup: `int` 64 bit membungkus, #346, Fase LEBAR-LLVM; literal bulat di tempat pecahan, Fase KEPUTUSAN-1.)
    // Lama, diukur 2026-12-13: acuan tidak tahu jenis elemen larik kosong (nolnya bulat), LLVM menjawab dari tipe
    // larik. Jalan keluarnya di `antrean-fase.md` "Jumlah larik pecahan kosong".
    ("jumlah larik pecahan kosong: acuan 0, LLVM 0.0",
     "pub fn main() {\n let e: []float = []\n let g: []f32 = []\n let q: []f128 = []\n wok(arr::sum(e), arr::product(e), arr::sum(g), arr::sum(q))\n}",
     "0 1 0 0", "0.0 1.0 0.0 0.0"),
];

/// Ditolak acuan, DITERIMA LLVM dengan jawaban salah — cerminan `VM_LEBIH_PERMISIF`,
/// dari sapuan `DITOLAK_DUA_BACKEND` lewat LLVM. Kolom: nama, program, kunci pesan
/// acuan, keluaran LLVM.
const LLVM_LEBIH_PERMISIF: &[(&str, &str, &str, &str)] = &[
    // Kosong sejak tahap 5. Tabelnya dipertahankan untuk kasus berikutnya.
];

#[test]
fn llvm_lebih_permisif_masih_tercatat_akurat() {
    if lewati_tanpa_clang("llvm_lebih_permisif_masih_tercatat_akurat") { return; }
    let mut kabar = Vec::new();
    for (nama, src, kunci_acuan, keluaran_llvm) in LLVM_LEBIH_PERMISIF {
        let i = jalankan_interp(src);
        let l = jalankan_llvm(src);
        if i.sukses {
            kabar.push(format!("[{}] interpreter sekarang MENERIMA — premisnya hilang.", nama));
        } else if !i.galat.contains(kunci_acuan) {
            kabar.push(format!("[{}] interpreter menolak, tapi bukan karena `{}`:\n  {}",
                nama, kunci_acuan, i.galat.lines().next().unwrap_or("")));
        }
        if !l.sukses {
            kabar.push(format!("[{}] KABAR BAIK: LLVM sekarang menolak. Pindahkan kasusnya \
                ke `DITOLAK_INTERP_DAN_LLVM`.", nama));
        } else if l.keluaran != *keluaran_llvm {
            kabar.push(format!("[{}] LLVM sekarang menjawab {:?}, bukan {:?} — ukur ulang.",
                nama, l.keluaran, keluaran_llvm));
        }
    }
    assert!(kabar.is_empty(), "daftar `LLVM_LEBIH_PERMISIF` sudah tidak akurat:\n\n{}", kabar.join("\n\n"));
}

// ─── Tabel 5: pesan gagal SAAT JALAN harus sama ───────────────────────────

include!("bersama/gagal_saat_jalan.rs");

// ─── Tabel 6: berkas konformans yang LULUS lewat LLVM ─────────────────────

const KONFORMANS_LLVM: &[&str] = &[
    "closures",
    // Dua yang terakhir masuk, dan keduanya butuh NILAI BERTAG — satu-satunya
    // hal yang benar-benar menghalangi sesudah delapan celah lain ditutup.
    "collections",
    "control_flow",
    "functions",
    "indexing",
    "memori_manual",
    "pattern_matching",
    "semantik_cow",
    "semantik_nilai",
    "strings",
    "values_and_operators",
];

// ─── Tes ───────────────────────────────────────────────────────────────────

/// Pesan lewat kalau `clang` tidak ada — dicetak, tidak disembunyikan.
fn lewati_tanpa_clang(nama: &str) -> bool {
    if ada_clang() { return false; }
    eprintln!(
        "LEWAT: {} — `clang` tidak ada di PATH, jadi backend LLVM tidak bisa \
         menghasilkan native code. Set JRGC_CLANG kalau namanya lain.",
        nama
    );
    true
}

/// Divergensi yang diketahui harus MASIH ada.
#[test]
fn divergensi_llvm_yang_diketahui_masih_ada() {
    if lewati_tanpa_clang("divergensi_llvm_yang_diketahui_masih_ada") { return; }

    let mut kabar = Vec::new();
    for (nama, src, keluaran_acuan, keluaran_llvm) in DIVERGENSI_LLVM {
        let i = jalankan_interp(src);
        let l = jalankan_llvm(src);
        if !i.sukses || !l.sukses {
            kabar.push(format!(
                "[{}] salah satu backend sekarang GAGAL, bukan sekadar berbeda — \
                 kasusnya berubah sifat, periksa lagi.",
                nama
            ));
            continue;
        }
        if i.keluaran != *keluaran_acuan {
            kabar.push(format!(
                "[{}] interpreter sekarang menjawab {:?}, bukan {:?} — semantik \
                 acuannya berubah, jadi catatan di tabel ini sudah usang.",
                nama, i.keluaran, keluaran_acuan
            ));
        }
        if l.keluaran == i.keluaran {
            kabar.push(format!(
                "[{}] KABAR BAIK: dua-duanya menjawab {:?} sekarang. Pindahkan \
                 kasusnya ke `PARITAS_LLVM` dan hapus dari sini.",
                nama, i.keluaran
            ));
        } else if l.keluaran != *keluaran_llvm {
            kabar.push(format!(
                "[{}] LLVM sekarang menjawab {:?}, bukan {:?} — masih berbeda, \
                 tapi berbeda dengan cara lain. Ukur ulang sebelum mempercayai \
                 catatannya.",
                nama, l.keluaran, keluaran_llvm
            ));
        }
    }
    assert!(kabar.is_empty(), "daftar `DIVERGENSI_LLVM` sudah tidak akurat:\n\n{}", kabar.join("\n\n"));

}

/// Kasus yang barisnya SENGAJA tidak diterjemahkan biner LLVM walau `TABEL` punya polanya, dengan alasannya.
/// Kosong; disimpan supaya kekecualian berikutnya punya tempat yang jelas.
const KECUALI_TERBUANG: &[(&str, &str)] = &[];

/// Tabel terjemah biner selalu tersaring; biner yang menautkan pustaka jembatan (keputusan penaut,
/// `llvm::jembatan_ditautkan`, dibaca sesudah seluruh codegen: panggilan di fungsi terakhir ikut) memakai `jrgc` di sana.
#[test]
fn tabel_terjemah_menurut_pustaka_jembatan() {
    if lewati_tanpa_clang("tabel_terjemah_menurut_pustaka_jembatan") { return; }
    let utuh = jrgc::terjemah::blob_tersaring(|_| true).len() + 1;
    let dir = dir_uji("tabel_jembatan");
    let ukur = |nama: &str, src: &str| -> (usize, bool, bool) {
        let f = dir.join(format!("{}.jrg", nama));
        std::fs::write(&f, src).unwrap();
        let bin = dir.join(nama);
        let o = Command::new(jrgc()).arg(&f).args(["--emit-llvm", "--no-run", "-o"]).arg(&bin).env("JRG_SOPAN", "1")
            .output().expect("jalankan jrgc");
        assert!(o.status.success(), "{}: {}", nama, String::from_utf8_lossy(&o.stderr));
        let ll = std::fs::read_to_string(bin.with_extension("ll")).expect("baca IR");
        let n = ll.split("@jrg_terjemah_teks = private constant [").nth(1).and_then(|r| r.split(' ').next())
            .and_then(|t| t.parse().ok()).expect("tabel terjemah di IR");
        let tertaut = Command::new("ldd").arg(&bin).output().map(|o| String::from_utf8_lossy(&o.stdout).contains("libjrgjembatan"))
            .unwrap_or(false);
        (n, ll.contains("@jrg_jembatan(") || ll.contains("@jrg_jembatan_titipan("), tertaut && ll.contains("@jrg_terjemah_lain = global"))
    };
    // Pintu titipan (`::typeof`/`::tampil`) men-`declare` jembatan, tapi pustakanya tidak ditautkan.
    let konformans = std::fs::read_to_string("tests/conformance/collections.jrg").unwrap();
    let (n, declare, tertaut) = ukur("titipan", &konformans);
    assert!(declare && !tertaut && n < utuh / 4, "titipan: tabel {} dari {}, declare {}, tertaut {}", n, utuh, declare, tertaut);
    let akhir = "package main\npub fn main() { wok(ringkas(\"x\")) }\nfn ringkas(s: string) -> string { dok::escape_html(s) }\n";
    let (n, _, tertaut) = ukur("pustaka", akhir);
    assert!(tertaut && n < utuh / 4, "pustaka: tabel {} dari {}, tertaut + penerjemah {}", n, utuh, tertaut);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Biner berpustaka jembatan menerjemahkan lewat `jrgc` di jembatan (`jrg_terjemah_lain`), yang lain lewat tabel
/// tersaringnya: kalimat RUNTIME dan kalimat JEMBATAN di mode `en` sama dengan acuan di keduanya.
#[test]
fn terjemah_lewat_jembatan_sama_dengan_acuan() {
    if lewati_tanpa_clang("terjemah_lewat_jembatan_sama_dengan_acuan") { return; }
    let dir = dir_uji("terjemah_jembatan");
    let kasus = [
        ("pustaka_runtime", "pub fn main() {\n    wok(dok::escape_html(\"<\"))\n    let a = [1]\n    wok(a[5])\n}\n", true),
        ("pustaka_jembatan", "pub fn main() -> Result<int, string> {\n    wok(dok::escape_html(\"<\"))\n    let v = toml::parse(\"a = \")?\n    Ok(0)\n}\n", true),
        ("tanpa_jembatan", "pub fn main() {\n    let a = [1]\n    wok(a[5])\n}\n", false),
    ];
    let mut beda = Vec::new();
    for (nama, src, pustaka) in kasus {
        let f = dir.join(format!("{}.jrg", nama));
        std::fs::write(&f, src).unwrap();
        let bin = dir.join(nama);
        let o = Command::new(jrgc()).arg(&f).args(["--emit-llvm", "--no-run", "-o"]).arg(&bin).env("JRG_SOPAN", "1")
            .output().expect("jalankan jrgc");
        assert!(o.status.success(), "{}: {}", nama, String::from_utf8_lossy(&o.stderr));
        let ll = std::fs::read_to_string(bin.with_extension("ll")).unwrap();
        assert_eq!(ll.contains("@jrg_terjemah_lain = global"), pustaka, "{}: penerjemah jembatan", nama);
        let galat = |c: &mut Command| {
            let o = c.env("JRG_BAHASA", "en").env("JRG_SOPAN", "1").output().unwrap();
            String::from_utf8_lossy(&o.stderr).lines().find(|l| l.starts_with("error:")).unwrap_or("").to_string()
        };
        let llvm = galat(&mut Command::new(&bin));
        let acuan = galat(Command::new(jrgc()).arg(&f));
        if llvm != acuan || acuan.is_empty() || jrgc::terjemah::terjemah_ke_en(&acuan) != acuan { beda.push(format!("{}:\n  llvm  {}\n  acuan {}", nama, llvm, acuan)); }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(beda.is_empty(), "{}", beda.join("\n"));
}

/// Jembatan yang sidik penerjemahnya lain DITOLAK: penaut gagal, dan `.so` yang ditukar sesudah penautan ditolak
/// pemuat sebelum `main` (rujukannya relokasi data) — tak pernah jalan dengan tabel tersaring dan baris Indonesia.
#[test]
fn jembatan_beda_sidik_ditolak_penaut_dan_pemuat() {
    if lewati_tanpa_clang("jembatan_beda_sidik_ditolak_penaut_dan_pemuat") { return; }
    let dir = dir_uji("sidik_jembatan");
    let so_asli = jrgc::llvm::ensure_jembatan(false).expect("jembatan");
    let so = dir.join("libjrgjembatan.so");
    std::fs::copy(&so_asli, &so).unwrap();
    let pembungkus = dir.join("clang_tukar.sh");
    std::fs::write(&pembungkus, format!("#!/bin/sh\na=\"\"\nfor x in \"$@\"; do case \"$x\" in *libjrgjembatan.so) x=\"{d}/libjrgjembatan.so\";; \
        -Wl,-rpath,*) x=\"-Wl,-rpath,{d}\";; esac; a=\"$a '$x'\"; done\neval exec clang $a\n", d = dir.display())).unwrap();
    Command::new("chmod").arg("+x").arg(&pembungkus).status().unwrap();
    let f = dir.join("p.jrg");
    std::fs::write(&f, "pub fn main() {\n    wok(dok::escape_html(\"<\"))\n}\n").unwrap();
    let bangun = |keluar: &str| Command::new(jrgc()).arg(&f).args(["--emit-llvm", "--no-run", "-o"]).arg(dir.join(keluar))
        .env("JRGC_CLANG", &pembungkus).env("JRG_SOPAN", "1").output().unwrap();
    assert!(bangun("p").status.success(), "tautan ke salinan jembatan yang sama harus jalan");
    let stub = dir.join("stub.c");
    std::fs::write(&stub, "int jrg_jembatan_panggil(void){return 0;}\nconst char *jrg_jembatan_terjemah_0000000000000000(void){return 0;}\n").unwrap();
    assert!(Command::new("clang").args(["-shared", "-fPIC"]).arg(&stub).arg("-o").arg(&so).status().unwrap().success());
    let jalan = Command::new(dir.join("p")).output().unwrap();
    let e = String::from_utf8_lossy(&jalan.stderr);
    assert!(!jalan.status.success() && e.contains("jrg_jembatan_terjemah_") && jalan.stdout.is_empty(), "pemuat: {}", e);
    let o = bangun("p2");
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(!o.status.success() && e.contains("jrg_jembatan_terjemah_"), "penaut: {}", e);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Pesan `assert` milik program dalam mode Inggris: awalannya diterjemahkan, teks pemakainya utuh, di tiga mesin.
#[test]
fn pesan_assert_milik_program_utuh_di_mode_inggris() {
    if lewati_tanpa_clang("pesan_assert_milik_program_utuh_di_mode_inggris") { return; }
    let src = "package main\npub fn main() { wok(\"mulai\")\n assert(1 == 2, \"pesanku sendiri, tidak bisa diterjemahkan\") }";
    let harap = "assert failed — pesanku sendiri, tidak bisa diterjemahkan";
    let dir = dir_uji("assert_en");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).expect("tulis sumber");
    let mut gagal = Vec::new();
    for mesin in [None, Some("--vm")] {
        let o = Command::new(jrgc()).arg(&file).args(mesin).env("JRG_SOPAN", "1").env("JRG_BAHASA", "en")
            .output().expect("jalankan jrgc");
        let e = String::from_utf8_lossy(&o.stderr);
        if o.status.success() || !e.contains(harap) { gagal.push(format!("{}: {}", mesin.unwrap_or("interpreter"), e)); }
    }
    let _ = std::fs::remove_dir_all(&dir);
    let (_, en) = jalankan_llvm_dua_bahasa(src);
    if !en.contains(harap) { gagal.push(format!("llvm: {}", en)); }
    assert!(gagal.is_empty(), "diharap `{}`:\n{}", harap, gagal.join("\n"));
}

/// Program yang gagal SAAT JALAN: keluaran sebelum gagal sama, dan pesan
/// gagalnya menyebut hal yang sama.
#[test]
fn pesan_gagal_saat_jalan_sama() {
    if lewati_tanpa_clang("pesan_gagal_saat_jalan_sama") { return; }

    let mut gagal = Vec::new();
    let mut berlokasi = 0;
    let mut tanpa: Vec<&str> = Vec::new();
    let (mut baris_en, mut indo, mut terbuang, mut kecuali_terlihat) = (0, Vec::new(), Vec::new(), Vec::new());
    for (nama, src, keluaran, memuat) in GAGAL_SAAT_JALAN {
        let i = jalankan_interp(src);
        let (l, en) = jalankan_llvm_dua_bahasa(src);
        // Biner yang sama dalam bahasa Inggris: lokasinya tetap, kalimatnya tidak lagi Indonesia.
        let lokasi_baris = |g: &str| g.lines().find(|b| b.trim_start().starts_with("--> ")).map(str::to_string);
        if lokasi_baris(&en) != lokasi_baris(&l.galat) {
            gagal.push(format!("[{}] lokasi LLVM berbahasa Inggris {:?}, Indonesia {:?}", nama, lokasi_baris(&en), lokasi_baris(&l.galat)));
        }
        for b in en.lines().filter(|b| b.starts_with("error") || b.trim_start().starts_with("= ")) {
            baris_en += 1;
            if masih_indonesia(b) { indo.push(format!("{}: {}", nama, b)); }
            // Tabel penuh `jrgc` masih bisa menerjemahkan baris ini: penyaring `llvm::terjemah` membuang polanya.
            let penuh = jrgc::terjemah::terjemah_ke_en(b);
            if penuh != b && !KECUALI_TERBUANG.iter().any(|k| k.0 == *nama) {
                terbuang.push(format!("{}:\n    biner: {}\n    tabel penuh: {}", nama, b, penuh));
            }
            if penuh != b { kecuali_terlihat.push(*nama); }
        }

        for (label, h) in [("interpreter", &i), ("llvm", &l)] {
            if h.sukses {
                gagal.push(format!("[{}] {} TIDAK gagal — kasusnya sudah usang?", nama, label));
                continue;
            }
            if h.keluaran != *keluaran {
                gagal.push(format!(
                    "[{}] {} mencetak {:?} sebelum gagal, diharap {:?} — waktu gagalnya beda",
                    nama, label, h.keluaran, keluaran
                ));
            }
            if !h.galat.contains(memuat) {
                gagal.push(format!(
                    "[{}] pesan {} tidak memuat `{}`\n  dapat: {}",
                    nama, label, memuat,
                    h.galat.lines().take(2).collect::<Vec<_>>().join(" | ")
                ));
            }
        }
        // Lokasi LLVM boleh tidak ada (lahir di runtime), tapi yang ada harus milik acuan (Fase LOKASI-LLVM).
        let lokasi = |g: &str| g.lines().find(|b| b.trim_start().starts_with("--> "))
            .map(|b| b.rsplit('/').next().unwrap_or(b).to_string());
        if lokasi(&l.galat).is_none() && lokasi(&i.galat).is_some() { tanpa.push(*nama); }
        if let Some(ll) = lokasi(&l.galat) {
            berlokasi += 1;
            if lokasi(&i.galat).as_deref() != Some(ll.as_str()) {
                gagal.push(format!("[{}] lokasi LLVM `{}`, acuan {:?}", nama, ll, lokasi(&i.galat)));
            }
        }
    }
    eprintln!("{} dari {} kasus berlokasi di LLVM; berlokasi di acuan saja: {:?}", berlokasi, GAGAL_SAAT_JALAN.len(), tanpa);
    assert!(baris_en > 150, "cuma {} baris galat Inggris terbaca dari biner LLVM", baris_en);
    assert!(indo.len() * 50 <= baris_en, "{} dari {} baris galat biner LLVM (JRG_BAHASA=en) masih Indonesia:\n  {}",
        indo.len(), baris_en, indo.join("\n  "));
    let basi: Vec<_> = KECUALI_TERBUANG.iter().filter(|k| !kecuali_terlihat.contains(&k.0)).map(|k| k.0).collect();
    assert!(basi.is_empty(), "KABAR BAIK: {:?} sekarang diterjemahkan biner LLVM — hapus dari KECUALI_TERBUANG", basi);
    assert!(terbuang.is_empty(), "{} baris galat biner LLVM (JRG_BAHASA=en) berpola di TABEL tapi polanya tidak ikut \
        tabel biner itu:\n  {}", terbuang.len(), terbuang.join("\n  "));
    assert!(gagal.is_empty(), "{} masalah pada pesan gagal saat jalan:\n\n{}", gagal.len(), gagal.join("\n\n"));
}

// ─── Pintu konversi: satu aturan di tiga mesin ────────────────────────────

/// (pintu, nilai) yang GAGAL di acuan — tiap kelas kegagalan dari tiap keluarga
/// pintu. Dulu LLVM menjawab `1` untuk `NaN as int`, `44` untuk `300 as u8`,
/// dan baris kosong untuk `(-1) as rune`.
const KONVERSI_GAGAL: &[(&str, &str)] = &[
    ("x as int", "0.0 / 0.0"), ("x as int", "1.0 / 0.0"), ("x as i8", "-1.0 / 0.0"),
    ("x as u8", "1e40"), ("x as int", "-1e40"), ("x as u8", "-5.9"), ("x as i8", "300.5"),
    ("x as u64", "18446744073709551616.0"), ("x as i64", "9223372036854775808.0"),
    ("x as u8", "300"), ("x as byte", "-1"), ("x as i32", "5000000000"), ("x as uint", "-1"),
    ("x as i16", "-32769"), ("x as u8", "'Ā'"), ("x as rune", "-1"), ("x as rune", "55296"),
    ("x as rune", "1114112"), ("x as rune", "5.9"), ("x as rune", "\"a\""),
    ("x as rune", "true"), ("x as int", "nil"), ("x as float", "nil"), ("x as float", "'a'"),
    ("x as int", "[1, 2]"), ("x as int", "\"abc\""), ("x as int", "\"\""),
    ("x as int", "\"1.5\""), ("x as u8", "\"300\""), ("x as u16", "\" -3 \""),
    ("x as int", "\"999999999999999999999999999999999999999999\""),
    ("x as float", "\"abc\""), ("x as float", "\"  \""),
    ("int(x)", "0.0 / 0.0"), ("uint(x)", "-5"), ("rune(x)", "-1"), ("float(x)", "\"x\""),
    ("parse_int(x)", "5.9"), ("str::to_int(x)", "true"), ("str::to_int(x)", "\"1.5\""),
    ("str::to_int(x)", "\"\""), ("str::to_int(x)", "'A'"), ("str::to_float(x)", "\"abc\""),
    ("parse_float(x)", "'A'"), ("x.to_int()", "\"x\""), ("x.to_float()", "\"\""),
];

/// Program yang BERHASIL di tiap pintu, termasuk nilai bertag — sisi positifnya,
/// karena penolakan atas segalanya juga membuat daftar di atas hijau.
const KONVERSI_BERHASIL: &str = r#"package main
pub fn main() {
    let f = 5.9
    let n = -5.9
    wok(f as int, n as int, f as u8, n as i8, int(f), uint(f))
    wok(300 as i32, 65 as u8, 65 as byte, 70000 as rune, rune(300), -128 as i8, 255 as u8)
    wok("5" as int, " 42 " as u8, "  -7" as i8, "1.5" as float, float("2"), float(3), float(true))
    wok(true as u8, false as byte, true as i8, true as float, int(true), uint(true))
    wok('A' as u8, 'A' as int, 'A' as i16, 9223372036854775807 as i64)
    wok(-9223372036854775808.0 as i64, -0.9 as u8, -0.0 as u64, 255.9 as u8)
    wok(parse_int("12"), str::to_int(" -3 "), parse_float("1.5"), str::to_float(2))
    wok("12".to_int(), " 1.5 ".to_float(), str::to_int(7))
    let u: u64 = 9223372036854775807
    wok(u as int)
    let b: i128 = 100000000000000000000
    wok(b as i128, b as u128, "99999999999999999999" as i128)
    var x = 1
    x = 2.5
    wok(x as int, int(x))
    x = "7"
    wok(x as int, x as float, str::to_int(x))
    wok((1.1 as f32) == 1.1, 16777217 as f32)
}"#;

/// Baris galat pertama tanpa awalan `error: ` — LLVM mencetak kalimatnya saja.
fn baris_galat(galat: &str) -> String {
    let b = galat.lines().next().unwrap_or("").trim();
    b.strip_prefix("error: ").unwrap_or(b).to_string()
}

/// Tiap pintu konversi menjawab SAMA dengan acuan di backend LLVM, dan yang
/// gagal gagal dengan kalimat yang sama, sesudah keluaran yang sama.
#[test]
fn pintu_konversi_sama_di_llvm() {
    if lewati_tanpa_clang("pintu_konversi_sama_di_llvm") { return; }

    let mut gagal = Vec::new();
    for (pintu, nilai) in KONVERSI_GAGAL {
        let src = format!(
            "package main\npub fn main() {{\n    var x = {}\n    wok(\"mulai\")\n    wok({})\n}}\n",
            nilai, pintu);
        let i = jalankan_interp(&src);
        let l = jalankan_llvm(&src);
        let nama = format!("{} dengan x = {}", pintu, nilai);
        if i.sukses {
            gagal.push(format!("[{}] acuan TIDAK gagal — kasusnya usang?", nama));
            continue;
        }
        if l.sukses {
            gagal.push(format!("[{}] LLVM menjawab {:?}, acuan menolak: {}",
                nama, l.keluaran, baris_galat(&i.galat)));
            continue;
        }
        if i.keluaran != "mulai" || l.keluaran != "mulai" {
            gagal.push(format!("[{}] waktu gagalnya beda: acuan {:?}, llvm {:?}",
                nama, i.keluaran, l.keluaran));
        }
        let (bi, bl) = (baris_galat(&i.galat), baris_galat(&l.galat));
        if bi != bl {
            gagal.push(format!("[{}] kalimatnya beda\n  acuan: {}\n  llvm : {}", nama, bi, bl));
        }
    }

    let i = jalankan_interp(KONVERSI_BERHASIL);
    let l = jalankan_llvm(KONVERSI_BERHASIL);
    if !i.sukses || !l.sukses || i.keluaran != l.keluaran {
        gagal.push(format!(
            "[yang berhasil] keluarannya beda\n  acuan: {:?} {}\n  llvm : {:?} {}",
            i.keluaran, baris_galat(&i.galat), l.keluaran, baris_galat(&l.galat)));
    }
    assert!(gagal.is_empty(), "{} masalah di pintu konversi LLVM:\n\n{}",
        gagal.len(), gagal.join("\n\n"));
}

/// **`exit` di LLVM: kode 0–255 sampai ke pemanggil apa adanya, dan di luar itu gagal saat
/// jalan dengan kalimat acuannya.** Dulu `exit(256)` keluar 0 — sukses — di sana.
#[test]
fn kode_keluar_sama_di_llvm() {
    if lewati_tanpa_clang("kode_keluar_sama_di_llvm") { return; }
    let mut salah = Vec::new();
    for kode in [0, 7, 255] {
        let src = format!(
            "package main\npub fn main() {{\n    wok(\"mulai\")\n    exit({})\n    wok(\"lewat\")\n}}\n", kode);
        let (i, l) = (jalankan_interp(&src), jalankan_llvm(&src));
        if i.kode != Some(kode) || l.kode != Some(kode) || i.keluaran != "mulai" || l.keluaran != "mulai" {
            salah.push(format!("[exit({})] acuan {:?} {:?}, llvm {:?} {:?} {}",
                kode, i.kode, i.keluaran, l.kode, l.keluaran, baris_galat(&l.galat)));
        }
    }
    for nilai in ["256", "0 - 1", "70000", "4294967296"] {
        let src = format!(
            "package main\nfn kode() -> int {{ return {} }}\npub fn main() {{\n    wok(\"mulai\")\n    exit(kode())\n}}\n",
            nilai);
        let (i, l) = (jalankan_interp(&src), jalankan_llvm(&src));
        let (bi, bl) = (baris_galat(&i.galat), baris_galat(&l.galat));
        if i.sukses || l.sukses || i.keluaran != "mulai" || l.keluaran != "mulai" || bi != bl
            || !bi.contains("kode keluar harus 0 sampai 255") {
            salah.push(format!("[exit({})]\n  acuan: {:?} {}\n  llvm : {:?} {}",
                nilai, i.keluaran, bi, l.keluaran, bl));
        }
    }
    assert!(salah.is_empty(), "{} masalah kode keluar di LLVM:\n\n{}", salah.len(), salah.join("\n\n"));
}

/// `int`/`uint` di backend ini 64 bit, di acuan 128 bit. Angka di antaranya
/// DITOLAK dengan sebabnya — dulu dipotong diam-diam.
#[test]
fn int_64_bit_menolak_bukan_memotong() {
    if lewati_tanpa_clang("int_64_bit_menolak_bukan_memotong") { return; }

    let kasus: &[(&str, &str, &str)] = &[
        ("x as int", "1e20", "tulis `i128`"),
        ("int(x)", "\"99999999999999999999\"", "tulis `i128`"),
        ("x as uint", "1e20", "tulis `u128`"),
        ("parse_int(x)", "\"99999999999999999999\"", "str::to_int: "),
    ];
    let mut gagal = Vec::new();
    for (pintu, nilai, memuat) in kasus {
        let src = format!(
            "package main\npub fn main() {{\n    var x = {}\n    wok(\"mulai\")\n    wok({})\n}}\n",
            nilai, pintu);
        let i = jalankan_interp(&src);
        let l = jalankan_llvm(&src);
        let nama = format!("{} dengan x = {}", pintu, nilai);
        if !i.sukses { gagal.push(format!("[{}] acuan gagal: {}", nama, baris_galat(&i.galat))); }
        if l.sukses {
            gagal.push(format!("[{}] LLVM menjawab {:?} — angka di luar 64 bit dijawab, \
                                bukan ditolak", nama, l.keluaran));
            continue;
        }
        let bl = baris_galat(&l.galat);
        if l.keluaran != "mulai" || !bl.contains("backend LLVM") || !bl.contains(memuat) {
            gagal.push(format!("[{}] penolakannya tidak menyebut sebabnya: {:?} | {}",
                nama, l.keluaran, bl));
        }
    }
    assert!(gagal.is_empty(), "{}", gagal.join("\n\n"));
}

/// Berkas konformans yang lulus lewat LLVM harus TETAP lulus.
#[test]
fn konformans_yang_lulus_lewat_llvm_tetap_lulus() {
    if lewati_tanpa_clang("konformans_yang_lulus_lewat_llvm_tetap_lulus") { return; }

    let akar = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/conformance");
    let mut gagal = Vec::new();
    let mut kabar_baik = Vec::new();

    let mut semua: Vec<String> = std::fs::read_dir(&akar)
        .expect("baca tests/conformance")
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("jrg") {
                p.file_stem().and_then(|x| x.to_str()).map(|s| s.to_string())
            } else { None }
        })
        .collect();
    semua.sort();

    for nama in semua {
        let src = std::fs::read_to_string(akar.join(format!("{}.jrg", nama)))
            .expect("baca berkas konformans");
        let i = jalankan_interp(&src);
        let l = jalankan_llvm(&src);
        let lulus = l.sukses && i.sukses && i.keluaran == l.keluaran;

        if KONFORMANS_LLVM.contains(&nama.as_str()) {
            if !lulus {
                gagal.push(format!(
                    "[{}] TERDAFTAR lulus tapi sekarang tidak.\n  interp: {}\n  llvm  : {}",
                    nama,
                    i.keluaran.lines().last().unwrap_or("(kosong)"),
                    if l.sukses { l.keluaran.lines().last().unwrap_or("(kosong)").to_string() }
                    else { l.galat.lines().next().unwrap_or("").to_string() }
                ));
            }
        } else if lulus {
            kabar_baik.push(nama.clone());
        }
    }

    assert!(
        gagal.is_empty(),
        "{} berkas konformans mundur:\n\n{}",
        gagal.len(), gagal.join("\n\n")
    );
    assert!(
        kabar_baik.is_empty(),
        "KABAR BAIK: {} berkas konformans sekarang lulus lewat LLVM dan belum \
         terdaftar — tambahkan ke `KONFORMANS_LLVM` supaya tidak bisa mundur \
         diam-diam: {}",
        kabar_baik.len(), kabar_baik.join(", ")
    );
}

#[test]
fn paritas_interpreter_dan_llvm() {
    if lewati_tanpa_clang("paritas_interpreter_dan_llvm") { return; }

    let mut gagal = Vec::new();
    for (nama, src) in PARITAS_LLVM {
        let i = jalankan_interp(src);
        let l = jalankan_llvm(src);

        if !i.sukses {
            gagal.push(format!(
                "[{}] program uji GAGAL di interpreter — kasusnya salah tulis, \
                 bukan divergensi backend.\n  stderr: {}",
                nama, i.galat.lines().take(3).collect::<Vec<_>>().join(" | ")
            ));
            continue;
        }
        if !l.sukses {
            gagal.push(format!(
                "[{}] gagal di --emit-llvm sementara interpreter berhasil.\n  \
                 interpreter: {:?}\n  stderr llvm: {}",
                nama, i.keluaran,
                l.galat.lines().take(4).collect::<Vec<_>>().join(" | ")
            ));
            continue;
        }
        if i.keluaran != l.keluaran {
            gagal.push(format!(
                "[{}] keluaran BERBEDA — ini divergensi semantik, bukan gap fitur\n  \
                 interpreter: {:?}\n  llvm       : {:?}",
                nama, i.keluaran, l.keluaran
            ));
        }
    }

    assert!(
        gagal.is_empty(),
        "{} dari {} kasus paritas LLVM tidak cocok:\n\n{}\n\n\
         Interpreter adalah acuan semantik: kalau LLVM berbeda, LLVM yang salah.",
        gagal.len(), PARITAS_LLVM.len(), gagal.join("\n\n")
    );
}

/// Tiap `pub fn ns_nama` di `lapis.jrg` harus melayani builtin `ns::nama` yang memang ada.
#[test]
fn tiap_fungsi_lapis_bernama_builtin_yang_ada() {
    let daftar = Command::new(jrgc()).arg("--daftar-builtin").output().expect("jrgc jalan");
    let daftar = String::from_utf8_lossy(&daftar.stdout).to_string();
    let ada: Vec<&str> = daftar.lines().collect();
    let mut salah = Vec::new();
    let mut jumlah = 0;
    for baris in include_str!("../src/llvm/lapis.jrg").lines() {
        let Some(sisa) = baris.strip_prefix("pub fn ") else { continue };
        let nama: String = sisa.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let Some((ns, item)) = nama.split_once('_') else { salah.push(nama); continue };
        jumlah += 1;
        if !ada.contains(&format!("{}::{}", ns, item).as_str()) { salah.push(nama); }
    }
    assert!(jumlah >= 40, "lapis.jrg cuma memuat {} fungsi publik — berkasnya terbaca?", jumlah);
    assert!(salah.is_empty(), "fungsi lapis tanpa builtin bernama sama: {:?}", salah);
}

/// Berkas bersama tinggal di crate `inti/` saja; salinan di `src/` atau `runtime/src/` akan menyimpang diam-diam
/// (`canvas/mod.rs` sengaja milik tiap pemakai: jendela dan jembatan nilainya berbeda).
#[test]
fn berkas_inti_tidak_disalin() {
    fn telusuri(dir: &std::path::Path, akar: &std::path::Path, hasil: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() { telusuri(&p, akar, hasil) } else { hasil.push(p.strip_prefix(akar).unwrap().to_path_buf()) }
        }
    }
    let akar = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut berkas = Vec::new();
    telusuri(&akar.join("inti/src"), &akar.join("inti/src"), &mut berkas);
    assert!(berkas.len() >= 25, "inti/src cuma {} berkas — terbaca?", berkas.len());
    let salinan: Vec<String> = berkas.iter()
        .filter(|r| !matches!(r.to_str(), Some("lib.rs" | "canvas/mod.rs")))
        .flat_map(|r| ["src", "runtime/src"].map(|d| akar.join(d).join(r)))
        .filter(|p| p.exists()).map(|p| p.display().to_string()).collect();
    assert!(salinan.is_empty(), "salinan berkas inti/ (hapus, pakai `pub use inti::..`): {:?}", salinan);
}

#[test]
fn gap_llvm_ditolak_dengan_alasan_sebenarnya() {
    let mut gagal = Vec::new();
    for (nama, src, alasan) in BELUM_DIDUKUNG_LLVM {
        // Tidak perlu `clang`: yang diuji penolakan di tahap codegen, sebelum
        // ada IR yang diserahkan ke clang.
        let l = jalankan_llvm(src);
        if l.sukses {
            gagal.push(format!(
                "[{}] KABAR BAIK: sekarang berhasil di LLVM. Pindahkan kasusnya \
                 ke `PARITAS_LLVM` supaya keluarannya ikut dibandingkan.",
                nama
            ));
            continue;
        }
        if !l.galat.contains(alasan) {
            gagal.push(format!(
                "[{}] ditolak, tapi pesannya tidak menyebut `{}` — penolakan yang \
                 tidak menjelaskan sebabnya sama membingungkannya dengan salah \
                 jawab.\n  stderr: {}",
                nama, alasan,
                l.galat.lines().take(4).collect::<Vec<_>>().join(" | ")
            ));
        }
    }
    assert!(
        gagal.is_empty(),
        "{} dari {} gap LLVM tidak terlaporkan sebagaimana mestinya:\n\n{}",
        gagal.len(), BELUM_DIDUKUNG_LLVM.len(), gagal.join("\n\n")
    );
}

/// Program yang HARUS ditolak dua-duanya, tetap ditolak dua-duanya.
#[test]
fn penolakan_bersama_interpreter_dan_llvm() {
    let mut gagal = Vec::new();
    for (nama, src, alasan_i, alasan_l) in DITOLAK_INTERP_DAN_LLVM {
        let i = jalankan_interp(src);
        let l = jalankan_llvm(src);

        if i.sukses {
            gagal.push(format!(
                "[{}] interpreter MENERIMANYA — premis kasusnya hilang; acuan \
                 semantiknya yang berubah, jadi periksa dulu apakah itu memang \
                 disengaja.",
                nama
            ));
        } else if !i.galat.contains(alasan_i) {
            gagal.push(format!(
                "[{}] interpreter menolak tapi bukan karena `{}`\n  stderr: {}",
                nama, alasan_i, i.galat.lines().take(3).collect::<Vec<_>>().join(" | ")
            ));
        }

        if l.sukses {
            gagal.push(format!(
                "[{}] LLVM MENERIMANYA sementara interpreter menolak — divergensi \
                 semantik, bukan gap fitur.",
                nama
            ));
        } else if !l.galat.contains(alasan_l) {
            gagal.push(format!(
                "[{}] LLVM menolak tapi pesannya tidak menyebut `{}` — penolakan \
                 yang tidak menjelaskan sebabnya sama membingungkannya dengan \
                 salah jawab.\n  stderr: {}",
                nama, alasan_l, l.galat.lines().take(3).collect::<Vec<_>>().join(" | ")
            ));
        }
    }
    assert!(
        gagal.is_empty(),
        "{} masalah pada penolakan bersama:\n\n{}",
        gagal.len(), gagal.join("\n\n")
    );
}

// ─── Jenis tidak berganti diam-diam (Fase JENIS-LLVM) ─────────────────────

/// Pasangan (jenis tempat, jenis nilai) yang dulu dijawab LLVM dengan jenis LAIN tanpa pesan:
/// rune jadi angka, angka jadi `true`, `nil` jadi `false`, bulat jadi pecahan.
const PASANGAN_JENIS: &[(&str, &str, &str, &str)] = &[
    ("int", "7", "rune", "'r'"), ("rune", "'r'", "int", "7"),
    ("bool", "true", "int", "7"), ("bool", "true", "float", "2.5"),
    ("bool", "true", "string", "\"s\""), ("bool", "true", "rune", "'r'"),
    ("bool", "true", "nil", "nil"), ("float", "2.5", "int", "7"),
];

fn posisi_jenis(ta: &str, a: &str, b: &str) -> Vec<(&'static str, String)> {
    vec![
        ("literal array", format!("pub fn main() {{ let x = [{a}, {b}]\n wok(x, typeof(x[0]), typeof(x[1])) }}")),
        ("ekor if", format!("pub fn main() {{ let c = false\n let x = if c {{ {a} }} else {{ {b} }}\n wok(x, typeof(x)) }}")),
        ("ternary", format!("pub fn main() {{ let c = false\n let x = c $ {a} : {b}\n wok(x, typeof(x)) }}")),
        ("lengan match", format!("pub fn main() {{ let n = 2\n let x = match n {{ 1 => {a}, _ => {b} }}\n wok(x, typeof(x)) }}")),
        ("arr::push", format!("pub fn main() {{ let x = arr::push([{a}], {b})\n wok(x, typeof(x[1])) }}")),
        ("tulis elemen", format!("pub fn main() {{ var x = [{a}]\n x[0] = {b}\n wok(x, typeof(x[0])) }}")),
        ("closure", format!("pub fn main() {{ let f = |c: bool| if c {{ {a} }} else {{ {b} }}\n let x = f(false)\n wok(x, typeof(x)) }}")),
        ("get_or", format!("pub fn main() {{ let x = [{a}].get_or(5, {b})\n wok(x, typeof(x)) }}")),
        ("let beranotasi", format!("pub fn main() {{ let x: {ta} = {b}\n wok(x, typeof(x)) }}")),
        ("parameter beranotasi", format!("fn f(x: {ta}) {{ wok(x, typeof(x)) }}\npub fn main() {{ f({b}) }}")),
        ("return beranotasi", format!("fn f() -> {ta} {{ return {b} }}\npub fn main() {{ let x = f()\n wok(x, typeof(x)) }}")),
        ("field beranotasi", format!("struct S {{ pub x: {ta} }}\npub fn main() {{ let s = S {{ x: {b} }}\n wok(s.x, typeof(s.x)) }}")),
    ]
}

/// Nilai yang jenisnya lain dari tempatnya: LLVM boleh menolak dengan lantang atau menjawab
/// persis seperti acuan — tidak pernah menjawab dengan jenis lain. Dulu 136 dari 870 begitu.
#[test]
fn jenis_tidak_berganti_diam_diam_di_llvm() {
    if lewati_tanpa_clang("jenis_tidak_berganti_diam_diam_di_llvm") { return; }
    let mut masalah = Vec::new();
    for (ta, a, tb, b) in PASANGAN_JENIS {
        for (posisi, badan) in posisi_jenis(ta, a, b) {
            let src = format!("package main\n{}", badan);
            let i = jalankan_interp(&src);
            let l = jalankan_llvm(&src);
            if !l.sukses {
                if i.sukses && !l.galat.contains("masuk ke tempat yang bertipe") && !l.galat.contains("tidak bisa") {
                    masalah.push(format!("[{posisi}: {tb} ke {ta}] LLVM menolak tanpa menyebut jenisnya:\n  {}",
                        l.galat.lines().next().unwrap_or("")));
                }
                continue;
            }
            if !i.sukses {
                masalah.push(format!("[{posisi}: {tb} ke {ta}] acuan menolak, LLVM menjawab {:?}", l.keluaran));
            } else if i.keluaran != l.keluaran {
                masalah.push(format!("[{posisi}: {tb} ke {ta}] jenis berganti diam-diam\n  acuan: {:?}\n  llvm:  {:?}",
                    i.keluaran, l.keluaran));
            }
        }
    }
    assert!(masalah.is_empty(), "{} masalah jenis di LLVM:\n\n{}", masalah.len(), masalah.join("\n\n"));
}


// ─── Cabang dan tempat yang jenisnya berbeda (Fase CAMPUR) ────────────────

/// Nilai berjenis berbeda yang SAH di acuan: dulu ditolak LLVM di `if`, ternary, `match`,
/// `return`, `arr::push`, dan `var` yang berganti golongan. Sekarang nilainya bertag.
const JENIS_CAMPUR: &[&str] = &["1", "2.5", "\"a\"", "true", "nil", "[1, 2]", "({\"k\": 1})", "[\"x\"]"];

fn posisi_campur(k: usize, a: &str, b: &str) -> String {
    let pakai = |x: &str| format!("wok({x}, typeof({x}), str({x}) + \"!\")");
    match k {
        0 => format!("fn kasus() {{ for _, c in [true, false] {{ let x = if c {{ {a} }} else {{ {b} }}\n {} }} }}", pakai("x")),
        1 => format!("fn kasus() {{ for _, c in [true, false] {{ let x = c $ {a} : {b}\n {} }} }}", pakai("x")),
        2 => format!("fn kasus() {{ for _, n in [0, 1] {{ let x = match n {{ 0 => {a}, _ => {b} }}\n {} }} }}", pakai("x")),
        3 => format!("fn pilih(c) {{ if c {{ return {a} }}\n return {b} }}\n\
                      fn kasus() {{ for _, c in [true, false] {{ let x = pilih(c)\n {} }} }}", pakai("x")),
        4 => format!("fn ekor(c) {{ if c {{ {a} }} else {{ {b} }} }}\n\
                      fn kasus() {{ for _, c in [true, false] {{ let x = ekor(c)\n {} }} }}", pakai("x")),
        5 => format!("fn ekor(n) {{ match n {{ 0 => {a}, _ => {b} }} }}\n\
                      fn kasus() {{ for _, n in [0, 1] {{ let x = ekor(n)\n {} }} }}", pakai("x")),
        6 => format!("fn kasus() {{ var xs = [{a}]\n xs = arr::push(xs, {b})\n {}\n {} }}", pakai("xs"), pakai("xs[1]")),
        _ => format!("fn kasus() {{ var x = {a}\n {}\n x = {b}\n {} }}", pakai("x"), pakai("x")),
    }
}

/// Tiap posisi satu program berisi semua pasangan jenis, jadi delapan kompilasi, bukan 224.
#[test]
fn campur_jenis_dijawab_seperti_acuan() {
    if lewati_tanpa_clang("campur_jenis_dijawab_seperti_acuan") { return; }
    let nama = ["if", "ternary", "match", "return", "ekor if", "ekor match", "arr::push", "var"];
    let mut masalah = Vec::new();
    for (k, posisi) in nama.iter().enumerate() {
        let mut src = String::from("package main\n");
        let mut main = String::from("pub fn main() {\n");
        let mut n = 0;
        for (i, a) in JENIS_CAMPUR.iter().enumerate() {
            for b in &JENIS_CAMPUR[i + 1..] {
                let badan = posisi_campur(k, a, b);
                // Fungsi tiap pasangan diberi nomor supaya tidak bertabrakan.
                src += &badan.replace("kasus", &format!("kasus{n}")).replace("pilih", &format!("pilih{n}"))
                    .replace("ekor(", &format!("ekor{n}("));
                src += "\n";
                main += &format!("    wok(\"-- kasus {n}\")\n    kasus{n}()\n");
                n += 1;
            }
        }
        src += &main;
        src += "}\n";
        let i = jalankan_interp(&src);
        let l = jalankan_llvm(&src);
        if !i.sukses {
            masalah.push(format!("[{posisi}] acuan menolak programnya sendiri:\n{}", i.galat));
        } else if !l.sukses {
            masalah.push(format!("[{posisi}] LLVM menolak:\n{}", l.galat.lines().take(8).collect::<Vec<_>>().join("\n")));
        } else if i.keluaran != l.keluaran {
            let beda = i.keluaran.lines().zip(l.keluaran.lines()).find(|(p, q)| p != q);
            masalah.push(format!("[{posisi}] keluaran beda, pertama: {:?}", beda));
        }
    }
    assert!(masalah.is_empty(), "{} posisi campur jenis tidak sama dengan acuan:\n\n{}",
        masalah.len(), masalah.join("\n\n"));
}

// ─── FFI lewat jembatan (Fase FFI-LLVM) ────────────────────────────────────

fn ada_perintah(p: &str) -> bool {
    std::process::Command::new(p).arg("--version").output().map(|o| o.status.success()).unwrap_or(false)
}

/// Handle FFI yang tidak keluar dari bloknya dilepas di biner LLVM (Fase FFI-LEPAS) — worker Python tidak lagi
/// menumpuk objeknya — dan handle yang disimpan, dikembalikan, ditangkap atau dialiaskan TIDAK dilepas.
#[test]
fn handle_ffi_yang_tidak_keluar_dilepas_di_llvm() {
    if lewati_tanpa_clang("handle_ffi_yang_tidak_keluar_dilepas_di_llvm") || !ada_perintah("python3") { return; }
    for (src, harus) in [(r#"package main
fn satu() -> int {
    let h = py::ref("[1, 2]").unwrap()
    wok_("")
    return 1
}
pub fn main() {
    var n = 0
    for i in 0..300 { n = n + satu() }
    wok(py::eval("len(__import__(\"__main__\")._objs)"), n)
}
"#, Some("Result::Ok(0) 300")), (r#"package main
pub fn main() {
    var xs = []
    for i in 0..500 {
        let h = py::ref("[1, 2]").unwrap()
        xs = arr::push(xs, h)
    }
    wok(py::eval("len(__import__(\"__main__\")._objs)"), len(xs))
}
"#, Some("Result::Ok(500) 500")),
                         (r#"package main
fn buat() {
    let h = py::ref("[1, 2]").unwrap()
    return h
}
fn panjang(x) { return py::ref_method(x, "__len__").unwrap() }
pub fn main() {
    var xs = []
    for i in 0..3 {
        let h = py::ref("[" + str(i) + ", 9]").unwrap()
        xs = arr::push(xs, h)
    }
    wok(xs, panjang(xs[2]))
    let r = buat()
    wok(r, panjang(r))
    for i in 0..2 {
        let h = py::ref("{'a': " + str(i) + "}").unwrap()
        let f = || py::ref_method(h, "keys").unwrap()
        wok(f())
    }
    for i in 0..2 {
        let h = py::ref("[1, 2, 3]").unwrap()
        let g = h
        wok(g, panjang(g))
    }
    for i in 0..2 {
        let h = py::ref("'teks'").unwrap()
        if i == 1 { wok(py::ref_method(h, "upper").unwrap()) }
        wok(str(h), typeof(h), py::ref_method(h, "count", "t").unwrap())
    }
    var simpan = []
    for i in 0..2 {
        let h = py::ref("[" + str(i) + "]").unwrap()
        simpan = simpan + [h]
    }
    wok(simpan)
}
"#, None),
                         // AGI-20261203-04: `fn wok` di blok anak membayangi bawaan, jadi `wok(h)` di sana menyalin `h`.
                         (r#"package main
var simpan = py::ref("None").unwrap()
fn ambil() {
    let h = py::ref("[10, 20, 30]").unwrap()
    {
        fn wok(x) {
            simpan = x
        }
        wok(h)
    }
}
pub fn main() {
    ambil()
    let h2 = py::ref("'lain'").unwrap()
    wok(str(simpan), str(h2), py::ref_method(simpan, "__len__").unwrap())
}
"#, Some("<py list #2> <py str #3> <py int #4>"))] {
        let (i, l) = (jalankan_interp(src), jalankan_llvm(src));
        assert!(i.sukses && l.sukses, "gagal:\n{}\n{}", i.galat, l.galat);
        assert_eq!(i.keluaran, l.keluaran, "LLVM menjawab lain:\n{}", src);
        if let Some(h) = harus { assert!(l.keluaran.ends_with(h), "{:?}, harusnya diakhiri {:?}", l.keluaran, h); }
    }
}

/// `py::`/`js::`/`php::`/`lua::` di LLVM lewat pintu yang sama dengan dua mesin lain, termasuk
/// method atas handle dan `Err` dari bahasa lainnya; callback ke fungsi JRG ditolak dengan alasannya.
#[test]
fn ffi_di_llvm_seperti_acuan() {
    if lewati_tanpa_clang("ffi_di_llvm_seperti_acuan") { return; }
    let mut src = String::from("package main\npub fn main() {\n");
    if ada_perintah("python3") {
        src += "    wok(py::import(\"math\"), py::call(\"math\", \"sqrt\", 16.0), py::eval(\"nama_tak_ada\"))\n";
        src += "    match py::ref(\"[3, 1, 2]\") {\n        Ok(x) => wok(typeof(x), x.count(1), x.index(99)),\n        Err(e) => wok(e),\n    }\n";
    }
    if ada_perintah("node") {
        src += "    wok(js::eval(\"[1, 2, 3].map(x => x * 2)\"))\n";
        src += "    match js::ref(\"new Map([['a', 1]])\") {\n        Ok(m) => wok(m.get(\"a\"), m.has(\"b\")),\n        Err(e) => wok(e),\n    }\n";
    }
    if ada_perintah("php") { src += "    wok(php::call(\"strtoupper\", \"halo\"))\n"; }
    if ada_perintah("lua") { src += "    wok(lua::eval(\"return 2 ^ 10\"))\n"; }
    src += "}\n";
    let i = jalankan_interp(&src);
    let l = jalankan_llvm(&src);
    assert!(i.sukses, "acuan gagal:\n{}", i.galat);
    assert!(l.sukses, "LLVM menolak FFI:\n{}", l.galat);
    assert_eq!(i.keluaran, l.keluaran, "FFI di LLVM menjawab lain");

    // Callback ke fungsi JRG (Fase FUNGSI-JEMBATAN): sama dengan acuan.
    let mut cb = String::from("package main\npub fn main() {\n");
    if ada_perintah("python3") {
        cb += "    wok(py::call(\"builtins\", \"list\", py::call(\"builtins\", \"map\", |x: int| x * 10, [1, 2, 3])?))\n";
    }
    if ada_perintah("php") { cb += "    wok(php::call(\"array_map\", |x| x * x, [1, 2, 3]))\n"; }
    if ada_perintah("lua") { cb += "    wok(lua::call(\"string.rep\", \"ab\", 3))\n"; }
    cb += "}\n";
    let (i, l) = (jalankan_interp(&cb), jalankan_llvm(&cb));
    assert!(i.sukses && l.sukses, "callback FFI gagal:\nacuan: {}\nllvm: {}", i.galat, l.galat);
    assert_eq!(i.keluaran, l.keluaran, "callback FFI di LLVM menjawab lain");

    // Yang tetap ditolak, dengan alasannya: hitungan handle (tidak pernah dilepas di LLVM).
    for (src, alasan) in [
        ("package main\npub fn main() { wok(py::refs()) }\n", "tidak pernah dilepas"),
    ] {
        let l = jalankan_llvm(src);
        assert!(!l.sukses && l.galat.contains(alasan), "harus ditolak menyebut `{}`, dapat:\n{}", alasan, l.galat);
    }
}

/// Fase SERVE-LLVM: handler `dok::serve` dari biner `--emit-llvm` menjawab seperti acuan — termasuk
/// var modul yang ditulis handler, `req.params`, handler yang GAGAL (500, server tetap hidup), dan 404.
#[test]
fn dok_serve_di_llvm_menjawab_seperti_acuan() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::{Duration, Instant};
    if !ada_clang() { return; }
    struct Server(std::process::Child);
    impl Drop for Server { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
    let program = |port: u16| format!(r#"package main
var HIT = 0
fn salam(n) {{ return "hai " + str(n) }}
pub fn main() {{
  let r = dok::router_new()
  dok::router_get(r, "/a", |req| {{ HIT = HIT + 1; dok::text(salam(HIT)) }})
  dok::router_get(r, "/u/:id", |req: DokRequest| dok::text("id=" + req.params["id"]))
  dok::router_post(r, "/gema", |req| dok::text(str(len(req.body))))
  dok::router_get(r, "/x", |req| [1][5])
  let ch = make_chan(int, 1)
  dok::router_get(r, "/lambat", |req| {{ time::sleep_ms(1500); dok::text("lambat") }})
  dok::router_get(r, "/cepat", |req| dok::text("cepat"))
  dok::router_get(r, "/tunggu", |req| {{ let v = <- ch; dok::text("dapat " + str(v)) }})
  dok::router_get(r, "/isi", |req| {{ ch <- 42; dok::text("terisi") }})
  dok::serve(r, {})
}}
"#, port);
    let minta = |port: u16, baris: &str| -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).expect("server sudah mati");
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        write!(s, "{}", baris).unwrap();
        let mut buf = String::new();
        let _ = s.read_to_string(&mut buf);
        let badan = buf.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
        format!("{} {}", buf.split(' ').nth(1).unwrap_or("?"), badan)
    };
    let mut hasil = Vec::new();
    for llvm in [false, true] {
        let dir = dir_uji("serve");
        let mut jawab = None;
        for _ in 0..5 {
            let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
            let mut cmd = if llvm {
                let bin = bangun_llvm(&dir, "s", &program(port)).expect("program server tidak terkompilasi di LLVM");
                Command::new(bin)
            } else {
                let f = dir.join("s.jrg");
                std::fs::write(&f, program(port)).unwrap();
                let mut c = Command::new(jrgc());
                c.arg(f).env("JRG_SOPAN", "1");
                c
            };
            cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            let mut anak = Server(cmd.spawn().unwrap());
            let batas = Instant::now() + Duration::from_secs(20);
            let mut siap = false;
            while Instant::now() < batas && anak.0.try_wait().ok().flatten().is_none() {
                if TcpStream::connect(("127.0.0.1", port)).is_ok() { siap = true; break; }
                std::thread::sleep(Duration::from_millis(50));
            }
            if !siap { continue; }
            let get = |p: &str| format!("GET {} HTTP/1.1\r\nHost: x\r\n\r\n", p);
            jawab = Some(vec![
                minta(port, &get("/a")), minta(port, &get("/a")), minta(port, &get("/u/77")),
                minta(port, &get("/x")).split(':').next().unwrap_or("").to_string(),
                minta(port, &get("/hilang")),
                minta(port, "POST /gema HTTP/1.1\r\nHost: x\r\nContent-Length: 3\r\n\r\nabc"),
            ]);
            // Handler yang menunggu (tidur, channel) tidak menahan handler lain (AGI-20261118-03).
            let (lambat, cepat, tunggu) = std::thread::scope(|sc| {
                let l = sc.spawn(|| minta(port, &get("/lambat")));
                let t = sc.spawn(|| minta(port, &get("/tunggu")));
                std::thread::sleep(Duration::from_millis(200));
                let mulai = Instant::now();
                let c = minta(port, &get("/cepat"));
                let cepat = format!("{} {}", c, mulai.elapsed() < Duration::from_millis(1000));
                let _ = minta(port, &get("/isi"));
                (l.join().unwrap(), cepat, t.join().unwrap())
            });
            jawab.as_mut().unwrap().extend([lambat, cepat, tunggu]);
            drop(anak);
            break;
        }
        let _ = std::fs::remove_dir_all(&dir);
        hasil.push(jawab.expect("server tidak pernah siap di lima port"));
    }
    assert_eq!(hasil[0], ["200 hai 1", "200 hai 2", "200 id=77", "500 handler error",
                          "404 404 Not Found: GET /hilang", "200 3", "200 lambat", "200 cepat true",
                          "200 dapat 42"], "jawaban acuan");
    assert_eq!(hasil[0], hasil[1], "--emit-llvm menjawab beda dari acuan");
}

/// Fase ARENA: dua juta putaran yang membuat teks dulu memuncak ±95 MB, sekarang ±1,5 MB — harus muat 64 MiB dan sama
/// dengan acuan; TANPA pemulihan (`JRGC_TANPA_PULIH_ARENA=1`) harus kehabisan memori, kalau tidak batasnya tak membuktikan.
#[test]
fn arena_dipulihkan_tiap_putaran() {
    if lewati_tanpa_clang("arena_dipulihkan_tiap_putaran") { return; }
    // Sapuan sanitizer memasang `JRGC_BATAS_MEMORI` kosong: ruang alamat bayangan ASan tidak muat di batas apa pun.
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\nfn h(acc: int, s: string) -> int {\n    var a = acc\n    for i in 0..len(s) { a = (a * 31 + i) % 1000003 }\n    return a\n}\npub fn main() {\n    var acc = 7\n    for r in 0..2000000 {\n        let t = \"butir-\" + str(r % 997) + \":\" + str(r)\n        let u = str::upper(str::reverse(t))\n        acc = h(acc, u)\n    }\n    wok(acc)\n}\n";
    let dir = dir_uji("arena");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let jalan = |tanpa: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(if tanpa { "mati.bin" } else { "baru.bin" }))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64");
        if tanpa { c.env("JRGC_TANPA_PULIH_ARENA", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    let acuan = jalankan_interp(src);
    assert!(baru.status.success(), "dengan pemulihan arena harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    assert_eq!(String::from_utf8_lossy(&baru.stdout).trim(), acuan.keluaran, "jawaban beda dengan acuan");
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa pemulihan arena program ini seharusnya melewati 64 MiB (puncaknya ±95 MB) — instrumennya tidak membuktikan apa-apa:\n{}",
        String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Loop PEMBAWA (#1374, arena-rancangan langkah 3): keadaan berisi teks dan larik yang ditulis ulang tiap putaran
/// dievakuasi lalu arena dipulihkan; sejuta putaran harus muat 64 MiB, dan tanpa mode itu (`JRGC_TANPA_PEMBAWA=1`)
/// harus kehabisan — instrumennya sudah dilihat gagal.
#[test]
fn loop_pembawa_dievakuasi() {
    if lewati_tanpa_clang("loop_pembawa_dievakuasi") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\nstruct Keadaan { pub nama: string, pub isi: []string, pub n: int }\nfn langkah(k: Keadaan, i: int) -> Keadaan {\n    var b = k\n    b.nama = \"k\" + str(i % 7)\n    b.isi = [\"a\" + str(i), \"b\" + str(i * 2), str(i % 3)]\n    b.n = b.n + len(b.nama)\n    return b\n}\npub fn main() {\n    var k = Keadaan { nama: \"awal\", isi: [], n: 0 }\n    var t = \"\"\n    for i in 0..1000000 {\n        k = langkah(k, i)\n        t = \"x\" + str(i % 10)\n    }\n    wok(k.nama, k.isi, k.n, t)\n}\n";
    let dir = dir_uji("pembawa");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let jalan = |tanpa: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(if tanpa { "mati.bin" } else { "baru.bin" }))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64");
        if tanpa { c.env("JRGC_TANPA_PEMBAWA", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    let acuan = jalankan_interp(src);
    assert!(baru.status.success(), "dengan evakuasi pembawa harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    assert_eq!(String::from_utf8_lossy(&baru.stdout).trim(), acuan.keluaran, "jawaban beda dengan acuan");
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa evakuasi pembawa program ini seharusnya melewati 64 MiB — instrumennya tidak membuktikan apa-apa:\n{}",
        String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1534 (arena-rancangan E5a): tiga goroutine bercincin lewat channel, 80 ribu putaran — sampahnya berselang-seling di
/// arena bersama dan lantai menahannya (71 MB); dengan wilayah pribadi muat 64 MiB. `JRG_WILAYAH_MATI=1` harus kehabisan.
#[test]
fn goroutine_bergiliran_memakai_wilayah_pribadi() {
    if lewati_tanpa_clang("goroutine_bergiliran_memakai_wilayah_pribadi") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\npub fn main() {\n    let a = make_chan(int, 1)\n    let b = make_chan(int, 1)\n    let c = make_chan(int, 1)\n    let selesai = make_chan(int, 3)\n    spawn { var t = 0\n        for i in 0..80000 { let s = str::repeat(\"a\", 400) + str(i)\n            let x = <- a\n            t += len(s) + x\n            b <- (x + 1) }\n        selesai <- t }\n    spawn { var t = 0\n        for i in 0..80000 { let s = str::repeat(\"b\", 400) + str(i)\n            let x = <- b\n            t += len(s) + x\n            c <- (x + 1) }\n        selesai <- t }\n    spawn { var t = 0\n        for i in 0..80000 { let s = str::repeat(\"c\", 400) + str(i)\n            let x = <- c\n            t += len(s) + x\n            if i < 80000 - 1 { a <- (x % 5) } }\n        selesai <- t }\n    a <- 0\n    var t = 0\n    for k in 0..3 { t += <- selesai }\n    wok(t)\n}\n";
    let dir = dir_uji("wilayah");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let jalan = |mati: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join("uji.bin"))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
        if mati { c.env("JRG_WILAYAH_MATI", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    assert!(baru.status.success(), "dengan wilayah pribadi harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    assert_eq!(String::from_utf8_lossy(&baru.stdout).trim(), "97886670");
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa wilayah pribadi program ini seharusnya melewati 64 MiB — instrumennya tidak membuktikan apa-apa:\n{}",
        String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1533: putaran yang sampahnya melewati satu chunk (1 MiB) dulu menahan chunk titiknya kosong tiap putaran — 300
/// putaran 103 MB. Kini muat 64 MiB; dengan pemakaian ulang chunk dimatikan harus kehabisan.
#[test]
fn putaran_yang_meluap_chunk_tidak_menahan_chunk() {
    if lewati_tanpa_clang("putaran_yang_meluap_chunk_tidak_menahan_chunk") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\npub fn main() {\n    var n = 0\n    for i in 0..300 {\n        var a: []string = []\n        for j in 0..(700 + (i % 3) * 300) { a = a.push(str::repeat(\"q\", 900) + str(j)) }\n        n += len(a)\n    }\n    wok(n)\n}\n";
    let dir = dir_uji("chunk_luap");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let biner = dir.join("uji.bin");
    let k = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("--no-run").arg("-o").arg(&biner)
        .env("JRG_SOPAN", "1").output().unwrap();
    assert!(k.status.success(), "{}", String::from_utf8_lossy(&k.stderr));
    let jalan = |mati: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(&biner)
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
        if mati { c.env("JRG_ARENA_TANPA_PAKAI_ULANG", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    assert!(baru.status.success(), "harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    assert_eq!(String::from_utf8_lossy(&baru.stdout).trim(), "300000");
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa pemakaian ulang chunk program ini seharusnya melewati 64 MiB — instrumennya tidak membuktikan apa-apa:\n{}",
        String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1532 (AGI-20261217-02): produsen–konsumen channel 50 ribu pesan ±1 KB muat 64 MiB (dulu 96 MB); tanpa pemulihan
/// harus kehabisan, supaya tes ini bisa gagal.
#[test]
fn produsen_konsumen_channel_dipulihkan() {
    if lewati_tanpa_clang("produsen_konsumen_channel_dipulihkan") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\npub fn main() {\n    let pad = str::repeat(\"0123456789abcdef\", 60)\n    let ch = make_chan(string, 16)\n    let done = make_chan(int, 1)\n    spawn {\n        var total = 0\n        for i in 0..50000 {\n            let msg = <- ch\n            total += len(msg)\n        }\n        done <- total\n    }\n    for i in 0..50000 { ch <- (pad + str(i)) }\n    wok(\"chan_total:\", <- done)\n}\n";
    let dir = dir_uji("chan_arena");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let jalan = |tanpa: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(if tanpa { "mati.bin" } else { "baru.bin" }))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
        if tanpa { c.env("JRGC_TANPA_PULIH_ARENA", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    assert!(baru.status.success(), "dengan pemulihan arena harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    assert_eq!(String::from_utf8_lossy(&baru.stdout).trim(), "chan_total: 48238890");
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa pemulihan arena program ini seharusnya melewati 64 MiB — instrumennya tidak membuktikan apa-apa:\n{}",
        String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1537: loop yang menulis `var` modul berpenyangga (lewat fungsi) dipulihkan, `var`-nya diboyong. Dulu ditolak: ±100 MB
/// sampah untuk keadaan beberapa KB. Dengan `JRGC_TANPA_BOYONG_MODUL=1` harus kehabisan 64 MiB, supaya tes ini bisa gagal.
#[test]
fn loop_yang_menulis_var_modul_dipulihkan() {
    if lewati_tanpa_clang("loop_yang_menulis_var_modul_dipulihkan") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\nvar LOG = \"awal\"\nvar KAS = {\"a\": \"0\"}\nvar DAFTAR = [\"x\"]\nfn catat(i: int) {\n    LOG = \"log \" + str(i) + str::repeat(\"y\", 1000)\n    KAS[\"k\" + str(i % 50)] = str::repeat(\"v\", i % 90)\n    if i % 100 == 0 { DAFTAR = arr::push(DAFTAR, \"d\" + str(i)) }\n    if len(DAFTAR) > 30 { DAFTAR = [\"ulang\"] }\n}\npub fn main() {\n    for i in 0..100000 { catat(i) }\n    wok(LOG[0:9], len(KAS), KAS[\"k7\"], len(DAFTAR))\n}\n";
    let dir = dir_uji("modul_arena");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let jalan = |tanpa: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(if tanpa { "mati.bin" } else { "baru.bin" }))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
        if tanpa { c.env("JRGC_TANPA_BOYONG_MODUL", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    assert!(baru.status.success(), "dengan pemboyongan `var` modul harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    assert_eq!(String::from_utf8_lossy(&baru.stdout).trim(), format!("log 99999 51 {} 11", "v".repeat(57)));
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa pemboyongan program ini seharusnya melewati 64 MiB — instrumennya tidak membuktikan apa-apa:\n{}",
        String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1543: loop yang tiap putarannya membuat pekerja dan channel dipulihkan di putaran yang ujungnya tanpa goroutine hidup.
#[test]
fn loop_berpekerja_goroutine_dipulihkan() {
    if lewati_tanpa_clang("loop_berpekerja_goroutine_dipulihkan") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\n// pekerja per putaran, keadaan pembawa bertambah\nstruct G { pub nama: string, pub n: int }\nfn sidik(t: string) -> int { var h = 5381\n    for _, c in str::bytes(t) { h = (h * 33 + int(c)) % 1000000007 }\n    return h }\nfn paralel(xs: []G, p: int) -> int {\n    let kerja = make_chan(string, 8)\n    let hasil = make_chan(int, 8)\n    for _ in 0..p { spawn { var n = 0\n        while true { let t = <-kerja\n            if t == \"\" { break }\n            n = (n + sidik(t)) % 1000000007 }\n        hasil <- n } }\n    for _, g in xs { kerja <- \"${g.nama}:${g.n}\" + str::repeat(\"x\", 300) + str(g.n) }\n    for _ in 0..p { kerja <- \"\" }\n    var j = 0\n    for _ in 0..p { j = (j + <-hasil) % 1000000007 }\n    return j\n}\npub fn main() {\n    var xs: []G = []\n    for i in 0..20 { xs += [G { nama: \"b\" + str(i), n: i }] }\n    var log: []string = []\n    var tot = 0\n    for h in 0..4000 {\n        let k = h % 20\n        xs[k] = G { nama: \"b\" + str(h), n: xs[k].n + 1 }\n        let s = paralel(xs, 4)\n        tot = (tot + s) % 1000000007\n        if h % 500 == 0 { log += [str(h) + \":\" + str(s)] }\n    }\n    wok(tot, log, xs[3].nama, xs[19].n)\n}\n";
    let dir = dir_uji("sepi_arena");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let jalan = |tanpa: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(if tanpa { "mati.bin" } else { "baru.bin" }))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
        if tanpa { c.env("JRGC_TANPA_PULIH_ARENA", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    assert!(baru.status.success(), "loop berpekerja harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    let vm = acuan().arg(&file).arg("--vm").env("JRG_SOPAN", "1").output().unwrap();
    assert_eq!(String::from_utf8_lossy(&baru.stdout), String::from_utf8_lossy(&vm.stdout));
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa pemulihan program ini seharusnya melewati 64 MiB — instrumennya tidak membuktikan apa-apa:\n{}",
        String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Channel, `Future`, `tangkap`, method `Atomic` dan panggilan lewat field di loop (#1546): dulu loopnya tidak pernah
/// dipulihkan, 0,25 KB per putaran. Mode racun: penunjuk ke arena yang sudah dipulihkan terbaca sebagai sampah.
#[test]
fn loop_bertugas_dan_lewat_field_dipulihkan() {
    if lewati_tanpa_clang("loop_bertugas_dan_lewat_field_dipulihkan") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = r#"package main
struct S { pub nama: string, pub f: fn(int) -> string }
pub fn main() {
    let n = 300000
    let a = Atomic::new(0)
    for i in 0..n { let c = make_chan(int, 1)
        spawn { c <- i }
        a.add(<-c) }
    var t = 0
    for i in 0..n { let f = Future::new(|x| x + 1, i)
        let s: int = future::await(f)
        t = t + s }
    var u = 0
    for i in 0..n { match tangkap(|| { if i % 2 == 0 { panik("rusak " + str(i)) }
            return i }) { Ok(v) => { u = u + v } Err(g) => { u = u + len(g.pesan) } } }
    var w = 0
    for i in 0..n { let k = str(i)
        let s = S { nama: k, f: |x| k + str(x) }
        w = w + len((s.f)(i)) }
    wok(a.get(), t, u, w)
}
"#;
    let dir = dir_uji("tugas_arena");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let jalan = |tanpa: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(if tanpa { "mati.bin" } else { "baru.bin" }))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
        if tanpa { c.env("JRGC_TANPA_PULIH_ARENA", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    assert!(baru.status.success(), "loop bertugas harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    assert_eq!(String::from_utf8_lossy(&baru.stdout).trim(), "44999850000 45000150000 22501744445 3377780");
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa pemulihan program ini seharusnya melewati 64 MiB — instrumennya tidak membuktikan apa-apa:\n{}",
        String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1542: program bergaya biasa — `?` dan `b.push(x)` di fungsi yang dipanggil loop, enum berisi larik sebagai argumen method
/// — dipulihkan tiap putaran. Satu saja yang tak dikenali penjaga menahan seluruh sampah loop pemanggilnya.
#[test]
fn loop_bergaya_biasa_dipulihkan() {
    if lewati_tanpa_clang("loop_bergaya_biasa_dipulihkan") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\nstruct R { pub k: string }\nenum K { M(string), S([]R) }\nstruct Q { pub m: int }\nimpl Q { pub fn terima(self, k: K) -> Q { match k { K::M(_) => {}, K::S(p) => { self.m += len(p) } }\n    return self } }\nfn h(i: int) -> Result<int, string> { if i < 0 { return Err(\"n\") }\n    return Ok(i % 3) }\nfn tanya(i: int) -> Result<int, string> { let r = h(i)?\n    return Ok(r) }\nfn opsi(i: int) -> Option<int> { if i < 0 { return None }\n    return Some(1) }\nfn tanya2(i: int) -> Option<int> { let r = opsi(i)?\n    return Some(r) }\nfn dorong(n: int) -> []string { var b: []string = []\n    for i in 0..n { b = b.push(\"k\" + str(i)) }\n    return b }\npub fn main() {\n    var t = 0\n    for i in 0..200000 { t += len(str::repeat(\"ab\", 200 + i % 3)) % 2 + tanya(i).unwrap() }\n    for i in 0..200000 { t += len(str::repeat(\"ab\", 200 + i % 3)) % 2 + tanya2(i).unwrap() }\n    for i in 0..200000 { t += len(dorong(5)) }\n    var q = Q { m: 0 }\n    for i in 0..600000 { q = q.terima(K::S([R { k: \"a\" }, R { k: \"b\" }, R { k: \"c\" }, R { k: \"d\" }, R { k: \"e\" }, R { k: \"f\" }])) }\n    wok(t, q.m)\n}\n";
    let dir = dir_uji("biasa_arena");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let out = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join("uji.bin"))
        .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "48").env("JRG_ARENA_RACUN", "1").output().unwrap();
    assert!(out.status.success(), "harus muat 48 MiB:\n{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "1399999 3600000");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1539: menangkap galat dalam bahasa Inggris tidak membayar satu pencarian teks per pola terjemahan. Pembandingnya biner
/// yang sama dalam bahasa Indonesia (tanpa terjemahan): dulu ±50 kali lipat, kini ±1,5.
#[test]
fn menangkap_galat_berbahasa_inggris_tidak_mahal() {
    if lewati_tanpa_clang("menangkap_galat_berbahasa_inggris_tidak_mahal") { return; }
    let src = "package main\npub fn main() {\n    var t = 0\n    for i in 0..20000 { match tangkap(|| panik(\"salah \" + str(i))) { Ok(_) => {}, Err(g) => { t = t + len(g.pesan) } } }\n    wok(t)\n}\n";
    let dir = dir_uji("tangkap_en");
    let bin = bangun_llvm(&dir, "t", src).expect("program tidak terkompilasi di LLVM");
    let ukur = |bahasa: &str| (0..3).map(|_| {
        let awal = std::time::Instant::now();
        let out = Command::new(&bin).env("JRG_BAHASA", bahasa).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "208890");
        awal.elapsed().as_secs_f64()
    }).fold(f64::MAX, f64::min);
    let (id, en) = (ukur("id"), ukur("en"));
    assert!(en < id * 8.0, "galat berbahasa Inggris {:.3} s lawan Indonesia {:.3} s", en, id);
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1527 (AGI-20261217-01): loop yang memanggil builtin jembatan mini (`url::parse`) dipulihkan — dulu tidak pernah,
/// 30 ribu putaran 269 MB lawan VM 15 MB. Tanpa pemulihan harus kehabisan 64 MiB, supaya tes ini bisa gagal.
#[test]
fn loop_jembatan_mini_dipulihkan() {
    if lewati_tanpa_clang("loop_jembatan_mini_dipulihkan") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\npub fn main() {\n    let pad = str::repeat(\"x\", 1000)\n    var total = 0\n    for i in 0..30000 {\n        let r = url::parse(\"https://h\" + str(i % 97) + \".example.com/p/\" + str(i) + \"?q=\" + pad).unwrap_or(dict {})\n        total += len(str(r[\"host\"]))\n    }\n    wok(total)\n}\n";
    let dir = dir_uji("mini_arena");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let jalan = |tanpa: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(if tanpa { "mati.bin" } else { "baru.bin" }))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
        if tanpa { c.env("JRGC_TANPA_PULIH_ARENA", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    assert!(baru.status.success(), "dengan pemulihan arena harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    assert_eq!(String::from_utf8_lossy(&baru.stdout).trim(), "446900");
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa pemulihan arena program ini seharusnya melewati 64 MiB — instrumennya tidak membuktikan apa-apa:\n{}",
        String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// E3 "dua arena" (#1378): loop yang memanggil `canvas::` tiap putaran dipulihkan; keadaan kanvas (judul yang diganti tiap
/// putaran) tinggal di `malloc`, jadi tetap utuh di bawah `JRG_ARENA_RACUN=1`. Tanpa pemulihan harus kehabisan 64 MiB.
#[test]
fn loop_kanvas_dipulihkan() {
    if lewati_tanpa_clang("loop_kanvas_dipulihkan") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\npub fn main() {\n    let c = Canvas::new(8, 8, \"uji\", \"polos\")\n    var n = 0\n    for i in 0..1500000 {\n        canvas::set_title(c, \"bingkai \" + str(i % 1000) + \"/\" + str(i))\n        c.draw_text(0, 0, \"skor \" + str(i), 0xffffff)\n        if canvas::update(c) { n = n + canvas::width(c) }\n    }\n    wok(n, c)\n}\n";
    let dir = dir_uji("kanvas_arena");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let jalan = |tanpa: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(if tanpa { "mati.bin" } else { "baru.bin" }))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
        if tanpa { c.env("JRGC_TANPA_PULIH_ARENA", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    assert!(baru.status.success(), "dengan pemulihan arena harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    // Acuan (interpreter) untuk 3 putaran: `24 <Canvas 8x8 'bingkai 2/2'>`; di sini dipatok untuk 1,5 juta.
    assert_eq!(String::from_utf8_lossy(&baru.stdout).trim(), "12000000 <Canvas 8x8 'bingkai 999/1499999'>");
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa pemulihan arena program ini seharusnya melewati 64 MiB — instrumennya tidak membuktikan apa-apa:\n{}",
        String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// E3 tahap 2 (#1379): pembawa berisi nilai fungsi, dipanggil lewat nilainya di badan yang dipulihkan (penjaga tingkat
/// program), dan fungsi modul (`hitung::ukur`) diperiksa di unitnya. Dua juta putaran muat 64 MiB; tanpa evakuasi pembawa
/// kehabisan.
#[test]
fn loop_nilai_fungsi_dipulihkan() {
    if lewati_tanpa_clang("loop_nilai_fungsi_dipulihkan") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\nimport \"bantu/hitung\"\nstruct G { pub n: int, pub teks: string, pub f: fn(int, string) -> string }\nfn langkah(i: int, s: string) -> string { return str::repeat(\"ab\", 24) + str(i % 97) + \":\" + str(len(s) % 10) }\nfn jalan(g: G, k: int) -> G {\n    var h = g\n    let f = h.f\n    for i in 0..k {\n        h.teks = f(i, h.teks)\n        h.n = h.n + hitung::ukur(h.teks)\n    }\n    return h\n}\npub fn main() {\n    let g = jalan(G { n: 0, teks: \"\", f: langkah }, 2000000)\n    wok(g.n, g.teks)\n}\n";
    let dir = dir_uji("nilai_fungsi_arena");
    std::fs::create_dir_all(dir.join("bantu")).unwrap();
    std::fs::write(dir.join("bantu/hitung.jrg"), "package hitung\npub fn ukur(s: string) -> int { return len(s) % 5 }\n").unwrap();
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let jalan = |tanpa: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(if tanpa { "mati.bin" } else { "baru.bin" }))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
        if tanpa { c.env("JRGC_TANPA_PEMBAWA", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    assert!(baru.status.success(), "dengan evakuasi pembawa harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    // Acuan (`--vm`, 5,7 s): dipatok supaya tes ini tidak membayar dua juta putaran di interpreter.
    assert_eq!(String::from_utf8_lossy(&baru.stdout).trim(), "3793810 abababababababababababababababababababababababab53:2");
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa evakuasi pembawa program ini seharusnya melewati 64 MiB — instrumennya tidak membuktikan apa-apa:\n{}",
        String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1592: closure lokal yang menulis tangkapannya dan cuma dipanggil langsung (`tambah(i)`) — larik, teks, dict dan field yang
/// ditulisnya dibawa loop pemanggilnya. Dulu satu closure seperti ini membuat tiap putaran menumpuk (636 MB di 800 ribu).
#[test]
fn loop_closure_penulis_dipulihkan() {
    if lewati_tanpa_clang("loop_closure_penulis_dipulihkan") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\nstruct T { pub nama: string, pub isi: []string }\npub fn main() {\n    var isi: []string = []\n    var log = \"\"\n    var peta = {\"a\": \"0\"}\n    var t = T { nama: \"\", isi: [] }\n    let catat = |x: int| {\n        isi = isi + [\"s\" + str(x)]\n        if len(isi) > 50 { isi = isi[40:] }\n        log = \"b\" + str(x) + str::repeat(\"z\", 40)\n        peta[\"k\" + str(x % 9)] = \"v\" + str(x)\n        t.nama = \"n\" + str(x)\n        t.isi = arr::push(t.isi, log)\n        if len(t.isi) > 9 { t.isi = [] }\n    }\n    var jumlah = 0\n    for i in 0..400000 { catat(i); jumlah += len(isi) + len(log) }\n    wok(jumlah, isi[0], isi[len(isi) - 1], log, peta, t.nama, len(t.isi))\n}\n";
    let dir = dir_uji("closure_penulis_arena");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let jalan = |tanpa: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(if tanpa { "mati.bin" } else { "baru.bin" }))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
        if tanpa { c.env("JRGC_TANPA_PEMBAWA", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    assert!(baru.status.success(), "dengan evakuasi pembawa harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    let acuan = Command::new(jrgc()).arg(&file).arg("--vm").env("JRG_SOPAN", "1").output().unwrap();
    assert!(acuan.status.success());
    assert_eq!(String::from_utf8_lossy(&baru.stdout), String::from_utf8_lossy(&acuan.stdout));
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa evakuasi pembawa program ini seharusnya melewati 64 MiB — instrumennya tidak membuktikan apa-apa:\n{}",
        String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1593: `xs.each(|x| { total = .. })` dan syarat `while len(str(i) + ..) < 9` dulu menumpuk sampah tiap putaran.
#[test]
fn loop_argumen_penulis_dan_syarat_dipulihkan() {
    if lewati_tanpa_clang("loop_argumen_penulis_dan_syarat_dipulihkan") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let dir = dir_uji("argumen_penulis_arena");
    for (nama, badan) in [
        ("each", "let xs = [1, 2, 3, 4]\n var total = 0\n var teks = \"\"\n for i in 0..400000 { xs.each(|x| {\n teks = str::repeat(\"z\", 40) + str(x + i)\n total += len(teks) }) }\n wok(total, teks)"),
        ("while", "var i = 0\n while len(str::repeat(\"z\", 60) + str(i)) < 99 && i < 1500000 { i += 1 }\n wok(i)"),
        ("for", "var n = 0\n for i := 0; len(str::repeat(\"z\", 60) + str(i)) < 67; i += 1 { n += 1 }\n wok(n)"),
    ] {
        let file = dir.join(format!("{}.jrg", nama));
        std::fs::write(&file, format!("package main\npub fn main() {{\n {}\n}}\n", badan)).unwrap();
        let jalan = |tanpa: bool| {
            let mut c = Command::new(jrgc());
            c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(format!("{}{}.bin", nama, tanpa)))
                .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
            if tanpa { c.env("JRGC_TANPA_PULIH_ARENA", "1"); }
            c.output().unwrap()
        };
        let baru = jalan(false);
        assert!(baru.status.success(), "{}: harus muat 64 MiB:\n{}", nama, String::from_utf8_lossy(&baru.stderr));
        let vm = Command::new(jrgc()).arg(&file).arg("--vm").env("JRG_SOPAN", "1").output().unwrap();
        assert_eq!(String::from_utf8_lossy(&baru.stdout), String::from_utf8_lossy(&vm.stdout), "{}", nama);
        let mati = jalan(true);
        assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
            "{}: tanpa pemulihan seharusnya melewati 64 MiB:\n{}", nama, String::from_utf8_lossy(&mati.stderr));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1596: closure penulis di `tangkap` atau yang dibuat di badan loop, langkah `for` yang membuat teks, dan kotak `i` yang
/// tertangkap closure dulu menumpuk tiap putaran.
#[test]
fn loop_tangkap_penulis_dan_langkah_dipulihkan() {
    if lewati_tanpa_clang("loop_tangkap_penulis_dan_langkah_dipulihkan") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let dir = dir_uji("tangkap_penulis_arena");
    for (nama, badan) in [
        ("tangkap", "var total = 0\n var teks = \"\"\n var gagal = 0\n for i in 0..400000 {\n match tangkap(|| {\n for j in 0..3 { teks = str::repeat(\"z\", 30) + str(i + j)\n if i % 5 == 0 && j == 1 { panik(\"rusak \" + teks) } }\n total += len(teks) }) { Ok(_) => {} Err(g) => { gagal += len(g.pesan) } } }\n wok(total, teks, gagal)"),
        ("closure_di_loop", "var total = 0\n var teks = \"\"\n for i in 0..800000 {\n let catat = |x: int| { teks = str::repeat(\"z\", 40) + str(x + i)\n total += len(teks) }\n catat(i)\n catat(1) }\n wok(total, teks)"),
        ("langkah", "var n = 0\n var s = \"\"\n for i := 0; i < 1500000; i += len(str::repeat(\"z\", 60) + str(i)) - len(str(i)) - 59 { n += 1 }\n for j := 0; j < 700000; s = str::repeat(\"y\", 60) + str(j) { j += 1 }\n wok(n, s)"),
        // #1599: `continue` menjalankan langkahnya dulu; dulu badan begini tidak dipulihkan.
        ("langkah_lanjut", "var n = 0\n var s = \"\"\n for i := 0; i < 1500000; i += len(str::repeat(\"z\", 60) + str(i)) - len(str(i)) - 59 {\n if i % 3 == 0 { continue }\n match i % 7 { 1 => { continue } _ => {} }\n for k := 0; k < 3; k += 1 { if k == 1 { continue }\n n += k }\n n += 1 }\n for j := 0; j < 700000; s = str::repeat(\"y\", 60) + str(j) { j += 1\n if j % 2 == 0 { continue }\n n += len(s) }\n wok(n, s)"),
        // #1604: `continue` berlabel dari loop dalam menjalankan langkah loop luar; `_ko`: selagi ada goroutine (wilayah pribadi).
        ("langkah_label", "var n = 0\n var s = \"\"\n 'luar: for i := 0; i < 1800000; s = str::repeat(\"y\", 60) + str(i) { i += 1\n for k in 0..3 { let t = str(k) + s\n n += len(t)\n if k == 1 && i % 4 != 0 { continue 'luar }\n while true { n += len(str(i))\n if i % 8 == 0 { continue 'luar }\n break } }\n n += len(s) }\n wok(n, s)"),
        ("langkah_label_ko", "var n = 0\n var s = \"\"\n let c = make_chan(int, 1)\n let d = make_chan(int, 1)\n spawn { let v = <- c\n d <- (v + 1) }\n 'luar: for i := 0; i < 1800000; s = str::repeat(\"y\", 60) + str(i) { i += 1\n for k in 0..3 { let t = str(k) + s\n n += len(t)\n if k == 1 && i % 4 != 0 { continue 'luar }\n while true { n += len(str(i))\n if i % 8 == 0 { continue 'luar }\n break } }\n n += len(s) }\n c <- n\n let z = <- d\n wok(z, n, s)"),
        ("kotak_i", "var t = 0\n for i in 0..9000000 { let f = |x: int| x + i\n t += f(1) }\n for i in 0..9000000 { t += i }\n wok(t)"),
        // #1597: closure yang jadi nilai (dioper, `move`, di larik) dan cuma menulis angka.
        ("dioper", "var t = 0\n let f = |x: int| { t = t + len(str::repeat(\"z\", 60) + str(x)) }\n for i in 0..1200000 { panggil(f, i) }\n wok(t)"),
        ("pindah", "var t = 0\n var s = 0\n let f = move |x: int| { t = t + len(str::repeat(\"z\", 60) + str(x))\n t }\n for i in 0..1200000 { s = f(i) }\n wok(s, t)"),
        ("dibuat_di_loop", "var t = 0\n var ada = false\n for i in 0..1200000 { panggil(|x: int| { t += len(str::repeat(\"z\", 60) + str(x))\n ada = !ada }, i) }\n wok(t, ada)"),
    ] {
        let file = dir.join(format!("{}.jrg", nama));
        std::fs::write(&file, format!("package main\nfn panggil(f: fn(int), x: int) {{ f(x) }}\npub fn main() {{\n {}\n}}\n", badan)).unwrap();
        let jalan = |tanpa: bool| {
            let mut c = Command::new(jrgc());
            c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(format!("{}{}.bin", nama, tanpa)))
                .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
            if tanpa { c.env("JRGC_TANPA_PULIH_ARENA", "1"); }
            c.output().unwrap()
        };
        let baru = jalan(false);
        assert!(baru.status.success(), "{}: harus muat 64 MiB:\n{}", nama, String::from_utf8_lossy(&baru.stderr));
        let vm = Command::new(jrgc()).arg(&file).arg("--vm").env("JRG_SOPAN", "1").output().unwrap();
        assert!(vm.status.success(), "{}", nama);
        assert_eq!(String::from_utf8_lossy(&baru.stdout), String::from_utf8_lossy(&vm.stdout), "{}", nama);
        let mati = jalan(true);
        assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
            "{}: tanpa pemulihan seharusnya melewati 64 MiB:\n{}", nama, String::from_utf8_lossy(&mati.stderr));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1602: closure baru yang disimpan membatalkan evakuasi. Salinan fase pertamanya dulu dilepas padahal pembawa sudah menunjuk ke sana,
/// dan loopnya tidak pernah dipulihkan lagi. `log` membesar supaya salinan berikutnya menimpa yang lama. Racun arena, 64 MiB.
#[test]
fn evakuasi_yang_batal_tidak_melepas_salinannya() {
    if lewati_tanpa_clang("evakuasi_yang_batal_tidak_melepas_salinannya") { return; }
    let src = "package main\npub fn main() {\n    var fs: []fn(int) -> string = []\n    var log: []string = []\n    var salah = 0\n    for i in 0..800000 {\n        log = log + [str::repeat(\"z\", 80) + str(i)]\n        if len(log) > 20 + i / 2000 { log = log[10:] }\n        if i % 100000 == 5 { let k = \"k\" + str(i)\n            fs = fs + [|x: int| k + str(x)] }\n        if len(log[0]) < 81 || len(log[0]) > 86 { salah += 1 }\n    }\n    wok(salah, len(fs), log)\n    for j, f in fs { wok(f(j)) }\n}\n";
    let dir = dir_uji("evak_batal");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let vm = Command::new(jrgc()).arg(&file).arg("--vm").env("JRG_SOPAN", "1").output().unwrap();
    assert!(vm.status.success(), "{}", String::from_utf8_lossy(&vm.stderr));
    let mut c = Command::new(jrgc());
    c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join("uji.bin")).env("JRG_SOPAN", "1").env("JRG_ARENA_RACUN", "1");
    if !std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) { c.env("JRGC_BATAS_MEMORI", "64"); }
    let llvm = c.output().unwrap();
    assert!(llvm.status.success(), "{}", String::from_utf8_lossy(&llvm.stderr));
    assert_eq!(String::from_utf8_lossy(&llvm.stdout), String::from_utf8_lossy(&vm.stdout));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Yang ikut dijalankan sebuah putaran tapi tidak tertulis sebagai panggilan biasa: indeks di TENGAH jalur tulisan (#1603), nilai
/// bawaan field, operator lewat `+=` dan prefix (#1605). Dulu teks `var` modul yang ditulisnya menunjuk arena yang sudah dipulihkan.
#[test]
fn panggilan_tersirat_di_loop_diperiksa() {
    if lewati_tanpa_clang("panggilan_tersirat_di_loop_diperiksa") { return; }
    let dir = dir_uji("panggilan_tersirat");
    let mut salah = Vec::new();
    for (nama, src) in [
        ("indeks_tengah", r#"package main
struct P { pub y: string }
var S: string = "awal"
var N = 0
fn catat(i: int) -> int { S = str::repeat("q", 60) + str(i)
    return i % 2 }
fn lewat_fungsi(i: int) -> int {
    var x = [P { y: "a" }, P { y: "b" }]
    x[catat(i)].y = "w" + str(i)
    return len(x[0].y) + len(x[1].y)
}
pub fn main() {
    var salah = 0
    for i in 0..3000 {
        if i > 0 && S != str::repeat("q", 60) + str(i - 1) { salah += 1 }
        var x = [P { y: "a" }, P { y: "b" }]
        x[catat(i)].y = str::repeat("v", 30) + str(i)
        N += len(x[i % 2].y)
    }
    wok(salah, N, S)
    for i in 0..3000 {
        if i > 0 && S != str::repeat("q", 60) + str(i - 1) { salah += 1 }
        N += lewat_fungsi(i)
    }
    wok(salah, N, S)
}
"#),
        ("bawaan_field", r#"package main
var S: string = "awal"
fn catat(i: int) -> int { S = str::repeat("q", 60) + str(i)
    return i }
struct P { pub a: int = catat(7), pub b: int }
pub fn main() {
    var salah = 0
    var n = 0

    for i in 0..3000 {
        if i > 0 && len(S) != 61 { salah += 1 }
        let t = str::repeat("v", 40) + str(i)
        n += len(t)
        let p = P { b: i }
 n += p.a + p.b
    }
    wok(salah, n, S)
}
"#),
        ("op_tugas", r#"package main
var S: string = "awal"
fn catat(i: int) -> int { S = str::repeat("q", 60) + str(i)
    return i }
struct P { pub a: int }
impl P { fn add(self, o: P) -> P { catat(7)
 return P { a: self.a + o.a } } }
pub fn main() {
    var n = 0
    var k = P { a: 0 }
    for i in 0..3000 {
        let t = str::repeat("v", 40)
        n += len(t)
        k += P { a: i }
        n += k.a
    }
    wok(n, S)
}
"#),
        ("prefix", r#"package main
var S: string = "awal"
fn catat(i: int) -> int { S = str::repeat("q", 60) + str(i)
    return i }
struct P { pub a: int }
impl P { fn neg(self) -> P { catat(7)
 return P { a: 0 - self.a } } }
pub fn main() {
    var n = 0

    for i in 0..3000 {
        let t = str::repeat("v", 40)
        n += len(t)
        let p = P { a: i }
        let q = -p
        n += q.a
    }
    wok(n, S)
}
"#),
        ("bawaan_bersarang", r#"package main
struct X { pub d: dict<string, int> = dict { a: 1 }, pub t: string = str(len("abc")), pub y: Y = Y { } }
struct Y { pub n: int = len(str(12)), pub z: []Y = [] }
pub fn main() {
    var n = 0
    for i in 0..3000 {
        let x = X { t: str::repeat("v", 40) + str(i) }
        n += len(x.t) + x.y.n + len(x.d)
        let y = X { }
        n += len(y.t)
    }
    wok(n)
}
"#),
    ] {
        let file = dir.join(format!("{}.jrg", nama));
        std::fs::write(&file, src).unwrap();
        let vm = Command::new(jrgc()).arg(&file).arg("--vm").env("JRG_SOPAN", "1").output().unwrap();
        assert!(vm.status.success(), "{}: {}", nama, String::from_utf8_lossy(&vm.stderr));
        let llvm = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(format!("{}.bin", nama)))
            .env("JRG_SOPAN", "1").env("JRG_ARENA_RACUN", "1").output().unwrap();
        if llvm.stdout != vm.stdout {
            salah.push(format!("{}: LLVM {:?} VM {:?}\n{}", nama, String::from_utf8_lossy(&llvm.stdout),
                String::from_utf8_lossy(&vm.stdout), String::from_utf8_lossy(&llvm.stderr)));
        }
    }
    assert!(salah.is_empty(), "{}", salah.join("\n"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1601: closure yang jadi nilai dan menulis tangkapan berpenyangga: kotaknya diboyong seperti `var` modul. Muat 64 MiB di bawah
/// racun arena; dengan `JRGC_TANPA_BOYONG_SEL=1` harus kehabisan, supaya tiap kasus bisa gagal.
#[test]
fn loop_closure_penulis_berpenyangga_diboyong() {
    if lewati_tanpa_clang("loop_closure_penulis_berpenyangga_diboyong") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let dir = dir_uji("sel_arena");
    let z = "str::repeat(\"z\", 60)";
    for (nama, badan) in [
        ("teks", "var s = \"\"\n let f = |x: int| { s = Z + str(x) }\n for i in 0..1200000 { panggil(f, i) }\n wok(s)"),
        ("larik", "var xs: []string = []\n let f = |x: int| { xs = xs + [Z + str(x)]\n if len(xs) > 50 { xs = xs[40:] } }\n for i in 0..1000000 { panggil(f, i) }\n wok(xs)"),
        ("struct_dict", "var r = Rekam { nama: \"\", isi: {\"a\": \"0\"}, n: 0 }\n let f = |x: int| { r.nama = Z + str(x)\n r.isi[\"k\" + str(x % 9)] = str(x)\n r.n += 1 }\n for i in 0..1000000 { panggil(f, i) }\n wok(r.nama, r.n, r.isi)"),
        ("pindah", "var s = \"\"\n var akhir = \"\"\n let f = move |x: int| { s = Z + str(x)\n s }\n for i in 0..1200000 { akhir = f(i) }\n wok(s, akhir)"),
        ("dibuat_di_loop", "var s = \"\"\n for i in 0..1200000 { panggil(|x: int| { s = Z + str(x + i) }, i) }\n wok(s)"),
        ("ganti_jenis", "var s = 0\n let f = |x: int| { if x % 3 == 0 { s = x } else { s = Z + str(x) } }\n for i in 0..1200000 { panggil(f, i) }\n wok(s)"),
        ("loop_di_penerima", "var s = \"\"\n var n = 0\n ulang(1200000, |x: int| { s = Z + str(x)\n n += len(s) })\n wok(s, n)"),
        // Kotak lahir di putaran loop dalam dan di fungsi yang dipanggil: rantainya harus ikut dipotong.
        ("bersarang", "var s = \"\"\n let f = |x: int| { s = Z + str(x) }\n for i in 0..400 { ulang(3000, f)\n for j in 0..5 { let t = kotak_sendiri(j)\n if len(t) != 61 { wok(\"salah\", t) } }\n s = s + str(i) }\n wok(s)"),
        ("kotak_di_putaran", "var s = \"awal\"\n let f = |x: int| { s = kotak_sendiri(x % 10) + str(x) }\n for i in 0..600000 { panggil(f, i) }\n wok(s)"),
        ("langsung_dan_nilai", "var xs: []int = []\n var n = 0\n let f = |x: int| { xs = xs + [x] }\n for i in 0..600000 { f(i)\n xs = xs + [i]\n panggil(f, i)\n if len(xs) > 90 { n += len(xs)\n xs = xs[80:] }\n let t = Z + str(i)\n n += len(t) }\n wok(xs, n)"),
    ] {
        let file = dir.join(format!("{}.jrg", nama));
        std::fs::write(&file, format!("package main\nstruct Rekam {{ pub nama: string, pub isi: dict<string, string>, pub n: int }}\n\
            fn panggil(f: fn(int), x: int) {{ f(x) }}\nfn ulang(n: int, f: fn(int)) {{ for i in 0..n {{ f(i) }} }}\n\
            fn kotak_sendiri(x: int) -> string {{ var t = \"\"\n let g = |y: int| {{ t = {} + str(y) }}\n panggil(g, x)\n return t }}\n\
            pub fn main() {{\n {}\n}}\n", z, badan.replace('Z', z))).unwrap();
        let jalan = |tanpa: bool| {
            let mut c = Command::new(jrgc());
            c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(format!("{}{}.bin", nama, tanpa)))
                .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
            if tanpa { c.env("JRGC_TANPA_BOYONG_SEL", "1"); }
            c.output().unwrap()
        };
        let baru = jalan(false);
        assert!(baru.status.success(), "{}: harus muat 64 MiB:\n{}", nama, String::from_utf8_lossy(&baru.stderr));
        let vm = Command::new(jrgc()).arg(&file).arg("--vm").env("JRG_SOPAN", "1").output().unwrap();
        assert!(vm.status.success(), "{}:\n{}", nama, String::from_utf8_lossy(&vm.stderr));
        assert_eq!(String::from_utf8_lossy(&baru.stdout), String::from_utf8_lossy(&vm.stdout), "{}", nama);
        let mati = jalan(true);
        assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
            "{}: tanpa pemboyongan seharusnya melewati 64 MiB:\n{}", nama, String::from_utf8_lossy(&mati.stderr));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1606: pemboyongan yang sama di program bergoroutine dan ber-`tangkap`: tiap arena (bersama atau wilayah pribadi) punya rantai
/// kotaknya sendiri, dan yang masih dipakai korutin lain tidak ikut dipangkas. `datar`: harus melewati batas tanpa pemboyongan.
#[test]
fn loop_closure_penulis_di_korutin_diboyong() {
    if lewati_tanpa_clang("loop_closure_penulis_di_korutin_diboyong") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let dir = dir_uji("sel_korutin");
    let z = "str::repeat(\"z\", 60)";
    let mut gagal: Vec<String> = Vec::new();
    for (nama, datar, badan) in [
        ("latar_menunggu", true, "let henti = make_chan(int, 0)\n let beres = make_chan(int, 0)\n spawn { let x = <-henti\n beres <- x + 1 }\n var s = \"\"\n let f = |x: int| { s = Z + str(x) }\n for i in 0..1200000 { panggil(f, i) }\n henti <- 4\n wok(s, <-beres)"),
        ("di_goroutine", true, "let hasil = make_chan(string, 0)\n spawn { var s = \"\"\n let f = |x: int| { s = Z + str(x) }\n for i in 0..1200000 { panggil(f, i) }\n hasil <- s }\n wok(<-hasil)"),
        // Yang bergiliran tiap putaran masih menahan isi lamanya (antrean-fase.md), jadi dua ini cuma memeriksa jawabannya.
        ("bergantian", false, "let maju = make_chan(int, 0)\n let balik = make_chan(int, 0)\n spawn { var xs: []string = []\n let g = |x: int| { xs = xs + [str::repeat(\"y\", 400) + str(x)]\n if len(xs) > 5 { xs = xs[4:] } }\n for i in 0..20000 { let x = <-maju\n balik <- x\n panggil(g, x) }\n balik <- len(xs[0]) }\n var s = \"\"\n var n = 0\n let f = |x: int| { s = str::repeat(\"z\", 400) + str(x) }\n for i in 0..20000 { maju <- i\n n += <-balik\n panggil(f, i) }\n wok(s, n, <-balik)"),
        ("kotak_bersama", false, "let maju = make_chan(int, 0)\n let balik = make_chan(int, 0)\n var s = \"\"\n let f = |x: int| { s = str::repeat(\"z\", 400) + str(x) }\n spawn { for i in 0..20000 { let x = <-maju\n panggil(f, x * 2)\n balik <- x } }\n var n = 0\n for i in 0..20000 { maju <- i\n n += <-balik\n if len(s) < 401 { wok(\"salah\", s) }\n panggil(f, i) }\n wok(s, n)"),
        ("tangkap", true, "var s = \"\"\n var gagal = 0\n let f = |x: int| { s = str::repeat(\"z\", 600) + str(x)\n if x % 5 == 2 { panik(\"p\") } }\n for i in 0..200000 { let r = tangkap(|| panggil(f, i))\n if r.is_err() { gagal += 1 } }\n wok(s, gagal)"),
        ("tangkap_lalu_loop", false, "var s = \"\"\n let f = |x: int| { s = Z + str(x) }\n let r = tangkap(|| { for i in 0..1200000 { panggil(f, i) }\n s + \"!\" })\n wok(r, s)"),
        ("tugas", true, "var s = \"\"\n let f = |x: int| { s = str::repeat(\"z\", 600) + str(x) }\n for i in 0..200000 { let t = Future::new(|| { panggil(f, i)\n i })\n if future::await(t) != i || len(s) < 601 { wok(\"salah\", i) } }\n wok(s)"),
        // Kotak lahir di wilayah pribadi: yang dikembalikan dari tengah putaran harus tetap terboyong sesudahnya.
        ("lolos_dari_wilayah", false, "let hasil = make_chan(string, 0)\n spawn { let g = cari(9)\n var s = \"\"\n let f = |x: int| { s = g(x) + str(x) }\n for i in 0..60000 { panggil(f, i)\n let t = kotak_sendiri(i % 10)\n if len(t) != 61 || len(g(i)) > 9 { wok(\"salah\", i) } }\n hasil <- s + g(3) }\n wok(<-hasil)"),
        // Enam saja: `--vm` memakai satu thread OS per goroutine, dan 20 sekaligus ditolak sistem saat suite ramai.
        ("banyak_goroutine", false, "let hasil = make_chan(string, 0)\n for k in 0..6 { spawn { var s = \"k\"\n let f = |x: int| { s = s + str(x)\n if len(s) > 90 { s = s[60:] } }\n for i in 0..3000 { panggil(f, i)\n let t = kotak_sendiri(i % 10)\n if len(t) != 61 { wok(\"salah\", t) }\n if i % 100 == k { time::sleep_ms(0) } }\n hasil <- s } }\n var n = 0\n for k in 0..6 { let r = <-hasil\n n += len(r) }\n wok(n)"),
    ] {
        let file = dir.join(format!("{}.jrg", nama));
        std::fs::write(&file, format!("package main\nfn panggil(f: fn(int), x: int) {{ f(x) }}\n\
            fn kotak_sendiri(x: int) -> string {{ var t = \"\"\n let g = |y: int| {{ t = {} + str(y) }}\n panggil(g, x)\n return t }}\n\
            fn cari(n: int) -> fn(int) -> string {{ for i in 0..n {{ var t = \"b\" + str(i)\n let g = |x: int| {{ t = t[0:2] + str(x)\n t }}\n\
            if i == 5 {{ return g }} }}\n return |x: int| str(x) }}\n\
            pub fn main() {{\n {}\n}}\n", z, badan.replace('Z', z))).unwrap();
        let jalan = |tanpa: bool| {
            let mut c = Command::new(jrgc());
            c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(format!("{}{}.bin", nama, tanpa)))
                .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
            if tanpa { c.env("JRGC_TANPA_BOYONG_SEL", "1"); }
            c.output().unwrap()
        };
        let baru = jalan(false);
        if !baru.status.success() { gagal.push(format!("{}: harus muat 64 MiB:\n{}", nama, String::from_utf8_lossy(&baru.stderr))); continue; }
        let vm = Command::new(jrgc()).arg(&file).arg("--vm").env("JRG_SOPAN", "1").output().unwrap();
        assert!(vm.status.success(), "{}:\n{}", nama, String::from_utf8_lossy(&vm.stderr));
        if baru.stdout != vm.stdout {
            gagal.push(format!("{}: {} lawan {}", nama, String::from_utf8_lossy(&baru.stdout), String::from_utf8_lossy(&vm.stdout)));
        }
        if !datar { continue; }
        let mati = jalan(true);
        if mati.status.success() || !String::from_utf8_lossy(&mati.stderr).contains("memori habis") {
            gagal.push(format!("{}: tanpa pemboyongan seharusnya melewati 64 MiB:\n{}", nama, String::from_utf8_lossy(&mati.stderr)));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(gagal.is_empty(), "{}", gagal.join("\n"));
}

/// #1597: closure yang jadi nilai dan menulis tangkapan BUKAN skalar menitipkan penunjuk arena, jadi dugaan skalar penjaga wajib
/// dibatalkan. Tiap kasus satu program, karena satu closure begitu mengubah aturan seluruh program.
#[test]
fn dugaan_skalar_penjaga_dibatalkan() {
    if lewati_tanpa_clang("dugaan_skalar_penjaga_dibatalkan") { return; }
    let dir = dir_uji("duga_skalar_arena");
    for (nama, atas, badan) in [
        ("dioper", "", "var s = \"\"\n let f = |x: int| { s = \"isi\" + str(x) }\n for i in 0..9 { panggil(f, i)\n let z = str::repeat(\"q\", 9)\n wok(s, z) }\n wok(s)"),
        ("pindah", "", "var s = \"\"\n let f = move |x: int| { s = s + str(x)\n s }\n for i in 0..9 { wok(f(i), str::repeat(\"q\", 9)) }\n wok(f(9))"),
        ("ganti_jenis", "", "var s = 0\n let f = |x: int| { s = \"isi\" + str(x) }\n for i in 0..9 { panggil(f, i)\n let z = str::repeat(\"q\", 9)\n wok(s, z) }\n wok(s)"),
        ("bersarang", "", "var s = \"\"\n let f = |x: int| { let g = |y: int| { s = \"isi\" + str(y) }\n panggil(g, x + 1) }\n for i in 0..9 { panggil(f, i)\n let z = str::repeat(\"q\", 9)\n wok(s, z) }\n wok(s)"),
        ("senama_var_modul", "var s = 0", "wok(s)\n var s = \"\"\n let f = |x: int| { s = \"isi\" + str(x) }\n for i in 0..9 { panggil(f, i)\n let z = str::repeat(\"q\", 9)\n wok(s, z) }\n wok(s)"),
        // Closure yang disimpan melewati putaran membatalkan pemboyongan; kotaknya tetap harus hidup.
        ("disimpan", "fn buat(i: int) -> fn(int) -> string { var t = \"b\" + str(i)\n return |x: int| { t = t[0:2] + str(x)\n t } }", "var fs: []fn(int) -> string = []\n var s = \"\"\n let f = |x: int| { s = str::repeat(\"z\", 90) + str(x) }\n for i in 0..60000 { panggil(f, i)\n if i % 20000 == 5 { fs = fs + [buat(i)] }\n for _, g in fs { let r = g(i)\n if len(r) > 9 { wok(\"salah\", r) } } }\n for _, g in fs { wok(g(7)) }\n wok(s)"),
        ("ditulis_pemilik", "", "var s = \"\"\n let f = |x: int| { s = s + str(x)\n if len(s) > 300 { s = \"\" } }\n for i in 0..60000 { panggil(f, i)\n let lama = s\n s = s + \"p\"\n panggil(f, i)\n if len(lama) > 400 || len(str::repeat(\"q\", 200)) != 200 { wok(\"salah\", lama) } }\n wok(s)"),
        // Pembawa kosong yang kapasitasnya tercatat sebelum pemboyongan.
        ("larik_kosong", "", "var a: []int = []\n var b: []int = []\n var salah = 0\n for i in 0..60000 { a = arr::push(a, i)\n a = arr::push(a, i + 1)\n let t = str::repeat(\"x\", 200)\n while len(a) > 0 { a = arr::pop(a)[0] }\n b = [7, 7, 7, 7]\n a = arr::push(a, 1)\n a = arr::push(a, 2)\n if b[0] != 7 || b[1] != 7 || len(t) != 200 { salah += 1 }\n while len(a) > 0 { a = arr::pop(a)[0] } }\n wok(salah, len(a), b)"),
        ("elemen", "", "var xs = [\"a\", \"b\"]\n let f = |x: int| { xs[x % 2] = \"isi\" + str(x) }\n for i in 0..9 { panggil(f, i)\n let z = str::repeat(\"q\", 9)\n wok(xs, z) }\n wok(xs)"),
    ] {
        let file = dir.join(format!("{}.jrg", nama));
        std::fs::write(&file, format!("package main\n{}\nfn panggil(f: fn(int), x: int) {{ f(x) }}\npub fn main() {{\n {}\n}}\n", atas, badan)).unwrap();
        let llvm = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(format!("{}.bin", nama)))
            .env("JRG_SOPAN", "1").env("JRG_ARENA_RACUN", "1").output().unwrap();
        let vm = Command::new(jrgc()).arg(&file).arg("--vm").env("JRG_SOPAN", "1").output().unwrap();
        assert!(vm.status.success() && llvm.status.success(), "{}:\n{}{}", nama,
            String::from_utf8_lossy(&vm.stderr), String::from_utf8_lossy(&llvm.stderr));
        assert_eq!(String::from_utf8_lossy(&llvm.stdout), String::from_utf8_lossy(&vm.stdout), "{}", nama);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1596: bentuk yang TIDAK boleh dipulihkan, atau yang keadaannya menyeberang putaran. Dijalankan di bawah racun arena.
#[test]
fn closure_penulis_yang_lolos_tidak_dipulihkan() {
    if lewati_tanpa_clang("closure_penulis_yang_lolos_tidak_dipulihkan") { return; }
    let src = r#"package main
fn terap(f: fn() -> string) -> string { f() }
pub fn main() {
    var simpan: []fn() -> string = []
    var teks = ""
    for i in 0..5 { let f = || { teks = teks + str(i)
            return "f" + teks }
        simpan = simpan + [f]
        teks = teks + str::repeat("a", i) }
    for _, f in simpan { wok(terap(f)) }
    var ambil: []fn() -> string = []
    for i in 0..4 { ambil = ambil + [|| "i" + str(i * 10)] }
    for _, f in ambil { wok(f()) }
    var xs: []string = []
    for i in 0..60000 { let r = tangkap(|| { xs = xs + ["x" + str(i)]
            if len(xs) > 40 { xs = xs[30:] }
            if i % 7 == 3 { panik("p" + xs[0]) }
            return xs[len(xs) - 1] + "!" })
        if i > 59990 { match r { Ok(v) => { wok(v) } Err(g) => { wok(g.pesan) } } } }
    wok(xs)
    var a = ""
    for i := 0; i < 30; a = a + str(i) { i += 1
        if i % 3 == 0 { continue }
        let a = "dalam" + str(i)
        if len(a) > 99 { break } }
    wok(a)
    for i in 0..3 { let tulis = |s: string| { a = s + str(i) }
        tulis("luar")
        let a = "bayang"
        wok(a, i) }
    wok(a)
    for i in 0..6 { i += 2
        let g = || i
        wok(g()) }
}
"#;
    let dir = dir_uji("penulis_lolos_arena");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let vm = Command::new(jrgc()).arg(&file).arg("--vm").env("JRG_SOPAN", "1").output().unwrap();
    assert!(vm.status.success(), "{}", String::from_utf8_lossy(&vm.stderr));
    let llvm = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join("uji.bin"))
        .env("JRG_SOPAN", "1").env("JRG_ARENA_RACUN", "1").output().unwrap();
    assert!(llvm.status.success(), "{}", String::from_utf8_lossy(&llvm.stderr));
    assert_eq!(String::from_utf8_lossy(&llvm.stdout), String::from_utf8_lossy(&vm.stdout));
    let _ = std::fs::remove_dir_all(&dir);
}

/// E4 (#1381): pembawa berisi nilai bertag — larik campur (teks, bilangan, larik, struct buram) dan dict bertag — dievakuasi
/// lewat `jrg_evak_any`; tipe ber-hook yang bersih (`add`, `to_string`) tidak lagi menolak `dict::`/operator di badan.
/// Sejuta putaran muat 64 MiB di bawah `JRG_ARENA_RACUN=1`; tanpa evakuasi pembawa kehabisan.
#[test]
fn loop_nilai_bertag_dipulihkan() {
    if lewati_tanpa_clang("loop_nilai_bertag_dipulihkan") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\nstruct V { pub x: int, pub y: int }\nimpl V {\n    pub fn add(self, o) { return V { x: self.x + o.x, y: self.y + o.y } }\n    pub fn to_string(self) { return \"V(\" + str(self.x) + \",\" + str(self.y) + \")\" }\n}\nstruct K { pub rek: array, pub d: dict, pub v: V, pub t: string }\nfn langkah(k: K, i: int) -> K {\n    var b = k\n    b.rek = [\"s\" + str(i % 11), i % 5, [i % 4, i % 3], V { x: i % 3, y: 1 }]\n    b.d = dict::set(b.d, \"k\" + str(i % 5), \"g\" + str(i % 9))\n    b.d = dict::set(b.d, \"n\", i % 7)\n    b.v = b.v + V { x: 1, y: i % 2 }\n    b.t = str(b.v.x) + \",\" + str(b.v.y) + \"/\" + str(len(b.rek)) + str(b.rek[2])\n    return b\n}\npub fn main() {\n    var k = K { rek: [], d: dict::new(), v: V { x: 0, y: 0 }, t: \"\" }\n    for i in 0..1000000 { k = langkah(k, i) }\n    wok(k.rek, k.d, k.t)\n}\n";
    let dir = dir_uji("bertag_arena");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let jalan = |tanpa: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(if tanpa { "mati.bin" } else { "baru.bin" }))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
        // Alasan analisis ikut stderr kalau gagal (`JRGC_LOG_PULIH`).
        if tanpa { c.env("JRGC_TANPA_PEMBAWA", "1"); } else { c.env("JRGC_LOG_PULIH", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    assert!(baru.status.success(), "dengan evakuasi pembawa harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    // Acuan (`--vm`, 15 s; 20 putaran juga sama di interpreter dan LLVM): dipatok.
    assert_eq!(String::from_utf8_lossy(&baru.stdout).trim(),
        "[s0, 4, [3, 0], V(0,1)] dict {k0: g5, k1: g6, k2: g7, k3: g8, k4: g0, n: 0} 1000000,500000/4[3, 0]");
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa evakuasi pembawa program ini seharusnya melewati 64 MiB — instrumennya tidak membuktikan apa-apa:\n{}",
        String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1389: salin-dalam tipe rekursif iteratif — `let e = d` atas rantai 200 ribu simpul dan pola yang mengikat ekornya
/// (`L::Isi(x, r)`) dulu "rekursi terlalu dalam": `@salin.tipe.L` memanggil dirinya per simpul.
#[test]
fn salin_rantai_dalam_tanpa_rekursi() {
    let h = jalankan_llvm("package main\nenum L { Isi(int, L), Kosong }\npub fn main() {\n    var d = L::Kosong\n    for i in 0..200000 { d = L::Isi(i, d) }\n    let e = d\n    d = L::Isi(-1, d)\n    let dua = match e { L::Isi(x, r) => match r { L::Isi(y, _) => x * 1000000 + y, L::Kosong => x }, L::Kosong => -1 }\n    wok(dua, match d { L::Isi(x, _) => x, L::Kosong => 0 })\n}\n");
    assert!(h.sukses && h.keluaran == "199999199998 -1", "{}\n{}", h.keluaran, h.galat);
}

/// R4a (#1388): C runtime dikompilasi SEKALI per (sumber, clang, bendera) ke `$XDG_CACHE_HOME/jrgc/c-runtime/`; build
/// kedua memakai objek yang sama, bendera lain membuat objek baru. Pembungkus `JRGC_CLANG` sengaja melewatinya.
#[test]
fn c_runtime_ditembolok() {
    if lewati_tanpa_clang("c_runtime_ditembolok") { return; }
    if std::env::var_os("JRGC_CLANG").is_some() { eprintln!("lewati: JRGC_CLANG mematikan tembolok"); return; }
    let dir = dir_uji("c_runtime");
    let file = dir.join("halo.jrg");
    std::fs::write(&file, "package main\npub fn main() { wok(\"halo\") }\n").unwrap();
    let tembolok = dir.join("cache");
    let bangun = |o: &str| {
        let h = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg(o).arg("-o").arg(dir.join("halo"))
            .env("XDG_CACHE_HOME", &tembolok).env("JRG_SOPAN", "1").output().unwrap();
        assert!(h.status.success() && String::from_utf8_lossy(&h.stdout).trim() == "halo",
            "build {} gagal:\n{}", o, String::from_utf8_lossy(&h.stderr));
    };
    let objek = || std::fs::read_dir(tembolok.join("jrgc").join("c-runtime")).map(|d| d.filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "o")).count()).unwrap_or(0);
    bangun("-O2");
    assert_eq!(objek(), 1, "build pertama tidak menembolok C runtime");
    bangun("-O2");
    assert_eq!(objek(), 1, "build kedua dengan bendera sama tidak memakai tembolok");
    bangun("-O1");
    assert_eq!(objek(), 2, "bendera lain harus objek lain");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1385: pembawa bertipe rekursif (`Kotak`) dievakuasi lewat daftar kerja C (`jrg_evak_tunda`), bukan rekursi. Dulu
/// "pembawa tidak bisa dievakuasi", loopnya tidak dipulihkan, dan 200 ribu putaran ini "memori habis" di 64 MiB.
#[test]
fn loop_kotak_dipulihkan() {
    if lewati_tanpa_clang("loop_kotak_dipulihkan") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\nenum L { Isi(int, L), Kosong }\nstruct K { pub l: L, pub n: int, pub t: string }\nfn tambah(k: K, i: int) -> K {\n    var b = k\n    b.l = L::Isi(i, L::Isi(i * 2, L::Isi(len(b.t), L::Kosong)))\n    b.n = b.n + 1\n    b.t = \"t\" + str(i % 97)\n    return b\n}\nfn hitung(l: L) -> int {\n    var n = 0\n    var c = l\n    var jalan = true\n    while jalan {\n        match c {\n            L::Isi(x, r) => { n = n + x\n                c = r }\n            L::Kosong => { jalan = false }\n        }\n    }\n    return n\n}\npub fn main() {\n    var k = K { l: L::Kosong, n: 0, t: \"\" }\n    var sisa = 0\n    for i in 0..200000 {\n        k = tambah(k, i)\n        let s = str::repeat(\"x\", 300 + i % 3) + str(i)\n        sisa = sisa + len(s) % 7\n    }\n    wok(k.n, hitung(k.l), k.t, sisa)\n}\n";
    let dir = dir_uji("kotak_arena");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let jalan = |tanpa: bool| {
        let mut c = Command::new(jrgc());
        c.arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join(if tanpa { "mati.bin" } else { "baru.bin" }))
            .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1");
        if tanpa { c.env("JRGC_TANPA_PEMBAWA", "1"); } else { c.env("JRGC_LOG_PULIH", "1"); }
        c.output().unwrap()
    };
    let baru = jalan(false);
    assert!(baru.status.success(), "dengan evakuasi Kotak harus muat 64 MiB:\n{}", String::from_utf8_lossy(&baru.stderr));
    // Acuan `--vm`, dipatok.
    assert_eq!(String::from_utf8_lossy(&baru.stdout).trim(), "200000 600000 t82 855558");
    let mati = jalan(true);
    assert!(!mati.status.success() && String::from_utf8_lossy(&mati.stderr).contains("memori habis"),
        "tanpa evakuasi pembawa program ini seharusnya melewati 64 MiB:\n{}", String::from_utf8_lossy(&mati.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1385/#1386: rantai 200 ribu simpul di PEMBAWA, tumbuh tiap putaran (`daftar = L::Isi(x, daftar)`, linear sejak
/// #1386) dan dievakuasi lewat daftar kerja C. Ekornya sengaja tidak diikat: `L::Isi(x, r)` menyalin `r` rekursif.
#[test]
fn loop_kotak_rantai_dalam() {
    if lewati_tanpa_clang("loop_kotak_rantai_dalam") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\nenum L { Isi(int, L), Kosong }\nfn dua(l: L) -> int {\n    return match l { L::Isi(x, r) => match r { L::Isi(y, _) => x * 1000 + y, L::Kosong => x }, L::Kosong => -1 }\n}\npub fn main() {\n    var daftar = L::Kosong\n    var sisa = 0\n    for i in 0..200000 {\n        let s = str::repeat(\"x\", 300 + i % 3) + str(i)\n        sisa = sisa + len(s) % 7\n        daftar = L::Isi(i % 1000, daftar)\n    }\n    wok(sisa, match daftar { L::Isi(x, _) => x, L::Kosong => -1 })\n}\n";
    let dir = dir_uji("kotak_rantai");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let h = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join("uji.bin"))
        .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1").env("JRGC_LOG_PULIH", "1")
        .output().unwrap();
    assert!(h.status.success(), "harus muat 64 MiB dan tidak kehabisan stack:\n{}", String::from_utf8_lossy(&h.stderr));
    // Acuan `--vm`, dipatok.
    assert_eq!(String::from_utf8_lossy(&h.stdout).trim(), "855558 999");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1382: di loop yang dipulihkan, indeks hash dict (>8 kunci, lahir di `calloc`) dan kotak titipan dari jembatan
/// (`wokwok::`) dilepas bersama putarannya; titipan yang dibawa pembawa (`simpan`) tetap hidup. Dulu keduanya bocor:
/// 3 juta dict 12 kunci "memori habis" di 64 MiB, 40 ribu `wokwok::full([4000], ..)` gagal di jembatan.
#[test]
fn loop_indeks_dict_dan_titipan_dilepas() {
    if lewati_tanpa_clang("loop_indeks_dict_dan_titipan_dilepas") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: tanpa batas memori (sapuan sanitizer)");
        return;
    }
    let src = "package main\npub fn main() {\n    var simpan = wokwok::zeros([3])\n    var total = 0\n    for i in 0..40000 {\n        var d = dict::new()\n        for j in 0..12 { d = dict::set(d, \"k\" + str(j), i + j) }\n        total = total + d[\"k11\"] % 5\n        let z = wokwok::full([4000], i % 3)\n        total = total + int(wokwok::sum(z)) % 7\n        if i % 997 == 5 { simpan = wokwok::add(wokwok::arange(3), i) }\n    }\n    wok(total, simpan, wokwok::sum(simpan))\n}\n";
    let dir = dir_uji("titipan_arena");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, src).unwrap();
    let h = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join("uji.bin"))
        .env("JRG_SOPAN", "1").env("JRGC_BATAS_MEMORI", "64").env("JRG_ARENA_RACUN", "1").env("JRGC_LOG_PULIH", "1")
        .output().unwrap();
    assert!(h.status.success(), "harus muat 64 MiB:\n{}", String::from_utf8_lossy(&h.stderr));
    // Acuan `--vm`, dipatok.
    assert_eq!(String::from_utf8_lossy(&h.stdout).trim(), "199997 [39885, 39886, 39887] 119658");
    let _ = std::fs::remove_dir_all(&dir);
}

/// AGI-20261202-03 (#1347): bulat lawan pecahan dibandingkan TEPAT di atas 2^53. Di luar tabel bersama sampai jalur
/// native JIT ikut (surat Agus 20261202-1300); jawabannya dipatok, bukan cuma disamakan antarmesin.
const BANDING_BULAT_PECAHAN: &str = r#"package main
pub fn main() {
    let a = 9007199254740993
    let b = 9007199254740992.0
    wok(a == b, a != b, a < b, a <= b, a > b, a >= b, b < a, b >= a)
    wok(9007199254740993 == 9007199254740992.0, 9007199254740993 > 9007199254740992.0, 1 == 1.0, 2 < 2.5, 3 >= 3.0)
    let n = 0.0 / 0.0
    wok(a == n, a < n, a >= n, n <= a, -5 < -4.5, -5 > -5.5, 5 <= 5.0)
    wok([a, 1.5, b, 0, -2.5].sort())
    wok(match a { 9007199254740992.0 => "cocok", _ => "tidak" })
}
"#;
const BANDING_BULAT_PECAHAN_HARAP: &str = "false true false false true true true false\nfalse true true true true\nfalse false false false true true true\n[-2.5, 0, 1.5, 9007199254740992.0, 9007199254740993]\ntidak";

#[test]
fn bulat_lawan_pecahan_dibandingkan_tepat_di_llvm() {
    let h = jalankan_llvm(BANDING_BULAT_PECAHAN);
    assert!(h.sukses && h.keluaran == BANDING_BULAT_PECAHAN_HARAP, "{}\n{}", h.keluaran, h.galat);
}

/// Pengaman stdout (keputusan pemilik 2026-12-08): stdout yang dipipa ditampung penuh di tiga mesin, tapi dikuras
/// sebelum stderr, stdin (`tok`), `sleep`, program lain, galat dan akhir program — jadi keluaran GABUNGAN `2>&1` sama
/// persis dengan urutan tulis program, di tiga mesin. Kasus kedua melewati batas penampung 16 KiB.
const URUT_GABUNG: &str = r#"package main
pub fn main() {
    wok("satu")
    eprint("dua")
    wok("tiga")
    let n = tok("nama? ")
    wok("halo", n)
    sleep(0.01)
    wok("empat")
    let r = proses::status("echo", ["lima"])
    wok("enam", r)
    for i in 0..1500 { wok("baris", i) }
    eprint("tujuh")
    wok("delapan")
    let x = [1, 2]
    wok(x[5])
}
"#;

#[test]
fn urutan_stdout_stderr_sama_di_tiga_mesin() {
    if !ada_clang() { return; }
    let dir = dir_uji("urut");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, URUT_GABUNG).expect("tulis sumber");
    let bin = dir.join("uji.bin");
    let k = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("--no-run").arg("-o").arg(&bin)
        .env("JRG_SOPAN", "1").output().expect("kompilasi");
    assert!(k.status.success(), "kompilasi LLVM:\n{}", String::from_utf8_lossy(&k.stderr));
    // Stdout dan stderr SATU pipa (`2>&1`), stdin dari pipa juga.
    let gabung = |perintah: &str| {
        let o = Command::new("sh").arg("-c").arg(format!("printf 'Budi\\n' | {} 2>&1", perintah))
            .env("JRG_SOPAN", "1").env_remove("JRG_STDOUT").output().expect("jalankan");
        String::from_utf8_lossy(&o.stdout).to_string()
    };
    let f = file.display();
    let interp = gabung(&format!("'{}' '{}'", jrgc(), f));
    let vm = gabung(&format!("'{}' '{}' --vm", jrgc(), f));
    let llvm = gabung(&format!("'{}'", bin.display()));
    let _ = std::fs::remove_dir_all(&dir);
    // Bagian sebelum galat dipatok; galatnya sendiri dibandingkan antarmesin (kalimatnya milik `GAGAL_SAAT_JALAN`).
    let mut awal = String::from("satu\ndua\ntiga\nnama? halo Budi\nempat\nlima\nenam Result::Ok(0)\n");
    for i in 0..1500 { awal.push_str(&format!("baris {}\n", i)); }
    awal.push_str("tujuh\ndelapan\n");
    for (nama, h) in [("interpreter", &interp), ("--vm", &vm), ("LLVM", &llvm)] {
        assert!(h.starts_with(&awal), "{}: urutan `2>&1` salah:\n{}", nama, &h[..h.len().min(400)]);
        assert!(h[awal.len()..].contains("error"), "{}: galatnya hilang:\n{}", nama, &h[awal.len()..]);
    }
    assert_eq!(interp, vm, "galat interpreter dan --vm beda");
}

/// Stack lega dan tampil linear (#1396): `==`, tampil (`str`, kunci dict, `wok`), `contains` atas rantai 200 ribu simpul
/// — juga di goroutine (stack 1 MiB) — dijawab SAMA dengan acuan. Dulu LLVM berhenti "rekursi terlalu dalam", dan tampil
/// yang lolos stack kuadratik (50 ribu simpul dibunuh karena memori habis).
const RANTAI_DALAM: &str = r#"package main
enum L { Kosong, Isi(int, L) }
enum Pohon { Daun(int), Cabang(Pohon, Pohon) }
fn bangun(n: int) -> L {
    var d = L::Kosong
    for i in 0..n { d = L::Isi(i, d) }
    return d
}
fn condong(n: int) -> Pohon {
    var p = Pohon::Daun(0)
    for i in 0..n { p = Pohon::Cabang(p, Pohon::Daun(i)) }
    return p
}
pub fn main() {
    let a = bangun(200000)
    let b = bangun(200000)
    let s = str(a)
    wok(a == b, a != bangun(199999), len(s), s[0:20], [a].contains(b))
    var d = dict {}
    d[str(bangun(1000))] = 1
    wok(len(d), len(str(condong(100000))), condong(100000) == condong(100000))
    let c = Chan::new(1)
    spawn { let x = bangun(200000); c <- str(x == bangun(200000)) + " " + str(len(str(x))) }
    wok(<-c)
}
"#;

#[test]
fn rantai_dalam_ditampilkan_dan_dibandingkan_di_llvm() {
    if !ada_clang() { return; }
    let acuan = jalankan_vm(RANTAI_DALAM);
    let llvm = jalankan_llvm(RANTAI_DALAM);
    assert!(acuan.sukses, "acuan gagal:\n{}", acuan.galat);
    assert!(llvm.sukses, "LLVM gagal:\n{}", llvm.galat);
    assert_eq!(llvm.keluaran, acuan.keluaran);
}

/// P3a SIMD (`JRG_SIMD=1`) lewat LLVM: keluaran, kalimat galat pertama dan kode keluar sama dengan interpreter —
/// konstruktor semua jenis, tampil, `typeof`, baca lajur, `==`, JSON, vektor di wadah dan nilai bertag, gagal lajur.
const SIMD_P3A: &[(&str, &str)] = &[
    ("dasar", r#"package main
pub fn main() {
    let a = f32x4(1.0, 2.5, -0.5, 3)
    let b = f32x4(1.0, 2.5, -0.5, 3.0)
    wok(a, typeof(a), a[1], typeof(a[1]), a[-1], a == b, a != b)
    let i = i32x4(1, -2, 3, 2147483647)
    wok(i, i[3], typeof(i[3]), json::stringify(i))
    wok(u8x16(0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,255))
    wok(f64x2(0.1, 0.2) == f64x2(0.1, 0.2), f64x2(0.0 / 0.0, 1.0) == f64x2(0.0 / 0.0, 1.0))
    wok(i32x4(1, 2, 3, 2147483648))
}
"#),
    ("jenis dan wadah", r#"package main
fn id(v) { v }
pub fn main() {
    let a = f32x4(0.1, 16777216, -0.0, 3.5)
    wok(a, json::stringify(a), a == f32x4(0.1, 16777216.0, 0.0, 3.5), a[0] + 1.0, typeof(a[0] + 1.0))
    let d = f64x4(0.1, 0.2, 1e300, -2)
    wok(d[-4], json::stringify(d))
    wok(i8x16(-128,1,2,3,4,5,6,7,8,9,10,11,12,13,14,127), i16x8(1,2,3,4,5,6,7,-32768))
    wok(i64x2(9223372036854775807, -9223372036854775808), u64x2(18446744073709551615, 0), u32x8(1,2,3,4,5,6,7,4294967295))
    wok(i32x8(1,2,3,4,5,6,7,8), f32x8(1,2,3,4,5,6,7,8.5), i64x4(1,2,3,4), u16x8(1,2,3,4,5,6,7,65535))
    let t = (a, 1)
    let xs = [i32x4(1,2,3,4), i32x4(5,6,7,8)]
    wok(t, xs, xs[1][2], t == (a, 1), [a] == [a], id(a), {"k": a}, Some(a), [a, 1])
    let n = 7
    wok(f32x4(n, n, n, n), a == i32x4(1,2,3,4), a != 1, str(a), """t ${a}""", fmt::sprint(a))
    var ys = [i32x4(1,2,3,4)]
    ys = ys + [i32x4(5,6,7,8)]
    ys.push(i32x4(0,0,0,1))
    wok(ys, len(ys))
    wok(a[4])
}
"#),
    ("pecahan ke lajur bulat", "package main\npub fn main() {\n    wok(1)\n    wok(i32x4(1, 2.5, 3, 4))\n}\n"),
    ("bool ke lajur", "package main\npub fn main() {\n    wok(1)\n    wok(i32x4(1, true, 3, 4))\n}\n"),
    ("teks ke lajur", "package main\npub fn main() {\n    wok(1)\n    wok(f32x4(1.0, \"x\", 3, 4))\n}\n"),
    ("bulat tak tepat f32", "package main\npub fn main() {\n    wok(1)\n    wok(f32x4(16777217, 1, 2, 3))\n}\n"),
    ("bulat tak tepat f64", "package main\npub fn main() {\n    wok(1)\n    wok(f64x2(9007199254740993, 1))\n}\n"),
    ("di luar u8", "package main\npub fn main() {\n    wok(1)\n    wok(u8x16(0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,-1))\n}\n"),
    ("indeks negatif lewat", "package main\npub fn main() {\n    let a = i32x4(1,2,3,4)\n    wok(a[-1], a[-4])\n    wok(a[-5])\n}\n"),
    // Tulis lajur (#1398): salinan sebelum tulis tidak ikut berubah, vektor di larik dan tuple, `op=`, nomor lajur saat jalan.
    ("tulis", r#"package main
pub fn main() {
    var a = f32x4(1.0, 2.0, 3.0, 4.0)
    let b = a
    a[0] = 9
    a[-1] += 0.5
    wok(a, b)
    var xs = [i32x4(1, 2, 3, 4), i32x4(5, 6, 7, 8)]
    let ys = xs
    xs[0][1] = 20
    wok(xs, ys)
    var t = (u8x16(0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0), 1)
    t.0[1] = 255
    var u = u8x16(0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0)
    for k in 0..16 { u[k] = k * 17 }
    wok(t, u)
    a[1] = 16777217
}
"#),
    ("tulis pecahan ke lajur bulat", "package main\npub fn main() {\n    var a = i32x4(1,2,3,4)\n    let k = 2\n    a[k] = 2.5\n}\n"),
    ("tulis bool", "package main\npub fn main() {\n    var a = i32x4(1,2,3,4)\n    let k = -1\n    a[k] = true\n}\n"),
    ("tulis di luar i32", "package main\npub fn main() {\n    var a = i32x4(1,2,3,4)\n    let k = 3\n    a[k] = 2147483648\n}\n"),
    ("tulis indeks lewat", "package main\npub fn main() {\n    var a = i32x4(1,2,3,4)\n    let k = -9\n    a[k] = 1\n}\n"),    // P3b (#1399/#1401): aritmetika lajur pecahan, negasi, reduksi separuh-lipat, min/max/abs/sqrt/fma, NaN dan -0.0.
    ("aritmetika lajur", r#"package main
pub fn main() {
    let a = f32x4(1.0, 2.0, 3.0, 4.0)
    let b = f32x4(0.5, 0.25, 0.1, 8.0)
    wok(a + b, a - b, a * b, a / b, -a)
    wok(a * 2, 2.0 * a, a + 0.1, 1 - a, a / 0, a + "x")
    wok(a.sum(), typeof(a.sum()), f32x4(0.1, 0.2, 0.3, 0.4).sum(), f64x2(0.1, 0.2).sum())
    let n = 0.0 / 0.0
    let c = f64x4(3.0, n, -0.0, 0.0)
    wok(c.min_lane(), c.max_lane(), f64x4(1.0, 2.0, n, 0.5).min_lane(), f32x4(-0.0, 0.0, 0.0, 0.0).min_lane())
    wok(c.min(f64x4(0.0, 1.0, 0.0, -0.0)), c.max(1.0), (-a).abs(), f32x4(2, 9, 0.5, 1e10).sqrt())
    wok(f32x4(1.5, 2.0, 3.0, 0.1).fma(2.0, f32x4(0.1, 0.1, 0.1, 0.1)), f64x2(0.1, 3.0).fma(3.0, 1.0))
    wok(f32x8(1, 2, 3, 4, 5, 6, 7, 0.5).sum(), f32x8(1, 2, 3, 4, 5, 6, 7, 0.5).max_lane(), a + (0.5 as f32))
    var s = f32x4(0, 0, 0, 0)
    for k in 0..100 { s = s + f32x4(0.1, 0.01, 1, k) }
    wok(s, s.sum(), a.abs().sqrt().min(2).max(1.5))
    wok(i32x4(1, 2, 3, 4) + i32x4(1, 1, 1, 1))
}
"#),
    ("beda jenis", "package main\npub fn main() {\n    let a = f32x4(1.0, 2.0, 3.0, 4.0)\n    let d = f64x2(0.1, 3.0)\n    wok(\"awal\")\n    wok(a + d)\n}\n"),
    ("skalar tak tepat", "package main\npub fn main() {\n    let a = f32x4(1.0, 2.0, 3.0, 4.0)\n    let d = f64x2(0.1, 3.0)\n    wok(\"awal\")\n    wok(a * 16777217)\n}\n"),
    ("bool sebagai operand", "package main\npub fn main() {\n    let a = f32x4(1.0, 2.0, 3.0, 4.0)\n    let d = f64x2(0.1, 3.0)\n    wok(\"awal\")\n    wok(a + true)\n}\n"),
    ("jumlah argumen method", "package main\npub fn main() {\n    let a = f32x4(1.0, 2.0, 3.0, 4.0)\n    let d = f64x2(0.1, 3.0)\n    wok(\"awal\")\n    wok(a.sum(1))\n}\n"),
    ("bool sebagai argumen method", "package main\npub fn main() {\n    let a = f32x4(1.0, 2.0, 3.0, 4.0)\n    let d = f64x2(0.1, 3.0)\n    wok(\"awal\")\n    wok(a.min(true))\n}\n"),
    ("teks sebagai argumen method", "package main\npub fn main() {\n    let a = f32x4(1.0, 2.0, 3.0, 4.0)\n    let d = f64x2(0.1, 3.0)\n    wok(\"awal\")\n    wok(a.max(\"x\"))\n}\n"),
    // P3c (#1500/#1402): lajur bulat berperiksa, `& | ^ << >>`, `wrap_*`, `lanes_*` → penanda, `all`/`any`/`select`.
    ("lajur bulat dan penanda", r#"package main
pub fn main() {
    let a = i32x4(10, -7, 3, 2147483600)
    let b = i32x4(3, 2, -2, 40)
    wok(a + b, a - b, a * i32x4(1, 2, 3, 0), a / b, a % b)
    wok(a & 6, a | 1, a ^ b, i32x4(1, 2, 3, 4) << 2, a >> 1, u8x16(255,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1) >> 1)
    wok(a.wrap_add(i32x4(0, 0, 0, 100)), u8x16(250,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0).wrap_add(10))
    let m = a.lanes_gt(b)
    wok(m, typeof(m), m.all(), m.any(), m.select(a, b), (m ^ m).any())
    let f = f32x4(1.0, 0.0 / 0.0, 3.0, -1.0)
    wok(f.lanes_lt(2.0), f.lanes_ne(f), f.lanes_eq(f).select(f, 0.5), m.select(1, a))
    let c = i32x4(10, -7, 3, -2147483648)
    wok(c % i32x4(3, 2, 2, -1), c / 2, c % -3, u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128) - 1)
    wok(u64x2(18446744073709551615, 1).wrap_add(1), c.wrap_sub(1), i8x16(-1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0).lanes_lt(0).any())
    wok(a + i32x4(0, 0, 0, 100))
}
"#),
    ("bagi nol per lajur", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    let u = u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128)\n    let f = f32x4(1.0, 0.0 / 0.0, 3.0, -1.0)\n    wok(\"awal\")\n    wok(a / i32x4(1, 0, 1, 0))\n}\n"),
    ("MIN / -1", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    let u = u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128)\n    let f = f32x4(1.0, 0.0 / 0.0, 3.0, -1.0)\n    wok(\"awal\")\n    wok(a / i32x4(1, 1, 1, -1))\n}\n"),
    ("geser di luar lebar", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    let u = u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128)\n    let f = f32x4(1.0, 0.0 / 0.0, 3.0, -1.0)\n    wok(\"awal\")\n    wok(a << i32x4(1, -1, 0, 0))\n}\n"),
    ("<< membuang bit", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    let u = u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128)\n    let f = f32x4(1.0, 0.0 / 0.0, 3.0, -1.0)\n    wok(\"awal\")\n    wok(i32x4(1, 2, 3, 4) << 29)\n}\n"),
    ("luapan u8", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    let u = u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128)\n    let f = f32x4(1.0, 0.0 / 0.0, 3.0, -1.0)\n    wok(\"awal\")\n    wok(u * 2)\n}\n"),
    ("luapan u64", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    let u = u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128)\n    let f = f32x4(1.0, 0.0 / 0.0, 3.0, -1.0)\n    wok(\"awal\")\n    wok(u64x2(18446744073709551615, 1) + 1)\n}\n"),
    ("% atas lajur pecahan", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    let u = u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128)\n    let f = f32x4(1.0, 0.0 / 0.0, 3.0, -1.0)\n    wok(\"awal\")\n    wok(f % 2.0)\n}\n"),
    ("+ atas penanda", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    let u = u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128)\n    let f = f32x4(1.0, 0.0 / 0.0, 3.0, -1.0)\n    wok(\"awal\")\n    let m = a.lanes_gt(0); wok(m + m)\n}\n"),
    ("select tak cocok", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    let u = u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128)\n    let f = f32x4(1.0, 0.0 / 0.0, 3.0, -1.0)\n    wok(\"awal\")\n    let m = a.lanes_gt(0); wok(m.select(f64x2(1, 2), 0))\n}\n"),
    ("all atas lajur bulat", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    let u = u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128)\n    let f = f32x4(1.0, 0.0 / 0.0, 3.0, -1.0)\n    wok(\"awal\")\n    wok(a.all())\n}\n"),
    ("lanes beda jenis", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    let u = u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128)\n    let f = f32x4(1.0, 0.0 / 0.0, 3.0, -1.0)\n    wok(\"awal\")\n    wok(a.lanes_eq(f))\n}\n"),
    ("wrap atas pecahan", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    let u = u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128)\n    let f = f32x4(1.0, 0.0 / 0.0, 3.0, -1.0)\n    wok(\"awal\")\n    wok(f.wrap_add(1))\n}\n"),
    // Syarat nyala 1 (#1403): vektor di wadah yang tumbuh, di JSON, sebagai argumen builtin jembatan, di closure.
    ("vektor di wadah, JSON, jembatan, closure", r#"package main
pub fn main() {
    var xs = [f32x8(1, 2, 3, 4, 5, 6, 7, 8)]
    for i in 0..4 { xs = arr::push(xs, xs[0] * float(i)) }
    wok(xs[3], len(xs), arr::reverse([i64x2(1, 2), i64x2(3, 4)]))
    let t = (1, f64x4(1, 2, 3, 4), "a")
    wok(t.1 + 1.0, t, [f32x4(1, 2, 3, 4), 1], Some(f32x8(1, 2, 3, 4, 5, 6, 7, 8)))
    let d = {"a": i32x4(1, 2, 3, 4)}
    let v = f32x4(1.5, 2, 3, 4)
    wok(d["a"] + 1, json::stringify([u8x16(1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16), v]), json::stringify(v.lanes_gt(2.0)))
    wok(dok::escape_html(u8x16(1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,255)), str::pad_left(v, 30))
    let f = |x| x * v
    wok(f(2), [v, v].map(|w| w.sum()))
}
"#),
    // Nama pemakai (fungsi, struct, variabel, closure) menang atas nama vektor bawaan.
    ("nama pemakai menang atas nama vektor", r#"package main
fn i32x4(a, b) { return a + b }
struct f32x4 { pub x: int }
pub fn main() {
    let f64x2 = 7
    let u8x16 = |x| x * 2
    wok(i32x4(1, 2), f32x4 { x: 3 }.x, f64x2, u8x16(4), i64x2(1, 2))
}
"#),
    // #1405: lajur bulat (`-`, `abs`, `min`/`max`, reduksi separuh-lipat berperiksa) dan P3-muat (`load`/`store`/`to_array`).
    ("lajur bulat dan muat lajur", r#"package main
pub fn main() {
    let a = i32x4(10, -7, 3, -2147483647)
    let u = u8x16(250,1,2,3,4,5,6,7,8,9,10,11,12,13,14,128)
    wok(-a, a.abs(), u.abs(), a.min(0), a.max(i32x4(0, 0, 9, 0)), u.min(100), u.max(251))
    wok(a.min_lane(), a.max_lane(), u.min_lane(), u.max_lane(), i32x4(2147483647, 1, -5, 0).sum(), u16x8(1,2,3,4,5,6,7,8).sum())
    var xs = [1.5, 2.0, 3.0, 4.0, 5.0, 6.0]
    var ns = [1, 2, 3, 4, 300, -5, 7, 8]
    wok(f64x4::load(xs, 2), f32x4::load(xs, 1), i32x4::load(ns, 4), f64x2::load(ns, 6))
    xs = f64x2(9, 8).store(xs, 4)
    ns = i32x4(-1, -2, -3, -4).store(ns, 0)
    let ys = f32x4(0.5, 1.5, 2.5, 3.5).store(xs, 1)
    wok(xs, ns, ys, f32x4(1, 2, 3, 4).to_array(), i8x16(-1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,-16).to_array())
    var fs: [4]f32
    fs = f32x4(0.1, 2, 3, 4).store(fs, 0)
    var s = f64x2(0, 0)
    var k = 0
    while k + 2 <= len(xs) { s = s + f64x2::load(xs, k); k = k + 2 }
    wok(fs, s.sum(), f64x2(1, 2).lanes_lt(2.0).to_array(), json::pretty([f32x4(1, 2, 3, 4)]))
}
"#),
    ("-MIN lajur bulat", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    var xs = [1.5, 2.0, 3.0, 4.0, 5.0, 6.0]\n    wok(\"awal\")\n    wok(-a)\n}\n"),
    ("abs MIN lajur bulat", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    var xs = [1.5, 2.0, 3.0, 4.0, 5.0, 6.0]\n    wok(\"awal\")\n    wok(a.abs())\n}\n"),
    ("sum meluap di langkah separuh-lipat", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    var xs = [1.5, 2.0, 3.0, 4.0, 5.0, 6.0]\n    wok(\"awal\")\n    wok(i32x4(2147483647, 1, 1, 0).sum())\n}\n"),
    ("load indeks negatif", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    var xs = [1.5, 2.0, 3.0, 4.0, 5.0, 6.0]\n    wok(\"awal\")\n    wok(f64x4::load(xs, -1))\n}\n"),
    ("load rentang lewat", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    var xs = [1.5, 2.0, 3.0, 4.0, 5.0, 6.0]\n    wok(\"awal\")\n    wok(f32x4::load(xs, 3))\n}\n"),
    ("store golongan lain", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    var xs = [1.5, 2.0, 3.0, 4.0, 5.0, 6.0]\n    wok(\"awal\")\n    xs = a.store(xs, 0)\n}\n"),
    ("store atas penanda", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    var xs = [1.5, 2.0, 3.0, 4.0, 5.0, 6.0]\n    wok(\"awal\")\n    wok(a.lanes_lt(0).store(xs, 0))\n}\n"),
    ("penanda tanpa konstruktor", "package main\npub fn main() {\n    let a = i32x4(10, -7, 3, -2147483648)\n    var xs = [1.5, 2.0, 3.0, 4.0, 5.0, 6.0]\n    wok(\"awal\")\n    wok(m32x4(1, 2, 3, 4))\n}\n"),    // P3d (#1505 acuan): `T::splat`, `v.shuffle(idx)` literal dan dari variabel, `U::from` per lajur lewat aturan `as`.
    ("splat shuffle from", r#"package main
pub fn main() {
    wok(f32x4::splat(1.5), i32x4::splat(7), u8x16::splat(200), f64x2::splat(3))
    let v = i32x4(10, 20, 30, 40)
    var ix = [0, 1, 2, 3]
    ix[0] = 3
    wok(v.shuffle([3, 2, 1, 0]), v.shuffle([0, 0, 0, 0]), v.shuffle(ix), f64x2(1, 2).shuffle([1, 0]))
    wok(i64x4::from(f64x4(-0.5, 255.9, 1.25, -3.7)), u32x4::from(f32x4(0.0, 1.9, 4294967040.0, -0.5)))
    wok(f32x4::from(i32x4(16777217, 2, -3, 4)), f64x2::from(i64x2(9007199254740993, -1)), f32x4::from(f64x4(0.1, 1, 2.5, -4)))
    wok(u8x16::from(i8x16(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 127)), i64x2::from(u64x2(5, 6)))
    wok(u64x2::from(f64x2(1.0e19, 3.9)), i64x2::from(f64x2(-9223372036854775808.0, 9223372036854774784.0)))
    wok(f64x4::from(f32x4(0.1, 1, 2.5, -4)) == f64x4::from(f32x4(0.1, 1, 2.5, -4)), typeof(i16x8::splat(1)))
}
"#),
    ("splat pecahan ke lajur bulat", "package main\npub fn main() {\n    wok(\"awal\")\n    let x = 2.5\n    wok(i32x4::splat(x))\n}\n"),
    ("splat di luar lajur", "package main\npub fn main() {\n    wok(\"awal\")\n    let n = -1\n    wok(u16x8::splat(n))\n}\n"),
    ("splat bulat tak tepat di f32", "package main\npub fn main() {\n    wok(\"awal\")\n    wok(f32x4::splat(16777217))\n}\n"),
    ("shuffle literal kurang indeks", "package main\npub fn main() {\n    wok(\"awal\")\n    wok(i32x4(1, 2, 3, 4).shuffle([0, 1]))\n}\n"),
    ("shuffle literal negatif", "package main\npub fn main() {\n    wok(\"awal\")\n    wok(f64x2(1.0, 2.0).shuffle([0, -1]))\n}\n"),
    ("shuffle variabel kurang indeks", "package main\npub fn main() {\n    wok(\"awal\")\n    let ix = [0, 1, 2]\n    wok(i32x4(1, 2, 3, 4).shuffle(ix))\n}\n"),
    ("shuffle variabel di luar", "package main\npub fn main() {\n    wok(\"awal\")\n    var ix = [0, 1, 2, 3]\n    ix[2] = 9\n    wok(i32x4(1, 2, 3, 4).shuffle(ix))\n}\n"),
    ("shuffle indeks pecahan", "package main\npub fn main() {\n    wok(\"awal\")\n    let ix = [0.0, 1.0, 2.0, 3.0]\n    wok(i32x4(1, 2, 3, 4).shuffle(ix))\n}\n"),
    ("from NaN", "package main\npub fn main() {\n    wok(\"awal\")\n    wok(i32x4::from(f32x4(1.0, 2.0, math::NAN, 4.0)))\n}\n"),
    ("from tak hingga", "package main\npub fn main() {\n    wok(\"awal\")\n    wok(i64x2::from(f64x2(-math::INF, 1.0)))\n}\n"),
    ("from pecahan tidak muat", "package main\npub fn main() {\n    wok(\"awal\")\n    wok(i32x4::from(f32x4(2147483648.0, 0.0, 0.0, 0.0)))\n}\n"),
    ("from pecahan negatif ke tak bertanda", "package main\npub fn main() {\n    wok(\"awal\")\n    wok(u32x4::from(f32x4(1.0, -1.5, 3.0, 4.0)))\n}\n"),
    ("from di luar 128 bit", "package main\npub fn main() {\n    wok(\"awal\")\n    wok(i64x2::from(f64x2(1.0, 1.0e40)))\n}\n"),
    ("from bulat menyempit", "package main\npub fn main() {\n    wok(\"awal\")\n    wok(i8x16::from(u8x16(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 200, 15, 16)))\n}\n"),
    ("from jumlah lajur beda", "package main\npub fn main() {\n    wok(\"awal\")\n    wok(i32x4::from(i64x2(1, 2)))\n}\n"),
    ("from penanda", "package main\npub fn main() {\n    wok(\"awal\")\n    wok(i32x4::from(i32x4(1, 2, 3, 4).lanes_lt(2)))\n}\n"),
];

#[test]
fn simd_p3a_sama_dengan_acuan_di_llvm() {
    if !ada_clang() { return; }
    let jalan = |src: &str, llvm: bool| {
        let dir = dir_uji("simd");
        let file = dir.join("uji.jrg");
        std::fs::write(&file, src).expect("tulis sumber");
        let mut c = Command::new(jrgc());
        c.arg(&file).env("JRG_SIMD", "1").env("JRG_SOPAN", "1");
        if llvm { c.arg("--emit-llvm").arg("-o").arg(dir.join("uji.bin")); }
        let o = c.output().expect("jalankan jrgc");
        let _ = std::fs::remove_dir_all(&dir);
        let galat = String::from_utf8_lossy(&o.stderr).lines()
            .filter(|l| l.starts_with("error") || l.contains("-->")).map(|l| l.rsplit('/').next().unwrap_or(l).to_string())
            .collect::<Vec<_>>().join("\n");
        (String::from_utf8_lossy(&o.stdout).to_string(), galat, o.status.code())
    };
    let mut beda = Vec::new();
    for (nama, src) in SIMD_P3A {
        let (a, l) = (jalan(src, false), jalan(src, true));
        if a != l { beda.push(format!("  {}:\n    acuan {:?}\n    llvm  {:?}", nama, a, l)); }
    }
    assert!(beda.is_empty(), "P3a SIMD beda di LLVM:\n{}", beda.join("\n"));
    // Sakelar dimatikan (`JRG_SIMD=0`): `f32x4` kembali nama yang tidak dikenal.
    let dir = dir_uji("simd-mati");
    let file = dir.join("uji.jrg");
    std::fs::write(&file, SIMD_P3A[0].1).expect("tulis sumber");
    let o = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join("uji.bin"))
        .env("JRG_SIMD", "0").env("JRG_SOPAN", "1").output().expect("jalankan jrgc");
    let _ = std::fs::remove_dir_all(&dir);
    let galat = String::from_utf8_lossy(&o.stderr);
    assert!(!o.status.success() && galat.contains("f32x4"), "JRG_SIMD=0: {}", galat);
}

/// `f128` di LLVM (P4.3, di balik `JRG_F128=1`; acuan menyusul di P4.4): angka di bawah diturunkan dari libquadmath
/// (`strtoflt128`/`quadmath_snprintf`, bit demi bit), yang belum dipasang gagal keras, tanpa sakelar ditolak parser.
#[test]
fn f128_di_llvm_tepat_dan_menolak_keras() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let jalan = |src: &str, sakelar: &str| {
        let dir = dir_uji("f128");
        let file = dir.join("uji.jrg");
        std::fs::write(&file, src).expect("tulis sumber");
        let o = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join("uji.bin"))
            .env("JRG_F128", sakelar).env("JRG_SOPAN", "1").env("JRG_BAHASA", "id").output().expect("jalankan jrgc");
        let _ = std::fs::remove_dir_all(&dir);
        (String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string(), o.status.success())
    };
    let (k, g, ok) = jalan("pub fn main() {\n    let a: f128 = 0.1\n    let b: f128 = 0.2\n    wok(a + b, a * 3, -a)\n\
        let q: f128 = 1.0 / 3.0\n    wok(q, \"{:.30}\".format(q), typeof(q))\n    var s: f128 = 0.0\n\
        for i in 0..10 { s += 0.1 }\n    wok(s, s < 1.0, a == 0.1, a as float)\n\
        let d: f128 = 2.0\n    wok(math::sqrt(d), math::floor(-2.5 as f128), math::round(-0.5 as f128))\n\
        let z: f128 = 0.0\n    wok(d / z, math::is_nan(z / z), math::min(d, z / z))\n\
        let n: f128 = 12345678901234567890\n    wok(n, n as i128, [a, d])\n\
        var c = [\"x\", a, 3, 1.5]\n    wok(c, typeof(c[1]), c[1] + c[2], c[1] * c[3], c[1] == 0.1, c[1] < c[2])\n\
        let t: []f128 = [d, a, -3.0]\n    wok(arr::sort(t), arr::max(t), [a] < [d], (a, 1) == (a, 1), arr::sort([d, 1, a]))\n\
        wok(json::stringify(q), json::stringify(c), json::stringify({\"k\": [a, d]}), json::parse(json::stringify(a)))\n}\n", "1");
    assert!(ok, "f128 gagal:\n{}", g);
    assert_eq!(k, "0.30000000000000000000000000000000004 0.30000000000000000000000000000000004 -0.1\n\
        0.3333333333333333333333333333333333 0.333333333333333333333333333333 f128\n\
        0.9999999999999999999999999999999999 true true 0.1\n\
        1.414213562373095048801688724209698 -3.0 -1.0\n\
        inf true NaN\n\
        12345678901234567890.0 12345678901234567890 [0.1, 2.0]\n\
        [x, 0.1, 3, 1.5] f128 3.1 0.15000000000000000000000000000000002 true true\n\
        [-3.0, 0.1, 2.0] 2.0 true true [0.1, 1, 2.0]\n\
        0.3333333333333333333333333333333333 [\"x\",0.1,3,1.5] {\"k\":[0.1,2.0]} 0.1\n");
    for (src, kalimat) in [
        ("let a: f128 = 2.0\n    wok(a % a)", "`%` belum ada untuk `f128`"),
        ("let a: f128 = 2.0\n    wok(math::sin(a))", "`math::sin` belum ada untuk `f128`"),
        ("let a: f128 = 2.0\n    var c = [a, \"s\"]\n    wok(c[0] % c[0])", "`%` belum ada untuk `f128`"),
        ("let a: f128 = 2.0\n    var c = [a, \"s\"]\n    let x: float = c[0]",
         "nilai `f128` masuk ke tempat yang bertipe `float` — pecahan 128 bit tidak disempitkan diam-diam"),
        ("let a: f128 = 2.0\n    var c = [a, \"s\"]\n    wok(arr::sort(c))", "tidak bisa membandingkan `string` dengan `f128`"),
        ("let z: f128 = 0.0\n    wok(arr::sort([z / z, z]))", "tidak bisa membandingkan `f128` dengan `f128`"),
        ("let z: f128 = 0.0\n    wok(json::stringify([z / z]))", "`NaN` tidak punya padanan di JSON"),
        ("let a: f128 = 2.0\n    let b: float = a", "nilai `f128` masuk ke tempat yang bertipe `float` — pecahan 128 bit tidak disempitkan diam-diam"),
        ("let n: i128 = 100000000000000000000000000000000001\n    let t: f128 = n",
         "tidak terwakili tepat di `f128` (terdekat `100000000000000000000000000000000000.0`)"),
    ] {
        let (_, g, ok) = jalan(&format!("pub fn main() {{\n    {}\n}}\n", src), "1");
        assert!(!ok && g.contains(kalimat), "harus gagal menyebut {:?}:\n{}", kalimat, g);
    }
    let (_, g, ok) = jalan("pub fn main() {\n    let a: f128 = 0.1\n    wok(a)\n}\n", "0");
    assert!(!ok && g.contains("tipe `f128` dimatikan di jalan ini"), "sakelar mati: {}", g);
}

/// **Aturan L tidak menembus ke isi wadah** (keputusan Agus 2026-12-12, #1408): `[x] == [0.1]` atas
/// `f32` membandingkan dengan `float` 0.1 seperti acuan; isi beda lebar dilebarkan per elemen; kotak `f32` lawan
/// `float` dibandingkan nilainya. Dulu LLVM menjawab `(x, 1) == (0.1, 1)` true dan `[x] == [y]` menyempitkan `y`.
#[test]
fn pecahan_sempit_di_wadah_sama_dengan_acuan() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    let src = "package main\npub fn main() {\n    let x: f32 = 0.1\n    let h: f32 = 0.5\n    let y: float = 0.1\n\
        let g: float = 0.5\n    let t: f32 = 2.0\n\
        wok([x] == [0.1], [x, 1] == [0.1, 1], (x, 1) == (0.1, 1), x == 0.1, [x] == [y], [h] == [g], (h, 1) == (g, 1))\n\
        wok([x] < [0.2], [h] < [y], [t] == [2], (t, 0.5) == (2, 0.5), [t, 0.5] == [2, 0.5])\n\
        var c = [x, h, \"s\"]\n    wok(c[0] == y, c[1] == 0.5, c[1] == g, c[1] == 1, c[0] == c[0], [c[1]] == [0.5])\n\
        wok([[x]] == [[y]], [[h]] == [[g]], [[h], [t]] == [[g], [2.0]], [[h], [h]] < [[y], [g]], [(h, 1)] == [(g, 1)])\n}\n";
    let (i, l) = (jalankan_interp(src), jalankan_llvm(src));
    assert!(i.sukses, "acuan gagal:\n{}", i.galat);
    assert!(l.sukses, "LLVM gagal:\n{}", l.galat);
    assert_eq!(i.keluaran, l.keluaran, "acuan dan LLVM beda");
    assert_eq!(i.keluaran, "false false false true false true true\ntrue false true true true\nfalse true true false true true\nfalse true true false true");
}

/// `fp128` bawaan (`fadd fp128` → `__addtf3` dkk., `CodegenOptions::fp128_bawaan`) bit-identik dengan pecahan128.c —
/// yang juga dipakai acuan lewat `pecahan_c` — atas korpus tetap 1 juta pasangan per operasi: ±0, subnormal, batas
/// luap, tak hingga, NaN, seri tepat-setengah, operan berdekatan. Pembantunya diambil dari IR program yang SEBENARNYA.
#[test]
fn fp128_bawaan_bit_identik_dengan_pecahan128() {
    if !ada_clang() { eprintln!("lewati: clang tidak ada"); return; }
    if !(cfg!(target_os = "linux") && cfg!(any(target_arch = "x86_64", target_arch = "aarch64"))) {
        eprintln!("lewati: sasaran ini memakai pecahan128.c untuk semua operasi f128"); return;
    }
    let dir = std::env::temp_dir().join(format!("jrg-fp128-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("p.jrg");
    std::fs::write(&src, "fn main() {\n    let a: f128 = 1.5\n    let b: f128 = 0.25\n    wok(a + b, a - b, a * b, a / b, a < b)\n}\n").unwrap();
    let keluar = Command::new(jrgc()).arg(&src).args(["--emit-llvm", "--no-run", "-o"]).arg(dir.join("p")).env("JRG_F128", "1")
        .output().unwrap();
    assert!(keluar.status.success(), "jrgc gagal:\n{}", String::from_utf8_lossy(&keluar.stderr));
    let ir = std::fs::read_to_string(dir.join("p.ll")).unwrap();
    let mut pembantu = String::new();
    for (i, _) in ir.match_indices("define weak_odr ") {
        let badan = &ir[i..];
        if !badan.split('(').next().unwrap_or("").contains("@jrg.fp128.") { continue; }
        pembantu += &badan[..badan.find("\n}\n").unwrap() + 3];
    }
    for op in ["add", "sub", "mul", "div", "banding"] {
        assert!(pembantu.contains(&format!("@jrg.fp128.{op}(")), "pembantu `jrg.fp128.{op}` tidak ada di IR:\n{}", pembantu);
    }
    std::fs::write(dir.join("pembantu.ll"), pembantu).unwrap();
    std::fs::write(dir.join("uji.c"), PENGGERAK_FP128).unwrap();
    let clang = std::env::var("JRGC_CLANG").unwrap_or_else(|_| "clang".to_string());
    let akar = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let b = Command::new(&clang).arg("-O2").arg("-Wno-override-module").arg(dir.join("uji.c")).arg(dir.join("pembantu.ll"))
        .arg(akar.join("src/llvm/pecahan128.c")).arg("-o").arg(dir.join("uji")).output().unwrap();
    assert!(b.status.success(), "clang gagal:\n{}", String::from_utf8_lossy(&b.stderr));
    let j = Command::new(dir.join("uji")).arg("1000000").output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let teks = String::from_utf8_lossy(&j.stdout);
    assert!(j.status.success(), "fp128 bawaan beda dengan pecahan128.c:\n{}", teks);
    assert_eq!(teks.matches("beda 0").count(), 5, "laporan penguji:\n{}", teks);
}

const PENGGERAK_FP128: &str = r#"
#include <stdio.h>
#include <stdlib.h>
typedef unsigned __int128 u128; typedef unsigned long long u64;
u128 jrg_f128_add(u128, u128); u128 jrg_f128_sub(u128, u128); u128 jrg_f128_mul(u128, u128); u128 jrg_f128_div(u128, u128);
int jrg_f128_banding(u128, u128);
/* Pembantu IR: `fp128` lewat register sama dengan `__float128`; bit diteruskan lewat union. */
typedef union { __float128 f; u128 b; } F;
__float128 ir_add(__float128, __float128) __asm__("jrg.fp128.add");
__float128 ir_sub(__float128, __float128) __asm__("jrg.fp128.sub");
__float128 ir_mul(__float128, __float128) __asm__("jrg.fp128.mul");
__float128 ir_div(__float128, __float128) __asm__("jrg.fp128.div");
int ir_banding(__float128, __float128) __asm__("jrg.fp128.banding");
static u64 s0 = 0x9E3779B97F4A7C15ull, s1 = 0xD1B54A32D192ED03ull;
static u64 acak(void) { u64 a = s0, b = s1; s0 = b; a ^= a << 23; s1 = a ^ b ^ (a >> 17) ^ (b >> 26); return s1 + b; }
static int nan_(u128 x) { return ((x >> 112) & 0x7fff) == 0x7fff && (x << 16); }
static u128 nilai(void) {
    u128 t = (u128)(acak() & 1) << 127, m = ((u128)acak() << 64 | acak()) & (((u128)1 << 112) - 1);
    switch (acak() % 12) {
    case 0: return t;
    case 1: return t | m;
    case 2: return t | ((u128)0x7fff << 112);
    case 3: return t | ((u128)0x7fff << 112) | (m | 1);
    case 4: return t | ((u128)(acak() % 3) << 112) | m;
    case 5: return t | ((u128)(0x7ffe - acak() % 3) << 112) | m;
    case 6: return t | ((u128)(16383 + acak() % 8) << 112) | (m & ~(((u128)1 << (acak() % 112)) - 1));
    default: return t | ((u128)(acak() % 0x7fff) << 112) | m;
    }
}
int main(int argc, char **argv) {
    long n = atol(argv[1]); int gagal = 0;
    const char *nama[] = { "+", "-", "*", "/", "banding" };
    for (int op = 0; op < 5; op++) {
        long beda = 0;
        for (long i = 0; i < n; i++) {
            F a, b; a.b = nilai(); b.b = nilai();
            if (acak() % 8 == 0) b.b = a.b ^ (acak() & 1);
            if (op == 4) { if (jrg_f128_banding(a.b, b.b) != ir_banding(a.f, b.f)) beda++; continue; }
            u128 r; F q;
            switch (op) { case 0: r = jrg_f128_add(a.b, b.b); q.f = ir_add(a.f, b.f); break;
                          case 1: r = jrg_f128_sub(a.b, b.b); q.f = ir_sub(a.f, b.f); break;
                          case 2: r = jrg_f128_mul(a.b, b.b); q.f = ir_mul(a.f, b.f); break;
                          default: r = jrg_f128_div(a.b, b.b); q.f = ir_div(a.f, b.f); }
            /* Payload NaN boleh beda (libgcc meneruskannya; tidak teramati di JRG). */
            if (r != q.b && !(nan_(r) && nan_(q.b))) {
                if (beda++ < 3) printf("%s a=%016llx%016llx b=%016llx%016llx: pecahan %016llx%016llx, ir %016llx%016llx\n", nama[op],
                    (u64)(a.b >> 64), (u64)a.b, (u64)(b.b >> 64), (u64)b.b, (u64)(r >> 64), (u64)r, (u64)(q.b >> 64), (u64)q.b);
            }
        }
        printf("%s beda %ld\n", nama[op], beda);
        gagal |= beda != 0;
    }
    return gagal;
}
"#;

/// Bangun server `src` (`{PORT}` diisi) lalu ukur: (pertumbuhan RSS KB selama 2000 permintaan `/m` sesudah pemanasan, jawaban
/// terakhir). `env` untuk server, `bangun` untuk kompilasinya.
fn ukur_server(nama: &str, src: &str, bangun: &[(&str, &str)], env: &[(&str, &str)]) -> (i64, String) {
    ukur_server_dengan(nama, src, bangun, env, false)
}

/// `sepi`: tidak ada permintaan sama sekali selama tiga detik pengukurannya.
fn ukur_server_dengan(nama: &str, src: &str, bangun: &[(&str, &str)], env: &[(&str, &str)], sepi: bool) -> (i64, String) {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::{Duration, Instant};
    struct Server(std::process::Child);
    impl Drop for Server { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
    let dir = dir_uji(nama);
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let src = src.replace("{PORT}", &port.to_string());
    let file = dir.join("s.jrg");
    std::fs::write(&file, &src).unwrap();
    let bin = dir.join("s.bin");
    let out = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(&bin).arg("--no-run")
        .env("JRG_SOPAN", "1").envs(bangun.iter().copied()).output().unwrap();
    assert!(out.status.success(), "program server tidak terkompilasi di LLVM:\n{}", String::from_utf8_lossy(&out.stderr));
    let rss = |pid: u32| -> i64 {
        std::fs::read_to_string(format!("/proc/{}/status", pid)).ok()
            .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS")).and_then(|l| l.split_whitespace().nth(1)?.parse().ok()))
            .unwrap_or(0)
    };
    let mut c = Command::new(&bin);
    c.envs(env.iter().copied());
    c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let anak = Server(c.spawn().unwrap());
    let batas = Instant::now() + Duration::from_secs(20);
    while Instant::now() < batas && TcpStream::connect(("127.0.0.1", port)).is_err() { std::thread::sleep(Duration::from_millis(50)); }
    let minta = || -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).expect("server sudah mati");
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        write!(s, "GET /m HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
        let mut buf = String::new();
        let _ = s.read_to_string(&mut buf);
        buf.split("\r\n\r\n").nth(1).unwrap_or("").to_string()
    };
    let mut akhir = String::new();
    if sepi { std::thread::sleep(Duration::from_secs(1)) } else { for _ in 0..200 { minta(); } }
    let awal = rss(anak.0.id());
    if sepi { std::thread::sleep(Duration::from_secs(3)) } else { for _ in 0..2000 { akhir = minta(); } }
    let tumbuh = rss(anak.0.id()) - awal;
    if sepi { akhir = minta(); }
    drop(anak);
    let _ = std::fs::remove_dir_all(&dir);
    (tumbuh, akhir)
}

/// #1536: handler `dok::serve` yang lolos Juru Kunci dijalankan di wilayah pribadi yang dikosongkan sesudah jawabannya
/// disalin jembatan. Dulu tiap permintaan tertinggal di arena bersama (plus titipan permintaan/jawaban): ±5 KB per
/// permintaan, dan handler ini (16 KB sampah) ±16 KB. Dengan wilayah dimatikan pertumbuhannya harus terlihat.
#[test]
fn handler_dok_serve_tidak_menumpuk_memori() {
    if lewati_tanpa_clang("handler_dok_serve_tidak_menumpuk_memori") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: karantina ASan menahan memori yang sudah dilepas (sapuan sanitizer)");
        return;
    }
    let src = "package main\nvar HIT = 0\npub fn main() {\n    let r = dok::router_new()\n    dok::router_get(r, \"/m\", |req| {\n        HIT = HIT + 1\n        let s = str::repeat(\"x\", 16000) + str(HIT)\n        dok::text(str(len(s)) + \":\" + req.path)\n    })\n    dok::serve(r, {PORT}, \"127.0.0.1\")\n}\n";
    let (tumbuh, jawab) = ukur_server("serve_mem", src, &[], &[]);
    assert_eq!(jawab, "16004:/m");
    assert!(tumbuh < 4000, "handler bersih menumpuk {} KB untuk 2000 permintaan", tumbuh);
    let (tumbuh_mati, _) = ukur_server("serve_mem_mati", src, &[], &[("JRG_WILAYAH_MATI", "1")]);
    assert!(tumbuh_mati > 16000, "tanpa wilayah handler ini seharusnya menumpuk ±32 MB, terukur {} KB — instrumennya tidak membuktikan apa-apa", tumbuh_mati);
}

/// #1590: goroutine latar (tidur, pekerja channel, penampung lintas tidur) tidak menahan pembersihan memori `dok::serve`, dan
/// lokal yang dipegangnya selama menunggu tetap utuh — dijalankan dengan arena racun. Dulu tiap permintaan ±15 KB tertinggal.
#[test]
fn goroutine_latar_tidak_menahan_memori_dok_serve() {
    if lewati_tanpa_clang("goroutine_latar_tidak_menahan_memori_dok_serve") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: karantina ASan menahan memori yang sudah dilepas (sapuan sanitizer)");
        return;
    }
    let src = r#"package main
struct Sesi { pub nama: string, pub kali: int }
var LOG = "awal"
var KAS = {"a": "0"}
var HIT = 0
var LATAR = "-"
var SALAH = 0
fn main() {
    let r = dok::router_new()
    dok::router_get(r, "/m", |req| {
        HIT += 1
        LOG = req.path + str(HIT) + str::repeat("l", 4000)
        KAS["k" + str(HIT % 40)] = str::repeat("v", HIT % 60)
        dok::text(str(SALAH) + LOG[0:3] + str(len(LATAR) > 0))
    })
    let antre = make_chan(string, 4)
    spawn { loop { time::sleep_ms(1); antre <- "tugas" + LOG[0:2] } }
    spawn {
        var akhir = "tugas"
        loop {
            let j = <-antre
            if j[0:5] != "tugas" || akhir[0:5] != "tugas" { SALAH += 1; eprint("salah: antre") }
            akhir = j + "!"
            LATAR = akhir
        }
    }
    spawn {
        var tampung: []Sesi = []
        var teks = "é"
        var n = 0
        loop {
            tampung = tampung + [Sesi { nama: "n" + LOG[0:1], kali: n }]
            teks = teks + "é"
            time::sleep_ms(1)
            for i, s in tampung { if s.nama[0:1] != "n" || s.kali != n - len(tampung) + 1 + i { SALAH += 1 } }
            if len(teks) != len(tampung) + 1 || teks[len(teks) - 1:] != "é" { SALAH += 1 }
            n += 1
            if len(tampung) >= 50 { tampung = []; teks = "é" }
        }
    }
    dok::serve(r, {PORT}, "127.0.0.1")
}
"#;
    let (tumbuh, jawab) = ukur_server("serve_latar", src, &[], &[("JRG_ARENA_RACUN", "1")]);
    assert_eq!(jawab, "0/m2true");
    assert!(tumbuh < 4000, "server bergoroutine latar menumpuk {} KB untuk 2000 permintaan", tumbuh);
    let (tumbuh_mati, _) = ukur_server("serve_latar_mati", src, &[("JRGC_TANPA_DIAM", "1")], &[]);
    assert!(tumbuh_mati > 12000, "tanpa tunggu yang diam server ini seharusnya menumpuk, terukur {} KB — instrumennya tidak membuktikan apa-apa", tumbuh_mati);
}

/// #1590: petugas latar membereskan sampahnya sendiri selagi tidak ada permintaan sama sekali, juga dengan tunggu di ekor
/// loop. Dulu server yang sepi pengunjung terus menumpuk seluruh sampah petugasnya.
#[test]
fn server_sepi_bergoroutine_latar_tidak_menumpuk() {
    if lewati_tanpa_clang("server_sepi_bergoroutine_latar_tidak_menumpuk") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: karantina ASan menahan memori yang sudah dilepas (sapuan sanitizer)");
        return;
    }
    let src = r#"package main
var KERJA = "k"
fn main() {
    let r = dok::router_new()
    dok::router_get(r, "/m", |req| dok::text(KERJA[0:1] + req.path))
    spawn {
        var n = 0
        loop {
            n += 1
            KERJA = str::repeat("k", 60000)
            time::sleep_ms(1)
            KERJA = "k" + str(n)
            time::sleep_ms(1)
        }
    }
    dok::serve(r, {PORT}, "127.0.0.1")
}
"#;
    let (tumbuh, jawab) = ukur_server_dengan("serve_sepi", src, &[], &[("JRG_ARENA_RACUN", "1")], true);
    assert_eq!(jawab, "k/m");
    assert!(tumbuh < 6000, "server sepi menumpuk {} KB dalam tiga detik", tumbuh);
    let (tumbuh_mati, _) = ukur_server_dengan("serve_sepi_mati", src, &[("JRGC_TANPA_DIAM", "1")], &[], true);
    assert!(tumbuh_mati > 15000, "tanpa tunggu yang diam server sepi ini seharusnya menumpuk, terukur {} KB — instrumennya tidak membuktikan apa-apa", tumbuh_mati);
}

/// #1537: handler yang menulis `var` modul berpenyangga (teks, dict, larik struct) dibereskan pelayanan: `var`-nya diboyong
/// begitu tidak ada handler yang tersisa. Dulu tiap permintaan menumpuk seluruh sampahnya. Dijalankan dengan arena racun.
#[test]
fn handler_yang_menulis_var_modul_tidak_menumpuk_memori() {
    if lewati_tanpa_clang("handler_yang_menulis_var_modul_tidak_menumpuk_memori") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: karantina ASan menahan memori yang sudah dilepas (sapuan sanitizer)");
        return;
    }
    let src = "package main\nstruct Sesi { pub nama: string, pub kali: int }\nvar LOG = \"awal\"\nvar KAS = {\"a\": \"0\"}\nvar SESI = [Sesi { nama: \"x\", kali: 0 }]\nvar HIT = 0\nfn catat(p: string) {\n    HIT += 1\n    LOG = p + str(HIT) + str::repeat(\"l\", 400)\n    KAS[\"k\" + str(HIT % 40)] = str::repeat(\"v\", HIT % 60)\n    SESI[0] = Sesi { nama: \"orang\" + str(HIT), kali: SESI[0].kali + 1 }\n    if len(SESI) < 5 { SESI = arr::push(SESI, Sesi { nama: \"s\" + str(HIT), kali: HIT }) }\n}\npub fn main() {\n    let r = dok::router_new()\n    dok::router_get(r, \"/m\", |req| {\n        let s = str::repeat(\"x\", 16000)\n        catat(req.path)\n        dok::text(str(len(s)) + LOG[0:3] + str(SESI[0].kali) + \":\" + str(len(KAS)) + SESI[len(SESI) - 1].nama + str(len(KAS[\"k7\"])))\n    })\n    dok::serve(r, {PORT}, \"127.0.0.1\")\n}\n";
    let (tumbuh, jawab) = ukur_server("serve_modul", src, &[], &[("JRG_ARENA_RACUN", "1")]);
    assert_eq!(jawab, "16000/m22200:41s47");
    assert!(tumbuh < 4000, "handler yang menulis `var` modul menumpuk {} KB untuk 2000 permintaan", tumbuh);
    let (tumbuh_mati, _) = ukur_server("serve_modul_mati", src, &[("JRGC_TANPA_BOYONG_MODUL", "1")], &[]);
    assert!(tumbuh_mati > 16000, "tanpa pemboyongan handler ini seharusnya menumpuk ±32 MB, terukur {} KB — instrumennya tidak membuktikan apa-apa", tumbuh_mati);
}

/// #1607: yang sama untuk handler yang menulis variabel TANGKAPANNYA, langsung dan lewat closure lain. Dengan arena racun.
#[test]
fn handler_yang_menulis_tangkapan_tidak_menumpuk_memori() {
    if lewati_tanpa_clang("handler_yang_menulis_tangkapan_tidak_menumpuk_memori") { return; }
    if std::env::var("JRGC_BATAS_MEMORI").is_ok_and(|v| v.trim().is_empty()) {
        eprintln!("lewati: karantina ASan menahan memori yang sudah dilepas (sapuan sanitizer)");
        return;
    }
    let src = "package main\nstruct Sesi { pub nama: string, pub kali: int }\npub fn main() {\n    let r = dok::router_new()\n    var log = \"awal\"\n    var kas = {\"a\": \"0\"}\n    var sesi = [Sesi { nama: \"x\", kali: 0 }]\n    var hit = 0\n    let catat = |p: string| {\n        kas[\"k\" + str(hit % 40)] = str::repeat(\"v\", hit % 60)\n        sesi[0] = Sesi { nama: p + str(hit), kali: sesi[0].kali + 1 }\n        if len(sesi) < 5 { sesi = arr::push(sesi, Sesi { nama: \"s\" + str(hit), kali: hit }) }\n    }\n    dok::router_get(r, \"/m\", |req| {\n        let s = str::repeat(\"x\", 16000)\n        hit += 1\n        log = req.path + str(hit) + str::repeat(\"l\", 400)\n        catat(req.path)\n        dok::text(str(len(s)) + log[0:3] + str(sesi[0].kali) + \":\" + str(len(kas)) + sesi[len(sesi) - 1].nama + str(len(kas[\"k7\"])))\n    })\n    dok::serve(r, {PORT}, \"127.0.0.1\")\n}\n";
    let (tumbuh, jawab) = ukur_server("serve_sel", src, &[], &[("JRG_ARENA_RACUN", "1")]);
    assert_eq!(jawab, "16000/m22200:41s47");
    assert!(tumbuh < 4000, "handler yang menulis tangkapannya menumpuk {} KB untuk 2000 permintaan", tumbuh);
    let (tumbuh_mati, _) = ukur_server("serve_sel_mati", src, &[("JRGC_TANPA_BOYONG_SEL", "1")], &[]);
    assert!(tumbuh_mati > 16000, "tanpa pemboyongan handler ini seharusnya menumpuk ±32 MB, terukur {} KB — instrumennya tidak membuktikan apa-apa", tumbuh_mati);
}

/// `u128` mulai 2^127 di lajur SIMD dan lawan pecahan (#1571, #1572). Mesin acuan belum memuat nilainya, jadi jawabannya
/// ditulis di sini, bukan dibandingkan.
#[test]
fn u128_atas_tetap_positif_di_lajur_dan_banding() {
    if !ada_clang() { return; }
    let src = r#"package main
fn uji(nama: string, r: Result<string, Galat>) { match r { Ok(v) => wok(nama, v), Err(g) => wok(nama, g.pesan) } }
pub fn main() {
  let u = (170141183460469231731687303715884105727 as u128) + (1 as u128)
  let atas = u + (170141183460469231731687303715884105727 as u128)
  uji("a", tangkap(|| str(f32x4(u, 0.0, 0.0, 0.0)[0] > 0.0)))
  uji("b", tangkap(|| str(f64x2(u, 0.0)[0] == u)))
  uji("c", tangkap(|| str(i64x2(u, 0))))
  uji("d", tangkap(|| str(u32x4(u, 0, 0, 0))))
  uji("e", tangkap(|| str(f64x2(atas, 0.0))))
  uji("f", tangkap(|| str(f32x4(atas, 0.0, 0.0, 0.0))))
  uji("g", tangkap(|| { var v = u64x2(1, 2); v[1] = u; str(v) }))
  uji("h", tangkap(|| str(u64x2::splat(u))))
  wok(atas > 1.0, atas < 340282366920938463463374607431768211456.0, u > -1.0, u != math::NAN)
}
"#;
    let dir = dir_uji("u128_atas");
    let file = dir.join("u.jrg");
    std::fs::write(&file, src).unwrap();
    let o = Command::new(jrgc()).arg(&file).arg("--emit-llvm").arg("-o").arg(dir.join("u.elf"))
        .env("JRG_SIMD", "1").env("JRG_SOPAN", "1").output().expect("jalankan jrgc");
    let _ = std::fs::remove_dir_all(&dir);
    let keluar = String::from_utf8_lossy(&o.stdout).to_string();
    let (u, atas) = ("170141183460469231731687303715884105728", "340282366920938463463374607431768211455");
    let harus = format!("a true\nb true\n\
        c lajur ke-0 `i64x2` tidak bisa berisi `{u}` (di luar `i64`)\n\
        d lajur ke-0 `u32x4` tidak bisa berisi `{u}` (di luar `u32`)\n\
        e lajur ke-0 `f64x2` tidak bisa berisi bilangan bulat `{atas}` (tidak terwakili tepat)\n\
        f lajur ke-0 `f32x4` tidak bisa berisi bilangan bulat `{atas}` (tidak terwakili tepat)\n\
        g lajur ke-1 `u64x2` tidak bisa berisi `{u}` (di luar `u64`)\n\
        h `u64x2::splat`: lajur tidak bisa berisi `{u}` (di luar `u64`)\ntrue true true true\n");
    assert_eq!(keluar, harus, "stderr: {}", String::from_utf8_lossy(&o.stderr));
}
