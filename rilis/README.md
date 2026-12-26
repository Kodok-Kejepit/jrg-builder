# Merilis JRG

Folder ini berisi perkakas untuk membuat rilis. Rilisnya sendiri dibuat lewat tag git.

| Berkas | Gunanya |
|---|---|
| [`VERSI.md`](VERSI.md) | aturan penomoran versi dan apa yang dihitung memutus |
| `bungkus.sh` | bangun, bungkus, dan hitung checksum untuk platform mesin ini |
| `uji_asap.sh` | uji cepat atas biner jadi: versi, uji konformans di dua mesin, satu proyek `jrgm`, `--emit-llvm` |
| `susun_manifes.py` | susun `manifes.json` dari berkas-berkas bungkusan |
| `periksa_manifes.py` | pastikan manifes cocok dengan berkasnya |
| `pasang.sh`, `pasang.ps1` | pemasang untuk pemakai, tanpa toolchain Rust; yang kedua untuk Windows |
| `ikon/` | ikon berkas `.jrg` dan `jrgm.toml` beserta pemasangnya; ikut di tiap arsip |
| `manifes.contoh.json` | bentuk manifesnya |
| `../.github/workflows/rilis.yml` | membangun semua platform saat tag didorong |
| `../.github/workflows/uji.yml` | tes tiap ada dorongan |

## Langkah merilis

```sh
# 1. Pastikan semua tes hijau
cargo test --release -j 1 --no-fail-fast

# 2. Naikkan versi di Cargo.toml, lalu ubah `## [Belum dirilis]` di CHANGELOG.md
#    jadi `## [0.6.5] — <tanggal>`

# 3. Coba bungkusannya di mesin sendiri
sh rilis/bungkus.sh
sh rilis/uji_asap.sh target/release 0.6.5

# 4. Buat tag dan dorong; workflow rilis membangun semua platform
git tag -a v0.6.5 -m "v0.6.5"
git push origin v0.6.5
```

Langkah 3 menangkap kesalahan isi arsip sebelum sampai ke runner.

## Platform

| Platform | Dibangun di | Diuji di sana |
|---|---|---|
| `linux-x86_64` | `ubuntu-22.04` (glibc 2.35) | ya |
| `linux-aarch64` | `ubuntu-22.04-arm` (glibc 2.35) | ya |
| `macos-aarch64` | `macos-latest` | ya |
| `macos-x86_64` | `macos-latest` (target Intel) | kalau runnernya punya Rosetta |
| `windows-x86_64` | `windows-latest` | ya |
| `android-aarch64` (Termux) | `ubuntu-latest` dengan NDK | tidak, biner Android cuma jalan di HP |

Workflow rilis yang dijalankan manual dari tab Actions membangun semuanya dan mencoba memasangnya, tapi tidak menerbitkan apa pun;
yang terbit cuma dari tag. Biner Linux wajib jalan di glibc 2.35 dan biner Windows tidak boleh butuh paket Visual C++:
`uji_asap.sh` menggagalkan rilis kalau tidak.

Yang diuji di runner adalah biner jadinya, lewat `uji_asap.sh`. Arsip tiap platform membawa `jrgc`, `jrgm`, dan
pustaka untuk `--emit-llvm` (runtime dan jembatan builtin), jadi pemakai cukup memasang `clang` untuk mengompilasi
program jadi native. `pasang.sh` menaruh pustakanya di `../lib/jrg` dari folder binernya, dan di Termux memasang ke
`$PREFIX/bin`. Di Windows `--emit-llvm` belum diuji, jadi belum dijanjikan.
