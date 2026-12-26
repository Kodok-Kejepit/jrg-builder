#!/bin/sh
# Uji JRG IDE++ di komputer (ide/README.md, "Di komputer") atas PAKET jadinya: kunci, tiket, konsol, terminal, jalankan.
# Pakai: sh ide/uji/uji_komputer.sh [folder biner]. Jalan di Linux, macOS, dan Git Bash (Windows).
set -u
cd "$(dirname "$0")/../.."
command -v curl >/dev/null || { echo "dilewati: komputer (butuh curl)"; exit 0; }
gagal=0; p=""
cek() { if [ "$1" = 1 ]; then echo "ok: $2"; else echo "GAGAL: $2"; gagal=1; fi; }
hasil=$(sh ide/komputer/bungkus.sh "${1:-target/release}") || exit 1
d=$(mktemp -d) || exit 1
trap '[ -z "$p" ] || kill $p 2>/dev/null; rm -rf "${d:?}"' EXIT
win=""; case "$(uname -s)" in MINGW*|MSYS*) win=1 ;; esac
# Folder berspasi: tempat orang menaruhnya tidak bisa dipilih.
mkdir -p "$d/uji paket" "$d/rumah"
case "$hasil" in *.zip) powershell -NoProfile -Command "Expand-Archive -LiteralPath '$(cygpath -w "$hasil")' -DestinationPath '$(cygpath -w "$d/uji paket")'" ;; *) tar xzf "$hasil" -C "$d/uji paket" ;; esac
akar=$(dirname "$(find "$d/uji paket" -type d -name ide | head -1)")
[ -d "$akar/ide/src" ] || { echo "GAGAL: isi paket $hasil tidak terbongkar"; exit 1; }
# Biner harus jalan di sistem yang lebih tua dari pembangunnya: glibc wajib paling tinggi 2.35, tanpa runtime Visual C++.
glibc() { objdump -T "$@" 2>/dev/null | grep -v ' w ' | grep -oE 'GLIBC_[0-9.]+' | sort -uV | tail -1; }
if [ -n "$win" ]; then cek "$(grep -aqi 'vcruntime140' "$akar"/bin/jrg[cm].exe || echo 1)" "jrgc dan jrgm tidak butuh runtime Visual C++"
elif [ "$(uname -o 2>/dev/null)" = GNU/Linux ]; then g=$(glibc "$akar/bin/jrgc" "$akar/bin/jrgm")
  cek "$([ -n "$g" ] && [ "$(printf '%s\n' "$g" GLIBC_2.35 | sort -V | tail -1)" = GLIBC_2.35 ] && echo 1)" "jrgc dan jrgm jalan di glibc 2.35 ke atas (yang wajib: ${g:-tidak terbaca})"
fi
port=$((47000 + $$ % 900)); u=http://127.0.0.1:$port
rumah="$d/rumah"; [ -z "$win" ] || rumah=$(cygpath -w "$rumah")
# npm tiruan (tanpa internet): memasang `gemini` yang menulis alamat penyedia yang diterimanya. Di Windows node-nya asli.
mkdir -p "$d/alat"
if [ -n "$win" ]; then
  printf '@echo off\r\necho agen %%OPENAI_BASE_URL%% >"%%HOME%%\\agen.txt"\r\nexit\r\n' >"$d/alat/gemini.asal"
  printf '#!/bin/sh\necho "agen $OPENAI_BASE_URL" >"$HOME/agen.txt"\n' >"$d/alat/gemini.sh"
  printf '@echo off\r\nmkdir "%%~4" 2>nul\r\ncopy /y "%%~dp0gemini.asal" "%%~4\\gemini.cmd" >nul\r\ncopy /y "%%~dp0gemini.sh" "%%~4\\gemini" >nul\r\necho %%*>"%%~dp0npm.txt"\r\n' >"$d/alat/npm.cmd"
