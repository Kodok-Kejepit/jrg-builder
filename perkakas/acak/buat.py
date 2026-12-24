"""Pembuat program JRG acak yang bertipe sah. `Pembuat(benih).program()` menjawab pohon baris:
simpul = str (satu pernyataan) atau [kepala, [anak...], penutup]. Benih sama = program sama."""
import random
import re

HURUF = ["a", "b", "zz", "kata", "é", "", "x y", "日本"]
KUNCI = ["k0", "k1", "k2", "k3"]
# Tipe yang dibuat; W = wadah berpenyangga (sumber alias), sisanya skalar.
T_DASAR = ["int", "bool", "string", "float"]
T_WADAH = ["[]int", "[]string", "[][]int", "[]S", "dict<string, int>", "dict<string, []int>"]
T_LAIN = ["S", "K", "P", "Option<int>", "Option<[]int>", "(int, []int)"]
SEMUA = T_DASAR + T_WADAH + T_LAIN
KEPALA = """struct S { pub n: int, pub xs: []int, pub t: string }
struct K { pub s: S, pub d: dict<string, int>, pub o: Option<int>, pub ys: [][]int }
enum P { Daun(int), Isi([]int), Cabang(P, P), Kosong }"""
IMPL = """impl S {
    pub fn tambah(self, v: int) -> S { self.xs = self.xs.push(v)
        self.n = (self.n + v) % 9973
        return self }
    pub fn jumlah(self) -> int { return (self.n + arr::sum(self.xs)) % 9973 }
    pub fn ganti(self, i: int, v: int) -> S { if len(self.xs) > 0 { self.xs[i % len(self.xs)] = v }
        return self }
}
fn p_jumlah(p: P) -> int { return match p { P::Daun(n) => n, P::Isi(xs) => arr::sum(xs), P::Cabang(a, b) => (p_jumlah(a) + p_jumlah(b)) % 9973, P::Kosong => 1 } }
fn p_balik(p: P) -> P { return match p { P::Cabang(a, b) => P::Cabang(p_balik(b), p_balik(a)), P::Isi(xs) => P::Isi(xs.push(7)), x => x } }
fn l_ai(a: []int) -> []int { return a }
fn l_as(a: []string) -> []string { return a }
fn l_aai(a: [][]int) -> [][]int { return a }
fn l_aS(a: []S) -> []S { return a }
fn l_di(a: dict<string, int>) -> dict<string, int> { return a }
fn l_da(a: dict<string, []int>) -> dict<string, []int> { return a }
fn buat_c(n: int, xs: []int) -> fn(int) -> int { var m = n
    var ys = xs
    return |x: int| { m = (m + x) % 9973
        ys = ys.push(m)
        return (m + len(ys) + ys[0]) % 9973 } }
fn dua(xs: []int, v: int) -> ([]int, int) { return (xs.push(v), len(xs)) }
fn isi_w(xs: []int, k: int) -> []int { var i = 0
    var ys = xs
    while i < k { ys = ys.push((i * 7 + k) % 9973)
        if len(ys) > 8 { ys = ys[2:len(ys)] }
        i += 1 }
    return ys }
fn alir(xs: []int, s: S) -> []int { let c = make_chan([]int, 2)
    let q = make_chan(S, 1)
    spawn { var ys = xs
        for i in 0..3 { c <- ys
            ys = ys.push(i) }
        var t = s
        t.xs = t.xs.push(5)
        q <- t }
    var h: []int = []
    for _ in 0..3 { let z = <-c
        h = h.push(len(z)) }
    let u = <-q
    return h.push(u.n).push(len(u.xs)) }
fn pt(s: string) -> string { if len(s) > 24 { return s[0:24] }
    return s }
fn pi(a: []int) -> []int { if len(a) > 10 { return a[0:10] }
    return a }"""


CAMPUR = """
fn campur(k: int) -> dict { EF += 1
    return {"a": [k, k + 1, 7], "n": k, "t": "teks", "d": {"x": [k], "y": 2}} }"""

URUT = """var UA: []int = [1, 2]
var UB: [][]int = [[1, 2], [3]]
var UD: dict<string, []int> = {"x": [1, 2]}
var US: S = S { n: 1, xs: [1, 2], t: "u" }
fn u_a() -> int { UA[0] += 100
    return UA[0] }
fn u_b() -> int { UB[0][0] += 100
    return UB[0][0] }
fn u_d() -> int { UD["x"][0] += 100
    return UD["x"][0] }
fn u_s() -> int { US.xs[0] += 100
    US.n += 1
    return US.xs[0] }
fn pas(a, b) { return (a, b) }"""


