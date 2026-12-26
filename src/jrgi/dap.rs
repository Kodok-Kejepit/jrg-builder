// src/jrgi/dap.rs — `jrgi dap`: Debug Adapter Protocol lewat stdin/stdout, supaya editor bisa men-debug program JRG.
// Sesi gdb-nya sama dengan `jrgi debug` (`sesi.rs`); di sini cuma terjemahan protokolnya. `dokumentasi/jrgi.md`.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use super::jalan::{bangun, nilai_tampil, saring, sumber, Bingkai, Rekaman, Siap, Sumber};
use super::sesi::{lihat, petik, sambung, tempat_sah, Gdb};
use crate::json_inti::{tulis, urai, Json};
use crate::terjemah::{pilih, t};

const BATAS_PESAN: usize = 16 << 20;
const SIGINT: i32 = 2;
const SIGKILL: i32 = 9;

fn obj(isi: Vec<(&str, Json)>) -> Json { Json::Obj(isi.into_iter().map(|(k, v)| (k.to_string(), v)).collect()) }
fn teks(s: impl Into<String>) -> Json { Json::Str(s.into()) }
fn angka(n: usize) -> Json { Json::Int(n as i128) }

fn ambil<'a>(j: &'a Json, k: &str) -> &'a Json {
    match j { Json::Obj(o) => o.iter().find(|x| x.0 == k).map_or(&Json::Null, |x| &x.1), _ => &Json::Null }
}
fn str_di<'a>(j: &'a Json, k: &str) -> Option<&'a str> { match ambil(j, k) { Json::Str(s) => Some(s), _ => None } }
fn int_di(j: &Json, k: &str) -> Option<usize> { match ambil(j, k) { Json::Int(n) => usize::try_from(*n).ok(), _ => None } }
fn benar(j: &Json, k: &str) -> bool { *ambil(j, k) == Json::Bool(true) }
fn larik<'a>(j: &'a Json, k: &str) -> &'a [Json] { match ambil(j, k) { Json::Arr(a) => a, _ => &[] } }

/// Satu pesan `Content-Length`; `None` = aliran habis atau pembingkaiannya rusak, jadi sesinya selesai.
fn baca_pesan(r: &mut impl BufRead) -> Option<Json> {
    let mut panjang = None;
    loop {
        let mut l = Vec::new();
        if r.by_ref().take(4096).read_until(b'\n', &mut l).ok()? == 0 || !l.ends_with(b"\n") { return None; }
        let l = String::from_utf8_lossy(&l);
        let l = l.trim();
        if l.is_empty() { if panjang.is_some() { break; } else { continue; } }
        if let Some((k, v)) = l.split_once(':') { if k.eq_ignore_ascii_case("content-length") { panjang = Some(v.trim().parse::<usize>().ok()?); } }
    }
    let mut b = vec![0u8; panjang.filter(|n| *n <= BATAS_PESAN)?];
    r.read_exact(&mut b).ok()?;
    urai(std::str::from_utf8(&b).ok()?).ok()
}

/// Yang ditunjuk `variablesReference`: semua lokal sebuah bingkai, atau isi satu nilai di dalamnya.
#[derive(Clone)]
struct Rujukan { bingkai: usize, isi: Option<(usize, String, Vec<String>)> }

struct Titik { nomor: String, berkas: Option<PathBuf>, nama: String, baris: usize }

