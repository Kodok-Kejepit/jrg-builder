// src/jrgi/mod.rs — `jrgi` (JRG Info): melihat biner dan program JRG tanpa mengubahnya. Rancangannya di dokumentasi/jrgi.md.

#[cfg(unix)]
mod dap;
mod elf;
mod jalan;
mod mati;
mod modul;
mod profil;
#[cfg(unix)]
mod sesi;

use std::io::Read;

use clap::{Parser, Subcommand};

use crate::kutip_inti::lolos_utuh;
use crate::terjemah::{pilih, t};
use elf::Elf;

#[derive(Parser, Debug)]
#[command(name = "jrgi", version = crate::versi(), about = "JRG Info: melihat biner dan program JRG, tidak pernah mengubahnya")]
struct Cli {
    #[command(subcommand)]
    perintah: Perintah,

    /// Bahasa pesan untuk jalan ini: en|id
    #[arg(long = "bahasa", visible_alias = "language", global = true, value_name = "BAHASA")]
    bahasa: Option<String>,
}

#[derive(Subcommand, Debug)]
enum Perintah {
    /// Isi sebuah biner hasil `--emit-llvm`: ukuran per bagian dan per asal, fungsi terbesar, info debug
    #[command(visible_alias = "binary")]
    Biner {
        berkas: std::path::PathBuf,
        /// Jawaban sebagai JSON
        #[arg(long)]
        json: bool,
        /// Semua fungsi, bukan cuma sepuluh yang terbesar
        #[arg(long, visible_alias = "all")]
        semua: bool,
    },
    /// Server Debug Adapter Protocol untuk editor, lewat stdin dan stdout (butuh gdb)
    Dap,
    /// Sesi interaktif: titik henti, langkah per baris, dan isi variabel (butuh gdb)
    Debug {
        berkas: std::path::PathBuf,
        /// Argumen untuk programnya, sesudah `--`
        #[arg(last = true)]
        argumen: Vec<String>,
    },
    /// Bangun program dengan `-g`, jalankan, dan kalau gagal tampilkan jejak panggilan dan isi variabelnya (butuh gdb)
    #[command(visible_alias = "run")]
    Jalan {
        berkas: std::path::PathBuf,
        /// Jawaban sebagai JSON: baris terakhir di stderr, karena stdout milik programnya
        #[arg(long)]
        json: bool,
        /// Argumen untuk programnya, sesudah `--`
        #[arg(last = true)]
        argumen: Vec<String>,
    },
    /// Bedah core dump: kenapa programnya mati, jejak panggilannya, dan isi variabelnya (butuh gdb)
    #[command(visible_alias = "dead")]
    Mati {
        /// Biner yang mati, dibangun dengan `--emit-llvm -g`
        berkas: std::path::PathBuf,
        /// Berkas core dump-nya
        core: std::path::PathBuf,
        /// Jawaban sebagai JSON
        #[arg(long)]
        json: bool,
    },
    /// Jalankan biner dan tampilkan fungsi dan baris JRG yang paling banyak memakan waktu (butuh perf)
    #[command(visible_alias = "profile")]
    Profil {
        berkas: std::path::PathBuf,
        /// Jawaban sebagai JSON: baris terakhir di stderr, karena stdout milik programnya
        #[arg(long)]
        json: bool,
        /// Argumen untuk programnya, sesudah `--`
        #[arg(last = true)]
        argumen: Vec<String>,
    },
}

/// Berkas yang lebih besar dari ini ditolak, bukan dimuat ke memori.
const BATAS: u64 = 1 << 30;

pub fn utama(argumen: Vec<String>) {
    let cli: Cli = crate::terjemah::urai_cli(argumen);
    let hasil = match cli.bahasa.as_deref() {
        Some(b) if crate::terjemah::Bahasa::dari_nama(b).is_none() => Err(format!("bahasa `{}` tidak ada. yang tersedia: en, id", b)),
        _ => match cli.perintah {
            Perintah::Biner { berkas, json, semua } => muat(&berkas).and_then(|b| periksa(&b)).map(|l| {
                let nama = berkas.file_name().unwrap_or_default().to_string_lossy().into_owned();
                if json { sebagai_json(&nama, &l, semua) } else { sebagai_teks(&nama, &l, semua) }
            }),
            #[cfg(unix)]
            Perintah::Debug { berkas, argumen } => match sesi::debug(&berkas, &argumen) {
                Ok(kode) => crate::host::keluar(kode),
                Err(e) => Err(e),
            },
            #[cfg(unix)]
            Perintah::Dap => { dap::dap(); Ok(String::new()) }
            #[cfg(not(unix))]
            Perintah::Dap => Err("`jrgi dap` belum ada di Windows".into()),
            #[cfg(not(unix))]
            Perintah::Debug { .. } => Err("`jrgi debug` belum ada di Windows".into()),
            Perintah::Mati { berkas, core, json } => mati::mati(&berkas, &core, json).map(|_| String::new()),
            Perintah::Profil { berkas, json, argumen } => match profil::profil(&berkas, &argumen, json) {
                Ok(kode) => crate::host::keluar(kode),
                Err(e) => Err(e),
            },
            Perintah::Jalan { berkas, json, argumen } => match jalan::jalan(&berkas, &argumen, json) {
                Ok(kode) => crate::host::keluar(kode),
                Err(e) => Err(e),
            },
        },
    };
    match hasil {
        Ok(s) => crate::host::tulis(&s),
        Err(e) => { eprintln!("jrgi: {}", t(&e)); crate::host::keluar(1); }
    }
    crate::host::keluar(0);
}

