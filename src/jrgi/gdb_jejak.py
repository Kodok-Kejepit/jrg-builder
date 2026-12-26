# src/jrgi/gdb_jejak.py — dijalankan di dalam gdb oleh `jrgi`: membaca tumpukan dan nilai program JRG.
# `jalan`, `mati`, `profil`: hasilnya baris bertab di berkas $JRGI_LAPOR. `debug`: menjawab perintah lewat soket $JRGI_SOKET.
# Penyaringan dan bentuk akhirnya di `jalan.rs` dan `sesi.rs`.
import os
import socket
import gdb

BATAS_BINGKAI, BATAS_ISI, BATAS_TEKS, BATAS_LAPORAN = 40, 10, 120, 5
BATAS_ANAK = 200
SOKET, DAP = os.environ.get("JRGI_SOKET"), "JRGI_DAP" in os.environ
if SOKET:
    sambungan = socket.socket(socket.AF_UNIX)
    sambungan.connect(SOKET)
    lapor = sambungan.makefile("w", encoding="utf-8", newline="\n")
else:
    lapor = open(os.environ["JRGI_LAPOR"], "w", encoding="utf-8")
TAK_TERBACA = "?"
ARG0 = {"aarch64": "x0", "i386:x86-64": "rdi"}


def baris(*bagian):
    return "\t".join(str(b).replace("\t", " ").replace("\n", " ").replace("\r", " ") for b in bagian) + "\n"


def tulis(*bagian):
    lapor.write(baris(*bagian))
    lapor.flush()


def kutip(b, lebih):
    h = '"'
    for c in b.decode("utf-8", "replace"):
        h += {'"': '\\"', "\\": "\\\\", "\n": "\\n", "\t": "\\t", "\r": "\\r"}.get(c) or (c if c.isprintable() else "\\u%04X" % ord(c))
    return h + ('…"' if lebih else '"')


def panjang(v):
    n = int(v["len"])
    if n < 0 or n > 1 << 32:
        raise ValueError
    return n


def deret(n, ambil, dalam, buka, tutup):
    isi = [ambil(i) for i in range(min(n, BATAS_ISI))] if dalam < 4 else []
    if n > len(isi):
        isi.append("… (%d)" % n)
    return buka + ", ".join(isi) + tutup


def anggota(v, dalam):
    f = [x.name for x in v.type.strip_typedefs().fields()]
    if f and all(x == "_%d" % i for i, x in enumerate(f)):
        return "(" + ", ".join(nilai(v[x], dalam + 1) for x in f) + ")"
    if dalam >= 4:
        return " { … }"
    return " { " + ", ".join("%s: %s" % (x, nilai(v[x], dalam + 1)) for x in f) + " }"


