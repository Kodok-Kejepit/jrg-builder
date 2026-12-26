# JRG IDE

IDE untuk JRG dan bahasa lain di Android dan laptop, dalam dua versi: **JRG IDE** (Play Store) dan **JRG IDE++**
(terminal Linux, bahasa terkompilasi, mesin Native; lihat "Dua versi APK"). Pelayannya ditulis dalam JRG, tampilannya halaman web lokal, dan
`jrgm apk` membungkus keduanya jadi aplikasi Android.

```sh
cd ide
jrgm run              # laptop: buka http://127.0.0.1:8080
sh bangun_apk.sh      # APK, lihat "Dua versi APK"
jrgm run --android    # pasang ke HP atau emulator lewat adb
```

## Susunan

| Bagian | Isi |
|---|---|
| `src/main.jrg` | pelayan: `dok::serve` di `127.0.0.1`, berkas pemakai, penjalan kode, daftar bahasa |
| `src/terminal.jrg` | terminal PTY lewat `extern "C"` ke libc |
| `src/linux.jrg` | Ubuntu di dalam proot (JRG IDE++) |
| `web/` | halaman: penyunting, panel, terminal, lembar pengaturan |
| `linux/` | pemasang Ubuntu (C), biner proot beserta asal dan lisensinya |
| `varian/` | tambalan manifes, layanan latar, dan ikon JRG IDE++ (`varian/ikon/`) |
| `ikon/` | gambar sumber ikon dan layar pembuka, beserta skrip yang membangunnya |
| `contoh/` | berkas contoh yang disalin saat pertama dibuka |
| `uji/` | uji di chromium headless dan uji Linux |

Halaman tidak menjalankan kode sendiri. Tombol Jalankan meminta pelayan memulai program sebagai proses terpisah
(`proses::mulai`), lalu halaman membaca keluarannya sedikit demi sedikit dan bisa mengirim masukan atau
menghentikannya. Di Android prosesnya `jrgc` yang ikut di dalam APK, jadi seluruh bahasa JRG tersedia.

Berkas pemakai disimpan sebagai berkas biasa di `$HOME/jrg-ide/` (di Android: folder data aplikasi), jadi
memperbarui aplikasi tidak menghapusnya. Nama berkas dari halaman diperiksa; `..`, jalur mutlak, dan garis miring
terbalik ditolak.

## Penyunting

- Sorotan sintaks, tab, pohon berkas, daftar simbol, palet perintah (Ctrl+P, `>` perintah, `:` baris, `@` simbol,
  `#` simbol di semua berkas).
- Saran ketik dari `jrgc --daftar-builtin` di perangkat itu, kata kunci, nama di berkas, dan cuplikan.
- Cari di semua berkas (bilah bawah, Cari): dengan ganti, huruf besar-kecil, kata utuh, dan pola; hasil per berkas
  dengan kotak centang, Ganti diketuk dua kali dan versi lama tiap berkas masuk Riwayat. Pelayan cuma menyaring calon
  berkas (`/api/cari_berkas`, `/api/baca_banyak`); pencocokannya `temuan()` yang sama dengan cari-ganti satu berkas.
- Panel Masalah dari `jrgc --periksa` dan `jrgm lint`; galat ditandai di talang dan bisa dilompati (F8).
- Proyek Rust: tombol Periksa cargo di panel Masalah (berkas aktif di bawah sebuah `Cargo.toml`) menjalankan
  `cargo check -j 2` (di HP lewat Ubuntu) dan menaruh galat serta peringatannya di panel dan talang. Tidak jalan
  sendiri tiap simpan: di HP satu `cargo check` jrgc makan menit dan ratusan MB.
- Ke definisi (F12), rujukan (Shift+F12), ganti nama (F2), dokumentasi (F1), rapikan (Shift+Alt+F; memakai
  perapi resmi bahasanya kalau ada).
- Riwayat berkas: salinan lama disimpan di `$HOME/jrg-ide-riwayat/` sebelum ditimpa atau dihapus, dan bisa
  dibandingkan atau dipulihkan.
- Tutup folder atau berkas (menu titik tiga di pohon): disembunyikan dari pohon dan tabnya ditutup, isinya tetap di
  perangkat; baris "N ditutup dari daftar" di bawah pohon membukanya lagi (`S.atur.sembunyi`).
- Pita simbol untuk HP, urung/ulang sendiri, ukuran huruf, latar foto atau video, tema, dan ikon yang bisa diganti.
  Foto latar diperkecil ke ukuran layar dan kaburnya dipanggang sekali ke gambar baru (`olah` di `js/latar.js`):
  `filter: blur()` di atas foto penuh dihitung ulang GPU tiap bingkai, termasuk tiap kedip kursor.

Penyunting memakai `<pre>` berwarna di bawah `<textarea>` transparan dalam satu wadah gulir. Biaya mengetik di
textarea Chromium tumbuh kuadrat terhadap letak kursor, jadi textarea hanya memegang paling banyak 300 baris di
sekitar kursor dan sisanya disimpan di luar, juga di mode bungkus baris (jaraknya dibaca dari baris yang sama di
lapisan sorotan). Sorotan berkas di atas 8 KB dikerjakan Web Worker.

Lapisan sorotan digambar per **blok 16 baris** yang dipakai ulang (`gambarJendela`/`gambarBlok` di
`js/penyunting.js`): menggulir cuma menambah blok yang masuk jendela (layar ±2 blok) dan membuang yang jauh, dan
saat gulir berhenti blok berikutnya disiapkan di waktu luang. Ketikan cuma memecah ulang baris jendela ketik
(`renderJendela`), bukan seluruh berkas. Di mode bungkus nomor baris digambar CSS di samping barisnya
(`counter()`), jadi tingginya ikut tanpa diukur. Ukurannya (chromium headless di HP, `web/js/ide.js` 2500 baris):
satu bingkai gulir 95–160 md jadi ±17–20 md; di mode bungkus 200 langkah gulir dulu tidak selesai dalam 4 menit, sekarang
±17 md per bingkai tanpa layout; satu huruf di mode bungkus 258 md jadi 110 md.

