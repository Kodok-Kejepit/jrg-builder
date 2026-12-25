// src/jrgi/elf.rs — pembaca ELF kecil untuk `jrgi biner`: seksi, simbol, dan pustaka yang ditaut.
// Berkasnya tidak dipercaya: tiap ofset dan panjang diperiksa, dan yang tidak masuk akal ditolak dengan kalimat.

pub(crate) struct Seksi { pub nama: String, pub jenis: u32, pub bendera: u64, pub alamat: u64, pub ofs: u64, pub uk: u64, pub taut: u32 }

/// Satu fungsi dari `.symtab`; `berkas` = simbol FILE yang menaunginya (cuma untuk simbol lokal).
pub(crate) struct Fungsi { pub nama: String, pub alamat: u64, pub uk: u64, pub berkas: Option<usize> }

pub(crate) struct Elf<'a> {
    b: &'a [u8],
    pub bit64: bool,
    pub mesin: u16,
    pub seksi: Vec<Seksi>,
    pub fungsi: Vec<Fungsi>,
    pub berkas: Vec<String>,
    pub ada_simbol: bool,
}

pub(super) const RUSAK: &str = "tabel di dalam biner ini rusak atau terpotong, jadi isinya tidak bisa dibaca";

pub(super) fn angka(b: &[u8], i: usize, n: usize) -> Result<u64, String> {
    let s = i.checked_add(n).and_then(|j| b.get(i..j)).ok_or(RUSAK)?;
    Ok(s.iter().rev().fold(0, |a, x| a << 8 | *x as u64))
}

fn potong(b: &[u8], ofs: u64, uk: u64) -> Result<&[u8], String> {
    let (o, n) = (usize::try_from(ofs).map_err(|_| RUSAK)?, usize::try_from(uk).map_err(|_| RUSAK)?);
    Ok(o.checked_add(n).and_then(|j| b.get(o..j)).ok_or(RUSAK)?)
}

/// Teks berakhir NUL di `i`; di luar tabelnya berarti rusak.
fn teks(b: &[u8], i: u64) -> Result<String, String> {
    let s = usize::try_from(i).ok().and_then(|i| b.get(i..)).ok_or(RUSAK)?;
    let n = s.iter().position(|c| *c == 0).ok_or(RUSAK)?;
    Ok(String::from_utf8_lossy(&s[..n]).into_owned())
}

/// Kalimat untuk berkas yang bukan ELF; bentuk yang dikenal disebut namanya.
fn bukan_elf(b: &[u8]) -> String {
    let apa = match b {
        _ if b.starts_with(b"MZ") => "biner Windows (PE)",
        _ if [&[0xcf, 0xfa, 0xed, 0xfe], &[0xca, 0xfe, 0xba, 0xbe]].iter().any(|m: &&[u8; 4]| b.starts_with(*m)) => "biner macOS (Mach-O)",
        _ if b.starts_with(b"\0asm") => "modul WebAssembly",
        _ => return "berkas ini bukan biner: `jrgi biner` membaca hasil `jrgc program.jrg --emit-llvm -o program`".into(),
    };
    format!("berkas ini {}, dan `jrgi` baru bisa membaca ELF (Linux dan Android)", apa)
}

impl<'a> Elf<'a> {
    pub fn baca(b: &'a [u8]) -> Result<Elf<'a>, String> {
        if !b.starts_with(b"\x7fELF") { return Err(bukan_elf(b)); }
        let bit64 = match b.get(4) { Some(1) => false, Some(2) => true, _ => return Err(RUSAK.into()) };
        if b.get(5) != Some(&1) { return Err("biner ini big-endian, dan `jrgi` baru bisa membaca yang little-endian".into()); }
        let l = if bit64 { 8 } else { 4 };
        let mut e = Elf { b, bit64, mesin: angka(b, 18, 2)? as u16, seksi: Vec::new(), fungsi: Vec::new(), berkas: Vec::new(), ada_simbol: false };
        let (tabel, langkah, n, nama) = if bit64 { (angka(b, 40, 8)?, angka(b, 58, 2)?, angka(b, 60, 2)?, angka(b, 62, 2)?) }
            else { (angka(b, 32, 4)?, angka(b, 46, 2)?, angka(b, 48, 2)?, angka(b, 50, 2)?) };
        if n > 0 && langkah < if bit64 { 64 } else { 40 } { return Err(RUSAK.into()); }
        let t = potong(b, tabel, langkah * n)?;
        let mut i_nama = Vec::new();
        for k in 0..n as usize {
            let s = &t[k * langkah as usize..];
            // Kepala seksi: nama, jenis (4 byte), lalu bendera, alamat, ofset, ukuran selebar mesin, lalu taut.
            i_nama.push(angka(s, 0, 4)?);
            e.seksi.push(Seksi { nama: String::new(), jenis: angka(s, 4, 4)? as u32, bendera: angka(s, 8, l)?,
                alamat: angka(s, 8 + l, l)?, ofs: angka(s, 8 + 2 * l, l)?, uk: angka(s, 8 + 3 * l, l)?, taut: angka(s, 8 + 4 * l, 4)? as u32 });
        }
        if n > 0 {
            let isi = e.isi(nama as usize)?;
            for (s, i) in e.seksi.iter_mut().zip(i_nama) { s.nama = teks(isi, i)?; }
        }
        e.simbol()?;
        Ok(e)
    }

    fn isi(&self, i: usize) -> Result<&'a [u8], String> {
        let s = self.seksi.get(i).ok_or(RUSAK)?;
        if s.jenis == 8 { return Ok(&[]); }
        potong(self.b, s.ofs, s.uk)
    }

