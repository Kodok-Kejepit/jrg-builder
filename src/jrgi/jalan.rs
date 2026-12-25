// src/jrgi/jalan.rs — `jrgi jalan`: program dibangun `-g`, dijalankan di bawah gdb, dan kegagalannya dijelaskan.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::json;
use crate::kutip_inti::lolos_utuh;
use crate::lexer::{SourceFile, TokenKind as T};
use crate::terjemah::{pilih, t};

const SKRIP: &str = include_str!("gdb_jejak.py");

#[derive(Debug, PartialEq)]
pub(super) struct Variabel { tetap: bool, pub baris: usize, pub nama: String, pub nilai: String }

#[derive(Debug)]
pub(super) struct Bingkai { pub fungsi: String, pub berkas: String, pub baris: usize, isi: Vec<Variabel> }

#[derive(Debug, Default)]
pub(super) struct Rekaman {
    pub gagal: Vec<Vec<Bingkai>>, pub terpotong: bool, pub kode: Option<i32>, pub sinyal: Option<i32>, pub galat: Option<String>, mulai: bool,
    /// Milik sesi `debug`: sebab berhenti, nomor titik henti baru, dan nilai yang diminta.
    pub henti: Option<String>, pub titik: Option<String>, pub nilai: Option<String>,
    /// Milik `dap`: nomor proses, baris titik henti yang dipakai, dan isi sebuah nilai (langkah, label, punya isi lagi, nilai).
    pub proses: Option<i32>, pub baris_titik: Option<usize>, pub anak: Vec<(String, String, bool, String)>,
}

pub(super) fn baca_rekaman(s: &str) -> Rekaman {
    let mut r = Rekaman::default();
    for l in s.lines() {
        let p: Vec<&str> = l.splitn(5, '\t').collect();
        let angka = |i: usize| p.get(i).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
        match (p[0], p.len()) {
            ("M", _) => r.mulai = true,
            ("G", _) => r.gagal.push(Vec::new()),
            ("L", _) => r.terpotong = true,
            ("E", 2) => r.kode = p[1].parse().ok(),
            ("S", 2) => r.sinyal = p[1].parse().ok(),
            ("H", 2) => r.henti = Some(p[1].into()),
            ("B", 3) => { r.titik = Some(p[1].into()); r.baris_titik = p[2].parse().ok(); }
            ("P", 2) => r.proses = p[1].parse().ok(),
            ("C", 5) => r.anak.push((p[1].into(), p[2].into(), p[3] == "1", p[4].into())),
            ("N", 2..) => r.nilai = Some(p[1..].join(" ")),
            ("X", 2..) => r.galat = Some(p[1..].join(" ")),
            ("F", 4) => if let Some(g) = r.gagal.last_mut() {
                g.push(Bingkai { fungsi: p[1].into(), berkas: p[2].into(), baris: angka(3), isi: Vec::new() });
            },
            ("V", 5) => if let Some(b) = r.gagal.last_mut().and_then(|g| g.last_mut()) {
                b.isi.push(Variabel { tetap: p[1] == "1", baris: angka(2), nama: p[3].into(), nilai: p[4].into() });
            },
            _ => {}
        }
    }
    r
}

/// Token sumber dengan barisnya dan kedalaman kurungnya: info debug `-g` belum mengenal cakupan blok.
pub(super) struct Sumber(Vec<(T, usize, usize)>);

impl Sumber {
    pub fn baca(teks: &str) -> Option<Self> {
        let f = SourceFile { id: 0, name: String::new(), src: teks.to_string() };
        let (mut baris, mut di, mut dalam, mut isi) = (1, 0, 0usize, Vec::new());
        for k in crate::lexer::lex(&f).ok()? {
            let lo = (k.span.lo.0 as usize).clamp(di, teks.len());
            baris += teks.as_bytes()[di..lo].iter().filter(|b| **b == b'\n').count();
            di = lo;
            if matches!(k.kind, T::RBrace | T::RParen | T::RBracket) { dalam = dalam.saturating_sub(1); }
            let buka = matches!(k.kind, T::LBrace | T::LParen | T::LBracket);
            isi.push((k.kind, baris, dalam));
            if buka { dalam += 1; }
        }
        Some(Sumber(isi))
    }

