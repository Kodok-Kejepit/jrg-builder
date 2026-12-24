# Ikon APK dua versi dari ikon/ikon-dua.jpg: J untuk JRG IDE (Play), JRG + lencana ++ untuk JRG IDE++.
# Isi bingkai (huruf, lencana) diambil dari gambar; bingkai bercahaya, pendarnya dan latar kabut digambar ulang
# di sini supaya tajam di semua ukuran. Pakai: python3 ikon/bingkai.py <keluaran play> <keluaran plus> [pratinjau.png]
import sys
import numpy as np
from PIL import Image, ImageDraw

SUMBER = __file__.rsplit('/', 1)[0] + '/ikon-dua.jpg'
# Garis tengah bingkai di gambar sumber (diukur), jari-jari sudut 121 px.
BINGKAI = {'ide': (311, 249, 945, 866), 'plus': (1293, 248, 1927, 866)}
R_SUMBER = 121
LENCANA = (1700, 700, 1932, 872)          # kotak lencana ++ di sumber (versi plus)
SKALA = int(__import__('os').environ.get('SKALA', 3))   # digambar 3x lalu diperkecil


def kotak(a, r, ax):
    a = np.moveaxis(a, ax, 0)
    p = np.concatenate([np.repeat(a[:1], r + 1, 0), a, np.repeat(a[-1:], r, 0)])
    c = np.cumsum(p, 0, dtype=np.float64)
    return np.moveaxis(((c[2 * r + 1:] - c[:-2 * r - 1]) / (2 * r + 1)).astype(np.float32), 0, ax)


def kabur(a, sigma):
    """Mendekati Gauss dengan tiga kotak; `a` HxW atau HxWxC."""
    r = max(1, int(round(sigma * 0.95)))
    for _ in range(3):
        a = kotak(kotak(a, r, 0), r, 1)
    return a


def jarak_kotak_bulat(X, Y, cx, cy, sx, sy, r):
    """Jarak bertanda ke garis kotak bersudut bulat (negatif di dalam)."""
    qx = np.abs(X - cx) - (sx - r)
    qy = np.abs(Y - cy) - (sy - r)
    luar = np.hypot(np.maximum(qx, 0), np.maximum(qy, 0))
    return luar + np.minimum(np.maximum(qx, qy), 0) - r


def warna_bingkai(u, v, versi):
    """Warna garis menurut letak (u, v dari -1 sampai 1): biru es di kiri atas, ungu di kanan bawah."""
    t = np.clip((u + v + 2) / 4, 0, 1)[..., None]
    a = np.array([62, 168, 255], np.float32)
    b = np.array([128, 70, 255], np.float32) if versi == 'plus' else np.array([112, 64, 250], np.float32)
    w = a * (1 - t) + b * t
    # Kilau lembut di tengah bawah dan tengah kanan, seperti di gambar sumber.
    kilau = np.exp(-(u ** 2) / 0.12 - (v - 1) ** 2 / 0.01) + 0.7 * np.exp(-(v ** 2) / 0.10 - (u - 1) ** 2 / 0.01)
    return w + (np.array([225, 215, 255], np.float32) - w) * np.clip(kilau, 0, 0.5)[..., None]