def nilai(v, dalam=0):
    nama = v.type.name or ""
    t = v.type.strip_typedefs()
    k = t.code
    if k == gdb.TYPE_CODE_BOOL:
        return {0: "false", 1: "true"}.get(int(v.cast(gdb.lookup_type("unsigned char"))) if t.sizeof == 1 else int(v), TAK_TERBACA)
    if nama == "rune":
        return "'%s'" % chr(int(v))
    if k == gdb.TYPE_CODE_FLT:
        s = str(v)
        return s + ".0" if s.lstrip("-").isdigit() else s
    if k == gdb.TYPE_CODE_ARRAY:
        a, b = t.range()
        return deret(b - a + 1, lambda i: nilai(v[a + i], dalam + 1), dalam, "[", "]")
    if k == gdb.TYPE_CODE_PTR:
        isi = t.target()
        if isi.sizeof == 0 or (isi.name or "").startswith("isi "):
            return "<%s>" % (isi.name or "").replace("isi ", "", 1)
        return nilai(v.dereference(), dalam)
    if k != gdb.TYPE_CODE_STRUCT:
        return str(v)
    f = t.fields()
    if nama == "string":
        n = panjang(v)
        p = int(v["ptr"])
        b = bytes(gdb.selected_inferior().read_memory(p, min(n, BATAS_TEKS))) if n else b""
        return kutip(b, n > BATAS_TEKS)
    if nama.startswith("array<"):
        n = panjang(v)
        return deret(n, lambda i: nilai(v["ptr"][i], dalam + 1), dalam, "[", "]")
    if nama.startswith("dict<"):
        n = panjang(v)
        return deret(n, lambda i: "%s: %s" % (nilai(v["ptr"][i]["kunci"]), nilai(v["ptr"][i]["nilai"], dalam + 1)), dalam, "{", "}")
    if nama.startswith("fn("):
        return "<fungsi>"
    if nama == "nilai bertag":
        g = str(v["golongan"])
        a = {"bool": "benar", "int": "bulat", "float": "pecahan", "rune": "aksara", "string": "teks"}.get(g)
        if a:
            return nilai(v["isi"][a], dalam)
        if g in ("array", "dict"):
            return "<%s, %d>" % (g, panjang(v["isi"]["koleksi"]))
        return {"nil": "nil", "unit": "()"}.get(g, "<%s>" % g)
    if f and f[0].name == "varian" and f[0].type.code == gdb.TYPE_CODE_ENUM:
        n = int(v["varian"])
        cocok = [x.name for x in f[0].type.fields() if x.enumval == n]
        if not cocok:
            return TAK_TERBACA
        ada = len(f) > 1 and any(x.name == cocok[0] for x in f[1].type.fields())
        return cocok[0] + (anggota(v["isi"][cocok[0]], dalam) if ada else "")
    if nama.startswith("("):
        return anggota(v, dalam) if f else "()"
    return nama + (anggota(v, dalam) if f else " {}")


def aman(sym, bingkai):
    try:
        s = nilai(sym.value(bingkai))
        return s if len(s) <= 400 else s[:400] + "…"
    except (gdb.error, ValueError, OverflowError, RuntimeError):
        return TAK_TERBACA


def milik_jrg(b):
    """Tempat bingkai ini di sumber JRG, atau None: runtime, pustaka, dan fungsi buatan kompilator dilewati."""
    f, sal = b.function(), b.find_sal()
    if f is None or sal.symtab is None or sal.line <= 0 or not sal.symtab.filename.endswith(".jrg"):
        return None
    return f, sal


def variabel(b):
    try:
        blok = b.block()
    except RuntimeError:
        return
    while blok is not None:
        for s in blok:
            if s.is_argument or s.is_variable:
                yield s
        if blok.function is not None:
            return
        blok = blok.superblock


def di_kepala(b):
    """0 = badannya sudah jalan; 1 = masih di baris `fn`, badannya di baris lain; 2 = sama, tapi seluruh fungsinya sebaris.
    Di kepala, parameter belum disimpan ke tempatnya: yang terbaca di sana sampah."""
    ada = milik_jrg(b)
    if ada is None or ada[1].line != ada[0].line or b.level() != 0:
        return 0
    blok = b.block()
    while blok.function is None:
        blok = blok.superblock
    baris_nya = [x for x in ada[1].symtab.linetable() if blok.start <= x.pc < blok.end and x.line > 0]
    if any(x.line > ada[0].line for x in baris_nya):
        return 1
    return 2 if b.pc() <= sorted({x.pc for x in baris_nya})[:2][-1] else 0


def isi_bingkai(b):
    f, sal = milik_jrg(b)
    if di_kepala(b):
        return [baris("F", f.name, sal.symtab.fullname(), sal.line)]
    return [baris("F", f.name, sal.symtab.fullname(), sal.line)] + [
        baris("V", int(s.is_argument or s.line == f.line), s.line, s.name, aman(s, b)) for s in variabel(b)]


def bingkai_jrg():
    b, n = gdb.newest_frame(), 0
    while b is not None and n < 100000:
        if milik_jrg(b):
            yield b
        b, n = b.older(), n + 1


def jejak():
    h = []
    for n, b in enumerate(bingkai_jrg()):
        if n == BATAS_BINGKAI:
            return h + [baris("L")]
        h += isi_bingkai(b)
    return h


