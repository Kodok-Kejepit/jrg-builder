#!/bin/sh
# Uji kunci pelayan (ide/README.md, "Kunci pelayan"): dengan HOME/jrg-ide-kunci, yang tidak membawa kunci ditolak,
# penjaga tetap mengenali pelayannya, dan `jrg-ide` di Termux cuma bisa bertukar berkas sesudah dipasangkan.
set -u
cd "$(dirname "$0")/../.."
J=${JRG_UJI_JRGC:-$PWD/target/release/jrgc}
command -v curl >/dev/null || { echo "dilewati: kunci (butuh curl)"; exit 0; }
d=$(mktemp -d); g=""; port=$((46000 + $$ % 900)); u=http://127.0.0.1:$port
K=$(printf 'a1%.0s' $(seq 1 32))
trap 'kill $g 2>/dev/null; curl -s -X POST -H "X-JRG-Kunci: $K" "$u/api/keluar" -d "{}" >/dev/null 2>&1; rm -rf "$d"' EXIT
gagal=0
cek() { if [ "$1" = 1 ]; then echo "ok: $2"; else echo "GAGAL: $2"; gagal=1; fi; }
kode() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
printf %s "$K" >"$d/jrg-ide-kunci"; echo 1 >"$d/proyek.versi"
jaga() {
  ( cd ide && exec env HOME="$d" PORT=$port JRG_JRGC="$J" JRG_SOPAN=1 JRG_IDE_JAGA=1 "$J" src/main.jrg ) >>"$d/penjaga.txt" 2>&1 &
  g=$!
  i=0; while [ $i -lt 120 ] && kill -0 "$g" 2>/dev/null && [ "$(kode "$u/termux.sh")" != 200 ]; do i=$((i + 1)); sleep 0.25; done
}
pid() { curl -s -H "X-JRG-Kunci: $K" "$u/api/jejak" | sed -n 's/.*"pid":\([0-9]*\).*/\1/p'; }
jaga; p1=$(pid)
[ -n "$p1" ] || { echo "GAGAL: pelayan terkunci tidak menyala"; cat "$d"/penjaga.txt "$d"/*.log 2>/dev/null | tail -n 25; exit 1; }
bocor=""
for r in / /api/info /api/berkas /api/pohon /berkas/halo.jrg /api/jejak /api/termux /web/js/ide.js; do [ "$(kode "$u$r")" = 403 ] || bocor="$bocor $r"; done
for r in pty/buka mulai baca simpan unggah bungkus/kunci termux/kode termux/cabut keluar; do [ "$(kode -X POST "$u/api/$r" -d '{}')" = 403 ] || bocor="$bocor POST:$r"; done
cek "$([ -n "$p1" ] && [ -z "$bocor" ] && echo 1)" "tanpa kunci semua pintu menjawab 403${bocor:+; yang lolos:$bocor}"
salah=$(kode -H "Cookie: jrgkunci=$(printf 'b2%.0s' $(seq 1 32))" "$u/api/info"); benar=$(kode -H "Cookie: jrgkunci=$K" "$u/api/info")
asing=$(kode -H "Cookie: jrgkunci=$K" -H 'Origin: http://situs-lain.example' "$u/api/info")
cek "$([ "$salah$benar$asing" = 403200403 ] && echo 1)" "cookie salah ditolak, benar diterima, benar dari situs lain ditolak ($salah $benar $asing)"
kill "$g"; wait "$g" 2>/dev/null; jaga; sleep 1
cek "$([ -n "$p1" ] && [ "$(pid)" = "$p1" ] && echo 1)" "penjaga baru mengenali pelayan terkunci yang sama"
# Termux: skripnya sendiri, dengan HOME lain daripada IDE.
mkdir -p "$d/tx"; curl -s "$u/termux.sh" >"$d/tx/jrg-ide"
tx() { HOME="$d/tx" XDG_CONFIG_HOME= TMPDIR="$d/tx" sh "$d/tx/jrg-ide" "$@" 2>&1; }
minta_kode() { curl -s -X POST -H "Cookie: jrgkunci=$K" "$u/api/termux/kode" -d '{}' | sed -n 's/.*"kode":"\([0-9]*\)".*/\1/p'; }
awal=$(tx ls); c=$(minta_kode); tebak=$(tx pasangkan 12345); pasang=$(tx pasangkan "$c"); ulang=$(tx pasangkan "$c")
cek "$(case "$awal/$tebak/$pasang/$ulang" in *"belum dipasangkan"*/*"kodenya salah"*/"terpasang"*/*"kodenya salah"*) echo 1;; esac)" "jrg-ide: ditolak sebelum dipasangkan, kode salah dan kode bekas ditolak"
printf 'isi dari termux\n%s\n' "\"kutip\" \\ akhir" >"$d/tx/kirim.txt"
tx kirim "$d/tx/kirim.txt" "tx/a b.txt" >/dev/null; tx ambil "tx/a b.txt" "$d/tx/balik.txt" >/dev/null
cek "$(cmp -s "$d/tx/kirim.txt" "$d/tx/balik.txt" && tx ls tx/ | grep -q 'tx/a b.txt' && echo 1)" "jrg-ide: kirim, ls, dan ambil utuh sesudah dipasangkan"
T=$(cat "$d/tx/.config/jrg-ide/kunci-$port")
t1=$(kode -X POST -H "$T" "$u/api/pty/buka" -d '{}'); t2=$(kode -X POST -H "$T" "$u/api/bungkus/kunci" -d '{}'); t3=$(kode -X POST -H "$T" "$u/api/termux/kode" -d '{}')
m=$(ls -l "$d/tx/.config/jrg-ide/kunci-$port" "$d/jrg-ide-termux" | cut -c1-10 | sort -u)
cek "$([ "$t1$t2$t3" = 403403403 ] && [ "$m" = "-rw-------" ] && echo 1)" "kunci Termux tidak bisa membuka terminal, kunci tanda tangan, atau kode baru; berkasnya cuma terbaca pemiliknya ($m)"
c=$(minta_kode); for n in 1 2 3 4 5; do tx pasangkan 1 >/dev/null; done
habis=$(tx pasangkan "$c"); curl -s -X POST -H "Cookie: jrgkunci=$K" "$u/api/termux/cabut" -d '{}' >/dev/null; cabut=$(tx ls)
cek "$(case "$habis/$cabut" in *"kodenya salah"*/*"belum dipasangkan"*) echo 1;; esac)" "kode hangus sesudah lima tebakan salah; izin yang dicabut berhenti berlaku"
K2=$(printf 'c3%.0s' $(seq 1 32)); printf %s "$K2" >"$d/jrg-ide-kunci"
r1=$(kode -H "Cookie: jrgkunci=$K2" "$u/api/info"); r2=$(kode -H "Cookie: jrgkunci=$K" "$u/api/info"); K=$K2
cek "$([ "$r1$r2" = 200403 ] && echo 1)" "kunci yang diganti aplikasi diikuti pelayan yang masih hidup"
curl -s -X POST -H "Cookie: jrgkunci=$K" "$u/api/keluar" -d '{}' >/dev/null
i=0; while [ $i -lt 40 ] && kill -0 "$g" 2>/dev/null; do i=$((i + 1)); sleep 0.25; done
cek "$(! kill -0 "$p1" 2>/dev/null && ! kill -0 "$g" 2>/dev/null && echo 1)" "keluar: pelayan dan penjaga berhenti"
[ $gagal = 0 ] || tail -n 5 "$d/penjaga.txt" "$d/jrg-ide-pelayan.log"
exit $gagal
