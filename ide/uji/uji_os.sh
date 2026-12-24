#!/bin/sh
# Uji Linux banyak OS (ide/README.md, "Linux"): pasang Debian lewat jalur unduhan halaman, OS bawaan, OS per sesi, tanpa
# zombie, hapus per OS; mode Android (pustaka APK palsu ke proot Termux). Butuh proot + loader Termux, cc, node, dan
# ~/.cache/jrgm/ide-linux/debian-trixie-slim-<arch>.tar.gz. Dari akar repo.
set -u
cd "$(dirname "$0")/../.."
J=${JRG_UJI_JRGC:-$PWD/target/release/jrgc}
P=${PREFIX:-/usr}
cc=$(command -v cc || command -v clang || command -v gcc || true)
arch=$(uname -m); case "$arch" in aarch64|arm64) arch=arm64;; x86_64|amd64) arch=amd64;; esac
arsip="$HOME/.cache/jrgm/ide-linux/debian-trixie-slim-$arch.tar.gz"
if [ -z "$cc" ] || ! command -v node >/dev/null || [ ! -x "$P/bin/proot" ] || [ ! -f "$P/libexec/proot/loader" ] || [ ! -f "$arsip" ]; then
  echo "dilewati: Linux banyak OS (butuh proot Termux, cc, node, dan $arsip)"; exit 0