/// Diperiksa sebelum dibuka: membuka FIFO menunggu penulisnya tanpa batas.
fn berkas_biasa(p: &std::path::Path) -> Result<(), String> {
    let nama = lolos_utuh(&p.to_string_lossy());
    let m = std::fs::metadata(p).map_err(|e| format!("`{}` tidak bisa dibaca ({})", nama, crate::host::galat_io(&e)))?;
    if m.is_file() { Ok(()) } else { Err(format!("`{}` bukan berkas biasa", nama)) }
}

fn muat(p: &std::path::Path) -> Result<Vec<u8>, String> {
    let gagal = |e: std::io::Error| format!("`{}` tidak bisa dibaca ({})", lolos_utuh(&p.to_string_lossy()), crate::host::galat_io(&e));
    berkas_biasa(p)?;
    let mut b = Vec::new();
    std::fs::File::open(p).map_err(gagal)?.take(BATAS + 1).read_to_end(&mut b).map_err(gagal)?;
    if b.len() as u64 > BATAS { return Err("biner ini lebih dari 1 GiB, terlalu besar untuk `jrgi biner`".into()); }
    Ok(b)
}

/// Asal kode mesin di dalam biner. `TakBernama` = byte seksi kode yang tidak dimiliki simbol fungsi mana pun.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Asal { Program, Runtime, Pustaka, TakBernama }

const ASAL: [(Asal, &str, &str, &str); 4] = [
    (Asal::Program, "program", "program", "program"),
    (Asal::Runtime, "runtime", "runtime JRG", "JRG runtime"),
    (Asal::Pustaka, "pustaka", "pustaka Rust dan C", "Rust and C libraries"),
    (Asal::TakBernama, "tak_bernama", "tanpa nama", "unnamed"),
];

#[derive(Debug)]
struct Laporan {
    besar: u64,
    mesin: String,
    bit: u8,
    android: bool,
    /// Versi `jrgc` cuma tertulis di info debug `-g`.
    versi: Option<String>,
    debug_lain: bool,
    kode: u64,
    data: u64,
    debug: u64,
    simbol: u64,
    lain: u64,
    /// Memori bernilai nol saat mulai: tidak memakan tempat di berkas.
    nol: u64,
    ada_simbol: bool,
    fungsi: Vec<(String, u64, Asal)>,
    pustaka: Vec<String>,
    /// Dari catatan `-g`; `None` = binernya tidak membawanya.
    modul: Option<modul::Isi>,
}

impl Laporan {
    fn asal(&self, a: Asal) -> (u64, usize) {
        if a == Asal::TakBernama { return (self.kode.saturating_sub(self.fungsi.iter().map(|f| f.1).sum()), 0); }
        self.fungsi.iter().filter(|f| f.2 == a).fold((0, 0), |(b, n), f| (b + f.1, n + 1))
    }
}

/// Fungsi lokal ikut berkas asalnya: IR program (`*.ll`), runtime Rust (`jrgrt.*`), runtime C (`jaga-*.c`).
fn asal(e: &Elf, f: &elf::Fungsi) -> Asal {
    let dari = f.berkas.map_or("", |i| e.berkas[i].as_str());
    if ["jrg_", "jrg."].iter().any(|a| f.nama.starts_with(a)) || dari.starts_with("jrgrt.") || dari.starts_with("jaga") { Asal::Runtime }
    else if dari.ends_with(".ll") || f.nama == "main" { Asal::Program } else { Asal::Pustaka }
}

