// inti/src/lib.rs — inti bersama tanpa std: `jrgc` dan runtime LLVM (`jrgrt`) memakai berkas yang SAMA, bukan salinan.
// Tiap modul cuma merujuk modul di crate ini (`crate::x`); kedua pemakai mengekspornya ulang di akarnya.
#![no_std]
extern crate alloc;
// Fitur `std` (dinyalakan `jrgc`): jalur perangkat keras `kripto_cepat` dan method pecahan bawaan untuk `canvas`.
#[cfg(feature = "std")]
extern crate std;

pub mod arsip_inti;
pub mod canvas;
#[cfg(feature = "std")]
pub mod kripto_cepat;
#[cfg(not(feature = "std"))]
#[path = "kripto_cepat_kosong.rs"]
pub mod kripto_cepat;
pub mod kripto_inti;
pub mod numerik_inti;
pub mod web_inti;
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