    /// Isi seksi bernama itu; `None` kalau tidak ada atau disimpan terkompresi.
    pub fn seksi(&self, nama: &str) -> Result<Option<&'a [u8]>, String> {
        match self.seksi.iter().position(|s| s.nama == nama && s.bendera & 0x800 == 0) { Some(i) => self.isi(i).map(Some), None => Ok(None) }
    }

    /// Alamat kode yang disimpan di ofset berkas itu.
    pub fn alamat(&self, ofs: u64) -> Option<u64> {
        self.seksi.iter().find(|s| s.jenis != 8 && s.bendera & 4 != 0 && ofs >= s.ofs && ofs - s.ofs < s.uk).and_then(|s| s.alamat.checked_add(ofs - s.ofs))
    }

    /// Fungsi yang memuat alamat itu.
    pub fn di(&self, alamat: u64) -> Option<&Fungsi> {
        let f = &self.fungsi[self.fungsi.partition_point(|f| f.alamat <= alamat).checked_sub(1)?];
        (alamat - f.alamat < f.uk).then_some(f)
    }

    fn simbol(&mut self) -> Result<(), String> {
        let Some(i) = self.seksi.iter().position(|s| s.jenis == 2) else { return Ok(()) };
        self.ada_simbol = true;
        let (tabel, nama) = (self.isi(i)?, self.isi(self.seksi[i].taut as usize)?);
        for s in tabel.chunks_exact(if self.bit64 { 24 } else { 16 }) {
            let (info, seksi, alamat, uk) = if self.bit64 { (s[4], angka(s, 6, 2)?, angka(s, 8, 8)?, angka(s, 16, 8)?) }
                else { (s[12], angka(s, 14, 2)?, angka(s, 4, 4)?, angka(s, 8, 4)?) };
            match info & 15 {
                4 => self.berkas.push(teks(nama, angka(s, 0, 4)?)?),
                2 if seksi != 0 && uk > 0 => self.fungsi.push(Fungsi { nama: teks(nama, angka(s, 0, 4)?)?, alamat, uk,
                    berkas: if info >> 4 == 0 { self.berkas.len().checked_sub(1) } else { None } }),
                _ => {}
            }
        }
        // Fungsi yang badannya disatukan penaut (`--icf`) atau beralias dihitung sekali; yang lokal didahulukan.
        self.fungsi.sort_by(|a, b| a.alamat.cmp(&b.alamat).then(b.berkas.is_some().cmp(&a.berkas.is_some())));
        self.fungsi.dedup_by_key(|f| f.alamat);
        Ok(())
    }

    /// Pustaka bersama yang dibutuhkan saat jalan (`DT_NEEDED`).
    pub fn pustaka(&self) -> Result<Vec<String>, String> {
        let Some(i) = self.seksi.iter().position(|s| s.jenis == 6) else { return Ok(Vec::new()) };
        let (isi, nama, l) = (self.isi(i)?, self.isi(self.seksi[i].taut as usize)?, if self.bit64 { 8 } else { 4 });
        let mut out = Vec::new();
        for d in isi.chunks_exact(2 * l) {
            match angka(d, 0, l)? { 0 => break, 1 => out.push(teks(nama, angka(d, l, l)?)?), _ => {} }
        }
        Ok(out)
    }
}
