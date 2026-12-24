#!/usr/bin/env python3
"""Uji acak diferensial: program JRG acak bertipe sah lewat `--vm` dan `--emit-llvm`, keluaran + kode keluar + kalimat
galat dibandingkan. Benih sama = program sama. Pakai:
  acak.py [--benih A] [--banyak N] [--kerja K] [--jrgc PATH] [--detik S] [--bendera=-g] [--simpan DIR] [--kecil] | acak.py --ulang BERKAS.jrg"""
import resource
import argparse, copy, os, re, shutil, signal, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from buat import Pembuat, tulis

# Biner yang crash di sini temuan, bukan kejutan: batas 1 (bukan 0) membuat kernel tidak memanggil systemd-coredump.
resource.setrlimit(resource.RLIMIT_CORE, (1, 1))

AKAR = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
LING = dict(os.environ, JRG_SOPAN="1", JRG_BAHASA="id")
TENGGAT = 20
BENDERA = []   # tambahan untuk `--emit-llvm`, dari `--bendera`


def jalankan(argv, cwd, batas=3000000):
    """(kode, stdout, stderr); kode 'WAKTU' kalau lewat tenggat. Seluruh grup prosesnya ikut dimatikan."""
    p = subprocess.Popen(["sh", "-c", f'ulimit -v {batas}; exec "$@"', "x", *argv], cwd=cwd, env=LING, stdin=subprocess.DEVNULL,
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
    try:
        o, e = p.communicate(timeout=TENGGAT)
        return p.returncode, o.decode("utf-8", "replace"), e.decode("utf-8", "replace")
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)
        p.communicate()
        return "WAKTU", "", ""


def kalimat(galat):
    """Baris pertama yang berisi kalimat galat, tanpa lokasi."""
    for b in galat.splitlines():
        b = b.strip()
        if b.startswith("error") or b.startswith("galat"):
            return re.sub(r"^(error|galat)(\[\w+\])?:\s*", "", b)
    return (galat.strip().splitlines() or [""])[0].strip()


def umum(k):
    """Kalimat tanpa angka dan tanpa nama, supaya satu cacat = satu golongan."""
    return re.sub(r"-?\d+", "#", re.sub(r"\b[a-zG]{1,2}\d+\b", "NAMA", k))[:150]


def banding(src, jrgc):
    """(golongan, rincian). Golongan 'sama', 'tak-sah' (dua-duanya menolak), atau nama bedanya."""
    d = tempfile.mkdtemp(prefix="acak_")
    try:
        with open(d + "/p.jrg", "w") as f:
            f.write(src)
        v = jalankan([jrgc, "p.jrg", "--vm"], d, 40000000)   # stack thread VM dipesan besar, cuma alamat
        k = jalankan([jrgc, "p.jrg", "--emit-llvm", "--no-run", "-o", "./p.elf", *BENDERA], d)
        if k[0] != 0:
            if v[0] == "WAKTU" or k[0] == "WAKTU":
                return "waktu-kompilasi", ""
            if v[0] != 0 and not v[1]:
                return "tak-sah", kalimat(v[2])
            return "llvm-tolak: " + umum(kalimat(k[2])), f"VM: kode {v[0]}\nLLVM: {k[2][:1500]}"
        n = jalankan(["./p.elf"], d)
        if v[0] == "WAKTU" and n[0] == "WAKTU":
            return "tak-sah", "dua-duanya lewat waktu"
        rinci = ""
        a, b = v[1].splitlines(), n[1].splitlines()
        for i in range(max(len(a), len(b))):
            x, y = (a[i] if i < len(a) else "<habis>"), (b[i] if i < len(b) else "<habis>")
            if x != y:
                rinci = f"baris {i + 1}\n  VM  : {x[:300]}\n  LLVM: {y[:300]}\n"
                break
        rinci += f"kode VM {v[0]} LLVM {n[0]}\n  VM  : {kalimat(v[2])[:300]}\n  LLVM: {kalimat(n[2])[:300]}"
        if isinstance(n[0], int) and (n[0] < 0 or n[0] >= 128):
            return f"llvm-mati {n[0]}", rinci
        if v[0] != n[0]:
            return f"kode {v[0]} lawan {n[0]}: " + umum(kalimat(n[2] if n[0] else v[2])), rinci
        if v[1] != n[1]:
            return "keluaran", rinci
        if v[0] != 0 and kalimat(v[2]) != kalimat(n[2]):
            return "kalimat: " + umum(kalimat(n[2])), rinci
        return "sama", ""
    finally:
        shutil.rmtree(d, ignore_errors=True)