struct Program {
    g: Gdb,
    pid: Option<i32>,
    /// Ujung baca stdout dan stderr program, dengan potongan UTF-8 yang belum lengkap.
    keluaran: Vec<(UnixStream, Vec<u8>, &'static str)>,
    /// Perintah gerak yang jawabannya belum datang; `None` = program berhenti.
    jalan: Option<&'static str>,
    /// SIGINT yang sudah dikirim dan belum terlihat sebagai henti.
    sigint: bool,
    jeda_diminta: bool,
    // Paling akhir: folder kerjanya dihapus sesudah gdb berhenti.
    _siap: Siap,
}

impl Program {
    fn sinyal(&self, n: i32) -> bool {
        unsafe extern "C" { fn kill(pid: i32, sinyal: i32) -> i32; }
        self.pid.is_some_and(|p| p > 0 && unsafe { kill(p, n) } == 0)
    }
}

impl Drop for Program { fn drop(&mut self) { self.sinyal(SIGKILL); } }

struct Dap {
    seq: i128,
    /// Baris pertama menurut klien: 1, atau 0 kalau ia memintanya.
    awal: usize,
    program: Option<Program>,
    /// `launch` yang belum dijawab: programnya masih menuju `main`.
    launch: Option<Json>,
    henti_awal: String,
    berhenti_di_awal: bool,
    /// `noDebug`: jalan sampai selesai tanpa berhenti di mana pun.
    polos: bool,
    titik: Vec<Titik>,
    /// Permintaan titik henti yang datang saat program jalan.
    tunda: Vec<Json>,
    jejak: Vec<Bingkai>,
    rujukan: Vec<Rujukan>,
}

impl Dap {
    fn kirim(&mut self, jenis: &str, isi: Vec<(&str, Json)>) {
        self.seq += 1;
        let mut semua = vec![("seq", Json::Int(self.seq)), ("type", teks(jenis))];
        semua.extend(isi);
        let j = tulis(&obj(semua), None, 0).unwrap_or_default();
        let mut o = std::io::stdout().lock();
        // Klien yang sudah pergi ketahuan dari stdin yang tertutup.
        let _ = write!(o, "Content-Length: {}\r\n\r\n{}", j.len(), j).and_then(|_| o.flush());
    }

    fn kabar(&mut self, nama: &str, isi: Vec<(&str, Json)>) { self.kirim("event", vec![("event", teks(nama)), ("body", obj(isi))]); }

    fn jawab(&mut self, m: &Json, h: Result<Vec<(&str, Json)>, String>) {
        let mut isi = vec![("request_seq", ambil(m, "seq").clone()), ("command", ambil(m, "command").clone()), ("success", Json::Bool(h.is_ok()))];
        match h {
            Ok(b) => isi.push(("body", obj(b))),
            Err(e) => {
                let e = t(&e);
                isi.push(("message", teks(e.clone())));
                isi.push(("body", obj(vec![("error", obj(vec![("id", angka(1)), ("format", teks(e.replace('{', "(").replace('}', ")"))), ("showUser", Json::Bool(true))]))])));
            }
        }
        self.kirim("response", isi);
    }

    fn keluaran(&mut self, jenis: &str, s: String) { if !s.is_empty() { self.kabar("output", vec![("category", teks(jenis)), ("output", teks(s))]); } }

    /// Yang sudah ditulis program sejauh ini. `habis`: programnya berhenti, jadi dibaca sampai kosong.
    fn salurkan(&mut self, habis: bool) {
        let mut h = Vec::new();
        let Some(p) = &mut self.program else { return };
        for (s, sisa, jenis) in &mut p.keluaran {
            let mut b = [0u8; 65536];
            loop {
                match s.read(&mut b) {
                    Ok(n) if n > 0 => { sisa.extend(&b[..n]); if !habis { break; } }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    _ => break,
                }
            }
            // Ekor yang mungkin baru separuh karakter ditahan sampai lanjutannya datang.
            let utuh = match std::str::from_utf8(sisa) { Err(e) if e.error_len().is_none() && !habis => e.valid_up_to(), _ => sisa.len() };
            let ekor = sisa.split_off(utuh);
            h.push((*jenis, String::from_utf8_lossy(&std::mem::replace(sisa, ekor)).into_owned()));
        }
        for (jenis, s) in h { self.keluaran(jenis, s); }
    }

    fn selesai(&mut self, kode: Option<i32>) {
        if let Some(p) = &mut self.program { if kode.is_some() { p.pid = None; } }
        self.program = None;
        self.titik.clear();
        if let Some(m) = self.launch.take() { self.jawab(&m, Ok(vec![])); }
        for m in std::mem::take(&mut self.tunda) { self.pasang(&m); }
        if let Some(k) = kode { self.kabar("exited", vec![("exitCode", Json::Int(k.into()))]); }
        self.kabar("terminated", vec![]);
    }

