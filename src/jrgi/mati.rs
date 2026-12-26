// src/jrgi/mati.rs — `jrgi mati`: kenapa sebuah program mati, dibaca dari core dump-nya.
// Sinyal dan kecocokan binernya dibaca di sini tanpa gdb; jejak dan isi variabelnya lewat `gdb_jejak.py`.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use super::elf::{angka, RUSAK};
use super::jalan::{baca_rekaman, folder_kerja, gdb_siap, perintah_gdb, sebagai_json, sebagai_teks, sumber, Bingkai};
use super::json;
use crate::kutip_inti::lolos_utuh;
use crate::terjemah::pilih;

/// Catatan di core yang lebih besar dari ini ditolak, bukan dimuat ke memori.
const BATAS_CATATAN: u64 = 1 << 26;
const HALAMAN: usize = 4096;

#[derive(Debug, PartialEq)]
struct Core {
    sinyal: u32,
    /// Alamat yang disentuh; cuma ada kalau sinyalnya dari perangkat keras, bukan kiriman proses lain.
    alamat: Option<u64>,
    dikirim: bool,
    /// Halaman pertama biner seperti yang termuat saat program mati; `None` = tidak ikut disimpan.
    halaman: Option<Vec<u8>>,
}

fn ambil<R: Read + Seek>(f: &mut R, ofs: u64, uk: u64) -> Result<Vec<u8>, String> {
    let mut b = Vec::new();
    f.seek(SeekFrom::Start(ofs)).and_then(|_| f.take(uk).read_to_end(&mut b)).map_err(|_| RUSAK)?;
    if b.len() as u64 != uk { return Err(RUSAK.into()); }
    Ok(b)
}

/// Core bisa bergiga-giga, jadi cuma kepala, catatan, dan satu halamannya yang dibaca.
fn baca_core<R: Read + Seek>(f: &mut R) -> Result<Core, String> {
    let k = ambil(f, 0, 64).unwrap_or_default();
    if !k.starts_with(b"\x7fELF") || k[5] != 1 || angka(&k, 16, 2)? != 4 { return Err("berkas ini bukan core dump".into()); }
    let bit64 = k[4] == 2;
    let l = if bit64 { 8 } else { 4 };
    let (tabel, ent, mut n) = if bit64 { (angka(&k, 32, 8)?, angka(&k, 54, 2)?, angka(&k, 56, 2)?) }
        else { (angka(&k, 28, 4)?, angka(&k, 42, 2)?, angka(&k, 44, 2)?) };
    // Lebih dari 65534 segmen: jumlah aslinya di `sh_info` seksi nol.
    if n == 0xffff {
        let s = ambil(f, angka(&k, if bit64 { 40 } else { 32 }, l)?, if bit64 { 64 } else { 40 })?;
        n = angka(&s, if bit64 { 44 } else { 28 }, 4)?;
    }
    if ent < if bit64 { 56 } else { 32 } || n * ent > BATAS_CATATAN { return Err(RUSAK.into()); }
    let t = ambil(f, tabel, n * ent)?;
    let (mut muat, mut catatan) = (Vec::new(), Vec::new());
    for s in t.chunks_exact(ent as usize) {
        let (ofs, alamat, uk) = if bit64 { (angka(s, 8, 8)?, angka(s, 16, 8)?, angka(s, 32, 8)?) }
            else { (angka(s, 4, 4)?, angka(s, 8, 4)?, angka(s, 16, 4)?) };
        match angka(s, 0, 4)? {
            1 => muat.push((alamat, ofs, uk)),
            4 if uk <= BATAS_CATATAN => catatan.push((ofs, uk)),
            4 => return Err(RUSAK.into()),
            _ => {}
        }
    }
    let (mut sinyal, mut info, mut kepala) = (None, None, None);
    for (ofs, uk) in catatan {
        let b = ambil(f, ofs, uk)?;
        let mut i = 0;
        while i + 12 <= b.len() {
            let (nn, nd, jenis) = (angka(&b, i, 4)? as usize, angka(&b, i + 4, 4)? as usize, angka(&b, i + 8, 4)?);
            let d = i + 12 + nn.next_multiple_of(4);
            let isi = b.get(d..d + nd).ok_or(RUSAK)?;
            match jenis {
                // NT_PRSTATUS yang pertama milik thread yang membuat program mati.
                1 if sinyal.is_none() => sinyal = Some(angka(isi, 12, 2)? as u32),
                // NT_AUXV: AT_PHDR menunjuk tabel segmen biner di memori.
                6 => kepala = isi.chunks_exact(2 * l).find(|c| angka(c, 0, l) == Ok(3)).and_then(|c| angka(c, l, l).ok()),
                0x53494749 if info.is_none() => info = Some((angka(isi, 8, 4)? as u32 as i32, angka(isi, if bit64 { 16 } else { 12 }, l)?)),
                _ => {}
            }
            i = d + nd.next_multiple_of(4);
        }
    }
    let sinyal = sinyal.ok_or(RUSAK)?;
    let awal = kepala.and_then(|k| k.checked_sub(if bit64 { 64 } else { 52 }));
    let halaman = match awal.and_then(|a| muat.iter().find(|m| m.0 == a && m.2 >= HALAMAN as u64)) {
        Some(m) => Some(ambil(f, m.1, HALAMAN as u64)?).filter(|h| h.starts_with(b"\x7fELF")),
        None => None,
    };
    Ok(Core { sinyal, alamat: info.filter(|i| i.0 > 0 && matches!(sinyal, 7 | 11)).map(|i| i.1), dikirim: info.is_some_and(|i| i.0 <= 0 && i.0 != -6), halaman })
}

