// src/jrgm/dependensi.rs — graf dependensi lokal

use std::path::{Path, PathBuf};

use super::manifes::Manifest;

// ─── Graf dependensi lokal
// ─────────────────────────────────────────────────

/// Satu simpul graf: sebuah proyek beserta kedalamannya dari akar.
pub(crate) struct Simpul {
    pub(crate) nama: String,
    pub(crate) versi: String,
    pub(crate) akar: PathBuf,
    pub(crate) kedalaman: usize,
    /// Sudah pernah muncul di tempat lain di graf ini. Ditandai, bukan
    /// disembunyikan: pembacanya perlu tahu sebuah paket dipakai dua kali.
    pub(crate) berulang: bool,
}

/// Telusuri graf dependensi mulai dari `akar`, dalam urutan yang terbaca.
pub(crate) fn graf_dependensi(akar: &Path) -> Result<Vec<Simpul>, String> { graf(akar, false) }

/// Sama, ditambah `[dev-dependencies]` milik akar (untuk `jrgm test`/`lint`).
pub(crate) fn graf_dependensi_dev(akar: &Path) -> Result<Vec<Simpul>, String> { graf(akar, true) }

/// Keadaan `jrgm update`: dependensi git yang dilewati graf dimajukan ke commit terbaru rev-nya.
pub(crate) struct Segar {
    pub(crate) nama: Option<String>,
    pub(crate) sudah: Vec<String>,
    pub(crate) maju: usize,
    pub(crate) tetap: usize,
    pub(crate) cocok: bool,
}

fn graf(akar: &Path, dev: bool) -> Result<Vec<Simpul>, String> { graf_segar(akar, dev, None) }

/// Satu penelusur untuk `build`/`run`/`lint` dan `jrgm update`, jadi penjaga graf (repositori lokal dari paket git, path
/// keluar salinan, siklus) berlaku sama — `update` dulu menelusuri sendiri tanpa ketiganya (AGI-20261203-17).
pub(crate) fn graf_segar(akar: &Path, dev: bool, mut segar: Option<&mut Segar>) -> Result<Vec<Simpul>, String> {
    fn kanonik(p: &Path) -> PathBuf { p.canonicalize().unwrap_or_else(|_| p.to_path_buf()) }

    fn turun(
        akar: &Path, kedalaman: usize, jalur: &mut Vec<(String, PathBuf)>,
        terlihat: &mut Vec<PathBuf>, keluar: &mut Vec<Simpul>, kunci: &mut super::git::Kunci, dev: bool,
        batas: Option<&Path>, mut segar: Option<&mut Segar>,
    ) -> Result<(), String> {
        let m = Manifest::load(akar)?;
        let mut semua = m.dependencies.clone();
        if dev { semua.extend(m.dev_dependencies.iter().cloned()); }
        for mut d in semua {
            // Paket dari git tidak boleh menarik repositori LOKAL mesin pemakai (`file://`, jalur) — AGI-20261119-23.
            if let (Some((url, _)), Some(_)) = (&d.git, batas) {
                if !super::git::url_jarak_jauh(url) {
                    return Err(format!("dependency `{}` dari paket git menunjuk repositori lokal `{}`\n  bantuan: \
                        paket git cuma boleh memakai dependensi git jarak jauh (https, ssh, git)", d.nama, url));
                }
            }
            if let Some((url, rev)) = &d.git {
                let mut lama = None;
                let mut segarkan = false;
                if let Some(sg) = segar.as_deref_mut() {
                    let kunci_ini = format!("{} @ {}", url, rev);
                    if !sg.sudah.contains(&kunci_ini) {
                        sg.sudah.push(kunci_ini);
                        lama = Some(kunci.cari(url, rev).map(str::to_string));
                        segarkan = sg.nama.as_deref().map_or(true, |n| n == d.nama);
                        sg.cocok |= sg.nama.as_deref() == Some(d.nama.as_str());
                    }
                }
                d.akar = super::git::siapkan(kunci, &d.nama, url, rev, segarkan)
                    .map_err(|e| format!("dependency `{}`: {}", d.nama, e))?;
                if let (Some(lama), Some(sg)) = (lama, segar.as_deref_mut()) {
                    let baru = kunci.cari(url, rev).unwrap_or("").to_string();
                    if lama.as_deref() == Some(baru.as_str()) {
                        sg.tetap += 1;
                    } else {
                        sg.maju += 1;
                        crate::cetak_t!("  {} {} -> {}", d.nama, lama.as_deref().map_or("(baru)", |l| &l[..12.min(l.len())]),
                            &baru[..12.min(baru.len())]);
                    }
                }
            }
            let k = kanonik(&d.akar);
            // Paket dari git cuma boleh menunjuk path di dalam salinannya sendiri, bukan berkas pemakai.
            if let (None, Some(b)) = (&d.git, batas) {
                if !k.starts_with(b) {
                    return Err(format!("dependency `{}` dari paket git menunjuk `{}`, di luar salinan \
                        paket itu\n  bantuan: paket git cuma boleh memakai path di dalam repositorinya \
                        sendiri, atau dependensi git lain", d.nama, d.akar.display()));
                }
            }
            // Siklus: paket ini sedang berada di jalur yang sedang ditelusuri.
            if let Some(i) = jalur.iter().position(|(_, p)| *p == k) {
                let rantai: Vec<String> = jalur[i..].iter().map(|(n, _)| n.clone())
                    .chain(std::iter::once(d.nama.clone())).collect();
                return Err(format!(
                    "dependency melingkar: {}\n\
                     bantuan: putus salah satu tautan di rantai itu, atau pindahkan bagian \
                     yang dipakai bersama ke paket ketiga yang tidak mengimpor balik",
                    rantai.join(" -> ")
                ));
            }
            if !d.akar.join("jrgm.toml").is_file() {
                return Err(format!(
                    "dependency `{}` menunjuk `{}`, tapi di sana tidak ada `jrgm.toml`\n\
                     bantuan: path-nya relatif terhadap `jrgm.toml` yang menyebutnya, \
                     bukan terhadap direktori tempat perintah dijalankan",
                    d.nama, d.akar.display()
                ));
            }
            let berulang = terlihat.contains(&k);
            let dm = Manifest::load(&k)?;
            if d.git.is_some() && dm.name != d.nama {
                return Err(format!("dependency `{}` mengambil paket bernama `{}` — nama di `jrgm.toml` \
                    repositorinya harus sama dengan nama yang diminta\n  bantuan: periksa url-nya, atau \
                    ganti nama dependensinya jadi `{}` kalau memang paket itu yang dimaksud",
                    d.nama, dm.name, dm.name));
            }
            keluar.push(Simpul {
                nama: d.nama.clone(), versi: dm.version.clone(),
                // Bentuk kanonik, karena inilah yang dipakai `jrgm build` untuk menyebut
                // berkas yang gagal.
                akar: k.clone(), kedalaman, berulang,
            });
            if berulang { continue; }
            terlihat.push(k.clone());
            let b = if d.git.is_some() { Some(k.clone()) } else { batas.map(Path::to_path_buf) };
            jalur.push((d.nama.clone(), k));
            turun(&d.akar, kedalaman + 1, jalur, terlihat, keluar, kunci, false, b.as_deref(), segar.as_deref_mut())?;
            jalur.pop();
        }
        Ok(())
    }

    let mut keluar = Vec::new();
    // Nama paketnya sendiri, bukan sebuah penampung: rantai siklus dibaca
    // orang, dan `<akar> -> b -> c -> a` menyuruhnya menebak mana akarnya.
    let nama_akar = Manifest::load(akar).map(|m| m.name).unwrap_or_else(|_| "?".into());
    let mut jalur = vec![(nama_akar, kanonik(akar))];
    let mut terlihat = Vec::new();
    let mut kunci = super::git::Kunci::baca(akar)?;
    turun(akar, 1, &mut jalur, &mut terlihat, &mut keluar, &mut kunci, dev, None, segar.as_deref_mut())?;
    kunci.simpan()?;
    Ok(keluar)
}

