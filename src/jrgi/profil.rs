// src/jrgi/profil.rs — `jrgi profil`: fungsi dan baris JRG yang paling banyak memakan waktu, lewat sampel `perf`.

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};

use super::elf::Elf;
use super::jalan::{folder_kerja, gdb_siap, perintah_gdb, Kerja};
use super::{json, Asal};
use crate::kutip_inti::lolos_utuh;
use crate::terjemah::pilih;

const BANYAK: usize = 10;
/// Di bawah ini persentasenya masih banyak bergerak dari satu jalan ke jalan berikutnya.
const SEDIKIT: u64 = 100;

/// Sampel menurut ofset di berkas biner; `luar` = pustaka bersama dan proses lain.
#[derive(Debug, Default, PartialEq)]
struct Sampel { di: BTreeMap<u64, u64>, luar: u64 }

/// Keluaran `perf script -F pid,ip --show-mmap-events`. Dicocokkan lewat alamat, bukan nama: nama fungsi bisa kembar.
fn baca_perf(s: &str, app: &str) -> Sampel {
    let heks = |t: &str| u64::from_str_radix(t.trim_start_matches("0x"), 16).ok();
    let mut peta: HashMap<u64, Vec<(u64, u64, u64)>> = HashMap::new();
    let mut h = Sampel::default();
    for l in s.lines() {
        if let Some((_, l)) = l.split_once("PERF_RECORD_MMAP") {
            // `2 12/12: [0xawal(0xpanjang) @ ofset ...]: r-xp /jalur`
            let urai = || {
                let (kepala, sisa) = l.split_once(": [")?;
                let (rentang, jalur) = sisa.split_once("]: ")?;
                if jalur.split_once(' ')?.1.trim_end() != app { return None; }
                let pid = kepala.split_whitespace().last()?.split('/').next()?.parse().ok()?;
                let (awal, r) = rentang.split_once('(')?;
                let (uk, r) = r.split_once(") @ ")?;
                let ofs = r.split_whitespace().next()?;
                Some((pid, (heks(awal)?, heks(uk)?, heks(ofs)?)))
            };
            if let Some((pid, m)) = urai() { peta.entry(pid).or_default().push(m); }
            continue;
        }
        let mut k = l.split_whitespace();
        let (Some(pid), Some(ip), None) = (k.next().and_then(|p| p.parse().ok()), k.next().and_then(heks), k.next()) else { continue };
        match peta.get(&pid).and_then(|p| p.iter().find(|m| ip >= m.0 && ip - m.0 < m.1)) {
            Some(m) => *h.di.entry((ip - m.0).saturating_add(m.2)).or_default() += 1,
            None => h.luar += 1,
        }
    }
    h
}

/// Tempat sebuah alamat di sumber JRG menurut gdb: fungsi (juga yang lebur ke pemanggilnya), berkas, baris.
type Tempat = HashMap<u64, (String, String, usize)>;

fn tanya_gdb(gdb: &OsString, kerja: &Kerja, app: &Path, alamat: impl Iterator<Item = u64>) -> Result<Tempat, String> {
    let (daftar, lapor) = (kerja.0.join("alamat"), kerja.0.join("lapor"));
    std::fs::write(&daftar, alamat.map(|a| format!("{}\n", a)).collect::<String>())
        .map_err(|e| format!("folder kerja sementara tidak bisa ditulis ({})", crate::host::galat_io(&e)))?;
    perintah_gdb(gdb, kerja).arg(app).env("JRGI_LAPOR", &lapor).env("JRGI_ALAMAT", &daftar).stdin(Stdio::null()).stdout(Stdio::null())
        .stderr(Stdio::null()).status().map_err(|e| format!("gdb tidak bisa dijalankan ({})", crate::host::galat_io(&e)))?;
    let isi = std::fs::read(&lapor).unwrap_or_default();
    Ok(String::from_utf8_lossy(&isi).lines().filter_map(|l| {
        let p: Vec<&str> = l.split('\t').collect();
        let ["A", a, f, b, n] = p[..] else { return None };
        Some((a.parse().ok()?, (f.to_string(), b.to_string(), n.parse().ok()?)))
    }).collect())
}