/// Halaman pertama memuat kepala, tabel segmen, dan sidik build: sama berarti biner yang sama. `None` = tidak bisa diperiksa.
fn cocok(c: &Core, app: &[u8]) -> Option<bool> {
    let h = c.halaman.as_ref()?;
    let n = HALAMAN.min(app.len());
    Some(h[..n] == app[..n])
}

fn nama_sinyal(n: u32) -> &'static str {
    match n { 3 => " (SIGQUIT)", 4 => " (SIGILL)", 5 => " (SIGTRAP)", 6 => " (SIGABRT)", 8 => " (SIGFPE)", 11 => " (SIGSEGV)", 7 => " (SIGBUS)",
        24 => " (SIGXCPU)", 25 => " (SIGXFSZ)", 31 => " (SIGSYS)", _ => "" }
}

/// `jejak`: `None` = biner tanpa info debug JRG. `berubah`: sumbernya lebih baru dari binernya.
fn laporan_json(c: &Core, sama: Option<bool>, jejak: Option<(String, bool, bool)>) -> String {
    let nama = nama_sinyal(c.sinyal).trim_matches([' ', '(', ')']);
    let (jejak, terpotong, berubah) = jejak.unwrap_or(("null".into(), false, false));
    format!("{{\"sinyal\":{},\"nama\":{},\"alamat\":{},\"dikirim\":{},\"cocok\":{},\"jejak\":{},\"terpotong\":{},\"sumber_berubah\":{}}}\n",
        c.sinyal, if nama.is_empty() { "null".into() } else { json(nama) }, c.alamat.map_or("null".into(), |a| json(&format!("0x{:x}", a))),
        c.dikirim, sama.map_or("null", |_| "true"), jejak, terpotong, berubah)
}

fn alasan(c: &Core) -> String {
    let mut s = format!("{} {}{}", pilih("program mati oleh sinyal", "the program was killed by signal"), c.sinyal, nama_sinyal(c.sinyal));
    if let Some(a) = c.alamat { s.push_str(&format!("{} 0x{:x}", pilih(": menyentuh memori yang bukan haknya di", ": it touched memory it may not use at"), a)); }
    if c.dikirim { s.push_str(pilih(", dikirim dari luar atau oleh programnya sendiri", ", sent from outside or by the program itself")); }
    s.push('\n');
    s
}

