#!/bin/sh
# Ikon berkas JRG di pengelola berkas: `.jrg` (Linux, macOS) dan `jrgm.toml` (Linux).
# Pakai: sh pasang.sh [--copot] [folder pustaka JRG, bawaannya ~/.local/lib/jrg]
set -eu
asal=$(cd "$(dirname "$0")" && pwd)
copot=""
if [ "${1:-}" = --copot ]; then copot=1; shift; fi
pustaka=${1:-$HOME/.local/lib/jrg}

if [ "$(uname -s)" = Darwin ]; then
  # macOS membaca ikon dari paket aplikasi yang terdaftar. Paket ini cuma memperkenalkan akhirannya.
  daftar=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
  app="$pustaka/JRG.app"
  if [ -n "$copot" ]; then
    [ -d "$app" ] || { echo "ikon berkas JRG memang belum terpasang"; exit 0; }
    "$daftar" -u "$app" || true
    rm -rf "$app"
    echo "ikon berkas .jrg dicabut"; exit 0
  fi
  mkdir -p "$app"
  cp -R "$asal/JRG.app/" "$app/"
  chmod +x "$app/Contents/MacOS/jrg"
  "$daftar" -f "$app"
  echo "ikon berkas .jrg terpasang"
  exit 0
fi

data=${XDG_DATA_HOME:-$HOME/.local/share}
[ "$(id -u)" != 0 ] || data=/usr/local/share
if ! command -v update-mime-database >/dev/null 2>&1; then
  echo "ikon berkas dilewati: \`update-mime-database\` tidak ada (paket shared-mime-info)"
  exit 0
fi
ikon="$data/icons/hicolor/scalable/mimetypes"
if [ -n "$copot" ]; then
  rm -f "$data/mime/packages/jrg.xml" "$ikon/text-x-jrg.svg" "$ikon/text-x-jrgm-toml.svg"
else
  mkdir -p "$data/mime/packages" "$ikon"
  cp "$asal/jrg.xml" "$data/mime/packages/jrg.xml"
  cp "$asal/jrg.svg" "$ikon/text-x-jrg.svg"
  cp "$asal/jrgm-toml.svg" "$ikon/text-x-jrgm-toml.svg"
fi
[ ! -d "$data/mime/packages" ] || update-mime-database "$data/mime"
# Tembolok ikon yang basi menyembunyikan ikon baru; tanpa tembolok, foldernya dibaca langsung.
if [ -f "$data/icons/hicolor/icon-theme.cache" ] && command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f "$data/icons/hicolor" || true
fi
if [ -n "$copot" ]; then echo "ikon berkas .jrg dan jrgm.toml dicabut"
else echo "ikon berkas .jrg dan jrgm.toml terpasang"; fi
