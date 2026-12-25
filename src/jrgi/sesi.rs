// src/jrgi/sesi.rs — `jrgi debug`: sesi interaktif; perintahnya dibaca di sini, dikerjakan `gdb_jejak.py` di dalam gdb.

use std::io::{BufRead, BufReader, IsTerminal, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

use super::jalan::{baca_rekaman, kepala, lokal, nilai_tampil, saring, sebagai_teks, siapkan, sumber, Bingkai, Rekaman, Siap, Sumber};
use crate::kutip_inti::{kutip, lolos_utuh};
use crate::terjemah::{pilih, t};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Aksi { Henti, Hapus, Langkah, Masuk, Keluar, Lanjut, Lihat, Lokal, Jejak, Naik, Turun, Bantuan, Selesai }

/// Nama Indonesia, nama Inggris, singkatan gdb.
static PERINTAH: [(Aksi, &[&str], &str, &str); 13] = [
    (Aksi::Henti, &["henti", "break", "b"], "henti 12 | henti berkas.jrg:12 | henti fungsi", "break 12 | break file.jrg:12 | break function"),
    (Aksi::Hapus, &["hapus", "delete", "d"], "hapus 1: buang titik henti nomor 1", "delete 1: remove breakpoint number 1"),
    (Aksi::Lanjut, &["lanjut", "continue", "c"], "lanjut: jalan sampai titik henti, galat, atau selesai", "continue: run until a breakpoint, an error, or the end"),
    (Aksi::Langkah, &["langkah", "next", "n"], "langkah: satu baris, panggilan dilewati utuh", "next: one line, stepping over calls"),
    (Aksi::Masuk, &["masuk", "step", "s"], "masuk: satu baris, masuk ke fungsi yang dipanggil", "step: one line, stepping into calls"),
    (Aksi::Keluar, &["keluar", "finish", "out"], "keluar: jalan sampai fungsi ini kembali ke pemanggilnya", "finish: run until this function returns to its caller"),
    (Aksi::Lihat, &["lihat", "print", "p"], "lihat x | lihat x.field | lihat x[2] | lihat x[\"kunci\"]", "print x | print x.field | print x[2] | print x[\"key\"]"),
    (Aksi::Lokal, &["lokal", "locals"], "lokal: semua variabel di fungsi ini", "locals: every variable in this function"),
    (Aksi::Jejak, &["jejak", "trace", "bt"], "jejak: siapa memanggil siapa, dengan variabelnya", "trace: who called whom, with their variables"),
    (Aksi::Naik, &["naik", "up"], "naik: pindah ke pemanggilnya", "up: move to the caller"),
    (Aksi::Turun, &["turun", "down"], "turun: kembali ke yang dipanggil", "down: move back to the callee"),
    (Aksi::Bantuan, &["bantuan", "help", "h", "?"], "bantuan: daftar ini", "help: this list"),
    (Aksi::Selesai, &["selesai", "quit", "q"], "selesai: hentikan program dan tutup sesi", "quit: stop the program and close the session"),
];

/// `x.a[2]["k"]` jadi nama dan langkahnya; langkah `.a`, `#2` (bilangan), `"k` (kunci teks).
fn urai_jalur(s: &str) -> Option<(String, Vec<String>)> {
    let nama_sah = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_');
    let potong = |s: &str| s.find(['.', '[']).unwrap_or(s.len());
    let s = s.trim();
    let (nama, mut sisa) = s.split_at(potong(s));
    let nama = nama.trim_end();
    if !nama_sah(nama) || nama.starts_with(|c: char| c.is_ascii_digit()) { return None; }
    let mut h = Vec::new();
    while !sisa.is_empty() {
        if let Some(r) = sisa.strip_prefix('.') {
            let (f, r) = r.split_at(potong(r));
            if !nama_sah(f.trim_end()) { return None; }
            h.push(format!(".{}", f.trim_end()));
            sisa = r;
        } else {
            let r = sisa.strip_prefix('[')?.trim_start();
            let r = if let Some(r) = r.strip_prefix('"') {
                let (k, r) = r.split_once('"')?;
                // Kunci ber-escape atau bertab tidak bisa dikirim apa adanya: ditolak, bukan diubah.
                if k.contains(['\\', '\t']) { return None; }
                h.push(format!("\"{}", k));
                r
            } else {
                let i = r.find(']')?;
                h.push(format!("#{}", r[..i].trim().parse::<i64>().ok()?));
                &r[i..]
            };
            sisa = r.trim_start().strip_prefix(']')?.trim_start();
        }
    }
    Some((nama.to_string(), h))
}

/// Satu baris dari stdin tanpa penyangga: sisanya milik program yang sedang diperiksa.
fn baca_baris() -> Option<String> {
    use std::os::fd::FromRawFd;
    let mut f = std::mem::ManuallyDrop::new(unsafe { std::fs::File::from_raw_fd(0) });
    let (mut b, mut satu) = (Vec::new(), [0u8]);
    loop {
        match f.read(&mut satu) {
            Ok(1) if satu[0] == b'\n' => break,
            Ok(1) => b.push(satu[0]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            _ if b.is_empty() => return None,
            _ => break,
        }
    }
    Some(String::from_utf8_lossy(&b).into_owned())
}

/// `buntung`: jawaban yang baru separuh datang.
pub(super) struct Gdb { kirim: UnixStream, terima: BufReader<UnixStream>, anak: std::process::Child, buntung: Vec<u8> }

const PUTUS: &str = "gdb berhenti di tengah sesi";

impl Drop for Gdb {
    fn drop(&mut self) {
        // Soket yang tertutup menghentikan gdb, dan gdb membawa serta programnya.
        let _ = self.kirim.shutdown(std::net::Shutdown::Both);
        for _ in 0..150 {
            if !matches!(self.anak.try_wait(), Ok(None)) { return; }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let _ = self.anak.kill();
        let _ = self.anak.wait();
    }
}

impl Gdb {
    pub fn kirim(&mut self, p: &[&str]) -> Result<(), String> {
        self.kirim.write_all(format!("{}\n", p.join("\t")).as_bytes()).map_err(|_| PUTUS.to_string())
    }

    /// `None` = belum ada jawaban dalam batas tunggu soketnya (cuma `dap` yang memasangnya).
    pub fn terima(&mut self) -> Result<Option<Rekaman>, String> {
        use std::io::ErrorKind::{Interrupted, TimedOut, WouldBlock};
        loop {
            match self.terima.read_until(b'\n', &mut self.buntung) {
                Ok(0) => return Err(PUTUS.into()),
                Ok(_) if self.buntung == b".\n" || self.buntung.ends_with(b"\n.\n") => {
                    let h = std::mem::take(&mut self.buntung);
                    return Ok(Some(baca_rekaman(&String::from_utf8_lossy(&h[..h.len() - 2]))));
                }
                Ok(_) => {}
                Err(e) if e.kind() == Interrupted => {}
                Err(e) if matches!(e.kind(), WouldBlock | TimedOut) => return Ok(None),
                Err(_) => return Err(PUTUS.into()),
            }
        }
    }

    pub fn minta(&mut self, p: &[&str]) -> Result<Rekaman, String> {
        self.kirim(p)?;
        loop { if let Some(r) = self.terima()? { return Ok(r); } }
    }
}

fn tampil(s: &str) { crate::host::tulis(s); crate::host::siram(); }

fn bingkai(r: &Rekaman) -> Option<&Bingkai> { r.gagal.first().and_then(|g| g.first()) }

/// Sesudah program bergerak: berhenti di mana dan kenapa, atau kode keluarnya kalau sudah selesai.
fn sesudah_gerak(r: &Rekaman) -> Result<Option<i32>, String> {
    if let Some(k) = r.kode {
        tampil(&format!("{}\n", t(&format!("program selesai (kode {})", k))));
        return Ok(Some(k));
    }
    if let Some(s) = r.sinyal {
        tampil(&format!("{}\n", t(&format!("program dihentikan sinyal {} sebelum selesai", s))));
        return Ok(Some(128 + s));
    }
    if r.henti.is_none() {
        return Err(format!("gdb tidak bisa menjalankan programnya sampai selesai ({})", lolos_utuh(r.galat.as_deref().unwrap_or("?"))));
    }
    if r.henti.as_deref() == Some("gagal") { tampil(pilih("program gagal di sini:\n", "the program failed here:\n")); }
    tempat(r);
    Ok(None)
}

fn tempat(r: &Rekaman) {
    match bingkai(r) {
        Some(b) => tampil(&kepala(b, sumber(b).as_deref())),
        None => tampil(pilih("berhenti di luar kode program\n", "stopped outside the program's code\n")),
    }
}

pub(super) fn lihat(g: &mut Gdb, apa: &str) -> Result<String, String> {
    let Some((nama, langkah)) = urai_jalur(apa) else {
        return Err("yang bisa dilihat: nama variabel, diikuti `.field`, `[2]`, atau `[\"kunci\"]` bila perlu".into());
    };
    let r = g.minta(&["tempat"])?;
    let b = bingkai(&r).ok_or("tidak ada fungsi program yang sedang berhenti")?;
    let s = sumber(b).as_deref().and_then(Sumber::baca);
    let hidup = saring(b, s.as_ref());
    let Some(v) = hidup.iter().find(|v| v.nama == nama) else {
        return Err(format!("`{}` tidak ada atau belum berisi di baris ini", lolos_utuh(&nama)));
    };
    let dari = v.baris.to_string();
    let mut p = vec!["lihat", dari.as_str(), nama.as_str()];
    p.extend(langkah.iter().map(|l| l.as_str()));
    let r = g.minta(&p)?;
    match (r.nilai, r.galat.as_deref()) {
        (Some(n), _) => Ok(nilai_tampil(&n)),
        (None, Some("kunci")) => Err("kunci itu tidak ada di dict-nya".into()),
        (None, Some("batas")) => Err("indeks itu di luar batas".into()),
        (None, Some("bukan_larik")) => Err("cuma larik dan dict yang bisa dilihat lewat `[..]`".into()),
        (None, Some("field")) => Err("field itu tidak ada, atau nilainya bukan struct atau tuple".into()),
        (None, g) => Err(format!("gdb menolak perintah ini ({})", lolos_utuh(g.unwrap_or("?")))),
    }
}

/// Menjalankan gdb dan menyambung ke skripnya. `batas`: lama `terima` menunggu sebelum menjawab `None`.
pub(super) fn sambung(siap: &Siap, mut c: std::process::Command, batas: Option<std::time::Duration>) -> Result<Gdb, String> {
    let soket = siap.kerja.0.join("soket");
    let gagal = |e: std::io::Error| format!("gdb tidak bisa dijalankan ({})", crate::host::galat_io(&e));
    let dengar = UnixListener::bind(&soket).map_err(gagal)?;
    dengar.set_nonblocking(true).map_err(gagal)?;
    // Keluaran program per baris: urutannya harus cocok dengan langkah yang sedang dilihat.
    let mut anak = c.env("JRGI_SOKET", &soket).env("JRG_STDOUT", "baris").spawn().map_err(gagal)?;
    let s = loop {
        if let Ok((s, _)) = dengar.accept() { break s; }
        if let Ok(Some(st)) = anak.try_wait() {
            return Err(format!("gdb berhenti sebelum programnya mulai (kode {})", st.code().unwrap_or(-1)));
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    s.set_nonblocking(false).map_err(gagal)?;
    s.set_read_timeout(batas).map_err(gagal)?;
    Ok(Gdb { terima: BufReader::new(s.try_clone().map_err(gagal)?), kirim: s, anak, buntung: Vec::new() })
}

pub(super) fn debug(berkas: &Path, argumen: &[String]) -> Result<i32, String> {
    let siap = match siapkan(berkas) { Ok(s) => s, Err(e) => return e };
    let mut g = sambung(&siap, siap.perintah(argumen), None)?;
    let nama = berkas.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let terminal = std::io::stdin().is_terminal();
    if terminal { tampil(pilih("`bantuan` menampilkan daftar perintah\n", "`help` shows the command list\n")); }
    if let Some(k) = sesudah_gerak(&g.minta(&["mulai"])?)? { return Ok(k); }
    let mut akhir = String::new();
    loop {
        if terminal { tampil("(jrgi) "); }
        let Some(l) = baca_baris() else { return Ok(0) };
        // Baris kosong mengulang langkah terakhir, seperti gdb.
        let l = if l.trim().is_empty() { akhir.clone() } else { l.trim().to_string() };
        if l.is_empty() { continue; }
        let (kata, sisa) = l.split_once(char::is_whitespace).map_or((l.as_str(), ""), |(a, b)| (a, b.trim()));
        let Some((aksi, ..)) = PERINTAH.iter().find(|p| p.1.contains(&kata)) else {
            tampil(&format!("{}\n", t(&format!("perintah `{}` tidak dikenal; ketik `bantuan` untuk daftarnya", kutip(kata)))));
            continue;
        };
        akhir = if matches!(aksi, Aksi::Langkah | Aksi::Masuk | Aksi::Lanjut) { kata.to_string() } else { String::new() };
        let gerak = |g: &mut Gdb, p: &str| g.minta(&[p]).and_then(|r| sesudah_gerak(&r));
        let hasil: Result<(), String> = match aksi {
            Aksi::Selesai => return Ok(0),
            Aksi::Bantuan => { for p in &PERINTAH { tampil(&format!("  {}\n", pilih(p.2, p.3))); } Ok(()) }
            Aksi::Lanjut | Aksi::Langkah | Aksi::Masuk | Aksi::Keluar => {
                let p = match aksi { Aksi::Lanjut => "continue", Aksi::Langkah => "next", Aksi::Masuk => "step", _ => "finish" };
                match gerak(&mut g, p) { Ok(Some(k)) => return Ok(k), Ok(None) => Ok(()), Err(e) => Err(e) }
            }
            Aksi::Henti if !tempat_sah(sisa) =>
                Err("`henti` butuh satu tempat: nomor baris, `berkas.jrg:baris`, atau nama fungsi".into()),
            Aksi::Henti => {
                let angka = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
                let di = if angka(sisa) { format!("-source {} -line {}", petik(&nama), sisa) }
                    else if let Some((f, n)) = sisa.rsplit_once(':').filter(|(_, n)| angka(n)) { format!("-source {} -line {}", petik(f), n) }
                    else { format!("-function {}", petik(sisa)) };
                g.minta(&["henti", &di]).and_then(|r| match r.titik {
                    Some(n) => { tampil(&format!("{} {}: {}\n", pilih("titik henti", "breakpoint"), n, lolos_utuh(sisa))); Ok(()) }
                    None => Err(format!("tidak ada kode program di `{}`", kutip(sisa))),
                })
            }
            Aksi::Hapus => match sisa.parse::<u32>() {
                Err(_) => Err("`hapus` butuh nomor titik henti".into()),
                Ok(n) => g.minta(&["hapus", &n.to_string()]).and_then(|r| if r.galat.is_none() { Ok(()) } else { Err(format!("titik henti nomor {} tidak ada", n)) }),
            },
            Aksi::Lihat => lihat(&mut g, sisa).map(|n| tampil(&format!("{} = {}\n", lolos_utuh(sisa), n))),
            Aksi::Lokal => g.minta(&["tempat"]).map(|r| if let Some(b) = bingkai(&r) {
                let s = lokal(b, sumber(b).as_deref());
                tampil(if s.is_empty() { pilih("    belum ada variabel yang berisi\n", "    no variable has a value yet\n") } else { &s });
            }),
            Aksi::Jejak => g.minta(&["jejak"]).map(|r| tampil(&sebagai_teks(r.gagal.first().map_or(&[][..], |g| &g[..]), r.terpotong, &sumber))),
            Aksi::Naik | Aksi::Turun => g.minta(&["pindah", if *aksi == Aksi::Naik { "1" } else { "-1" }]).and_then(|r|
                if r.galat.is_some() { Err("sudah di ujung jejaknya".into()) } else { tempat(&r); Ok(()) }),
        };
        if let Err(e) = hasil { tampil(&format!("{}\n", t(&e))); }
        if matches!(g.anak.try_wait(), Ok(Some(_))) { return Err("gdb berhenti di tengah sesi".into()); }
    }
}

/// Yang bisa dititipkan ke gdb sebagai satu nama, bukan opsi, ekspresi, atau perintah.
pub(super) fn tempat_sah(s: &str) -> bool { !s.is_empty() && !s.contains(['\t', '\n', '\r', '"', '\'', '*', '\\']) && !s.starts_with('-') }

/// Satu kata untuk lokasi gdb, dengan kutip tunggal (kutipnya sendiri sudah ditolak pemanggil).
pub(super) fn petik(s: &str) -> String { format!("'{}'", s.trim()) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jalur_diurai_atau_ditolak() {
        let h = |s: &str| urai_jalur(s).map(|(n, l)| format!("{} {}", n, l.join(" ")));
        assert_eq!(h("x.a[2][ \"k y\" ].0[-1]").as_deref(), Some("x .a #2 \"k y .0 #-1"));
        assert_eq!(h(" nama ").as_deref(), Some("nama "));
        for s in ["", "1", "x.", "x[", "x[a]", "x[1", "x[\"a]", "f()", "x + 1", "x[1]y", "x[\"a\\n\"]"] { assert_eq!(h(s), None, "{}", s); }
    }

    #[test]
    fn nama_perintah_tidak_kembar() {
        let mut n: Vec<&str> = PERINTAH.iter().flat_map(|p| p.1.iter().copied()).collect();
        let banyak = n.len();
        n.sort();
        n.dedup();
        assert_eq!(n.len(), banyak);
    }
}