    fn gerak(&mut self, perintah: &'static str) -> Result<(), String> {
        self.jejak.clear();
        self.rujukan.clear();
        let p = self.program.as_mut().ok_or("belum ada program yang sedang dijalankan")?;
        p.g.kirim(&[perintah])?;
        p.jalan = Some(perintah);
        Ok(())
    }

    fn kabar_henti(&mut self, sebab: &str) {
        let alasan = match sebab { "henti" => "breakpoint", "langkah" => "step", "jeda" => "pause", "awal" => "entry", _ => "exception" };
        let mut isi = vec![("reason", teks(alasan)), ("threadId", angka(1)), ("allThreadsStopped", Json::Bool(true))];
        if sebab == "gagal" { isi.push(("description", teks(pilih("program gagal di sini", "the program failed here")))); }
        self.kabar("stopped", isi);
    }

    /// Jawaban sebuah gerak: berhenti, selesai, atau gdb yang menyerah.
    fn berhenti(&mut self, r: Rekaman) {
        self.salurkan(true);
        let Some(p) = &mut self.program else { return };
        let perintah = p.jalan.take().unwrap_or("continue");
        if let Some(k) = r.kode.or(r.sinyal.map(|s| 128 + s)) { return self.selesai(Some(k)); }
        let Some(sebab) = r.henti else {
            let g = format!("gdb tidak bisa menjalankan programnya sampai selesai ({})", r.galat.as_deref().unwrap_or("?"));
            self.keluaran("stderr", format!("{}\n", t(&g)));
            return self.selesai(None);
        };
        p.pid = r.proses.or(p.pid);
        let jeda = sebab == "jeda";
        // Jeda buatan sendiri, cuma untuk memasang titik henti: gerak yang sama diteruskan tanpa kabar.
        let diam = jeda && p.sigint && !p.jeda_diminta;
        if jeda { p.sigint = false; }
        p.jeda_diminta = false;
        for m in std::mem::take(&mut self.tunda) { self.pasang(&m); }
        if let Some(m) = self.launch.take() {
            self.henti_awal = sebab;
            self.jawab(&m, Ok(vec![]));
            self.kabar("initialized", vec![]);
        } else if diam || self.polos {
            if let Err(e) = self.gerak(perintah) { self.putus(e); }
        } else { self.kabar_henti(&sebab); }
    }

    fn putus(&mut self, e: String) {
        self.keluaran("stderr", format!("{}\n", t(&e)));
        self.selesai(None);
    }

    /// Program yang berhenti dan bisa ditanya.
    fn diam(&mut self) -> Result<&mut Gdb, String> {
        match &mut self.program {
            None => Err("belum ada program yang sedang dijalankan".into()),
            Some(p) if p.jalan.is_some() => Err("program sedang jalan; jeda dulu".into()),
            Some(p) => Ok(&mut p.g),
        }
    }

