# Memisah logo JRG++ jadi tiga bahan 1600 px: teks (putih + alpha), pendar (warna + alpha), kabut (RGB, tanpa teks).
import sys
import numpy as np
from PIL import Image, ImageFilter
src, out = sys.argv[1], sys.argv[2]
im = np.asarray(Image.open(src).convert('RGB')).astype(np.float32)
H, W, _ = im.shape
mn = im.min(axis=2)
def kotak(a, r, ax):
    a = np.moveaxis(a, ax, 0)
    p = np.concatenate([np.repeat(a[:1], r + 1, 0), a, np.repeat(a[-1:], r, 0)])
    c = np.cumsum(p, 0)
    return np.moveaxis((c[2 * r + 1:] - c[:-2 * r - 1]) / (2 * r + 1), 0, ax)
def blur(a, r):
    k = max(1, int(r * 0.8))
    for _ in range(3):
        a = kotak(kotak(a, k, 0), k, 1)
    return a
def isi_lubang(img, m, radii):
    hasil = img.copy(); w = 1 - m
    for r in radii:
        num = np.stack([blur(img[..., c] * w, r) for c in range(3)], 2)
        den = blur(w, r)[..., None]
        hasil = np.where(m[..., None] > 0, np.where(den > 0.02, num / np.maximum(den, 1e-4), hasil), img)
    return hasil
topeng = lambda d: np.asarray(Image.fromarray(((mn > 150) * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(d))).astype(np.float32) / 255
# 1. teks: alpha dari jarak ke latar lokal menuju putih.
dekat = isi_lubang(im, topeng(9), (60, 25, 10))
bmin = dekat.min(axis=2)
a = np.clip((mn - bmin) / np.maximum(255 - bmin, 1), 0, 1); a[a < 0.04] = 0
# 2. kabut: lubang lebar (halo rapat ikut dibuang) diisi dari jauh.
kabut = isi_lubang(im, topeng(61), (120, 70, 40))
kabut = np.stack([blur(kabut[..., c], 45) for c in range(3)], 2)
# 3. pendar: sisa cahaya di sekitar huruf = dekat - kabut, disimpan sebagai warna + alpha.
sisa = np.clip(dekat - kabut, 0, None) * (1 - a[..., None])
kuat = sisa.max(axis=2)
pa = np.clip(kuat / 120, 0, 1)
warna = np.where(kuat[..., None] > 0, sisa / np.maximum(kuat[..., None], 1e-3) * 255 * np.clip(kuat[..., None] / 120, 0, 1) / np.maximum(pa[..., None], 1e-3), 0)
ys, xs = np.nonzero(a > 0.5); print('kotak tulisan', xs.min(), xs.max(), ys.min(), ys.max())
Image.fromarray(np.dstack([np.full((H, W, 3), 255.0), a[..., None] * 255]).astype(np.uint8), 'RGBA').save(out + '/teks.png')
Image.fromarray(np.dstack([np.clip(warna, 0, 255), pa[..., None] * 255]).astype(np.uint8), 'RGBA').save(out + '/pendar.png')
Image.fromarray(np.clip(kabut, 0, 255).astype(np.uint8)).save(out + '/kabut.png')
