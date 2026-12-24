# src/jrgi/gdb_jejak.py — dijalankan di dalam gdb oleh `jrgi jalan`: jejak dan variabel saat program JRG gagal.
# Hasilnya baris bertab di berkas $JRGI_LAPOR; penyaringan dan bentuk akhirnya di `jalan.rs`.
import os
import gdb

BATAS_BINGKAI, BATAS_ISI, BATAS_TEKS, BATAS_LAPORAN = 40, 10, 120, 5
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


def jejak():
    h, b, n, semua = [], gdb.newest_frame(), 0, 0
    while b is not None and semua < 100000:
        semua += 1
        sal = b.find_sal()
        f = b.function()
        if f is not None and sal.symtab is not None and sal.line > 0 and sal.symtab.filename.endswith(".jrg"):
            n += 1
            if n > BATAS_BINGKAI:
                h.append(baris("L"))
                break
            h.append(baris("F", f.name, sal.symtab.fullname(), sal.line))
            try:
                blok = b.block()
            except RuntimeError:
                blok = None
            while blok is not None:
                for s in blok:
                    if s.is_argument or s.is_variable:
                        h.append(baris("V", int(s.is_argument or s.line == f.line), s.line, s.name, aman(s, b)))
                if blok.function is not None:
                    break
                blok = blok.superblock
        b = b.older()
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


for p in ("pagination off", "confirm off", "startup-with-shell off", "disable-randomization off", "print thread-events off",
          "print inferior-events off", "breakpoint pending on", "print frame-arguments none"):
    gdb.execute("set " + p)
for nama in ("LINES", "COLUMNS", "JRGI_LAPOR"):
    gdb.execute("unset environment " + nama)
gdb.execute("handle all nostop noprint pass", to_string=True)
gdb.events.exited.connect(keluar)
Henti("*jrg_henti_awal", internal=True)
Henti("*jrg_henti_debug", internal=True)
tulis("M")
try:
    gdb.execute("run", to_string=False)
except gdb.error as e:
    tulis("X", e)
try:
    s = gdb.parse_and_eval("$_exitsignal")
    if s.type.code != gdb.TYPE_CODE_VOID:
        tulis("S", int(s))
except gdb.error:
    pass
lapor.close()