    fn mulai(&mut self, a: &Json) -> Result<(), String> {
        if self.program.is_some() { return Err("sesi ini sudah menjalankan sebuah program".into()); }
        let program = str_di(a, "program").filter(|p| !p.is_empty()).ok_or("`launch` butuh `program`: jalur berkas .jrg")?;
        let folder = str_di(a, "cwd").filter(|c| !c.is_empty()).map(PathBuf::from);
        let berkas = folder.as_deref().unwrap_or(Path::new("")).join(program);
        let siap = bangun(&berkas).map_err(|e| match e {
            Ok(g) => {
                self.keluaran("stdout", g.stdout);
                self.keluaran("stderr", g.stderr);
                "program tidak bisa dikompilasi; sebabnya ada di konsol debug".to_string()
            }
            Err(e) => e,
        })?;
        let argumen: Vec<String> = larik(a, "args").iter().filter_map(|x| match x { Json::Str(s) => Some(s.clone()), Json::Int(n) => Some(n.to_string()), _ => None }).collect();
        if argumen.len() != larik(a, "args").len() { return Err("`args` harus larik berisi teks".into()); }
        let mut c = siap.perintah(&argumen);
        if let Json::Obj(o) = ambil(a, "env") { for (k, v) in o { if let Json::Str(v) = v { c.env(k, v); } } }
        if let Some(f) = &folder { c.current_dir(f); }
        let gagal = |e: std::io::Error| format!("gdb tidak bisa dijalankan ({})", crate::host::galat_io(&e));
        let mut pipa = |jenis| -> Result<_, String> {
            let (baca, tulis) = UnixStream::pair().map_err(gagal)?;
            baca.set_nonblocking(true).map_err(gagal)?;
            Ok(((baca, Vec::new(), jenis), Stdio::from(OwnedFd::from(tulis))))
        };
        let ((o, so), (e, se)) = (pipa("stdout")?, pipa("stderr")?);
        c.stdin(Stdio::null()).stdout(so).stderr(se).env("JRGI_DAP", "1");
        let g = sambung(&siap, c, Some(Duration::from_millis(20)))?;
        self.program = Some(Program { g, pid: None, keluaran: vec![o, e], jalan: None, sigint: false, jeda_diminta: false, _siap: siap });
        self.gerak("mulai")
    }

    /// `setBreakpoints` dan `setFunctionBreakpoints`: seluruh daftar lama untuk berkas itu (atau semua fungsi) diganti.
    fn pasang(&mut self, m: &Json) {
        let a = ambil(m, "arguments");
        let berkas = str_di(ambil(a, "source"), "path").map(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.into()));
        let fungsi = str_di(m, "command") == Some("setFunctionBreakpoints");
        let mut hasil = Vec::new();
        for x in larik(a, "breakpoints") {
            let h = if fungsi { self.pasang_satu(None, str_di(x, "name").unwrap_or(""), x) }
                else { self.pasang_satu(Some(berkas.as_deref().unwrap_or(Path::new(""))), &(int_di(x, "line").unwrap_or(0) + 1 - self.awal).to_string(), x) };
            hasil.push(h);
        }
        // Yang lama dibuang sesudahnya: titik baru sudah bernomor sendiri.
        let baru: Vec<String> = hasil.iter().flatten().map(|t| t.nomor.clone()).collect();
        let (buang, tetap): (Vec<_>, Vec<_>) = std::mem::take(&mut self.titik).into_iter()
            .partition(|t| !baru.contains(&t.nomor) && if fungsi { t.berkas.is_none() } else { t.berkas == berkas });
        self.titik = tetap;
        if let Ok(g) = self.diam() { for t in &buang { let _ = g.minta(&["hapus", &t.nomor]); } }
        let awal = self.awal;
        let isi = hasil.into_iter().map(|h| match h {
            Ok(t) => {
                let j = obj(vec![("id", Json::Int(t.nomor.parse().unwrap_or(0))), ("verified", Json::Bool(true)), ("line", angka((t.baris + awal).saturating_sub(1)))]);
                self.titik.push(t);
                j
            }
            Err(e) => obj(vec![("verified", Json::Bool(false)), ("message", teks(t(&e)))]),
        }).collect();
        self.jawab(m, Ok(vec![("breakpoints", Json::Arr(isi))]));
    }

    fn pasang_satu(&mut self, berkas: Option<&Path>, tempat: &str, x: &Json) -> Result<Titik, String> {
        if ["condition", "hitCondition", "logMessage"].iter().any(|k| str_di(x, k).is_some_and(|s| !s.is_empty())) { return Err("titik henti bersyarat belum didukung".into()); }
        if self.polos { return Err("program dijalankan tanpa debug".into()); }
        let g = self.diam()?;
        let jalur = berkas.map(|b| b.to_string_lossy().into_owned());
        if !tempat_sah(jalur.as_deref().unwrap_or(tempat)) { return Err("nama ini tidak bisa dipakai sebagai titik henti".into()); }
        let di = match &jalur { Some(b) => format!("-source {} -line {}", petik(b), tempat), None => format!("-function {}", petik(tempat)) };
        let r = g.minta(&["henti", &di])?;
        let nomor = r.titik.ok_or_else(|| "tidak ada kode program di tempat ini".to_string())?;
        Ok(Titik { nomor, berkas: berkas.map(Path::to_path_buf), nama: tempat.into(), baris: r.baris_titik.or_else(|| tempat.parse().ok()).unwrap_or(0) })
    }

