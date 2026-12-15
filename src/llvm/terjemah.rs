// src/llvm/terjemah.rs — tabel terjemahan galat yang ditanam di biner `--emit-llvm`: pola yang tiap potongan
// Indonesianya muncul di teks konstanta biner itu atau di literal unit runtime yang TERTAUT (`runtime/src/bahasa.rs`).

use std::sync::OnceLock;

/// `(unit, jalur, isi)`: sumber runtime yang literalnya bisa tercetak. Nama unit = nama modulnya di runtime, jadi
/// sebutan `unit::` di unit lain berarti ketergantungan; beberapa berkas boleh satu unit (`canvas`).
macro_rules! unit { ($n:literal, $p:literal) => { ($n, $p, include_str!(concat!("../../", $p))) } }
const UNIT: &[(&str, &str, &str)] = &[
    unit!("lib", "runtime/src/lib.rs"), unit!("bahasa", "runtime/src/bahasa.rs"), unit!("mini", "runtime/src/mini.rs"),
    unit!("primitif", "src/llvm/primitif.c"), unit!("korutin", "src/llvm/korutin.c"),
    unit!("jaga_stack", "src/llvm/jaga_stack.c"), unit!("korutin_wasm", "src/llvm/korutin_wasm.c"),
    unit!("android", "src/llvm/android.c"), unit!("lebar", "src/llvm/lebar.c"), unit!("ryu", "src/llvm/ryu.c"),
    unit!("pecahan", "src/llvm/pecahan.c"), unit!("pecahan128", "src/llvm/pecahan128.c"),
    unit!("numerik_inti", "inti/src/numerik_inti.rs"), unit!("web_inti", "inti/src/web_inti.rs"),
    unit!("kripto_inti", "inti/src/kripto_inti.rs"), unit!("kripto_cepat", "inti/src/kripto_cepat.rs"),
    unit!("kripto_cepat", "inti/src/kripto_cepat_kosong.rs"),
    unit!("canvas", "runtime/src/canvas/mod.rs"), unit!("canvas", "inti/src/canvas/mod.rs"),
    unit!("canvas", "inti/src/canvas/layan.rs"),
    unit!("canvas", "inti/src/canvas/png_baca.rs"), unit!("canvas", "inti/src/canvas/png.rs"),
    unit!("canvas", "inti/src/canvas/inti.rs"), unit!("canvas", "inti/src/canvas/lanjut.rs"),
    unit!("canvas", "inti/src/canvas/pena.rs"), unit!("canvas", "inti/src/canvas/matek.rs"),
    unit!("arsip_inti", "inti/src/arsip_inti.rs"), unit!("form_inti", "inti/src/form_inti.rs"),
    unit!("gzip_inti", "inti/src/gzip_inti.rs"), unit!("jalur_inti", "inti/src/jalur_inti.rs"),
    unit!("json_inti", "inti/src/json_inti.rs"), unit!("kalimat_inti", "inti/src/kalimat_inti.rs"),
    unit!("kompres", "inti/src/kompres.rs"), unit!("kutip_inti", "inti/src/kutip_inti.rs"),
    unit!("nilai_k", "inti/src/nilai_k.rs"), unit!("regex_inti", "inti/src/regex_inti.rs"),
    unit!("saran_inti", "inti/src/saran_inti.rs"), unit!("semver_inti", "inti/src/semver_inti.rs"),
    unit!("teks_inti", "inti/src/teks_inti.rs"), unit!("terjemah_inti", "inti/src/terjemah_inti.rs"),
    unit!("toml_inti", "inti/src/toml_inti.rs"), unit!("url_inti", "inti/src/url_inti.rs"),
    unit!("xml_inti", "inti/src/xml_inti.rs"),
];

/// Akar yang selalu tertaut. `mini` (jembatan mini) cuma kalau ia bisa menjawab tanpa pustaka (`Jembatan::Mini`).
/// `canvas` jadi akar kalau IR memanggil `@jrg_kanvas_*`.
const AKAR: &[&str] = &["lib", "bahasa", "primitif", "korutin", "jaga_stack", "korutin_wasm", "android", "lebar", "ryu",
    "pecahan", "pecahan128"];

/// Unit yang tersebut `nama::` atau dialiaskan `nama as` di sumber `isi` (tanpa huruf/`_` tepat di depannya).
fn sebutan(isi: &str) -> Vec<&'static str> {
    let batas = |i: usize| !isi[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_');
    let mut v: Vec<&'static str> = UNIT.iter().map(|u| u.0).filter(|n| {
        [format!("{}::", n), format!("{} as ", n)].iter().any(|p| isi.match_indices(p.as_str()).any(|(i, _)| batas(i)))
    }).collect();
    v.dedup();
    v
}