fn periksa(b: &[u8]) -> Result<Laporan, String> {
    let e = Elf::baca(b)?;
    let ada_jrg = |f: &elf::Fungsi| f.nama.starts_with("jrg_");
    if e.ada_simbol && !e.fungsi.iter().any(ada_jrg) {
        return Err("biner ini bukan buatan `jrgc`: tidak ada runtime JRG di dalamnya".into());
    }
    let jumlah = |f: &dyn Fn(&elf::Seksi) -> bool| e.seksi.iter().filter(|s| s.jenis != 8 && f(s)).fold(0u64, |a, s| a.saturating_add(s.uk));
    let kode = jumlah(&|s| s.bendera & 4 != 0);
    let data = jumlah(&|s| s.bendera & 2 != 0 && s.bendera & 4 == 0);
    let debug = jumlah(&|s| s.nama.starts_with(".debug_"));
    let simbol = jumlah(&|s| s.nama == ".symtab" || s.nama == ".strtab");
    let versi = e.seksi(".debug_str")?.and_then(|s| s.split(|c| *c == 0)
        .find_map(|t| std::str::from_utf8(t).ok()?.strip_prefix("jrgc ").filter(|v| v.starts_with(|c: char| c.is_ascii_digit())).map(str::to_string)));
    let mut fungsi: Vec<_> = e.fungsi.iter().map(|f| (crate::ruang_tipe::bersih(&f.nama).into_owned(), f.uk, asal(&e, f))).collect();
    fungsi.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(Laporan {
        besar: b.len() as u64,
        mesin: match e.mesin { 3 => "x86".into(), 40 => "arm".into(), 62 => "x86_64".into(), 183 => "aarch64".into(),
            243 => "riscv".into(), n => format!("e_machine {}", n) },
        bit: if e.bit64 { 64 } else { 32 },
        android: e.seksi.iter().any(|s| s.nama == ".note.android.ident"),
        debug_lain: versi.is_none() && debug > 0,
        versi, kode, data, debug, simbol,
        lain: (b.len() as u64).saturating_sub(kode.saturating_add(data).saturating_add(debug).saturating_add(simbol)),
        nol: e.seksi.iter().filter(|s| s.jenis == 8 && s.bendera & 2 != 0 && !s.nama.starts_with(".relro")).fold(0, |a, s| a.saturating_add(s.uk)),
        ada_simbol: e.ada_simbol,
        fungsi,
        pustaka: e.pustaka()?,
        modul: modul::baca(&e)?,
    })
}

fn ukuran(n: u64) -> String {
    match n {
        0..=1023 => format!("{} B", n),
        1024..=1048575 => format!("{:.1} KB", n as f64 / 1024.0),
        _ => format!("{:.1} MB", n as f64 / 1048576.0),
    }
}

fn sebagai_teks(nama: &str, l: &Laporan, semua: bool) -> String {
    let mut s = format!("{}: {}, {} {} bit{}\n", lolos_utuh(nama), ukuran(l.besar), l.mesin, l.bit, if l.android { ", Android" } else { "" });
    let mut baris = |k: &str, v: String| s.push_str(&format!("  {:<22}{}\n", k, v));
    baris(pilih("info debug", "debug info"), match (&l.versi, l.debug_lain) {
        (Some(v), _) => format!("{} (jrgc {})", pilih("ada", "yes"), lolos_utuh(v)),
        (None, true) => pilih("ada, tapi bukan dari `jrgc -g`", "yes, but not from `jrgc -g`").into(),
        _ => pilih("tidak ada (bangun dengan `--emit-llvm -g`)", "none (build with `--emit-llvm -g`)").into(),
    });
    let pustaka: Vec<String> = l.pustaka.iter().map(|p| lolos_utuh(p)).collect();
    baris(pilih("pustaka bersama", "shared libraries"), if pustaka.is_empty() { pilih("tidak ada", "none").into() } else { pustaka.join(", ") });
    s.push_str(pilih("\nisi berkas\n", "\nfile contents\n"));
    for (k, v) in [(pilih("kode mesin", "machine code"), l.kode), (pilih("data", "data"), l.data), (pilih("info debug", "debug info"), l.debug),
        (pilih("tabel simbol", "symbol table"), l.simbol), (pilih("lain-lain", "other"), l.lain)] {
        s.push_str(&format!("  {:<22}{:>10}\n", k, ukuran(v)));
    }
    s.push_str(&format!("  {:<22}{:>10}  {}\n", pilih("memori awal nol", "zeroed memory"), ukuran(l.nol), pilih("(tidak di berkas)", "(not in the file)")));
    if !l.ada_simbol {
        s.push_str(pilih("\ntabel simbolnya sudah dibuang (`--strip`), jadi asal kode dan daftar fungsi tidak bisa dibaca,\ndan tidak bisa dipastikan biner ini buatan `jrgc`\n",
            "\nthe symbol table was removed (`--strip`), so where the code comes from and the function list cannot be read,\nand it cannot be confirmed that `jrgc` made this binary\n"));
        return s;
    }
    s.push_str(pilih("\nkode mesin per asal\n", "\nmachine code by origin\n"));
    for (a, _, id, en) in ASAL {
        let (b, n) = l.asal(a);
        let n = if a == Asal::TakBernama { String::new() } else { format!("  {} {}", n, pilih("fungsi", "functions")) };
        s.push_str(&format!("  {:<22}{:>10}{}\n", pilih(id, en), ukuran(b), n));
    }
    s.push_str(&modul::sebagai_teks(l.modul.as_ref()));
    let program: Vec<_> = l.fungsi.iter().filter(|f| semua || f.2 == Asal::Program).collect();
    s.push_str(match semua { true => pilih("\nsemua fungsi\n", "\nall functions\n"), _ => pilih("\nfungsi program terbesar\n", "\nlargest program functions\n") });
    let batas = if semua { usize::MAX } else { 10 };
    for f in program.iter().take(batas) { s.push_str(&format!("  {:>10}  {}\n", ukuran(f.1), lolos_utuh(&f.0))); }
    if program.len() > batas { s.push_str(&format!("  {} {}\n", program.len() - batas, pilih("lagi; `--semua` menampilkan semuanya", "more; `--all` shows everything"))); }
    s
}