class Henti(gdb.Breakpoint):
    """`awal` menyimpan jejak per panik; `debug` menuliskan yang memang berakhir sebagai galat program."""
    simpanan, kali = {}, 0

    def stop(self):
        try:
            siapa = int(gdb.parse_and_eval("$" + ARG0.get(gdb.newest_frame().architecture().name(), "rdi")))
            if self.location.endswith("awal"):
                Henti.simpanan[siapa] = jejak()
                return False
            Henti.kali += 1
            isi = Henti.simpanan.pop(siapa, None)
            if Henti.kali <= BATAS_LAPORAN:
                tulis("G")
                lapor.write("".join(jejak() if isi is None else isi))
        except (gdb.error, RuntimeError) as e:
            tulis("X", e)
        return False


def keluar(e):
    if hasattr(e, "exit_code"):
        tulis("E", e.exit_code)
    else:
        try:
            tulis("S", int(gdb.parse_and_eval("$_exitsignal")))
        except (gdb.error, TypeError, ValueError):
            tulis("X", "program berhenti tanpa kode")


for p in ("pagination off", "confirm off", "print thread-events off", "print inferior-events off", "print frame-arguments none"):
    gdb.execute("set " + p)


def siapkan_proses():
    """Setelan untuk program yang dijalankan; sebagian ditolak gdb kalau yang dibuka core dump."""
    for p in ("startup-with-shell off", "disable-randomization off"):
        gdb.execute("set " + p)
    for nama in ("LINES", "COLUMNS", "JRGI_LAPOR", "JRGI_SOKET", "JRGI_DAP"):
        gdb.execute("unset environment " + nama)
    gdb.execute("handle all nostop noprint pass", to_string=True)
    gdb.events.exited.connect(keluar)


def jalankan():
    siapkan_proses()
    Henti("*jrg_henti_awal", internal=True)
    Henti("*jrg_henti_debug", internal=True)
    tulis("M")
    try:
        gdb.execute("run")
    except gdb.error as e:
        tulis("X", e)


class HentiJrg(gdb.Breakpoint):
    """Titik henti yang cuma berlaku di kode JRG: `main` dan nama lain bisa juga milik pustaka C."""
    sekali = habis = False

    def stop(self):
        b = gdb.newest_frame()
        if self.habis or not milik_jrg(b):
            return False
        self.habis = self.sekali
        return True