/// Unit yang terjangkau dari `akar` lewat sebutan, transitif.
fn terjangkau(akar: &[&'static str]) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = akar.to_vec();
    let mut i = 0;
    while i < v.len() {
        let n = v[i];
        for (_, _, isi) in UNIT.iter().filter(|u| u.0 == n) {
            for m in sebutan(isi) { if !v.contains(&m) { v.push(m) } }
        }
        i += 1;
    }
    v
}

/// Literal teks unit-unit `pilih` (yang bisa dicetak runtime). Sambungan baris di dalam literal (`\` + baris baru di
/// Rust) dan literal C bersebelahan (`"a" "b"`) dirapatkan.
fn teks_unit(pilih: impl Fn(&str) -> bool) -> String {
    let mut s = String::new();
    for (_, _, isi) in UNIT.iter().filter(|u| pilih(u.0)) { literal(isi, &mut s); }
    s
}

/// Literal seluruh runtime dan per berkas, sekali per proses (untuk pola sambungan, lihat `definisi`).
fn semua() -> &'static (String, Vec<String>) {
    static T: OnceLock<(String, Vec<String>)> = OnceLock::new();
    T.get_or_init(|| (teks_unit(|_| true), UNIT.iter().map(|u| { let mut s = String::new(); literal(u.2, &mut s); s }).collect()))
}

fn literal(isi: &str, out: &mut String) {
    let b = isi.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => { while i < b.len() && b[i] != b'\n' { i += 1; } }
            b'\'' => {
                // Literal karakter (`'"'`, `'\\'`) dilompati; selain itu umur (`'a`).
                if b.get(i + 1) == Some(&b'\\') && b.get(i + 3) == Some(&b'\'') { i += 4 }
                else if b.get(i + 2) == Some(&b'\'') { i += 3 } else { i += 1 }
            }
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' && b.get(i + 1) == Some(&b'\n') {
                        i += 2;
                        while i < b.len() && (b[i] == b' ' || b[i] == b'\t') { i += 1; }
                        continue;
                    }
                    if b[i] == b'\\' {
                        match b.get(i + 1) {
                            Some(b'n') => { out.push('\n'); i += 2; continue }
                            Some(&c @ (b'"' | b'\\' | b'\'')) => { out.push(c as char); i += 2; continue }
                            _ => {}
                        }
                    }
                    let mulai = i;
                    i += if b[i] == b'\\' { 2 } else { 1 };
                    while i < b.len() && (b[i] & 0xC0) == 0x80 { i += 1; }
                    out.push_str(&isi[mulai..i.min(b.len())]);
                }
                i += 1;
                let mut j = i;
                while j < b.len() && b[j].is_ascii_whitespace() { j += 1; }
                if !(j > i && b.get(j) == Some(&b'"')) { out.push('\n'); }
            }
            _ => i += 1,
        }
    }
}

/// Sidik penerjemah `jrgc` (`inti::terjemah_inti::sidik`; daftar berkasnya sama dengan `jembatan/build_sidik.rs`).
pub(crate) const SIDIK: u64 = ::inti::terjemah_inti::sidik(&[include_bytes!("../terjemah/en.rs"),
    include_bytes!("../terjemah/mesin.rs"), include_bytes!("../../inti/src/terjemah_inti.rs")]);

/// Jembatan biner ini. `Pustaka`: `libjrgjembatan` (`jrgc` utuh) ditautkan dan menerjemahkan (`jrg_terjemah_lain`). `Mini`: kernel `--bebas`, jembatan
/// mini runtime menjawab builtin murninya sendiri. `Tidak`: `@jrg_jembatan` cuma pintu titipan, tak ada kalimat dari sana.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Jembatan { Pustaka, Mini, Tidak }

/// Global tabel untuk `jrg_terjemah_pasang`: pola dari konstanta biner ini dan unit runtime yang TERTAUT, plus pola
/// "sambungan" (cuma terbaca di gabungan seluruh runtime). Biner berpustaka jembatan menyerahkan penerjemahan ke `jrgc`
/// di jembatan; alasannya di dokumentasi/src/llvm/terjemah.md.
pub(crate) fn definisi(konstanta: &[(String, Vec<u8>)], externs: &std::collections::HashSet<String>,
                        jb: Jembatan) -> String {
    let mut program = String::new();
    for (_, b) in konstanta {
        program.push_str(&String::from_utf8_lossy(b));
        program.push('\n');
    }
    let mut akar = AKAR.to_vec();
    if externs.iter().any(|e| e.starts_with("jrg_kanvas_")) { akar.push("canvas"); }
    if jb == Jembatan::Mini && externs.contains("jrg_jembatan") { akar.push("mini"); }
    let tertaut = terjangkau(&akar);
    let rt = teks_unit(|n| tertaut.contains(&n));
    let (penuh, per_berkas) = semua();
    let ada = |t: &str, id: &str| id.split("{}").all(|s| s.is_empty() || t.contains(s));
    let blob = crate::terjemah::blob_tersaring(|id| {
        id.split("{}").all(|s| s.is_empty() || rt.contains(s) || program.contains(s))
            || (ada(penuh, id) && !per_berkas.iter().any(|t| ada(t, id)))
    });
    // N4 (rencana-rilis-nol-overhead): tabel DEFLATE, dibongkar runtime saat galat pertama — 19,5 → ±7 KB di kernel.
    let asli: Vec<u8> = blob.into_bytes();
    let z = crate::kompres::deflate(&asli);
    let mut ir = format!("@jrg_terjemah_teks = private constant [{} x i8] c\"{}\"\n@jrg_terjemah_n = private constant i64 {}\n\
        @jrg_terjemah_z = private constant i64 {}\n",
        z.len().max(1), if z.is_empty() { "\\00".to_string() } else { z.iter().map(|b| format!("\\{:02X}", b)).collect::<String>() },
        asli.len(), z.len());
    // Sidik di nama simbol: jembatan versi lain tidak tertaut, `.so` yang ditukar ditolak pemuat sebelum `main`.
    if jb == Jembatan::Pustaka {
        ir.push_str(&format!("declare ptr @jrg_jembatan_terjemah_{s:016x}(ptr, i64, ptr)\n\
            @jrg_terjemah_lain = global ptr @jrg_jembatan_terjemah_{s:016x}\n", s = SIDIK));
    }
    ir
}

