// runtime/src/bahasa.rs — bahasa galat biner `--emit-llvm`: aturan pilih yang sama dengan `jrgc` (`JRG_BAHASA`, lalu
// berkas setelan `jrgm language`, bawaan Inggris), tabel tersaring ditanam `jrgc` (`jrg_terjemah_pasang`).

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;
use core::ffi::c_void;

use crate::terjemah_inti::{self, Pola};

extern "C" {
    fn getenv(nama: *const u8) -> *const u8;
    fn fopen(jalur: *const u8, mode: *const u8) -> *mut c_void;
    fn fread(buf: *mut u8, ukuran: usize, n: usize, f: *mut c_void) -> usize;
    fn fclose(f: *mut c_void) -> i32;
}

extern "C" {
    /// Penerjemah `jrgc` di jembatan, null kalau pustakanya tidak ditautkan (`primitif.c` weak, IR mendefinisikannya).
    static jrg_terjemah_lain: Option<unsafe extern "C" fn(*const u8, i64, *mut i64) -> *const u8>;
}

/// (penunjuk, panjang DEFLATE, panjang asli): tabel ditanam terkompresi, dibongkar saat galat pertama yang diterjemahkan.
static mut TABEL: (*const u8, i64, i64) = (core::ptr::null(), 0, 0);
/// 0 = belum dibaca, 1 = Indonesia, 2 = Inggris.
static mut BAHASA: u8 = 0;
static mut POLA: Option<(Vec<Pola<'static>>, Vec<(&'static str, &'static str)>)> = None;

#[no_mangle]
pub unsafe extern "C" fn jrg_terjemah_pasang(p: *const u8, z: i64, n: i64) {
    TABEL = (p, z, n);
}

unsafe fn cstr<'a>(p: *const u8) -> Option<&'a [u8]> {
    if p.is_null() { return None; }
    let mut n = 0;
    while *p.add(n) != 0 { n += 1; }
    Some(core::slice::from_raw_parts(p, n))
}

/// Padanan `Bahasa::dari_nama`: `Some(true)` Inggris, `Some(false)` Indonesia.
fn dari_nama(s: &[u8]) -> Option<bool> {
    let s = core::str::from_utf8(s).ok()?.trim();
    let sama = |x: &str| s.eq_ignore_ascii_case(x);
    if sama("en") || sama("english") || sama("inggris") { return Some(true); }
    if sama("id") || sama("indonesia") || sama("indonesian") || sama("in") { return Some(false); }
    None
}

/// Tanpa alokasi: dipanggil juga saat memori sudah habis.
unsafe fn dari_setelan() -> Option<bool> {
    let mut jalur = [0u8; 1100];
    let mut n = 0;
    let mut tulis = |b: &[u8], n: &mut usize| -> Option<()> {
        if *n + b.len() >= jalur.len() { return None; }
        jalur[*n..*n + b.len()].copy_from_slice(b);
        *n += b.len();
        Some(())
    };
    match cstr(getenv(b"XDG_CONFIG_HOME\0".as_ptr())).filter(|v| !v.is_empty()) {
        Some(v) => tulis(v, &mut n)?,
        None => match cstr(getenv(b"APPDATA\0".as_ptr())) {
            Some(v) => tulis(v, &mut n)?,
            None => { tulis(cstr(getenv(b"HOME\0".as_ptr()))?, &mut n)?; tulis(b"/.config", &mut n)? }
        },
    }
    tulis(b"/jrg/bahasa", &mut n)?;
    let f = fopen(jalur.as_ptr(), b"r\0".as_ptr());
    if f.is_null() { return None; }
    let mut isi = [0u8; 64];
    let m = fread(isi.as_mut_ptr(), 1, isi.len(), f);
    fclose(f);
    let isi = &isi[..m];
    dari_nama(isi.split(|b| *b == b'\n').next().unwrap_or(&[]))
}

pub fn inggris() -> bool {
    unsafe {
        if BAHASA == 0 {
            let en = cstr(getenv(b"JRG_BAHASA\0".as_ptr())).and_then(dari_nama)
                .or_else(|| dari_setelan()).unwrap_or(true);
            BAHASA = if en { 2 } else { 1 };
        }
        BAHASA == 2
    }
}

/// Teks galat dalam bahasa yang berlaku. Biner tanpa tabel (IR lama) menjawab teks aslinya.
pub fn t(teks: &str) -> String {
    if !inggris() { return teks.to_owned(); }
    unsafe {
        if let Some(f) = jrg_terjemah_lain {
            let mut n = 0i64;
            let p = f(teks.as_ptr(), teks.len() as i64, &mut n);
            return core::str::from_utf8(core::slice::from_raw_parts(p, n.max(0) as usize)).unwrap_or(teks).to_owned();
        }
        let p = &mut *core::ptr::addr_of_mut!(POLA);
        if p.is_none() {
            let (ptr, z, n) = TABEL;
            if ptr.is_null() || n <= 0 || z <= 0 { return teks.to_owned(); }
            // Tabelnya seumur proses: tidak boleh lahir di arena, yang bisa dipulihkan putaran atau handler ini.
            let _b = crate::BlokMalloc::masuk();
            let isi = bongkar_tetap(core::slice::from_raw_parts(ptr, z as usize), n as usize).unwrap_or_default();
            let blob: &'static str = alloc::boxed::Box::leak(String::from_utf8(isi).unwrap_or_default().into_boxed_str());
            let (tabel, kata) = terjemah_inti::urai_blob(blob);
            *p = Some((terjemah_inti::siapkan_terurut(tabel.into_iter()), kata));
        }
        let (pola, kata) = p.as_ref().unwrap();
        terjemah_inti::terjemah(pola, kata, teks)
    }
}

/// Pembongkar DEFLATE satu blok Huffman TETAP — persis keluaran `kompres::deflate` milik `jrgc` untuk tabel ini. Tanpa
/// pohon Huffman dan tabel: ±1 KB kode, ganti `kompres::inflate` umum (±8,6 KB). Bentuk lain = `None` (teks asli tampil).
fn bongkar_tetap(data: &[u8], n: usize) -> Option<Vec<u8>> {
    let (mut pos, mut out) = (0usize, Vec::with_capacity(n));
    let mut bit = |k: u32| -> Option<u32> {
        let mut v = 0;
        for i in 0..k {
            let b = (*data.get(pos >> 3)? >> (pos & 7)) & 1;
            v |= (b as u32) << i;
            pos += 1;
        }
        Some(v)
    };
    if bit(3)? != 0b011 { return None; }
    // Kode Huffman ditulis MSB dulu: kumpulkan satu bit demi satu.
    let mut balik = |k: u32, bit: &mut dyn FnMut(u32) -> Option<u32>| -> Option<u32> {
        let mut v = 0;
        for _ in 0..k { v = (v << 1) | bit(1)?; }
        Some(v)
    };
    loop {
        let c7 = balik(7, &mut bit)?;
        let sym = if c7 <= 23 { 256 + c7 } else {
            let c8 = (c7 << 1) | bit(1)?;
            if (48..=191).contains(&c8) { c8 - 48 } else if (192..=199).contains(&c8) { 280 + c8 - 192 } else { 144 + ((c8 << 1) | bit(1)?) - 400 }
        };
        if sym < 256 { out.push(sym as u8); }
        else if sym == 256 { break; }
        else {
            let i = sym - 257;
            let len = if i == 28 { 258 } else if i < 8 { i + 3 } else { let e = (i - 4) >> 2; ((((i - 4) & 3) + 4) << e) + 3 + bit(e)? };
            let d = balik(5, &mut bit)?;
            let dist = if d < 4 { d + 1 } else { let e = (d - 2) >> 1; ((2 + (d & 1)) << e) + 1 + bit(e)? } as usize;
            if dist > out.len() || out.len() + len as usize > n { return None; }
            for _ in 0..len { let x = out[out.len() - dist]; out.push(x); }
        }
        if out.len() > n { return None; }
    }
    (out.len() == n).then_some(out)
}

/// Label pendek di pintu keluar (`bantuan`/`help`).
pub fn pilih(id: &'static str, en: &'static str) -> &'static str {
    if inggris() { en } else { id }
}
