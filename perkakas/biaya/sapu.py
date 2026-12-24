#!/usr/bin/env python3
"""Sapuan biaya: tiap operasi koleksi dan `std/` diukur di n dan 4n (waktu per panggilan, memori yang tertinggal per
panggilan). Linear = 4x, n log n = ±5x, kuadrat = 16x. Satu program per kelompok. Pakai:
  sapu.py [--n 2000] [--vm] [--jrgc PATH] [--hanya KATA] [--semua] [--kerja 3]"""
import resource
import argparse, os, re, shutil, signal, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

# Biner yang crash di sini temuan, bukan kejutan: batas 1 (bukan 0) membuat kernel tidak memanggil systemd-coredump.
resource.setrlimit(resource.RLIMIT_CORE, (1, 1))

AKAR = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PUSTAKA = ["-I", AKAR + "/stdlib"]   # modul dari pohon ini, bukan yang tertanam di biner
# Bahan yang dibangun sekali per ukuran; tiap operasi menerimanya sebagai parameter.
BAHAN = {
    "a": ("[]int", "bikin_a(n, 7)"), "b": ("[]int", "bikin_a(n, 11)"), "u": ("[]int", "bikin_u(n)"),
    "s": ("string", 'str::repeat("ab, cd ", n / 7 + 1)'), "k": ("[]string", 'bikin_u(n).map(|i| "k" + str(i * 7919 % 100003))'),
    "d": ("dict<string, int>", "bikin_d(n)"), "p": ("[]P", "bikin_a(n, 5).map(|v| P { n: v, t: str(v) })"),
    "f": ("[]float", "bikin_a(n, 3).map(|v| (v as float) / 7.0)"),
}
KEPALA = """struct P { pub n: int, pub t: string }
fn bikin_a(n: int, benih: int) -> []int { var a: []int = []
    var h = benih
    for _ in 0..n { h = (h * 1103515 + 12345) % 2147483648
        a = a.push(h) }
    return a }
fn bikin_u(n: int) -> []int { var a: []int = []
    for i in 0..n { a = a.push(i) }
    return a }
fn bikin_d(n: int) -> dict<string, int> { var d: dict<string, int> = dict::new()
    for i in 0..n { d["k" + str(i)] = i }
    return d }
fn rss() -> int { return (fs::read("/proc/self/statm").split(" ")[1] as int) * 4 }
"""
K = {}   # kelompok -> [(nama, ekspresi atau blok)]
K["arr"] = """a.sort()|a.sort_desc()|a.sort_by(|x, y| x - y)|p.sort_by(|x, y| x.n - y.n)|a.sort_by_key(|x| x)|p.sort_by_key(|x| x.n)
a.unique()|a.dedup()|arr::union(a, b)|arr::intersect(a, b)|arr::difference(a, b)|a.reverse()|a.rotate(5)|a.shuffle()
a.map(|x| x + 1)|a.filter(|x| x % 2 == 0)|a.fold(0, |x, y| (x + y) % 1009)|a.group_by(|x| x % 100)|a.group_by(|x| x)|a.partition(|x| x % 2 == 0)
a.flat_map(|x| [x, x])|arr::flatten([a, b])|a.chunks(10)|a.windows(3)|a.zip(b)|a.zip_with(b, |x, y| x + y)|a.enumerate()
a.contains(-1)|a.index_of(-1)|a.find(|x| x < 0)|a.count_if(|x| x > 5)|a.min_by(|x| x)|a.max()|a.sum()|a.join(",")|a.insert(0, 1)|a.remove(0)
a.push(1)|arr::concat(a, b)|arr::pop(a)|a.take(9)|a.skip(9)|a.swap(0, 1)|u.binary_search(5)|arr::fill(len(a), 0)|arr::repeat([1], len(a))
f.sort()|arr::median(f)|arr::mean(f)|arr::std_dev(f)|k.sort()|k.unique()|k.join(",")|a == b|a < b|str(a)|arr::sample(a, 50)""".replace("\n", "|")
K["str"] = """s.upper()|s.lower()|s.title()|s.capitalize()|s.swap_case()|s.reverse()|s.split(",")|s.split("")|s.lines()|s.words()|s.trim()
s.chars()|s.bytes()|s.replace("a", "bbb")|s.find("zz")|s.contains("zz")|s.count("a")|s.index_of("zz")|s.substr(5, 50)|str::slice(s, 5, len(s))
str::pad_left(s, len(s) * 2, " ")|str::center(s, len(s) * 2, " ")|str::snake_case(s)|str::camel_case(s)|str::is_alpha(s)|str::byte_len(s)|s + s|s == s + "x"
crypto::sha256(s)|crypto::base64_encode(s)|re::find_all("c.", s)|re::replace_all("c.", s, "x")|url::query_build({"q": s})""".replace("\n", "|")
K["dict"] = """dict::keys(d)|dict::values(d)|dict::items(d)|dict::merge(d, d)|dict::set(d, "zz", 1)|dict::remove(d, "k1")|dict::has(d, "k1")|dict::get_or(d, "k1", 0)
dict::from_pairs(dict::items(d))|d == d|str(d)|json::stringify(d)|json::parse(json::stringify(d))|json::parse(json::stringify(p))|json::stringify(a)
toml::stringify(d)|toml::parse(toml::stringify(d).unwrap())""".replace("\n", "|")
# Tumbuh dan habis: blok pernyataan yang meninggalkan hasil di `h`; n = len(a).
K["loop"] = [("tumbuh a+[x]", "var h: []int = []\nfor _, x in a { h = h + [x] }"), ("tumbuh s+", 'var h = ""\nfor _, x in a { h = h + "x" }'),
    ("tumbuh d[k]", "var h: dict<string, int> = dict::new()\nfor _, x in a { h[str(x)] = x }"),
    ("tulis a[i]", "var h = a\nfor i in 0..len(h) { h[i] = h[i] + 1 }"), ("habis pop", "var h = a\nwhile len(h) > 0 { h = arr::pop(h)[0] }"),
    ("field tumbuh", 'var h = P { n: 0, t: "" }\nfor _, x in a { h.t = h.t + "y" }'),
    ("larik dalam dict", 'var h: dict<string, []int> = {"q": [0]}\nfor _, x in a { h["q"] = h["q"].push(x) }'),
    ("s[i] semua", "var h = 0\nfor i in 0..len(s) { if s[i] == 'a' { h += 1 } }"), ("for rune", "var h = 0\nfor _, c in s { if c == 'a' { h += 1 } }"),
    ("dict iterasi", "var h = 0\nfor _, v in d { h = (h + v) % 1009 }"), ("channel", "let c = make_chan(int, 8)\nspawn { for _, x in a { c <- x } }\nvar h = 0\nfor _ in 0..len(a) { h = (h + <-c) % 1009 }")]