fn urut<K: Ord>(m: BTreeMap<K, u64>) -> Vec<(K, u64)> {
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

/// Asal sampel: berkas sumbernya kalau gdb mengenalnya, selain itu jenis kodenya; `Luar` = pustaka bersama dan proses lain.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Dari { Berkas(String), Program, Runtime, Pustaka, TakBernama, Luar }

/// Sampel per fungsi dan per baris sumber, terbanyak dulu.
struct Hasil { semua: u64, fungsi: Vec<((String, Dari), u64)>, baris: Vec<((String, usize), u64)> }

fn hitung(e: &Elf, s: &Sampel, tempat: &Tempat) -> Hasil {
    let (mut fungsi, mut baris) = (BTreeMap::new(), BTreeMap::new());
    for (ofs, n) in &s.di {
        let v = e.alamat(*ofs);
        let di_sumber = v.and_then(|v| tempat.get(&v));
        let (nama, dari) = match (di_sumber, v.and_then(|v| e.di(v))) {
            (Some((f, b, _)), _) => (f.as_str(), Dari::Berkas(b.clone())),
            (None, Some(f)) => (f.nama.as_str(), match super::asal(e, f) { Asal::Program => Dari::Program, Asal::Runtime => Dari::Runtime, _ => Dari::Pustaka }),
            (None, None) => ("", Dari::TakBernama),
        };
        *fungsi.entry((crate::ruang_tipe::bersih(nama).into_owned(), dari)).or_insert(0) += n;
        if let Some((_, b, l)) = di_sumber { *baris.entry((b.clone(), *l)).or_insert(0) += n; }
    }
    if s.luar > 0 { fungsi.insert((String::new(), Dari::Luar), s.luar); }
    Hasil { semua: s.di.values().sum::<u64>() + s.luar, fungsi: urut(fungsi), baris: urut(baris) }
}

fn baris_sumber(berkas: &str, n: usize) -> Option<String> {
    std::fs::read_to_string(berkas).ok()?.lines().nth(n.wrapping_sub(1)).map(|l| l.trim().to_string())
}

fn sebagai_teks(h: &Hasil) -> String {
    let nama_berkas = |b: &str| Path::new(b).file_name().unwrap_or_default().to_string_lossy().into_owned();
    let persen = |n: u64| format!("{:>6.1}%", n as f64 * 100.0 / h.semua as f64);
    let mut s = format!("{} ({} {})\n", pilih("fungsi terpanas", "hottest functions"), h.semua, pilih("sampel", "samples"));
    for ((f, dari), n) in h.fungsi.iter().take(BANYAK) {
        let (f, dari) = match dari {
            Dari::Berkas(b) => (f.as_str(), nama_berkas(b)),
            Dari::Program => (f.as_str(), pilih("program", "program").into()),
            Dari::Runtime => (f.as_str(), pilih("runtime JRG", "JRG runtime").into()),
            Dari::Pustaka => (f.as_str(), pilih("pustaka Rust dan C", "Rust and C libraries").into()),
            Dari::TakBernama => (pilih("<tanpa nama>", "<unnamed>"), String::new()),
            Dari::Luar => (pilih("<di luar biner>", "<outside the binary>"), pilih("pustaka sistem", "system libraries").into()),
        };
        s.push_str(format!("  {}  {:<28}  {}", persen(*n), lolos_utuh(f), lolos_utuh(&dari)).trim_end());
        s.push('\n');
    }
    if !h.baris.is_empty() {
        s.push_str(pilih("\nbaris terpanas\n", "\nhottest lines\n"));
        for ((b, l), n) in h.baris.iter().take(BANYAK) {
            s.push_str(&format!("  {}  {}\n", persen(*n), lolos_utuh(&format!("{}:{}", nama_berkas(b), l))));
            if let Some(isi) = baris_sumber(b, *l).filter(|i| !i.is_empty()) { s.push_str(&format!("           | {}\n", lolos_utuh(&isi))); }
        }
    }
    if h.semua < SEDIKIT { s.push_str(pilih("\nsampelnya sedikit, jadi persennya kasar; beri program kerja yang lebih lama\n", "\nthere are few samples, so the percentages are rough; give the program more work\n")); }
    s
}

/// Semua fungsi dan baris, bukan cuma sepuluh: penyaringnya milik alat yang membaca.
fn sebagai_json(h: &Hasil, kode: i32, info_debug: bool) -> String {
    let fungsi: Vec<String> = h.fungsi.iter().map(|((f, dari), n)| {
        let (asal, berkas) = match dari {
            Dari::Berkas(b) => ("program", json(b)), Dari::Program => ("program", "null".into()), Dari::Runtime => ("runtime", "null".into()),
            Dari::Pustaka => ("pustaka", "null".into()), Dari::TakBernama => ("tak_bernama", "null".into()), Dari::Luar => ("luar", "null".into()),
        };
        format!("{{\"nama\":{},\"asal\":\"{}\",\"berkas\":{},\"sampel\":{}}}", if f.is_empty() { "null".into() } else { json(f) }, asal, berkas, n)
    }).collect();
    let baris: Vec<String> = h.baris.iter().map(|((b, l), n)| format!("{{\"berkas\":{},\"baris\":{},\"sumber\":{},\"sampel\":{}}}",
        json(b), l, baris_sumber(b, *l).map_or("null".into(), |i| json(&i)), n)).collect();
    format!("{{\"kode\":{},\"sampel\":{},\"info_debug\":{},\"fungsi\":[{}],\"baris\":[{}]}}", kode, h.semua, info_debug, fungsi.join(","), baris.join(","))
}

/// `perf` yang benar-benar boleh merekam di mesin ini; dicoba dulu supaya galatnya tidak bercampur keluaran program.
fn perf_siap(kerja: &Kerja) -> Result<OsString, String> {
    let perf = std::env::var_os("JRGI_PERF").filter(|p| !p.is_empty()).unwrap_or_else(|| "perf".into());
    let berhasil = |c: &mut Command| c.stdin(Stdio::null()).output().is_ok_and(|o| o.status.success());
    if !berhasil(Command::new(&perf).arg("--version")) {
        return Err("`jrgi profil` butuh perf, dan perf tidak ditemukan\nbantuan: pasang paket `linux-perf` atau `linux-tools`, atau tunjuk lewat JRGI_PERF".into());
    }
    if !berhasil(Command::new(&perf).args(["record", "-q", "--all-user", "-o"]).arg(kerja.0.join("coba.data")).args(["--", "true"])) {
        let batas = std::fs::read_to_string("/proc/sys/kernel/perf_event_paranoid").unwrap_or_default();
        return Err(format!("perf tidak diizinkan merekam di mesin ini (kernel.perf_event_paranoid = {})\nbantuan: pemilik mesin bisa menurunkannya jadi 2 lewat `sysctl`",
            if batas.trim().is_empty() { "?" } else { batas.trim() }));
    }
    Ok(perf)
}

/// `ke_json`: satu baris terakhir di stderr; stdout tetap milik program.
pub(super) fn profil(app: &Path, argumen: &[String], ke_json: bool) -> Result<i32, String> {
    let isi = super::muat(app)?;
    let l = super::periksa(&isi)?;
    if !l.ada_simbol { return Err("tabel simbol biner ini sudah dibuang (`--strip`), jadi nama fungsinya tidak bisa dibaca".into()); }
    let e = Elf::baca(&isi)?;
    let app = std::fs::canonicalize(app).map_err(|e| format!("`{}` tidak bisa dibaca ({})", lolos_utuh(&app.to_string_lossy()), crate::host::galat_io(&e)))?;
    let kerja = folder_kerja()?;
    let perf = perf_siap(&kerja)?;
    // Diperiksa sebelum programnya jalan: programnya bisa lama, dan hasilnya tidak boleh hilang karena gdb tidak ada.
    let gdb = if l.versi.is_some() { Some(gdb_siap()?) } else { None };
    let data = kerja.0.join("perf.data");
    let gagal = |e: std::io::Error| format!("perf tidak bisa dijalankan ({})", crate::host::galat_io(&e));
    // `--all-user`: jawabannya sama di mesin yang mengizinkan kernel dan yang tidak, tanpa peringatan perf di layar program.
    let st = tahan_ctrl_c(|| Command::new(&perf).args(["record", "-q", "--all-user", "-F", "997", "-o"]).arg(&data).arg("--").arg(&app).args(argumen).status())
        .map_err(gagal)?;
    let o = Command::new(&perf).args(["script", "-f", "-F", "pid,ip", "--show-mmap-events", "-i"]).arg(&data).stdin(Stdio::null()).output().map_err(gagal)?;
    if !o.status.success() { return Err("rekaman perf tidak bisa dibaca".into()); }
    let s = baca_perf(&String::from_utf8_lossy(&o.stdout), &app.to_string_lossy());
    if s.di.is_empty() && s.luar == 0 { return Err("program ini selesai sebelum sempat disampel; beri kerja yang lebih lama".into()); }
    let tempat = match &gdb { Some(g) => tanya_gdb(g, &kerja, &app, s.di.keys().filter_map(|o| e.alamat(*o)))?, None => Tempat::new() };
    let h = hitung(&e, &s, &tempat);
    #[allow(unused_mut)]
    let mut kode = st.code().unwrap_or(1);
    #[cfg(unix)]
    if let Some(s) = std::os::unix::process::ExitStatusExt::signal(&st) { kode = 128 + s; }
    if ke_json { eprintln!("\n{}", sebagai_json(&h, kode, gdb.is_some())); return Ok(kode); }
    eprint!("\n{}", sebagai_teks(&h));
    if gdb.is_none() {
        eprintln!("{}", pilih("\nbaris sumbernya tidak ada: biner ini tanpa info debug JRG (bangun dengan `--emit-llvm -g -O3`)",
            "\nno source lines: this binary has no JRG debug info (build with `--emit-llvm -g -O3`)"));
    }
    Ok(kode)
}

/// Ctrl-C selama merekam menghentikan program dan perf, bukan `jrgi`: server tidak punya cara lain untuk selesai.
#[cfg(unix)]
fn tahan_ctrl_c<T>(f: impl FnOnce() -> T) -> T {
    extern "C" fn diam(_: i32) {}
    unsafe extern "C" { fn signal(nomor: i32, tangan: usize) -> usize; }
    // Penangan kosong, bukan SIG_IGN: yang diabaikan ikut terwaris ke program, penangan tidak.
    let lama = unsafe { signal(2, diam as extern "C" fn(i32) as usize) };
    let h = f();
    unsafe { signal(2, lama); }
    h
}

#[cfg(not(unix))]
fn tahan_ctrl_c<T>(f: impl FnOnce() -> T) -> T { f() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampel_dicocokkan_lewat_peta_memori() {
        let s = "perf 12 1.0: PERF_RECORD_MMAP2 12/12: [0x5000(0x1000) @ 0x800 08:01 77 0]: r-xp /tmp/app saya\n\
            app 12 1.0: PERF_RECORD_MMAP2 12/12: [0x9000(0x1000) @ 0 08:01 78 0]: r-xp /lib/libc.so.6\n\
            \x20  12     5010\n   12     5010 \n   12     5fff\n   12     6000\n   12     9004\n   13     5010\n\n 12 ffffffff81000000\nrusak\n 12 zz\n";
        assert_eq!(baca_perf(s, "/tmp/app saya"), Sampel { di: BTreeMap::from([(0x810, 2), (0x17ff, 1)]), luar: 4 });
        for n in 0..s.len() { let _ = baca_perf(&s[..n], "/tmp/app saya"); }
    }
}
