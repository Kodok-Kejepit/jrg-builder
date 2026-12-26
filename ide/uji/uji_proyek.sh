#!/bin/sh
# Uji proyek jrgm (ide/README.md, "Proyek"): rangka jrgm new, Jalankan proyek C tanpa tests/, dan peringatan
# jrgm lint di pemeriksa (modul sendirian tidak dituduh fungsinya tak dipanggil).
set -u
cd "$(dirname "$0")/../.."
J=${JRG_UJI_JRGC:-$PWD/target/release/jrgc}
command -v curl >/dev/null || { echo "dilewati: proyek (butuh curl)"; exit 0; }
d=$(mktemp -d); p=""
port=$((48000 + $$ % 900)); u=http://127.0.0.1:$port
trap 'kill $p 2>/dev/null; rm -rf "$d"' EXIT
gagal=0
cek() { if [ "$1" = 1 ]; then echo "ok: $2"; else echo "GAGAL: $2"; gagal=1; fi; }
( cd ide && exec env HOME="$d" PORT=$port JRG_JRGC="$J" JRG_SOPAN=1 "$J" src/main.jrg ) >"$d/log" 2>&1 &
p=$!
i=0; while [ $i -lt 120 ] && ! curl -s -o /dev/null "$u/api/info"; do i=$((i + 1)); sleep 0.25; done
post() { curl -s -X POST "$u$1" -d "$2"; }
a=$(post /api/proyek/baru '{"nama":"kalku","bahasa":"c"}')
b=$(post /api/proyek/baru '{"nama":"kalku","bahasa":"c"}')
c=$(post /api/proyek/baru '{"nama":"x","bahasa":"cobol"}')
cek "$(case "$a$b$c" in *'"utama":"src/main.c"'*'sudah ada'*'tidak dikenal'*) echo 1;; esac)" "proyek baru dari jrgm new; nama kembar dan bahasa asing ditolak"
if command -v cc >/dev/null; then
  id=$(post /api/mulai '{"nama":"kalku/src/main.c","akar":"kalku","masukan":"","mesin":"interp","mode":"","argumen":[]}' | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  # Keluaran datang sepotong-sepotong; dikumpulkan dari semua bacaan (dulu cuma bacaan terakhir: goyah menurut waktu).
  i=0; h=""; while [ $i -lt 240 ]; do x=$(post /api/baca "{\"id\":$id}"); h="$h$x"; case "$x" in *'"selesai":true'*) break;; esac; i=$((i + 1)); sleep 0.25; done
  cek "$(case "$h" in *'1 + 2 = 3'*'"sukses":true'*) echo 1;; esac)" "proyek C dijalankan tanpa uji di tests/ ($id)"
  # Biner disimpan per sidik sumber: jalan ulang tanpa kompilasi, berkas proyek lain yang berubah ikut terlihat.
  jalan() { id=$(post /api/mulai '{"nama":"kalku/src/main.c","akar":"kalku","masukan":"","mesin":"interp","mode":"","argumen":[]}' | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
    h=""; while [ -n "$id" ]; do x=$(post /api/baca "{\"id\":$id,\"tunggu\":15000}"); h="$h$x"; case "$x" in *'"selesai":true'*) break;; esac; done; echo "$h"; }
  t=$(jalan); n1=$(ls "$d/.cache/jrg-ide/kompilasi" | wc -l)
  sed -i 's/return a + b/return a * b + 100/' "$d/jrg-ide/kalku/src/hitung.c"; u2=$(jalan); n2=$(ls "$d/.cache/jrg-ide/kompilasi" | wc -l)
  cek "$(case "$t$u2" in *'1 + 2 = 3'*'1 + 2 = 102'*) [ "$n1" = 1 ] && [ "$n2" = 2 ] && echo 1;; esac)" "biner C disimpan per sidik; berkas proyek yang berubah dikompilasi ulang ($n1 $n2)"