else
  printf '#!/bin/sh\necho "agen $OPENAI_BASE_URL" >"$HOME/agen.txt"\n' >"$d/alat/gemini.asal"
  printf '#!/bin/sh\necho v22.1.0\n' >"$d/alat/node"
  printf '#!/bin/sh\nd=$(dirname "$0"); mkdir -p "$4/bin"; cp "$d/gemini.asal" "$4/bin/gemini"; echo "$*" >"$d/npm.txt"\n' >"$d/alat/npm"
  chmod 755 "$d/alat/"*
fi
PATH="$d/alat:$PATH"; export PATH
# Peramban tiruan: mencatat alamat yang dibuka, seperti yang diterima peramban sungguhan.
printf '#!/bin/sh\nprintf %%s "$1" >"%s"\n' "$d/alamat" >"$d/peramban"; chmod 755 "$d/peramban"
PERAMBAN=tidak
mulai() {
  if [ -n "$win" ]; then
    ( cd "$akar/ide" && exec env HOME="$rumah" PORT=$port JRG_IDE_PERAMBAN=tidak JRG_IDE_KOMPUTER=1 JRG_SOPAN=1 JRG_BAHASA=id \
      JRG_JRGC="$(cygpath -w "$akar/bin/jrgc.exe")" JRG_IDE_SEPI="${1:-300}" "$akar/bin/jrgc.exe" src/main.jrg ) >>"$d/log" 2>&1 &
  else ( exec env HOME="$rumah" PORT=$port JRG_IDE_PERAMBAN="$PERAMBAN" JRG_IDE_SEPI="${1:-300}" "$akar/jrg-ide" ) >>"$d/log" 2>&1 & fi
  p=$!; i=0
  while [ $i -lt 240 ] && kill -0 $p 2>/dev/null && [ "$(curl -s -o /dev/null -w '%{http_code}' "$u/masuk")" != 403 ]; do i=$((i + 1)); sleep 0.25; done
}
mulai
K=$(cat "$d/rumah/jrg-ide-kunci" 2>/dev/null)
[ ${#K} = 64 ] || { echo "GAGAL: pelayan tidak menyala atau tidak membuat kunci"; cat "$d/log"; exit 1; }
kode() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
api() { r=$1; shift; curl -s -H "Cookie: jrgkunci=$K" "$u/api/$r" "$@"; }
cek "$([ "$(kode "$u/")$(kode "$u/api/info")$(kode "$u/masuk?t=salah")" = 403403403 ] && echo 1)" "tanpa kunci dan dengan tiket salah: 403"
T=$(printf 'c3%.0s' $(seq 1 32)); printf %s "$T" >"$d/rumah/jrg-ide-tiket"
kue=$(curl -s -D - -o /dev/null "$u/masuk?t=$T" | tr -d '\r'); lagi=$(kode "$u/masuk?t=$T")
cek "$(echo "$kue" | grep -qi "^set-cookie: jrgkunci=$K;.*httponly" && echo "$kue" | grep -qi 'samesite=strict' && [ "$lagi" = 403 ] && echo 1)" "tiket ditukar cookie sekali saja (kedua kalinya: $lagi)"
if [ -z "$win" ]; then cek "$(ls -l "$d/rumah/jrg-ide-kunci" | grep -q '^-rw-------' && echo 1)" "berkas kunci cuma terbaca pemiliknya"; fi
cek "$(api info | grep -q '"komputer":true' && api info | grep -q '"varian":"terminal"' && echo 1)" "halaman tahu ini IDE++ di komputer"
api simpan -X POST -d '{"nama":"p/halo.jrg","isi":"fn main() { wok(6 * 7) }\n"}' >/dev/null
cek "$(api berkas | grep -q '"p/halo.jrg"' && echo 1)" "simpan dan daftar berkas di subfolder"
n=$(api mulai -X POST -d '{"nama":"p/halo.jrg"}' | sed -n 's/.*"id":\([0-9]*\).*/\1/p'); k=""; i=0
while [ $i -lt 10 ]; do k="$k$(api baca -X POST -d "{\"id\":${n:-0},\"tunggu\":2000}")"; case "$k" in *'"selesai":true'*) break ;; esac; i=$((i + 1)); done
cek "$(case "$k" in (*'"42\n"'*) echo 1 ;; esac)" "Jalankan berkas JRG menjawab 42"
i=0; while [ $i -lt 9 ]; do api simpan -X POST -d "{\"nama\":\"p/c$i.txt\",\"isi\":\"jarum$i\\n\"}" >/dev/null; i=$((i + 1)); done
k=$(api "cari?kata=jarum7")
cek "$(case "$k" in (*p/c7.txt*) echo 1 ;; esac)" "cari di semua berkas menemukan isinya"
# Konsol berbaris: satu shell yang ditulisi baris demi baris; satu-satunya konsol di Windows.
n=$(api konsol/mulai -X POST -d '{"dir":"p"}' | sed -n 's/.*"id":\([0-9]*\).*/\1/p'); k=""
api tulis -X POST -d "{\"id\":${n:-0},\"teks\":\"ls; echo k\$((40+2))k\\n\"}" >/dev/null; i=0
while [ $i -lt 10 ]; do k="$k$(api baca -X POST -d "{\"id\":${n:-0},\"tunggu\":2000}")"; case "$k" in *k42k*|*galat\":\"[a-z]*) break ;; esac; i=$((i + 1)); done
cek "$(case "$k" in (*halo.jrg*k42k*) echo 1 ;; esac)" "konsol berbaris: shell di folder proyek menjawab"
[ $gagal = 0 ] || echo "$k" | head -c 900
# Agen AI langsung di komputer: pasang ke folder sendiri, lalu jalankan dengan alamat penyedia.
sebelum=$(api ai); n=$(api ai/pasang -X POST -d '{"id":"gemini"}' | sed -n 's/.*"id":\([0-9]*\).*/\1/p'); k=""; i=0
while [ $i -lt 10 ]; do k="$k$(api baca -X POST -d "{\"id\":${n:-0},\"tunggu\":2000}")"; case "$k" in (*'"selesai":true'*|*'{"galat":"'[a-z]*) break ;; esac; i=$((i + 1)); done
ada() { echo "$1" | tr '{' '\n' | grep '"id":"gemini"' | grep -c '"ada":true'; }
cek "$(case "$k" in (*JRG-AGEN-SIAP*) [ "$(ada "$sebelum")$(ada "$(api ai)")" = 01 ] && grep -q '@google/gemini-cli' "$d/alat/npm.txt" && ls "$d/rumah/jrg-ide-agen" >/dev/null && echo 1 ;; esac)" "agen AI dipasang npm ke folder IDE sendiri"
[ $gagal = 0 ] || echo "$sebelum $k" | tail -c 900
api ai/penyedia -X POST -d '{"url":"http://127.0.0.1:9/v1","kunci":"k"}' >/dev/null
if [ -n "$win" ]; then api ai/jendela -X POST -d '{"id":"gemini","dir":"p"}'; echo
  i=0; while [ $i -lt 40 ] && [ ! -s "$d/rumah/agen.txt" ]; do i=$((i + 1)); sleep 0.25; done
  cek "$(grep -q 'agen http://127.0.0.1:9/v1' "$d/rumah/agen.txt" && echo 1)" "agen AI jalan di jendela konsol dengan alamat penyedia"
  : >"$d/rumah/agen.txt"
fi
if api info | grep -q '"pty":true'; then
  printf 'export DARI_BASHRC=ya\n' >"$d/rumah/.bashrc"
  s=$(api pty/buka -X POST -d '{"kolom":91,"baris":33}' | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  tulis() { api pty/tulis -X POST -d "{\"id\":$s,\"teks\":\"$1\"}" >/dev/null; }
  # Seluruh log sesi, ditunggu sampai memuat `$1` (paling lama 10 detik).
  tunggu() { i=0; while [ $i -lt 40 ]; do k=$(api pty/baca -X POST -d "{\"sesi\":[[$s,0]],\"ms\":0}"); case "$k" in *$1*) return 0 ;; esac; i=$((i + 1)); sleep 0.25; done; return 1; }
  tulis 'echo rc=$DARI_BASHRC apt=$(alias apt >/dev/null 2>&1 && echo x)=; . ~/.config/jrg-ide/ai.env; gemini; echo g$((1+2))g\r'; tunggu g3g
  cek "$(grep -q 'agen http://127.0.0.1:9/v1' "$d/rumah/agen.txt" && { [ -n "$win" ] || ls -l "$d/rumah/.config/jrg-ide/ai.env" | grep -q '^-rw-------'; } && echo 1)" "agen AI jalan di terminal dengan alamat penyedia (ai.env cuma terbaca pemiliknya)"
  # Shell Android (mksh) tidak membaca .bashrc; di sana cuma aliasnya yang diperiksa.
  rc=ya; [ -x /system/bin/sh ] && rc=""
  cek "$(case "$k" in (*"rc=$rc apt=="*) echo 1 ;; esac)" "terminal memuat .bashrc pemakai dan tidak menutupi apt"
  tulis 'stty size; echo a$((40+2))b\r'; tunggu a42b
  cek "$(case "$k" in (*"33 91"*a42b*) echo 1 ;; esac)" "terminal PTY: ukuran 33x91 dan perintah jalan"
  api pty/ukuran -X POST -d "{\"id\":$s,\"kolom\":70,\"baris\":20}" >/dev/null
  tulis 'stty size; echo m$((1+4))m; sleep 60\r'; tunggu m5m; sleep 0.5; tulis '\u0003'; sleep 0.5
  tulis 'echo z$((1+1))z\r'; tunggu z2z
  cek "$(case "$k" in (*"20 70"*z2z*) echo 1 ;; esac)" "terminal PTY: ganti ukuran, dan Ctrl-C menghentikan sleep"
  [ $gagal = 0 ] || echo "$k" | tail -c 1500
  api pty/tutup -X POST -d "{\"id\":$s}" >/dev/null
else echo "dilewati: terminal PTY (belum ada di OS ini; konsol berbaris yang dipakai)"; fi
# Klik ikon kedua kalinya: memakai pelayan yang sama, bukan membuat yang baru.
p1=$p; PERAMBAN="$d/peramban"
if [ -n "$win" ]; then HOME="$rumah" JRG_IDE_PERAMBAN=tidak PORT=$port "$akar/JRG IDE++.cmd" </dev/null >>"$d/log" 2>&1; rc=$?
else mulai; wait $p; rc=$?; p=$p1; fi
cek "$([ $rc = 0 ] && kill -0 $p 2>/dev/null && [ "$(cat "$d/rumah/jrg-ide-port")" = $port ] && echo 1)" "dibuka dua kali: pelayan yang sama dipakai lagi"
if [ -z "$win" ]; then
  i=0; while [ $i -lt 20 ] && [ ! -s "$d/alamat" ]; do i=$((i + 1)); sleep 0.25; done
  a=$(cat "$d/alamat" 2>/dev/null); isi=$(curl -s -L -c "$d/kue" -b "$d/kue" "$a")
  cek "$(case "$a" in (*"$K"*) ;; ("$u/masuk?t="*) echo "$isi" | grep -q 'data-varian="terminal"' && echo 1 ;; esac)" "alamat untuk peramban membuka halaman IDE++, tanpa memuat kuncinya"
  XDG_DATA_HOME="$d/data" "$akar/jrg-ide" --menu >/dev/null; f="$d/data/applications/id.jrg.ide.desktop"
  cek "$(grep -qF "Exec=\"$akar/jrg-ide\"" "$f" && [ -f "$(sed -n 's/^Icon=//p' "$f")" ] && XDG_DATA_HOME="$d/data" "$akar/jrg-ide" --menu-copot >/dev/null && [ ! -e "$f" ] && echo 1)" "ikon menu dipasang dan dicopot"
fi
api keluar -X POST -d '{}' >/dev/null; wait $p 2>/dev/null
mulai 3; i=0; while [ $i -lt 60 ] && kill -0 $p 2>/dev/null; do i=$((i + 1)); sleep 0.25; done
cek "$(kill -0 $p 2>/dev/null || echo 1)" "tanpa halaman yang menyapa, pelayan berhenti sendiri"
[ $gagal = 0 ] || { echo "--- log"; tail -30 "$d/log"; }
exit $gagal
