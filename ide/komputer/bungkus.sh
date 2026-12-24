#!/bin/sh
# Paket JRG IDE++ untuk komputer dari biner yang SUDAH dibangun: tar.gz (Linux), .app di dalam tar.gz (macOS), zip (Windows).
# Pakai: sh ide/komputer/bungkus.sh [folder berisi jrgc dan jrgm]; bawaannya target/release. Hasil: ide/target/komputer/.
set -eu
IDE=$(cd "$(dirname "$0")/.." && pwd)
BIN=${1:-$(dirname "$IDE")/target/release}
versi=$(sed -n 's/^version *= *"\(.*\)".*/\1/p' "$IDE/jrgm.toml" | head -1)
exe=""; arch=$(uname -m); [ "$arch" = arm64 ] && arch=aarch64
case "$(uname -s)" in
  Linux) os=linux; [ "$(uname -o 2>/dev/null)" = Android ] && os=termux ;;
  Darwin) os=macos ;;
  MINGW*|MSYS*|CYGWIN*) os=windows; exe=.exe ;;
  *) os=$(uname -s | tr 'A-Z' 'a-z') ;;
esac
for b in jrgc jrgm; do [ -f "$BIN/$b$exe" ] || { echo "$BIN/$b$exe tidak ada; bangun dulu: cargo build --release" >&2; exit 1; }; done
nama="jrg-ide-plus-$versi-$os-$arch"; keluar="$IDE/target/komputer"
rm -rf "${keluar:?}/${nama:?}"; rm -f "${keluar:?}/${nama:?}.tar.gz" "${keluar:?}/${nama:?}.zip"; mkdir -p "$keluar/$nama"
isi="$keluar/$nama"
if [ $os = macos ]; then
  app="$keluar/$nama/JRG IDE++.app/Contents"; mkdir -p "$app/MacOS" "$app/Resources"
  isi="$app/Resources"
  cat > "$app/Info.plist" <<X
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>JRG IDE++</string>
<key>CFBundleIdentifier</key><string>id.jrg.ide.komputer</string>
<key>CFBundleExecutable</key><string>jrg-ide</string>
<key>CFBundleIconFile</key><string>ikon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$versi</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
</dict></plist>
X
  printf '#!/bin/sh\nexec "$(dirname "$0")/../Resources/jrg-ide"\n' > "$app/MacOS/jrg-ide"; chmod 755 "$app/MacOS/jrg-ide"
  t="$keluar/$nama.iconset"; mkdir -p "$t"
  for n in 16 32 128 256 512; do
    sips -z $n $n "$IDE/varian/ikon/ikon.png" --out "$t/icon_${n}x$n.png" >/dev/null
    sips -z $((n * 2)) $((n * 2)) "$IDE/varian/ikon/ikon.png" --out "$t/icon_${n}x$n@2x.png" >/dev/null
  done
  iconutil -c icns "$t" -o "$app/Resources/ikon.icns"
fi
mkdir -p "$isi/bin" "$isi/ide"
for b in jrgc jrgm; do cp "$BIN/$b$exe" "$isi/bin/"; chmod 755 "$isi/bin/$b$exe"; done
for d in src web contoh linux; do cp -R "$IDE/$d" "$isi/ide/"; done
cp "$IDE/jrgm.toml" "$isi/ide/"; printf terminal > "$isi/ide/varian.txt"
cp "$IDE/varian/ikon/ikon.png" "$isi/ikon.png"
cp "$(dirname "$IDE")/LICENSE" "$isi/" 2>/dev/null || true
if [ $os = windows ]; then
  cp "$IDE/komputer/jrg-ide.cmd" "$isi/JRG IDE++.cmd"
  # Terminal penuh: jembatan ConPTY, dikompilasi kompilator .NET bawaan Windows.
  powershell -NoProfile -Command "\$ErrorActionPreference = 'Stop'; Add-Type -Path '$(cygpath -w "$IDE/komputer/jrg-pty.cs")' -OutputType ConsoleApplication -OutputAssembly '$(cygpath -w "$isi/bin")\\jrg-pty.exe'" >&2
else cp "$IDE/komputer/jrg-ide" "$isi/jrg-ide"; chmod 755 "$isi/jrg-ide"; fi
cd "$keluar"
if [ $os = windows ]; then powershell -NoProfile -Command "Compress-Archive -Path '$nama' -DestinationPath '$nama.zip'"; hasil="$nama.zip"
else tar czf "$nama.tar.gz" "$nama"; hasil="$nama.tar.gz"; fi
echo "$keluar/$hasil"
