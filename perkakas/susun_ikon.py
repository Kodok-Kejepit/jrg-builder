#!/usr/bin/env python3
"""Ikon berkas untuk Windows dan macOS dari `rilis/ikon/jrg.svg`. Butuh `rsvg-convert` dan Pillow.

Pakai: python3 perkakas/susun_ikon.py          (jalankan ulang sesudah `jrg.svg` berubah)
"""
import io
import struct
import subprocess
from pathlib import Path

from PIL import Image

IKON = Path(__file__).resolve().parent.parent / "rilis" / "ikon"


def png(n: int) -> bytes:
    return subprocess.run(["rsvg-convert", "-w", str(n), "-h", str(n), str(IKON / "jrg.svg")],
                          check=True, capture_output=True).stdout


def bmp(n: int) -> bytes:
    """Bingkai kecil `.ico`: BGRA dari bawah ke atas, lalu topeng AND kosong (alfanya sudah di piksel)."""
    im = Image.open(io.BytesIO(png(n))).convert("RGBA").transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    topeng = bytes(((n + 31) // 32) * 4 * n)
    return struct.pack("<IiiHHIIiiII", 40, n, n * 2, 1, 32, 0, 0, 0, 0, 0, 0) + im.tobytes("raw", "BGRA") + topeng


def ico(ukuran=(16, 20, 24, 32, 40, 48, 64, 256)) -> bytes:
    isi = [png(n) if n == 256 else bmp(n) for n in ukuran]
    letak, kepala = 6 + 16 * len(isi), struct.pack("<HHH", 0, 1, len(isi))
    for n, b in zip(ukuran, isi):
        kepala += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(b), letak)
        letak += len(b)
    return kepala + b"".join(isi)


def icns() -> bytes:
    """Jenis PNG saja: 16@2x, 32@2x, 128, 128@2x, 256, 256@2x, 512."""
    jenis = ((b"ic11", 32), (b"ic12", 64), (b"ic07", 128), (b"ic13", 256), (b"ic08", 256), (b"ic14", 512), (b"ic09", 512))
    badan = b"".join(k + struct.pack(">I", len(p) + 8) + p for k, p in ((k, png(n)) for k, n in jenis))
    return b"icns" + struct.pack(">I", len(badan) + 8) + badan


if __name__ == "__main__":
    for tujuan, isi in ((IKON / "jrg.ico", ico()), (IKON / "JRG.app/Contents/Resources/jrg.icns", icns())):
        tujuan.write_bytes(isi)
        print(tujuan.relative_to(IKON.parent.parent), len(isi), "bita")