# ── pengecil ─────────────────────────────────────────────────────────────
def tempat(pohon):
    """Semua (daftar, indeks) simpul, yang besar dulu."""
    hasil = []
    def jelajah(daftar):
        for i, s in enumerate(daftar):
            hasil.append((daftar, i))
            if not isinstance(s, str):
                jelajah(s[1])
                for t in s[2:-1]:
                    jelajah(t[1])
    jelajah(pohon)
    return hasil


KURUNG = {"(": ")", "[": "]", "{": "}"}


def potongan(baris):
    """Pengganti yang lebih pendek untuk satu baris: isi kurung menggantikan ekspresi yang memuatnya, atau dibuang."""
    calon, tumpuk, pasang = [], [], []
    for i, c in enumerate(baris):
        if c in KURUNG:
            tumpuk.append(i)
        elif c in ")]}" and tumpuk:
            pasang.append((tumpuk.pop(), i))
    for a, b in pasang:
        awal = a
        while awal > 0 and (baris[awal - 1].isalnum() or baris[awal - 1] in "_.:"):
            awal -= 1
        dalam = baris[a + 1:b]
        calon += [baris[:awal] + dalam + baris[b + 1:], baris[:a] + dalam + baris[b + 1:]]
        tingkat, mulai, bagian = 0, 0, []
        for i, c in enumerate(dalam):
            tingkat += (c in "([{") - (c in ")]}")
            if tingkat == 0 and c in ",:$+-*" and (c != ":" or dalam[i - 1:i] == " "):
                bagian.append((mulai, i))
                mulai = i + 1
        bagian.append((mulai, len(dalam)))
        if len(bagian) > 1:
            for x, y in bagian:
                calon.append(baris[:awal] + dalam[x:y].strip() + baris[b + 1:])
                calon.append(baris[:a + 1] + (dalam[:x] + dalam[y + 1:]).strip().rstrip(",+-*$").rstrip() + baris[b:])
        if awal < a or c == "(":
            m = re.match(r"\.\w+", baris[b + 1:])
            if m:
                calon.append(baris[:b + 1] + baris[b + 1 + m.end():])
        if baris[awal:a].startswith("."):
            calon.append(baris[:awal] + baris[b + 1:])
    return sorted({c for c in calon if len(c) < len(baris)}, key=len)


def kecilkan(pohon, golongan, jrgc, batas=1500):
    """Buang simpul, angkat isi blok, lalu pendekkan baris selama golongannya tetap sama."""
    sisa = [batas]
    def cocok(p):
        sisa[0] -= 1
        return sisa[0] > 0 and banding(tulis(p), jrgc)[0] == golongan
    maju = True
    while maju and sisa[0] > 0:
        maju = False
        i = 0
        while i < len(tempat(pohon)) and sisa[0] > 0:
            baru = copy.deepcopy(pohon)
            daftar, j = tempat(baru)[i]
            simpul = daftar.pop(j)
            if cocok(baru):
                pohon, maju = baru, True
                continue
            if not isinstance(simpul, str):
                daftar[j:j] = simpul[1]
                if cocok(baru):
                    pohon, maju = baru, True
                    continue
            else:
                for pendek in potongan(simpul):
                    b2 = copy.deepcopy(pohon)
                    dd, jj = tempat(b2)[i]
                    dd[jj] = pendek
                    if cocok(b2):
                        pohon, maju = b2, True
                        break
                else:
                    i += 1
                continue
            i += 1
    return pohon