fn json(s: &str) -> String {
    let mut h = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => { h.push('\\'); h.push(c); }
            c if (c as u32) < 32 || c as u32 == 127 => h.push_str(&format!("\\u{:04x}", c as u32)),
            c => h.push(c),
        }
    }
    h.push('"');
    h
}

fn sebagai_json(nama: &str, l: &Laporan, semua: bool) -> String {
    let asal = |a: Asal| ASAL.iter().find(|x| x.0 == a).map_or("", |x| x.1);
    let per: Vec<String> = ASAL.iter().map(|(a, k, ..)| { let (b, n) = l.asal(*a); format!("\"{}\":{{\"byte\":{},\"fungsi\":{}}}", k, b, n) }).collect();
    let fungsi: Vec<String> = l.fungsi.iter().filter(|f| semua || f.2 == Asal::Program).take(if semua { usize::MAX } else { 10 })
        .map(|f| format!("{{\"nama\":{},\"byte\":{},\"asal\":\"{}\"}}", json(&f.0), f.1, asal(f.2))).collect();
    let tanpa = |s: String| if l.ada_simbol { s } else { "null".into() };
    format!("{{\"berkas\":{},\"byte\":{},\"mesin\":{},\"bit\":{},\"android\":{},\"info_debug\":{},\"versi_jrgc\":{},\"pustaka\":[{}],\
        \"isi\":{{\"kode\":{},\"data\":{},\"debug\":{},\"simbol\":{},\"lain\":{}}},\"memori_nol\":{},\"asal\":{},{},\"fungsi\":{}}}\n",
        json(nama), l.besar, json(&l.mesin), l.bit, l.android, l.debug > 0, l.versi.as_deref().map_or("null".into(), json),
        l.pustaka.iter().map(|p| json(p)).collect::<Vec<_>>().join(","), l.kode, l.data, l.debug, l.simbol, l.lain, l.nol,
        tanpa(format!("{{{}}}", per.join(","))), modul::sebagai_json(l.modul.as_ref()), tanpa(format!("[{}]", fungsi.join(","))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Biner rusak dijawab kalimat, tidak pernah panik: tiap potongan dan tiap byte yang dibalik dari kepala ELF kecil.
    #[test]
    fn biner_rusak_ditolak_tanpa_panik() {
        let mut e = vec![0u8; 64 + 3 * 64];
        e[..6].copy_from_slice(b"\x7fELF\x02\x01");
        e[18] = 62;
        e[40] = 64;
        (e[58], e[60], e[62]) = (64, 3, 1);
        let seksi = |e: &mut Vec<u8>, i: usize, jenis: u8, ofs: usize, uk: u8, taut: u8| {
            let k = 64 + i * 64;
            (e[k + 4], e[k + 24], e[k + 25], e[k + 32], e[k + 40]) = (jenis, ofs as u8, (ofs >> 8) as u8, uk, taut);
        };
        let ofs = e.len();
        seksi(&mut e, 1, 3, ofs, 8, 0);
        seksi(&mut e, 2, 2, ofs + 8, 24, 1);
        e.extend(b"\0jrg_x\0\0");
        let mut simbol = vec![0u8; 24];
        (simbol[0], simbol[4], simbol[6], simbol[16]) = (1, 0x12, 1, 5);
        e.extend(simbol);
        assert_eq!(periksa(&e).map(|l| l.fungsi.len()), Ok(1));
        for n in 0..e.len() { let _ = periksa(&e[..n]); }
        for i in 0..e.len() {
            for x in [0xff, 0x80, 1] { let mut r = e.clone(); r[i] ^= x; let _ = periksa(&r); }
        }
        assert!(periksa(b"MZ\x90").unwrap_err().contains("Windows"));
        assert!(periksa(b"package main\n").unwrap_err().contains("bukan biner"));
    }
}
