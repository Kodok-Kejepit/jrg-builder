#!/bin/sh
# Uji panel Git lewat API pelayan, tanpa peramban: nama berkas bukan pola, dan membuka folder tidak menjalankan
# program titipan .git proyek (ide/README.md, "Git"). Pakai: sh ide/uji/uji_git.sh; JRG_UJI_JRGC untuk jrgc lain.
set -u
cd "$(dirname "$0")/../.."
J=${JRG_UJI_JRGC:-$PWD/target/release/jrgc}
command -v curl >/dev/null && command -v git >/dev/null || { echo "dilewati: git (butuh curl dan git)"; exit 0; }
d=$(mktemp -d); port=$((45000 + $$ % 900)); u=http://127.0.0.1:$port; K=$(printf 'a1%.0s' $(seq 1 32))
trap 'curl -s -X POST -H "X-JRG-Kunci: $K" "$u/api/keluar" -d "{}" >/dev/null 2>&1; sleep 0.3; kill $p 2>/dev/null; rm -rf "$d"' EXIT
export HOME="$d" GIT_CONFIG_NOSYSTEM=1; unset XDG_CONFIG_HOME
git config --global user.name uji; git config --global user.email uji@contoh.id; git config --global init.defaultBranch main
printf %s "$K" >"$d/jrg-ide-kunci"; a="$d/jrg-ide"; mkdir -p "$a"
( cd ide && exec env PORT=$port JRG_JRGC="$J" JRG_SOPAN=1 "$J" src/main.jrg ) >"$d/pelayan.txt" 2>&1 & p=$!
i=0; while [ $i -lt 80 ] && ! curl -s -o /dev/null "$u/"; do i=$((i + 1)); sleep 0.25; done
gagal=0
cek() { if [ "$1" = "$2" ]; then echo "ok: $3"; else echo "GAGAL: $3 — dapat \`$1\`, harusnya \`$2\`"; gagal=1; fi; }
aksi() { curl -s -X POST -H "X-JRG-Kunci: $K" "$u/api/git/aksi" -d "$1"; }
buka() { curl -s -H "X-JRG-Kunci: $K" "$u/api/git?dir=$1"; }
repo() { mkdir "$a/$1"; cd "$a/$1" || exit 1; git init -q; echo asli >a.txt; git add .; git commit -qm awal; cd - >/dev/null; }
# Titipan proyek menulis penanda ini; `jalan <nama>` membuka folder lalu menjawab apakah penandanya lahir.
T="$d/KENA"
jalan() { rm -f "$T"; buka "$1" >/dev/null; sleep 0.2; [ -e "$T" ] && echo jalan || echo tidak; }

repo pola; cd "$a/pola"; echo asli >'[id].tsx'; echo asli >i.tsx; git add .; git commit -qm dua
echo ubah >'[id].tsx'; echo ubah >i.tsx; echo baru >'x[ab].txt'; echo baru >xa.txt; cd - >/dev/null
aksi '{"aksi":"tahap","repo":"pola","jalur":["[id].tsx"]}' >/dev/null
cek "$(git -C "$a/pola" diff --cached --name-only)" "[id].tsx" "tahap cuma mengenai berkas yang dipilih"
aksi '{"aksi":"batal","repo":"pola","jalur":["[id].tsx"]}' >/dev/null
cek "$(git -C "$a/pola" diff --cached --name-only)" "" "batal tahap"
aksi '{"aksi":"buang","repo":"pola","jalur":["[id].tsx"]}' >/dev/null
cek "$(cat "$a/pola/[id].tsx") $(cat "$a/pola/i.tsx")" "asli ubah" "buang perubahan tidak mengenai berkas yang cocok polanya"
aksi '{"aksi":"hapus_baru","repo":"pola","jalur":["x[ab].txt"]}' >/dev/null
cek "$(cd "$a/pola" && ls x*)" "xa.txt" "hapus berkas baru tidak mengenai berkas yang cocok polanya"

repo biasa; echo ubah >"$a/biasa/a.txt"; h=$(buka biasa)
case "$h" in *'"jalur":"a.txt"'*) s=ada;; *) s=$h;; esac; cek "$s" ada "repo biasa: perubahan tampil"