class Sesi:
    bingkai, sebab, titik = 0, "", {}

    def pilihan(self):
        semua = list(b for _, b in zip(range(self.bingkai + 1), bingkai_jrg()))
        return semua[-1] if semua else None

    def saat_henti(self, e):
        if isinstance(e, gdb.SignalEvent):
            self.sebab = "jeda" if e.stop_signal == "SIGINT" else "sinyal"
        elif isinstance(e, gdb.BreakpointEvent):
            self.sebab = "gagal" if any(x.location == "*jrg_henti_debug" for x in e.breakpoints) else "henti"
        else:
            self.sebab = "langkah"

    def gerak(self, perintah):
        self.bingkai = 0
        gdb.execute(perintah)
        # Langkah yang mendarat di runtime diteruskan sampai kembali ke kode JRG.
        for _ in range(50):
            if not self.jalan() or self.sebab != "langkah" or milik_jrg(gdb.newest_frame()):
                break
            gdb.execute("finish" if any(True for _ in bingkai_jrg()) else "continue")
        if self.jalan() and self.sebab in ("henti", "langkah") and di_kepala(gdb.newest_frame()) == 1:
            sebab = self.sebab
            gdb.execute("next")
            # Langkah ini milik sendiri: alasan berhentinya tetap yang semula.
            if self.sebab == "langkah":
                self.sebab = sebab
        if self.jalan():
            tulis("P", gdb.selected_inferior().pid)
            tulis("H", self.sebab)
            self.tempat()

    def jalan(self):
        return gdb.selected_inferior().pid != 0

    def tempat(self):
        b = self.pilihan()
        tulis("G")
        if b is not None:
            lapor.write("".join(isi_bingkai(b)))

    def henti(self, tempat):
        try:
            t = HentiJrg(tempat)
        except (gdb.error, RuntimeError):
            t = None
        if t is None or not t.is_valid() or t.pending:
            if t is not None and t.is_valid():
                t.delete()
            return tulis("X", "tempat")
        self.titik[t.number] = t
        # Tempat yang benar-benar dipakai: baris kosong digeser gdb ke kode berikutnya.
        try:
            di = [x.source[1] for x in t.locations if x.source]
        except (AttributeError, gdb.error):
            di = []
        tulis("B", t.number, di[0] if di else "")

    def lihat(self, dari, nama, langkah):
        global BATAS_ISI, BATAS_TEKS
        v = self.nilai_di(dari, nama, langkah)
        if isinstance(v, str):
            return tulis("X", v)
        simpan = BATAS_ISI, BATAS_TEKS
        BATAS_ISI, BATAS_TEKS = 200, 4000
        try:
            tulis("N", nilai(v))
        except (gdb.error, ValueError, OverflowError, RuntimeError):
            tulis("N", TAK_TERBACA)
        finally:
            BATAS_ISI, BATAS_TEKS = simpan

    def nilai_di(self, dari, nama, langkah):
        b = self.pilihan()
        v = next(s for s in variabel(b) if s.name == nama and s.line == int(dari)).value(b)
        for p in langkah:
            v = telusuri(v, p[0], p[1:])
            if isinstance(v, str):
                break
        return v

    def anak(self, dari, nama, langkah):
        v = self.nilai_di(dari, nama, langkah)
        if isinstance(v, str):
            return tulis("X", v)
        for n, (jalan, label, x) in enumerate(anak(v)):
            if n == BATAS_ANAK:
                return tulis("C", "", "…", 0, "…")
            try:
                punya = next(anak(x), None) is not None
                isi = nilai(x)
            except (gdb.error, ValueError, OverflowError, RuntimeError):
                punya, isi = False, TAK_TERBACA
            tulis("C", jalan, label, int(punya), isi)

    def kerjakan(self, p):
        if p[0] == "mulai":
            t = HentiJrg("-function main", internal=True)
            t.sekali = True
            HentiGagal("*jrg_henti_debug", internal=True)
            self.gerak("run")
        elif p[0] in ("continue", "next", "step", "finish"):
            self.gerak(p[0])
        elif p[0] == "henti":
            self.henti(p[1])
        elif p[0] == "hapus":
            t = self.titik.pop(int(p[1]), None)
            if t is None:
                return tulis("X", "nomor")
            t.delete()
        elif p[0] == "jejak":
            tulis("G")
            lapor.write("".join(jejak()))
        elif p[0] == "pindah":
            baru = self.bingkai + int(p[1])
            if baru < 0 or sum(1 for _ in zip(range(baru + 1), bingkai_jrg())) <= baru:
                return tulis("X", "ujung")
            self.bingkai = baru
            self.tempat()
        elif p[0] == "tempat":
            self.tempat()
        elif p[0] == "bingkai":
            self.bingkai = int(p[1])
        elif p[0] == "anak":
            self.anak(p[1], p[2], p[3:])
        elif p[0] == "lihat":
            self.lihat(p[1], p[2], p[3:])


class HentiGagal(gdb.Breakpoint):
    def stop(self):
        return True


def anak(v):
    """Isi satu tingkat: (langkah untuk `telusuri`, label, nilai). Aturannya sama dengan `telusuri`; langkah kosong = tidak bisa ditelusuri."""
    t = v.type.strip_typedefs()
    if t.code == gdb.TYPE_CODE_PTR and t.target().sizeof > 0 and not (t.target().name or "").startswith("isi "):
        yield from anak(v.dereference())
        return
    nama = v.type.name or ""
    if nama.startswith("dict<"):
        for i in range(panjang(v)):
            k = v["ptr"][i]["kunci"]
            n = panjang(k)
            b = bytes(gdb.selected_inferior().read_memory(int(k["ptr"]), min(n, BATAS_TEKS))) if n else b""
            s = b.decode("utf-8", "replace")
            utuh = n <= BATAS_TEKS and s.encode() == b and not any(c in s for c in "\t\n\r")
            yield ('"' + s if utuh else ""), kutip(b, n > BATAS_TEKS), v["ptr"][i]["nilai"]
    elif t.code == gdb.TYPE_CODE_ARRAY or nama.startswith("array<"):
        larik = t.code == gdb.TYPE_CODE_ARRAY
        for i in range(t.range()[1] - t.range()[0] + 1 if larik else panjang(v)):
            yield "#%d" % i, "[%d]" % i, (v[i] if larik else v["ptr"][i])
    elif t.code == gdb.TYPE_CODE_STRUCT and nama not in ("string", "nilai bertag") and not nama.startswith("fn("):
        f = t.fields()
        if f and f[0].name == "varian" and f[0].type.code == gdb.TYPE_CODE_ENUM:
            return
        for x in f:
            n = x.name[1:] if nama.startswith("(") else x.name
            yield "." + n, n, v[x.name]