def dari_teks(teks):
    """Keluaran `tulis` kembali jadi pohon, dari lekukannya (4 spasi per tingkat)."""
    baris = [b for b in teks.splitlines() if b.strip()]
    def blok(i, lekuk):
        hasil = []
        while i < len(baris):
            b, dalam = baris[i].strip(), len(baris[i]) - len(baris[i].lstrip())
            if dalam < lekuk:
                break
            if i + 1 < len(baris) and len(baris[i + 1]) - len(baris[i + 1].lstrip()) > lekuk and b.endswith("{"):
                isi, i = blok(i + 1, lekuk + 4)
                simpul = [b, isi]
                while i < len(baris) and baris[i].strip() == "} else {":
                    lain, i = blok(i + 1, lekuk + 4)
                    simpul.append(("} else {", lain))
                simpul.append(baris[i].strip() if i < len(baris) else "}")
                hasil.append(simpul)
            else:
                hasil.append(b)
            i += 1
        return hasil, i
    return blok(0, 0)[0]


def utama():
    a = argparse.ArgumentParser()
    a.add_argument("--benih", type=int, default=1)
    a.add_argument("--banyak", type=int, default=200)
    a.add_argument("--kerja", type=int, default=2)
    a.add_argument("--detik", type=int, default=0, help="berhenti memulai program baru sesudah sekian detik (0 = tanpa batas)")
    a.add_argument("--bendera", default="", help="bendera tambahan untuk --emit-llvm, mis. --bendera=-g")
    a.add_argument("--bayang", type=float, default=0.0, help="peluang tiap pengikat membayangi nama yang terlihat, mis. 0.5")
    a.add_argument("--urut", type=float, default=0.0, help="peluang pernyataan yang membaca lalu menulis asalnya, mis. 0.3")
    a.add_argument("--jrgc", default=AKAR + "/bin/jrgc")
    a.add_argument("--simpan", default="")
    a.add_argument("--kecil", action="store_true", help="kecilkan satu contoh per golongan")
    a.add_argument("--ulang", default="")
    a.add_argument("--cetak", action="store_true", help="cetak program benih itu saja")
    o = a.parse_args()
    BENDERA[:] = o.bendera.split()
    o.jrgc = os.path.abspath(o.jrgc)
    buat = lambda b: Pembuat(b, o.bayang, o.urut).program()
    if o.cetak:
        print(tulis(buat(o.benih)))
        return 0
    if o.ulang and o.kecil:
        p = dari_teks(open(o.ulang).read())
        g, _ = banding(tulis(p), o.jrgc)
        print(tulis(kecilkan(p, g, o.jrgc)))
        return 0
    if o.ulang:
        print(*banding(open(o.ulang).read(), o.jrgc), sep="\n")
        return 0
    kelompok, jumlah = {}, {}
    habis = time.monotonic() + o.detik if o.detik else float("inf")
    uji = lambda b: banding(tulis(buat(b)), o.jrgc) if time.monotonic() < habis else ("belum-dijalankan", "")
    with ThreadPoolExecutor(o.kerja) as t:
        benih = range(o.benih, o.benih + o.banyak)
        for b, (g, r) in zip(benih, t.map(uji, benih)):
            jumlah[g] = jumlah.get(g, 0) + 1
            if g == "tak-sah":
                g = "tak-sah: " + umum(r)
            if g not in ("sama", "belum-dijalankan"):
                kelompok.setdefault(g, []).append((b, r))
    print("ringkasan:", ", ".join(f"{k[:60]} {v}" for k, v in sorted(jumlah.items(), key=lambda x: -x[1])))
    def satu(x):
        g, contoh = x
        b, r = min(contoh, key=lambda c: len(tulis(buat(c[0]))))
        p = buat(b)
        if o.kecil and not g.startswith("tak-sah"):
            p = kecilkan(p, g, o.jrgc)
            r = banding(tulis(p), o.jrgc)[1]
        return g, contoh, b, r, tulis(p)
    with ThreadPoolExecutor(o.kerja) as t:
        for g, contoh, b, r, src in t.map(satu, sorted(kelompok.items(), key=lambda x: -len(x[1]))):
            print(f"\n=== {g}\n{len(contoh)} program, benih {[c[0] for c in contoh][:8]}; contoh {b}\n{r}")
            if o.simpan and not g.startswith("tak-sah"):
                os.makedirs(o.simpan, exist_ok=True)
                f = f"{o.simpan}/{re.sub(r'[^a-z0-9]+', '_', g.lower())[:50]}_{b}.jrg"
                open(f, "w").write(src + "\n")
                print("  ->", f)
    return 1 if any(not g.startswith("tak-sah") for g in kelompok) else 0


if __name__ == "__main__":
    sys.exit(utama())
