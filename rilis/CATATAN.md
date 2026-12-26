Biner 0.6.5 di halaman ini sudah diganti dengan yang baru; nomornya tetap. Yang lama menjawab `jrgc 0.6.5`, yang baru
`jrgc 0.6.5 (<tanggal>)`. Kalau JRG sudah terpasang, jalankan lagi pemasangnya:

```sh
curl -fsSL https://raw.githubusercontent.com/Olsyren/jrg/main/rilis/pasang.sh | sh    # Linux, macOS, Termux
irm https://raw.githubusercontent.com/Olsyren/jrg/main/rilis/pasang.ps1 | iex           # Windows (PowerShell)
```

## Memutus

- **`f32` sekarang pecahan 32 bit sungguhan** di semua mesin; dulu cuma nama lain `float`. `let x: f32 = 0.1` dibulatkan
  ke 32 bit, `f32` lawan `float` menghasilkan `float`, dan bilangan bulat yang tidak tepat di 32 bit ditolak.
- **`let POLA = e else { .. }` mengikat semua nama di polanya.** Dulu nama berhuruf kapital dan pola `|` dilewati tanpa
  pesan, jadi nilai lama yang terbaca.

## Ditambah

- **`f128`**, pecahan 128 bit, di semua mesin kecuali `--jit`.
- **Vektor SIMD** (`f32x4`, `f64x2`, `i32x8`, ..): aritmetika per lajur, `load`/`store`, `shuffle`, dan reduksi. Luapan lajur
  bulat diperiksa seperti `int`.
- **`jrgc --release`**, juga `jrgm build --release`: biner native dengan optimasi penuh. `jrgm run`, `build` dan `test`
  menerima `--emit-llvm`.
- **`-g`**: info debug, jadi `gdb` dan `perf` menyebut nama fungsi, baris, dan isi variabel JRG.
- **21 modul `std/` baru**: `acak`, `bitset`, `cek_digit`, `desimal`, `durasi`, `ejaan`, `geo`, `hari_kerja`, `matriks`, `nik`,
  `pecahan`, `relatif`, `rentang`, `romawi`, `statistik`, `terbilang`, `trie`, `ukuran`, `urut_alami`, `validasi`, `yaml`.
- **`jrgm lint` memperingatkan `s[0] == "-"`**: isi teks per indeks adalah `rune`, jadi pembandingannya selalu `false`. Tulis `'-'`.
- **`jrgc --version` menyebut tanggal bangunnya** di biner rilis.
- **Ikon berkas.** Pemasang ikut mendaftarkan logo JRG untuk berkas `.jrg` di pengelola berkas Linux, macOS, dan
  Windows, dan untuk `jrgm.toml` di Linux. Dicabut dengan `ikon/pasang.sh --copot` atau `ikon\pasang.ps1 -Copot` dari
  arsip rilis.
- **Pemasang Windows**: `irm https://raw.githubusercontent.com/Olsyren/jrg/main/rilis/pasang.ps1 | iex` memeriksa
  checksum, memasang untuk satu pemakai tanpa hak administrator, dan menambah `PATH`.

## Diperbaiki

- **Memori program `--emit-llvm` tidak lagi menumpuk** di loop panjang, closure yang menulis tangkapannya, goroutine, channel,
  dan `dok::serve`. Beberapa pemakaian memori yang sudah dilepas ikut ditutup.
- **Jawaban salah tanpa pesan di `--emit-llvm`**: membaca kunci dict yang tidak ada tidak lagi menyisipkannya, `d["z"] += 2` atas
  kunci yang belum ada ditolak, dan argumen dihitung tepat sekali.
- **`--emit-llvm` di macOS** gagal untuk program yang memakai pustaka bawaan `jrgc`, karena paketnya menunjuk ke folder mesin
  pembangunnya.
- **Tulisan lewat indeks hilang di `--vm`, `--jit`, dan `--emit-llvm`** kalau indeksnya sendiri mengganti wadahnya (`a[f()] = 42` dengan `f`
  mengisi ulang `a`).
- **Nilai bawaan field dihitung di berkas struct-nya.** Dulu `struct K { a: int = N }` membaca `N` milik tempat `K {}` ditulis,
  dan modul yang nilai bawaannya memakai nama privat tidak bisa dipakai dari luar.
- **`str(x)` memakai `to_string` milik tipenya**, seperti `wok(x)`.
- **`--jit`**: baca dan tulis ke memori larik yang sudah dilepas.
- **`dok::serve`** tidak memutar CPU penuh atau memutus klien saat jatah berkas habis.
- Semua halaman `--help` lengkap dalam bahasa Inggris.

## Keamanan

- `jrgm update` memeriksa dependensi dengan aturan yang sama dengan `build`: paket git tidak bisa menarik folder di luar salinannya.
- Arsip `tar` jahat tidak lagi mematikan program.

## Platform

- Biner Linux jalan di glibc 2.35 ke atas (Ubuntu 22.04, Debian 12), dan biner Windows tidak butuh paket Visual C++. Rilis
  dibatalkan kalau salah satunya berubah.

## Batas yang diketahui

- Di interpreter dan `--vm`, `u128` mulai dari 2^127 tampil sebagai bilangan negatif. `--emit-llvm` benar.
- `--emit-llvm` di Windows belum diuji.

Riwayat lengkap ada di `CHANGELOG.md`.
