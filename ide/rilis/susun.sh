#!/bin/sh
# Kumpulkan paket JRG IDE++ yang SUDAH jadi ke satu folder rilis dengan SHA256SUMS. Tidak mengunggah apa pun.
# Pakai: sh ide/rilis/susun.sh <folder tujuan baru> <berkas paket>...
set -eu
IDE=$(cd "$(dirname "$0")/.." && pwd)
[ $# -ge 2 ] || { echo "pakai: susun.sh <folder tujuan baru> <berkas paket>..." >&2; exit 2; }
ke=$1; shift
[ ! -e "$ke" ] || { echo "$ke sudah ada; pilih folder baru" >&2; exit 1; }
versi=$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$IDE/jrgm.toml" | head -1)
mkdir -p "$ke/unggahan" "$ke/repo/proot"
for f in "$@"; do
  n=$(basename "$f")
  [ "$n" != jrg-ide-terminal.apk ] || n="jrg-ide-plus-$versi-android-arm64.apk"
  case $n in jrg-ide-plus-"$versi"-*) ;; *) echo "$n bukan paket versi $versi" >&2; exit 1;; esac
  [ ! -e "$ke/unggahan/$n" ] || { echo "$n dua kali" >&2; exit 1; }
  cp "$f" "$ke/unggahan/$n"
done
cp "$IDE/rilis/README.md" "$IDE/../LICENSE" "$ke/repo/"
cp -r "$IDE/linux/proot/SUMBER.md" "$IDE/linux/proot/bangun-proot.sh" "$IDE/linux/proot/patches" "$ke/repo/proot/"
if command -v sha256sum >/dev/null; then J="sha256sum"; else J="shasum -a 256"; fi
(cd "$ke/unggahan" && $J jrg-ide-plus-* > SHA256SUMS && $J -c SHA256SUMS)