for _k in ("arr", "str", "dict"):   # `|` pemisah tidak diapit spasi atau kurung; `|x| ` milik closure
    K[_k] = re.split(r"(?<![( ])\|(?! )", K[_k])
S = lambda modul, ops: [(e if isinstance(e, tuple) else (e, e)) + (modul,) for e in ops]
K["std-wadah"] = S("set", ["set::from(a)", "set::from(a).union(set::from(b))", "set::from(a).to_array()"]) \
    + S("queue", [("queue putar", "var h = queue::from(a)\nfor _, x in a { h = h.push(x)\nh = h.rest() }")]) \
    + S("deque", [("deque depan", "var h: deque::Deque<int> = deque::new()\nfor _, x in a { h = h.push_front(x) }\nfor _, x in a { h = h.rest_back() }")]) \
    + S("heap", ["heap::from(a).to_sorted_array()"]) \
    + S("lru", [("lru taruh", "var h = lru::baru(100)\nfor _, x in k { h = lru::taruh(h, x, 1) }")]) \
    + S("trie", [("trie isi", "var h = trie::baru()\nfor _, x in k { h = h.pasang(x, 1) }")]) \
    + S("bitset", ["bitset::dari(len(u), u)", "bitset::dari(len(u), u).indeks()"]) \
    + S("rentang", ["rentang::himpunan(u.map(|i| rentang::baru(i * 3, i * 3 + 1)))"])
