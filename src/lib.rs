// src/lib.rs
// Library crate root — mengekspos semua modul publik untuk dipakai

extern crate alloc;
// Tes modul `inti/` dijalankan di sini: berkasnya dikompilasi sekali lagi khusus untuk tes, item privatnya terjangkau.
#[cfg(test)] #[allow(dead_code)] #[path = "../inti/src/json_inti.rs"] mod uji_json_inti;
#[cfg(test)] #[allow(dead_code)] #[path = "../inti/src/kutip_inti.rs"] mod uji_kutip_inti;
#[cfg(test)] #[allow(dead_code)] #[path = "../inti/src/regex_inti.rs"] mod uji_regex_inti;
#[cfg(test)] #[allow(dead_code)] #[path = "../inti/src/kripto_inti.rs"] mod uji_kripto_inti;
pub mod antrean;
pub mod sinkron;
pub mod opsi;
pub mod ruang_tipe;
pub mod hash_cepat;
pub use inti::json_inti;
pub mod simd;
pub use inti::kutip_inti;
pub mod pecahan_c;
pub mod f128;
pub use inti::kripto_inti;
pub use inti::kripto_cepat;
pub use inti::kompres;
pub use inti::saran_inti;
pub use inti::nilai_k;
pub use inti::kalimat_inti;
pub use inti::numerik_inti;
pub use inti::teks_inti;
pub use inti::semver_inti;
pub use inti::gzip_inti;
pub use inti::xml_inti;
pub use inti::url_inti;
pub use inti::toml_inti;
pub use inti::form_inti;
pub use inti::web_inti;
pub use inti::jalur_inti;
pub use inti::arsip_inti;
pub mod inti_mini;
pub mod diag;
pub mod host;
pub mod pipa;
pub mod lexer;
pub mod parser;
pub mod interpreter;

#[allow(dead_code, unused_imports)]
pub mod ffi;

pub mod canvas;
pub mod profiler;
pub mod module;
pub mod editor_src;
pub mod vm;
pub mod jit;

/// Backend ketiga: lowering AST ke LLVM IR, lalu native lewat `clang`.
pub mod llvm;
pub mod wasm;
pub mod bebas;

/// Bahasa pesan JRG (Indonesia/Inggris) dan penerjemah pesan di pintu keluar.
pub mod terjemah;

/// `println!` dalam bahasa pesan yang berlaku (lihat `terjemah`).
#[macro_export]
macro_rules! cetak_t { ($($a:tt)*) => { println!("{}", $crate::terjemah::t(&format!($($a)*))) } }
/// `eprintln!` dalam bahasa pesan yang berlaku.
#[macro_export]
macro_rules! ecetak_t { ($($a:tt)*) => { { $crate::host::siram(); eprintln!("{}", $crate::terjemah::t(&format!($($a)*))) } } }

pub mod fmt;
pub mod uji;
pub mod bantu;
pub mod argumen;
pub mod lebar;
pub mod term;
pub mod putar;
pub mod baris;
pub mod repl;
pub mod hotreload;
pub mod lsp;
#[cfg(not(target_arch = "wasm32"))]
pub mod jrgm;
#[cfg(not(target_arch = "wasm32"))]
pub mod jrgi;
pub mod stdlib;
pub mod wokwok;
pub mod suara;

/// Library "full power" all-in-one: networking, HTTP server/client, JSON,
/// numerik tajam, dan logging — lihat `dok::mod` untuk ringkasan API.
pub mod dok;

/// Versi yang dijawab `--version`. Biner rilis menyebut tanggal bangunnya: satu nomor versi bisa dibangun ulang.
pub fn versi() -> &'static str {
    static V: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    V.get_or_init(|| match option_env!("JRG_TANGGAL_BUILD") {
        Some(t) if !t.is_empty() => format!("{} ({})", env!("CARGO_PKG_VERSION"), t),
        _ => env!("CARGO_PKG_VERSION").to_string(),
    })
}