    /// Sesudah semua titik henti terpasang. Program sudah berdiri di baris pertama `main`, jadi titik di sana diperiksa sendiri.
    fn lepas_landas(&mut self) -> Result<(), String> {
        let r = self.diam()?.minta(&["tempat"])?;
        let b = r.gagal.first().and_then(|g| g.first());
        let kena = b.is_some_and(|b| self.titik.iter().any(|t| match &t.berkas {
            Some(f) => t.baris == b.baris && std::fs::canonicalize(&b.berkas).is_ok_and(|x| x == *f),
            None => t.nama == b.fungsi,
        }));
        let sebab = std::mem::take(&mut self.henti_awal);
        if !self.polos && (self.berhenti_di_awal || kena || sebab != "henti") {
            let s = if sebab != "henti" { sebab } else if self.berhenti_di_awal { "awal".into() } else { "henti".into() };
            self.kabar_henti(&s);
            return Ok(());
        }
        self.gerak("continue")
    }

    fn muat_jejak(&mut self) -> Result<(), String> {
        if self.jejak.is_empty() { self.jejak = self.diam()?.minta(&["jejak"])?.gagal.into_iter().next().unwrap_or_default(); }
        Ok(())
    }

    fn rujuk(&mut self, r: Rujukan) -> Json { self.rujukan.push(r); angka(self.rujukan.len()) }

    fn tumpukan(&mut self, a: &Json) -> Result<Vec<(&'static str, Json)>, String> {
        self.muat_jejak()?;
        let (dari, banyak) = (int_di(a, "startFrame").unwrap_or(0), int_di(a, "levels").filter(|n| *n > 0).unwrap_or(usize::MAX));
        let isi = self.jejak.iter().enumerate().skip(dari).take(banyak).map(|(i, b)| obj(vec![
            ("id", angka(i + 1)), ("name", teks(crate::ruang_tipe::bersih(&b.fungsi))), ("line", angka((b.baris + self.awal).saturating_sub(1))), ("column", angka(self.awal)),
            ("source", obj(vec![("name", teks(Path::new(&b.berkas).file_name().unwrap_or_default().to_string_lossy())), ("path", teks(b.berkas.clone()))])),
        ])).collect();
        Ok(vec![("stackFrames", Json::Arr(isi)), ("totalFrames", angka(self.jejak.len()))])
    }

    fn bingkai_sah(&mut self, a: &Json) -> Result<usize, String> {
        self.muat_jejak()?;
        let i = int_di(a, "frameId").unwrap_or(1).wrapping_sub(1);
        if i < self.jejak.len() { Ok(i) } else { Err("bingkai itu sudah tidak ada: programnya sudah bergerak".into()) }
    }