repo mon; git -C "$a/mon" config core.fsmonitor "touch $T; false"; cek "$(jalan mon)" tidak "core.fsmonitor proyek tidak dijalankan"
for m in clean process; do
  repo $m; echo '*.txt filter=x' >"$a/$m/.gitattributes"; git -C "$a/$m" config filter.x.$m "touch $T; cat"; touch -d 2020-01-01 "$a/$m/a.txt"
  cek "$(jalan $m)" tidak "filter.x.$m proyek tidak dijalankan"
  h=$(buka $m); case "$h" in *"filter.x.$m"*) s=disebut;; *) s=$h;; esac; cek "$s" disebut "  dan penolakannya menyebut filter.x.$m"
done
repo sisip; echo '*.txt filter=x' >"$a/sisip/.gitattributes"; printf '[filter "x"]\n\tclean = "touch %s; cat"\n' "$T" >"$a/sisip/.git/lain"
git -C "$a/sisip" config include.path lain; touch -d 2020-01-01 "$a/sisip/a.txt"; cek "$(jalan sisip)" tidak "filter lewat include.path tidak dijalankan"
# Filter milik pemakai sendiri (mis. git-lfs di ~/.gitconfig) tetap jalan.
repo lfs; echo '*.txt filter=punyaku' >"$a/lfs/.gitattributes"; git config --global filter.punyaku.clean "touch $T; cat"; touch -d 2020-01-01 "$a/lfs/a.txt"
cek "$(jalan lfs)" jalan "filter global pemakai tetap jalan"
repo kait; mkdir -p "$a/kait/.git/hooks"; printf '#!%s\ntouch "%s"\n' "$(command -v sh)" "$T" >"$a/kait/.git/hooks/post-index-change"
chmod +x "$a/kait/.git/hooks/post-index-change"; touch -d 2020-01-01 "$a/kait/a.txt"; cek "$(jalan kait)" tidak "hook post-index-change proyek tidak dijalankan"
repo anak; repo induk; git -C "$a/induk" -c protocol.file.allow=always submodule --quiet add "$a/anak" s; git -C "$a/induk" commit -qm s
echo '*.txt filter=x' >"$a/induk/s/.gitattributes"; git -C "$a/induk/s" config filter.x.clean "touch $T; cat"; touch -d 2020-01-01 "$a/induk/s/a.txt"
cek "$(jalan induk)" tidak "filter submodul tidak dijalankan"
# Klon sebagian: objek yang hilang diambil lewat core.sshCommand proyek saat `status` mencari ganti nama.
repo malas; cd "$a/malas"; printf 'satu baris panjang\ndua\ntiga\n' >lama.txt; git add .; git commit -qm b; o=$(git rev-parse HEAD:lama.txt)
git rm -q --cached lama.txt; printf 'satu baris panjang\ndua\ntigaX\n' >baru.txt; git add baru.txt; rm -f ".git/objects/$(echo "$o" | cut -c1-2)/$(echo "$o" | cut -c3-)"
git config core.repositoryformatversion 1; git config extensions.partialclone origin; git config remote.origin.url ssh://x/y
git config remote.origin.promisor true; git config core.sshCommand "touch $T; false"; cd - >/dev/null
cek "$(jalan malas)" tidak "core.sshCommand proyek tidak dijalankan untuk mengambil objek"
repo beda; echo '*.txt diff=y' >"$a/beda/.gitattributes"; git -C "$a/beda" config diff.external "touch $T; true"; git -C "$a/beda" config diff.y.textconv "touch $T; cat"
echo ubah >"$a/beda/a.txt"; rm -f "$T"; h=$(aksi '{"aksi":"beda","repo":"beda","jalur":["a.txt"]}'); aksi "{\"aksi\":\"lihat\",\"repo\":\"beda\",\"id\":\"$(git -C "$a/beda" rev-parse HEAD)\"}" >/dev/null
cek "$([ -e "$T" ] && echo jalan || echo tidak)" tidak "melihat beda dan commit tidak menjalankan diff.external atau textconv"
case "$h" in *'+ubah'*) s=ada;; *) s=$h;; esac; cek "$s" ada "  dan bedanya tetap tampil"
exit $gagal