def topeng_isi(versi, ukuran):
    """Huruf putih (alpha) dan lencana (RGBA) dari bagian dalam bingkai sumber, diskalakan ke ukuran x ukuran."""
    im = Image.open(SUMBER).convert('RGB')
    x0, y0, x1, y1 = BINGKAI[versi]
    a = np.asarray(im).astype(np.float32)
    H, W, _ = a.shape
    Y, X = np.mgrid[0:H, 0:W].astype(np.float32)
    d = jarak_kotak_bulat(X, Y, (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2, R_SUMBER)
    mn, mx = a.min(axis=2), a.max(axis=2)
    dalam = d < -26
    putih = np.clip((mn - 40) / 170, 0, 1) * dalam
    lencana = np.zeros((H, W, 4), np.float32)
    if versi == 'plus':
        lx0, ly0, lx1, ly1 = LENCANA
        di = np.zeros((H, W), bool)
        di[ly0:ly1, lx0:lx1] = True
        di &= d < -3
        al = np.clip((mx - 105) / 55, 0, 1) * di
        lencana[..., :3] = a
        lencana[..., 3] = al * 255
        putih = putih * (1 - di)
    kot = (x0, y0, x1, y1)
    p = Image.fromarray((putih * 255).astype(np.uint8)).crop(kot).resize((ukuran, ukuran), Image.LANCZOS)
    l = Image.fromarray(np.clip(lencana, 0, 255).astype(np.uint8), 'RGBA').crop(kot).resize((ukuran, ukuran), Image.LANCZOS)
    return np.asarray(p).astype(np.float32) / 255, np.asarray(l).astype(np.float32)


def bingkai(versi, kanvas, S):
    """Lapisan depan: bingkai sisi S (garis tengah) di tengah kanvas. Hasil: cahaya di atas hitam (RGB) dan alpha."""
    C = kanvas
    Y, X = np.mgrid[0:C, 0:C].astype(np.float32) + 0.5
    c = C / 2
    R = S * R_SUMBER / 634
    d = jarak_kotak_bulat(X, Y, c, c, S / 2, S / 2, R)
    u, v = (X - c) / (S / 2), (Y - c) / (S / 2)
    w = 0.019 * S
    cincin = np.clip(w / 2 - np.abs(d) + 0.5 * SKALA, 0, SKALA) / SKALA
    inti = np.clip(w * 0.22 - np.abs(d) + 0.5 * SKALA, 0, SKALA) / SKALA
    warna = warna_bingkai(u, v, versi)
    garis = warna * cincin[..., None]
    garis = garis + (255 - garis) * (inti * 0.18)[..., None]
    # Pendar: tiga lapis, dari yang rapat sampai kabut lebar; ke dalam bingkai lebih tipis daripada ke luar.
    pendar = 1.9 * kabur(garis, 0.010 * S) + 1.25 * kabur(garis, 0.030 * S) + 0.75 * kabur(garis, 0.08 * S)
    luar = (d > 0)[..., None]
    pendar = np.where(luar, pendar, pendar * np.clip(1 + d / (0.03 * S), 0.06, 1)[..., None])
    dalam = np.clip(-d - w / 2 + 0.5 * SKALA, 0, SKALA) / SKALA
    rgb = np.zeros((C, C, 3), np.float32) + np.array([6, 6, 11], np.float32) * dalam[..., None]
    putih, lencana = topeng_isi(versi, int(round(S)))
    o = int(round(c - S / 2))
    tempel = lambda isi: np.pad(isi, [(o, C - o - isi.shape[0]), (o, C - o - isi.shape[1])] + [(0, 0)] * (isi.ndim - 2))
    g = tempel(putih)[..., None] * dalam[..., None]
    rgb = rgb * (1 - g) + np.array([250, 250, 255], np.float32) * g
    if versi == 'plus':
        L = tempel(lencana)
        la = (L[..., 3:] / 255) * dalam[..., None]
        rgb = rgb * (1 - la) + L[..., :3] * la
    rgb = rgb + pendar
    rgb = rgb * (1 - cincin[..., None]) + garis
    # Cahaya yang melewati 255 diturunkan utuh per piksel, bukan dipotong per kanal: warnanya tetap biru/ungu, tidak memutih.
    rgb = rgb / np.maximum(1, rgb.max(axis=2) / 255)[..., None]
    alpha = np.maximum(np.clip(dalam + cincin, 0, 1), np.clip(rgb.max(axis=2) / 255 * 1.08, 0, 1))
    return rgb, alpha


def kabut_latar(C, S, versi, benih):
    """Latar: hitam kebiruan dengan awan biru di kiri atas, ungu di kanan bawah, dan debu bintang."""
    rng = np.random.default_rng(benih)
    Y, X = np.mgrid[0:C, 0:C].astype(np.float32) + 0.5
    c = C / 2
    def gumpal(dx, dy, sig):
        return np.exp(-(((X - c - dx * S) ** 2 + (Y - c - dy * S) ** 2) / (2 * (sig * S) ** 2)))
    def derau(skala):
        n = kabur(rng.random((C, C)).astype(np.float32), skala * S)
        n -= n.min(); return n / max(n.max(), 1e-6)
    n1, n2 = derau(0.05), derau(0.09)
    rgb = np.zeros((C, C, 3), np.float32) + np.array([3, 3, 12], np.float32)
    rgb += np.array([20, 60, 225], np.float32) * (gumpal(-0.36, -0.34, 0.40) * (0.45 + 0.75 * n1))[..., None] * 0.7
    ungu = [120, 40, 235] if versi == 'plus' else [95, 40, 225]
    rgb += np.array(ungu, np.float32) * (gumpal(0.38, 0.38, 0.40) * (0.45 + 0.75 * n2))[..., None] * 0.7
    rgb += np.array([40, 45, 170], np.float32) * gumpal(0, 0, 0.62)[..., None] * 0.22
    # Debu: titik-titik kecil, sebagian besar redup, beberapa terang.
    debu = np.zeros((C, C), np.float32)
    n = int(C * C / 2200)
    ys, xs = rng.integers(0, C, n), rng.integers(0, C, n)
    debu[ys, xs] = rng.random(n) ** 3 * 255 * 2.2
    debu = kabur(debu, 0.6 * SKALA) * 4
    bokeh = np.zeros((C, C), np.float32)
    for _ in range(14):
        bx, by, br = rng.integers(0, C), rng.integers(0, C), rng.uniform(0.008, 0.02) * S
        bokeh += (np.hypot(X - bx, Y - by) < br) * rng.uniform(25, 60)
    debu += kabur(bokeh, 0.006 * S)
    rgb += debu[..., None] * np.array([0.75, 0.82, 1.0], np.float32) * np.clip(0.35 + n1, 0, 1)[..., None]
    return np.clip(rgb, 0, 255)


def kecil(arr, ukuran, mode):
    return Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8), mode).resize((ukuran, ukuran), Image.LANCZOS)


