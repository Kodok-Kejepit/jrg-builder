#!/bin/sh
# Uji sisipan APK IDE++ tanpa membangun APK: Kunci.java dan Latar.java dikompilasi seperti bangun_apk.sh, lalu manifes
# sebuah APK jrgm (JRG_UJI_APK, atau ide/target/jrg-ide.apk) ditambal dan dibaca ulang dengan aapt2.
set -u
cd "$(dirname "$0")/.."
A=${JRG_UJI_APK:-target/jrg-ide.apk}
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
aapt=$(ls -d "$SDK"/build-tools/*/aapt2 2>/dev/null | sort -V | tail -1)
if [ ! -f "$A" ] || [ -z "$aapt" ] || ! command -v javac >/dev/null; then echo "dilewati: sisipan APK (JRG_UJI_APK, aapt2, javac)"; exit 0; fi
KERJA=$(mktemp -d); readonly KERJA; trap 'rm -rf "$KERJA"' EXIT; gagal=0
cek() { if [ "$1" = 1 ]; then echo "ok: $2"; else echo "GAGAL: $2"; gagal=1; fi; }
IDE=$PWD
eval "$(sed -n '/^dex_sisipan() {/,/^}/p' bangun_apk.sh)"
# Kunci.java sendirian, seperti APK yang layanan latarnya dari jrgm: pintu Tempel yang dipanggil halaman harus ada di dalamnya.
dex_sisipan "$KERJA" varian/kunci/Kunci.java 2>"$KERJA/dex.txt" || cat "$KERJA/dex.txt"
cek "$(grep -q 'JRGKlip.minta()' web/js/terminal.js && grep -a -q 'JRGKlip' "$KERJA/dex/classes.dex" && grep -a -q 'getPrimaryClip' "$KERJA/dex/classes.dex" && echo 1)" "pintu papan klip JRGKlip ikut di setiap APK IDE++"
dex_sisipan "$KERJA" varian/kunci/Kunci.java varian/latar/Latar.java 2>"$KERJA/dex.txt" || cat "$KERJA/dex.txt"
tambal() { python3 varian/tambal_manifes.py "$A" "$KERJA/u.apk" 28 "$@" "classes2.dex=$KERJA/dex/classes.dex" && "$aapt" dump xmltree --file AndroidManifest.xml "$KERJA/u.apk" >"$KERJA/m.txt"; }
ada() { grep -c "name(0x01010003)=\"$1\"" "$KERJA/m.txt"; }
tambal --kunci
cek "$([ "$(ada jrg.ide.kunci.Kunci)" = 1 ] && [ "$(ada 'jrg.ide.latar.Latar$Layanan')" = 0 ] && grep -q '\.kunci"' "$KERJA/m.txt" && echo 1)" "manifes: pemasang kunci pelayan terdaftar sendirian"
tambal --kunci --latar
cek "$([ "$(ada jrg.ide.kunci.Kunci)" = 1 ] && [ "$(ada 'jrg.ide.latar.Latar$Layanan')" = 1 ] && [ "$(ada 'jrg.ide.latar.Latar$Penyedia')" = 1 ] && [ "$(ada android.permission.WAKE_LOCK)" = 1 ] && echo 1)" "manifes: kunci dan layanan latar bersama, izinnya sekali"
cek "$(grep -a -q 'Ljrg/ide/kunci/Kunci;' "$KERJA/dex/classes.dex" && python3 -c 'import sys,zipfile; z=zipfile.ZipFile(sys.argv[1]); sys.exit(z.testzip() is not None or z.namelist().count("classes2.dex")!=1)' "$KERJA/u.apk" && echo 1)" "classes2.dex berisi kelas kunci dan arsipnya utuh"
exit $gagal