Ketukan jari di baris yang jauh dari jendela ketik: Chromium menaruh kursor dari uji-tekan yang dibuat saat jari
menyentuh, sebelum jendela sempat pindah, jadi kursornya dulu jatuh di awal jendela lama (terukur: ketukan di baris 9
sesudah menggulir dari bawah berakhir di baris 130). Untuk sentuhan, jendela dipindah dan kursor ditaruh saat
ketukannya selesai (`click`), dari titik yang diketuk di lapisan sorotan (`offsetDiTitik`, jadi tab dan bungkus ikut
benar); jari yang ternyata menggulir tidak mengubah apa pun, jadi kursor tidak hilang saat membaca bagian lain.

## Terminal

Panel Konsol adalah terminal sungguhan: tiap sesi satu shell (mksh di Android, bash di laptop) di atas PTY, jadi
`vi`, `top`, warna, Ctrl+C, dan `term::raw` bekerja seperti di Termux.

- Pelayan membuka PTY lewat libc dan menyangga keluaran tiap sesi, jadi sesi tetap hidup saat halaman ditutup.
- Master PTY dibuka `O_CLOEXEC`: kalau pelayan mati (Android membunuhnya, pembaruan), shell sesinya dapat SIGHUP dan ikut
  berhenti, tidak tinggal yatim. Sesi yang ditutup dipungut sampai selesai (tanpa zombie).
- Halaman dan pelayan bertukar data lewat long-poll HTTP. Selagi menunggu, pelayan tidur di `poll(2)` atas PTY
  (bangun oleh keluaran atau shell yang selesai, detak cadangan 1 dtk), bukan bangun 8 kali sedetik; kursor
  berhenti berkedip sesudah ±11 dtk diam.
- Layarnya emulator VT/xterm sendiri (`web/js/vt.js`): layar alternatif, 256 warna dan truecolor, huruf lebar,
  tetikus, bracketed paste, OSC 7 dan 52.
- Baris tombol seperti Termux (ESC, CTRL, ALT, panah, Fn), dan tata letaknya bisa diganti.
- Perintah IDE di shell: `buka <berkas>`, `pasang`/`copot <bahasa>`, `penyimpanan`, `setup-storage`.
- Tekan lama di layar membuka mode pilih seperti Termux: dua gagang yang bisa digeser, lalu Salin, Semua, atau Tempel.
  Barisnya dipotret saat mode dimulai, jadi pilihan tidak hilang walau program terus menulis.
- Bilah Salin/Semua/Tempel tidak menutupi pilihan: ia duduk di atas atau di bawahnya, dan bisa digeser lewat pegangannya.
  Tempat geseran diingat; ketuk dua kali pegangannya untuk kembali otomatis.
- PgUp/PgDn dari baris tombol menggulir riwayat di prompt, dan dikirim ke program kalau layar alternatif aktif (`less`, `vi`).
- Tempel di APK membaca papan klip lewat `JRGKlip.minta` (`varian/kunci/Kunci.java`; WebView menolak `clipboard.readText`); isinya datang sebagai
  peristiwa `jrg-klip` di bingkai utama saja. Kalau tidak menjawab dalam 1,5 dtk, lembar tempel manual dibuka.
- Lebar berubah (putar layar, ukuran huruf): layar dan riwayat dibungkus ulang, kecuali baris yang sedang diketik, karena
  shell menggambarnya lagi sendiri. Tinggi berubah (papan ketik): baris kosong dibuang dulu, riwayat ditarik balik saat meninggi.

## Bahasa

`daftar_bahasa()` di `src/main.jrg` adalah satu-satunya daftar. Tiap bahasa menyebut penjalannya, dan kalau
penjalannya tidak ada, alasannya ditampilkan apa adanya.

- **Ikut di APK:** JRG, Lua, JavaScript (QuickJS), SQL (SQLite), lewat `bahasa = [...]` di `jrgm.toml`.
- **Terkompilasi:** C, C++, Assembly, Rust, Zig, Fortran, Java, aktif kalau kompilatornya ada di PATH (di HP: lewat
  Ubuntu pada versi Terminal).
- **Dipasang dari dalam IDE, jalan di halaman:** Python (Pyodide), TypeScript, CoffeeScript, Ruby (Opal), Scheme,
  Prolog. Berkasnya diunduh sekali, sidiknya diperiksa, lalu disimpan untuk dipakai tanpa internet. Pustaka Python
  dari daftar resmi Pyodide ikut dipasang saat diimpor.

## Proyek

Folder menjadi proyek kalau punya berkas utama: `entry` di `jrgm.toml`, atau penanda `.utama` dari IDE. Tombol
Jalankan dari berkas mana pun di dalamnya menjalankan berkas utama dengan akar proyek sebagai folder kerja. Proyek
baru bisa dibuat dari rangka `jrgm new` untuk JRG dan sepuluh bahasa lain.

## Dua versi APK

`sh ide/bangun_apk.sh [play|terminal|semua]`. Nama dalamnya (`varian.txt`, `S.info.varian`) tetap `play` dan
`terminal`; nama yang dilihat pemakai `JRG IDE` dan `JRG IDE++` (`IDE.namaApl`, dari `<html data-varian>` yang ditulis
pelayan sebelum halaman jalan).

| | JRG IDE (Play Store) | JRG IDE++ (Terminal) |
|---|---|---|
| ikon | bingkai bercahaya berhuruf J | bingkai bercahaya bertulisan JRG, lencana ++ |
| paket | `id.jrg.ide` | `id.jrg.ide.terminal` (bisa dipasang berdampingan) |
| targetSdk | 34 | 28, seperti Termux |
| port | 8080 | 8081 |
| Linux (Ubuntu di proot) | tidak ada | ada |
| mesin Native | tidak ada | lewat clang di Ubuntu |
| layanan latar dan notifikasi | tidak ada | ada |

