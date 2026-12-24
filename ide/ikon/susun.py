# Ikon APK dari tiga lapisan lapis.py. Adaptif: 108 dp = 432 px (xxxhdpi); zona aman lingkaran 66 dp = 264 px.
import sys, math
from PIL import Image, ImageDraw
d, out = sys.argv[1], sys.argv[2]
teks, pendar, kabut = (Image.open(f'{d}/{n}.png').convert('RGBA') for n in ('teks', 'pendar', 'kabut'))
X0, X1, Y0, Y1 = 164, 1436, 693, 947           # kotak tulisan di gambar sumber
CX, CY, TW, TH = (X0 + X1) / 2, (Y0 + Y1) / 2, X1 - X0, Y1 - Y0
def letak(lapis, ukuran, lebar_teks, latar=None, lebar=(1, 1)):
    """Skala lapisan supaya tulisan selebar `lebar_teks` px, pusat kotak tulisan di tengah kanvas; `lebar` membesarkan lagi per sumbu."""
    sx, sy = lebar_teks / TW * lebar[0], lebar_teks / TW * lebar[1]
    kecil = lapis.resize((round(lapis.width * sx), round(lapis.height * sy)), Image.LANCZOS)
    kanvas = Image.new('RGBA', (ukuran, ukuran), latar or (0, 0, 0, 0))
    kanvas.alpha_composite(kecil, (round(ukuran / 2 - CX * sx), round(ukuran / 2 - CY * sy)))
    return kanvas
# Kabut logo pipih; di ikon persegi ia dilebarkan supaya cahayanya mengisi bidang, bukan cuma segaris.
KABUT = (1.5, 2.6)
def utuh(ukuran, lebar_teks):
    k = letak(kabut, ukuran, lebar_teks, (0, 0, 0, 255), KABUT)
    k.alpha_composite(letak(pendar, ukuran, lebar_teks)); k.alpha_composite(letak(teks, ukuran, lebar_teks))
    return k
# Diagonal kotak tulisan muat di lingkaran 264 px, sisa 4% untuk pendar terang di ujung.
LEBAR_ADAPTIF = int(264 * 0.96 / math.hypot(1, TH / TW))
depan = letak(pendar, 432, LEBAR_ADAPTIF); depan.alpha_composite(letak(teks, 432, LEBAR_ADAPTIF))
depan.save(f'{out}/ikon-depan.png', optimize=True)
letak(kabut, 432, LEBAR_ADAPTIF, (0, 0, 0, 255), KABUT).convert('RGB').save(f'{out}/ikon-latar.png', optimize=True)
# Ikon lama (Android 7 ke bawah, dan `ikon` umum): kotak bulat 22%, tepi dihaluskan 4x.
U, SS = 512, 4
topeng = Image.new('L', (U * SS, U * SS), 0)
ImageDraw.Draw(topeng).rounded_rectangle((0, 0, U * SS - 1, U * SS - 1), radius=int(U * SS * 0.22), fill=255)
lama = utuh(U, int(U * 0.74)); lama.putalpha(topeng.resize((U, U), Image.LANCZOS))
lama.save(f'{out}/ikon.png', optimize=True)
print('lebar tulisan adaptif', LEBAR_ADAPTIF, 'px dari 432')
