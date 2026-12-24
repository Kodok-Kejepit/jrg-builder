// src/llvm/debug_jenis.rs — jenis nilai JRG untuk info debug `-g` (tahap D3): tata letaknya dari `TypeTable`.

use std::collections::HashMap;
use std::fmt::Write;

use super::codegen_any as any;
use super::types::{EnumPayload, JrgType, TypeTable};

/// Satu baris per jenis: `; jrg-jenis <nomor>⇥<golongan>⇥<bit>⇥<nama>[⇥<bagian>…]`. Golongannya:
/// `s u f b c` angka, `g`/`o` struct/union (`ofset;jenis;nama`), `n` enumerasi (`nilai;nama`), `a`/`v` larik/vektor
/// (`jenis`, `jumlah`), `p` penunjuk (`jenis`), `x` tak terlukis.
pub(crate) const KEPALA_JENIS: &str = "; jrg-jenis ";

fn rapi(s: &str) -> String { crate::ruang_tipe::bersih(s).replace(['\n', '\r', '\t'], " ") }

struct Tabel<'a> { t: &'a TypeTable, nomor: HashMap<JrgType, usize>, tetap: HashMap<String, usize>, baris: Vec<String> }

impl Tabel<'_> {
    fn tambah(&mut self, gol: char, bit: u64, nama: &str, isi: &[String]) -> usize {
        self.baris.push(baris(gol, bit, nama, isi));
        self.baris.len() - 1
    }

    /// Jenis yang bukan `JrgType` (muatan varian, tag, penunjuk): satu nomor per isi.
    fn tetap(&mut self, gol: char, bit: u64, nama: &str, isi: &[String]) -> usize {
        let b = baris(gol, bit, nama, isi);
        if let Some(n) = self.tetap.get(&b) { return *n; }
        self.baris.push(b.clone());
        self.tetap.insert(b, self.baris.len() - 1);
        self.baris.len() - 1
    }

    /// Bagian-bagian sebuah agregat mulai di byte `awal`; yang berukuran nol tidak punya tempat, jadi tidak ditulis.
    fn bagian(&mut self, awal: u64, isi: &[(String, JrgType)]) -> Vec<String> {
        let tys: Vec<JrgType> = isi.iter().map(|(_, t)| t.clone()).collect();
        self.t.ofset(&tys).into_iter().zip(isi).filter(|(_, (_, t))| self.t.sizeof(t) > 0).collect::<Vec<_>>().into_iter()
            .map(|(o, (n, t))| format!("{};{};{}", (awal + o) * 8, self.jenis(t), rapi(n))).collect()
    }

    fn penunjuk(&mut self, ke: usize) -> usize { self.tetap('p', self.t.lebar_ptr * 8, "", &[ke.to_string()]) }

    fn buram(&mut self, nama: &str) -> usize { self.tetap('x', 0, nama, &[]) }

    /// `{ ptr, len }`: teks, larik tumbuh, dict.
    fn koleksi(&mut self, isi: usize) -> Vec<String> {
        let (p, n) = (self.penunjuk(isi), self.jenis(&JrgType::int_bawaan()));
        vec![format!("0;{};ptr", p), format!("64;{};len", n)]
    }

    fn jenis(&mut self, t: &JrgType) -> usize {
        if let Some(n) = self.nomor.get(t) { return *n; }
        // Nomornya dipesan dulu: tipe rekursif menunjuk dirinya lewat penunjuk.
        let n = self.tambah('x', 0, "", &[]);
        self.nomor.insert(t.clone(), n);
        let (gol, isi) = self.lukis(t);
        self.baris[n] = baris(gol, self.t.sizeof(t) * 8, &t.display_name(), &isi);
        n
    }

    fn lukis(&mut self, t: &JrgType) -> (char, Vec<String>) {
        match t {
            JrgType::Bool => ('b', vec![]),
            JrgType::Rune => ('c', vec![]),
            JrgType::Alamat => ('u', vec![]),
            t if t.is_float() || *t == JrgType::F128 => ('f', vec![]),
            t if t.is_int() => (if t.is_signed_int() { 's' } else { 'u' }, vec![]),
            JrgType::Str => { let h = self.jenis(&JrgType::U8); ('g', self.koleksi(h)) }
            JrgType::Slice(e) => { let e = self.jenis(e); ('g', self.koleksi(e)) }
            JrgType::Dict(v) => {
                let (nama, bit) = (format!("pasangan<{}>", v.display_name()), {
                    let p = JrgType::Tuple(vec![JrgType::Str, (**v).clone()]);
                    self.t.sizeof(&p) * 8
                });
                let isi = self.bagian(0, &[("kunci".into(), JrgType::Str), ("nilai".into(), (**v).clone())]);
                let p = self.tetap('g', bit, &nama, &isi);
                ('g', self.koleksi(p))
            }
            JrgType::DictCampur(_) => self.lukis(&JrgType::Dict(Box::new(JrgType::Any))),
            JrgType::Array(e, n) => { let e = self.jenis(e); ('a', vec![e.to_string(), n.to_string()]) }
            JrgType::Tuple(es) => ('g', self.bagian(0, &bernomor(es))),
            JrgType::Struct(n) => match self.t.structs.get(n) {
                Some(s) => ('g', self.bagian(0, &s.fields)),
                None => ('x', vec![]),
            },
            JrgType::Enum(n) => match self.t.enums.get(n) {
                Some(e) => {
                    let nilai: Vec<String> = e.variants.iter().map(|v| format!("{};{}", v.tag, rapi(&v.name))).collect();
                    let tag = self.tetap('n', 32, &format!("varian {}", t.display_name()), &nilai);
                    let (mut out, mut muatan) = (vec![format!("0;{};varian", tag)], Vec::new());
                    for v in &e.variants {
                        let isi = match &v.payload {
                            EnumPayload::Unit => continue,
                            EnumPayload::Tuple(ts) => bernomor(ts),
                            EnumPayload::Struct(fs) => fs.clone(),
                        };
                        let isi = self.bagian(0, &isi);
                        if isi.is_empty() { continue; }
                        let m = self.tetap('g', e.payload_bytes * 8, &format!("{}::{}", t.display_name(), v.name), &isi);
                        muatan.push(format!("0;{};{}", m, rapi(&v.name)));
                    }
                    if !muatan.is_empty() {
                        let u = self.tetap('o', e.blob_elem_size() * e.blob_len() * 8, &format!("isi {}", t.display_name()), &muatan);
                        out.push(format!("{};{};isi", e.blob_elem_size() * 8, u));
                    }
                    ('g', out)
                }
                None => ('x', vec![]),
            },
            JrgType::Any => ('g', self.bertag()),
            JrgType::Fn(..) => {
                let (k, l) = (self.buram("kode"), self.buram("lingkungan"));
                let (k, l) = (self.penunjuk(k), self.penunjuk(l));
                ('g', vec![format!("0;{};kode", k), format!("{};{};lingkungan", self.t.lebar_ptr * 8, l)])
            }
            JrgType::Kotak(t) => { let n = self.jenis(t); ('p', vec![n.to_string()]) }
            JrgType::Chan(_) | JrgType::Masa(..) | JrgType::Sinkron(_) => {
                let n = self.buram(&format!("isi {}", t.display_name()));
                ('p', vec![n.to_string()])
            }
            JrgType::Vektor(nama) => {
                let j = crate::simd::Jenis::dari_nama(nama).expect("nama vektor terdaftar");
                // Penanda disimpan sebagai bilangan selebar lajurnya: 0 = salah, -1 = benar.
                let e = match super::types::vektor_lajur(nama) {
                    JrgType::Bool => self.tetap('s', j.lebar as u64, &format!("penanda{}", j.lebar), &[]),
                    t => self.jenis(&t),
                };
                ('v', vec![e.to_string(), j.n.to_string()])
            }
            _ => ('x', vec![]),
        }
    }

    /// Nilai bertag: golongannya di byte terbawah kata tag (24 bit di atasnya nomor tipe buram), muatannya di byte 8.
    fn bertag(&mut self) -> Vec<String> {
        let nama = [(any::TAG_NIL, "nil"), (any::TAG_BOOL, "bool"), (any::TAG_INT, "int"), (any::TAG_FLOAT, "float"),
            (any::TAG_RUNE, "rune"), (any::TAG_STR, "string"), (any::TAG_SLICE, "array"), (any::TAG_DICT, "dict"),
            (any::TAG_UNIT, "unit"), (any::TAG_BURAM, "lain"), (super::codegen_jembatan::TAG_DICT_BERTANDA, "struct"),
            (any::TAG_F32, "f32"), (any::TAG_F128, "f128")];
        let tag = self.tetap('n', 8, "golongan", &nama.map(|(n, s)| format!("{};{}", n, s)));
        let mut isi: Vec<String> = [("benar", JrgType::Bool), ("bulat", JrgType::int_bawaan()), ("pecahan", JrgType::pecahan_bawaan()),
            ("aksara", JrgType::Rune), ("teks", JrgType::Str)].iter().map(|(n, t)| format!("0;{};{}", self.jenis(t), n)).collect();
        // Nama anggotanya bukan nama jenisnya: `int` dan `bool` kata kunci di ekspresi gdb.
        // Isi larik/dict-nya bergantung nomor tipe di kata tag: yang diketahui cuma alamat dan panjangnya.
        let b = self.buram("isi koleksi");
        let k = self.koleksi(b);
        let k = self.tetap('g', 128, "koleksi", &k);
        isi.push(format!("0;{};koleksi", k));
        let u = self.tetap('o', 128, "muatan", &isi);
        vec![format!("0;{};golongan", tag), format!("64;{};isi", u)]
    }
}

