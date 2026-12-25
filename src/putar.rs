// src/putar.rs — tanda hidup untuk langkah yang lama (cargo, clang, unduhan): tanpa ini `jrgm apk` diam belasan menit dan
// terlihat macet. Lambang dan daftar statusnya menyesuaikan layar; bukan terminal (IDE, pipa, CI) cuma satu baris per langkah.

use std::io::{BufReader, IsTerminal, Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::terjemah::pilih;

const BINGKAI: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
/// Konsol teks Linux dan terminal `dumb` tidak punya huruf braille.
const BINGKAI_ASCII: [&str; 4] = ["|", "/", "-", "\\"];

/// Monogram JG resmi (dari `.github/banner.jpg`), 16×7 sel braille.
const MONOGRAM: [&str; 7] = [
    "⠀⠀⠀⠀⢲⣶⡖⠀⣠⡴⠒⠛⠛⠲⣶⠀",
    "⠀⠀⠀⠀⢸⣿⡇⣼⡿⠀⠀⠀⠀⠀⠘⠀",
    "⠀⠀⠀⠀⢸⣿⣷⣿⡇⠀⠀⠀⢀⣀⣀⣀",
    "⣠⡦⠀⠀⢸⣿⡏⣿⣇⠀⠀⠀⠀⠈⣿⡟",
    "⠻⣇⠀⠀⣸⡿⠁⠘⢿⣆⡀⠀⠀⣴⠟⠁",
    "⠀⠉⠻⣿⣉⠀⠀⠀⠀⠈⣉⣿⠟⠉⠀⠀",
    "⠀⠀⠀⠀⠉⠛⠶⣤⠶⠛⠉⠀⠀⠀⠀⠀",
];
/// Lambang penuh: monogram di tengah cincin, 28×15 sel (56×60 titik).
const KOLOM: usize = 28;
const BARIS: usize = 15;
/// Langkah yang lebih pendek dari ini cukup satu baris, supaya layar tidak berkedip.
const TUNGGU_LAMBANG: Duration = Duration::from_millis(1200);

/// Tata letak menurut ukuran layar: laptop dan tablet, HP tegak, HP dengan papan ketik terbuka, sisanya satu baris.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Letak { Lebar, Tegak, Kecil, Baris }

fn letak(kolom: usize, baris: usize) -> Letak {
    match (kolom, baris) {
        (70.., 18..) => Letak::Lebar,
        (34.., 27..) => Letak::Tegak,
        (46.., 11..) => Letak::Kecil,
        _ => Letak::Baris,
    }
}

/// Monogram tanpa cincin untuk layar kecil; kilaunya menyapu dari kiri ke kanan.
fn monogram(t: f32) -> Vec<String> {
    MONOGRAM.iter().map(|b| b.chars().enumerate().map(|(k, c)| {
        if c == '\u{2800}' { return " ".to_string(); }
        let jarak = (k as f32 - (t * 14.0).rem_euclid(34.0)).abs();
        format!("\x1b[1;38;5;{}m{}\x1b[0m", if jarak < 1.5 { 230 } else if jarak < 3.5 { 180 } else { 173 }, c)
    }).collect()).collect()
}

/// Satu bingkai lambang pada detik ke-`t`: cincin luar lima ruas dan cincin garis yang berlawanan arah.
fn lambang(t: f32) -> Vec<String> {
    use std::f32::consts::TAU;
    // Tembaga gelap ke kilau: warna penuh kalau terminalnya bisa, kalau tidak palet 256.
    const PENUH: [&str; 5] = ["2;129;69;31", "2;165;96;47", "2;201;132;80", "2;214;185;154", "2;245;240;230"];
    const HEMAT: [&str; 5] = ["5;130", "5;130", "5;173", "5;180", "5;230"];
    let tembaga = if std::env::var("COLORTERM").is_ok_and(|c| c == "truecolor" || c == "24bit") { PENUH } else { HEMAT };
    let buka = (t / 0.9).min(1.0);
    let buka = 1.0 - (1.0 - buka).powi(3);
    (0..BARIS).map(|b| {
        let mut s = String::new();
        for k in 0..KOLOM {
            if (4..11).contains(&b) && (6..22).contains(&k) {
                let huruf = MONOGRAM[b - 4].chars().nth(k - 6).unwrap_or(' ');
                if huruf != '\u{2800}' { s.push_str(&format!("\x1b[1;38;5;230m{}\x1b[0m", huruf)); continue; }
            }
            let mut titik = 0u32;
            for (i, bit) in [1u32, 8, 2, 16, 4, 32, 64, 128].iter().enumerate() {
                let (x, y) = ((k * 2 + i % 2) as f32 - 27.5, (b * 4 + i / 2) as f32 - 29.5);
                let (r, sudut) = (x.hypot(y), y.atan2(x) / TAU + 0.5);
                let luar = (r - 26.5).abs() < 0.95 && ((sudut - t * 0.10) * 5.0).rem_euclid(1.0) < 0.86 * buka;
                let dalam = (r - 23.2).abs() < 0.75 && ((sudut + t * 0.06) * 30.0).rem_euclid(1.0) < 0.5 && sudut < buka;
                if luar || dalam { titik |= bit; }
            }
            if titik == 0 { s.push(' '); continue; }
            let sudut = (b as f32 * 4.0 - 28.0).atan2(k as f32 * 2.0 - 27.0);
            let kilau = (sudut - t * 1.6).cos().max(0.0).powi(3);
            let warna = tembaga[(kilau * 4.4) as usize];
            s.push_str(&format!("\x1b[38;{}m{}\x1b[0m", warna, char::from_u32(0x2800 + titik).unwrap_or(' ')));
        }
        s
    }).collect()
}

/// `12 dtk`, `3 mnt 05 dtk`.
pub fn lama(d: Duration) -> String {
    let s = d.as_secs();
    let (dtk, mnt) = (pilih("dtk", "s"), pilih("mnt", "min"));
    if s < 60 { format!("{} {}", s, dtk) } else { format!("{} {} {:02} {}", s / 60, mnt, s % 60, dtk) }
}

#[derive(Clone, Copy, PartialEq)]
enum Keadaan { Menunggu, Jalan, Selesai, Gagal }

/// Daftar status proses ini: `(judul, keterangan, keadaan)`, urut seperti dikerjakan.
static DAFTAR: Mutex<Vec<(String, String, Keadaan)>> = Mutex::new(Vec::new());

fn tandai(judul: &str, ket: String, keadaan: Keadaan) {
    let Ok(mut d) = DAFTAR.lock() else { return };
    match d.iter_mut().find(|x| x.0 == judul && x.2 != Keadaan::Selesai) {
        Some(x) => { x.1 = ket; x.2 = keadaan; }
        None => {
            // Langkah baru disisipkan sebelum yang masih menunggu.
            let i = if keadaan == Keadaan::Menunggu { d.len() } else { d.iter().position(|x| x.2 == Keadaan::Menunggu).unwrap_or(d.len()) };
            d.insert(i, (judul.to_string(), ket, keadaan));
        }
    }
}

/// Langkah yang sudah selesai sendiri tanpa `Putaran` (lexer, parser, pembuat IR).
pub fn catat(judul: &str, ket: String) { tandai(judul, ket, Keadaan::Selesai); }

/// Langkah yang pasti menyusul; judulnya sama dengan yang nanti dipakai `jalankan`.
pub fn rencana(judul: &str) { tandai(judul, String::new(), Keadaan::Menunggu); }

/// `(selesai, seluruhnya, yang sedang dikerjakan)` dari baris kemajuan cargo: `Building [==> ] 3/99: serde, syn`.
fn kemajuan_cargo(t: &str) -> Option<(usize, usize, &str)> {
    let (_, sisa) = t.strip_prefix("Building [")?.split_once("] ")?;
    let (angka, nama) = sisa.split_once(':').unwrap_or((sisa, ""));
    let (n, m) = angka.trim().split_once('/')?;
    Some((n.parse().ok()?, m.parse().ok()?, nama.trim()))
}

/// `s` dipotong ke `n` kolom layar, bukan `n` huruf: huruf lebar memakan dua.
fn potong(s: &str, n: usize) -> String {
    let mut sisa = n;
    s.chars().take_while(|c| { let l = crate::lebar::karakter(*c); let muat = l <= sisa; sisa = sisa.saturating_sub(l); muat }).collect()
}

/// Kolom layar sebuah baris berwarna: urutan `ESC [ … huruf` tidak memakan tempat.
fn lebar_tampil(s: &str) -> usize {
    let mut n = 0;
    let mut c = s.chars();
    while let Some(k) = c.next() {
        if k == '\x1b' { c.by_ref().skip(1).find(|x| x.is_ascii_alphabetic()); } else { n += crate::lebar::karakter(k); }
    }
    n
}

/// Baris yang ditempati gambar sebelumnya sesudah layarnya jadi `kolom`: terminal melipat ulang yang tidak muat lagi.
fn tinggi_terlipat(lebar: &[usize], kolom: usize) -> usize { lebar.iter().map(|l| l.div_ceil(kolom.max(1)).max(1)).sum() }

/// Daftar status di samping atau di bawah lambang: rincian langkah yang jalan, batang kemajuan, dan waktu. Paling banyak
/// `muat` langkah; kalau lebih, yang paling lama selesai yang disembunyikan.
fn panel(daftar: &[(String, String, Keadaan)], putar: &str, rincian: &str, maju: Option<(usize, usize)>, lewat: Duration, lebar: usize, muat: usize) -> Vec<String> {
    let warna = |k: &str, s: &str| format!("\x1b[{}m{}\x1b[0m", k, s);
    let mut b = vec![format!("{} {}", warna("1;38;5;230", "JRG++"), warna("38;5;137", env!("CARGO_PKG_VERSION")))];
    if muat > 4 { b.push(String::new()); }
    for (judul, ket, keadaan) in &daftar[daftar.len().saturating_sub(muat)..] {
        let isi = potong(&if ket.is_empty() { judul.clone() } else { format!("{} · {}", judul, ket) }, lebar.saturating_sub(2));
        match keadaan {
            Keadaan::Selesai => b.push(format!("{} {}", warna("38;5;173", "✓"), warna("38;5;180", &isi))),
            Keadaan::Gagal => b.push(format!("{} {}", warna("38;5;167", "✗"), isi)),
            Keadaan::Menunggu => b.push(warna("2;38;5;137", &format!("· {}", isi))),
            Keadaan::Jalan => {
                b.push(format!("{} {}", warna("38;5;230", putar), warna("1;38;5;230", &isi)));
                b.push(warna("38;5;137", &format!("  {}", potong(rincian, lebar.saturating_sub(2)))));
            }
        }
    }
    b.push(String::new());
    let waktu = lama(lewat);
    b.push(match maju {
        Some((n, dari)) => {
            let angka = format!("{}/{} · ", n, dari);
            // Batangnya mengalah: angka dan waktu harus utuh di layar sempit.
            let panjang = lebar.saturating_sub(angka.chars().count() + waktu.chars().count() + 1).min(20);
            let penuh = panjang * n.min(dari) / dari.max(1);
            let batang = format!("{}{} ", warna("38;5;173", &"━".repeat(penuh)), warna("2;38;5;137", &"─".repeat(panjang - penuh)));
            format!("{}{}{}", if panjang == 0 { "" } else { &batang }, angka, warna("38;5;173", &waktu))
        }
        None => warna("38;5;173", &waktu),
    });
    b
}

/// Kursor dari ujung gambar sebelumnya kembali ke awal baris pertamanya.
fn ke_puncak(lebar: &[usize], kolom: usize) -> String {
    match tinggi_terlipat(lebar, kolom) { 0 | 1 => "\r".into(), n => format!("\r\x1b[{}A", n - 1) }
}

/// Gambar utuh untuk sebuah tata letak: tingginya tetap selama tata letaknya sama.
fn gambar(l: Letak, t: f32, kolom: usize, panel: impl Fn(usize, usize) -> Vec<String>) -> Vec<String> {
    let samping = |lambang: Vec<String>, kosong: usize, sela: &str, kanan: Vec<String>| -> Vec<String> {
        lambang.iter().enumerate().map(|(b, g)| {
            let teks = b.checked_sub(kosong).and_then(|b| kanan.get(b)).map_or("", |t| t.as_str());
            format!(" {}{}{}", g, sela, teks)
        }).collect()
    };
    match l {
        Letak::Lebar => samping(lambang(t), 1, "   ", panel(kolom - KOLOM - 6, 7)),
        Letak::Kecil => {
            let mut m = monogram(t);
            m.push(" ".repeat(16));
            samping(m, 0, "  ", panel(kolom - 21, 4))
        }
        _ => {
            let kiri = " ".repeat((kolom - KOLOM) / 2);
            let mut h: Vec<String> = lambang(t).iter().map(|b| format!("{}{}", kiri, b)).collect();
            h.push(String::new());
            h.extend(panel(kolom - 3, 4).iter().map(|b| format!(" {}", b)));
            h.resize(BARIS + 9, String::new());
            h
        }
    }
}

/// Satu langkah yang sedang berjalan. Dibuang = baris putarnya dihapus.
pub struct Putaran {
    judul: String,
    mulai: Instant,
    rincian: Arc<Mutex<String>>,
    maju: Arc<Mutex<Option<(usize, usize)>>>,
    henti: Arc<AtomicBool>,
    utas: Option<std::thread::JoinHandle<()>>,
}

impl Putaran {
    /// Mulai menampilkan `judul` di stderr.
    pub fn mulai(judul: &str) -> Putaran { Putaran::mulai_dgn(judul, true) }

    /// `umumkan` = tulis satu baris pembuka kalau stderr bukan terminal.
    fn mulai_dgn(judul: &str, umumkan: bool) -> Putaran {
        tandai(judul, String::new(), Keadaan::Jalan);
        let maju: Arc<Mutex<Option<(usize, usize)>>> = Arc::new(Mutex::new(None));
        let rincian = Arc::new(Mutex::new(String::new()));
        let henti = Arc::new(AtomicBool::new(false));
        let mulai = Instant::now();
        let terminal = std::io::stderr().is_terminal() && std::env::var_os("JRG_TANPA_PUTAR").is_none();
        let utas = if terminal {
            let (j, r, h, m) = (judul.to_string(), rincian.clone(), henti.clone(), maju.clone());
            Some(std::thread::spawn(move || {
                let jenis = std::env::var("TERM").unwrap_or_default();
                let polos = jenis == "linux" || jenis == "dumb";
                let berwarna = !polos && std::env::var_os("NO_COLOR").is_none();
                let bingkai: &[&str] = if polos { &BINGKAI_ASCII } else { &BINGKAI };
                let mut i = 0;
                // Lebar tiap baris gambar terakhir: dasar untuk naik kembali ke puncaknya, juga sesudah layar diputar.
                let mut lama_lebar: Vec<usize> = Vec::new();
                // Langkah yang selesai seketika tidak berkedip di layar.
                std::thread::park_timeout(Duration::from_millis(120));
                while !h.load(Ordering::Relaxed) {
                    let (kolom, tinggi) = crate::term::ukuran();
                    let kolom = (kolom as usize).max(20);
                    let r = r.lock().map(|r| r.clone()).unwrap_or_default();
                    let m: Option<(usize, usize)> = m.lock().ok().and_then(|m| *m).filter(|m| m.1 > 1);
                    let daftar = DAFTAR.lock().map(|d| d.clone()).unwrap_or_default();
                    let lewat = mulai.elapsed();
                    let putar = bingkai[i % bingkai.len()];
                    let l = if berwarna && lewat >= TUNGGU_LAMBANG { letak(kolom, tinggi as usize) } else { Letak::Baris };
                    let baru = if l == Letak::Baris {
                        let mut baris = putar.to_string();
                        if let Some(k) = daftar.iter().position(|d| d.2 == Keadaan::Jalan).filter(|_| daftar.len() > 1) {
                            baris.push_str(&format!(" [{}/{}]", k + 1, daftar.len()));
                        }
                        baris.push_str(&format!(" {}", j));
                        if let Some((n, dari)) = m { baris.push_str(&format!(" {}/{}", n, dari)); }
                        baris.push_str(&format!(" ({})", lama(lewat)));
                        if !r.is_empty() { baris.push_str(" — "); baris.push_str(&r); }
                        vec![potong(&baris, kolom - 1)]
                    } else {
                        gambar(l, (lewat - TUNGGU_LAMBANG).as_secs_f32(), kolom, |lebar, muat| panel(&daftar, putar, &r, m, lewat, lebar, muat))
                    };
                    // Baris terakhir tanpa `\n`: di dasar layar itu menggulung sejarah tiap bingkai.
                    let layar = format!("{}{}\x1b[K\x1b[J", ke_puncak(&lama_lebar, kolom), baru.join("\x1b[K\n"));
                    lama_lebar = baru.iter().map(|b| lebar_tampil(b)).collect();
                    let _ = std::io::stderr().write_all(layar.as_bytes());
                    let _ = std::io::stderr().flush();
                    i += 1;
                    std::thread::park_timeout(Duration::from_millis(if l == Letak::Baris { 100 } else { 70 }));
                }
                let kolom = (crate::term::ukuran().0 as usize).max(20);
                if !lama_lebar.is_empty() { let _ = write!(std::io::stderr(), "{}\x1b[J", ke_puncak(&lama_lebar, kolom)); }
            }))
        } else {
            if umumkan { let _ = writeln!(std::io::stderr(), "{} ...", judul); }
            None
        };
        Putaran { judul: judul.to_string(), mulai, rincian, maju, henti, utas }
    }

    /// Ganti keterangan kecil di belakang judul (mis. baris `Compiling …` terakhir dari cargo).
    pub fn rinci(&self, teks: &str) {
        if let Ok(mut r) = self.rincian.lock() { *r = teks.trim().to_string(); }
    }

    /// Hentikan dan tulis satu baris hasil kalau langkahnya cukup lama untuk diingat.
    pub fn selesai(mut self, berhasil: bool) {
        let ada_terminal = self.utas.is_some();
        self.hentikan();
        let d = self.mulai.elapsed();
        tandai(&self.judul, lama(d), if berhasil { Keadaan::Selesai } else { Keadaan::Gagal });
        if ada_terminal && (d >= Duration::from_secs(2) || !berhasil) {
            let _ = writeln!(std::io::stderr(), "{} {} ({})", if berhasil { pilih("selesai:", "done:") } else { pilih("gagal:", "failed:") }, self.judul, lama(d));
        }
    }

    fn hentikan(&mut self) {
        self.henti.store(true, Ordering::Relaxed);
        if let Some(u) = self.utas.take() { u.thread().unpark(); let _ = u.join(); }
    }
}

impl Drop for Putaran {
    fn drop(&mut self) { self.hentikan(); }
}

/// Jalankan `cmd` sampai selesai di bawah sebuah `Putaran`, keluarannya ditampung untuk kalimat
/// gagal. Baris stderr terakhir yang berbunyi (`Compiling x`, `Downloading y`) jadi rinciannya.
pub fn jalankan(cmd: &mut Command, judul: &str) -> std::io::Result<std::process::Output> {
    jalankan_di(cmd, Putaran::mulai(judul))
}

/// Seperti `jalankan`, tapi tidak menulis apa pun kalau stderr bukan terminal, dan stdin tidak diwarisi (seperti `output`).
pub fn jalankan_diam(cmd: &mut Command, judul: &str) -> std::io::Result<std::process::Output> {
    jalankan_di(cmd.stdin(Stdio::null()), Putaran::mulai_dgn(judul, false))
}

fn jalankan_di(cmd: &mut Command, p: Putaran) -> std::io::Result<std::process::Output> {
    // Cargo hanya menghitung kemajuan ke pipa kalau diminta; program lain mengabaikan ini.
    if p.utas.is_some() { cmd.env("CARGO_TERM_PROGRESS_WHEN", "always").env("CARGO_TERM_PROGRESS_WIDTH", "80"); }
    let mut anak = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let stdout = anak.stdout.take();
    let pembaca_out = std::thread::spawn(move || {
        let mut v = Vec::new();
        if let Some(mut s) = stdout { let _ = s.read_to_end(&mut v); }
        v
    });
    let mut galat = Vec::new();
    if let Some(s) = anak.stderr.take() {
        let mut baris = Vec::new();
        for byte in BufReader::new(s).bytes().map_while(Result::ok) {
            baris.push(byte);
            if byte != b'\n' && byte != b'\r' { continue; }
            let teks = String::from_utf8_lossy(&baris).replace("\x1b[K", "");
            let t = teks.trim();
            if let Some((n, dari, nama)) = kemajuan_cargo(t) {
                if let Ok(mut m) = p.maju.lock() { *m = Some((n, dari)); }
                if !nama.is_empty() { p.rinci(nama); }
                baris.clear();
                continue;
            }
            // Begitu cargo menghitung sendiri, nama paketnya dari situ; baris lainnya isi peringatan rustc.
            let dihitung = p.maju.lock().map_or(false, |m| m.is_some());
            if !t.is_empty() && !dihitung { p.rinci(t); }
            galat.extend_from_slice(&baris);
            baris.clear();
        }
        galat.extend_from_slice(&baris);
    }
    let status = anak.wait()?;
    let stdout = pembaca_out.join().unwrap_or_default();
    p.selesai(status.success());
    Ok(std::process::Output { status, stdout, stderr: galat })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gambar_muat_di_tiap_layar() {
        let d: Vec<_> = (0..9).map(|i| (format!("langkah yang judulnya panjang sekali nomor {}", i), "21 dtk".to_string(),
            match i { 7 => Keadaan::Jalan, 8 => Keadaan::Menunggu, _ => Keadaan::Selesai })).collect();
        for (kolom, baris) in [(200, 60), (100, 30), (80, 24), (70, 18), (69, 50), (55, 45), (45, 30), (34, 27), (60, 20), (46, 11)] {
            let l = letak(kolom, baris);
            assert_ne!(l, Letak::Baris, "{}x{}", kolom, baris);
            for maju in [None, Some((36, 79)), Some((1234, 5678))] {
                let g = gambar(l, 0.7, kolom, |lebar, muat| panel(&d, "⠋", "日本語 rincian yang panjang juga", maju, Duration::from_secs(4000), lebar, muat));
                assert!(g.len() < baris, "{:?} {}x{}: {} baris", l, kolom, baris, g.len());
                for b in &g { assert!(lebar_tampil(b) < kolom, "{:?} {}x{}: {:?}", l, kolom, baris, b); }
                let semua = g.join("\n");
                assert!(semua.contains("1;38;5;230mlangkah yang"), "{:?}: yang sedang jalan harus terlihat", l);
                assert!(semua.contains(&lama(Duration::from_secs(4000))), "{:?}: waktunya terpotong", l);
            }
        }
        for (kolom, baris) in [(30, 50), (45, 20), (80, 10), (20, 5)] { assert_eq!(letak(kolom, baris), Letak::Baris); }
    }

    #[test]
    fn puncak_dihitung_ulang_saat_layar_menyempit() {
        assert_eq!(ke_puncak(&[], 80), "\r");
        assert_eq!(ke_puncak(&[60, 0, 10], 80), "\r\x1b[2A");
        assert_eq!(ke_puncak(&[60, 0, 10], 40), "\r\x1b[3A");
        assert_eq!((lebar_tampil("\x1b[1;38;5;230mJRG\x1b[0m 日"), potong("a日b", 2)), (6, "a".to_string()));
    }

    #[test]
    fn kemajuan_cargo_dibaca_dan_baris_lain_dibiarkan() {
        assert_eq!(kemajuan_cargo("Building [=====>      ] 34/99: serde, syn(build)"), Some((34, 99, "serde, syn(build)")));
        assert_eq!(kemajuan_cargo("Building [> ] 0/1"), Some((0, 1, "")));
        assert_eq!(kemajuan_cargo("Compiling serde v1.0.0"), None);
        assert_eq!(kemajuan_cargo("error: Building [x] a/b: c"), None);
    }
}