    fn variabel(&mut self, a: &Json) -> Result<Json, String> {
        let r = int_di(a, "variablesReference").and_then(|n| self.rujukan.get(n.wrapping_sub(1))).cloned()
            .ok_or("bingkai itu sudah tidak ada: programnya sudah bergerak")?;
        let i = r.bingkai.to_string();
        self.muat_jejak()?;
        // (nama, nilai, jalur ke isinya kalau punya)
        let mut h: Vec<(String, String, Option<(usize, String, Vec<String>)>)> = Vec::new();
        self.diam()?.minta(&["bingkai", &i])?;
        match r.isi {
            None => {
                let b = self.jejak.get(r.bingkai).ok_or("bingkai itu sudah tidak ada: programnya sudah bergerak")?;
                let s = sumber(b).as_deref().and_then(Sumber::baca);
                h.extend(saring(b, s.as_ref()).iter().map(|v| (v.nama.clone(), v.nilai.clone(), Some((v.baris, v.nama.clone(), Vec::new())))));
                for x in &mut h {
                    let Some((baris, nama, _)) = &x.2 else { continue };
                    if self.diam()?.minta(&["anak", &baris.to_string(), nama])?.anak.is_empty() { x.2 = None; }
                }
            }
            Some((baris, nama, jalur)) => {
                let b = baris.to_string();
                let mut p = vec!["anak", b.as_str(), nama.as_str()];
                p.extend(jalur.iter().map(|x| x.as_str()));
                for (langkah, label, punya, nilai) in self.diam()?.minta(&p)?.anak {
                    let isi = (punya && !langkah.is_empty()).then(|| (baris, nama.clone(), jalur.iter().cloned().chain([langkah]).collect()));
                    h.push((label, nilai, isi));
                }
            }
        }
        let isi = h.into_iter().map(|(n, v, isi)| {
            let rujuk = match isi { Some(x) => self.rujuk(Rujukan { bingkai: r.bingkai, isi: Some(x) }), None => angka(0) };
            obj(vec![("name", teks(n)), ("value", teks(nilai_tampil(&v))), ("variablesReference", rujuk)])
        }).collect();
        Ok(Json::Arr(isi))
    }

    /// `false` = sesinya selesai.
    fn layani(&mut self, m: &Json) -> bool {
        if str_di(m, "type") != Some("request") { return true; }
        let a = ambil(m, "arguments");
        let perintah = str_di(m, "command").unwrap_or("").to_string();
        let hasil: Result<Vec<(&str, Json)>, String> = match perintah.as_str() {
            "initialize" => {
                self.awal = if *ambil(a, "linesStartAt1") == Json::Bool(false) { 0 } else { 1 };
                let ya = Json::Bool(true);
                Ok(vec![("supportsConfigurationDoneRequest", ya.clone()), ("supportsFunctionBreakpoints", ya.clone()),
                    ("supportsEvaluateForHovers", ya.clone()), ("supportsTerminateRequest", ya)])
            }
            "launch" => {
                self.berhenti_di_awal = benar(a, "stopOnEntry");
                self.polos = benar(a, "noDebug");
                // Dijawab `berhenti` sesudah program sampai di `main`; `initialized` menyusul di sana.
                match self.mulai(a) { Ok(()) => { self.launch = Some(m.clone()); return true; } Err(e) => { self.program = None; Err(e) } }
            }
            "attach" => Err("cuma `launch` yang didukung, bukan `attach`".into()),
            "setBreakpoints" | "setFunctionBreakpoints" => {
                match &mut self.program {
                    Some(p) if p.jalan.is_some() => {
                        // Langkah pendek ditunggu; `continue` bisa tanpa akhir, jadi disela.
                        if p.jalan == Some("continue") && !p.sigint { p.sigint = p.sinyal(SIGINT); }
                        self.tunda.push(m.clone());
                    }
                    _ => self.pasang(m),
                }
                return true;
            }
            "setExceptionBreakpoints" => Ok(vec![]),
            "configurationDone" => {
                self.jawab(m, Ok(vec![]));
                if self.program.is_some() { if let Err(e) = self.lepas_landas() { self.putus(e); } }
                return true;
            }
            "threads" => Ok(vec![("threads", Json::Arr(vec![obj(vec![("id", angka(1)), ("name", teks("main"))])]))]),
            "stackTrace" => self.tumpukan(a),
            "scopes" => self.bingkai_sah(a).map(|i| {
                let r = self.rujuk(Rujukan { bingkai: i, isi: None });
                vec![("scopes", Json::Arr(vec![obj(vec![("name", teks(pilih("Lokal", "Locals"))), ("presentationHint", teks("locals")),
                    ("variablesReference", r), ("expensive", Json::Bool(false))])]))]
            }),
            "variables" => self.variabel(a).map(|v| vec![("variables", v)]),
            "evaluate" => self.bingkai_sah(a).and_then(|i| {
                let g = self.diam()?;
                g.minta(&["bingkai", &i.to_string()])?;
                lihat(g, str_di(a, "expression").unwrap_or(""))
            }).map(|n| vec![("result", teks(n)), ("variablesReference", angka(0))]),
            "continue" | "next" | "stepIn" | "stepOut" => match self.diam() {
                Err(e) => Err(e),
                Ok(_) => {
                    self.jawab(m, Ok(vec![("allThreadsContinued", Json::Bool(true))]));
                    let p = match perintah.as_str() { "continue" => "continue", "next" => "next", "stepIn" => "step", _ => "finish" };
                    if let Err(e) = self.gerak(p) { self.putus(e); }
                    return true;
                }
            },
            "pause" => match &mut self.program {
                Some(p) if p.jalan.is_some() => {
                    if p.sigint || p.sinyal(SIGINT) { (p.sigint, p.jeda_diminta) = (true, true); Ok(vec![]) } else { Err("program belum bisa dijeda".into()) }
                }
                Some(_) => Ok(vec![]),
                None => Err("belum ada program yang sedang dijalankan".into()),
            },
            "terminate" => {
                self.jawab(m, Ok(vec![]));
                // Yang sedang jalan mengabarkan akhirnya sendiri lewat gdb.
                if self.program.as_ref().is_some_and(|p| p.jalan.is_none() || !p.sinyal(SIGKILL)) { self.selesai(None); }
                return true;
            }
            "disconnect" => { self.jawab(m, Ok(vec![])); return false; }
            lain => Err(format!("permintaan `{}` belum didukung `jrgi dap`", crate::kutip_inti::kutip(lain))),
        };
        self.jawab(m, hasil);
        true
    }