pub(super) fn mati(app: &Path, core: &Path, ke_json: bool) -> Result<(), String> {
    let isi = super::muat(app)?;
    let l = super::periksa(&isi)?;
    super::berkas_biasa(core)?;
    let gagal = |e: std::io::Error| format!("`{}` tidak bisa dibaca ({})", lolos_utuh(&core.to_string_lossy()), crate::host::galat_io(&e));
    let c = baca_core(&mut std::io::BufReader::new(std::fs::File::open(core).map_err(gagal)?))?;
    let sama = cocok(&c, &isi);
    // Biner lain menghasilkan jejak dan nilai karangan, jadi ditolak.
    if sama == Some(false) { return Err("core ini bukan dari biner itu: binernya lain, atau sudah dibangun ulang sesudah programnya mati".into()); }
    if ke_json && l.versi.is_none() { crate::host::tulis(&laporan_json(&c, sama, None)); return Ok(()); }
    if !ke_json { crate::host::tulis(&alasan(&c)); }
    if sama.is_none() && !ke_json { crate::host::tulis(pilih("core ini tidak menyimpan kepala binernya, jadi tidak bisa dipastikan keduanya cocok\n", "this core does not contain the binary's header, so it cannot be confirmed that the two match\n")); }
    if l.versi.is_none() {
        crate::host::tulis(pilih("jejaknya tidak bisa dibaca: biner ini tanpa info debug JRG (bangun dengan `--emit-llvm -g`)\n",
            "no trace: this binary has no JRG debug info (build with `--emit-llvm -g`)\n"));
        return Ok(());
    }
    crate::host::siram();
    let gdb = gdb_siap()?;
    let kerja = folder_kerja()?;
    let lapor = kerja.0.join("lapor");
    let o = perintah_gdb(&gdb, &kerja).arg(app).arg(core).env("JRGI_LAPOR", &lapor).env("JRGI_MATI", "1").stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("gdb tidak bisa dijalankan ({})", crate::host::galat_io(&e)))?;
    let r = baca_rekaman(&String::from_utf8_lossy(&std::fs::read(&lapor).unwrap_or_default()));
    let Some(g) = r.gagal.first() else {
        return Err(format!("gdb tidak bisa membaca core ini ({})", lolos_utuh(&r.galat.unwrap_or_else(|| o.status.to_string()))));
    };
    // Sumber yang lebih baru dari binernya tidak dipakai: barisnya sudah bergeser.
    let umur = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let basi = |b: &Bingkai| umur(Path::new(&b.berkas)).is_some_and(|s| umur(app).is_none_or(|a| s > a));
    let isi_sumber = |b: &Bingkai| if basi(b) { None } else { sumber(b) };
    if ke_json {
        crate::host::tulis(&laporan_json(&c, sama, Some((sebagai_json(g, &isi_sumber), r.terpotong, g.iter().any(basi)))));
        return Ok(());
    }
    crate::host::tulis(&format!("\n{}", sebagai_teks(g, r.terpotong, &isi_sumber)));
    if g.iter().any(basi) {
        crate::host::tulis(pilih("\nsumbernya berubah sesudah biner ini dibangun, jadi baris dan variabel lokalnya tidak ditampilkan, cuma parameter\n",
            "\nthe source changed after this binary was built, so source lines and local variables are not shown, only parameters\n"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Core 64 bit kecil: satu catatan (status, siginfo, auxv) dan satu halaman biner di 0x10000.
    fn core_kecil() -> Vec<u8> {
        let mut c = vec![0u8; 64 + 2 * 56];
        c[..6].copy_from_slice(b"\x7fELF\x02\x01");
        (c[16], c[32], c[54], c[56]) = (4, 64, 56, 2);
        let mut cat = Vec::new();
        let mut tambah = |jenis: u32, isi: &[u8]| {
            for x in [5, isi.len() as u32, jenis] { cat.extend(x.to_le_bytes()); }
            cat.extend(b"CORE\0\0\0\0");
            cat.extend(isi);
        };
        let mut status = [0u8; 16];
        status[12] = 11;
        tambah(1, &status);
        let mut info = [0u8; 24];
        (info[0], info[8], info[17]) = (11, 1, 0x20);
        tambah(0x53494749, &info);
        tambah(6, &[3u64.to_le_bytes(), 0x10040u64.to_le_bytes(), [0; 8], [0; 8]].concat());
        let mut segmen = |i: usize, jenis: u8, ofs: usize, alamat: u64, uk: usize| {
            let k = 64 + i * 56;
            c[k] = jenis;
            c[k + 8..k + 16].copy_from_slice(&(ofs as u64).to_le_bytes());
            c[k + 16..k + 24].copy_from_slice(&alamat.to_le_bytes());
            c[k + 32..k + 40].copy_from_slice(&(uk as u64).to_le_bytes());
        };
        segmen(0, 4, 176, 0, cat.len());
        segmen(1, 1, 176 + cat.len(), 0x10000, HALAMAN);
        c.extend(cat);
        c.extend(app_kecil());
        c
    }

    fn app_kecil() -> Vec<u8> { let mut a = vec![7u8; HALAMAN]; a[..4].copy_from_slice(b"\x7fELF"); a }

    #[test]
    fn core_dibaca_dan_yang_rusak_ditolak_tanpa_panik() {
        let baca = |b: &[u8]| baca_core(&mut std::io::Cursor::new(b));
        let c = core_kecil();
        let h = baca(&c).unwrap();
        assert_eq!((h.sinyal, h.alamat, h.dikirim), (11, Some(0x2000), false));
        let mut app = app_kecil();
        app.push(1);
        assert_eq!(cocok(&h, &app), Some(true));
        app[900] ^= 1;
        assert_eq!(cocok(&h, &app), Some(false));
        assert_eq!(cocok(&Core { halaman: None, ..h }, &app), None);
        for n in (0..700).chain([c.len() - 1]) { assert!(baca(&c[..n]).is_err(), "terpotong di {}", n); }
        for i in 0..520 { for x in [0xff, 0x80, 1] { let mut r = c.clone(); r[i] ^= x; let _ = baca(&r); } }
        assert!(baca(b"package main\n").unwrap_err().contains("bukan core dump"));
    }
}
