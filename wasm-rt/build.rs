// Sumber runtime yang disertakan memegang alokator dan penanganan panik sendiri; di sini std yang memegangnya.
// Jembatan ikut sebagai modul, jadi sidik penerjemahnya ditulis di sini juga (`jembatan/build_sidik.rs`).
include!("../jembatan/build_sidik.rs");

fn main() {
    println!("cargo:rustc-cfg=jrg_gabung");
    tulis_sidik();
}