#[cfg(test)]
mod uji {
    use super::{sebutan, terjangkau, UNIT};

    /// Penyaring GAGAL KERAS kalau runtime membawa modul atau berkas sumber yang tidak dikenalnya: modul tak dikenal
    /// tidak pernah jadi akar atau sebutan, jadi pesannya hilang diam-diam dari tabel mode Inggris.
    #[test]
    fn tiap_modul_runtime_dikenal_penyaring() {
        const BUKAN_PESAN: &[(&str, &str)] = &[
            ("tests", "tes unit runtime"), ("kripto_cepat", "sebaris di lib.rs, ikut unit lib"),
            ("json_llvm", "sebaris di lib.rs, ikut unit lib"), ("jembatan", "cuma cfg jrg_gabung (wasm), tabel utuh"),
        ];
        let akar = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let kenal = |n: &str| UNIT.iter().any(|u| u.0 == n) || BUKAN_PESAN.iter().any(|b| b.0 == n);
        let mut asing = Vec::new();
        for (berkas, awalan) in [("runtime/src/lib.rs", ""), ("inti/src/lib.rs", "pub ")] {
            let isi = std::fs::read_to_string(akar.join(berkas)).unwrap();
            for b in isi.lines() {
                let t = b.trim_start();
                let nama = t.strip_prefix(&format!("{}mod ", awalan)).or_else(|| t.strip_prefix("use inti::"))
                    .map(|r| r.trim_end_matches(|c: char| c == ';' || c == '{' || c == ' '));
                if let Some(n) = nama.filter(|n| n.chars().all(|c| c.is_alphanumeric() || c == '_')) {
                    if !kenal(n) { asing.push(format!("{}: {}", berkas, n)); }
                }
            }
        }
        for dir in ["runtime/src", "runtime/src/canvas", "inti/src", "inti/src/canvas", "src/llvm"] {
            for e in std::fs::read_dir(akar.join(dir)).unwrap().flatten() {
                let p = format!("{}/{}", dir, e.file_name().to_string_lossy());
                let jenis = p.ends_with(".rs") && !dir.starts_with("src") || p.ends_with(".c");
                let lewat = p.ends_with("/lib.rs") && dir == "inti/src";
                if jenis && !lewat && !UNIT.iter().any(|u| u.1 == p) { asing.push(format!("berkas {}", p)); }
            }
        }
        assert!(asing.is_empty(), "penyaring tabel terjemah tidak mengenal: {:?} — tambahkan ke `UNIT` (dengan jalurnya) \
            atau ke BUKAN_PESAN beserta alasannya", asing);
    }

    /// Akar tanpa kanvas tidak menarik modul pustaka; kanvas menarik pembongkar PNG-nya.
    #[test]
    fn jangkauan_mengikuti_sebutan() {
        let dasar = terjangkau(super::AKAR);
        for m in ["json_inti", "kutip_inti", "regex_inti"] { assert!(dasar.contains(&m), "{} hilang dari {:?}", m, dasar) }
        for m in ["toml_inti", "xml_inti", "url_inti", "canvas", "mini"] { assert!(!dasar.contains(&m), "{} ikut {:?}", m, dasar) }
        let mut k = super::AKAR.to_vec();
        k.push("canvas");
        assert!(terjangkau(&k).contains(&"kompres"));
        let mut s = sebutan("x.saran_inti::a + crate::kompres::b + bukan_kompres::c; use kripto_inti as k;");
        s.sort();
        assert_eq!(s, ["kompres", "kripto_inti", "saran_inti"]);
        assert!(terjangkau(super::AKAR).contains(&"kripto_inti"), "`lib.rs` memakai `use kripto_inti as k`");
    }
}