K["std-teks"] = S("csv", ['csv::parse(str::repeat("a,\\"b\\",c\\n", len(a) / 8))', 'csv::format(a.map(|x| [str(x), "b"]))']) \
    + S("yaml", ["yaml::tulis(d)", "yaml::baca(yaml::tulis(d))"]) \
    + S("markdown", ['markdown::ke_html(str::repeat("# j\\n\\nkata *tebal* `x`\\n\\n- satu\\n- dua\\n\\n", len(a) / 40))']) \
    + S("diff", ["diff::daftar(k, k.map(|x| x))"]) + S("templat", ['templat::isi(str::repeat("x {{q}} ", len(a) / 8), {"q": "1"})']) \
    + S("urut_alami", ["urut_alami::urut(k)"]) + S("glob", ['glob::saring("k*1", k)']) + S("ini", ["ini::stringify({\"b\": d})"]) \
    + S("shlex", ['shlex::split(str::repeat("a \'b c\' ", len(a) / 8))']) + S("bungkus", ["bungkus::teks(s, 40)"]) \
    + S("base32", ["base32::encode(s)"]) + S("ejaan", ["ejaan::slug(s)", "ejaan::judul(s)"]) \
    + S("teks", ["teks::dari(a).unik()", "teks::dari(s).balik()"]) + S("tabel", [("tabel baris", 'var g = tabel::baru(["q", "w"])\nfor _, x in k { g = g.baris_baru([x, "1"]) }\nlet h = g.teks()')])
K["std-angka"] = S("statistik", ["statistik::modus(a)", "statistik::kuartil(f)", "statistik::korelasi(f, f)", "statistik::skor_z(f)"]) \
    + S("iterator", ["iterator::tally(a)", "iterator::group_by(a, |x| x)", "iterator::scan(a, |x, y| (x + y) % 1009, 0)", "iterator::window(a, 3)", "iterator::chunk(a, 10)"]) \
    + S("mirip", ['mirip::saran("k77", k, 3)']) + S("acak", ["acak::baru(1).kocok(a)"]) \
    + S("graf", [("graf rantai+bfs", 'var g = graf::baru()\nfor _, i in u { g = graf::sisi(g, "s" + str(i), "s" + str(i + 1), 1) }\nlet h = graf::bfs(g, "s0")')]) \
    + S("hitung", ['hitung::hitung(str::repeat("1+", len(a) / 2) + "1", {"x": 1})'])


def susun(ops):
    """Teks program dan nomor operasi per baris (untuk menuduh operasi yang ditolak kompilator)."""
    modul = sorted({o[2] for _, o in ops if len(o) > 2})
    kepala = "package main\n" + "".join(f'import "{m}"\n' for m in modul) + KEPALA
    baris, milik = kepala.splitlines(), {}
    def tambah(teks, i=None):
        for b in teks.splitlines():
            baris.append(b)
            milik[len(baris)] = i
    par = ", ".join(f"{x}: {t}" for x, (t, _) in BAHAN.items())
    for i, o in ops:
        blok = o[1] if "\n" in o[1] else f"let h = {o[1]}"
        tambah(f"fn o{i}(r: int, {par}) -> float {{\nlet t = time::now_ms()\nfor _ in 0..r {{\n{blok}\nif r < 0 {{ wok(h) }}\n}}\n"
               "return (time::now_ms() - t) as float\n}\n", i)
        # `r` digandakan sampai terukur (>= 12 ms); lalu dua putaran sama besar: selisih RSS keduanya = yang tertinggal.
        tambah(f"fn u{i}(n: int) -> (float, float) {{\n" + "\n".join(f"let {x} = {e}" for x, (_, e) in BAHAN.items()) +
               f"\nvar r = 1\nvar w = o{i}(r, {', '.join(BAHAN)})\nwhile w < 12.0 && r < 4000 {{ r = r * 2\nw = o{i}(r, {', '.join(BAHAN)}) }}\n"
               f"let m = rss()\nif w < 400.0 {{ let w2 = o{i}(r, {', '.join(BAHAN)})\nif w2 < w {{ w = w2 }} }}\n"
               "return (w / (r as float), ((rss() - m) as float) / (r as float))\n}\n", i)
    tambah("pub fn main() {\nlet n = N_AWAL")
    for i, _ in ops:
        tambah(f'wok("MULAI", {i})\nlet x{i} = u{i}(n)\nif x{i}.0 > 1500.0 {{ wok("LAMA", {i}, x{i}.0) }} else {{ let y{i} = u{i}(n * 4)\n'
               f'wok("HASIL", {i}, x{i}.0, y{i}.0, x{i}.1, y{i}.1) }}', i)
    tambah("}")
    return "\n".join(baris) + "\n", milik