    /// Benar kalau `nama` yang dideklarasikan di baris `dari` PASTI sudah berisi dan masih hidup di baris `kini`.
    /// Yang meragukan dijawab tidak: tempat yang belum diisi memuat sampah, dan sampah tidak boleh tampil sebagai nilai.
    fn hidup(&self, nama: &str, dari: usize, kini: usize) -> bool {
        let k = &self.0;
        let Some(i) = k.iter().rposition(|(t, b, _)| *b == dari && matches!(t, T::Ident(n) if n == nama)) else { return false };
        let awal = k[..i].iter().rposition(|(t, ..)| matches!(t, T::Semi | T::LBrace | T::RBrace | T::FatArrow)).map_or(0, |j| j + 1);
        let dalam = k[awal].2;
        let kepala = &k[awal].0;
        let ikat = matches!(kepala, T::KwLet | T::KwVar | T::KwConst)
            || (matches!(kepala, T::Ident(_)) && k[i..].iter().take_while(|(t, ..)| !matches!(t, T::Semi | T::LBrace)).any(|(t, ..)| *t == T::ColonEq));
        if ikat {
            // Pernyataannya harus sudah selesai, dan bloknya belum tertutup.
            let Some(ujung) = k[i..].iter().position(|(t, _, d)| *d < dalam || (*d == dalam && *t == T::Semi)) else { return false };
            let tutup = k[i..].iter().find(|(_, _, d)| *d < dalam).map_or(usize::MAX, |x| x.1);
            return kini > k[i + ujung - 1].1 && kini <= tutup;
        }
        // Pola dan kepala loop: cuma di dalam blok yang dibuka di baris itu.
        k.iter().enumerate().filter(|(_, (t, b, _))| *b == dari && *t == T::LBrace)
            .filter_map(|(j, (_, _, d))| k[j + 1..].iter().find(|(t, _, e)| *t == T::RBrace && e == d).map(|x| x.1))
            .filter(|tutup| *tutup > dari).last().is_some_and(|tutup| kini > dari && kini < tutup)
    }
}

/// Variabel yang nilainya bisa dipercaya di titik gagalnya; nama yang dibayangi memakai deklarasi terdekat.
pub(super) fn saring<'a>(b: &'a Bingkai, sumber: Option<&Sumber>) -> Vec<&'a Variabel> {
    let mut h: Vec<&Variabel> = Vec::new();
    for v in b.isi.iter().filter(|v| v.tetap || sumber.is_some_and(|s| s.hidup(&v.nama, v.baris, b.baris))) {
        match h.iter_mut().find(|x| x.nama == v.nama) {
            Some(x) => if (v.baris, !v.tetap) > (x.baris, !x.tetap) { *x = v },
            None => h.push(v),
        }
    }
    h.sort_by_key(|v| (v.baris, !v.tetap));
    h
}

pub(super) fn nilai_tampil(n: &str) -> String {
    if n == "?" { pilih("<tidak terbaca>", "<unreadable>").to_string() } else { lolos_utuh(&crate::ruang_tipe::bersih(n)).to_string() }
}

/// Kepala bingkai: fungsi, tempat, baris sumbernya.
pub(super) fn kepala(b: &Bingkai, isi: Option<&str>) -> String {
    let baris = isi.and_then(|t| t.lines().nth(b.baris.wrapping_sub(1))).unwrap_or("").trim();
    let nama = Path::new(&b.berkas).file_name().unwrap_or_default().to_string_lossy();
    let mut s = format!("  {}  {}:{}\n", lolos_utuh(&crate::ruang_tipe::bersih(&b.fungsi)), lolos_utuh(&nama), b.baris);
    if !baris.is_empty() { s.push_str(&format!("    | {}\n", lolos_utuh(baris))); }
    s
}

