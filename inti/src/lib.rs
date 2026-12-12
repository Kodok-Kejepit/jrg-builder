// inti/src/lib.rs — inti bersama tanpa std: `jrgc` dan runtime LLVM (`jrgrt`) memakai berkas yang SAMA, bukan salinan.
// Tiap modul cuma merujuk modul di crate ini (`crate::x`); kedua pemakai mengekspornya ulang di akarnya.
#![no_std]
extern crate alloc;

pub mod arsip_inti;
pub mod form_inti;
pub mod gzip_inti;
pub mod jalur_inti;
pub mod json_inti;
pub mod kalimat_inti;
pub mod kompres;
pub mod kutip_inti;
pub mod nilai_k;
pub mod regex_inti;
pub mod saran_inti;
pub mod semver_inti;
pub mod teks_inti;
pub mod terjemah_inti;
pub mod toml_inti;
pub mod url_inti;
pub mod xml_inti;
