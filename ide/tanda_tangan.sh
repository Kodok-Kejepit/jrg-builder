#!/bin/sh
# Tanda tangan APK: satu kunci debug di semua mesin (saling timpa), dan kunci rilis JRG IDE++.
set -eu
KS="$HOME/.android/debug.keystore"
sidik() { keytool -list -v -keystore "$1" -storepass android 2>/dev/null | grep -m1 'SHA256:' | sed 's/^[[:space:]]*//'; }
# Yang di PREFIX dulu: `apksigner` milik SDK berbaris `#!/bin/bash`, yang tidak ada di Termux.
alat() {
  [ -x "${PREFIX:-/usr}/bin/$1" ] && { echo "${PREFIX:-/usr}/bin/$1"; return; }
  command -v "$1" 2>/dev/null && return
  for d in "${ANDROID_HOME:-}" "${ANDROID_SDK_ROOT:-}" "$HOME/Android/Sdk" /usr/lib/android-sdk; do
    [ -n "$d" ] && [ -d "$d/build-tools" ] || continue
    b=$(ls -d "$d"/build-tools/* 2>/dev/null | sort -V | tail -1)
    [ -x "$b/$1" ] && { echo "$b/$1"; return; }
  done
}
# Kunci rilis dan sandinya di luar repo. Hilang salah satunya = aplikasi yang terpasang tidak bisa diperbarui lagi.
R="${JRG_KUNCI_IDE:-$HOME/.jrg-kunci}"; RK="$R/ide-plus.p12"; RS="$R/ide-plus.sandi"
sidik_rilis() { keytool -exportcert -keystore "$RK" -storepass:file "$RS" -alias jrg-ide-plus 2>/dev/null | sha256sum | cut -d' ' -f1; }
case "${1:-}" in
  pasang)
    [ -f "${2:-}" ] || { echo "berkas kunci tidak ada: ${2:-}" >&2; exit 1; }
    mkdir -p "$HOME/.android"
    if [ -f "$KS" ] && ! cmp -s "$2" "$KS"; then mv "$KS" "$KS.lama"; echo "kunci lama disimpan: $KS.lama"; fi
    cp "$2" "$KS"
    echo "terpasang: $KS"
    sidik "$KS" ;;
  ulang)
    shift
    [ -f "$KS" ] || { echo "belum ada $KS; jalankan dulu: sh $0 pasang <debug.keystore>" >&2; exit 1; }
    AS=$(alat apksigner); [ -n "$AS" ] || { echo "apksigner tidak ada (Termux: pkg install apksigner)" >&2; exit 1; }
    ZA=$(alat zipalign || true)
    for apk in "$@"; do
      t="${apk%.apk}.tmp.apk"
      if [ -n "$ZA" ]; then "$ZA" -f -P 16 4 "$apk" "$t"; else cp "$apk" "$t"; fi
      "$AS" sign --ks "$KS" --ks-pass pass:android --key-pass pass:android --ks-key-alias androiddebugkey \
          --out "$apk" "$t"
      rm -f "$t" "$apk.idsig"
      "$AS" verify "$apk" && echo "ditandatangani ulang: $apk"
    done ;;
  kunci)
    if [ -e "$RK" ] || [ -e "$RS" ]; then echo "kunci rilis sudah ada di $R, tidak ditimpa" >&2; exit 1; fi
    umask 077; mkdir -p "$R"; chmod 700 "$R"
    openssl rand -hex 24 > "$RS"
    keytool -genkeypair -keystore "$RK" -storetype PKCS12 -storepass:file "$RS" -alias jrg-ide-plus -keyalg RSA -keysize 4096 \
        -validity 18250 -dname 'CN=JRG IDE\+\+, O=Olsyren' 2>/dev/null || { rm -f "$RK" "$RS"; echo "keytool gagal membuat kunci" >&2; exit 1; }
    chmod 600 "$RK" "$RS"
    echo "kunci rilis: $RK"; echo "sandinya   : $RS"; echo "SHA-256    : $(sidik_rilis)"
    echo "simpan salinan keduanya di luar HP ini" ;;
  rilis)
    [ -f "${2:-}" ] && [ -n "${3:-}" ] || { echo "pakai: sh $0 rilis <apk> <hasil.apk>" >&2; exit 1; }
    [ -f "$RK" ] && [ -f "$RS" ] || { echo "belum ada kunci rilis di $R; jalankan dulu: sh $0 kunci" >&2; exit 1; }
    AS=$(alat apksigner); ZA=$(alat zipalign)
    [ -n "$AS" ] && [ -n "$ZA" ] || { echo "apksigner dan zipalign dibutuhkan (Termux: pkg install apksigner aapt)" >&2; exit 1; }
    t="$3.tmp"; trap 'rm -f "$t" "$3.idsig"' EXIT
    "$ZA" -f -P 16 4 "$2" "$t"
    "$AS" sign --ks "$RK" --ks-type PKCS12 --ks-pass "file:$RS" --ks-key-alias jrg-ide-plus --out "$3" "$t"
    "$AS" verify --print-certs "$3" 2>/dev/null | grep -qi "$(sidik_rilis)" || { rm -f "$3"; echo "tanda tangannya bukan kunci rilis; hasilnya dibuang" >&2; exit 1; }
    echo "ditandatangani kunci rilis: $3" ;;
  *) cat <<'E'
pakai: sh ide/tanda_tangan.sh <perintah>
  pasang <debug.keystore>   jadi ~/.android/debug.keystore (yang lama disimpan .lama)
  ulang <apk>...            tanda tangani ulang APK jadi dengan kunci debug itu
  kunci                     buat kunci rilis JRG IDE++ sekali (tidak pernah menimpa)
  rilis <apk> <hasil.apk>   tanda tangani APK dengan kunci rilis itu
E
    exit 1 ;;
esac