fn bernomor(ts: &[JrgType]) -> Vec<(String, JrgType)> {
    ts.iter().enumerate().map(|(i, t)| (format!("_{}", i), t.clone())).collect()
}

fn baris(gol: char, bit: u64, nama: &str, isi: &[String]) -> String {
    let mut s = format!("{}\t{}\t{}", gol, bit, rapi(nama));
    for b in isi { s.push('\t'); s.push_str(b); }
    s
}

/// Tabel jenis untuk `pakai` (jenis tiap variabel, urut nomornya di penanda): nomor pertama sebanyak `pakai`.
pub(crate) fn tabel(t: &TypeTable, pakai: &[JrgType]) -> String {
    let mut b = Tabel { t, nomor: HashMap::new(), tetap: HashMap::new(), baris: Vec::new() };
    for (i, p) in pakai.iter().enumerate() {
        b.nomor.insert(p.clone(), i);
        b.baris.push(String::new());
    }
    for (i, p) in pakai.iter().enumerate() {
        let (gol, isi) = b.lukis(p);
        b.baris[i] = baris(gol, t.sizeof(p) * 8, &p.display_name(), &isi);
    }
    let mut out = String::new();
    for (i, l) in b.baris.iter().enumerate() { let _ = writeln!(out, "{}{}\t{}", KEPALA_JENIS, i, l); }
    out
}
