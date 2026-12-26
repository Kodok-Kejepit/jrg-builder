#!/bin/sh
# Uji asap atas biner JADI: versi, konformans di tiga mesin, siklus `jrgm`, `--emit-llvm` lewat
# pustaka jadi. Untuk runner tanpa suite penuh (suite memakai PTY, `unshare`, Xvfb).
# Pakai: sh rilis/uji_asap.sh <direktori-biner> <versi>
set -eu
dir=$(cd "$1" && pwd); versi=$2
akar=$(cd "$(dirname "$0")/.." && pwd)
ext=""; [ -f "$dir/jrgc.exe" ] && ext=".exe"
jrgc="$dir/jrgc$ext"; jrgm="$dir/jrgm$ext"
export JRG_SOPAN=1
gagal=0
cek() { if "$@" >/dev/null 2>&1; then echo "  ok: $*"; else echo "  GAGAL: $*" >&2; gagal=$((gagal + 1)); fi; }

echo "== versi =="
v=$("$jrgc" --version | tr -d '\r')
case "$v" in *"$versi"*) echo "  ok: $v" ;; *) echo "  GAGAL: jrgc --version '$v' bukan $versi" >&2; gagal=$((gagal + 1)) ;; esac
v=$("$jrgm" --version | tr -d '\r')
case "$v" in *"$versi"*) echo "  ok: $v" ;; *) echo "  GAGAL: jrgm --version '$v' bukan $versi" >&2; gagal=$((gagal + 1)) ;; esac

echo "== yang dibutuhkan biner dari sistem pemakai =="
# Batas glibc yang dijanjikan (Ubuntu 22.04, Debian 12). Simbol lemah boleh tidak ada, jadi tidak dihitung.
# `JRG_GLIBC_BATAS` cuma untuk biner yang tidak dibagikan (`uji.yml`, dibangun di Ubuntu terbaru).
GLIBC_BATAS=${JRG_GLIBC_BATAS:-2.35}
for b in "$jrgc" "$jrgm" "$dir/libjrgjembatan.so"; do
  [ -f "$b" ] || continue
  if [ -n "$ext" ]; then
    if grep -aqiE 'vcruntime140|msvcp140' "$b"; then
      echo "  GAGAL: $(basename "$b") butuh paket Visual C++ di komputer pemakai" >&2; gagal=$((gagal + 1))
    else echo "  ok: $(basename "$b") tanpa paket Visual C++"; fi
  elif [ "$(uname -s)" = Linux ]; then
    butuh=$(objdump -T "$b" | grep -v ' w ' | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -1)
    if [ -n "$butuh" ] && [ "$(printf '%s\n%s\n' "$butuh" "$GLIBC_BATAS" | sort -V | tail -1)" = "$GLIBC_BATAS" ]; then
      echo "  ok: $(basename "$b") butuh glibc $butuh"
    else echo "  GAGAL: $(basename "$b") butuh glibc '$butuh', batasnya $GLIBC_BATAS" >&2; gagal=$((gagal + 1)); fi
  fi
done

if [ -f "$dir/libjrgjembatan.dylib" ]; then
  id=$(otool -D "$dir/libjrgjembatan.dylib" | tail -1)
  if [ "$id" = "@rpath/libjrgjembatan.dylib" ]; then echo "  ok: libjrgjembatan.dylib dicari lewat rpath"
  else echo "  GAGAL: libjrgjembatan.dylib menunjuk jalur mesin pembangun: $id" >&2; gagal=$((gagal + 1)); fi
fi

echo "== konformans (interpreter dan --vm) =="
for f in "$akar"/tests/conformance/*.jrg; do
  cek "$jrgc" "$f"
  cek "$jrgc" "$f" --vm
done

echo "== konformans --jit sama dengan --vm (biasa dan stres) =="
for f in "$akar"/tests/conformance/*.jrg; do
  a=$("$jrgc" "$f" --vm 2>&1 || true); b=$("$jrgc" "$f" --jit 2>&1 || true); c=$(JRG_JIT_AMBANG=0 "$jrgc" "$f" --jit 2>&1 || true)
  if [ "$a" = "$b" ] && [ "$a" = "$c" ]; then echo "  ok: --jit $(basename "$f")"
  else echo "  GAGAL: --jit $(basename "$f") beda dengan --vm" >&2; gagal=$((gagal + 1)); fi
done

echo "== jrgm new / build / run / test =="
kerja=$(mktemp -d)
cd "$kerja"
cek "$jrgm" new asap
cd asap
cek "$jrgm" build
cek "$jrgm" run
cek "$jrgm" test
cd "$akar"
rm -rf "$kerja"

echo "== --emit-llvm lewat pustaka JADI (bukan sumber) =="
if [ -n "$ext" ]; then
  echo "  dilewati: --emit-llvm di Windows belum pernah diuji, jadi belum dijanjikan"
elif ! command -v clang >/dev/null 2>&1; then
  echo "  dilewati: tidak ada clang di runner ini"
elif [ ! -f "$dir/libjrgrt.a" ] && [ ! -f "$dir/jrgrt.lib" ]; then
  echo "  GAGAL: arsip ini tidak membawa runtime jrgrt" >&2; gagal=$((gagal + 1))
else
  kerja=$(mktemp -d)
  printf 'package main\npub fn main() { wok("native", 6 * 7) }\n' > "$kerja/n.jrg"
  hasil=$(cd "$kerja" && JRGC_RUNTIME_DIR=/tidak/ada JRGC_JEMBATAN_DIR=/tidak/ada "$jrgc" n.jrg --emit-llvm -o n.out 2>&1 | tr -d '\r')
  case "$hasil" in *"native 42"*) echo "  ok: --emit-llvm" ;; *) echo "  GAGAL: --emit-llvm: $hasil" >&2; gagal=$((gagal + 1)) ;; esac
  for f in "$akar"/tests/conformance/*.jrg; do
    a=$("$jrgc" "$f" 2>&1 || true)
    b=$(JRGC_RUNTIME_DIR=/tidak/ada JRGC_JEMBATAN_DIR=/tidak/ada "$jrgc" "$f" --emit-llvm -o "$kerja/k.out" 2>&1 || true)
    if [ "$a" = "$b" ]; then echo "  ok: --emit-llvm $(basename "$f")"
    else echo "  GAGAL: --emit-llvm $(basename "$f") beda dengan interpreter: $(echo "$b" | head -12)" >&2; gagal=$((gagal + 1)); fi
  done
  rm -rf "$kerja"
fi

if [ "$gagal" -ne 0 ]; then echo "UJI ASAP GAGAL: $gagal pemeriksaan" >&2; exit 1; fi
echo "UJI ASAP BERSIH"