fi
d=$(mktemp -d); port=$((49000 + $$ % 900)); u="http://127.0.0.1:$port"; p=""
trap 'curl -s -X POST "$u/api/keluar" -d "{}" >/dev/null 2>&1; sleep 0.5; kill $p 2>/dev/null; chmod -R u+rwx "$d" 2>/dev/null; rm -rf "$d"' EXIT
gagal=0
cek() { if [ "$1" = 1 ]; then echo "ok: $2"; else echo "GAGAL: $2"; gagal=1; fi; }
"$cc" -O2 -o "$d/jl" ide/linux/jrglinux.c -ldl 2>"$d/cc.txt" || { echo "GAGAL: jrglinux.c tidak terkompilasi"; cat "$d/cc.txt"; exit 1; }
mkdir -p "$d/pustaka" "$d/h"
ln -s "$P/bin/proot" "$d/pustaka/libproot.so"; ln -s "$P/libexec/proot/loader" "$d/pustaka/libproot-loader.so"; ln -s "$d/jl" "$d/pustaka/libjrglinux_exe.so"
( cd ide && exec env HOME="$d/h" PORT=$port JRG_JRGC="$J" JRG_SOPAN=1 JRG_PUSTAKA="$d/pustaka" "$J" src/main.jrg ) >"$d/pelayan.txt" 2>&1 &
p=$!
i=0; while [ $i -lt 80 ] && ! curl -s -o /dev/null "$u/api/linux"; do i=$((i + 1)); sleep 0.25; done
h=$(node - "$u" "$arsip" "$d" <<'EOF'
const [u, arsip, d] = process.argv.slice(2);
const fs = require('fs');
const post = (j, b) => fetch(u + j, { method: 'POST', body: JSON.stringify(b) }).then(async (r) => ({ ok: r.ok, d: await r.json() }));
const tunggu = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  const h = {};
  h.tolak = (await post('/api/linux/pasang', { os: 'debian' })).d.galat;
  const a = await fetch(u + '/api/linux/arsip?os=debian').then((r) => r.json());
  const b = fs.readFileSync(arsip);
  for (let i = 0; i < b.length; i += 2097152) await post('/api/linux/unggah', { os: 'debian', isi: b.subarray(i, i + 2097152).toString('base64'), awal: i === 0 });
  await post('/api/linux/unggah_selesai', { os: 'debian' });
  await post('/api/linux/pasang', { os: 'debian' });
  let l = {};
  for (let i = 0; i < 300; i++) { l = await fetch(u + '/api/linux').then((r) => r.json()); if (l.tahap === 'siap' || l.tahap === 'gagal') break; await tunggu(1000); }
  h.pasang = [a.nama, l.tahap, l.bawaan, l.os.filter((o) => o.terpasang).map((o) => o.id).join(',')].join('|');
  // Paket dasar (pkg setup di sesi pertama) dilewati: butuh internet dan menelan ketikan uji.
  fs.mkdirSync(d + '/h/jrg-linux/debian/rootfs/var/lib/jrg-ide', { recursive: true });
  fs.writeFileSync(d + '/h/jrg-linux/debian/rootfs/var/lib/jrg-ide/setup-done', '');
  const s = (await post('/api/pty/buka', { kolom: 90, baris: 24, linux: true, os: 'debian' })).d;
  let t = '';
  for (let i = 0; i < 40 && !/Selamat datang/.test(t); i++) { await tunggu(250); t = ((await post('/api/pty/baca', { sesi: [[s.id, 0]], ms: 200 })).d[s.id] || {}).data || ''; }
  h.sesi = ((t.match(/Selamat datang di \u001b\[1m([^\u001b]*)/) || [])[1] || '?') + '|' + (await fetch(u + '/api/pty').then((r) => r.json())).sesi.map((x) => x.judul).join(',');
  await post('/api/pty/tulis', { id: s.id, teks: 'pwd; cd ..; pwd; echo AKHIR-$((2*21))\r' });
  for (let i = 0; i < 30 && !/AKHIR-42/.test(t); i++) { await tunggu(250); t = ((await post('/api/pty/baca', { sesi: [[s.id, 0]], ms: 200 })).d[s.id] || {}).data || ''; }
  h.pwd = t.slice(t.lastIndexOf('pwd; cd')).replace(/\u001b\[[0-9;?]*[A-Za-z]|\u001b\][^\u0007]*\u0007/g, '').split('\r\n').slice(1, 3).map((x) => x.replace(/[\u0000-\u001f]/g, '')).join(',');
  await post('/api/pty/tutup', { id: s.id });
  console.log(JSON.stringify(h));
})().catch((e) => console.log(JSON.stringify({ galat: String(e) })));
EOF
)
case "$h" in *'"tolak":"unduh-halaman"'*) cek 1 "Debian tanpa arsip meminta unduhan halaman";; *) cek 0 "Debian tanpa arsip meminta unduhan halaman: $h";; esac
case "$h" in *'"pasang":"debian-trixie-slim-'"$arch"'.tar.gz|siap|debian|debian"'*) cek 1 "Debian dipasang dari unggahan halaman dan jadi OS bawaan";; *) cek 0 "Debian terpasang: $h";; esac
case "$h" in *'"sesi":"Debian 13 (trixie)|debian"'*) cek 1 "sesi terminal Debian, berjudul debian";; *) cek 0 "sesi terminal Debian: $h";; esac
case "$h" in *'"pwd":"/root/berkas,/root"'*) cek 1 "sesi Linux mulai di /root/berkas, cd .. ke /root";; *) cek 0 "folder awal sesi Linux: $h";; esac
cek "$([ -x "$d/h/jrg-linux/bin/masuk" ] && [ -x "$d/h/jrg-linux/bin/masuk-debian" ] && echo 1)" "skrip masuk (bawaan) dan masuk-debian ditulis begitu terpasang"
sleep 1
z=$(ps -o stat= --ppid "$p" 2>/dev/null | grep -c Z)
cek "$([ "$z" = 0 ] && echo 1)" "sesi yang ditutup tidak meninggalkan zombie ($z)"
curl -s -X POST "$u/api/linux/hapus" -d '{"os":"debian"}' >/dev/null
cek "$([ ! -e "$d/h/jrg-linux/debian" ] && [ ! -e "$d/h/jrg-linux/bin/masuk-debian" ] && echo 1)" "Debian dihapus beserta skripnya"
exit $gagal