def ke_rgba(rgb, alpha):
    """Cahaya di atas hitam + cakupan -> RGBA lurus (warna dibagi alpha)."""
    a = np.clip(alpha, 1e-4, 1)[..., None]
    return np.dstack([np.clip(rgb / a, 0, 255), alpha * 255])


def buat(versi, keluar):
    # Adaptif 108 dp = 432 px, yang terlihat 72 dp (288 px). Bingkainya mengisi bagian terlihat seperti ikon aplikasi
    # lain: sisinya 0.935 x 288, sudutnya cukup bulat untuk masuk topeng squircle dan kotak bulat (lingkaran memotong sudut).
    C = 432 * SKALA
    S = 270 * SKALA
    rgb, alpha = bingkai(versi, C, S)
    kecil(ke_rgba(rgb, alpha), 432, 'RGBA').save(f'{keluar}/ikon-depan.png', optimize=True)
    latar = kabut_latar(C, S, versi, 7 if versi == 'ide' else 11)
    kecil(latar, 432, 'RGB').save(f'{keluar}/ikon-latar.png', optimize=True)
    # Ikon lama (dan untuk toko/peramban): bingkai lebih besar di kanvas 512, pendarnya memudar sebelum tepi.
    C2 = 512 * SKALA
    S2 = 440 * SKALA
    rgb2, alpha2 = bingkai(versi, C2, S2)
    Y, X = np.mgrid[0:C2, 0:C2].astype(np.float32)
    pudar = np.clip((C2 / 2 - np.maximum(np.abs(X - C2 / 2), np.abs(Y - C2 / 2))) / (0.07 * C2), 0, 1)
    rgb2 *= pudar[..., None]; alpha2 *= pudar
    kecil(ke_rgba(rgb2, alpha2), 512, 'RGBA').save(f'{keluar}/ikon.png', optimize=True)


def pratinjau(dirs, keluar):
    """Lembar uji: tiap versi di topeng lingkaran, squircle dan kotak bulat, besar dan kecil."""
    lembar = Image.new('RGB', (1500, 640), (28, 30, 36))
    for i, d in enumerate(dirs):
        dep, lat = Image.open(f'{d}/ikon-depan.png'), Image.open(f'{d}/ikon-latar.png').convert('RGBA')
        utuh = lat.copy(); utuh.alpha_composite(dep)
        for j, bentuk in enumerate(('lingkaran', 'squircle', 'kotak')):
            t = Image.new('L', (432, 432), 0)
            dr = ImageDraw.Draw(t)
            if bentuk == 'lingkaran': dr.ellipse((72, 72, 360, 360), fill=255)
            elif bentuk == 'squircle':
                t2 = np.linspace(0, 2 * np.pi, 400)
                co, si = np.cos(t2), np.sin(t2)
                dr.polygon([(216 + 144 * np.sign(a) * abs(a) ** 0.4, 216 + 144 * np.sign(b) * abs(b) ** 0.4) for a, b in zip(co, si)], fill=255)
            else: dr.rounded_rectangle((72, 72, 360, 360), radius=40, fill=255)
            k = utuh.copy(); k.putalpha(t)
            k = k.crop((72, 72, 360, 360))
            besar = k.resize((200, 200), Image.LANCZOS); lembar.paste(besar, (30 + j * 230, 30 + i * 300), besar)
            kc = k.resize((72, 72), Image.LANCZOS); lembar.paste(kc, (720 + j * 100, 90 + i * 300), kc)
            kk = k.resize((40, 40), Image.LANCZOS); lembar.paste(kk, (736 + j * 100, 190 + i * 300), kk)
        lama = Image.open(f'{d}/ikon.png'); lama = lama.resize((240, 240), Image.LANCZOS)
        lembar.paste(lama, (1000, 20 + i * 300), lama)
        z = utuh.crop((96, 96, 336, 336)).resize((240, 240), Image.LANCZOS)
        lembar.paste(z, (1250, 20 + i * 300), z)
    lembar.save(keluar)


if __name__ == '__main__':
    buat('ide', sys.argv[1])
    buat('plus', sys.argv[2])
    if len(sys.argv) > 3:
        pratinjau(sys.argv[1:3], sys.argv[3])
