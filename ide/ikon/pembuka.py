# Bahan layar pembuka dari lapisan lapis.py (teks, pendar, kabut) gambar pembuka-ide*.jpg. Dua berkas berkotak
# sama persis supaya bisa ditumpuk: latar (kabut + pendar di atas hitam, tepinya memudar) dan tulisan (abu + alpha).
# Pakai: python3 ikon/lapis.py ikon/pembuka-ide.jpg <d> && python3 ikon/pembuka.py <d> ide web/aset
import sys
import numpy as np
from PIL import Image
d, nama, out = sys.argv[1:4]
teks = Image.open(f'{d}/teks.png').convert('RGBA')
pendar = Image.open(f'{d}/pendar.png').convert('RGBA')
kabut = Image.open(f'{d}/kabut.png').convert('RGBA')
KOTAK = (0, 360, 1296, 1350)      # pita cahaya di sekitar tulisan (gambar 1296x1616); CSS memakai rasio 1296/990
L = 900
latar = Image.new('RGBA', teks.size, (0, 0, 0, 255))
latar.alpha_composite(kabut)
latar.alpha_composite(pendar)
a = np.asarray(latar.crop(KOTAK).convert('RGB')).astype(np.float32)
h, w, _ = a.shape
y = np.minimum(np.arange(h), h - 1 - np.arange(h)) / (0.16 * h)
x = np.minimum(np.arange(w), w - 1 - np.arange(w)) / (0.10 * w)
pudar = np.clip(y, 0, 1)[:, None] * np.clip(x, 0, 1)[None, :]
pudar = pudar * pudar * (3 - 2 * pudar)
a *= pudar[..., None]
H = round(L * h / w)
# PNG/JPEG, bukan WebP: dok::router_static menyajikan .webp sebagai octet-stream (laporan #31).
Image.fromarray(a.astype(np.uint8)).resize((L, H), Image.LANCZOS).save(f'{out}/pembuka-{nama}-latar.jpg', quality=82, optimize=True, progressive=True)
t = teks.crop(KOTAK).resize((L, H), Image.LANCZOS)
t.convert('LA').save(f'{out}/pembuka-{nama}-teks.png', optimize=True)
print(nama, f'{L}x{H}')
