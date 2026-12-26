#!/bin/sh
# Uji fitur IDE sejak 0.6 (0.7: alat kode; 0.8: terminal, bahasa terkompilasi) di chromium headless (pelengkap perkakas/ide/uji_ide.sh, yang tetap
# menguji 0.1 sampai 0.5). Pakai: sh ide/uji/uji.sh [peramban] dari akar repo; JRG_UJI_JRGC untuk jrgc lain.
set -u
cd "$(dirname "$0")/../.."
J=${JRG_UJI_JRGC:-$PWD/target/release/jrgc}
krom=$(command -v chromium || command -v chromium-browser || command -v google-chrome || true)
if [ -z "$krom" ] || ! command -v node >/dev/null || ! command -v curl >/dev/null; then
  echo "dilewati: butuh chromium, node dan curl"; exit 0
fi
port=$((48000 + $$ % 900))
# Pelayan dihentikan lewat /api/keluar dulu: itu menutup sesi terminal (shell PTY) yang dibuka uji. `kill` saja
# meninggalkan shell itu tanpa induk, dua per jalan uji, dan menambah hitungan proses Termux.
d=$(mktemp -d); trap 'curl -s -X POST -H "X-JRG-Kunci: $kunci" "http://127.0.0.1:$port/api/keluar" -d "{}" >/dev/null 2>&1; sleep 0.5; kill $p $pa 2>/dev/null; rm -rf "$d"' EXIT
# Penyedia AI tiruan (kompatibel OpenAI) untuk uji Asisten AI tanpa kunci.
aiport=$((port + 1000)); node ide/uji/ai_tiruan.js $aiport >/dev/null 2>&1 & pa=$!
# Remote git lokal untuk uji dorong dan klon (file://), tersembunyi dari pohon berkas.
command -v git >/dev/null && mkdir -p "$d/jrg-ide" && git init -q --bare -b main "$d/jrg-ide/.remote.git" 2>/dev/null
# Cetakan "Bungkus jadi APK" bohongan: uji ini cuma memeriksa pengenalan proyeknya, bukan membungkus.
: > "$d/cetakan.apk"
# Pelayannya terkunci seperti di IDE++ (cookie dipasang peramban.js); keadaan tanpa kunci diuji perkakas/ide/uji_ide.sh.
kunci=$(printf 'a1%.0s' $(seq 1 32)); printf %s "$kunci" > "$d/jrg-ide-kunci"
( cd ide && exec env HOME="$d" JRG_IDE_CETAKAN="$d/cetakan.apk" PORT=$port JRG_JRGC="$J" JRG_SOPAN=1 "$J" src/main.jrg ) >"$d/pelayan.txt" 2>&1 &
p=$!
i=0; while [ $i -lt 80 ] && ! curl -s -o /dev/null "http://127.0.0.1:$port/"; do i=$((i + 1)); sleep 0.25; done
h=$(JRG_UJI_KUNCI="$kunci" JRG_UJI_AI="http://127.0.0.1:$aiport/v1" node ide/uji/peramban.js "$krom" "http://127.0.0.1:$port/" 2>&1)
gagal=0
periksa() {  # periksa <kunci> <nilai yang diharapkan> <penjelasan>
  case "$h" in
    *"\"$1\":\"$2"*) echo "ok: $3";;
    *) echo "GAGAL: $3 — $1 harusnya diawali \"$2\""; gagal=1;;
  esac
}
periksa logo "128|true|#0B1230 #B8CCFF" "logo JRG++ di kepala dan ikon tab; tema Air mengikuti logo"
periksa logoJrg "jingga|abu|false" "logo .jrg dan jrgm.toml dari pemilik, tanpa metadata; .toml lain memakai ikon biasa"
periksa bilahSempit "true,true,true|true" "bilah bawah di layar 320, 360, 390: tab tidak bertumpuk, posisi kursor di kepala"
periksa tabPolos "0nama1" "tab editor cuma berisi nama berkas dan tombol tutup, tanpa logo"
periksa ikonBerkas "|true|" "tiap jenis berkas yang bisa dijalankan punya ikon sendiri"
periksa ikon "8|true|true|image/png|true" "ikon dan logo: bentuk, logo IDE diganti lalu dikembalikan, PNG proyek mengisi [android] ikon"
periksa logoPolos "none|false" "logo IDE bisa disembunyikan (polos) dan pilihannya tersimpan"
periksa pohon "2c,2c,2u" "pohon berkas bergaris: dua kolom di kedalaman dua, anak terakhir berujung"
periksa periksa "3:" "pemeriksa galat menandai baris 3 di talang"
periksa masalah "proyekku/src/rusak.jrg:3:19" "panel Masalah menyebut berkas:baris:kolom"
periksa simbolBerkas "struct T:2, impl T:3, fn m:4, fn f:6" "simbol berkas JRG"
periksa saran "pub fn g() { str::split()|str::split(s, pemisah) -> array" "saran ketik menulis str::split() dan menampilkan tanda tangannya"
periksa palet "argumen.jrg" "palet buka cepat"
periksa argumen "[satu, dua tiga]" "argumen program sampai ke env::args(), kutip mengelompokkan"
periksa uji "Uji · Gagal, kode 1|--- 2 test: 1 lulus, 1 gagal ---|1" "mode uji menjalankan test_*/uji_* dan menautkan barisnya"
periksa unggah "1 berkas, 700000 byte, utuh" "unggah berpotongan: berkas biner 700 KB tiba utuh"
periksa zip "a/x.txt=halo,a/b/y.txt=3" "zip folder untuk unduhan peramban"
periksa salin "proyekku/src/rusak-salinan.jrg" "gandakan berkas dari pohon"
periksa kembali "true,false,false" "tombol kembali menutup lembar dulu, lalu menyerahkan ke Android"
periksa latarGambar "2,true,true" "latar gambar dari pemilih berkas, panel jadi tembus"
periksa latarVideo "true,true,terbaca,true" "latar video: tanpa suara, berulang, terbaca"
periksa latarHapus "false,false" "latar dihapus"
periksa jendela "300|xyzfn f2989() { wok(2989) }|urung persis" "berkas 3000 baris: textarea memegang 300 baris, ketikan di baris 2990 tersimpan, urung persis"
periksa sorotTambal "sama,sama,sama" "sorotan berkas besar lewat tambalan pekerja sama persis dengan sorotan penuh (komentar blok, baris baru)"
periksa termKedip "true|0" "kursor terminal berkedip lewat kelas, tanpa animasi CSS yang berjalan"
periksa ketukJauh "Br 9, Kol 1|0" "ketukan jari di baris 9 sesudah menggulir dari baris 2990: kursor di baris 9, tidak menggulir"
periksa android "Proyek Android (Kotlin, Gradle)|true|true|false|Bangun APK|true|true" "rangka Android (Kotlin + XML) dikenali Bungkus jadi APK sebagai proyek Gradle; tanpa Linux tombolnya mati dan menyebut JRG IDE++"
periksa flutter "true|true" "proyek Flutter ditolak dengan alasannya"
periksa androidAkar "halodroid|app:id.jrg.halodroid:1.0" "folder proyek Android dikirim tanpa garis miring di belakang; modul app, id dan versi dari build.gradle.kts"
periksa bungkusAtur "pre|id.jrg.proyekku|false,Lama" "Bungkus jadi APK: setelannya tidak menimpa Baris panjang (setelan lama dipindah), nama paket mengikuti sumbernya"
periksa menuLain "apl|true|true,false,false" "menu Lainnya bertab dan mengingat bagiannya; kata kunci tidak bisa diganti namanya"
periksa pohonBesar "false|61,true,false|0" "proyek besar: folder di atas 60 berkas terlipat, target dimuat saat dibuka, cari melewatinya"
periksa tabBerat "besar/target/debug/x.txt|true" "tab di folder hasil bangun pulih sesudah muat ulang dan barisnya ditandai aktif"
case "$h" in *'"git":"tanpa git"'*) echo "dilewati: Git (tidak ada git di mesin uji)";; *) periksa git "Mulai git di gitku|true,1,U|1:awal" "Git: mulai repo, berkas belum dilacak, commit pertama menanyakan penulis, riwayat";; esac
case "$h" in *'"gitRemote":"tanpa remote"'*) echo "dilewati: dorong dan klon git";; *) periksa gitRemote "true|halo|.remote|true" "Git: remote origin, dorong cabang pertama, klon file://, kepala menyebut remote";; esac
case "$h" in *'"cargo":"tanpa cargo"'*) echo "dilewati: cargo check (tidak ada cargo di mesin uji)";; *) periksa cargo "karat/src/main.rs:1:5,karat/src/main.rs:3:20|cargo check selesai: 1 galat, 1 peringatan" "Periksa cargo: galat dan peringatan proyek Rust masuk panel Masalah";; esac
periksa gantiSemua "4 temuan di 3 berkas|fn zkali(a) { a }/fn zhitan() { zkali(3) }|wok(zkali(5))|zhit lagi" "cari dan ganti di semua berkas: kata utuh, berkas yang tidak dicentang tetap"
periksa ikonTab "6,1,bingkai|tanpa,false|neon" "pembuat ikon: enam tab, urung dan ulang setelan"
periksa simbolSh "halo,dua" "simbol sh: fungsi tanpa kata function tidak menjatuhkan daftar simbol"
periksa ai "aiuji/ubah.txt|alamat harus diawali http:// atau https://|http://127.0.0.1:20128,true,true,5" "Asisten AI: lacak berkas yang diubah agen, alamat penyedia diperiksa, kunci tidak bocor ke halaman"
periksa aiAgen "1:AI: mengurangi, harusnya menjumlah|def tambah(a, b):/    return a + b|0|Selesai: ditandai 1; diterapkan: aiapp/hitung.py" "Asisten AI (penyedia tiruan): baca, tandai baris salah di Masalah, usul ubah diterapkan, tanda lama dibuang, ringkasan"
case "$h" in *'"python":"tanpa python"'*) echo "dilewati: Python bercabang (tidak ada python3)";; *) periksa python "pyx/main.py,pys/src/paket/__main__.py|utama 6 ['a']|modul 1.2 9|src 42|true:Berkas utama: pyx/main.py" "Python bercabang: proyek dikenali, -m untuk impor relatif, src/, Siapkan Python di menu folder";; esac
periksa definisi "kd/b.jrg|Br 3, Kol 8" "F12: ke definisi di berkas lain, kursor di namanya"
periksa rujukan "2|kalikan" "Shift+F12: rujukan di semua berkas"
periksa gantiNama "1/0,1/0" "F2: ganti nama simbol di dua berkas"
periksa rapikanPenuh "pub fn main() {|true" "rapikan penuh lewat formatter JRG: spasi di dalam baris juga"
periksa rapikan '\"package main\\n\\npub fn main() {\\n    if true {\\n        wok(\\\"a {\\\")\\n    }\\n}\\n\"' "rapikan: indentasi menurut kurung, teks dilewati"
periksa pindahBaris 'pub fn main() {|wok(\"a {\")|if true {' "Alt+atas memindahkan baris"
periksa hapusBaris "7" "Ctrl+Shift+K menghapus baris"
periksa kurung "2" "pasangan kurung disorot"
periksa tabKeadaan "Br 3, Kol 13|true" "pindah tab: kursor dan riwayat urung tetap"
periksa cuplikanSaran "forifor rentang" "cuplikan muncul di saran"
periksa cuplikan '\"for i in 0..10 {\\n}pub fn main() {\"' "cuplikan fori ditulis, kursor di tempatnya"
periksa riwayatBeda "1- versi satu|1+ versi dua" "riwayat: beda baris dengan versi sekarang"
periksa riwayat '\"versi satu\\n\"' "riwayat: versi lama dipulihkan"
periksa terhapus "isi yang dihapus" "berkas terhapus dipulihkan"
periksa todo "kd/todo.jrg:1,kd/todo.jrg:2" "daftar TODO/FIXME, kata utuh"
periksa sesi "a.jrg,b.jrg,rapi.jrg,rw.jrg,hilang.jrg|kd/b.jrg" "tab terbuka dipulihkan sesudah muat ulang"
periksa cariPola "pub fn kali3(x) { y / 3 }" "cari dan ganti dengan pola dan kata utuh, \$1 di pengganti"
periksa paletSimbol "Br 3, Kol 1" "palet @ melompat ke simbol"
periksa profil "Profil|true|true|f,main" "jalankan dengan profil: laporan jadi kartu per fungsi"
periksa termLaci "true|none|true|true" "terminal penuh di HP: kepala disembunyikan, laci berkas dibuka dari bilah sesi dan tampil di atas terminal"
periksa termWarna "vf1 vt|600" "terminal: PTY sungguhan, warna ANSI dan tebal"
periksa termCtrl "1|130" "terminal: Ctrl dari baris tombol + c menghentikan sleep (kode 130)"
periksa termAlt "masuk|keluar|true" "terminal: layar alternatif masuk dan keluar"
periksa termUkuran "true|" "terminal: ukuran layar sampai ke stty size"
periksa termKursor "6,9,7,4,0" "terminal: gerak kursor tanpa tulisan (panah kanan di Debian/Ubuntu) langsung tergambar"
periksa termUbah "true|0|true" "terminal: papan ketik buka-tutup dan layar diputar tidak mengosongkan atau memotong isi"
periksa termGulir "true" "terminal: PgUp di prompt menggulir riwayat"
periksa termBilah "true|true|true|true" "terminal: bilah Salin tidak menutupi pilihan, bisa digeser, tempatnya diingat"
periksa termKlip "true" "terminal: Tempel mengambil papan klip Android lewat JRGKlip"
periksa termLebar "true" "terminal: huruf lebar dua sel"
periksa termTempel "true" "terminal: tempelan banyak baris tetap banyak baris"
periksa konsolTempel "true|ok" "konsol berbaris: tempelan banyak baris (kotak tumbuh, dijalankan sebagai skrip)"
periksa termBuka "dibuka.txt" "terminal: buka <berkas> membuka penyunting (OSC)"
periksa termJalan "di-terminal 42" "Ctrl+Shift+Enter menjalankan berkas di terminal"
periksa termPulih "2|sesi-2|di-terminal 42" "terminal: panel terbuka lagi, dua sesi dan isinya pulih sesudah muat ulang"
periksa termUlang "false|kd/term.jrg" "terminal: memulihkan sesi tidak menjalankan lagi perintah IDE di keluaran lamanya"
periksa termTutup "1" "terminal: sesi ditutup di pelayan juga"
periksa simbolSemua "tg/alat.jrg|Br 3, Kol 1" "Ctrl+T: simbol di semua berkas, membuka berkasnya di barisnya"
periksa tugas "tg:jrgc main.jrg --vm|true" "perintah proyek tersimpan per proyek dan jalan di terminal dari akarnya"
periksa huruf "15/15px|21/21px" "ukuran huruf: Ctrl+= dan cubit dua jari di penyunting"
periksa rapiSimpan '7:        wok(\"a\")' "rapikan saat simpan (Pengaturan)"
periksa cadangan "mint|true,false" "pengaturan dicadangkan ke berkas dan dipulihkan"
periksa tutupLain "acak.jrg" "tutup tab lain"
periksa pilihan "ok|pilihan 11" "jalankan pilihan: cuma baris terpilih, import berkasnya ikut"
periksa f8 "Br 4, Kol 12" "F8 melompat ke masalah berikutnya di berkas lain"
periksa lint "peringatan 2" "peringatan jrgm lint sampai ke panel Masalah"
periksa konflik "tiga dari luar|Xdua dari luar" "berkas terbuka diubah dari luar: tab bersih ikut, tab berketikan bertanya dulu"
periksa pratinjau "rgb(1, 2, 3)|modul|data|ditolak" "pratinjau HTML: CSS, modul dan fetch tetangganya; proyek lain tidak terbaca"
periksa termux "chmod +x \$PREFIX/bin/jrg-ide|&& jrg-ide pasangkan 8 angka|kunci tak terbaca halaman" "pelayan terkunci: menu Perangkat membuat kode pasangan Termux; cookie kuncinya HttpOnly"
periksa banding "tg/pilih.jrg → tg/salah.jrg: +1 −5 baris" "bandingkan dengan berkas lain"
case "$h" in
  *'"bahasaC":"tanpa"'*) echo "dilewati: bahasa C (tidak ada kompilator C di mesin ini)";;
  *) periksa bahasaC "C 42|kd/c2.c:2" "C dikompilasi lalu dijalankan; galat kompilator bertaut ke barisnya";;
esac
case "$h" in *'"galat":[]'*) echo "ok: nol galat JavaScript";; *) echo "GAGAL: galat JavaScript: $h"; gagal=1;; esac
[ $gagal = 0 ] || { echo "$h"; head -5 "$d/pelayan.txt"; }
# `sh ide/uji/uji.sh peramban`: cukup bagian peramban.
[ "${1:-}" = peramban ] && exit $gagal
sh ide/uji/uji_linux.sh || gagal=1
sh ide/uji/uji_penjaga.sh || gagal=1
sh ide/uji/uji_kunci.sh || gagal=1
sh ide/uji/uji_sisipan.sh || gagal=1
sh ide/uji/uji_proyek.sh || gagal=1
sh ide/uji/uji_native.sh || gagal=1
exit $gagal
