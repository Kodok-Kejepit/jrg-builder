// Sidik penerjemah di nama simbol ekspor (`build_sidik.rs`).
include!("build_sidik.rs");

fn main() {
    tulis_sidik();
    // Bawaannya jalur mesin PEMBANGUN, yang tidak ada di Mac pemakai; `jrgc` memasang rpath ke folder pustakanya (#1611).
    if std::env::var("CARGO_CFG_TARGET_VENDOR").as_deref() == Ok("apple") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/libjrgjembatan.dylib");
    }
}
