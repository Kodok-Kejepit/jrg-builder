// src/jrgi/main.rs — biner `jrgi`: badannya `jrgc::jrgi` di crate lib, satu salinan dengan `jrgc --jrgi`.

fn main() {
    jrgc::term::pasang_pengait_panik();
    jrgc::jrgi::utama(std::env::args().collect());
}