pub(super) fn sumber(b: &Bingkai) -> Option<String> { std::fs::read_to_string(&b.berkas).ok() }

pub(super) fn lokal(b: &Bingkai, isi: Option<&str>) -> String {
    let sumber = isi.and_then(Sumber::baca);
    saring(b, sumber.as_ref()).iter().map(|v| format!("    {} = {}\n", lolos_utuh(&v.nama), nilai_tampil(&v.nilai))).collect()
}

pub(super) fn sebagai_teks(g: &[Bingkai], terpotong: bool, sumber: &dyn Fn(&Bingkai) -> Option<String>) -> String {
    if g.is_empty() {
        return pilih("jejaknya tidak terbaca: tidak ada fungsi program di tumpukan panggilan\n", "no trace: there is no program function on the call stack\n").into();
    }
    let mut s = String::from(pilih("jejak panggilan (terdalam dulu)\n", "call trace (innermost first)\n"));
    for b in g {
        let isi = sumber(b);
        s.push_str(&format!("\n{}{}", kepala(b, isi.as_deref()), lokal(b, isi.as_deref())));
    }
    if terpotong { s.push_str(pilih("\n  … masih ada pemanggil lain di atasnya\n", "\n  … there are more callers above\n")); }
    s
}

/// Jejak yang sama untuk alat lain; `nilai` dan `sumber` yang tidak terbaca = `null`.
pub(super) fn sebagai_json(g: &[Bingkai], sumber: &dyn Fn(&Bingkai) -> Option<String>) -> String {
    let bingkai: Vec<String> = g.iter().map(|b| {
        let isi = sumber(b);
        let variabel: Vec<String> = saring(b, isi.as_deref().and_then(Sumber::baca).as_ref()).iter().map(|v| {
            let nilai = if v.nilai == "?" { "null".into() } else { json(&crate::ruang_tipe::bersih(&v.nilai)) };
            format!("{{\"nama\":{},\"nilai\":{}}}", json(&v.nama), nilai)
        }).collect();
        let baris = isi.as_deref().and_then(|t| t.lines().nth(b.baris.wrapping_sub(1))).map_or("null".into(), |l| json(l.trim()));
        format!("{{\"fungsi\":{},\"berkas\":{},\"baris\":{},\"sumber\":{},\"variabel\":[{}]}}",
            json(&crate::ruang_tipe::bersih(&b.fungsi)), json(&b.berkas), b.baris, baris, variabel.join(","))
    }).collect();
    format!("[{}]", bingkai.join(","))
}