Ikon keduanya dibangun `python3 ikon/bingkai.py aset varian/ikon` dari `ikon/ikon-dua.jpg`: isi bingkai (huruf,
lencana) diambil dari gambar, bingkai bercahaya, pendar dan latar kabutnya digambar ulang tiga kali lebih besar lalu
diperkecil. Bingkainya mengisi bagian ikon yang terlihat seperti ikon aplikasi lain: sisi 270 dari 432 px (0,935 dari
72 dp yang terlihat), sudutnya cukup bulat untuk topeng squircle dan kotak bulat; topeng lingkaran memotong sudutnya.

JRG IDE di HP mengenalkan JRG IDE++ lewat kartu (`js/ajakan.js`; tidak di laptop): paling cepat di pembukaan kedua, 25 detik sesudah siap,
tidak saat lembar terbuka atau sedang mengetik; "Nanti saja" membuatnya diam seminggu, tiga kali berarti berhenti.
"Kenalan dulu" dan Lainnya > JRG IDE++ membuka lembar perbandingan dengan tautan halaman rilis (disalin, karena
WebView aplikasi belum membuka tautan luar di peramban; laporan #30).

### Layar pembuka

Ditulis langsung di `web/index.html` (gaya, susunan, dan pengendalinya) supaya tampil di gambar pertama, sebelum
skrip IDE dimuat. Bahannya dari `ikon/pembuka-ide.jpg` dan `ikon/pembuka-ide-plus.jpg`: `ikon/lapis.py` memisah tulisan,
pendar dan kabut, `ikon/pembuka.py` menyusunnya jadi dua gambar berkotak sama (latar JPEG, tulisan PNG; ±50 KB per
versi; bukan WebP karena pelayannya menyajikan `.webp` sebagai octet-stream, laporan #31).
JRG IDE: kabut muncul sambil mendekat, garis cahaya melebar, tulisan terbuka dari kiri, kilau menyapu hurufnya,
lalu moto dan garis muat. JRG IDE++ punya urutan sendiri yang lebih ramai (paling cepat 2,7 detik): prompt
`~$ jrg ide++` diketik, garis cahaya melesat dari tengah, kilat dan dua gelombang, kabut terbuka melingkar, tulisan
tersambung dari dua bayangan cyan/magenta yang bergeser (glitch), garis pindai, lalu kilau; menutupnya seperti
layar CRT dimatikan (`clip-path` mengatup ke garis tengah). Latar dan kilatnya dicampur `screen`, jadi tepi kotak
gambarnya tidak terlihat. Ia menutup sesudah `JRGPembuka.selesai()` (ide.js, saat tab pertama terbuka) dan paling
cepat 1,9 detik; muat ulang dalam satu sesi cuma pudar 0,3 detik, paling lama 8 detik apa pun yang terjadi.
Pengaturan > Layar pembuka > Lewati mematikannya; `prefers-reduced-motion` menghilangkan geraknya.

Keduanya ditandatangani `~/.android/debug.keystore` mesin yang membangunnya. `sh ide/tanda_tangan.sh` memasang kunci
yang sama di mesin lain, atau menandatangani ulang APK yang sudah jadi.

JRG IDE++ yang dirilis memakai kunci sendiri: `sh ide/tanda_tangan.sh rilis <apk> <hasil.apk>`. Kuncinya dibuat sekali
(`... kunci`), tinggal di `~/.jrg-kunci/` bersama sandinya, tidak pernah masuk repo atau CI. Kalau salah satunya hilang, versi
berikutnya tidak bisa dipasang menimpa versi yang sudah beredar.

## Pembuat ikon

Lainnya > Ikon dan logo (`js/logo.js`, lembarnya `lembarLogo` di `js/ide.js`): gambar pemakai di kanvas 512 px,
jadi logo IDE, ikon APK IDE ini, PNG proyek, atau pintasan layar utama.

- Pratinjau bisa diseret (geser), dicubit dua jari (perbesar dan putar), roda tetikus (perbesar), ketuk dua kali
  (kembali). Penggeser: perbesar 10–400%, geser X/Y ±100%, putar ±180°. Selama gerakan cuma pratinjau besar yang
  digambar, sekali per bingkai.
- Templat: Neon JRG, Aurora, Emas, Api, Es, Pelangi, Mawar, Kaca, Polos. Bingkai bercahaya (tebal, pendar), isi
  gelap di dalam bingkai, latar tembus/warna/gradasi/nebula/kabur, teks (Chakra Petch), dan lencana pojok yang
  dipotong lengkung bingkai seperti ++ di ikon JRG IDE++.
- Ikon di HP "Penuh" (bawaan): lapisan depan ikon adaptif berisi seluruh desain di 288 px yang terlihat, latar
  sampai tepi, dan bentuknya milik peluncur; "Bentuk ini" menaruh bentuk pilihan di zona aman 264 px.
- Pengaturannya diingat di perangkat (`localStorage jrgide.logo`), gambarnya tidak.
- Tab Simpan menampilkan rupa ikon di peluncur HP (lingkaran, squircle, kotak bulat, tetes): bagian 288 px yang terlihat
  dari lapisan adaptif yang sama persis dengan yang ditulis Terapkan (`lapisanAdaptif`).
- Susunan (0.19): pratinjau dan enam tab (Bentuk, Gambar, Bingkai, Teks, Latar, Simpan) menempel di atas lembar,
  pratinjaunya mengecil saat isi digulir; dulu satu daftar ±2300 px, jadi slider di bawah tidak bisa dilihat hasilnya.
  Urung/ulang memotret setelan tiap kali pratinjau digambar penuh (80 langkah); Atur ulang (ketuk dua kali) kembali ke
  setelan bawaan dan bisa diurungkan.

## Linux (JRG IDE++)

Ubuntu 24.04 dan Debian 13 berjalan tanpa root lewat proot (termux/proot dengan tiga tambalan; asal dan lisensinya di
`linux/proot/SUMBER.md`). Dua-duanya boleh terpasang berdampingan (`jrg-linux/ubuntu`, `jrg-linux/debian`):

- **OS bawaan** (Lainnya > Linux > Jadikan bawaan; yang pertama terpasang): dipakai Jalankan, git, cargo, Native, dan
  skrip `masuk`. Tiap OS juga punya `masuk-<os>`; dari shell Android: `linux` (bawaan), `ubuntu`, `debian`.
- **Sesi terminal per OS**: tombol + di terminal memilih Shell Android atau OS terpasang mana pun; Ctrl+Shift+T memakai
  pilihan bawaan sesi (menu terminal > Sesi baru). Judul tab menyebut OS-nya.
- **Debian** dari rootfs image Docker resmi (debuerreotype, `trixie/slim`), dipatok ke commit dan SHA-256-nya. Arsipnya
  cuma ada lewat HTTPS, yang tidak bisa dilakukan pembantu (`jrglinux.c`, HTTP saja); halaman mengunduhnya, memeriksa
  SHA-256 di halaman, lalu menyerahkannya 2 MB sekali (`/api/linux/arsip`, `/api/linux/unggah`); pemasang memeriksa
  sidiknya lagi sebelum membongkar. Diukur di HP ini: Debian slim dan Ubuntu base sama-sama ±110 MB segar, masuk ±90 md,
  bash login ±205 md; bedanya bukan ringan-beratnya.

- **Pasang** (Lainnya > Linux): arsip `ubuntu-base` diunduh, sidiknya dicocokkan dengan yang dipatok di
  `src/linux.jrg`, lalu dibongkar oleh `linux/jrglinux.c`. Arsip yang ditaruh sendiri di folder berkas dipakai tanpa
  internet.
- **Di dalam:** `pkg install ...` (pembungkus apt), `sudo`, `~/berkas` = folder berkas IDE, `buka <berkas>`, dan
  `jrgc`. Folder berkas diikat di jalur yang sama di dua sisi.
- **`pkg`** (`linux/tamu/pkg`): sebelum `apt-get update`, arsitektur asing yang tidak dilayani cermin distro dibuang
  (amd64/i386 di `ports.ubuntu.com`; dulu satu `dpkg --add-architecture amd64` membuat tiap update gagal 404, dan
  clang serta `pkg install` ikut gagal). Index yang sebagian gagal tidak menghentikan pemasangan. `pkg install rust`
  memasang `rustc-1.NN`/`cargo-1.NN` terbaru dari Ubuntu (noble: 1.91, `rustc` polos cuma 1.75) dan menautkan
  `rustc`/`cargo`/`rustdoc` di `/usr/local/bin`.
- **Bahasa:** penjalan yang tidak ada di Android dicari di Ubuntu, termasuk kompilator.
- **Mesin Native:** Pengaturan > Mesin JRG > Native. Kalau belum siap, satu ketukan memasang Ubuntu (kalau belum)
  lalu clang (tahap `clang` di `src/linux.jrg`, ±2 menit, ±800 MB). `jrgc` milik APK jalan di Ubuntu dan clang
  menautkan biner glibc dengan runtime yang ikut di APK. Tombol Jalankan menyimpan bironya per sidik sumber
  (`sidik_native` di `src/main.jrg`: berkasnya, plus semua `.jrg` proyek kalau ia mengimpor), di
  `/var/cache/jrg-ide/native` di Ubuntu, 24 terakhir: menjalankan lagi tanpa perubahan tidak memanggil clang
  (6 dtk jadi 0,7 dtk di Termux; di proot selisihnya lebih besar). Argumen program dan `env::args()[0]` sama dengan
  interpreter.
- **Sumber JRG:** APK membawa sumber repo; `jrg-sumber` membongkarnya ke `~/berkas/jrg-lang`, lalu
  `cargo install --path .` membangun `jrgc` dan `jrgm` di sana.
- **Bertukar berkas dengan Termux:** lewat pelayan IDE di `127.0.0.1:8081` (`linux/termux.sh`), atau folder
  `JRG-bersama` di memori HP.

## Bungkus APK

Lainnya > Bungkus jadi APK, atau menu sebuah folder atau berkas. Sumbernya folder proyek, satu berkas, atau tautan
web; isiannya nama aplikasi, nama paket, versi, ikon, orientasi, mesin JRG, dan izin. Semuanya terjadi di HP, tanpa
SDK Android dan tanpa cargo (`web/js/apk.js`):

- **Cetakan:** APK IDE yang terpasang (`/cetakan`, dari folder pustaka aplikasinya; di laptop `target/jrg-ide.apk`).
  Yang dipakai ulang: `classes.dex` (aktivitas web jrgm), `resources.arsc` dan ikon, `libjrgc.so`, dan penjalan
  bahasa yang perlu (`liblua_exe.so`, `libqjs_exe.so`, `libsqlite3_exe.so`).
- **Manifes biner** ditulis sendiri (AXML), sama bentuknya dengan yang ditulis `jrgm apk`; aktivitasnya membaca
  `jrg.port`, `jrg.entri`, `jrg.mesin` dari sana.
- **Target SDK** 28 sampai 36, bawaan 34; minSdk 26. Target 35/36 di Android 15+ membuat halaman edge-to-edge,
  yang belum ditangani aktivitas jrgm (`dokumentasi/ide/laporan-jrg.md` #28). NDK tidak dipilih di sini: pustaka
  native ikut dari cetakan (arm64-v8a, selaras 16 KB).
- **Tanda tangan v2** lewat WebCrypto (RSA 2048, sertifikat X.509 swatanda). Kuncinya dibuat sekali dan disimpan di
  `~/jrg-ide-kunci.json`, di luar folder berkas, supaya versi berikutnya bisa memperbarui aplikasi yang terpasang.
- **Jenis:** program JRG ber-`dok::serve` jalan langsung; selain itu `web/bungkus/pelayan.jrg` ikut sebagai
  `.bungkus/pelayan.jrg` dan melayani situs HTML, tautan (halaman yang pindah ke alamatnya), atau program konsol
  JRG/Lua/JavaScript/SQL (`web/bungkus/konsol.html`: keluaran berwarna dan baris masukan).
- Hasilnya `apk/<nama>-<versi>.apk` di folder berkas (±7,5 MB; `libjrgc.so` dimampatkan), lalu disimpan ke HP
  dan dipasang dari aplikasi File. Python dan bahasa terkompilasi belum bisa dibungkus; proyek Android Studio
  punya jalurnya sendiri ("Proyek Android" di bawah).

## Git

Laci > Git (`js/git.js`, pelayannya `src/git.jrg`). Git di PATH dipakai langsung (laptop); di HP lewat Ubuntu JRG IDE++,
dan kalau belum ada, satu ketukan memasangnya (`pkg install git`). JRG IDE (Play) tanpa Linux tidak menampilkan sisi ini.

- Repo yang tampil: repo tempat berkas yang dibuka berada, atau yang dipilih dari daftar folder teratas ber-`.git`.
  Folder tanpa repo menawarkan "Mulai git"; Klon repositori mengambil alamat HTTPS/SSH ke folder baru.
- Status per berkas (ditahap dan perubahan), beda berwarna, tahap/batal per berkas atau semua, buang perubahan
  (ketuk dua kali), commit (tanpa yang ditahap: semua perubahan), ubah commit terakhir, cabang (pindah dan buat),
  riwayat 60 commit dan isi tiap commit. Penulis commit ditanyakan sekali (`git config --global`).
- Tarik, dorong, ambil, dan klon jalan sebagai proses dengan log dan persen kemajuan. Prompt sandi dimatikan, jadi
  tidak ada yang menggantung; kegagalan yang sering dikenali dari lognya dan diberi tombol jalan keluar: belum masuk
  (Masuk ke host), belum ada remote (Atur remote), dorongan ditolak (Tarik sekarang), alamat SSH tanpa kunci, klon
  repo kosong.
- Masuk ke host (lembar Repo atau Klon): nama pengguna dan token akses lewat `git credential approve`, disimpan
  pembantu `store` di `~/.git-credentials` (teks polos, disebut di lembarnya); Keluar menghapusnya. Isian ditolak kalau
  memuat baris baru, karena protokol kredensial git satu kunci per baris.
- Remote origin diatur dari lembar Repo; kepala sisi Git menyebutnya. Klon menerima `https://`, `http://`, `ssh://`,
  `git@`, dan `file://` (repo yang sudah ada di memori HP).
- Penggabungan/rebase yang belum selesai: spanduk dengan jumlah konflik dan Batalkan, bagian Konflik sendiri (ketuk
  untuk membuka, Tandai selesai = tahap), Commit dikunci sampai konfliknya habis. Simpan sementara (`stash -u`) dan
  Ambil simpanan; berkas baru yang belum dilacak bisa dihapus dari lembar bedanya (`git clean`, ketuk dua kali).
- Di Ubuntu, `masuk` memulai tamunya dengan `env -i`; pengaturan git (`GIT_TERMINAL_PROMPT=0`, `LC_ALL=C`, editor dan
  pager mati) ditulis lewat `/usr/bin/env` di depan perintahnya (`git::depan_tamu`).
- Nama berkas dari halaman dibaca apa adanya, bukan pola (`--literal-pathspecs`): membuang `[id].tsx` tidak mengenai `i.tsx`.
- Membuka folder tidak menjalankan program titipan `.git` proyek (misalnya dari zip): `status` jalan tanpa `core.fsmonitor`,
  tanpa hook, tanpa masuk ke submodul (`--ignore-submodules=dirty`, jadi berkas yang berubah di dalam submodul tidak
  membuatnya tampil berubah; commit barunya tetap tampil), dan tanpa mengambil objek klon sebagian (`GIT_NO_LAZY_FETCH`,
  butuh git 2.45 atau yang ditambal). Repo yang memasang filter sendiri di config-nya (git-crypt, `git lfs install --local`)
  ditolak dengan nama filternya; filter di `~/.gitconfig` tetap jalan. Aksi yang diminta pemakai (commit, tarik, dorong)
  tetap memakai hook dan config proyek seperti git biasa. Diuji `ide/uji/uji_git.sh`.
- Sekali baca keadaan cuma satu proses git (`status`; dua kalau config-nya memuat filter atau include): akar repo, remote, merge/rebase, dan jumlah simpanan dibaca dari
  berkas di folder git (`info_berkas`), karena di HP tiap proses git lewat proot.
- Sebelum aksi git, tab yang belum tersimpan disimpan; sesudahnya tab yang tidak kotor dimuat ulang dari berkasnya.

## Asisten AI

Lainnya > Asisten AI (`js/ai.js`, pelayannya `pasang_rute_ai` di `src/main.jrg`; JRG IDE++ dengan Linux).

- **Agen di terminal**: Claude Code, Codex, Gemini CLI, OpenCode, dan 9router. Pasang = `linux/tamu/ai-agen` di OS bawaan:
  Node 22 LTS resmi dari nodejs.org (sidik dipatok; Claude Code butuh Node 22+, nodejs Ubuntu 24.04 cuma 18 dan Debian
  13 cuma 20) lalu `npm install -g` ke `/usr/local`. Jalankan di proyek ini = sesi terminal baru di akar proyek berkas yang
  dibuka, `ai.env` dimuat, lalu agennya. Diukur di HP ini (Debian, mode Android): Claude Code terpasang 63 dtk dan
  tampil utuh di terminal IDE; 9router 46 dtk.
- **Penyedia**: alamat dan kunci (mis. 9router `http://127.0.0.1:20128`, atau server lain yang kompatibel
  Anthropic/OpenAI), disimpan `~/jrg-ide-ai.json` (600) dan `~/.config/jrg-ide/ai.env` (600) di tiap OS sebagai
  `ANTHROPIC_BASE_URL`/`ANTHROPIC_AUTH_TOKEN` dan `OPENAI_BASE_URL`/`OPENAI_API_KEY`. Halaman tidak pernah menerima
  kuncinya lagi. 9router dijalankan dengan `--no-browser --skip-update -H 127.0.0.1`.
- **Berkas yang diubah AI**: saat agen dimulai pelayan menaruh penanda; tiap 4 dtk selama sesinya hidup, `find -newer`
  menyebut berkas yang berubah (JRG belum punya waktu ubah berkas, laporan #33). Tab yang tidak kotor dimuat ulang,
  toast menyebut berkasnya, dan daftar di lembar Asisten AI membuka berkas atau bedanya terhadap commit terakhir git.
- **Panel AI** (bilah bawah, AI): asisten bawaan lewat API kompatibel OpenAI yang dipanggil LANGSUNG dari halaman
  (klien HTTP JRG belum bisa HTTPS), jadi penyedianya harus mengizinkan CORS: 9router/Ollama lokal, OpenAI, OpenRouter.
  Alamat, model, dan kunci di `localStorage` perangkat ini (lembar Asisten AI > Asisten bawaan). Konteksnya berkas
  yang dibuka, teks terpilih, dan masalah dari pemeriksa. Mode agen memberi alat: `daftar_berkas`, `baca_berkas`
  (bernomor baris), `cari`, `tandai_masalah` (temuan AI di talang dan panel Masalah, sumber `ai`), `tulis_berkas`
  (kartu beda: Lihat beda / Terapkan / Tolak; tab terbuka diganti sebagai satu langkah urung, yang lain lewat
  `/api/simpan` sehingga versi lamanya di Riwayat; tanda AI berkas itu dibuang), dan `jalankan` (minta izin; keluaran
  sampai 20 dtk). Paling banyak 12 putaran alat per pertanyaan; Hentikan menolak kartu yang masih menunggu. Tombol
  cepat: Cari yang salah, Jelaskan berkas ini, Benahi masalah, Obrolan baru. Diuji dengan penyedia tiruan
  (`uji/ai_tiruan.js`).

## Tentang dan apa yang baru

Menu Lainnya terbagi empat (Berkas, Kode, Jalankan, Aplikasi; `lembarLain`), dan bagian terakhir diingat di `S.atur.lain`.
Baris versi di bawah menu Lainnya membuka lembar Tentang: versi IDE dan jrgc, lalu ringkasan perubahan per versi
(`BARU` di `js/ide.js`, kalimat untuk pemakai; catatan teknisnya di `dokumentasi/ide/kerja.md`). Sekali sesudah aplikasi
diperbarui lembar itu terbuka sendiri (`S.atur.versiDilihat`); pemasangan pertama tidak.

## Proyek besar

Repo seperti jrg-lang (±1500 berkas) tetap ringan di pohon: folder terlipat kalau folder teratasnya di atas 60
berkas (kecuali yang memuat berkas aktif), membuka folder cuma menggambar isinya, dan membuka berkas cuma memindah
tanda aktif. Folder hasil bangun (`FOLDER_BERAT` di `src/main.jrg`: `target`, `node_modules`, `build`, ...) tampil
dengan isi yang baru dimuat saat dibuka, dan dilewati cari serta simbol di semua berkas. Folder berat yang memuat tab
terbuka ikut dimuat, jadi tab di dalamnya pulih sesudah aplikasi dibuka ulang. Palet `#` membaca semua berkas kode
bertahap (80 sekaligus) dan mengingat simbolnya per ukuran berkas; panel Masalah mengganti jumlah masalah di baris pohon
di tempat, tanpa menggambar ulang pohonnya. Diukur di HP ini: membuka
`jrg-lang` 1,7 dtk jadi 56 md, membuka `value.rs` 1,9 dtk jadi 0,17 dtk, cari 0,97 jadi 0,39 dtk.

## Proyek Android (Kotlin/Java + XML)

Folder proyek Android Studio (ada `settings.gradle(.kts)` dan `src/main/AndroidManifest.xml`) dikenali Bungkus jadi APK
sebagai jenis tersendiri (`kenaliAndroid` di `web/js/bungkus.js`). Ia tidak dibungkus ke cetakan seperti aplikasi web,
tapi dibangun **Gradle milik proyeknya sendiri** di Linux JRG IDE++, jadi AndroidX, Material, Compose, version catalog,
dan tanda tangan `signingConfig` berlaku apa adanya. JRG IDE (Play) tidak punya Linux, jadi di sana cuma dijelaskan.

- **Akar Gradle**: folder `settings.gradle` paling dangkal di dalam sumber; **modul aplikasi**: `build.gradle(.kts)` yang
  memakai `com.android.application` (juga lewat alias `libs.plugins.android.application`). Lebih dari satu modul
  aplikasi bisa dipilih. Proyek Flutter (`pubspec.yaml`) ditolak dengan alasannya.
- **Alat** (`linux/tamu/siapkan-android`, sekali, tahap `android` di `src/linux.jrg`; Ubuntu ikut dipasang kalau
  belum): JDK 17 dari Ubuntu, aapt2 arm64 statis dari `lzhiyong/android-sdk-tools` 35.0.2 (sidiknya dipatok; Gradle
  sendiri cuma mengunduh aapt2 x86_64), lisensi Android SDK (disebut di lembarnya sebelum tombol ditekan), dan blok
  `~/.gradle/gradle.properties` untuk HP: memori seperempat RAM (768 MB–1,5 GB), tanpa daemon, kompilasi Kotlin
  di dalam proses, `android.aapt2FromMavenOverride`. Platform dan build-tools diunduh Gradle sesuai proyeknya ke
  `/opt/android-sdk`; biner x86_64 di build-tools (aapt, aapt2, aidl, zipalign, ...) diganti padanan arm64-nya.
- **Bangun** (`linux/tamu/bangun-android <folder> debug|rilis <keluaran> [modul]`, juga bisa dari terminal Linux):
  `sdk.dir` di `local.properties` diganti (sering berisi jalur Windows dari laptop), `gradlew` dipakai kalau
  `gradle-wrapper.jar`-nya ada (CRLF dibereskan), selain itu Gradle 8.14.3 cadangan (sidik dipatok). APK terbaru di
  `*/build/outputs/apk` disalin ke `apk/<id>-<versi>[-debug].apk`; baris `JRG-APK <jalur> <ukuran>` dibaca halaman.
  Rilis tanpa `signingConfig` ditandatangani kunci rilis Linux itu (`~/.android/jrg-rilis.jks`, dibuat sekali).
- **Halaman**: log Gradle tampil langsung (tugas yang sedang jalan dan lamanya), bisa dihentikan, dan sesudah selesai
  tombol simpan sama dengan APK hasil bungkus biasa.
- **Proyek baru**: Baru > Proyek contoh > Android (Kotlin + XML): satu aktivitas, tata letak XML, tanpa pustaka luar
  (AGP 8.7, Kotlin 2.0, compileSdk 35), nama paket dari nama proyek.

## Cache halaman

`/` dijawab `halaman()` (`src/main.jrg`): alamat skrip dan gaya di `index.html` diberi `?v=` sidik isinya, dan
`router_after` menjawab yang bertanda (serta huruf di `web/aset/huruf/`) dengan `Cache-Control: immutable`. Membuka
IDE lagi cuma mengambil berkas yang berubah; skrip yang sama dipakai dari cache peramban beserta kompilasinya.
Berkas yang dimuat lewat skrip (pekerja, gambar) tidak bertanda dan diambil seperti biasa.

## Kinerja dan hemat daya

Diukur di chromium headless lewat DevTools (`dokumentasi/ide/kerja.md`, 1.0.0 "Optimasi"); yang dijaga supaya HP tidak panas:

- **Tidak ada animasi CSS yang berjalan terus.** Kedip kursor terminal = kelas `padam` dari pengatur waktu 2×/dtk
  (`kedipKursor` di `js/terminal.js`); animasi CSS atas warna/latar menghitung ulang gaya tiap bingkai. Dikunci uji `termKedip`.
- **Pengulang waktu tidur saat halaman tersembunyi** (pelacak AI, kedip kursor) dan tidak menggambar saat itu.
- **Terminal:** pembaruan kecil (≤3 baris) digambar segera (`Vt.segera`), banjir dibatasi ±30 bingkai/dtk; scrollback
  ditambahkan per blok 64 baris dengan `content-visibility`, jadi yang di luar layar tidak ditata.
- **Penyunting berkas besar:** sorotan penuh dan pemindaian nama saran di pekerja (`js/pekerja_sorot.js`); sorotan
  kembali sebagai tambalan bagian yang berubah (dikunci uji `sorotTambal`); saran menyaring bertahap mulai 3 huruf.
- **Pelayan** sudah ringan (API ±2 ms, terminal menunggu lewat `poll`); sumber berat biasanya di halaman, jadi ukur
  halaman dulu sebelum menulis ulang pelayan ke bahasa lain.
- **Keluaran program lewat long-poll**: `/api/baca` dengan `tunggu` (dan `kumpul` untuk tugas latar yang lognya deras);
  jangan kembali ke bertanya berkala dari halaman.
- **Cari di semua berkas** disaring `grep -l` dulu (`saring_grep` di `src/main.jrg`); saringan wajib superset, jadi
  aturan huruf besar-kecil `str::lower` (Kelvin, İ) dan kata non-ASCII dijaga di sana.
- **Biner bahasa terkompilasi disimpan per sidik sumber** (`sidik_kompilasi`), seperti Native JRG: Jalankan tanpa
  perubahan tidak memanggil kompilator lagi (C++ ±8 dtk → 0,16 dtk). Rujukan berkas baru harus masuk `ekst_serta`.

## Pelayan di HP

Android menghentikan proses yang dimulai aktivitas setiap kali aktivitas itu dibuat ulang. Karena itu aktivitas hanya
menjalankan penjaga (`jaga()` di `src/main.jrg`), dan pelayan sungguhan berjalan terlepas, jadi sesi terminal dan
program yang sedang jalan tetap hidup. Permintaan dari situs lain (Origin bukan `127.0.0.1:<port>`) ditolak.

### Kunci pelayan (JRG IDE++)

Port `127.0.0.1` terbuka untuk semua aplikasi di HP, dan pelayan ini bisa menjalankan perintah. Karena itu JRG IDE++ menguncinya:

- `varian/kunci/Kunci.java` (disisipkan `bangun_apk.sh`; gagal dibangun = tidak ada APK) membuat rahasia acak di folder privat aplikasi,
  `HOME/jrg-ide-kunci`, lalu memasangnya sebagai cookie `HttpOnly; SameSite=Strict` sebelum halaman dimuat.
- `src/kunci.jrg`: kalau berkas itu ada saat pelayan mulai, permintaan tanpa kunci dijawab 403. Penjaga memakai header `X-JRG-Kunci`.
  Tanpa berkas itu (laptop, JRG IDE versi Play) pelayan tidak terkunci.
- Iframe pratinjau tidak membawa cookie; izinnya token di alamat `/pratinjau/<token>/`, cuma untuk satu folder.
- `jrg-ide` di Termux dipasangkan sekali: Perangkat > Buat kode (sekali pakai, lima menit, lima tebakan). Kunci Termux cuma bisa
  melihat, mengambil, dan mengirim berkas, dan bisa dicabut dari lembar yang sama.

Yang tidak ditutup: aplikasi lain yang lebih dulu menduduki port 8081 bisa menyamar jadi pelayan dan menerima cookie itu.

### Di komputer (JRG IDE++ untuk Linux, macOS, Windows)

`sh ide/komputer/bungkus.sh [folder biner]` menyusun paket dari `jrgc` dan `jrgm` yang sudah dibangun: `tar.gz` untuk Linux, `JRG IDE++.app` di
dalam `tar.gz` untuk macOS, `zip` untuk Windows. Hasilnya di `ide/target/komputer/`.

- **Membuka**: `jrg-ide` (Linux; `jrg-ide --menu` memasang ikonnya di menu aplikasi), `JRG IDE++.app`, atau `JRG IDE++.cmd`. Pembuka memasang
  `JRG_IDE_KOMPUTER=1`; `src/komputer.jrg` lalu membuka jendela peramban keluarga Chromium tanpa bilah alamat, atau peramban bawaan.
  `JRG_IDE_PERAMBAN=<program>` memilih sendiri, `tidak` tidak membuka apa pun.
- **Kunci**: pelayan membuat `HOME/jrg-ide-kunci` sendiri dan terkunci seperti di HP. Peramban menerima **tiket sekali pakai** (`/masuk?t=...`), bukan
  kuncinya, karena argumen proses terlihat pemakai lain; tiket ditukar dengan cookie `HttpOnly; SameSite=Strict`.
- **Port** 17800 ke atas, dicatat di `HOME/jrg-ide-port`. Dibuka dua kali = pelayan yang sama; kunci cuma dikirim ke port yang tercatat itu.
- **Berhenti sendiri** lima menit sesudah halamannya ditutup (`JRG_IDE_SEPI`, detik), kecuali masih ada sesi terminal.
- **Terminal**: PTY di Linux dan macOS. Di Windows `jrg-pty.exe` (`komputer/jrg-pty.cs`, dikompilasi `bungkus.sh` dengan kompilator .NET bawaan)
  memegang ConPTY dan berbicara dengan pelayan lewat pipa; shell-nya bash dari Git for Windows. Tanpa Git atau jembatannya: konsol berbaris.
- **Agen AI** langsung di komputer: butuh Node.js 22+ milik pemakai, dipasang `npm install -g --prefix ~/jrg-ide-agen` (tanpa sudo; npm global tidak
  berubah). Agen yang sudah dipasang pemakai sendiri didahulukan. Di Windows tanpa terminal penuh, agennya dibuka di jendela konsol sendiri.
- **Terminal di komputer** memakai `$HOME` asli dan memuat `~/.bashrc`, supaya setelan git, kunci SSH, dan login agen terbaca. Di HP `~` tetap folder
  berkas. Alias `pkg`/`apt` dan perintah penyimpanan HP tidak dipasang di komputer.
- **PATH**: dibuka dari ikon, Homebrew dan nvm tidak terlihat, jadi PATH shell login ditanya sekali kalau `npm` tidak ditemukan.
- Paket macOS dan Windows belum ditandatangani: sistemnya memperingatkan saat pertama dibuka.

### Berkas yang berubah di luar penyunting

`/api/baca` menjawab `sidik` isi, dan `/api/simpan` menerimanya kembali sebagai `dasar`. Kalau isi di disk sudah lain (terminal, git, agen AI),
pelayan tidak menulis dan halaman menampilkan lembar "Berkas berubah di luar".

## Menguji

```sh
sh perkakas/ide/uji_ide.sh   # dari akar repo: skenario dasar di chromium headless
sh ide/uji/uji.sh            # penyunting, terminal, bahasa, proyek, Linux, penjaga, Native
sh ide/uji/uji.sh peramban   # cuma bagian peramban; pelayannya terkunci seperti di IDE++
sh ide/uji/uji_kunci.sh      # kunci pelayan dan pasangan Termux; uji_sisipan.sh: Java dan manifes (JRG_UJI_APK=<apk jrgm>)
sh ide/uji/uji_git.sh        # panel Git lewat API: nama berkas bukan pola, titipan .git proyek tidak jalan
sh ide/uji/uji_os.sh         # Linux banyak OS: Debian lewat unduhan halaman, sesi per OS, tanpa zombie, hapus
```

## Belum ada

- Mesin Native tanpa Ubuntu, dan `dok::`/`crypto::`/`re::`/`ptr::` di Native.
- Memasang APK hasil Bungkus langsung dari IDE (aktivitas jrgm belum punya pintunya; laporan #25).
- Masukan interaktif untuk bahasa yang berjalan di halaman (Python, Ruby): masukannya diisi sebelum jalan.
- Lipat kode, banyak kursor, penyunting terbelah. Lipat butuh textarea yang tidak memegang baris terlipat, padahal
  jendela ketik, sorotan, talang, dan ketukan-ke-kursor memetakan baris n ke tinggi n x tinggi baris: itu rancangan ulang
  penyunting, ditunda (diputuskan 0.19).
- Debugger dengan titik henti.

## Asal berkas

Penyunting, penyorot, dan huruf di `web/aset/huruf/` (lisensi OFL, berkas lisensinya ikut) berasal dari aplikasi
Mawar karya penulis yang sama. proot dan talloc mengikuti lisensinya masing-masing (`linux/proot/SUMBER.md`).