/// Direktori tambahan tempat `import "x"` boleh mencari, dari graf
/// dependensi.
pub(crate) fn path_dependensi(graf: &[Simpul]) -> Result<Vec<PathBuf>, String> {
    let mut path = Vec::new();
    let mut modul: Vec<(String, String)> = Vec::new();   // (nama modul, paket)
    let mut bentrok: Vec<String> = Vec::new();

    for s in graf {
        if s.berulang { continue; }
        for sub in ["src", ""] {
            let d = if sub.is_empty() { s.akar.clone() } else { s.akar.join(sub) };
            if d.is_dir() && !path.contains(&d) { path.push(d); }
        }
        let dir = s.akar.join("src");
        if let Ok(baca) = std::fs::read_dir(&dir) {
            for e in baca.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("jrg") { continue; }
                let Some(n) = p.file_stem().and_then(|x| x.to_str()) else { continue };
                if n == "main" { continue; }
                if let Some((_, lain)) = modul.iter().find(|(m, _)| m == n) {
                    bentrok.push(format!("  `{}` ada di `{}` dan `{}`", n, lain, s.nama));
                } else {
                    modul.push((n.to_string(), s.nama.clone()));
                }
            }
        }
    }
    if !bentrok.is_empty() {
        return Err(format!(
            "dua dependency menyediakan modul bernama sama:\n{}\n\
             bantuan: ganti nama salah satu berkasnya — `import` menyebut nama modul, \
             bukan nama paketnya, jadi tidak ada cara menunjuk yang mana yang dimaksud",
            bentrok.join("\n")
        ));
    }
    Ok(path)
}

/// Tambahkan jalur pencarian modul milik dependensi ke `v`; graf yang rusak dilaporkan, tidak dilewati.
pub(crate) fn tambah_path_dependensi(akar: &Path, v: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    if !akar.join("jrgm.toml").is_file() { return Ok(()); }
    v.extend(path_dependensi(&graf_dependensi(akar)?)?);
    Ok(())
}

/// Sama, ditambah `[dev-dependencies]`.
pub(crate) fn tambah_path_dependensi_dev(akar: &Path, v: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    if !akar.join("jrgm.toml").is_file() { return Ok(()); }
    v.extend(path_dependensi(&graf_dependensi_dev(akar)?)?);
    Ok(())
}

/// Direktori sungguhan, bukan tautan simbolik ke direktori: penelusur `jrgm` tidak mengikuti tautan, karena `src/x -> ..`
/// membuat berkas yang sama terkumpul sampai batas kernel (AGI-20261203-18).
pub(crate) fn direktori_asli(p: &Path) -> bool {
    std::fs::symlink_metadata(p).map_or(false, |m| m.is_dir())
}

/// Mengumpulkan tiap `.jrg` di bawah sebuah direktori, rekursif.
pub(crate) fn kumpul_jrg(dir: &Path, keluar: &mut Vec<PathBuf>) {
    let Ok(baca) = std::fs::read_dir(dir) else { return };
    let mut isi: Vec<_> = baca.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    isi.sort();
    for p in isi {
        if p.is_dir() {
            if !direktori_asli(&p) { continue; }
            // `target/` isinya keluaran build, bukan sumber orang.
            if p.file_name().map_or(false, |n| n == "target") { continue; }
            kumpul_jrg(&p, keluar);
        } else if p.extension().map_or(false, |e| e == "jrg") {
            keluar.push(p);
        }
    }
}
