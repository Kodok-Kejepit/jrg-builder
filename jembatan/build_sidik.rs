// Dipakai `jembatan/build.rs` dan `wasm-rt/build.rs`: nama simbol penerjemah `jrg_jembatan_terjemah_<sidik>`
// (`inti::terjemah_inti::sidik`). Daftar berkasnya harus sama dengan `llvm::terjemah::SIDIK` — tes penautan memeriksanya.
const BERKAS_SIDIK: &[&str] = &["src/terjemah/en.rs", "src/terjemah/mesin.rs", "inti/src/terjemah_inti.rs"];

fn tulis_sidik() {
    let akar = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let isi: Vec<Vec<u8>> = BERKAS_SIDIK.iter().map(|b| {
        println!("cargo:rerun-if-changed={}", akar.join(b).display());
        std::fs::read(akar.join(b)).unwrap_or_else(|e| panic!("{}: {}", b, e))
    }).collect();
    let bagian: Vec<&[u8]> = isi.iter().map(|v| v.as_slice()).collect();
    let s = inti::terjemah_inti::sidik(&bagian);
    let keluar = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("sidik_terjemah.rs");
    std::fs::write(keluar, format!("#[export_name = \"jrg_jembatan_terjemah_{:016x}\"]\n\
        pub unsafe extern \"C\" fn jrg_jembatan_terjemah_bersidik(p: *const u8, n: i64, keluar: *mut i64) -> *const u8 {{\n\
        \x20   terjemah_untuk_runtime(p, n, keluar)\n}}\n", s)).unwrap();
}
