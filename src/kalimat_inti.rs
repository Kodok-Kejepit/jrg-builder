// src/kalimat_inti.rs — kalimat galat bersama yang juga dipakai inti `no_std` (`numerik_inti`).
// SALINAN PERSISNYA di `runtime/src/kalimat_inti.rs`, dijaga tes; interpreter mengimpornya dari sini.
use alloc::format;
use alloc::string::String;

pub fn pesan_arg_harus_array(fname: &str, ke: usize, dapat: &str) -> String {
    format!("{}: argumen ke-{} harus array, dapat `{}`", fname, ke, dapat)
}

pub fn pesan_nan_tak_terurut(nama: &str) -> String {
    format!("{}: array mengandung NaN, urutannya tidak terdefinisi", nama)
}