class Pembuat:
    def __init__(self, benih, bayang=0.0, urut=0.0):
        self.r = random.Random(benih)
        self.bayang = bayang    # peluang tiap pengikat memakai nama yang sudah terlihat; 0 = keluaran benih lama tetap
        self.urut = urut        # peluang pernyataan `urutan` (dibaca lalu ditulis di ekspresi yang sama); 0 = seperti dulu
        self.no = 0
        self.fungsi = []        # (nama, [tipe param], tipe hasil)
        self.modul = []         # (nama, tipe, bisa ditulis)
        self.lingkup = []       # sama, lokal
        self.closure = []       # (nama, [tipe param], hasil)
        self.murni = 0          # > 0: jangan panggil yang berefek samping
        self.dalam_loop = 0
        self.awal_blok = 0      # nama lokal sebelum ini boleh dibayangi blok sekarang
        # Sebagian besar program membungkus wadah literal dengan `l_*` bertipe slice; sisanya telanjang (`[N]T`).
        self.kalem = self.r.random() < 0.85
        # Sedikit tipe per program: nama yang sama dipakai berulang, dan alias cuma lahir dari sana.
        self.tipe = self.r.sample(T_DASAR, 2) + self.r.sample(T_WADAH, 2) + self.r.sample(T_LAIN, 2)

    def baru(self, awal):
        self.no += 1
        return f"{awal}{self.no}"

    def pengikat(self, awal, kecuali=()):
        """Nama untuk pengikat baru: biasanya segar, dengan `--bayang` sering nama yang sudah terlihat."""
        if self.bayang and self.ada(self.bayang):
            lama = [n for n in self.terlihat() if n not in kecuali]
            if lama:
                return self.r.choice(lama)
        return self.baru(awal)

    def ada(self, p):
        return self.r.random() < p

    def terlihat(self):
        """nama → (tipe, bisa ditulis, tempatnya di `lingkup`); yang dibayangi tidak ikut."""
        h = {n: (t, m, -1) for n, t, m in self.modul}
        h.update({n: (t, m, i) for i, (n, t, m) in enumerate(self.lingkup)})
        return h

    def nama(self, tipe, tulis=False):
        c = [n for n, (t, m, _) in self.terlihat().items() if t == tipe and (m or not tulis)]
        return self.r.choice(c) if c else None

    # ── ekspresi ─────────────────────────────────────────────────────────
    def e(self, t, d=3):
        """Ekspresi bertipe `t`; bulat selalu kecil (yang disimpan lewat `simpan`)."""
        n = self.nama(t)
        if n and self.ada(0.55 if d > 0 else 0.9):
            return n
        if d <= 0:
            return self.literal(t)
        if not self.murni and self.ada(0.18):
            c = [f for f in self.fungsi if f[2] == t]
            if c:
                return self.panggil(self.r.choice(c), d)
        if not self.murni and self.ada(0.25):
            c = [f for f in self.closure if f[2] == t]
            if c:
                return self.panggil(self.r.choice(c), d)
        if self.ada(0.08):
            return f"({self.e('bool', d - 1)} $ {self.e(t, d - 1)} : {self.e(t, d - 1)})"
        return self.bungkus(t, getattr(self, "e_" + self.sandi(t))(d - 1))

    def bungkus(self, t, x):
        return f"l_{self.sandi(t)}({x})" if self.kalem and t in T_WADAH and x[0] in "[{" else x

    @staticmethod
    def sandi(t):
        return {"int": "int", "bool": "bool", "string": "str", "float": "float", "[]int": "ai", "[]string": "as",
                "[][]int": "aai", "[]S": "aS", "dict<string, int>": "di", "dict<string, []int>": "da", "S": "S", "K": "K",
                "P": "P", "Option<int>": "oi", "Option<[]int>": "oa", "(int, []int)": "tup"}[t]

    def panggil(self, f, d):
        return f"{f[0]}({', '.join(self.simpan(t, d - 1) for t in f[1])})"

    def simpan(self, t, d=3):
        """Ekspresi untuk DISIMPAN: ukurannya dibatasi, jadi loop tidak meledak."""
        x = self.e(t, d)
        if t == "int" and not x.isdigit() and not x.isidentifier():
            return f"({x}) % 9973"
        if t == "string" and "+" in x:
            return f"pt({x})"
        return x

    def tanpa_efek(self, f):
        self.murni += 1
        x = f()
        self.murni -= 1
        return x

    def literal(self, t):
        return self.bungkus(t, self.literal_polos(t))

    def literal_polos(self, t):
        r = self.r
        if t == "int": return str(r.randint(0, 99))
        if t == "bool": return r.choice(["true", "false"])
        if t == "string": return '"%s"' % r.choice(HURUF)
        if t == "float": return r.choice(["0.5", "1.0", "2.25", "3.0", "0.1", "100.0"])
        if t == "[]int": return "[%s]" % ", ".join(str(r.randint(0, 99)) for _ in range(r.randint(1, 4)))
        if t == "[]string": return "[%s]" % ", ".join('"%s"' % r.choice(HURUF) for _ in range(r.randint(1, 3)))
        if t == "[][]int": return "[%s]" % ", ".join(self.literal("[]int") for _ in range(r.randint(1, 3)))
        if t == "[]S": return "[%s]" % ", ".join(self.literal("S") for _ in range(r.randint(1, 2)))
        if t == "dict<string, int>": return '{"%s": %d, "z": %d}' % (r.choice(KUNCI), r.randint(0, 99), r.randint(0, 99))
        if t == "dict<string, []int>": return '{"%s": %s}' % (r.choice(KUNCI), self.literal("[]int"))
        if t == "S": return 'S { n: %d, xs: %s, t: "%s" }' % (r.randint(0, 99), self.literal("[]int"), r.choice(HURUF))
        if t == "K": return "K { s: %s, d: %s, o: %s, ys: %s }" % tuple(
            self.literal(x) for x in ("S", "dict<string, int>", "Option<int>", "[][]int"))
        if t == "P": return r.choice(["P::Kosong", "P::Daun(%d)" % r.randint(0, 99), "P::Isi(%s)" % self.literal("[]int")])
        if t == "Option<int>": return "Some(%d)" % r.randint(0, 99)
        if t == "Option<[]int>": return "Some(%s)" % self.literal("[]int")
        return "(%d, %s)" % (r.randint(0, 99), self.literal("[]int"))

    def pilih(self, d, calon):
        return self.r.choice(calon)()

    def idx(self, a):
        """Indeks aman atas nama `a`, kadang sengaja di luar batas."""
        if self.ada(0.04):
            return str(self.r.randint(5, 30))
        return f"{self.tanpa_efek(lambda: self.e('int', 0))} % len({a})" if self.ada(0.6) else self.r.choice(["0", "-1"])

    def e_int(self, d):
        e = self.e
        def indeks():
            a = self.nama("[]int")
            return f"{a}[{self.idx(a)}]" if a else self.literal("int")
        return self.pilih(d, [
            lambda: f"({e('int', d)} {self.r.choice('+-')} {e('int', d)})",
            lambda: f"({e('int', d)} * {e('int', 0)} % 997)",
            lambda: f"({e('int', d)} {self.r.choice('/%')} {self.r.randint(1, 9)})",
            lambda: f"len({e(self.r.choice(T_WADAH + ['string']), d)})",
            lambda: f"arr::sum({e('[]int', d)})", indeks, indeks,
            lambda: f"{e('[]int', d)}.get_or({self.r.randint(0, 5)}, {e('int', d)})",
            lambda: f"{e('S', d)}.n", lambda: f"{e('S', d)}.jumlah()", lambda: f"p_jumlah({e('P', d)})",
            lambda: f"{e('Option<int>', d)}.unwrap_or({e('int', d)})", lambda: f"({e('Option<int>', d)} ?? {e('int', d)})",
            lambda: f"{e('(int, []int)', d)}.0", lambda: f"{e('K', d)}.s.n",
            lambda: self.d_get_or(d),
            lambda: f"{e('[]int', d)}.fold({e('int', 0)}, |a, b| (a * 3 + b) % 997)",
            lambda: f"{e('[]int', d)}.count_if(|v| v > {e('int', 0)})",
            lambda: f"(match ({e('Option<[]int>', d)}) {{ Some(q) => len(q), None => {e('int', d)} }})",
        ])

    def d_get_or(self, d):
        a = self.e("dict<string, int>", d)
        bawaan = self.e("int", d)
        return f'dict::get_or({a}, "{self.r.choice(KUNCI)}", {bawaan})'

    def e_bool(self, d):
        e = self.e
        t = self.r.choice(self.tipe)
        return self.pilih(d, [
            lambda: f"({e('int', d)} {self.r.choice(['<', '<=', '>', '>=', '==', '!='])} {e('int', d)})",
            lambda: f"({e(t, d)} {self.r.choice(['==', '!='])} {e(t, d)})",
            lambda: f"({e('bool', d)} {self.r.choice(['&&', '||'])} {e('bool', d)})",
            lambda: f"!{e('bool', 0)}", lambda: f"({e('[]int', d)} < {e('[]int', d)})",
            lambda: f"{e('[]int', d)}.contains({e('int', d)})",
            lambda: f"({e('string', d)} < {e('string', d)})", lambda: f"{e('Option<int>', d)}.is_some()",
            lambda: f'dict::has({e("dict<string, int>", d)}, "{self.r.choice(KUNCI)}")',
        ])

    def e_str(self, d):
        e = self.e
        t = self.r.choice(self.tipe)
        return self.pilih(d, [
            lambda: f"({e('string', d)} + {e('string', d)})", lambda: f"({e('string', d)} + str({e('int', d)}))",
            lambda: f"pt(str({e(t, d)}))", lambda: f"{e('string', d)}.upper()", lambda: f"{e('string', d)}.reverse()",
            lambda: f'str::join({e("[]string", d)}, "-")', lambda: f"{e('S', d)}.t",
            lambda: f'"""<${{{e("int", 0)}}}|${{{e("[]int", 0)}}}>"""', lambda: f"{e('[]string', d)}.get_or(1, {e('string', 0)})",
        ])

    def e_float(self, d):
        e = self.e
        return self.pilih(d, [
            lambda: f"({e('float', d)} {self.r.choice('+-*')} {e('float', 0)}) % 1000.0", lambda: f"({e('int', d)} as float)",
            lambda: f"({e('float', d)} / 4.0)", lambda: f"math::sqrt(math::abs({e('float', d)}))",
        ])

    def e_ai(self, d):
        e = self.e
        def sisip():
            a = e("[]int", d)
            v = self.simpan("int", d)
            return f"arr::insert({a}, 0, {v})"
        def baris():
            a = self.nama("[][]int")
            return f"{a}[{self.idx(a)}]" if a else self.literal("[]int")
        return self.pilih(d, [
            lambda: f"[{self.simpan('int', d)}, {self.simpan('int', d)}]", lambda: f"{e('[]int', d)}.push({self.simpan('int', d)})",
            lambda: f"pi({e('[]int', d)} + {e('[]int', d)})", lambda: f"({e('[]int', d)} + [{self.simpan('int', d)}])",
            lambda: f"{e('[]int', d)}.map(|v| (v + {e('int', 0)}) % 9973)", lambda: f"{e('[]int', d)}.filter(|v| v % 2 == {self.r.randint(0, 1)})",
            lambda: f"isi_w({e('[]int', d)}, {self.r.randint(0, 12)})", lambda: f"alir({e('[]int', d)}, {e('S', d)})",
            lambda: f"dua({e('[]int', d)}, {self.simpan('int', d)}).0",
            lambda: f"{e('[]int', d)}.reverse()", lambda: f"{e('[]int', d)}.sort()", lambda: f"{e('S', d)}.xs",
            lambda: f"{e('(int, []int)', d)}.1", lambda: f"{e('K', d)}.s.xs", baris, baris, sisip,
            lambda: f"{e('Option<[]int>', d)}.unwrap_or({e('[]int', d)})", lambda: f"arr::unique({e('[]int', d)})",
            lambda: f"dict::values({e('dict<string, int>', d)})", lambda: f"pi(arr::concat({e('[]int', d)}, {e('[]int', d)}))",
            lambda: f"{e('[]int', d)}.sort_by(|a, b| b - a)", lambda: f"{e('[]S', d)}.map(|s| s.n)",
        ])

    def e_as(self, d):
        e = self.e
        if self.ada(0.15):   # nilai bertag: larik campur, dibaca kembali lewat str
            t, u = self.r.choice(self.tipe), self.r.choice(self.tipe)
            return f"[{e(t, 0)}, {e(u, 0)}, nil].map(|v| pt(typeof(v) + str(v)))"
        return self.pilih(d, [
            lambda: f"[{self.simpan('string', d)}, {self.simpan('string', d)}]", lambda: f"{e('[]string', 0)}.push({self.simpan('string', d)})",
            lambda: f"dict::keys({e('dict<string, int>', d)})", lambda: f"{e('[]int', d)}.map(|v| str(v))",
            lambda: f'str::split({e("string", d)}, "a")', lambda: f"{e('[]string', d)}.sort()",
        ])

    def e_aai(self, d):
        e = self.e
        return self.pilih(d, [
            lambda: f"[{e('[]int', d)}, {e('[]int', d)}]", lambda: f"{e('[][]int', 0)}.push({e('[]int', d)})",
            lambda: f"{e('K', d)}.ys", lambda: f"arr::chunks({e('[]int', d)}, 2)", lambda: f"{e('[][]int', d)}.map(|b| b.push(1))",
            lambda: f"{e('[][]int', d)}.sort()", lambda: f"{e('[]S', d)}.map(|s| s.xs)",
        ])

    def e_aS(self, d):
        e = self.e
        return self.pilih(d, [
            lambda: f"[{e('S', d)}, {e('S', d)}]", lambda: f"{e('[]S', 0)}.push({e('S', d)})", lambda: f"[{e('K', d)}.s]",
            lambda: f"{e('[]S', d)}.sort_by_key(|s| s.n)", lambda: f"{e('[]S', d)}.map(|s| s.tambah(1))",
        ])

    def e_di(self, d):
        e = self.e
        def atur():
            a = e("dict<string, int>", d)
            v = self.simpan("int", d)
            return f'dict::set({a}, "{self.r.choice(KUNCI)}", {v})'
        return self.pilih(d, [
            atur, lambda: f"{e('K', d)}.d", lambda: f'{{"{self.r.choice(KUNCI)}": {self.simpan("int", d)}}}',
            lambda: f"dict::merge({e('dict<string, int>', d)}, {e('dict<string, int>', d)})",
            lambda: f'dict::remove({e("dict<string, int>", d)}, "{self.r.choice(KUNCI)}")',
        ])

    def e_da(self, d):
        e = self.e
        return self.pilih(d, [
            lambda: f'{{"{self.r.choice(KUNCI)}": {e("[]int", d)}, "q": {e("[]int", d)}}}',
            lambda: f'dict::remove({e("dict<string, []int>", d)}, "{self.r.choice(KUNCI)}")',
        ])

    def e_S(self, d):
        e = self.e
        def elemen():
            a = self.nama("[]S")
            return f"{a}[{self.idx(a)}]" if a else self.literal("S")
        return self.pilih(d, [
            lambda: f"S {{ n: {self.simpan('int', d)}, xs: {e('[]int', d)}, t: {self.simpan('string', d)} }}",
            lambda: f"S {{ n: {self.simpan('int', d)}, ...{e('S', d)} }}", lambda: f"{e('S', d)}.tambah({self.simpan('int', d)})",
            lambda: f"{e('S', d)}.ganti({self.r.randint(0, 3)}, {self.simpan('int', d)})", lambda: f"{e('K', d)}.s", elemen, elemen,
        ])

    def e_K(self, d):
        e = self.e
        return self.pilih(d, [
            lambda: f"K {{ s: {e('S', d)}, d: {e('dict<string, int>', d)}, o: {e('Option<int>', d)}, ys: {e('[][]int', d)} }}",
            lambda: f"K {{ s: {e('S', d)}, ...{e('K', d)} }}",
        ])

    def e_P(self, d):
        e = self.e
        return self.pilih(d, [
            lambda: f"P::Cabang({e('P', d)}, {e('P', d)})", lambda: f"P::Isi({e('[]int', d)})",
            lambda: f"P::Daun({self.simpan('int', d)})", lambda: f"p_balik({e('P', d)})",
        ])

    def e_oi(self, d):
        e = self.e
        return self.pilih(d, [
            lambda: f"Some({self.simpan('int', d)})", lambda: f"{e('[]int', d)}.first()", lambda: f"{e('K', d)}.o",
            lambda: f"{e('[]int', d)}.get({self.r.randint(0, 6)})", lambda: f"{e('[]int', d)}.find(|v| v > {e('int', 0)})",
            lambda: f'dict::get({e("dict<string, int>", d)}, "{self.r.choice(KUNCI)}")',
            lambda: f"{e('Option<int>', d)}.map(|v| (v * 2) % 9973)",
        ])

    def e_oa(self, d):
        e = self.e
        return self.pilih(d, [
            lambda: f"Some({e('[]int', d)})", lambda: f"{e('[][]int', d)}.last()", lambda: f"{e('[][]int', d)}.get(2)",
            lambda: f'dict::get({e("dict<string, []int>", d)}, "{self.r.choice(KUNCI)}")',
        ])

    def e_tup(self, d):
        return f"({self.simpan('int', d)}, {self.e('[]int', d)})"

    # ── pernyataan ───────────────────────────────────────────────────────
    def blok(self, n, d):
        """Daftar pernyataan di lingkup baru; nama lokalnya hilang di ujungnya."""
        k, c, luar = len(self.lingkup), len(self.closure), self.awal_blok
        self.awal_blok = k
        hasil = []
        for _ in range(n):
            hasil += self.p(d)
        del self.lingkup[k:], self.closure[c:]
        self.awal_blok = luar
        return hasil

    def deklarasi(self):
        t = self.r.choice(self.tipe)
        x = self.simpan(t, 3)
        n = self.pengikat("v")
        lama = [m for m, (_, _, i) in self.terlihat().items() if i < self.awal_blok]
        if lama and self.ada(0.2):
            n = self.r.choice(lama)     # membayangi nama luar, biasanya dengan tipe lain
        tulis = self.ada(0.75)
        self.lingkup.append((n, t, tulis))
        anot = f": {t}" if self.ada(0.6) else ""
        return [f"{'var' if tulis else 'let'} {n}{anot} = {x}"]

    def tugas(self):
        """Penugasan ke tempat yang sudah ada, termasuk jalur bersarang."""
        t = self.r.choice(self.tipe)
        n = self.nama(t, tulis=True)
        if not n:
            return self.deklarasi()
        bentuk = [f"{n} = {self.simpan(t)}"]
        isi = lambda: self.simpan("int", 2)
        if t == "int": bentuk = [f"{n} = {self.simpan(t)}", f"{n} += {self.e('int', 1)}\n{n} = {n} % 9973"]
        if t == "string": bentuk.append(f"{n} = pt({n} + {self.e('string', 2)})")
        if t == "[]int": bentuk += [f"if len({n}) > 0 {{ {n}[{self.idx(n)}] = {isi()} }}", f"{n} = {n}.push({isi()})",
                                    f"{n} += [{isi()}]", f"if len({n}) > 1 {{ {n} = arr::pop({n})[0] }}"]
        if t == "[][]int": bentuk += [f"if len({n}) > 0 {{ {n}[{self.idx(n)}] = {self.e('[]int', 2)} }}",
                                      f"if len({n}) > 0 && len({n}[0]) > 0 {{ {n}[0][0] = {isi()} }}",
                                      f"if len({n}) > 0 {{ {n}[0] = {n}[0].push({isi()}) }}"]
        if t == "[]S": bentuk += [f"if len({n}) > 0 {{ {n}[0].n = {isi()} }}", f"if len({n}) > 0 {{ {n}[0].xs = {n}[0].xs.push({isi()}) }}",
                                  f"if len({n}) > 0 {{ {n}[{self.idx(n)}] = {self.e('S', 2)} }}"]
        if t == "S": bentuk += [f"{n}.xs = {n}.xs.push({isi()})", f"{n}.n = {isi()}", f"{n} = {n}.tambah({isi()})",
                                f"if len({n}.xs) > 0 {{ {n}.xs[0] = {isi()} }}", f"{n}.xs = {self.e('[]int', 2)}"]
        if t == "K": bentuk += [f"{n}.s.xs = {n}.s.xs.push({isi()})", f"{n}.s = {self.e('S', 2)}", f'{n}.d["k1"] = {isi()}',
                                f"{n}.ys = {n}.ys.push({self.e('[]int', 2)})", f"if len({n}.ys) > 0 {{ {n}.ys[0] = {self.e('[]int', 2)} }}"]
        if t == "dict<string, int>": bentuk += [f'{n}["{self.r.choice(KUNCI)}"] = {isi()}', f'{n} = dict::set({n}, "k2", {self.r.randint(0, 9)})']
        if t == "dict<string, []int>": bentuk += [f'{n}["{self.r.choice(KUNCI)}"] = {self.e("[]int", 2)}',
                                                  f'if dict::has({n}, "q") {{ {n}["q"] = {n}["q"].push({isi()}) }}']
        if t == "(int, []int)": bentuk += [f"{n}.0 = {isi()}", f"{n}.1 = {self.e('[]int', 2)}"]
        return self.r.choice(bentuk).split("\n")

    def bertag(self):
        """`var` yang berganti jenis, dan dict campur yang ditulisi lalu dibaca."""
        n = self.baru("b")
        t, u = self.r.choice(self.tipe), self.r.choice(self.tipe)
        if self.ada(0.5):
            h = [f"var {n} = nil", f"{n} = {self.e(t, 1)}", f"wok({n})", f"if {self.e('bool', 1)} {{ {n} = {self.e(u, 1)} }}", f"wok(typeof({n}), {n})"]
        else:
            h = [f'var {n} = {{"a": {self.e(t, 1)}, "b": {self.e(u, 1)}}}', f'{n}["c"] = {self.e(t, 1)}', f"let {n}s = {n}",
                 f'{n}["a"] = {self.e(u, 1)}', f'wok({n}, {n}s, {n}["b"] == {n}s["b"])']
        return h

    def bongkar(self):
        """`x, n = f(x, ..)` memindahkan x; salinannya tidak boleh ikut berubah."""
        x, k = self.nama("[]int", tulis=True), self.baru("k")
        if not x:
            return self.deklarasi()
        s, n = self.baru("w"), self.baru("w")
        h = [f"let {k} = {x}", f"var {n} = 0", f"{x}, {n} = dua({x}, {self.simpan('int', 1)})", f"{x} = pi({x})", f"wok({k}, {x}, {n})"]
        if self.ada(0.4):
            h += [f"let {s} = buat_c({n}, {k})", f"wok({s}(1), {s}({n}), {k})"]
        self.lingkup.append((k, "[]int", False))
        return h

    def terbungkus(self, m, d):
        """`m` di dalam bungkus acak yang masih menunjuk penyangganya."""
        if d <= 0:
            return m
        x = self.terbungkus(m, d - 1)
        x = f"({x})" if x[0] == "{" else x      # `{ {"x": 1} }` bukan blok berisi dict
        return self.r.choice([f"[{x}]", f"({x}, 1)", f"Some({x})", f"(EF >= 0 $ {x} : {x})", f"{{ {x} }}", f'{{"x": {x}}}',
                              f"[{x}].last()", f"[{x}][0]", f"[{x}, {x}][0:1]", f"dict::values({{\"y\": {x}}})", f"[{x}].map(|v| v)",
                              f"(if EF >= 0 {{ {x} }} else {{ {x} }})", f'[({x}, 1), "z"]', f'{{"p": Some({x}), "q": 1}}', x])

    def urutan(self):
        """Nilai yang sudah dibaca tidak boleh ikut berubah saat ekspresi sesudahnya menulis asalnya (#1573, #1564)."""
        if self.ada(0.25):
            n = self.baru("b")
            awal = self.r.choice(['{"a": 1, "b": 2}', '{"a": 1, "b": "t"}', '{"a": {"p": 1, "q": "r"}, "b": [1, 2]}'])
            kanan = lambda: self.r.choice([n, f"len({n})", f'{n}["a"]', f"[{n}]", f"({n}, 1)", f"dict::keys({n})"])
            return [f"var {n} = {awal}"] + [f'{n}["{self.r.choice("abcz")}"] = {kanan()}' for _ in range(2)] + [f"wok({n}, len({n}))"]
        if self.ada(0.2):       # dikotakkan, dibuka, lalu ditulis (#1574)
            b, k, v = self.baru("b"), self.baru("k"), self.r.randint(1, 99)
            t, asal, tulis, efek = self.r.choice([("S", "US", ".xs[0]", "u_s()"), ("([]int, int)", "(UA, 1)", ".0[0]", "u_a()"),
                                                  ("K", 'K { s: US, d: {"k": 1}, o: None, ys: UB }', ".ys[0][0]", "u_b()")])
            return [f'let {b} = [{asal}, "z"]', f"wok({efek}, {b})", f"var {k}: {t} = {b}[0]", f"{k}{tulis} = {v}", f"wok({b}, {k})"]
        m, w = self.r.choice([("UA", "u_a()"), ("UB", "u_b()"), ("UD", "u_d()"), ("US", "u_s()"), ("US.xs", "u_s()")])
        kepala = []
        if m == "UA" and self.ada(0.4):
            m, w = self.baru("u"), self.baru("c")
            kepala = [f"var {m} = l_ai([1, 2])", f"let {w} = || {{ {m}[0] += 100\n{m}[0] }}"]
            w += "()"
        x, y = (self.terbungkus(m, self.r.randint(0, 2)) for _ in range(2))
        return kepala + [self.r.choice([
            f"wok(({x}, {w}))", f"wok(pas({x}, {w}))", f"wok([{x}] == [{x}], ({y}, {w}, {x}))", f"wok(({w}, {x}, {w}, {y}))",
            f'wok({{"a": pas({x}, {w}), "b": pas({y}, {w})}})', f"wok(str({x}) + str({w}) + str({y}))",
            f"let {self.baru('u')} = (Some({x}), {w})", f"wok(({m}, {w}).0 == {m}, ({x}, {w}))"])]

    def cetak(self):
        t = self.r.choice(self.tipe)
        return [f"wok({', '.join(self.e(x, 2) for x in self.r.choices([t] + T_DASAR, k=self.r.randint(1, 2)))})"]

    def berefek(self):
        """Jalur bertingkat atas PANGGILAN ber-dict campur (#1553): panggilannya harus jalan sekali."""
        c = f"campur({self.r.randint(0, 9)})"
        x = self.r.choice([f'{c}["a"][1]', f'{c}["n"]', f'{c}["t"]', f'{c}["d"]["y"]', f'{c}["d"]["x"][0]', f'dict::get({c}, "n")',
                           f'dict::has({c}, "a")', f'len({c}["a"])', f'{c}["a"][0:2]', f'typeof({c}["t"])'])
        return [f"wok({x}, EF)"]

    def cetak_nama(self):
        semua = list(self.terlihat())
        return [f"wok({', '.join(self.r.sample(semua, min(3, len(semua))))})"] if semua else []

    def cabang(self, d):
        c = self.e("bool", 2)
        isi = self.blok(self.r.randint(1, 3), d - 1)
        if self.ada(0.5):
            return [[f"if ({c}) {{", isi, ("} else {", self.blok(self.r.randint(1, 2), d - 1)), "}"]]
        return [[f"if ({c}) {{", isi, "}"]]

    def loop(self, d):
        if self.dalam_loop >= 2:
            return self.tugas()
        self.dalam_loop += 1
        k = len(self.lingkup)
        i = self.pengikat("i")
        b = self.r.random()
        if b < 0.4:
            kepala = f"for {i} in 0..{self.r.randint(1, 5)} {{"
            self.lingkup.append((i, "int", False))
        elif b < 0.8:
            t, el = self.r.choice([("[]int", "int"), ("[][]int", "[]int"), ("[]S", "S"), ("[]string", "string")])
            x = self.pengikat("x", (i,))
            sumber = self.e(t, 1)
            kepala = f"for {i}, {x} in ({sumber}) {{"
            self.lingkup += [(i, "int", False), (x, el, True)]
        else:
            t = self.e("dict<string, int>", 1)
            x = self.pengikat("x", (i,))
            kepala = f"for {i}, {x} in ({t}) {{"
            self.lingkup += [(i, "string", False), (x, "int", True)]
        isi = self.blok(self.r.randint(1, 4), d - 1)
        if self.ada(0.2):
            isi.insert(self.r.randint(0, len(isi)), f"if ({i} == {self.e('int' if b < 0.8 else 'string', 0)}) {{ {self.r.choice(['break', 'continue'])} }}")
        del self.lingkup[k:]
        self.dalam_loop -= 1
        return [[kepala, isi, "}"]]

    def cocok(self, d):
        """`match` yang mengikat payload berpenyangga lalu menulisinya."""
        if self.ada(0.5):
            q = self.pengikat("q")
            kepala = f"match ({self.e('Option<[]int>', 2)}) {{ Some({q}) => {{"
            self.lingkup.append((q, "[]int", True))
            isi = self.blok(2, d - 1)
            self.lingkup.pop()
            return [[kepala, isi, "}, None => {} }"]]
        q = self.pengikat("q")
        kepala = f"match ({self.e('P', 2)}) {{ P::Isi({q}) => {{"
        self.lingkup.append((q, "[]int", True))
        isi = self.blok(2, d - 1)
        self.lingkup.pop()
        return [[kepala, isi, "}, P::Cabang(ka, _) => { wok(ka) }, _ => {} }"]]

    def buat_closure(self, d):
        n = self.baru("c")
        t, hasil = self.r.choice(["int", "[]int", "S"]), self.r.choice(["int", "[]int", "string", "S"])
        x = self.pengikat("a")
        k, lama = len(self.lingkup), self.dalam_loop
        luar, self.closure = self.closure, []   # tidak memanggil closure lain: kedalamannya terbatas
        self.lingkup.append((x, t, True))
        self.dalam_loop = 1
        isi = [s for _ in range(self.r.randint(0, 2)) for s in self.tugas()]
        isi.append(f"return {self.simpan(hasil, 2)}")
        self.dalam_loop = lama
        del self.lingkup[k:]
        self.closure = luar + [(n, [t], hasil)]
        return [[f"let {n} = {'move ' if self.ada(0.2) else ''}|{x}: {t}| {{", isi, "}"]]

    def p(self, d):
        if self.urut and self.ada(self.urut):
            return self.urutan()
        b = self.r.random()
        if b < 0.25: return self.deklarasi()
        if b < 0.52: return self.tugas()
        if b < 0.53: return self.berefek()
        if b < 0.55: return self.bertag()
        if b < 0.58: return self.bongkar()
        if b < 0.70: return self.cetak()
        if d > 0:
            if b < 0.78: return self.cabang(d)
            if b < 0.88: return self.loop(d)
            if b < 0.92: return self.cocok(d)
            if b < 0.96 and not self.dalam_loop: return self.buat_closure(d)
        if b < 0.98: return [f"defer wok(\"tunda\", {self.e(self.r.choice(self.tipe), 1)})"]
        return self.cetak_nama()

    # ── program ──────────────────────────────────────────────────────────
    def buat_fungsi(self):
        n, hasil = self.baru("f"), self.r.choice(self.tipe)
        par = []
        for _ in range(self.r.randint(0, 3)):
            par.append((self.pengikat("p", [a for a, _, _ in par]), self.r.choice(self.tipe), True))
        self.lingkup, self.closure = list(par), []
        k = self.r.randint(2, 6)
        isi = []
        for _ in range(k):
            isi += self.p(2)
        isi.append(f"return {self.simpan(hasil)}")
        self.lingkup, self.closure = [], []
        tanda = ", ".join(f"{a}: {t}" for a, t, _ in par)
        self.fungsi.append((n, [t for _, t, _ in par], hasil))
        return [f"fn {n}({tanda}) -> {hasil} {{", isi, "}"]

    def program(self):
        # Sebagian program menghitung tiap panggilan `l_*`: argumen yang dievaluasi dua kali terlihat walau tak mencetak.
        self.efek = self.ada(0.4)
        impl = re.sub(r"^(fn l_\w+\(.*\{) return a \}", r"\1 EF += 1\n    return a }", IMPL, flags=re.M) if self.efek else IMPL
        pohon = ["package main", KEPALA, impl + CAMPUR, "var EF = 0"]
        if self.urut:
            pohon.append(URUT)
        for _ in range(self.r.randint(2, 5)):
            t = self.r.choice(self.tipe)
            n = self.baru("G")
            pohon.append(f"var {n}: {t} = {self.literal(t)}")
            self.modul.append((n, t, True))
        for _ in range(self.r.randint(2, 6)):
            pohon.append(self.buat_fungsi())
        isi = []
        self.lingkup, self.closure = [], []
        for f in self.fungsi:
            if self.ada(0.3):
                isi.append(f"match tangkap(|| {self.panggil(f, 1)}) {{ Ok(h) => {{ wok(h) }}, Err(g) => {{ wok(\"galat\", g.pesan) }} }}")
            else:
                isi.append(f"wok(\"{f[0]}\", {self.panggil(f, 1)})")
            isi += self.p(1)
        isi.append("wok(%s)" % ", ".join(n for n, _, _ in self.modul))
        isi.append("wok(\"efek\", EF)")
        pohon.append(["pub fn main() {", isi, "}"])
        return pohon


def tulis(pohon, lekuk=0):
    b = []
    for s in pohon:
        if isinstance(s, str):
            b.append("    " * lekuk + s)
        else:
            b.append("    " * lekuk + s[0])
            b.append(tulis(s[1], lekuk + 1))
            for tengah in s[2:-1]:                      # `} else {` dan isinya
                b.append("    " * lekuk + tengah[0])
                b.append(tulis(tengah[1], lekuk + 1))
            b.append("    " * lekuk + s[-1])
    return "\n".join(x for x in b if x)
