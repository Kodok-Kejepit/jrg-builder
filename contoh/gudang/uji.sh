#!/bin/sh
# Uji tahan lama: keluaran sama di tiga mesin, dan memori biner LLVM tidak ikut jumlah hari.
# sh contoh/gudang/uji.sh [jrgc] [hari]
cd "$(dirname "$0")" || exit 1
jrgc=${1:-../../target/release/jrgc} hari=${2:-1600}
d=$(mktemp -d) && trap 'rm -rf "$d"' EXIT
export JRG_SOPAN=1 JRG_BAHASA=id
"$jrgc" src/main.jrg --emit-llvm -o "$d/g" --no-run >/dev/null || exit 1
"$jrgc" src/main.jrg -- 40 > "$d/i" || exit 1
"$jrgc" src/main.jrg --vm -- 40 > "$d/v" || exit 1
"$d/g" 40 > "$d/l" || exit 1
cmp "$d/i" "$d/v" && cmp "$d/i" "$d/l" || { echo "BEDA: keluaran mesin tidak sama"; exit 1; }
echo "ok: 40 hari sama di tiga mesin"
python3 - "$d/g" "$hari" <<'PY'
import os, subprocess, sys
def puncak(hari):
    p = subprocess.Popen([sys.argv[1], str(hari)], stdout=subprocess.DEVNULL)
    _, st, r = os.wait4(p.pid, 0)
    if st: sys.exit(f"GAGAL: {hari} hari berhenti dengan status {st}")
    return r.ru_maxrss / 1024
h = int(sys.argv[2]); a, b = puncak(h // 4), puncak(h)
print(f"memori: {h // 4} hari {a:.0f} MB, {h} hari {b:.0f} MB")
if b > a * 1.5 + 8: sys.exit("GAGAL: memori ikut jumlah hari")
PY
