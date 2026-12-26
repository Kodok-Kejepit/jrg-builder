// ide/uji/peramban.js — skenario fitur IDE 0.6 di chromium headless (DevTools Protocol), ukuran HP.
// Pakai: node peramban.js <chromium> <url>; mencetak satu objek JSON hasil.
'use strict';
const { spawn } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path');
const [krom, url] = process.argv.slice(2);
const profil = fs.mkdtempSync(path.join(os.tmpdir(), 'jrg-ide-'));
// Proses sesedikit mungkin (10 jadi 5): Android 12+ membunuh seluruh Termux kalau proses anaknya lewat batas
// ("phantom process killer"), dan sesi Termux di HP pemilik dua kali mati di tengah uji ini.
const proses = spawn(krom, ['--headless', '--disable-gpu', '--no-sandbox', '--password-store=basic', '--remote-debugging-port=0',
  '--no-zygote', '--renderer-process-limit=1', '--in-process-gpu', '--enable-features=NetworkServiceInProcess2', '--disable-features=AudioServiceOutOfProcess',
  '--user-data-dir=' + profil, 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
const akhiri = (kode, pesan) => {
  if (pesan) process.stdout.write(pesan + '\n');
  proses.kill('SIGKILL');
  /* Chromium yang baru dibunuh kadang masih menulis profilnya: dicoba ulang, dan sisa folder sementara bukan kegagalan uji. */
  try { fs.rmSync(profil, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch (e) { /* biarkan */ }
  process.exit(kode);
};
setTimeout(() => akhiri(2, 'BATAS WAKTU'), 420000);
let buf = '', tersambung = false;
proses.stderr.on('data', (d) => {
  buf += d;
  const m = buf.match(/DevTools listening on (ws:\/\/\S+)/);
  if (!m || tersambung) return;
  tersambung = true;
  const ws = new WebSocket(m[1]);
  let id = 0;
  const tunggu = new Map(), galat = [];
  const kirim = (method, params, sessionId) => new Promise((ok) => {
    const i = ++id;
    tunggu.set(i, ok);
    ws.send(JSON.stringify(Object.assign({ id: i, method, params: params || {} }, sessionId ? { sessionId } : {})));
  });
  ws.onmessage = (e) => {
    const d = JSON.parse(e.data);
    if (d.id && tunggu.has(d.id)) { tunggu.get(d.id)(d); tunggu.delete(d.id); }
    if (d.method === 'Runtime.exceptionThrown') galat.push(d.params.exceptionDetails.exception ? d.params.exceptionDetails.exception.description : d.params.exceptionDetails.text);
    if (d.method === 'Runtime.consoleAPICalled' && d.params.type === 'error') galat.push('console.error: ' + d.params.args.map((a) => a.value || a.description).join(' '));
  };
  ws.onopen = async () => {
    const t = await kirim('Target.createTarget', { url: 'about:blank' });
    const s = await kirim('Target.attachToTarget', { targetId: t.result.targetId, flatten: true });
    const sid = s.result.sessionId;
    const hasil = {};
    const nilai = async (expr) => {
      const r = await kirim('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true }, sid);
      if (r.result && r.result.exceptionDetails) return 'GALAT: ' + JSON.stringify(r.result.exceptionDetails.exception || r.result.exceptionDetails.text);
      return r.result && r.result.result ? r.result.result.value : undefined;
    };
    const sampai = async (expr, apa) => {
      for (let i = 0; i < 160; i++) {
        if (await nilai(expr)) return;
        await new Promise((r) => setTimeout(r, 250));
      }
      hasil.gagal = 'menunggu ' + apa;
      hasil.layarGagal = await nilai("['#lembar', '#toast'].map((q) => q + ': ' + ((document.querySelector(q) || {}).innerText || '').slice(0, 300)).join(' | ')");
      hasil.galat = galat;
      akhiri(1, JSON.stringify(hasil));
    };
    const simpan = (nama, isi) => nilai('fetch("/api/simpan", { method: "POST", body: ' + JSON.stringify(JSON.stringify({ nama, isi })) + ' }).then((r) => r.ok)');
    const buka = async (nama) => {
      await sampai('!!document.querySelector(\'#laci [data-buka="' + nama + '"]\')', nama + ' di laci');
      await nilai('document.querySelector(\'#laci [data-buka="' + nama + '"]\').click()');
      await sampai("document.querySelector('#j-nama').textContent === '" + nama + "'", 'buka ' + nama);
    };
    const selesai = "['ok','gagal'].indexOf(document.querySelector('#status').getAttribute('data-s')) >= 0";
    const setel = "document.querySelector('#status').setAttribute('data-s', ''); document.querySelector('#hasil').textContent = ''; ";
    await kirim('Runtime.enable', {}, sid);
    await kirim('Emulation.setDeviceMetricsOverride', { width: 390, height: 800, deviceScaleFactor: 2, mobile: true }, sid);
    await simpan('proyekku/jrgm.toml', '[package]\nname = "p"\nentry = "src/main.jrg"\n');
    // Seperti varian/kunci/Kunci.java di HP: cookie dipasang sebelum halaman dimuat.
    if (process.env.JRG_UJI_KUNCI) await kirim('Network.setCookie', { name: 'jrgkunci', value: process.env.JRG_UJI_KUNCI, url, httpOnly: true, sameSite: 'Strict' }, sid);
    await kirim('Page.navigate', { url }, sid);
    await sampai("document.querySelectorAll('#tab [role=tab]').length > 0", 'tab pertama');
    await simpan('proyekku/src/main.jrg', 'package main\n\nimport "hitung"\n\npub fn main() {\n    wok(hitung::tambah(1, 2))\n}\n');
    await simpan('proyekku/src/hitung.jrg', 'package hitung\n\npub fn tambah(a, b) { a + b }\n');
    await simpan('proyekku/src/rusak.jrg', 'package rusak\n\npub fn f(a) { a + }\n');
    await simpan('argumen.jrg', 'package main\n\npub fn main() {\n    wok(arr::skip(env::args(), 1))\n}\n\nfn test_satu() { assert_eq(1 + 1, 2) }\nfn uji_dua() { assert_eq(2 * 2, 5) }\n');
    await simpan('apku/jrgm.toml', '[package]\nname = "apku"\n\n[android]\nnama = "Apku"\nikon = "lama.png"\n');
    await nilai('location.reload()');
    await new Promise((r) => setTimeout(r, 800));
    await sampai("document.querySelectorAll('#tab [role=tab]').length > 0", 'muat ulang');
    // Logo (0.8.2) termuat di kepala, ikon tab, dan tema "air" mengganti latar serta aksen.
    /* Bahasa baru tanpa ikon ketahuan di sini: namanya disebut. */
    hasil.logoJrg = await nilai("Promise.all(['a.jrg', 'p/jrgm.toml'].map((n) => { var e = document.createElement('div'); e.innerHTML = IDE.ikonBerkas(n); var g = e.firstChild; return g.src ? fetch(g.src).then((r) => r.text()).then((t) => (/FF9038/.test(t) ? 'jingga' : /A9ACB1/.test(t) ? 'abu' : 'lain') + (/c2pa|metadata/i.test(t) ? '+metadata' : '')) : 'bukan gambar'; })).then((x) => x.join('|') + '|' + (IDE.ikonBerkas('Cargo.toml') === IDE.ikonBerkas('jrgm.toml')))");
    hasil.tabPolos = await nilai("[...document.querySelectorAll('#tab [role=tab]')].map((b) => b.querySelectorAll(':scope > svg, :scope > img').length + (b.firstChild.nodeType === 3 ? 'nama' : 'lain') + b.querySelectorAll('.x').length).filter((x, i, a) => a.indexOf(x) === i).join(',')");
    // Bilah bawah HP: lima tab muat dan tidak menimpa apa pun, posisi kursor di kepala.
    { const h = []; for (const w of [320, 360, 390]) { await kirim('Emulation.setDeviceMetricsOverride', { width: w, height: 800, deviceScaleFactor: 2, mobile: true }, sid); await new Promise((r) => setTimeout(r, 150));
      h.push(await nilai("(() => { var n = document.querySelector('#bl-masalah-n'), h = n.hidden, t = n.textContent; n.hidden = false; n.textContent = '12'; var b = [...document.querySelectorAll('#bilah button')], ok = innerWidth === " + w + " && b.every((x, i) => x.scrollWidth <= x.clientWidth && x.getBoundingClientRect().right <= innerWidth + 0.5 && (!i || b[i - 1].getBoundingClientRect().right <= x.getBoundingClientRect().left + 0.5)); n.hidden = h; n.textContent = t; return ok; })()")); }
      hasil.bilahSempit = h.join(',') + '|' + await nilai("(() => { var p = document.querySelector('#st-pos-k'), r = p.getBoundingClientRect(); return p.closest('.atas') !== null && r.width > 10 && /^\\d+:\\d+/.test(p.textContent); })()"); }
    hasil.ikonBerkas = await nilai("fetch('/api/info').then((r) => r.json()).then((d) => { var p = IDE.paket.daftar, e = [].concat.apply([], d.bahasa.map((b) => b.ekst).concat(Object.keys(p).map((k) => p[k].ekst))); return e.filter((x) => IDE.ikonBerkas('a.' + x) === IDE.ikon('berkas')).join(',') + '|' + (IDE.ikonBerkas('constructor') === IDE.ikon('berkas')) + '|' + e.length; })");
    hasil.logo = await nilai("(document.querySelector('.atas .judul img.logo').naturalWidth) + '|' + !!document.querySelector('link[rel=icon][href$=\"logo.png\"]') + '|' + (function () { var h = document.documentElement, l = h.getAttribute('data-tema'); h.setAttribute('data-tema', 'air'); var c = getComputedStyle(h), r = c.getPropertyValue('--bg').trim() + ' ' + c.getPropertyValue('--accent').trim(); h.setAttribute('data-tema', l); return r; })()");
    // Ikon dan logo (0.8.2): delapan bentuk tergambar, logo IDE diganti (blob, bertahan), PNG ke proyek mengisi [android] ikon.
    await nilai("document.querySelector('#tb-lain').click()");
    await nilai("document.querySelector('#o-logo').click()");
    await sampai("(() => { var k = document.querySelector('[data-bentuk=hex] canvas'); return k && k.getContext('2d').getImageData(48, 48, 1, 1).data[3] > 0; })()", 'pratinjau ikon');
    await nilai("document.querySelector('[data-bentuk=hex]').click(); document.querySelector('[data-lgk=ke][data-v=ide]').click(); document.querySelector('#lg-terap').click()");
    await sampai("document.querySelector('.atas img.logo').src.indexOf('blob:') === 0", 'logo diganti');
    await nilai("var j = document.querySelector('#lg-jalur'); j.value = 'apku/aset/ikon.png'; j.oninput(); document.querySelector('#lg-proyek').click()");
    await sampai("/memakainya/.test(document.querySelector('#lg-kabar').textContent)", 'ikon proyek');
    hasil.ikon = await nilai("Promise.all([fetch('/api/baca?nama=apku/jrgm.toml').then((r) => r.json()), fetch('/berkas/apku/aset/ikon.png').then((r) => r.blob())]).then((d) => document.querySelectorAll('.lg-bentuk [data-bentuk]').length + '|' + /ikon += \"aset\\/ikon.png\"/.test(d[0].isi) + '|' + !/lama.png/.test(d[0].isi) + '|' + d[1].type + '|' + (d[1].size > 1000))");
    await nilai("document.querySelector('#lg-polos').click()");
    hasil.logoPolos = await nilai("getComputedStyle(document.querySelector('.atas img.logo')).display + '|' + JSON.parse(localStorage.getItem('jrgide.atur') || '{}').logo");
    await nilai("document.querySelector('#lg-tampil').click()");
    await nilai("document.querySelector('#lg-bawaan').click()");
    await sampai("document.querySelector('.atas img.logo').getAttribute('src') === '/web/aset/logo.png'", 'logo bawaan');
    await nilai("document.querySelector('#le-tutup').click()");
    // Pohon: tiap berkas di proyekku/src punya kolom leluhur + kolom cabang; yang terakhir berujung.
    hasil.pohon = await nilai("Array.prototype.map.call(document.querySelectorAll('#laci [data-buka^=\"proyekku/src/\"]'), function (b) { var r = b.closest('.baris'); return r.querySelectorAll('.pohon i').length + (r.querySelector('.pohon i.c.u') ? 'u' : 'c'); }).join(',')");
    // Pemeriksa: galat tanpa menjalankan, di talang dan di panel Masalah.
    await buka('proyekku/src/rusak.jrg');
    await sampai("document.querySelector('.ed-gutter .is-err')", 'tanda galat di talang');
    hasil.periksa = await nilai("document.querySelector('.ed-gutter .is-err').textContent + ':' + document.querySelector('#bl-masalah-n').textContent");
    await nilai("document.querySelector('#bilah [data-alat=masalah]').click()");
    hasil.masalah = await nilai("document.querySelector('#m-isi b').textContent");
    hasil.simbolBerkas = await nilai("IDE.saran.simbol('package x\\nstruct T { a: int }\\nimpl T {\\n    fn m(self) { 1 }\\n}\\npub fn f() {}\\n', 'jrg').map(function (s) { return s.jenis + ' ' + s.nama + ':' + s.baris; }).join(', ')");
    // Saran ketik: str::spl -> str::split() dengan kursor di kurung, tanda tangannya tampil.
    await nilai("var ta = document.querySelector('#ed textarea'); ta.focus(); ta.setSelectionRange(ta.value.length, ta.value.length); document.execCommand('insertText', false, '\\npub fn g() { str::spl')");
    await sampai("!document.querySelector('.saran').hidden", 'saran ketik');
    await nilai("document.querySelector('#ed textarea').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))");
    await sampai("!document.querySelector('#petunjuk').hidden", 'tanda tangan fungsi');
    hasil.saran = await nilai("document.querySelector('#ed textarea').value.split('\\n').pop() + '|' + document.querySelector('#petunjuk').textContent.split('\\n')[0]");
    // Gandakan dari lembar tindakan berkas.
    await nilai("document.querySelector('#laci [data-aksi-berkas=\"proyekku/src/rusak.jrg\"]').click()");
    await sampai("!!document.querySelector('#bb-salin')", 'lembar berkas');
    await nilai("document.querySelector('#bb-salin').click()");
    await sampai("!!document.querySelector('#laci [data-buka=\"proyekku/src/rusak-salinan.jrg\"]')", 'salinan di laci');
    hasil.salin = await nilai("document.querySelector('#laci [data-buka=\"proyekku/src/rusak-salinan.jrg\"]').getAttribute('data-buka')");
    // Palet buka cepat.
    await nilai("document.querySelector('#j-judul').click()");
    await sampai("!!document.querySelector('#pl-isi')", 'palet');
    hasil.palet = await nilai("var i = document.querySelector('#pl-isi'); i.value = 'argum'; i.oninput(); document.querySelector('#pl-hasil b').textContent");
    await nilai("document.querySelector('#pl-isi').onkeydown(new KeyboardEvent('keydown', { key: 'Enter' }))");
    await sampai("document.querySelector('#j-nama').textContent === 'argumen.jrg'", 'palet membuka berkas');
    // Argumen program dan mode uji.
    await nilai("document.querySelector('#tb-lain').click()");
    await sampai("!!document.querySelector('#o-argumen')", 'Lainnya');
    await nilai("document.querySelector('#o-argumen').click()");
    await sampai("!!document.querySelector('#ar-isi')", 'lembar argumen');
    await nilai(setel + "document.querySelector('#ar-isi').value = 'satu \"dua tiga\"'; document.querySelector('#ar-jalan').click()");
    await sampai(selesai, 'jalankan dengan argumen');
    hasil.argumen = await nilai("document.querySelector('#hasil').textContent.trim()");
    await nilai(setel + "document.querySelector('#tb-lain').click()");
    await sampai("!!document.querySelector('#o-uji')", 'Lainnya (uji)');
    await nilai("document.querySelector('#o-uji').click()");
    await sampai(selesai, 'mode uji');
    hasil.uji = await nilai("document.querySelector('#status').textContent.split(' · ').slice(0, 2).join(' · ') + '|' + document.querySelector('#hasil').textContent.trim().split('\\n').pop() + '|' + document.querySelectorAll('#hasil a[data-baris]').length");
    // Berkas biner dari luar: 700 KB acak, jadi tiga potongan; dibaca balik byte demi byte.
    hasil.unggah = await nilai(`(function () {
      var b = new Uint8Array(700000), x = 7;
      for (var i = 0; i < b.length; i++) { x = (x * 1103515245 + 12345) >>> 0; b[i] = x >>> 24; }
      return IDE.berkas.unggah(function (j, d) { return fetch(j, { method: 'POST', body: JSON.stringify(d) }).then(function (r) { return r.json(); }); },
        [new File([b], 'acak.bin')], 'dari-luar').then(function (h) {
        return fetch('/berkas/dari-luar/acak.bin').then(function (r) { return r.arrayBuffer(); }).then(function (a) {
          var u = new Uint8Array(a), sama = u.length === b.length;
          for (var i = 0; sama && i < u.length; i++) if (u[i] !== b[i]) sama = false;
          return h.jumlah + ' berkas, ' + u.length + ' byte, ' + (sama ? 'utuh' : 'RUSAK');
        });
      });
    })()`);
    // Zip folder (unduhan peramban): dibaca balik lewat direktori pusatnya.
    hasil.zip = await nilai(`IDE.berkas.zip([{ nama: 'a/x.txt', data: new TextEncoder().encode('halo') }, { nama: 'a/b/y.txt', data: new Uint8Array([0, 255, 1]) }])
      .arrayBuffer().then(function (b) {
        var u = new Uint8Array(b), v = new DataView(b), akhir = u.length - 22, n = v.getUint16(akhir + 10, true), p = v.getUint32(akhir + 16, true), keluar = [];
        for (var i = 0; i < n; i++) {
          var panjang = v.getUint16(p + 28, true), besar = v.getUint32(p + 24, true), lokal = v.getUint32(p + 42, true);
          var nama = new TextDecoder().decode(u.subarray(p + 46, p + 46 + panjang));
          var awal = lokal + 30 + v.getUint16(lokal + 26, true) + v.getUint16(lokal + 28, true);
          keluar.push(nama + '=' + (nama === 'a/x.txt' ? new TextDecoder().decode(u.subarray(awal, awal + besar)) : besar));
          p += 46 + panjang;
        }
        return keluar.join(',');
      })`);
    // Tombol kembali Android: menutup lembar yang terbuka (true), lalu tidak ada lagi yang ditutup (false).
    await nilai('(() => { for (var i = 0; i < 9 && window.jrgKembali(); i++); })()');
    await nilai("document.querySelector('#tb-lain').click()");
    hasil.kembali = await nilai("[window.jrgKembali(), document.querySelector('#lembar').classList.contains('is-on'), window.jrgKembali()].join(',')");
    // Latar: gambar lewat pemilih berkas Pengaturan, video lewat IDE.latar.simpan (direkam di halaman).
    const png = path.join(profil, 'latar.png');
    fs.writeFileSync(png, Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGP8z8DAwMDAxMDAwMDAAAANHQEDasKb6QAAAABJRU5ErkJggg==', 'base64'));
    await nilai("document.querySelector('#tb-lain').click()");
    await nilai("[...document.querySelectorAll('#lembar .baris')].find((b) => /Pengaturan/.test(b.textContent)).click()");
    const dok = await kirim('DOM.getDocument', {}, sid);
    const inp = await kirim('DOM.querySelector', { nodeId: dok.result.root.nodeId, selector: '#lt-berkas' }, sid);
    await kirim('DOM.setFileInputFiles', { nodeId: inp.result.nodeId, files: [png] }, sid);
    await sampai("document.querySelector('#latar img') && document.querySelector('#latar img').naturalWidth > 0", 'latar gambar');
    hasil.latarGambar = await nilai("[document.querySelector('#latar img').naturalWidth, document.documentElement.classList.contains('ada-latar'), /rgba\\(.*0\\.75\\)/.test(getComputedStyle(document.querySelector('.atas')).backgroundColor)].join(',')");
    hasil.latarVideo = await nilai(`new Promise(function (ok) {
      var c = document.createElement('canvas'); c.width = 64; c.height = 48;
      var g = c.getContext('2d'), r = new MediaRecorder(c.captureStream(10), { mimeType: 'video/webm' }), potong = [], n = 0;
      var t = setInterval(function () { g.fillStyle = n++ % 2 ? '#f00' : '#00f'; g.fillRect(0, 0, 64, 48); }, 50);
      r.ondataavailable = function (e) { potong.push(e.data); };
      r.onstop = function () { clearInterval(t); ok(new Blob(potong, { type: 'video/webm' })); };
      r.start(); setTimeout(function () { r.stop(); }, 600);
    }).then(function (b) { return IDE.latar.simpan(new File([b], 'latar.webm', { type: 'video/webm' }), { latarTembus: 25, latarRedup: 35 }); })
      .then(function () { var v = document.querySelector('#latar video'); return new Promise(function (ok) {
        if (v.readyState >= 1) return ok(v);
        v.onloadedmetadata = function () { ok(v); }; v.onerror = function () { ok(v); };
      }); }).then(function (v) { return [v.muted, v.loop, v.error ? 'galat ' + v.error.code : 'terbaca', !document.querySelector('#latar img')].join(','); })`);
    await nilai("IDE.latar.hapus({})");
    hasil.latarHapus = await nilai("[document.documentElement.classList.contains('ada-latar'), !!document.querySelector('#latar video')].join(',')");
    await nilai('window.jrgKembali()');
    // Berkas besar: textarea cuma memegang jendela di sekitar kursor; ketikan di dekat akhir tersimpan
    // di baris yang benar, dan urung mengembalikan isi persis.
    const besar = Array.from({ length: 3000 }, (_, i) => 'fn f' + i + '() { wok(' + i + ') }').join('\n') + '\n';
    await simpan('besar.jrg', besar);
    await nilai('location.reload()');
    await new Promise((r) => setTimeout(r, 1500));
    await nilai("document.querySelector('#tb-menu').click()");
    await buka('besar.jrg');
    await nilai("(() => { document.dispatchEvent(new KeyboardEvent('keydown', { key: 'g', ctrlKey: true, bubbles: true })); var i = document.querySelector('#pl-isi'); i.value = ':2990'; i.dispatchEvent(new Event('input')); document.querySelector('#pl-hasil button').click(); })()");
    for (const c of 'xyz') await kirim('Input.insertText', { text: c }, sid);
    // Input.insertText dan Runtime.evaluate lewat jalur berbeda: tunggu ketikannya tiba sebelum Ctrl+S.
    await sampai("document.querySelector('.ed-ta').value.indexOf('xyzfn f2989()') >= 0", 'ketikan xyz tiba');
    const simpanKetik = "(() => { document.querySelector('.ed-ta').dispatchEvent(new KeyboardEvent('keydown', { key: 's', ctrlKey: true, bubbles: true, cancelable: true })); return new Promise((r) => setTimeout(r, 700)); })()";
    await nilai(simpanKetik);
    const sesudah = await nilai("fetch('/berkas/besar.jrg').then((r) => r.text())");
    await nilai("document.querySelector('.ed-ta').dispatchEvent(new KeyboardEvent('keydown', { key: 'z', ctrlKey: true, bubbles: true, cancelable: true }))");
    await nilai(simpanKetik);
    const urung = await nilai("fetch('/berkas/besar.jrg').then((r) => r.text())");
    hasil.jendela = [await nilai("document.querySelector('.ed-ta').value.split('\\n').length"), sesudah.split('\n')[2989],
      urung === besar ? 'urung persis' : 'urung BEDA ' + (() => { const a = besar.split('\n'), b = urung.split('\n'); for (let i = 0; i < Math.max(a.length, b.length); i++) if (a[i] !== b[i]) return a.length + '/' + b.length + ' baris ' + (i + 1) + ': ' + JSON.stringify(a[i]) + ' -> ' + JSON.stringify(b[i]); return '?'; })()].join('|');

    // 0.17.1 — ketukan jari jauh dari jendela ketik (kursor di baris 2990, gulir ke atas): kursor di baris yang diketuk,
    // bukan di awal jendela lama (dulu baris ±130, karena peramban menguji-tekan sebelum jendelanya pindah).
    await kirim('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 }, sid);
    await nilai("document.querySelector('#ed .ed-scroll').scrollTop = 0");
    await new Promise((r) => setTimeout(r, 500));
    const bk = JSON.parse(await nilai("JSON.stringify(document.querySelector('#ed .ed-blk[style*=\"top: 0px\"]').children[8].getBoundingClientRect())"));
    await kirim('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: bk.left + 2, y: bk.top + bk.height / 2 }] }, sid);
    await new Promise((r) => setTimeout(r, 60));
    await kirim('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] }, sid);
    await new Promise((r) => setTimeout(r, 600));
    hasil.ketukJauh = await nilai("document.querySelector('#st-pos').textContent + '|' + Math.round(document.querySelector('#ed .ed-scroll').scrollTop)");
    await kirim('Emulation.setTouchEmulationEnabled', { enabled: false }, sid);

    // 1.0.0 — sorotan berkas besar dari pekerja datang sebagai TAMBALAN (cuma bagian yang berubah): sesudah suntingan
    // beruntun yang mengubah sorotan banyak baris (buka/tutup komentar blok, baris baru), hasilnya sama persis dengan
    // sorotan penuh dari nol.
    await nilai("(() => { const asal = IDE.Editor.prototype.sesudahRender; IDE.Editor.prototype.sesudahRender = function () { window.__edUji = this; return asal.apply(this, arguments); }; return 1; })()");
    const sorotSama = "(() => { const ed = window.__edUji; if (!ed) return 'tanpa penyunting'; const b = IDE.hl.barisSeimbang(IDE.hl.render(ed.getValue(), ed.lang)), H = ed.barisHtml; " +
      "if (H.length !== b.length) return 'baris ' + H.length + '/' + b.length; let n = 0; for (let i = 0; i < H.length; i++) if (H[i] != null && H[i] !== b[i]) n++; return n ? n + ' baris beda' : 'sama'; })()";
    const tambal = [];
    for (const [posisi, teks] of [[0.5, '/* '], [0.8, ' */'], [0.3, '\nlet q = 1\n']]) {
      await nilai("(() => { const ta = document.querySelector('.ed-ta'); ta.focus(); const p = Math.floor(ta.value.length * " + posisi + "); ta.setSelectionRange(p, p); return 1; })()");
      await kirim('Input.insertText', { text: teks }, sid);
      let h = '';
      for (let i = 0; i < 40; i++) { await new Promise((r) => setTimeout(r, 250)); h = await nilai(sorotSama); if (h === 'sama') break; }
      tambal.push(h);
    }
    hasil.sorotTambal = tambal.join(',');


    // 0.7 — alat kode. Kursor ditaruh lewat textarea (berkas kecil: jendela = seluruh berkas).
    const kursorDi = (teks, geser) => nilai("(() => { var ta = document.querySelector('.ed-ta'); ta.focus(); var i = ta.value.indexOf(" + JSON.stringify(teks) + ") + " + (geser || 0) + "; ta.setSelectionRange(i, i); ta.dispatchEvent(new Event('select')); return i; })()");
    const tombol = (key, mod) => nilai("document.dispatchEvent(new KeyboardEvent('keydown', Object.assign({ key: '" + key + "', bubbles: true, cancelable: true }, " + JSON.stringify(mod || {}) + ")))");
    const tunggu = (ms) => new Promise((r) => setTimeout(r, ms));
    await simpan('kd/a.jrg', 'package main\n\nimport "b"\n\npub fn main() {\n    wok(b::kalikan(2))\n}\n');
    await simpan('kd/b.jrg', 'package b\n\npub fn kalikan(x) { x * 3 }\n');
    await simpan('kd/rapi.jrg', 'package main\n\npub fn main() {\nif true {\n        wok("a {")\n  }\n}\n');
    await simpan('kd/todo.jrg', '// TODO: satu\nfn f() {} // FIXME dua\n// TODOS bukan\n');
    await simpan('kd/rw.jrg', 'versi satu\n');
    await simpan('kd/rw.jrg', 'versi dua\n');
    await simpan('kd/hilang.jrg', 'isi yang dihapus\n');
    await nilai("fetch('/api/hapus', { method: 'POST', body: JSON.stringify({ nama: 'kd/hilang.jrg' }) })");
    await nilai('location.reload()');
    await tunggu(1200);
    await nilai("document.querySelector('#tb-menu').click()");
    await buka('kd/a.jrg');
    await kursorDi('kalikan', 2);
    await tombol('F12');
    await sampai("document.querySelector('#j-nama').textContent === 'kd/b.jrg'", 'ke definisi');
    await tunggu(200);
    hasil.definisi = await nilai("document.querySelector('#j-nama').textContent + '|' + document.querySelector('#st-pos').textContent");
    await kursorDi('kalikan', 1);
    await tombol('F12', { shiftKey: true });
    await sampai("document.querySelectorAll('#kd-hasil [data-i]').length > 0", 'rujukan');
    hasil.rujukan = await nilai("document.querySelectorAll('#kd-hasil [data-i]').length + '|' + document.querySelector('#kd-hasil mark').textContent");
    await nilai('window.jrgKembali()');
    await tombol('F2');
    await sampai("!!document.querySelector('#gn-baru')", 'ganti nama');
    await nilai("document.querySelector('#gn-baru').value = 'kali3'; document.querySelector('#gn-ok').click()");
    await sampai("!document.querySelector('#lembar').classList.contains('is-on')", 'ganti nama selesai');
    await sampai("Promise.all(['kd/a.jrg', 'kd/b.jrg'].map((n) => fetch('/berkas/' + n).then((r) => r.text()))).then((d) => d.every((t) => /kali3/.test(t)))", 'ganti nama tersimpan');
    hasil.gantiNama = await nilai("Promise.all(['kd/a.jrg', 'kd/b.jrg'].map((n) => fetch('/berkas/' + n).then((r) => r.text()))).then((d) => d.map((t) => (t.match(/kali3/g) || []).length + '/' + (t.match(/kalikan/g) || []).length).join(','))");
    // Rapikan, pindah dan hapus baris, pasangan kurung.
    await buka('kd/rapi.jrg');
    await tombol('F', { shiftKey: true, altKey: true });
    await sampai("/\\n    if true/.test(document.querySelector('.ed-ta').value)", 'rapikan');
    hasil.rapikan = await nilai("JSON.stringify(document.querySelector('.ed-ta').value)");
    // Rapikan penuh lewat formatter JRG (jrgm fmt di mesin ini; jrgc --fmt kalau ada): spasi di dalam baris juga.
    await simpan('kd/acak.jrg', 'package main\npub   fn   main( ){\nlet    angka=[1,2,3]\n}\n');
    await nilai("document.querySelector('#tb-menu').click()");
    await buka('kd/acak.jrg');
    await tombol('F', { shiftKey: true, altKey: true });
    await sampai("/let angka = \\[1, 2, 3\\]/.test(document.querySelector('.ed-ta').value)", 'rapikan penuh');
    hasil.rapikanPenuh = await nilai("document.querySelector('.ed-ta').value.split('\\n')[1] + '|' + /jrgm fmt|jrgc --fmt/.test(document.querySelector('#toast').textContent)");
    await buka('kd/rapi.jrg');
    await kursorDi('wok');
    await nilai("document.querySelector('.ed-ta').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', altKey: true, bubbles: true, cancelable: true }))");
    hasil.pindahBaris = await nilai("document.querySelector('.ed-ta').value.split('\\n').slice(2, 5).map((l) => l.trim()).join('|')");
    await nilai("document.querySelector('.ed-ta').dispatchEvent(new KeyboardEvent('keydown', { key: 'K', ctrlKey: true, shiftKey: true, bubbles: true, cancelable: true }))");
    hasil.hapusBaris = await nilai("String(document.querySelector('.ed-ta').value.split('\\n').length)");
    await kursorDi('{', 1);
    await sampai("document.querySelectorAll('.ed-kurung:not([hidden])').length > 0", 'sorot kurung');
    hasil.kurung = await nilai("String(document.querySelectorAll('.ed-kurung:not([hidden])').length)");
    // Keadaan per tab: urung dan kursor tetap ada sesudah pindah tab dan kembali.
    await kursorDi('fn main', 7);
    await kirim('Input.insertText', { text: 'Q' }, sid);
    await buka('kd/b.jrg');
    await nilai("document.querySelector('[role=tab][data-i=\"' + [...document.querySelectorAll('#tab [role=tab]')].findIndex((b) => /rapi/.test(b.textContent)) + '\"]').click()");
    await tunggu(150);
    const posTab = await nilai("document.querySelector('#st-pos').textContent");
    await nilai("document.querySelector('.ed-ta').dispatchEvent(new KeyboardEvent('keydown', { key: 'z', ctrlKey: true, bubbles: true, cancelable: true }))");
    hasil.tabKeadaan = posTab + '|' + await nilai("document.querySelector('.ed-ta').value.indexOf('mainQ') < 0 && document.querySelector('.ed-ta').value.indexOf('main') > 0");
    // Cuplikan: `fori` + Tab.
    await kursorDi('pub fn', 0);
    for (const c of 'fori') await kirim('Input.insertText', { text: c }, sid);
    await sampai("document.querySelector('.saran') && !document.querySelector('.saran').hidden", 'saran cuplikan');
    hasil.cuplikanSaran = await nilai("document.querySelector('.saran .sr').textContent");
    await nilai("document.querySelector('.ed-ta').dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true }))");
    for (const c of '10') await kirim('Input.insertText', { text: c }, sid);
    hasil.cuplikan = await nilai("JSON.stringify(document.querySelector('.ed-ta').value.split('\\n').slice(2, 4).join('\\n'))");
    // Riwayat: salinan 'versi satu' dibandingkan lalu dipulihkan.
    await buka('kd/rw.jrg');
    await nilai("(() => { document.dispatchEvent(new KeyboardEvent('keydown', { key: 'p', ctrlKey: true, shiftKey: true, bubbles: true })); var i = document.querySelector('#pl-isi'); i.value = '>riwayat berkas'; i.dispatchEvent(new Event('input')); document.querySelector('#pl-hasil button').click(); })()");
    await sampai("document.querySelectorAll('#lembar [data-i]').length > 0", 'daftar riwayat');
    await nilai("document.querySelector('#lembar [data-i]').click()");
    await sampai("!!document.querySelector('#rw-pulih')", 'beda riwayat');
    hasil.riwayatBeda = await nilai("[document.querySelector('.bd-min').textContent, document.querySelector('.bd-plus').textContent].join('|')");
    await nilai("document.querySelector('#rw-pulih').click()");
    hasil.riwayat = await nilai("JSON.stringify(document.querySelector('.ed-ta').value)");
    // Berkas terhapus dipulihkan dari riwayatnya.
    await nilai("(() => { document.dispatchEvent(new KeyboardEvent('keydown', { key: 'p', ctrlKey: true, shiftKey: true, bubbles: true })); var i = document.querySelector('#pl-isi'); i.value = '>berkas terhapus'; i.dispatchEvent(new Event('input')); document.querySelector('#pl-hasil button').click(); })()");
    await sampai("document.querySelectorAll('#lembar [data-i]').length > 0", 'daftar berkas terhapus');
    await nilai("[...document.querySelectorAll('#lembar [data-i]')].find((b) => /hilang/.test(b.textContent)).click()");
    await sampai("!!document.querySelector('#th-pulih')", 'pratinjau berkas terhapus');
    await nilai("document.querySelector('#th-pulih').click()");
    await sampai("document.querySelector('#j-nama').textContent === 'kd/hilang.jrg'", 'berkas dipulihkan');
    hasil.terhapus = await nilai("fetch('/berkas/kd/hilang.jrg').then((r) => r.text())");
    // TODO di semua berkas.
    await nilai("(() => { document.dispatchEvent(new KeyboardEvent('keydown', { key: 'p', ctrlKey: true, shiftKey: true, bubbles: true })); var i = document.querySelector('#pl-isi'); i.value = '>daftar todo'; i.dispatchEvent(new Event('input')); document.querySelector('#pl-hasil button').click(); })()");
    await sampai("document.querySelectorAll('#kd-hasil [data-i]').length > 0", 'daftar TODO');
    hasil.todo = await nilai("[...document.querySelectorAll('#kd-hasil b')].map((b) => b.textContent).filter((t) => /^kd\\//.test(t)).join(',')");
    await nilai('window.jrgKembali()');

    // Cari dan ganti dengan pola + kata utuh; palet @ ke simbol.
    await buka('kd/b.jrg');
    await nilai("(() => { document.dispatchEvent(new KeyboardEvent('keydown', { key: 'p', ctrlKey: true, shiftKey: true, bubbles: true })); var i = document.querySelector('#pl-isi'); i.value = '>cari dan ganti'; i.dispatchEvent(new Event('input')); document.querySelector('#pl-hasil button').click(); })()");
    await sampai("!!document.querySelector('#c-pola')", 'lembar cari');
    await nilai("document.querySelector('#c-pola').checked = true; document.querySelector('#c-utuh').checked = true; var k = document.querySelector('#c-kata'); k.value = 'x(\\\\s*)\\\\*'; k.dispatchEvent(new Event('input')); document.querySelector('#c-ganti').value = 'y$1/'; document.querySelector('#c-ganti').dispatchEvent(new Event('input')); document.querySelector('#c-semua').click()");
    hasil.cariPola = await nilai("document.querySelector('.ed-ta').value.split('\\n')[2]");
    await nilai("(() => { document.dispatchEvent(new KeyboardEvent('keydown', { key: 'o', ctrlKey: true, shiftKey: true, bubbles: true })); var i = document.querySelector('#pl-isi'); i.value = '@kali'; i.dispatchEvent(new Event('input')); return document.querySelector('#pl-hasil b').textContent + '|' + (document.querySelector('#pl-hasil button').click(), document.querySelector('#st-pos').textContent); })()");
    hasil.paletSimbol = await nilai("document.querySelector('#st-pos').textContent");
    // Profil.
    await buka('kd/b.jrg');
    await simpan('kd/p.jrg', 'fn f(n) { n * 2 }\npub fn main() { wok(f(21)) }\n');
    // Penanda di dokumen lama: pemeriksaan baru dihitung sesudah halaman benar-benar dimuat ulang.
    await nilai('window.__lama = 1; location.reload()');
    await tunggu(500);
    await sampai("!window.__lama && !!document.querySelector('#j-nama') && document.querySelector('#j-nama').textContent === 'kd/b.jrg'", 'sesi dipulihkan');
    hasil.sesi = await nilai("[...document.querySelectorAll('#tab [role=tab]')].map((b) => b.textContent).filter((t) => /^(a|b|rapi|rw|hilang)\\.jrg$/.test(t)).join(',') + '|' + document.querySelector('#j-nama').textContent");
    await nilai("document.querySelector('#tb-menu').click()");
    await buka('kd/p.jrg');
    await nilai(setel + "document.dispatchEvent(new KeyboardEvent('keydown', { key: 'p', ctrlKey: true, shiftKey: true, bubbles: true })); var i = document.querySelector('#pl-isi'); i.value = '>profil'; i.dispatchEvent(new Event('input')); document.querySelector('#pl-hasil button').click();");
    await sampai(selesai, 'profil selesai');
    hasil.profil = await nilai("document.querySelector('#status').textContent.split(' · ')[0] + '|' + !!document.querySelector('#hasil .profil .pf-fn') + '|' + /(^|\\n)42\\n/.test(document.querySelector('#hasil').textContent) + '|' + [...document.querySelectorAll('#hasil .pf-nama code')].map((e) => e.textContent).sort().join(',')");

    // Terminal (0.8): PTY sungguhan, warna, Ctrl dari baris tombol, layar alternatif, buka lewat OSC,
    // ukuran sampai ke stty, huruf lebar, jalankan di terminal, sesi pulih sesudah muat ulang.
    const ketik = async (t) => { for (const c of t) await kirim('Input.insertText', { text: c }, sid); };
    const enter = () => kirim('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }, sid);
    // Layar dan riwayat gulirnya: ubah ukuran (mis. keluar dari layar penuh) memindah baris atas ke riwayat.
    const layar = "document.querySelector('.t-layar:not([hidden])').textContent";
    const perintahT = async (baris, tanda, apa) => { await ketik(baris); await enter(); await sampai(layar + '.indexOf(' + JSON.stringify(tanda) + ') >= 0', apa); };
    await nilai("document.querySelector('#bilah [data-alat=konsol]').click()");
    await sampai("!!document.querySelector('.t-layar:not([hidden]) .vkur')", 'kursor terminal');
    // Terminal memenuhi layar HP: kepala IDE disembunyikan, laci berkas dibuka dari bilah sesi dan benar-benar tampil.
    await nilai("document.querySelector('#t-laci').click()");
    await tunggu(400);
    hasil.termLaci = await nilai("(() => { var a = document.querySelector('#app'), r = document.querySelector('#laci').getBoundingClientRect(); return [a.classList.contains('alat-penuh'), getComputedStyle(document.querySelector('.atas')).display, r.left >= 0 && r.width > 200 && r.height > 300, document.elementFromPoint(r.left + 40, r.top + 200).closest('#laci') !== null].join('|'); })()");
    await nilai("document.querySelector('#tirai-laci').click()");
    await perintahT("printf '\\033[1;31mmerah\\033[0m %s\\n' \"$((6*7))\"", 'merah 42', 'warna');
    hasil.termWarna = await nilai("(() => { var s = [...document.querySelectorAll('.t-layar:not([hidden]) .t-scr .vf1')].filter((e) => e.textContent === 'merah')[0]; return s ? s.className + '|' + getComputedStyle(s).fontWeight : 'tidak ada'; })()");
    await ketik('sleep 30'); await enter(); await tunggu(400);
    const tekanKunci = (k) => nilai("(() => { var b = document.querySelector('#t-kunci [data-kunci=\"" + k + "\"]'); b.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, clientX: 5, clientY: 50 })); b.dispatchEvent(new PointerEvent('pointerup', { bubbles: true, clientX: 5, clientY: 50 })); return b.getAttribute('data-n'); })()");
    hasil.termCtrl = String(await tekanKunci('CTRL'));
    await ketik('c');
    await perintahT('echo kode=$?', 'kode=130', 'Ctrl+C dari baris tombol');
    hasil.termCtrl += '|130';
    await ketik("printf '\\033[?1049hLAYAR-ALT-%s\\n' $((3*3)); read x; printf '\\033[?1049l'"); await enter();
    await sampai("document.querySelector('.t-layar:not([hidden])').classList.contains('alt') && " + layar + ".indexOf('LAYAR-ALT-9') >= 0", 'layar alternatif');
    await enter();
    await sampai("!document.querySelector('.t-layar:not([hidden])').classList.contains('alt')", 'layar alternatif ditutup');
    hasil.termAlt = 'masuk|keluar|' + await nilai(layar + ".indexOf('LAYAR-ALT-9') < 0");
    /* Kutipnya memecah kata: yang ditunggu keluarannya, bukan gema baris yang diketik. */
    await perintahT('stty size; echo "ukuran"-ok', 'ukuran-ok', 'stty size');
    hasil.termUkuran = await nilai("(() => { var v = IDE.term.sesi()[0].vt, m = " + layar + ".match(/(\\d+) (\\d+)\\s*ukuran-ok/); return m ? (m[1] == v.baris && m[2] == v.kolom) + '|' + v.kolom : 'tidak ada: ' + " + layar + ".slice(-200); })()");
    // Kursor yang bergerak tanpa tulisan (panah kanan bash UTF-8 = CSI C) tergambar di tempatnya; dulu tertinggal.
    const V = "IDE.term.sesi()[0].vt", kolomGambar = "(() => { var k = document.querySelector('.t-layar:not([hidden]) .vkur'), n = 0; while (k && (k = k.previousSibling)) n += k.textContent.length; return n; })()";
    const gerak = [];
    for (const u of ['\\x1b[7G', '\\x1b[3C', '\\x1b[2D', '\\x1b[1;5H', '\\r']) { await nilai(V + ".tulis('" + u + "')"); await tunggu(60); gerak.push(await nilai(kolomGambar + " === " + V + ".x ? " + V + ".x : 'beda'")); }
    hasil.termKursor = gerak.join(',');
    // Papan ketik dibuka lalu ditutup, layar diputar bolak-balik: isinya utuh, layar tidak setengah kosong.
    await perintahT("clear; i=0; while [ $i -lt 60 ]; do echo brs-$i; i=$((i+1)); done; echo $(printf 'P%.0s' $(seq 1 70))ujung; echo 'ge'ser", 'geser', 'isi untuk ubah ukuran');
    const layarHp = async (w, h) => { await kirim('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 2, mobile: true }, sid); await tunggu(500); };
    const isiT = 'IDE.term.teks()', isi0 = await nilai(isiT), kosongBawah = V + '.baris - 1 - ' + V + '.y';
    await layarHp(390, 430); await layarHp(390, 800);
    hasil.termUbah = (await nilai(isiT) === isi0) + '|' + await nilai(kosongBawah);
    await layarHp(250, 800); await layarHp(800, 390); await layarHp(390, 800);
    hasil.termUbah += '|' + await nilai('/P{70}ujung/.test(' + isiT + ')');
    // PgUp di prompt menggulir riwayat.
    await tekanKunci('PGUP'); await tunggu(120);
    hasil.termGulir = await nilai("(() => { var e = document.querySelector('.t-layar:not([hidden])'); return e.scrollHeight - e.scrollTop - e.clientHeight > 100; })()") + '';
    await tekanKunci('PGDN'); await tunggu(120);
    // Bilah Salin: tidak menutupi pilihan, bisa digeser, dan tempatnya diingat.
    const jari = (t, x, y) => kirim('Input.dispatchTouchEvent', { type: t, touchPoints: t === 'touchEnd' ? [] : [{ x, y }] }, sid);
    const bilah = async () => JSON.parse(await nilai("(() => { var b = document.querySelector('.t-pilihbar').getBoundingClientRect(), i = document.querySelector('.t-sorot i').getBoundingClientRect(); return JSON.stringify([b.left, b.top, b.bottom, i.top, i.bottom]); })()"));
    const bebas = (b) => b[2] <= b[3] || b[1] >= b[4], tahan = async (y) => { await jari('touchStart', 30, y); await tunggu(620); await jari('touchEnd'); await tunggu(150); };
    await tahan(70); const b1 = await bilah();
    await jari('touchStart', b1[0] + 60, b1[1] + 20); for (let i = 1; i < 6; i++) await jari('touchMove', b1[0] + 60, b1[1] + 20 + i * 50); await jari('touchEnd'); await tunggu(150);
    const b2 = await bilah(); await nilai("document.querySelector('[data-p=tutup]').click()"); await tunggu(400);
    await tahan(130); const b3 = await bilah();
    hasil.termBilah = [bebas(b1), Math.round(b2[1] - b1[1]) === 250, Math.abs(b3[1] - b2[1]) < 2, bebas(b3)].join('|');
    // Tempel di aplikasi Android: isinya datang sebagai peristiwa dari JRGKlip, tanpa lembar tempel manual.
    await nilai("window.JRGKlip = { minta() { setTimeout(() => window.dispatchEvent(new CustomEvent('jrg-klip', { detail: 'echo kl\"\"ip-$((5*5))' })), 20); } }; document.querySelector('[data-p=tempel]').click()");
    await tunggu(300); await enter(); await sampai(layar + ".indexOf('klip-25') >= 0", 'tempel lewat JRGKlip');
    hasil.termKlip = await nilai("delete window.JRGKlip; !document.querySelector('.lembar.is-on') + ''");
    await perintahT("printf '\\xe6\\xbc\\xa2X\\n'", '漢X', 'huruf lebar');
    hasil.termLebar = await nilai("[...document.querySelectorAll('.t-layar:not([hidden]) .vw2')].some((e) => e.textContent === '漢') + ''");
    // 1.0.0 — kursor tetap berkedip, tapi lewat kelas dari pengatur waktu (2 kali per detik), bukan animasi CSS yang
    // menghitung ulang gaya tiap bingkai (±13% satu inti selama berkedip, terukur).
    hasil.termKedip = await nilai("new Promise((r) => { document.querySelector('#t-masuk').focus(); let padam = false; const t0 = Date.now(); " +
      "const c = setInterval(() => { const k = document.querySelector('.t-layar:not([hidden]) .vkur'); if (k && k.classList.contains('padam')) padam = true; " +
      "if (Date.now() - t0 > 1500) { clearInterval(c); r(padam + '|' + document.querySelector('.t-layar:not([hidden])').getAnimations({ subtree: true }).filter((a) => a.playState === 'running').length); } }, 50); })");
    // Tempelan banyak baris dari papan ketik HP (sisipan tanpa event paste) tetap banyak baris; dulu `<input>` menyambungnya.
    await kirim('Input.insertText', { text: 'echo tp-$((2*1))\necho tq-$((2*2))\n' }, sid); await enter();
    await sampai(layar + ".indexOf('tq-4') >= 0", 'tempelan banyak baris');
    hasil.termTempel = await nilai(layar + ".indexOf('tp-2echo') < 0 && " + layar + ".indexOf('tp-2') >= 0") + '';
    // Konsol berbaris: tempelan tiga baris tinggal di kotak (yang tumbuh), lalu dijalankan sebagai satu skrip.
    await nilai("document.querySelector('#t-menu').click()"); await tunggu(200);
    await nilai("document.querySelector('#tm-baris').click()"); await tunggu(300);
    await nilai("document.querySelector('#k-masuk').focus()");
    await kirim('Input.insertText', { text: 'echo ka-$((3*1))\necho kb-$((3*2))\necho kc-ok' }, sid);
    const tinggiKotak = await nilai("document.querySelector('#k-masuk').getBoundingClientRect().height > 50");
    await nilai("document.querySelector('#k-kirim').click()");
    await sampai("/ka-3\\nkb-6\\nkc-ok/.test(document.querySelector('#k-layar').textContent)", 'konsol berbaris menjalankan tempelan');
    hasil.konsolTempel = tinggiKotak + '|ok';
    await nilai("document.querySelector('#k-ke-term').click()"); await tunggu(300);
    await perintahT('echo isi-osc > dibuka.txt; buka dibuka.txt; echo buka-ok', 'buka-ok', 'buka lewat OSC');
    await sampai("document.querySelector('#j-nama').textContent === 'dibuka.txt'", 'berkas terbuka dari terminal');
    hasil.termBuka = await nilai("document.querySelector('#j-nama').textContent");
    await simpan('kd/term.jrg', 'pub fn main() {\n    wok("di-terminal", 6 * 7)\n}\n');
    await perintahT('buka kd/term.jrg; echo buka2-ok', 'buka2-ok', 'buka kd/term.jrg');
    await sampai("document.querySelector('#j-nama').textContent === 'kd/term.jrg'", 'kd/term.jrg terbuka');
    await nilai("document.querySelector('#t-turun').click()");
    await nilai("document.querySelector('.ed-ta').focus(); document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true, shiftKey: true, bubbles: true }))");
    await sampai(layar + ".indexOf('di-terminal 42') >= 0", 'jalankan di terminal');
    hasil.termJalan = 'di-terminal 42';
    await nilai("document.querySelector('#t-baru').click()");
    await sampai("document.querySelectorAll('#t-tab [role=tab]').length === 2 && !!document.querySelector('.t-layar:not([hidden]) .vkur')", 'sesi kedua');
    await perintahT('echo sesi-$((1+1)); bahasa; echo bhs-ok', 'bhs-ok', 'sesi kedua menjawab');
    await nilai('location.reload()');
    await tunggu(800);
    await sampai("!!document.querySelector('#bilah [data-alat=konsol]')", 'muat ulang');
    // Tadi di terminal: panelnya terbuka lagi sendiri (Android membuat ulang aplikasinya), tanpa diketuk.
    await sampai("!document.querySelector('#konsol').hidden && document.querySelectorAll('#t-tab [role=tab]').length === 2 && " + layar + ".indexOf('sesi-2') >= 0", 'sesi pulih');
    await nilai("document.querySelector('#t-tab [data-i=\"0\"]').click()");
    await sampai(layar + ".indexOf('di-terminal 42') >= 0", 'isi sesi pertama pulih');
    hasil.termPulih = '2|sesi-2|di-terminal 42';
    // Memulihkan tidak menjalankan lagi perintah IDE di keluaran lama (dulu `bahasa` mengetik "0" ke shell).
    await tunggu(800);
    hasil.termUlang = await nilai("[...document.querySelectorAll('.t-layar')].some((e) => /not found|tidak ditemukan/.test(e.textContent)) + '|' + document.querySelector('#j-nama').textContent");
    await nilai("document.querySelector('#t-tab [data-x=\"1\"]').click()");
    await sampai("document.querySelectorAll('#t-tab [role=tab]').length === 1", 'sesi ditutup');
    hasil.termTutup = await nilai("fetch('/api/pty').then((r) => r.json()).then((d) => String(d.sesi.length))");
    // Bahasa terkompilasi (kalau kompilator C ada di mesin ini) lewat tombol Jalankan, galatnya bertaut.
    const adaC = await nilai("fetch('/api/info').then((r) => r.json()).then((d) => !!d.bahasa.filter((b) => b.id === 'c' && b.program).length)");
    if (adaC) {
      await nilai("document.querySelector('#t-turun').click()");
      await simpan('kd/c1.c', '#include <stdio.h>\nint main(void) { printf("C %d\\n", 6 * 7); return 0; }\n');
      await simpan('kd/c2.c', 'int main(void) {\n    return x;\n}\n');
      const bukaT = async (n) => {
        await nilai("document.querySelector('#bilah [data-alat=konsol]').click()");
        await sampai("!!document.querySelector('.t-layar:not([hidden]) .vkur')", 'terminal');
        await perintahT('buka ' + n + '; echo dibuka-' + n.length, 'dibuka-' + n.length, 'buka ' + n);
        await sampai("document.querySelector('#j-nama').textContent === '" + n + "'", n + ' terbuka');
        await nilai("document.querySelector('#t-turun').click()");
      };
      await bukaT('kd/c1.c');
      await nilai("document.querySelector('#tb-jalan').click()");
      await sampai(selesai, 'C selesai');
      const c1 = await nilai("document.querySelector('#hasil').textContent");
      await bukaT('kd/c2.c');
      await nilai("document.querySelector('#tb-jalan').click()");
      await sampai("document.querySelector('#hasil a[data-berkas]') && document.querySelector('#status').getAttribute('data-s') === 'gagal'", 'galat C bertaut');
      hasil.bahasaC = c1.trim() + '|' + await nilai("(() => { var a = document.querySelector('#hasil a[data-berkas]'); return a ? a.getAttribute('data-berkas') + ':' + a.getAttribute('data-baris') : 'tanpa tautan'; })()");
    } else hasil.bahasaC = 'tanpa';
    // 0.9: simbol semua berkas (Ctrl+T), perintah proyek di terminal, ukuran huruf (Ctrl+= dan cubit),
    // rapikan saat simpan, cadangan pengaturan, tutup tab lain.
    await nilai("document.querySelector('#bilah [data-alat=keluar]').click()");
    await simpan('tg/jrgm.toml', '[package]\nname = "tg"\nentry = "main.jrg"\n');
    await simpan('tg/main.jrg', 'package main\n\nimport "alat"\n\npub fn main() {\n    wok("tugas", alat::kali_dua(21))\n}\n');
    await simpan('tg/alat.jrg', 'package alat\n\npub fn kali_dua_unik(x) { x * 2 }\npub fn kali_dua(x) { kali_dua_unik(x) }\n');
    await simpan('tg/acak.jrg', 'package main\npub fn main() {\nif true {\nwok("a")\n}\n}\n');
    await nilai('location.reload()');
    await new Promise((r) => setTimeout(r, 800));
    await sampai("document.querySelectorAll('#tab [role=tab]').length > 0 && !!document.querySelector('#laci [data-buka=\"tg/acak.jrg\"]')", 'muat ulang tg');
    await nilai("document.dispatchEvent(new KeyboardEvent('keydown', { key: 't', ctrlKey: true, bubbles: true }))");
    await sampai("document.querySelector('#pl-isi') && document.querySelector('#pl-isi').value === '#' && document.querySelectorAll('#pl-hasil [data-pl]').length > 0", 'simbol semua berkas');
    await nilai("var i = document.querySelector('#pl-isi'); i.value = '#kali_dua_unik'; i.oninput(); document.querySelector('#pl-hasil [data-pl]').click()");
    await sampai("document.querySelector('#j-nama').textContent === 'tg/alat.jrg'", 'simbol dibuka');
    hasil.simbolSemua = await nilai("document.querySelector('#j-nama').textContent + '|' + document.querySelector('#st-pos').textContent");
    await nilai("document.querySelector('#tb-lain').click()");
    await nilai("document.querySelector('#o-tugas').click()");
    await sampai("document.querySelectorAll('[data-tg-saran]').length > 0", 'saran perintah proyek');
    await nilai("document.querySelector('#tg-baris').value = 'jrgc main.jrg --vm'; document.querySelector('#tg-tambah').click()");
    await sampai("!!document.querySelector('[data-tg=\"0\"]')", 'perintah tersimpan');
    await nilai("document.querySelector('[data-tg=\"0\"]').click()");
    await sampai("[...document.querySelectorAll('.t-layar')].some((e) => /tugas 42/.test(e.textContent))", 'perintah proyek di terminal');
    hasil.tugas = await nilai("(function (t) { return Object.keys(t).join() + ':' + t.tg.map(function (d) { return d.c; }).join(); })(JSON.parse(localStorage.getItem('jrgide.atur')).tugas) + '|' + [...document.querySelectorAll('.t-layar')].some((e) => /cd ~\\/'tg' && jrgc main\\.jrg --vm/.test(e.textContent))");
    await nilai("document.querySelector('#bilah [data-alat=keluar]').click()");
    const huruf = "JSON.parse(localStorage.getItem('jrgide.atur')).huruf + '/' + getComputedStyle(document.querySelector('.ed-ta')).fontSize";
    await nilai("document.dispatchEvent(new KeyboardEvent('keydown', { key: '0', ctrlKey: true, bubbles: true }))");
    await nilai("document.dispatchEvent(new KeyboardEvent('keydown', { key: '=', ctrlKey: true, bubbles: true }))");
    const hurufNaik = await nilai(huruf);
    await nilai("document.dispatchEvent(new KeyboardEvent('keydown', { key: '0', ctrlKey: true, bubbles: true }))");
    await kirim('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 }, sid);
    const kotak = JSON.parse(await nilai("JSON.stringify(document.querySelector('#ed').getBoundingClientRect())"));
    const cx = Math.round(kotak.x + kotak.width / 2), cy = Math.round(kotak.y + 100);
    const sentuh = (type, d) => kirim('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x: cx - d, y: cy, id: 1 }, { x: cx + d, y: cy, id: 2 }] }, sid);
    await sentuh('touchStart', 50);
    for (let d = 55; d <= 75; d += 5) { await sentuh('touchMove', d); await new Promise((r) => setTimeout(r, 40)); }
    await sentuh('touchEnd');
    await new Promise((r) => setTimeout(r, 300));
    hasil.huruf = hurufNaik + '|' + await nilai(huruf);
    await nilai("document.dispatchEvent(new KeyboardEvent('keydown', { key: '0', ctrlKey: true, bubbles: true }))");
    await kirim('Emulation.setTouchEmulationEnabled', { enabled: false }, sid);
    await buka('tg/acak.jrg');
    await nilai("document.querySelector('#tb-lain').click()");
    await nilai("document.querySelector('#o-atur').click()");
    await nilai("document.querySelector('[data-k=rapiSimpan][data-v=true]').click()");
    await nilai("document.querySelector('#le-tutup').click()");
    await nilai("document.querySelector('.ed-ta').dispatchEvent(new KeyboardEvent('keydown', { key: 's', ctrlKey: true, bubbles: true, cancelable: true }))");
    await sampai("fetch('/api/baca?nama=tg/acak.jrg').then((r) => r.json()).then((d) => /\\n    if true/.test(d.isi))", 'rapikan saat simpan');
    hasil.rapiSimpan = await nilai("fetch('/api/baca?nama=tg/acak.jrg').then((r) => r.json()).then((d) => d.isi.split('\\n').length + ':' + d.isi.split('\\n')[3])");
    await nilai("document.querySelector('#tb-lain').click()");
    await nilai("document.querySelector('#o-atur').click()");
    await nilai("document.querySelector('[data-k=rapiSimpan][data-v=false]').click()");
    await nilai("document.querySelector('#at-cadang').click()");
    await sampai("fetch('/api/baca?nama=pengaturan-ide.json').then((r) => r.ok)", 'cadangan pengaturan');
    const temaAwal = await nilai("document.documentElement.getAttribute('data-tema')");
    await nilai("document.querySelector('[data-k=tema][data-v=senja]').click()");
    await nilai("document.querySelector('#at-pulih').click()");
    await sampai("document.documentElement.getAttribute('data-tema') === '" + temaAwal + "'", 'pengaturan dipulihkan');
    hasil.cadangan = temaAwal + '|' + await nilai("fetch('/api/baca?nama=pengaturan-ide.json').then((r) => r.json()).then((d) => { var a = JSON.parse(d.isi); return ('tugas' in a) + ',' + ('kursor' in a); })");
    await nilai("document.querySelector('#le-tutup').click()");
    await nilai("document.querySelector('#j-judul').click()");
    await nilai("var i = document.querySelector('#pl-isi'); i.value = '>tutup tab lain'; i.oninput(); document.querySelector('#pl-hasil [data-pl]').click()");
    await sampai("document.querySelectorAll('#tab [role=tab]').length === 1", 'tutup tab lain');
    hasil.tutupLain = await nilai("document.querySelector('#tab [role=tab]').textContent.trim()");
    // Jalankan pilihan (import ikut), F8 ke masalah berikutnya, bandingkan dua berkas.
    await simpan('tg/pilih.jrg', 'package main\n\nimport "alat"\n\npub fn main() {\n    wok("semua")\n    let x = alat::kali_dua(5)\n    wok("pilihan", x + 1)\n}\n');
    await simpan('tg/salah.jrg', 'package main\n\npub fn main() {\n    wok(1 +)\n}\n');
    await nilai('location.reload()');
    await new Promise((r) => setTimeout(r, 800));
    await sampai("!!document.querySelector('#laci [data-buka=\"tg/pilih.jrg\"]')", 'muat ulang pilihan');
    await buka('tg/salah.jrg');
    await sampai("document.querySelector('#bl-masalah-n').textContent !== ''", 'masalah salah.jrg');
    await buka('tg/pilih.jrg');
    await nilai("(() => { const ta = document.querySelector('.ed-ta'), v = ta.value, a = v.indexOf('    let x'); ta.focus(); ta.setSelectionRange(a, v.indexOf('}\\n', a)); })()");
    await nilai(setel + "document.querySelector('.ed-ta').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true, altKey: true, bubbles: true, cancelable: true }))");
    await sampai(selesai, 'jalankan pilihan');
    hasil.pilihan = await nilai("document.querySelector('#status').getAttribute('data-s') + '|' + document.querySelector('#hasil').textContent.trim()");
    await nilai("document.dispatchEvent(new KeyboardEvent('keydown', { key: 'F8', bubbles: true }))");
    await sampai("document.querySelector('#j-nama').textContent === 'tg/salah.jrg' && document.querySelector('#st-pos').textContent !== 'Br 1, Kol 1'", 'F8');
    hasil.f8 = await nilai("document.querySelector('#st-pos').textContent");
    // Audit 1.0.1. Peringatan `jrgm lint` sampai ke panel Masalah (dulu hilang: jrgc baru berbahasa Inggris bawaannya).
    await simpan('lnt/jrgm.toml', '[package]\nname = "lnt"\nentry = "main.jrg"\n');
    await simpan('lnt/main.jrg', 'package main\nimport "std/set"\npub fn main() {\n    wok(1)\n}\n');
    hasil.lint = await nilai(`fetch('/api/periksa', { method: 'POST', body: '{"nama":"lnt/main.jrg"}' }).then((r) => r.json()).then((h) => h.masalah.map((m) => m.jenis + ' ' + m.baris).join(','))`);
    // Berkas terbuka diubah dari luar (terminal, git, agen): tab bersih ikut; tab berketikan bertanya, disk tidak ditimpa.
    const disk = (nama) => nilai('fetch("/api/baca?nama=' + nama + '").then((r) => r.json()).then((d) => d.isi)');
    // Pohon cuma dimuat ulang kalau muatan terakhirnya lebih tua dari 2 detik.
    const segarkan = async () => { await new Promise((r) => setTimeout(r, 2100)); await nilai("document.dispatchEvent(new Event('visibilitychange'))"); };
    await simpan('luar.txt', 'satu');
    await segarkan();
    await buka('luar.txt');
    await simpan('luar.txt', 'dua dari luar');
    await segarkan();
    await sampai("document.querySelector('.ed-ta').value === 'dua dari luar'", 'tab bersih ikut berubah');
    await simpan('luar.txt', 'tiga dari luar');
    await nilai("(() => { const ta = document.querySelector('.ed-ta'); ta.focus(); ta.setSelectionRange(0, 0); document.execCommand('insertText', false, 'X'); })()");
    await sampai("!!document.querySelector('#lembar.is-on #kf-disk')", 'lembar konflik');
    hasil.konflik = await disk('luar.txt');
    await nilai("document.querySelector('#kf-punyaku').click()");
    await sampai("!document.querySelector('#tab .kotor')", 'ketikan disimpan');
    hasil.konflik += '|' + await disk('luar.txt');
    // Pratinjau HTML (iframe sandbox berasal buram): CSS, modul dan fetch tetangganya sampai; proyek lain tidak terbaca.
    await simpan('prt/gaya.css', 'body { color: rgb(1, 2, 3) }');
    await simpan('prt/data.json', '"data"');
    await simpan('prt/modul.js', 'window.modul = "modul"; lapor();');
    await simpan('prt/index.html', '<!doctype html><link rel="stylesheet" href="gaya.css"><body><script>' +
      'var n = 0, a = "", b = ""; function lapor() { if (++n === 3) parent.postMessage([getComputedStyle(document.body).color, window.modul, a, b].join("|"), "*"); }' +
      'fetch("data.json").then((r) => r.json()).then((t) => { a = t; lapor(); }, () => { a = "ditolak"; lapor(); });' +
      'fetch("/berkas/lnt/main.jrg").then((r) => r.text()).then(() => { b = "terbaca"; lapor(); }, () => { b = "ditolak"; lapor(); });' +
      '</scr' + 'ipt><script type="module" src="modul.js"></scr' + 'ipt></body>');
    await nilai("window.addEventListener('message', (e) => { window.__prt = e.data; })");
    await segarkan();
    await buka('prt/index.html');
    await nilai("document.querySelector('#tb-jalan').click()");
    await sampai('!!window.__prt', 'pratinjau melapor');
    hasil.pratinjau = await nilai('window.__prt');
    await nilai("document.querySelector('#tb-lain').click()");
    await sampai("!!document.querySelector('#o-perangkat')", 'menu lainnya');
    await nilai("document.querySelector('#o-perangkat').click()");
    await sampai("!!document.querySelector('#pr-kode')", 'pasangan Termux');
    await nilai("document.querySelector('#pr-kode').click()");
    await sampai("/pasangkan \\d{8}$/.test(document.querySelector('#pr-termux').textContent)", 'kode Termux');
    hasil.termux = await nilai("document.querySelector('#pr-termux').textContent.split(' ').slice(-7).join(' ').replace(/ && /, '|&& ').replace(/\\d{8}$/, '8 angka') + '|' + (document.cookie.indexOf('jrgkunci') < 0 ? 'kunci tak terbaca halaman' : 'BOCOR')");
    await buka('tg/salah.jrg');
    await nilai("document.querySelector('#tb-lain').click()");
    await nilai("document.querySelector('#o-banding').click()");
    await nilai("var i = document.querySelector('#bd-cari'); i.value = 'tg/pilih'; i.oninput(); document.querySelector('#bd-daftar [data-bd]').click()");
    await sampai("!!document.querySelector('#lembar .beda')", 'bandingkan');
    hasil.banding = await nilai("document.querySelector('#lembar .catatan').textContent.replace(/\\s+/g, ' ')");
    await nilai("document.querySelector('#le-tutup').click()");
    // Proyek Android (0.18): rangka Kotlin + XML dari lembar Baru; Bungkus jadi APK mengenalinya sebagai proyek Gradle,
    // tanpa Linux tombolnya mati dan alasannya disebut. Proyek Flutter ditolak dengan alasannya. Terakhir: ia memuat ulang.
    const menuFolder = async (f) => {
      await sampai("!!document.querySelector('[data-aksi-folder=\"" + f + "\"]') || (document.querySelector('[data-sisi=berkas]') && (document.querySelector('[data-sisi=berkas]').click(), false))", 'folder ' + f + ' di laci');
      await nilai("document.querySelector('[data-aksi-folder=\"" + f + "\"]').click()");
      await sampai("!!document.querySelector('#f-bungkus')", 'menu folder ' + f);
      await nilai("document.querySelector('#f-bungkus').click()");
      await sampai("/<b>|galat/.test((document.querySelector('#bk-jenis') || {}).innerHTML || '')", 'bungkus memeriksa ' + f);
    };
    await sampai("!!document.querySelector('#l-baru') || (document.querySelector('[data-sisi=berkas]') && (document.querySelector('[data-sisi=berkas]').click(), false))", 'tombol baru di laci');
    await nilai("document.querySelector('#l-baru').click()");
    await sampai("!!document.querySelector('#lembar [data-proyek=android]')", 'lembar Baru');
    await nilai("document.querySelector('#b-nama').value = 'halodroid'; document.querySelector('#lembar [data-proyek=android]').click()");
    await sampai("document.querySelector('#j-nama').textContent === 'halodroid/app/src/main/java/id/jrg/halodroid/MainActivity.kt'", 'rangka Android terbuka');
    await menuFolder('halodroid');
    hasil.android = await nilai("[document.querySelector('#bk-jenis b').textContent, (document.querySelector('#bk-and-id').textContent + ' ' + document.querySelector('#bk-and-versi').textContent === 'id.jrg.halodroid 1.0'), document.querySelector('#bk-umum').hidden, document.querySelector('#bk-android').hidden, document.querySelector('#bk-mulai').textContent, document.querySelector('#bk-mulai').disabled, /JRG IDE\\+\\+/.test(document.querySelector('#bk-jenis').textContent)].join('|')");
    // Folder yang dikirim ke pelayan: tanpa garis miring di belakang (dulu `halodroid/`, ditolak "folder proyek tidak sah").
    hasil.androidAkar = await nilai("fetch('/api/berkas').then((r) => r.json()).then((b) => IDE.bungkus({ api: (u) => fetch(u).then((r) => r.json()), S: { berkas: b, folder: [], info: { linux: {} }, atur: {} } })" +
      ".kenali({ jenis: 'folder', jalur: 'halodroid' })).then((d) => d.akar + '|' + d.modul.map((m) => m.gradle + ':' + m.id + ':' + m.versi).join(','))");
    await simpan('flut/pubspec.yaml', 'name: flut\n');
    await simpan('flut/android/settings.gradle', 'include ":app"\n');
    await simpan('flut/android/app/build.gradle', 'plugins { id "com.android.application" }\n');
    await simpan('flut/android/app/src/main/AndroidManifest.xml', '<manifest/>\n');
    await nilai('location.reload()');
    await new Promise((r) => setTimeout(r, 800));
    await sampai("document.querySelectorAll('#tab [role=tab]').length > 0", 'muat ulang sesudah flut');
    await menuFolder('flut');
    hasil.flutter = await nilai("/Flutter/.test(document.querySelector('#bk-jenis').textContent) + '|' + document.querySelector('#bk-mulai').disabled");
    // Proyek besar (0.19): folder di atas 60 berkas terlipat saat pertama; `target` tampil tapi isinya baru dimuat
    // saat dibuka, dan cari di semua berkas melewatinya.
    await nilai("document.querySelector('#le-tutup') && document.querySelector('#le-tutup').click()");
    await nilai("Promise.all(Array.from({ length: 61 }, (_, i) => fetch('/api/simpan', { method: 'POST', body: JSON.stringify({ nama: 'besar/b' + i + '.txt', isi: 'isi ' + i }) })))" +
      ".then(() => fetch('/api/simpan', { method: 'POST', body: JSON.stringify({ nama: 'besar/target/debug/x.txt', isi: 'kataditarget' }) })).then(() => 1)");
    await nilai('location.reload()');
    await new Promise((r) => setTimeout(r, 800));
    await sampai("!!document.querySelector('#laci [data-folder=\"besar\"]')", 'besar di laci');
    const pohonBesar = [await nilai("document.querySelector('#laci [data-folder=\"besar\"]').getAttribute('aria-expanded')")];
    await nilai("document.querySelector('#laci [data-folder=\"besar\"]').click()");
    await sampai("!!document.querySelector('#laci [data-folder=\"besar/target\"]')", 'besar dibuka');
    pohonBesar.push(await nilai("[document.querySelectorAll('#laci [data-buka^=\"besar/b\"]').length, !!document.querySelector('#laci [data-folder=\"besar/target\"] .ket-berat'), !!document.querySelector('#laci [data-buka=\"besar/target/debug/x.txt\"]')].join(',')"));
    await nilai("document.querySelector('#laci [data-folder=\"besar/target\"]').click()");
    await sampai("!!document.querySelector('#laci [data-folder=\"besar/target/debug\"]')", 'target dimuat');
    await nilai("document.querySelector('#laci [data-folder=\"besar/target/debug\"]').click()");
    await sampai("!!document.querySelector('#laci [data-buka=\"besar/target/debug/x.txt\"]')", 'isi target');
    pohonBesar.push(await nilai("fetch('/api/cari?kata=kataditarget').then((r) => r.json()).then((d) => d.length)"));
    hasil.pohonBesar = pohonBesar.join('|');
    // Tab di dalam folder berat pulih sesudah muat ulang, dan barisnya ada di pohon (1.0).
    await nilai("document.querySelector('#laci [data-buka=\"besar/target/debug/x.txt\"]').click()");
    await sampai("document.querySelector('#j-nama').textContent === 'besar/target/debug/x.txt'", 'x.txt terbuka');
    await nilai('location.reload()');
    await new Promise((r) => setTimeout(r, 800));
    await sampai("document.querySelector('#j-nama').textContent === 'besar/target/debug/x.txt' && !!document.querySelector('#laci [data-buka=\"besar/target/debug/x.txt\"]')", 'tab folder berat pulih');
    hasil.tabBerat = await nilai("document.querySelector('#j-nama').textContent + '|' + !!document.querySelector('#laci [data-buka=\"besar/target/debug/x.txt\"][aria-current], #laci .baris[aria-current] [data-buka=\"besar/target/debug/x.txt\"]')");
    // Git (0.19): sisi Git di laci. Folder tanpa repo menawarkan "Mulai git"; commit pertama menanyakan penulisnya,
    // lalu pohon kerja bersih dan riwayatnya berisi satu commit. Dilewati kalau git tidak ada di mesin uji.
    if (await nilai("fetch('/api/info').then((r) => r.json()).then((d) => !!(d.git && d.git.ada))")) {
      const gitku = [];
      await simpan('gitku/a.txt', 'halo\n');
      await nilai('location.reload()');
      await new Promise((r) => setTimeout(r, 800));
      await sampai("!!document.querySelector('#laci [data-buka=\"gitku/a.txt\"]')", 'gitku di laci');
      await nilai("document.querySelector('#laci [data-buka=\"gitku/a.txt\"]').click()");
      await sampai("document.querySelector('#j-nama').textContent === 'gitku/a.txt'", 'gitku/a.txt terbuka');
      await nilai("document.querySelector('#tb-menu').click(); document.querySelector('[data-sisi=git]').click()");
      await sampai("!!document.querySelector('#g-init')", 'tombol mulai git');
      gitku.push(await nilai("document.querySelector('#g-init').textContent"));
      await nilai("document.querySelector('#g-init').click()");
      await sampai("!!document.querySelector('#g-commit')", 'status repo baru');
      gitku.push(await nilai("[document.querySelector('#g-cabang').textContent.length > 2, document.querySelectorAll('[data-g-tahap]').length, document.querySelector('[data-g-beda] .g-st').textContent].join(',')"));
      await nilai("document.querySelector('#g-pesan').value = 'awal'; document.querySelector('#g-commit').click()");
      await sampai("!!document.querySelector('#gi-simpan')", 'tanya penulis');
      await nilai("document.querySelector('#gi-nama').value = 'Uji'; document.querySelector('#gi-surel').value = 'uji@contoh.id'; document.querySelector('#gi-simpan').click()");
      await sampai("/bersih/.test((document.querySelector('#git-isi') || {}).textContent || '')", 'pohon kerja bersih');
      await nilai("document.querySelector('#g-riwayat').click()");
      await sampai("!!document.querySelector('#lembar [data-g-c]')", 'riwayat');
      gitku.push(await nilai("document.querySelectorAll('#lembar [data-g-c]').length + ':' + document.querySelector('#lembar [data-g-c] b').textContent"));
      await nilai("document.querySelector('#le-tutup').click()");
      hasil.git = gitku.join('|');
      // Remote, dorong, dan klon (1.0): remote lokal `.remote.git` disiapkan uji.sh.
      const data = await nilai("fetch('/api/info').then((r) => r.json()).then((d) => d.data)");
      const ada = await nilai("fetch('/api/git?dir=.remote.git').then((r) => r.ok, () => false)");
      if (ada) {
        const proses = async (badan) => nilai("fetch('/api/git/mulai', { method: 'POST', body: " + JSON.stringify(JSON.stringify(badan)) + " }).then((r) => r.json()).then(async (h) => { for (let i = 0; i < 120; i++) { const b = await fetch('/api/baca', { method: 'POST', body: JSON.stringify({ id: h.id }) }).then((r) => r.json()); if (b.selesai) return b.sukses; await new Promise((r) => setTimeout(r, 250)); } return 'lama'; })");
        await nilai("fetch('/api/git/aksi', { method: 'POST', body: JSON.stringify({ aksi: 'remote', repo: 'gitku', nama: 'origin', url: " + JSON.stringify(data + '/.remote.git') + " }) }).then((r) => r.json())");
        const dorong = await proses({ aksi: 'dorong', repo: 'gitku', hulu: '' });
        await proses({ aksi: 'klon', url: 'file://' + data + '/.remote.git', nama: 'gitklon' });
        const isi = await nilai("fetch('/api/baca?nama=gitklon/a.txt').then((r) => r.json()).then((d) => d.isi.trim(), () => 'tidak ada')");
        await nilai("document.querySelector('#g-segar') && document.querySelector('#g-segar').click()");
        await sampai("/\\.remote$/.test((document.querySelector('.g-remote') || {}).textContent || '')", 'baris remote');
        hasil.gitRemote = [dorong, isi, await nilai("document.querySelector('.g-remote').textContent.replace(/^.*\\//, '')"), await nilai("/↑|sinkron/.test(document.querySelector('.g-selisih').textContent)")].join('|');
      } else hasil.gitRemote = 'tanpa remote';
    } else hasil.git = 'tanpa git';
    // cargo check (0.19): tombol di panel Masalah untuk berkas di proyek Rust; galat dan peringatan jadi temuan berlokasi.
    // Dilewati kalau cargo tidak ada (pelayan menolak dengan alasannya).
    await simpan('karat/Cargo.toml', '[package]\nname = "karat"\nversion = "0.1.0"\nedition = "2021"\n');
    await simpan('karat/src/main.rs', 'use std::fmt;\nfn main() {\n    println!("{}", y);\n}\n');
    const adaCargo = await nilai("fetch('/api/cargo/periksa', { method: 'POST', body: JSON.stringify({ dir: 'karat' }) }).then((r) => r.json()).then((d) => d.id >= 0 ? fetch('/api/hentikan', { method: 'POST', body: JSON.stringify({ id: d.id }) }).then(() => true) : false)");
    if (adaCargo) {
      await nilai('location.reload()');
      await new Promise((r) => setTimeout(r, 800));
      await sampai("!!document.querySelector('#laci [data-buka=\"karat/src/main.rs\"]') || (document.querySelector('[data-sisi=berkas]') && (document.querySelector('[data-sisi=berkas]').click(), false))", 'karat di laci');
      await nilai("document.querySelector('#laci [data-buka=\"karat/src/main.rs\"]').click()");
      await sampai("document.querySelector('#j-nama').textContent === 'karat/src/main.rs'", 'main.rs terbuka');
      await nilai("document.querySelector('[data-alat=masalah]').click()");
      await sampai("!!document.querySelector('#m-cargo')", 'tombol periksa cargo');
      await nilai("document.querySelector('#m-cargo').click()");
      await sampai("/cargo check selesai/.test(document.querySelector('#m-isi').textContent)", 'cargo check selesai');
      hasil.cargo = await nilai("Array.prototype.map.call(document.querySelectorAll('#m-isi [data-m] b'), (b) => b.textContent).join(',') + '|' + document.querySelector('.m-ket').textContent");
    } else hasil.cargo = 'tanpa cargo';
    // Cari dan ganti di semua berkas (0.19): kata utuh, berkas yang tidak dicentang tidak diganti, tab terbuka ikut.
    await simpan('cg/a.jrg', 'fn zhit(a) { a }\nfn zhitan() { zhit(3) }\n');
    await simpan('cg/b.jrg', 'wok(zhit(5))\n');
    await simpan('cg/c.jrg', 'zhit lagi\n');
    await nilai("document.querySelector('#le-tutup') && document.querySelector('#le-tutup').click()");
    await nilai("document.querySelector('#bl-cari').click()");
    await sampai("!!document.querySelector('#s-kata')", 'lembar cari semua');
    await nilai("(() => { document.querySelector('#s-kata').value = 'zhit'; document.querySelector('#s-ganti').value = 'zkali'; document.querySelector('#s-ganti').oninput(); document.querySelector('#s-utuh').checked = true; document.querySelector('#s-utuh').onchange(); })()");
    await sampai("!!document.querySelector('#s-ganti-semua')", 'hasil cari semua');
    const cgRingkas = await nilai("document.querySelector('.s-ringkas span').textContent");
    await nilai("(() => { const c = Array.prototype.find.call(document.querySelectorAll('[data-s-pakai]'), (x) => x.closest('.s-berkas').textContent.indexOf('cg/c.jrg') >= 0); c.checked = false; c.onchange(); })()");
    await nilai("document.querySelector('#s-ganti-semua').click(); document.querySelector('#s-ganti-semua').click()");
    await sampai("!document.querySelector('#lembar').classList.contains('is-on')", 'ganti selesai');
    await new Promise((r) => setTimeout(r, 500));
    hasil.gantiSemua = cgRingkas + '|' + await nilai("Promise.all(['cg/a.jrg', 'cg/b.jrg', 'cg/c.jrg'].map((n) => fetch('/api/baca?nama=' + n).then((r) => r.json()).then((d) => d.isi.trim().replace(/\\n/g, '/')))).then((x) => x.join('|'))");
    // Pembuat ikon (0.19): enam tab, pratinjau menempel di atas; urung dan ulang memulihkan setelannya.
    await nilai("document.querySelector('#tb-lain').click()");
    await sampai("!!document.querySelector('#o-logo')", 'menu lainnya');
    await nilai("document.querySelector('#o-logo').click()");
    await sampai("!!document.querySelector('[data-lg-tab=bingkai]')", 'tab ikon');
    await nilai("document.querySelector('[data-lg-tab=bingkai]').click(); document.querySelector('[data-lgk=bingkai][data-v=tanpa]').click(); document.querySelector('[data-lgk=bingkai][data-v=neon]').click()");
    const ikonTab = [await nilai("document.querySelectorAll('[data-lg-tab]').length + ',' + document.querySelectorAll('[data-lg-bagian]:not([hidden])').length + ',' + document.querySelector('[data-lg-bagian]:not([hidden])').getAttribute('data-lg-bagian')")];
    await nilai("document.querySelector('#lg-urung').click()");
    ikonTab.push(await nilai("document.querySelector('[data-lgk=bingkai][aria-pressed=true]').getAttribute('data-v') + ',' + document.querySelector('#lg-ulang').disabled"));
    await nilai("document.querySelector('#lg-ulang').click()");
    ikonTab.push(await nilai("document.querySelector('[data-lgk=bingkai][aria-pressed=true]').getAttribute('data-v')"));
    await nilai("document.querySelector('#le-tutup').click()");
    hasil.ikonTab = ikonTab.join('|');
    // Simbol sh tanpa `function` (1.0): dulu `undefined.replace` menjatuhkan tab Simbol dan palet `#`.
    hasil.simbolSh = await nilai("IDE.saran.simbol('halo() {\\n}\\nfunction dua {\\n}\\n', 'sh').map((x) => x.nama).join(',')");
    // Python bercabang (1.0): proyek dikenali dari requirements.txt; berkas di dalam paket jalan lewat -m (impor relatif);
    // tata letak src/ dengan paket/__main__.py; menu folder menawarkan Siapkan Python. Dilewati tanpa python3.
    if (await nilai("fetch('/api/info').then((r) => r.json()).then((d) => d.bahasa.some((b) => b.id === 'python' && b.program))")) {
      await simpan('pyx/requirements.txt', '');
      await simpan('pyx/main.py', 'from alat.olah.hitung import jumlah\nimport sys\nprint("utama", jumlah([1, 2, 3]), sys.argv[1:])\n');
      await simpan('pyx/alat/__init__.py', '');
      await simpan('pyx/alat/versi.py', 'V = "1.2"\n');
      await simpan('pyx/alat/olah/__init__.py', '');
      await simpan('pyx/alat/olah/hitung.py', 'from ..versi import V\ndef jumlah(x):\n    return sum(x)\nif __name__ == "__main__":\n    print("modul", V, jumlah([4, 5]))\n');
      await simpan('pys/pyproject.toml', '[project]\nname = "p"\n');
      await simpan('pys/src/paket/__init__.py', '');
      await simpan('pys/src/paket/__main__.py', 'from paket.inti import f\nprint("src", f())\n');
      await simpan('pys/src/paket/inti.py', 'def f():\n    return 42\n');
      const jalankan = (badan) => nilai("fetch('/api/mulai', { method: 'POST', body: " + JSON.stringify(JSON.stringify(badan)) + " }).then((r) => r.json()).then(async (h) => { let t = ''; for (let i = 0; i < 80; i++) { const b = await fetch('/api/baca', { method: 'POST', body: JSON.stringify({ id: h.id }) }).then((r) => r.json()); t += b.keluaran + b.galat; if (b.selesai) return t.trim(); await new Promise((r) => setTimeout(r, 250)); } return 'lama'; })");
      const py = [await nilai("Promise.all(['pyx/alat/olah/hitung.py', 'pys/src/paket/inti.py'].map((n) => fetch('/api/proyek?nama=' + n).then((r) => r.json()).then((p) => p.utama))).then((x) => x.join(','))")];
      py.push(await jalankan({ nama: 'pyx/main.py', akar: 'pyx', argumen: ['a'] }));
      py.push(await jalankan({ nama: 'pyx/alat/olah/hitung.py', akar: 'pyx' }));
      py.push(await jalankan({ nama: 'pys/src/paket/__main__.py', akar: 'pys' }));
      await nilai('location.reload()');
      await new Promise((r) => setTimeout(r, 800));
      await sampai("!!document.querySelector('[data-aksi-folder=\"pyx\"]') || (document.querySelector('[data-sisi=berkas]') && (document.querySelector('[data-sisi=berkas]').click(), false))", 'pyx di laci');
      await nilai("document.querySelector('[data-aksi-folder=\"pyx\"]').click()");
      await sampai("/main\\.py/.test((document.querySelector('#f-utama') || {}).textContent || '')", 'utama pyx');
      py.push(await nilai("!!document.querySelector('#f-venv') + ':' + document.querySelector('#f-utama').textContent"));
      await nilai("document.querySelector('#le-tutup').click()");
      hasil.python = py.join('|');
    } else hasil.python = 'tanpa python';
    // Asisten AI (1.0): berkas yang berubah sesudah penanda dilacak (hasil bangun dan folder titik dilewati); alamat penyedia
    // yang bukan http(s) ditolak; kunci tersimpan tidak pernah dijawab balik ke halaman.
    const aiUji = [];
    await nilai("fetch('/api/ai/tanda', { method: 'POST', body: '{}' }).then(() => 1)");
    await new Promise((r) => setTimeout(r, 1200));
    await simpan('aiuji/ubah.txt', 'diubah agen\n');
    await simpan('aiuji/target/x.o', 'hasil bangun\n');
    aiUji.push(await nilai("fetch('/api/ai/berubah').then((r) => r.json()).then((d) => d.filter((n) => n.indexOf('aiuji/') === 0).join(','))"));
    aiUji.push(await nilai("fetch('/api/ai/penyedia', { method: 'POST', body: JSON.stringify({ url: 'ftp://x', kunci: '' }) }).then((r) => r.json()).then((d) => d.galat || 'diterima')"));
    await nilai("fetch('/api/ai/penyedia', { method: 'POST', body: JSON.stringify({ url: 'http://127.0.0.1:20128', kunci: 'rahasia-uji-77' }) }).then(() => 1)");
    aiUji.push(await nilai("fetch('/api/ai').then((r) => r.text()).then((t) => { const d = JSON.parse(t); return d.penyedia.url + ',' + d.penyedia.ada_kunci + ',' + (t.indexOf('rahasia-uji-77') < 0) + ',' + d.agen.length; })"));
    await nilai("fetch('/api/ai/penyedia', { method: 'POST', body: JSON.stringify({ url: '', kunci: '' }) }).then(() => 1)");
    hasil.ai = aiUji.join('|');
    // Asisten bawaan lawan penyedia tiruan (ai_tiruan.js): baca, tandai, usul ubah, Terapkan, ringkas.
    if (process.env.JRG_UJI_AI) {
      await simpan('aiapp/hitung.py', 'def tambah(a, b):\n    return a - b\n');
      await nilai("localStorage.setItem('jrgide.aiBawaan', JSON.stringify({ url: " + JSON.stringify(process.env.JRG_UJI_AI) + ", model: 'tiruan', kunci: 'x', agen: true })); location.reload()");
      await new Promise((r) => setTimeout(r, 800));
      await sampai("!!document.querySelector('#laci [data-buka=\"aiapp/hitung.py\"]') || (document.querySelector('[data-sisi=berkas]') && (document.querySelector('[data-sisi=berkas]').click(), false))", 'aiapp di laci');
      await nilai("document.querySelector('#laci [data-buka=\"aiapp/hitung.py\"]').click()");
      await sampai("document.querySelector('#j-nama').textContent === 'aiapp/hitung.py'", 'hitung.py terbuka');
      await nilai("document.querySelector('[data-alat=ai]').click(); document.querySelector('[data-ai-cepat=cari]').click()");
      await sampai("!!document.querySelector('[data-ai-v=ya]')", 'usul AI');
      const aiAgen = [await nilai("(() => { const m = document.querySelector('[data-alat=masalah]'); m.click(); const t = Array.prototype.filter.call(document.querySelectorAll('#m-isi [data-m]'), (b) => /AI:/.test(b.textContent)).map((b) => b.querySelector('.panjang').textContent); document.querySelector('[data-alat=ai]').click(); return t.length + ':' + t[0]; })()")];
      await nilai("document.querySelector('[data-ai-v=ya]').click()");
      await sampai("/Selesai:/.test(document.querySelector('#ai-pesan').textContent)", 'ringkasan AI');
      aiAgen.push(await nilai("fetch('/api/baca?nama=aiapp/hitung.py').then((r) => r.json()).then((d) => d.isi.trim().replace(/\\n/g, '/'))"));
      aiAgen.push(await nilai("document.querySelector('[data-alat=masalah]').click(), Array.prototype.filter.call(document.querySelectorAll('#m-isi [data-m]'), (b) => /AI:/.test(b.textContent)).length"));
      aiAgen.push(await nilai("document.querySelector('#ai-pesan').lastElementChild.textContent"));
      hasil.aiAgen = aiAgen.join('|');
    }
    // Setelan Bungkus APK dulu menimpa "Baris panjang" (`bungkus`): sesudah lembarnya dibuka, barisnya ikut terbungkus.
    const wrapKode = "getComputedStyle(document.querySelector('#ed textarea')).whiteSpace";
    const bkA = [await nilai("(() => { var a = JSON.parse(localStorage.getItem('jrgide.atur') || '{}'); a.bungkus = { 'folder:lama': { label: 'Lama' } }; delete a.apk; localStorage.setItem('jrgide.atur', JSON.stringify(a)); Storage.prototype.setItem = function () {}; location.reload(); return 'lama'; })()")];
    await new Promise((r) => setTimeout(r, 800));
    await sampai("document.querySelectorAll('#tab [role=tab]').length > 0", 'muat ulang (setelan lama)');
    bkA.push(await nilai(wrapKode));
    await simpan('kopi/index.html', '<h1>kopi</h1>');
    await nilai("document.querySelector('#tb-lain').click(); document.querySelector('#o-bungkus').click()");
    await sampai("!!document.querySelector('#bk-sumber')", 'lembar bungkus');
    await nilai("(() => { var s = document.querySelector('#bk-sumber'); s.value = Array.prototype.filter.call(s.options, (o) => o.value === 'folder:proyekku')[0].value; s.onchange(); })()");
    await sampai("document.querySelector('#bk-label').value === 'Proyekku'", 'nama ikut sumbernya');
    bkA.push(await nilai("document.querySelector('#bk-paket').value"));
    await nilai("document.querySelector('#le-tutup').click()");
    // Menu Lainnya bertab: satu bagian terlihat, pilihannya diingat; kata milik bahasa tidak ditawari ganti nama.
    await nilai("document.querySelector('#tb-lain').click(); document.querySelector('[data-ke-bag=apl]').click(); document.querySelector('#le-tutup').click(); document.querySelector('#tb-lain').click()");
    hasil.menuLain = await nilai("Array.prototype.filter.call(document.querySelectorAll('[data-bag]'), (b) => !b.hidden).map((b) => b.getAttribute('data-bag')).join() + '|' + !!document.querySelector('#o-hapus') + '|' + IDE.hl.milikBahasa('jrg', 'pub') + ',' + IDE.hl.milikBahasa('jrg', 'total') + ',' + IDE.hl.milikBahasa('jrg', 'constructor')");
    bkA.push(await nilai("var a = JSON.parse(localStorage.getItem('jrgide.atur')); a.bungkus + ',' + a.apk['folder:lama'].label"));
    hasil.bungkusAtur = bkA.slice(1).join('|');
    await nilai("document.querySelector('#le-tutup').click()");
    hasil.galat = galat;
    ws.close();
    akhiri(galat.length ? 1 : 0, JSON.stringify(hasil));
  };
});