def jalan(argv, d, detik):
    p = subprocess.Popen(["sh", "-c", 'ulimit -v 6000000; exec "$@"', "x", *argv], cwd=d, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                         errors="replace", start_new_session=True, env=dict(os.environ, JRG_SOPAN="1", JRG_BAHASA="id", JRG_STDOUT="baris"))
    try:
        o, e = p.communicate(timeout=detik)
        return p.returncode, o, e
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)
        o, e = p.communicate()
        return "WAKTU", o or "", e or ""


def kelompok(nama, o):
    """[(nama op, keterangan, waktu n, waktu 4n, sisa KB n, sisa KB 4n)]"""
    ops = [(i, x if isinstance(x, tuple) else (x, x)) for i, x in enumerate(K[nama]) if o.hanya in (x if isinstance(x, str) else x[0]) or o.hanya == nama]
    label, hasil, d = {i: x[0] for i, x in ops}, [], tempfile.mkdtemp(prefix="biaya_")
    try:
        while ops:
            src, milik = susun(ops)
            open(d + "/p.jrg", "w").write(src.replace("N_AWAL", str(o.n)))
            if o.vm:
                kode, out, err = jalan([o.jrgc, "p.jrg", "--vm", *PUSTAKA], d, o.tenggat)
            else:
                kode, out, err = jalan([o.jrgc, "p.jrg", "--emit-llvm", "--no-run", "-o", "./p.elf", *PUSTAKA], d, 120)
                if kode == 0:
                    kode, out, err = jalan(["./p.elf"], d, o.tenggat)
            selesai, terakhir = set(), None
            for b in out.splitlines():
                k = b.split()
                if k[:1] == ["MULAI"]:
                    terakhir = int(k[1])
                elif k[:1] in (["HASIL"], ["LAMA"]):
                    selesai.add(int(k[1]))
                    hasil.append((label[int(k[1])], "", *map(float, k[2:])) if k[0] == "HASIL" else
                                 (label[int(k[1])], f"sudah {float(k[2]):.0f} ms di n", 0, 0, 0, 0))
            if kode == 0:
                break
            salah = {milik.get(int(x)) for x in re.findall(r"p\.jrg:(\d+):", err)} - {None} if terakhir is None else {terakhir}
            if not salah:
                hasil.append((nama, "program kelompok gagal: " + err.strip()[:300], 0, 0, 0, 0))
                break
            pesan = "lewat tenggat" if kode == "WAKTU" else next((b for b in err.splitlines() if b.strip()), f"kode {kode}")
            hasil += [(label[i], "GAGAL: " + pesan.strip()[:160], 0, 0, 0, 0) for i in salah]
            ops = [x for x in ops if x[0] not in selesai | salah]
        return nama, hasil
    finally:
        shutil.rmtree(d, ignore_errors=True)


def utama():
    a = argparse.ArgumentParser()
    a.add_argument("--n", type=int, default=2000)
    a.add_argument("--vm", action="store_true")
    a.add_argument("--jrgc", default=AKAR + "/bin/jrgc")
    a.add_argument("--hanya", default="", help="cuma operasi yang namanya memuat ini, atau satu kelompok (arr str dict loop std-wadah std-teks std-angka)")
    a.add_argument("--semua", action="store_true", help="cetak juga yang sehat")
    a.add_argument("--kerja", type=int, default=3)
    a.add_argument("--tenggat", type=int, default=60)
    o = a.parse_args()
    o.jrgc = os.path.abspath(o.jrgc)
    buruk = total = 0
    with ThreadPoolExecutor(o.kerja) as t:
        for nama, hasil in t.map(lambda k: kelompok(k, o), [k for k in K if o.hanya == k or o.hanya not in K]):
            for op, ket, w1, w4, m1, m4 in hasil:
                total += 1
                kali = w4 / w1 if w1 else 0
                tanda = ket or ("KUADRAT?" if kali > 9 and w4 > 0.05 else "") + (" SISA" if m4 > 8 and m4 > 1.5 * m1 else "")
                buruk += bool(tanda.strip())
                if tanda.strip() or o.semua:
                    print(f"{nama:10} {op[:58]:58} {w1:9.4f} {w4:9.4f} ms {kali:5.1f}x  sisa {m1:7.1f} {m4:7.1f} KB  {tanda}", flush=True)
    print(f"{total} operasi, {buruk} bertanda ({'--vm' if o.vm else '--emit-llvm'}, n={o.n} lawan {o.n * 4})")
    return 1 if buruk else 0


if __name__ == "__main__":
    sys.exit(utama())
