// inti/src/kripto_cepat_kosong.rs — `kripto_cepat` tanpa fitur `std` (runtime LLVM, `--bebas`): tak ada jalur perangkat
// keras, jadi `kripto_inti` selalu memakai jalur skalar yang sama persis dengan `jrgc` sebelum SHA-NI/AES-NI.
pub fn sha256(_: &mut [u32; 8], _: &[u8]) -> bool { false }
pub fn aes_ada() -> bool { false }
pub fn aes_sandi(_: &[u8; 16], _: &[[u8; 16]; 15]) -> [u8; 16] { unreachable!() }
pub fn aes_buka(_: &[u8; 16], _: &[[u8; 16]; 15]) -> [u8; 16] { unreachable!() }