def telusuri(v, jenis, isi):
    """Satu langkah `.nama` atau `[indeks]`; jawaban teks = sebab gagalnya, kalimatnya di `sesi.rs`."""
    t = v.type.strip_typedefs()
    if t.code == gdb.TYPE_CODE_PTR and t.target().sizeof > 0 and not (t.target().name or "").startswith("isi "):
        return telusuri(v.dereference(), jenis, isi)
    nama = v.type.name or ""
    if nama.startswith("dict<"):
        if jenis == "#":
            isi = isi.strip()
        cari = isi.encode()
        for i in range(panjang(v)):
            k = v["ptr"][i]["kunci"]
            n = panjang(k)
            if n == len(cari) and (n == 0 or bytes(gdb.selected_inferior().read_memory(int(k["ptr"]), n)) == cari):
                return v["ptr"][i]["nilai"]
        return "kunci"
    if jenis == "#":
        larik = t.code == gdb.TYPE_CODE_ARRAY
        if not larik and not nama.startswith("array<"):
            return "bukan_larik"
        n = t.range()[1] - t.range()[0] + 1 if larik else panjang(v)
        i = int(isi)
        i = i + n if i < 0 else i
        if not 0 <= i < n:
            return "batas"
        return v[i] if larik else v["ptr"][i]
    if t.code != gdb.TYPE_CODE_STRUCT or nama == "string" or nama.startswith(("array<", "fn(")) or nama == "nilai bertag":
        return "field"
    f = [x.name for x in t.fields()]
    isi = "_" + isi if nama.startswith("(") else isi
    if isi not in f or (f and f[0] == "varian" and t.fields()[0].type.code == gdb.TYPE_CODE_ENUM):
        return "field"
    return v[isi]


def layani():
    siapkan_proses()
    sesi = Sesi()
    gdb.execute("set breakpoint pending off")
    if DAP:
        # Dipakai `dap` untuk menjeda; programnya sendiri tidak menerimanya. `noprint` di gdb berarti juga `nostop`.
        gdb.execute("handle SIGINT stop print nopass", to_string=True)
    for pola in ("*.c", "*.rs", "*.h"):
        gdb.execute("skip -gfi " + pola, to_string=True)
    gdb.events.stop.connect(sesi.saat_henti)
    for l in sambungan.makefile("r", encoding="utf-8", newline="\n"):
        try:
            sesi.kerjakan(l.rstrip("\n").split("\t"))
        except (gdb.error, RuntimeError, ValueError, StopIteration) as e:
            tulis("X", "gdb", e)
        tulis(".")


def bedah_core():
    try:
        isi = jejak()
        tulis("G")
        lapor.write("".join(isi))
    except (gdb.error, RuntimeError) as e:
        tulis("X", e)


def tempat_alamat():
    """Fungsi terdalam di alamat itu, termasuk yang badannya lebur ke pemanggilnya, dan barisnya; yang bukan JRG dilewati."""
    for l in open(os.environ["JRGI_ALAMAT"], encoding="utf-8"):
        a = int(l)
        sal, blok = gdb.find_pc_line(a), gdb.block_for_pc(a)
        while blok is not None and blok.function is None:
            blok = blok.superblock
        if blok is None or sal.symtab is None or sal.line <= 0 or not sal.symtab.filename.endswith(".jrg"):
            continue
        tulis("A", a, blok.function.name, sal.symtab.fullname(), sal.line)


if SOKET:
    layani()
elif "JRGI_ALAMAT" in os.environ:
    tempat_alamat()
elif "JRGI_MATI" in os.environ:
    bedah_core()
else:
    jalankan()
lapor.close()