/// Folder kerja sementara milik sendiri; hilang saat selesai, juga lewat galat.
pub(super) struct Kerja(pub PathBuf);
impl Drop for Kerja { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

fn jrgc() -> PathBuf {
    if let Some(p) = std::env::var_os("JRGC_BIN").filter(|p| !p.is_empty()) { return p.into(); }
    let saya = std::env::current_exe().unwrap_or_default();
    let nama = format!("jrgc{}", std::env::consts::EXE_SUFFIX);
    if saya.file_name().is_some_and(|n| n == nama.as_str()) { return saya; }
    let tetangga = saya.with_file_name(&nama);
    if tetangga.is_file() { tetangga } else { nama.into() }
}

/// Program yang sudah dibangun `-g` dan gdb yang siap menjalankannya.
pub(super) struct Siap { pub kerja: Kerja, gdb: std::ffi::OsString }

pub(super) fn gdb_siap() -> Result<std::ffi::OsString, String> {
    let gdb = std::env::var_os("JRGI_GDB").filter(|p| !p.is_empty()).unwrap_or_else(|| "gdb".into());
    let uji = Command::new(&gdb).args(["-nx", "-batch", "-ex", "python print(\"py-ada\")"]).stdin(std::process::Stdio::null()).output()
        .map_err(|_| "perintah ini butuh gdb, dan gdb tidak ditemukan\nbantuan: pasang paket `gdb`, atau tunjuk lewat JRGI_GDB")?;
    if !String::from_utf8_lossy(&uji.stdout).contains("py-ada") { return Err("gdb di mesin ini dibangun tanpa Python, dan `jrgi` membutuhkannya".into()); }
    Ok(gdb)
}

/// Folder sementara berisi skrip gdb-nya.
pub(super) fn folder_kerja() -> Result<Kerja, String> {
    let nano = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let d = std::env::temp_dir().join(format!("jrgi-{}-{}", std::process::id(), nano));
    let gagal = |e: std::io::Error| format!("folder kerja sementara tidak bisa ditulis ({})", crate::host::galat_io(&e));
    // `create_dir`, bukan `create_dir_all`: folder yang sudah ada milik orang lain ditolak.
    std::fs::create_dir(&d).map_err(gagal)?;
    let kerja = Kerja(d);
    std::fs::write(kerja.0.join("jejak.py"), SKRIP).map_err(gagal)?;
    Ok(kerja)
}

/// gdb dengan skrip `jrgi`; keluaran gdb sendiri dibuang.
pub(super) fn perintah_gdb(gdb: &std::ffi::OsString, kerja: &Kerja) -> Command {
    let mut c = Command::new(gdb);
    c.args(["-nx", "-q", "-batch", "-iex", "set logging file /dev/null", "-iex", "set logging redirect on",
        "-iex", "set logging enabled on", "-x"]).arg(kerja.0.join("jejak.py")).env("DEBUGINFOD_URLS", "");
    c
}

/// Kompilasi yang gagal, dengan keluaran `jrgc`-nya.
pub(super) struct GagalBangun { kode: i32, pub stdout: String, pub stderr: String }

pub(super) fn bangun(berkas: &Path) -> Result<Siap, Result<GagalBangun, String>> {
    if !berkas.is_file() { return Err(Err(format!("`{}` bukan berkas biasa", lolos_utuh(&berkas.to_string_lossy())))); }
    let siap = Siap { gdb: gdb_siap().map_err(Err)?, kerja: folder_kerja().map_err(Err)? };
    let biner = siap.kerja.0.join("program");
    let o = Command::new(jrgc()).arg(berkas).args(["--emit-llvm", "-g", "--no-run", "-o"]).arg(&biner).output()
        .map_err(|e| -> Result<GagalBangun, String> { Err(format!("`jrgc` tidak bisa dijalankan ({})", crate::host::galat_io(&e))) })?;
    if !o.status.success() || !biner.is_file() {
        let teks = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        return Err(Ok(GagalBangun { kode: o.status.code().filter(|k| *k != 0).unwrap_or(1), stdout: teks(&o.stdout), stderr: teks(&o.stderr) }));
    }
    Ok(siap)
}

/// `Err(Ok(kode))`: kompilasinya gagal dan galatnya sudah ditampilkan.
pub(super) fn siapkan(berkas: &Path) -> Result<Siap, Result<i32, String>> {
    bangun(berkas).map_err(|e| e.map(|g| {
        crate::host::tulis(&g.stdout);
        crate::host::siram();
        eprint!("{}", g.stderr);
        g.kode
    }))
}

impl Siap {
    /// stdin/stdout/stderr diwarisi: program berbicara langsung dengan terminalnya.
    pub fn perintah(&self, argumen: &[String]) -> Command {
        let mut c = perintah_gdb(&self.gdb, &self.kerja);
        c.arg("--args").arg(self.kerja.0.join("program")).args(argumen);
        c
    }
}

/// `ke_json`: satu baris terakhir di stderr, juga kalau programnya berhasil; stdout tetap milik program.
pub(super) fn jalan(berkas: &Path, argumen: &[String], ke_json: bool) -> Result<i32, String> {
    let siap = match siapkan(berkas) { Ok(s) => s, Err(e) => return e };
    let lapor = siap.kerja.0.join("lapor");
    let st = siap.perintah(argumen).env("JRGI_LAPOR", &lapor).status()
        .map_err(|e| format!("gdb tidak bisa dijalankan ({})", crate::host::galat_io(&e)))?;
    let r = baca_rekaman(&String::from_utf8_lossy(&std::fs::read(&lapor).unwrap_or_default()));
    if r.kode.is_none() && r.sinyal.is_none() {
        let sebab = r.galat.map_or(String::new(), |g| format!(" ({})", lolos_utuh(&g)));
        return Err(if r.mulai { format!("gdb tidak bisa menjalankan programnya sampai selesai{}", sebab) }
            else { format!("gdb berhenti sebelum programnya mulai (kode {})", st.code().unwrap_or(-1)) });
    }
    if ke_json {
        let angka = |x: Option<i32>| x.map_or("null".into(), |x| x.to_string());
        let gagal: Vec<String> = r.gagal.iter().map(|g| sebagai_json(g, &sumber)).collect();
        eprintln!("\n{{\"kode\":{},\"sinyal\":{},\"gagal\":[{}],\"terpotong\":{}}}", angka(r.kode), angka(r.sinyal), gagal.join(","), r.terpotong);
        return Ok(r.sinyal.map_or(r.kode.unwrap_or(1), |s| 128 + s));
    }
    if let Some(s) = r.sinyal {
        eprintln!("jrgi: {}", t(&format!("program dihentikan sinyal {} sebelum selesai", s)));
        return Ok(128 + s);
    }
    for g in &r.gagal { eprintln!("{}", sebagai_teks(g, r.terpotong, &sumber)); }
    Ok(r.kode.unwrap_or(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variabel_yang_belum_berisi_tidak_ditampilkan() {
        let s = Sumber::baca("package main\nfn f(n: int) {\n    let a = 1\n    if n > 0 {\n        let b = 2\n        wok(b)\n    }\n\
            \x20   for i, x in [1, 2] {\n        wok(x)\n    }\n    let c = g(1,\n        2)\n    let (p, q) = (1, 2)\n    k := 3\n    wok(k)\n    \
            match h {\n        Some(v) => {\n            wok(v)\n        }\n        _ => {}\n    }\n    let z = |w| {\n        wok(w)\n    }\n    wok(z)\n}\n").unwrap();
        for (nama, dari, kini, harap) in [("a", 3, 3, false), ("a", 3, 4, true), ("a", 3, 25, true), ("b", 5, 6, true), ("b", 5, 9, false),
            ("x", 8, 9, true), ("x", 8, 8, false), ("x", 8, 11, false), ("c", 11, 12, false), ("c", 11, 13, true), ("p", 13, 14, true),
            ("q", 13, 13, false), ("k", 14, 15, true), ("v", 17, 18, true), ("v", 17, 20, false), ("z", 22, 23, false), ("z", 22, 25, true),
            ("tidak", 3, 9, false)] {
            assert_eq!(s.hidup(nama, dari, kini), harap, "{} dari {} di {}", nama, dari, kini);
        }
    }

    #[test]
    fn rekaman_rusak_tidak_membuat_panik() {
        let r = baca_rekaman("V\t1\t2\tx\t3\nM\nG\nF\tf\t/a/b.jrg\t3\nV\t0\t2\tn\ta\tb\nL\nF\nE\tx\nE\t1\n\nZ\n");
        assert!(r.mulai && r.terpotong && r.kode == Some(1) && r.gagal.len() == 1);
        assert_eq!(r.gagal[0][0].isi, vec![Variabel { tetap: false, baris: 2, nama: "n".into(), nilai: "a\tb".into() }]);
    }
}