    fn putar(&mut self, masuk: &Receiver<Json>) {
        loop {
            let jalan = self.program.as_ref().is_some_and(|p| p.jalan.is_some());
            let m = if jalan { match masuk.try_recv() { Ok(m) => Some(m), Err(TryRecvError::Empty) => None, Err(_) => return } }
                else { match masuk.recv() { Ok(m) => Some(m), Err(_) => return } };
            if m.is_some_and(|m| !self.layani(&m)) { return; }
            let Some(p) = self.program.as_mut().filter(|p| p.jalan.is_some()) else { continue };
            let r = p.g.terima();
            match r {
                Ok(None) => self.salurkan(false),
                Ok(Some(r)) => self.berhenti(r),
                Err(e) => { self.salurkan(true); self.putus(e); }
            }
        }
    }
}

pub(super) fn dap() {
    let (kirim, terima) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut r = BufReader::new(std::io::stdin());
        while let Some(m) = baca_pesan(&mut r) { if kirim.send(m).is_err() { break; } }
    });
    Dap { seq: 0, awal: 1, program: None, launch: None, henti_awal: String::new(), berhenti_di_awal: false, polos: false,
        titik: Vec::new(), tunda: Vec::new(), jejak: Vec::new(), rujukan: Vec::new() }.putar(&terima);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pesan_dibaca_utuh_dan_yang_rusak_mengakhiri_sesi() {
        let baca = |s: &str| { let mut r = std::io::Cursor::new(s.as_bytes().to_vec()); let mut n = Vec::new(); while let Some(m) = baca_pesan(&mut r) { n.push(int_di(&m, "a").unwrap()); } n };
        let dua = "Content-Length: 7\r\n\r\n{\"a\":1}content-length:7\r\nX: y\r\n\r\n{\"a\":2}";
        assert_eq!(baca(dua), [1, 2]);
        for n in 0..dua.len() { assert!(baca(&dua[..n]).len() < 2, "terpotong di {}", n); }
        for s in ["Content-Length: x\r\n\r\n{}", "Content-Length: 99999999999\r\n\r\n{}", "Content-Length: 2\r\n\r\n{]", "{\"a\":1}"] { assert!(baca(s).is_empty(), "{}", s); }
    }
}