fi
post /api/simpan '{"nama":"lt.jrg","isi":"fn tak() {\n    1\n}\n\npub fn main() {\n    let y = 5\n    wok(1)\n}\n"}' >/dev/null
post /api/simpan '{"nama":"m/bantu.jrg","isi":"package bantu\n\npub fn f() {\n    1\n}\n"}' >/dev/null
l=$(post /api/periksa '{"nama":"lt.jrg"}'); m=$(post /api/periksa '{"nama":"m/bantu.jrg"}')
cek "$(case "$l" in *'"baris":1,"jenis":"peringatan"'*'"baris":6,"jenis":"peringatan"'*) case "$m" in *'"masalah":[]'*) echo 1;; esac;; esac)" "peringatan jrgm lint di pemeriksa; modul sendirian bersih"
# Long-poll keluaran program (`/api/baca` dengan `tunggu`): keluaran yang tercetak 600 md kemudian tiba dalam SATU
# permintaan; tanpa `tunggu` jawabannya seketika seperti dulu.
post /api/simpan '{"nama":"lp.jrg","isi":"pub fn main() {\n    time::sleep_ms(600)\n    wok(\"datang\")\n    time::sleep_ms(200)\n}\n"}' >/dev/null
id=$(post /api/mulai '{"nama":"lp.jrg","akar":"","masukan":"","mesin":"interp","mode":"","argumen":[]}' | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
t0=$(date +%s); seketika=$(post /api/baca "{\"id\":$id}"); t1=$(date +%s)
lp=$(post /api/baca "{\"id\":$id,\"tunggu\":8000}"); t2=$(date +%s)
cek "$(case "$seketika$lp" in *'"keluaran":""'*'"keluaran":"datang'*) [ $((t1 - t0)) -le 1 ] && [ $((t2 - t1)) -le 4 ] && echo 1;; esac)" "long-poll: keluaran yang datang belakangan tiba dalam satu permintaan, tanpa tunggu seketika"
# Pohon laci dalam satu perjalanan (/api/pohon): aturan lama tetap: tautan folder tidak diikuti, tautan berkas ikut,
# tautan putus dan nama bertitik tidak, folder berat tanpa isi, folder sampai 12 tingkat, berkas sampai 64.
j="$d/jrg-ide/jebak"; mkdir -p "$j/a/node_modules/x" "$j/.r"; echo 1 > "$j/a/node_modules/x/i.js"; echo 1 > "$j/a/b.txt"; echo 1 > "$j/.r/c.txt"
ln -s "$j/a" "$j/tf"; ln -s "$j/a/b.txt" "$j/tb"; ln -s "$j/hilang" "$j/tp"
q="$j/dalam"; for i in $(seq 1 66); do q="$q/l$i"; mkdir -p "$q"; echo $i > "$q/f$i.txt"; done
ph=$(curl -s "$u/api/pohon"); bk=$(curl -s "$u/api/berkas"); fd=$(curl -s "$u/api/folder")
cek "$(python3 - "$ph" "$bk" "$fd" <<'EOF'
import json, sys
p, b, f = (json.loads(x) for x in sys.argv[1:4])
n = [x["nama"] for x in p["berkas"]]; fo = p["folder"]
ok = p["berkas"] == b and p["folder"] == f and "jebak/tb" in n and "jebak/tf" not in fo and not any(x.startswith("jebak/tp") for x in n) \
  and "jebak/a/node_modules" in fo and not any("node_modules/" in x for x in n) and not any("/.r" in x for x in n + fo) \
  and any(x.endswith("/l11") for x in fo) and not any(x.endswith("/l12") for x in fo) \
  and any(x.endswith("/f62.txt") for x in n) and not any(x.endswith("/f63.txt") for x in n)
print(1 if ok else 0)
EOF
)" "pohon satu perjalanan: tautan, folder berat, tersembunyi, batas tingkat folder dan berkas sama seperti dulu"
[ $gagal = 0 ] || { echo "$l"; echo "$m"; echo "$seketika"; echo "$lp"; tail -n 5 "$d/log"; }
# Pelayan di dalam aplikasi hasil "Bungkus jadi APK": halaman sendiri dilayani, situs lain dan `.bungkus/` ditolak.
bungkusan() {  # bungkusan <jenis> <berkas> <port>
  mkdir -p "$d/b$1/.bungkus"; cp ide/web/bungkus/* "$d/b$1/.bungkus/"
  printf '{"jenis":"%s","judul":"Uji","berkas":"%s","awal":"%s","bahasa":"jrg","vm":false}' "$1" "$2" "$2" >"$d/b$1/.bungkus/bungkus.json"
  printf 'pub fn main() { wok([1][5]) }\n' >"$d/b$1/p.jrg"; echo '<h1>toko</h1>' >"$d/b$1/index.html"
  ( cd "$d/b$1" && exec env PORT=$3 JRG_JRGC="$J" "$J" .bungkus/pelayan.jrg ) >"$d/b$1.txt" 2>&1 &
}
bp=$((port + 1500)); bungkusan konsol p.jrg $bp; b1=$!; bungkusan situs index.html $((bp + 1)); b2=$!
i=0; while [ $i -lt 40 ] && ! { curl -s -o /dev/null "http://127.0.0.1:$bp/" && curl -s -o /dev/null "http://127.0.0.1:$((bp + 1))/"; }; do i=$((i + 1)); sleep 0.25; done
kode_b() { curl -s -o /dev/null -w '%{http_code} ' "$@"; }
m=$(curl -s -X POST -H "Origin: http://127.0.0.1:$bp" "http://127.0.0.1:$bp/mulai" -d '{}' | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
sleep 1; k=$(curl -s -X POST "http://127.0.0.1:$bp/baca" -d "{\"id\":${m:-0}}")
cek "$(case "$k" in *'di luar'*'"selesai":true'*|*'"selesai":true'*'di luar'*) echo 1;; esac)" "aplikasi bungkusan: program konsol jalan, galatnya berbahasa Indonesia"
a=$(kode_b -X POST -H 'Origin: http://jahat.example' "http://127.0.0.1:$bp/mulai" -d '{}'; kode_b -H 'Sec-Fetch-Site: cross-site' "http://127.0.0.1:$bp/bungkus.json"; kode_b -H 'Host: jahat.example' "http://127.0.0.1:$bp/"
  kode_b "http://127.0.0.1:$((bp + 1))/"; kode_b "http://127.0.0.1:$((bp + 1))/.bungkus/bungkus.json"; kode_b "http://127.0.0.1:$((bp + 1))/%2ebungkus/pelayan.jrg")
cek "$([ "$a" = '403 403 403 200 404 404 ' ] && echo 1)" "aplikasi bungkusan: situs lain ditolak, halaman sendiri dilayani, .bungkus/ tidak ($a)"
kill $b1 $b2 2>/dev/null
exit $gagal
