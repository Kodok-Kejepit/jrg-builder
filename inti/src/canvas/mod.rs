// inti/src/canvas/mod.rs — berkas bersama `Canvas::` (rasteriser, PNG, layanan method) untuk `jrgc` dan runtime LLVM;
// masing-masing punya `canvas/mod.rs` sendiri (jendela, jembatan nilai) yang mengekspor ulang modul ini.
pub mod inti;
pub mod lanjut;
pub mod layan;
#[cfg(not(feature = "std"))]
pub mod matek;
/// Dengan `std` `floor`, `sin` dan kawannya method bawaan, jadi tak ada yang perlu diisi.
#[cfg(feature = "std")]
pub mod matek {}
pub mod pena;
pub mod png;
pub mod png_baca;
pub use self::inti::*;
