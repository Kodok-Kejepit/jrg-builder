/* JRG IDE — js/bungkus.js
   "Bungkus jadi APK": folder proyek, satu berkas, atau tautan web jadi aplikasi Android, cukup lewat
   tombol. Mesinnya js/apk.js; aplikasi non-web dijalankan web/bungkus/pelayan.jrg di dalam APK-nya. */
(function (IDE) {
  'use strict';
  var U = IDE.util, esc = U.esc, $ = U.$;
  var KONSOL = { jrg: 'JRG', lua: 'Lua', js: 'JavaScript', mjs: 'JavaScript', sql: 'SQL (SQLite)' };
  var PUSTAKA = { lua: ['liblua_exe.so'], js: ['libqjs_exe.so'], sql: ['libsqlite3_exe.so'] };
  var IZIN = [['kamera', 'Kamera'], ['mikrofon', 'Mikrofon'], ['lokasi', 'Lokasi'], ['getar', 'Getar'], ['penyimpanan', 'Penyimpanan'], ['notifikasi', 'Notifikasi']];
  var ANDROID = { 28: '9', 29: '10', 30: '11', 31: '12', 32: '12L', 33: '13', 34: '14', 35: '15', 36: '16' };
  /* Akibat tiap target SDK, ditampilkan di bawah pilihannya. */
  function ketTarget(t, izin) {
    var k = t === 34 ? 'Bawaan: jalan di Android 8 ke atas, halaman tidak tertutup bilah sistem.' :
      t >= 35 ? 'Di Android 15 ke atas halaman ditarik sampai ke balik bilah status dan navigasi (edge-to-edge): bagian paling atas dan bawahnya bisa tertutup.' :
      t <= 28 ? 'Seperti JRG IDE++: Android memperlakukannya sebagai aplikasi lama (izin penyimpanan penuh masih bisa).' :
      'Android memperlakukannya sebagai aplikasi untuk Android ' + ANDROID[t] + '.';
    if (t < 35) k += ' Play Store meminta target terbaru (sejak Agustus 2025: 35 ke atas); untuk dibagikan langsung, target apa pun bisa.';
    if (izin.indexOf('penyimpanan') >= 0 && t >= 30) k += ' Izin Penyimpanan di target 30 ke atas cuma memberi akses media, bukan seluruh memori.';
    return k;
  }
  var LEWATI = /(^|\/)(\.[^/]*|target|node_modules|__pycache__)(\/|$)|\.(apk|aab|idsig)$/i;

  function ekst(n) { var m = /\.([a-z0-9]+)$/i.exec(n || ''); return m ? m[1].toLowerCase() : ''; }
  function jalurUrl(n) { return n.split('/').map(encodeURIComponent).join('/'); }
  function ukuran(n) { return n >= 1048576 ? (n / 1048576).toFixed(1) + ' MB' : Math.max(1, Math.round(n / 1024)) + ' KB'; }

  IDE.bungkus = function (K) {
    var api = K.api, S = K.S, cetakan = null;

    /* ---------- apa yang dibungkus ---------- */
    function ada(n) { return S.berkas.some(function (f) { return f.nama === n; }); }
    /* Folder yang dibungkus. Berkas JRG di `src/` sebuah proyek ber-jrgm.toml membawa seluruh proyeknya. */
    function dirSumber(sumber) {
      if (sumber.jenis === 'folder') return sumber.jalur;
      var d = sumber.jalur.indexOf('/') > 0 ? sumber.jalur.slice(0, sumber.jalur.lastIndexOf('/')) : '';
      if (/\.jrg$/.test(sumber.jalur) && /(^|\/)src$/.test(d)) {
        var atas = d.slice(0, Math.max(0, d.length - 4)).replace(/\/$/, '');
        if (ada((atas ? atas + '/' : '') + 'jrgm.toml')) return atas;
      }
      return d;
    }
    function isiSumber(sumber) {
      if (sumber.jenis === 'tautan') return [];
      var dir = dirSumber(sumber);
      /* Satu berkas di akar: berkas itu saja, bukan seluruh isi folder berkas. */
      if (sumber.jenis === 'berkas' && !dir) return S.berkas.filter(function (f) { return f.nama === sumber.jalur; }).map(function (f) { return { nama: f.nama, rel: f.nama, ukuran: f.ukuran }; });
      return S.berkas.filter(function (f) { return !dir || f.nama.indexOf(dir + '/') === 0; })
        .map(function (f) { return { nama: f.nama, rel: dir ? f.nama.slice(dir.length + 1) : f.nama, ukuran: f.ukuran }; })
        .filter(function (f) { return !LEWATI.test(f.rel) && !(!dir && /^apk\//.test(f.rel)); });
    }
    function cariUtama(sumber, isi) {
      if (sumber.jenis === 'berkas') { var d0 = dirSumber(sumber); return Promise.resolve(d0 ? sumber.jalur.slice(d0.length + 1) : sumber.jalur); }
      var ada = function (n) { return isi.some(function (f) { return f.rel === n; }); };
      var calon = ['index.html', 'src/main.jrg', 'main.jrg', 'main.lua', 'main.js', 'main.sql'].filter(ada)[0];
      var dir = sumber.jalur;
      return (dir ? api('/api/proyek?nama=' + encodeURIComponent(dir + '/x')) : Promise.resolve({})).then(function (p) {
        var u = p && p.utama ? (dir && p.utama.indexOf(dir + '/') === 0 ? p.utama.slice(dir.length + 1) : p.utama) : '';
        if (u && ada(u) && !ada('index.html')) return u;
        if (calon) return calon;
        var bisa = isi.filter(function (f) { return /^(jrg|html?|lua|js|sql)$/.test(ekst(f.rel)); });
        return bisa.length === 1 ? bisa[0].rel : u;
      }, function () { return calon || ''; });
    }
    /* Proyek Android Studio (Gradle; Kotlin/Java + XML): akar Gradle-nya (folder settings.gradle paling dangkal) dan
       modul aplikasinya (build.gradle ber-com.android.application), dengan id dan versi yang ditulis di sana. */
    function kenaliAndroid(sumber, isi) {
      var dir = dirSumber(sumber), bersih = isi.filter(function (f) { return !/(^|\/)build\//.test(f.rel); });
      var akarG = bersih.filter(function (f) { return /(^|\/)settings\.gradle(\.kts)?$/.test(f.rel); })
        .map(function (f) { return f.rel.replace(/settings\.gradle(\.kts)?$/, ''); }).sort(function (a, b) { return a.length - b.length; })[0];
      var manifes = bersih.filter(function (f) { return /(^|\/)src\/main\/AndroidManifest\.xml$/.test(f.rel); });
      if (akarG === undefined || !manifes.length) return null;
      if (bersih.some(function (f) { return f.rel === 'pubspec.yaml'; })) return Promise.resolve({ galat: 'Ini proyek Flutter: membangunnya butuh SDK Flutter, yang belum ada di JRG IDE. Proyek Android biasa (Kotlin/Java + XML) bisa.' });
      var calon = manifes.map(function (f) { return f.rel.replace(/src\/main\/AndroidManifest\.xml$/, ''); }).filter(function (m) { return m.indexOf(akarG) === 0; });
      return Promise.all(calon.map(function (m) {
        var bf = ['build.gradle.kts', 'build.gradle'].map(function (n) { return m + n; }).filter(function (n) { return isi.some(function (f) { return f.rel === n; }); })[0];
        if (!bf) return null;
        return fetch('/berkas/' + jalurUrl((dir ? dir + '/' : '') + bf)).then(function (r) { return r.text(); }).then(function (s) {
          if (!/com\.android\.application|plugins\.android\.application|android\.application\b/.test(s)) return null;
          var ambil = function (k) { var x = new RegExp(k + '\\s*[=(]?\\s*["\']([^"\']+)["\']').exec(s); return x ? x[1] : ''; };
          var rel = m.slice(akarG.length).replace(/\/$/, '');
          return { dir: m, gradle: rel.replace(/\//g, ':'), nama: rel || (sumber.jalur.split('/').pop() || 'app'), id: ambil('applicationId') || ambil('namespace'), versi: ambil('versionName') };
        }, function () { return null; });
      })).then(function (ms) {
        ms = ms.filter(Boolean);
        if (!ms.length) return { galat: 'Proyek Gradle ini tidak punya modul aplikasi (plugin com.android.application), cuma pustaka.' };
        var kt = isi.some(function (f) { return /\.kt$/.test(f.rel); }), jv = isi.some(function (f) { return /\.java$/.test(f.rel); });
        return { jenis: 'android', isi: [], utama: akarG ? akarG.replace(/\/$/, '') : '', akar: [dir, akarG.replace(/\/$/, '')].filter(Boolean).join('/'), modul: ms,
          bahasa: kt && jv ? 'Kotlin + Java' : kt ? 'Kotlin' : 'Java', wrapper: isi.some(function (f) { return f.rel === akarG + 'gradle/wrapper/gradle-wrapper.jar'; }),
          catatan: S.info.linux && S.info.linux.bisa ? '' : 'Proyek Android dibangun Gradle di Linux, yang cuma ada di JRG IDE++. Di JRG IDE ini belum bisa.' };
      });
    }
    /* Jawaban: { jenis: web|situs|konsol|tautan|android, bahasa, utama, isi, port, catatan } atau { galat }. */
    function kenali(sumber) {
      if (sumber.jenis === 'tautan') return Promise.resolve({ jenis: 'tautan', isi: [] });
      var isi = isiSumber(sumber);
      if (!isi.length) return Promise.resolve({ galat: 'Tidak ada berkas yang bisa dibungkus di sini.' });
      var andro = sumber.jenis === 'folder' ? kenaliAndroid(sumber, isi) : null;
      if (andro) return andro;
      return cariUtama(sumber, isi).then(function (utama) {
        var e = ekst(utama), d = { isi: isi, utama: utama };
        if (!utama) return { galat: 'Berkas utamanya tidak ketemu. Beri nama index.html, main.jrg, main.lua, main.js atau main.sql, atau bungkus satu berkas lewat menu berkasnya. Proyek Android Studio (Kotlin/Java + XML) dikenali dari settings.gradle dan AndroidManifest.xml-nya.' };
        if (e === 'html' || e === 'htm') { d.jenis = 'situs'; return d; }
        if (e === 'py') return { galat: 'Python belum bisa dibungkus: penjalannya belum ikut di APK. Yang bisa: JRG, HTML, Lua, JavaScript, SQL, dan tautan web.' };
        if (!KONSOL[e]) return { galat: 'Berkas ' + utama + ' belum bisa dibungkus. Yang bisa: JRG, HTML, Lua, JavaScript, SQL, dan tautan web.' };
        d.bahasa = e === 'mjs' ? 'js' : e;
        if (e !== 'jrg') { d.jenis = 'konsol'; return d; }
        var asli = (dirSumber(sumber) ? dirSumber(sumber) + '/' : '') + utama;
        return fetch('/berkas/' + jalurUrl(asli)).then(function (r) { return r.text(); }).then(function (t) {
          if (!/dok::serve\s*\(/.test(t)) { d.jenis = 'konsol'; return d; }
          d.jenis = 'web';
          var m = /dok::serve\s*\([^,()]*,\s*(\d{2,5})\s*[,)]/.exec(t);
          if (m) {
            d.port = +m[1];
            if (d.port === 8080 || d.port === 8081) d.catatan = 'Programnya memakai port ' + d.port + ', sama dengan JRG IDE: aplikasinya tidak bisa jalan bersamaan dengan IDE. Lebih aman: dok::serve(r, str::to_int(env::get("PORT").unwrap_or("8080"))).';
          }
          return d;
        });
      });
    }
    function labelJenis(d) {
      if (d.jenis === 'android') return 'Proyek Android (' + d.bahasa + ', Gradle)';
      return d.jenis === 'web' ? 'Aplikasi web JRG' : d.jenis === 'situs' ? 'Situs HTML' : d.jenis === 'tautan' ? 'Tautan web' : 'Program konsol ' + KONSOL[d.bahasa];
    }

    /* ---------- ikon ---------- */
    function muatGambar(src) {
      return new Promise(function (ok, gagal) {
        var g = new Image();
        g.onload = function () { ok(g); };
        g.onerror = function () { gagal(new Error('gambar tidak bisa dibuka')); };
        g.src = src;
      });
    }
    function kanvas(n) { var c = document.createElement('canvas'); c.width = c.height = n; return c; }
    function lukis(c, g, x, y, w, h, penuh) {
      var s = penuh ? Math.max(w / g.width, h / g.height) : Math.min(w / g.width, h / g.height);
      var gw = g.width * s, gh = g.height * s;
      c.getContext('2d').drawImage(g, x + (w - gw) / 2, y + (h - gh) / 2, gw, gh);
    }
    /* `pas`: gambar utuh di zona aman ikon adaptif (264 dari 432) di atas latar buram; `penuh`: memenuhi ikon. */
    function lapisan(g, penuh) {
      var depan = kanvas(432), latar = kanvas(432), cl = latar.getContext('2d');
      if (penuh) { lukis(depan, g, 0, 0, 432, 432, true); lukis(latar, g, 0, 0, 432, 432, true); }
      else {
        lukis(depan, g, 84, 84, 264, 264, false);
        cl.fillStyle = '#000'; cl.fillRect(0, 0, 432, 432);
        cl.filter = 'blur(18px) brightness(0.55)';
        lukis(latar, g, -40, -40, 512, 512, true);
        cl.filter = 'none';
      }
      var ikon = kanvas(512), ci = ikon.getContext('2d'), r = 512 * 0.22;
      ci.beginPath(); ci.moveTo(r, 0); ci.arcTo(512, 0, 512, 512, r); ci.arcTo(512, 512, 0, 512, r); ci.arcTo(0, 512, 0, 0, r); ci.arcTo(0, 0, 512, 0, r); ci.closePath(); ci.clip();
      ci.drawImage(latar, 0, 0, 512, 512); ci.drawImage(depan, 0, 0, 512, 512);
      return { ikon: ikon, depan: depan, latar: latar };
    }
    function png(c) {
      return new Promise(function (ok) { c.toBlob(ok, 'image/png'); }).then(function (b) { return b.arrayBuffer(); }).then(function (a) { return new Uint8Array(a); });
    }
    function pratinjau(c, l) {
      var x = c.getContext('2d'), n = c.width;
      x.clearRect(0, 0, n, n); x.save(); x.beginPath(); x.arc(n / 2, n / 2, n / 2, 0, Math.PI * 2); x.clip();
      x.drawImage(l.latar, -n * 0.25, -n * 0.25, n * 1.5, n * 1.5); x.drawImage(l.depan, -n * 0.25, -n * 0.25, n * 1.5, n * 1.5); x.restore();
    }

    /* ---------- lembar ---------- */
    function kunciSumber(s) { return s.jenis + ':' + (s.jalur || ''); }
    function lembar(sumber) {
      sumber = sumber || { jenis: 'folder', jalur: '' };
      S.atur.apk = S.atur.apk || {};
      var A = S.atur.apk[kunciSumber(sumber)] || {}, D = null, gambar = null, nomor = 0;
      var o = {
        label: A.label || (sumber.jalur ? sumber.jalur.split('/').pop().replace(/\.[^.]+$/, '') : 'Aplikasiku'),
        versi: A.versi || '1.0.0', orientasi: A.orientasi || 'bebas', mesin: A.mesin || 'interp', izin: A.izin || [],
        ikonJalur: A.ikonJalur || '', ikonPenuh: !!A.ikonPenuh, url: A.url || 'https://', targetSdk: IDE.apk.targetSah(A.targetSdk || 34),
        mode: A.mode || 'debug', modul: A.modul || ''
      };
      o.label = o.label.charAt(0).toUpperCase() + o.label.slice(1);
      o.paket = A.paket || IDE.apk.namaPaket(o.label);
      if (!S.info.cetakan) {
        K.lembar('Bungkus jadi APK', '<p class="catatan">Cetakan APK tidak ada di sini. Di HP, cetakannya aplikasi JRG IDE itu sendiri; ' +
          'di laptop, bangun dulu <code>sh ide/bangun_apk.sh play</code> supaya <code>ide/target/jrg-ide.apk</code> ada.</p>');
        return;
      }
      var pilihSumber = '<option value="folder:">Semua berkas</option>' + S.folder.map(function (f) { return '<option value="folder:' + esc(f) + '">Folder ' + esc(f) + '</option>'; }).join('') +
        S.berkas.filter(function (f) { return /^(jrg|html?|lua|js|mjs|sql)$/.test(ekst(f.nama)); }).map(function (f) { return '<option value="berkas:' + esc(f.nama) + '">Berkas ' + esc(f.nama) + '</option>'; }).join('') +
        '<option value="tautan:">Tautan web (alamat situs)</option>';
      var gambarProyek = S.berkas.filter(function (f) { return /^(png|jpe?g|webp|gif|svg)$/.test(ekst(f.nama)) && !/^apk\//.test(f.nama); });
      K.lembar('Bungkus jadi APK',
        '<div class="bk">' +
        '<label class="bk-baris"><span>Sumber</span><select class="isian" id="bk-sumber">' + pilihSumber + '</select></label>' +
        '<p class="catatan" id="bk-jenis">Memeriksa…</p>' +
        '<label class="bk-baris" id="bk-url-baris" hidden><span>Alamat</span><input class="isian" id="bk-url" inputmode="url" autocapitalize="off" spellcheck="false" value="' + esc(o.url) + '"></label>' +
        '<div id="bk-umum"><label class="bk-baris"><span>Nama aplikasi</span><input class="isian" id="bk-label" maxlength="50" value="' + esc(o.label) + '"></label>' +
        '<label class="bk-baris"><span>Nama paket</span><input class="isian mono" id="bk-paket" autocapitalize="off" spellcheck="false" value="' + esc(o.paket) + '"></label>' +
        '<label class="bk-baris"><span>Versi</span><input class="isian mono" id="bk-versi" inputmode="decimal" value="' + esc(o.versi) + '"></label>' +
        '<p class="catatan" id="bk-kode"></p>' +
        '<div class="bk-ikon"><canvas id="bk-pra" width="88" height="88"></canvas><div>' +
          '<b>Ikon</b><span class="catatan" id="bk-ikon-ket"></span>' +
          '<div class="deret"><button class="tombol" id="bk-ikon-pilih">Pilih gambar</button><button class="tombol" id="bk-ikon-bawaan">Bawaan</button></div>' +
          (gambarProyek.length ? '<select class="isian" id="bk-ikon-proyek"><option value="">Gambar dari berkas…</option>' + gambarProyek.map(function (f) { return '<option>' + esc(f.nama) + '</option>'; }).join('') + '</select>' : '') +
          '<div class="pilih" id="bk-ikon-mode"><button data-m="pas">Pas</button><button data-m="penuh">Penuh</button></div>' +
        '</div></div>' +
        '<input type="file" id="bk-ikon-berkas" accept="image/*" hidden>' +
        '<div class="geser"><span>Orientasi</span><div class="pilih" id="bk-orientasi">' + [['bebas', 'Bebas'], ['tegak', 'Tegak'], ['mendatar', 'Mendatar']].map(function (x) {
          return '<button data-v="' + x[0] + '">' + x[1] + '</button>'; }).join('') + '</div></div>' +
        '<label class="bk-baris"><span>Target SDK</span><select class="isian" id="bk-target">' + IDE.apk.TARGET_SDK.map(function (t) {
          return '<option value="' + t + '"' + (t === o.targetSdk ? ' selected' : '') + '>' + t + ' · Android ' + ANDROID[t] + (t === 34 ? ' (bawaan)' : '') + '</option>'; }).join('') + '</select></label>' +
        '<p class="catatan" id="bk-target-ket"></p>' +
        '<p class="catatan">Minimal Android 8 (API 26). Pustaka native (jrgc dan penjalan bahasa, arm64-v8a) diambil dari JRG IDE ini apa adanya, ' +
          'jadi NDK-nya ikut NDK saat JRG IDE dibangun; memilih NDK lain butuh membangun ulang lewat <code>jrgm apk</code> di laptop.</p>' +
        '<div class="geser" id="bk-mesin-baris"><span>Mesin JRG</span><div class="pilih" id="bk-mesin"><button data-v="interp">Interpreter</button><button data-v="vm">VM</button></div></div>' +
        '<p class="subjudul">Izin</p><div class="bk-izin" id="bk-izin">' + IZIN.map(function (z) { return '<button data-z="' + z[0] + '">' + z[1] + '</button>'; }).join('') + '</div>' +
        '<p class="catatan">Internet selalu ikut. Izin lain cuma perlu kalau halamannya memakainya (kamera, mikrofon, lokasi lewat JRGAndroid.mintaIzin).</p></div>' +
        '<div id="bk-android" hidden>' +
          '<label class="bk-baris" id="bk-modul-baris" hidden><span>Modul aplikasi</span><select class="isian" id="bk-modul"></select></label>' +
          '<div class="bk-baris"><span>Nama paket</span><div class="isian mono bk-tetap" id="bk-and-id"></div></div>' +
          '<div class="bk-baris"><span>Versi</span><div class="isian mono bk-tetap" id="bk-and-versi"></div></div>' +
          '<p class="catatan">Nama, versi, ikon dan izin diambil dari build.gradle dan AndroidManifest.xml proyeknya; ubah di sana.</p>' +
          '<div class="bk-baris"><span>Jenis</span><div class="bk-izin bk-pilihan" id="bk-mode"><button data-v="debug">Debug</button><button data-v="rilis">Rilis</button></div></div>' +
          '<p class="catatan" id="bk-mode-ket"></p>' +
          '<div class="bk-kartu" id="bk-alat"></div>' +
        '</div>' +
        '<div class="deret"><button class="tombol utama" id="bk-mulai">Bungkus APK</button></div>' +
        '<div id="bk-hasil"></div></div>');
      $('#bk-sumber').value = kunciSumber(sumber);
      function pasangPilih(id, kunci) {
        U.$$('#' + id + ' button').forEach(function (b) {
          b.setAttribute('aria-pressed', String(o[kunci] === b.getAttribute('data-v')));
          b.onclick = function () { o[kunci] = b.getAttribute('data-v'); pasangPilih(id, kunci); };
        });
      }
      pasangPilih('bk-orientasi', 'orientasi');
      function cekTarget() { o.targetSdk = +$('#bk-target').value; $('#bk-target-ket').textContent = ketTarget(o.targetSdk, o.izin); }
      $('#bk-target').onchange = cekTarget;
      cekTarget();
      pasangPilih('bk-mesin', 'mesin');
      function cekMode() {
        $('#bk-mode-ket').textContent = o.mode === 'rilis' ? 'Untuk dibagikan. Tanpa signingConfig di proyek, ditandatangani kunci rilis Linux ini (~/.android/jrg-rilis.jks): simpan cadangannya.' :
          'Untuk dicoba: paling cepat dibangun, ditandatangani kunci debug Linux ini.';
      }
      U.$$('#bk-mode button').forEach(function (b) { b.addEventListener('click', function () { setTimeout(cekMode); }); });
      pasangPilih('bk-mode', 'mode');
      cekMode();
      function cekAlat() {
        var L = S.info.linux || {};
        $('#bk-alat').hidden = !L.bisa;
        $('#bk-alat').innerHTML = L.android ? '<b>Alat Android siap</b><span>Gradle, JDK 17 dan aapt2 di Linux. Bangun pertama sebuah proyek mengunduh pustakanya, jadi makan beberapa menit; sesudahnya lebih cepat.</span>' :
          '<b>Alat Android belum ada</b><span>Disiapkan sekali saat Bangun APK ditekan' + (L.terpasang ? '' : ', Ubuntu ikut dipasang') + ': JDK 17 dan aapt2, ±300 MB. ' +
          'Menekannya berarti setuju dengan Lisensi Android SDK (developer.android.com/studio/terms).</span>';
      }
      U.$$('#bk-izin button').forEach(function (b) {
        var z = b.getAttribute('data-z');
        b.setAttribute('aria-pressed', String(o.izin.indexOf(z) >= 0));
        b.onclick = function () {
          var i = o.izin.indexOf(z);
          if (i >= 0) o.izin.splice(i, 1); else o.izin.push(z);
          b.setAttribute('aria-pressed', String(i < 0));
          cekTarget();
        };
      });
      function modeIkon() {
        U.$$('#bk-ikon-mode button').forEach(function (b) { b.setAttribute('aria-pressed', String((b.getAttribute('data-m') === 'penuh') === o.ikonPenuh)); });
        $('#bk-ikon-mode').hidden = !gambar;
        if (gambar) pratinjau($('#bk-pra'), lapisan(gambar, o.ikonPenuh));
        else muatGambar('/aset-apk/ikon.png').catch(function () { return muatGambar(IDE.logo.url()); }).then(function (g) {
          var c = $('#bk-pra'); if (!c) return;
          var x = c.getContext('2d'); x.clearRect(0, 0, 88, 88); x.save(); x.beginPath(); x.arc(44, 44, 44, 0, Math.PI * 2); x.clip(); x.drawImage(g, -4, -4, 96, 96); x.restore();
        }, function () {});
        $('#bk-ikon-ket').textContent = gambar ? (o.ikonJalur || 'gambar pilihan') + (o.ikonPenuh ? ' · memenuhi ikon' : ' · utuh di tengah') : 'Ikon JRG++ bawaan';
      }
      U.$$('#bk-ikon-mode button').forEach(function (b) { b.onclick = function () { o.ikonPenuh = b.getAttribute('data-m') === 'penuh'; modeIkon(); }; });
      function pakaiGambar(src, jalur) {
        return muatGambar(src).then(function (g) { gambar = g; o.ikonJalur = jalur; modeIkon(); }, function (e) { IDE.toast(e.message); });
      }
      $('#bk-ikon-pilih').onclick = function () { $('#bk-ikon-berkas').click(); };
      $('#bk-ikon-berkas').onchange = function (e) {
        var f = e.target.files && e.target.files[0];
        if (!f) return;
        /* Gambar dari perangkat disimpan di apk/ supaya bungkusan berikutnya memakai ikon yang sama. */
        var nama = 'apk/ikon-' + (o.paket.split('.').pop() || 'aplikasi') + '.' + (ekst(f.name) || 'png');
        IDE.berkas.unggah(api, [new File([f], nama.slice(4))], 'apk').then(function () {
          K.muatBerkas();
          pakaiGambar('/berkas/' + jalurUrl(nama) + '?t=' + Date.now(), nama);
        }, K.gagal);
        e.target.value = '';
      };
      $('#bk-ikon-bawaan').onclick = function () { gambar = null; o.ikonJalur = ''; modeIkon(); };
      if ($('#bk-ikon-proyek')) $('#bk-ikon-proyek').onchange = function () { if (this.value) pakaiGambar('/berkas/' + jalurUrl(this.value), this.value); };
      if (o.ikonJalur && S.berkas.some(function (f) { return f.nama === o.ikonJalur; })) pakaiGambar('/berkas/' + jalurUrl(o.ikonJalur), o.ikonJalur); else { o.ikonJalur = ''; modeIkon(); }

      var paketDiubah = !!A.paket;
      $('#bk-label').oninput = function () { if (!paketDiubah) $('#bk-paket').value = IDE.apk.namaPaket(this.value); };
      $('#bk-paket').oninput = function () { paketDiubah = true; };
      function cekVersi() {
        var k = IDE.apk.kodeVersi($('#bk-versi').value);
        $('#bk-kode').textContent = k ? 'Kode versi ' + k + (A.versi && A.versi === $('#bk-versi').value.trim() && A.dibungkus ? ' · sama dengan bungkusan terakhir: naikkan supaya bisa memperbarui aplikasi yang terpasang' : '') :
          'Tulis versi seperti 1.0.0 (angka 0 sampai 999)';
        $('#bk-kode').classList.toggle('galat', !k);
      }
      $('#bk-versi').oninput = cekVersi;
      cekVersi();
      function periksa() {
        var v = $('#bk-sumber').value, i = v.indexOf(':');
        sumber = { jenis: v.slice(0, i), jalur: v.slice(i + 1) };
        var n = ++nomor;
        $('#bk-url-baris').hidden = sumber.jenis !== 'tautan';
        $('#bk-jenis').textContent = 'Memeriksa…';
        kenali(sumber).catch(function (e) { return { galat: 'Tidak bisa diperiksa: ' + (e.message || e), isi: [] }; }).then(function (d) {
          if (n !== nomor || !$('#bk-jenis')) return;
          D = d;
          var total = (d.isi || []).reduce(function (a, f) { return a + (f.ukuran || 0); }, 0);
          $('#bk-jenis').innerHTML = d.galat ? '<span class="galat">' + esc(d.galat) + '</span>' :
            '<b>' + esc(labelJenis(d)) + '</b>' + (d.utama ? ' · ' + esc(d.utama) : '') + (d.isi.length ? ' · ' + d.isi.length + ' berkas, ' + ukuran(total) : '') +
            (d.catatan ? '<br><span class="galat">' + esc(d.catatan) + '</span>' : '') +
            (total > 100 * 1048576 ? '<br><span class="galat">Isinya besar; APK-nya ikut besar dan membangunnya butuh banyak memori.</span>' : '');
          $('#bk-mesin-baris').hidden = d.bahasa !== 'jrg';
          var andro = d.jenis === 'android';
          $('#bk-umum').hidden = andro; $('#bk-android').hidden = !andro;
          $('#bk-mulai').textContent = andro ? 'Bangun APK' : 'Bungkus APK';
          if (andro) {
            $('#bk-modul').innerHTML = d.modul.map(function (m) { return '<option value="' + esc(m.gradle) + '">' + esc(m.nama + (m.id ? ' · ' + m.id : '') + (m.versi ? ' · ' + m.versi : '')) + '</option>'; }).join('');
            if (d.modul.some(function (m) { return m.gradle === o.modul; })) $('#bk-modul').value = o.modul;
            $('#bk-modul-baris').hidden = d.modul.length < 2;
            var isiModul = function () {
              var m = d.modul.filter(function (x) { return x.gradle === $('#bk-modul').value; })[0] || d.modul[0];
              $('#bk-and-id').textContent = m.id || '(dari namespace proyek)'; $('#bk-and-versi').textContent = m.versi || '(dari build.gradle)';
            };
            $('#bk-modul').onchange = isiModul; isiModul();
            if (!d.wrapper) $('#bk-jenis').innerHTML += '<br><span class="catatan">Tanpa gradle wrapper: dibangun dengan Gradle 8.14 cadangan.</span>';
            cekAlat();
          }
          $('#bk-mulai').disabled = !!d.galat || (andro && !!d.catatan);
        });
      }
      $('#bk-sumber').onchange = function () {
        /* Nama, paket, versi dan ikon milik sumbernya: dulu nama sumber lama terbawa, jadi dua aplikasi bisa berpaket sama. */
        var v = $('#bk-sumber').value, i = v.indexOf(':');
        lembar({ jenis: v.slice(0, i), jalur: v.slice(i + 1) });
      };
      periksa();
      $('#bk-mulai').onclick = function () {
        if (D && D.jenis === 'android') {
          o.modul = D.modul.length > 1 ? $('#bk-modul').value : '';
          S.atur.apk[kunciSumber(sumber)] = { mode: o.mode, modul: o.modul };
          K.simpanAtur();
          bangunAndroid(D, o);
          return;
        }
        o.label = $('#bk-label').value.trim(); o.paket = $('#bk-paket').value.trim(); o.versi = $('#bk-versi').value.trim(); o.url = $('#bk-url').value.trim();
        var kode = IDE.apk.kodeVersi(o.versi);
        if (!o.label) return IDE.toast('Nama aplikasinya diisi dulu');
        if (!IDE.apk.paketSah(o.paket)) return IDE.toast('Nama paket seperti id.jrg.aplikasiku: huruf kecil, angka, garis bawah, dipisah titik');
        if (!kode) return IDE.toast('Versi seperti 1.0.0');
        if (sumber.jenis === 'tautan' && !/^https?:\/\/[^\s/]+\.[^\s]+/.test(o.url)) return IDE.toast('Alamatnya seperti https://contoh.com');
        if (!D || D.galat) return;
        S.atur.apk[kunciSumber(sumber)] = { label: o.label, paket: o.paket, versi: o.versi, orientasi: o.orientasi, mesin: o.mesin, izin: o.izin.slice(),
          ikonJalur: o.ikonJalur, ikonPenuh: o.ikonPenuh, url: o.url, targetSdk: o.targetSdk, dibungkus: A.dibungkus };
        K.simpanAtur();
        o.kode = kode;
        bungkus(sumber, D, o, gambar);
      };
    }

    /* ---------- membungkus ---------- */
    function kabar(t, persen) {
      var el = $('#bk-hasil');
      if (!el) return;
      el.innerHTML = '<div class="meter' + (persen === undefined ? ' berjalan' : '') + '"><i' + (persen === undefined ? '' : ' style="width:' + persen + '%"') + '></i></div><p class="catatan">' + esc(t) + '</p>';
    }
    function ambilCetakan() {
      if (cetakan) return Promise.resolve(cetakan);
      kabar('Mengambil cetakan APK');
      return fetch(S.info.cetakan).then(function (r) { if (!r.ok) throw new Error('cetakan tidak terbaca (' + r.status + ')'); return r.arrayBuffer(); })
        .then(function (b) { cetakan = new Uint8Array(b); return cetakan; });
    }
    function teks(t) { return new TextEncoder().encode(t); }
    function bungkus(sumber, D, o, gambar) {
      var tombol = $('#bk-mulai'), kunciBaru = false;
      tombol.disabled = true;
      var berkas = [];
      var port = D.port || 20000 + IDE.apk.crc32(teks(o.paket)) % 20000, entri = D.jenis === 'web' ? D.utama : '.bungkus/pelayan.jrg';
      return ambilCetakan().then(function () {
        var rantai = Promise.resolve();
        D.isi.forEach(function (f, i) {
          rantai = rantai.then(function () {
            kabar('Membaca berkas ' + (i + 1) + '/' + D.isi.length + ': ' + f.rel, Math.round(i * 100 / D.isi.length));
            return fetch('/berkas/' + jalurUrl(f.nama)).then(function (r) { if (!r.ok) throw new Error(f.nama + ' tidak terbaca'); return r.arrayBuffer(); })
              .then(function (b) { berkas.push({ nama: f.rel, data: new Uint8Array(b) }); });
          });
        });
        return rantai;
      }).then(function () {
        if (D.jenis === 'web') return;
        var atur = { jenis: D.jenis, judul: o.label, berkas: D.utama || '', awal: D.utama ? jalurUrl(D.utama) : '', bahasa: D.bahasa || '', vm: o.mesin === 'vm' };
        berkas.push({ nama: '.bungkus/bungkus.json', data: teks(JSON.stringify(atur)) });
        if (D.jenis === 'tautan') berkas.push({ nama: '.bungkus/tautan.html', data: teks('<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width">' +
          '<body style="margin:0;height:100vh;display:grid;place-items:center;background:#14171C;color:#8A94A3;font:15px system-ui,sans-serif">Membuka ' + esc(o.url) +
          '…<script>location.replace(' + JSON.stringify(o.url).replace(/</g, '\\u003c') + ')</script>') });
        var tambah = ['pelayan.jrg'].concat(D.jenis === 'konsol' ? ['konsol.html'] : []);
        return Promise.all(tambah.map(function (n) {
          return fetch('/web/bungkus/' + n).then(function (r) { return r.arrayBuffer(); }).then(function (b) { berkas.push({ nama: '.bungkus/' + n, data: new Uint8Array(b) }); });
        }));
      }).then(function () {
        if (!gambar) return null;
        var l = lapisan(gambar, o.ikonPenuh);
        return Promise.all([png(l.ikon), png(l.depan), png(l.latar)]).then(function (p) { return { ikon: p[0], depan: p[1], latar: p[2] }; });
      }).then(function (ikon) {
        return api('/api/bungkus/kunci').then(function (k) {
          var kunci = null;
          try { kunci = k.kunci ? JSON.parse(k.kunci) : null; } catch (e) { kunci = null; }
          kunciBaru = !kunci;
          if (kunciBaru) kabar('Membuat kunci tanda tangan (sekali saja)');
          return IDE.apk.bangun({ cetakan: cetakan, berkas: berkas, paket: o.paket, label: o.label, versi: o.versi, kode: o.kode, port: port, entri: entri,
            mesin: o.mesin, orientasi: o.orientasi, izin: o.izin, targetSdk: o.targetSdk, ikon: ikon, pustaka: PUSTAKA[D.bahasa] || [], kunci: kunci, pengembang: 'JRG IDE' }, function (m) { kabar(m); });
        });
      }).then(function (h) {
        var simpanKunci = kunciBaru ? api('/api/bungkus/kunci', { kunci: JSON.stringify(h.kunci) }) : Promise.resolve();
        var nama = o.paket.split('.').pop() + '-' + o.versi + '.apk';
        kabar('Menyimpan apk/' + nama + ' (' + ukuran(h.apk.length) + ')');
        return simpanKunci.then(function () { return IDE.berkas.unggah(api, [new File([h.apk], nama)], 'apk'); }).then(function (u) {
          if (u.gagal.length) throw new Error(u.gagal[0]);
          var ak = S.atur.apk[kunciSumber(sumber)];
          if (ak) { ak.dibungkus = true; K.simpanAtur(); }
          K.muatBerkas();
          selesai('apk/' + nama, h.apk.length, o);
        });
      }).catch(function (e) {
        var el = $('#bk-hasil');
        if (el) el.innerHTML = '<p class="catatan galat">Gagal membungkus: ' + esc(e.message || String(e)) + '</p>';
        if (tombol) tombol.disabled = false;
      });
    }
    /* ---------- proyek Android: Gradle di Linux ---------- */
    function tunggu(ms) { return new Promise(function (ok) { setTimeout(ok, ms); }); }
    /* Alat Android (dan Ubuntu kalau belum): /api/linux dimajukan tiap ditanya, sampai siap atau gagal. */
    function siapkanAlat() {
      return api('/api/linux').then(function (L) {
        S.info.linux = L;
        if (L.android) return;
        return api('/api/linux/android', {}).then(function ulang() {
          return tunggu(1000).then(function () { return api('/api/linux'); }).then(function (L) {
            S.info.linux = L;
            if (!$('#bk-hasil')) throw new Error('lembar ditutup; penyiapan tetap berjalan di Lainnya > Linux');
            if (L.tahap === 'gagal') throw new Error(L.pesan || 'alat Android gagal disiapkan');
            if (L.android && L.tahap !== 'android') return;
            var ekor = (L.log || '').trim().split('\n').pop();
            kabar((L.pesan || 'Menyiapkan') + (ekor && L.tahap === 'android' ? ' · ' + ekor.replace(/^android: /, '') : ''), L.total ? Math.round(L.dapat * 100 / L.total) : undefined);
            return ulang();
          });
        });
      });
    }
    function bangunAndroid(D, o) {
      var m = D.modul.filter(function (x) { return x.gradle === o.modul; })[0] || D.modul[0], id = -1, log = '', henti = false;
      var nama = ((m.id || m.nama).split('.').pop() + '-' + (m.versi || '1.0') + (o.mode === 'rilis' ? '' : '-debug') + '.apk').replace(/[^A-Za-z0-9._-]/g, '_');
      $('#bk-mulai').disabled = true;
      function tampil(judul) {
        var el = $('#bk-hasil');
        if (!el) return;
        var pre = el.querySelector('.bk-log');
        if (!pre) {
          el.innerHTML = '<div class="meter berjalan"><i></i></div><p class="catatan" id="bk-and-ket"></p><pre class="bk-log"></pre>' +
            '<div class="deret"><button class="tombol" id="bk-henti">Hentikan</button></div>';
          pre = el.querySelector('.bk-log');
          $('#bk-henti').onclick = function () { henti = true; if (id >= 0) api('/api/hentikan', { id: id }).catch(function () {}); };
        }
        $('#bk-and-ket').textContent = judul;
        var bawah = pre.scrollTop + pre.clientHeight >= pre.scrollHeight - 8;
        pre.textContent = log.replace(/\r/g, '').split('\n').slice(-400).join('\n');
        if (bawah) pre.scrollTop = pre.scrollHeight;
      }
      return siapkanAlat().then(function () {
        if (!$('#bk-hasil')) return;
        $('#bk-alat').innerHTML = '<b>Alat Android siap</b><span>Gradle, JDK 17 dan aapt2 di Linux.</span>';
        tampil('Memulai Gradle');
        return api('/api/android/bangun', { dir: D.akar, mode: o.mode, modul: o.modul, nama: nama }).then(function (h) {
          id = h.id;
          var mulai = Date.now();
          return (function baca() {
            return api('/api/baca', { id: id, tunggu: 1000, kumpul: 700 }).then(function (b) {
              log += (b.keluaran || '') + (b.galat || '');
              if (log.length > 400000) log = log.slice(-300000);
              var tugas = (log.match(/^> Task \S+/mg) || []).pop(), dtk = Math.round((Date.now() - mulai) / 1000);
              tampil((tugas ? tugas.slice(2) : 'Gradle berjalan') + ' · ' + Math.floor(dtk / 60) + ':' + ('0' + dtk % 60).slice(-2));
              if (!b.selesai) return baca();
              var x = /JRG-APK (\S+) (\d+)\s*$/.exec(log.trim());
              if (!b.sukses || !x) {
                var sebab = (log.match(/^bangun-android: .*$/mg) || []).pop() || (log.match(/^e: .*$|^.*error: .*$/mg) || [])[0] || '';
                throw new Error(henti ? 'dihentikan' : (sebab.replace(/^bangun-android: /, '') || 'Gradle berhenti (kode ' + b.kode + ')') + '; lognya di bawah');
              }
              K.muatBerkas();
              var el = $('#bk-hasil'), pre = el && el.querySelector('.bk-log');
              selesai('apk/' + nama, +x[2], { label: m.id || m.nama, versi: m.versi || '', catatan: o.mode === 'rilis' ?
                'Ditandatangani signingConfig proyek, atau kunci rilis Linux ini kalau proyeknya tidak punya. Untuk memperbarui aplikasi yang terpasang, naikkan versionCode lalu bangun lagi.' :
                'APK debug, ditandatangani kunci debug Linux ini (~/.android/debug.keystore). Memperbarui aplikasi yang terpasang butuh kunci yang sama: bangun lagi dari Linux ini.' });
              el = $('#bk-hasil');
              if (pre && el) { var d = document.createElement('details'); d.innerHTML = '<summary>Log Gradle</summary>'; d.appendChild(pre); el.appendChild(d); }
            });
          })();
        });
      }).catch(function (e) {
        var el = $('#bk-hasil');
        if (!el) return;
        var pre = el.querySelector('.bk-log');
        el.innerHTML = '<p class="catatan galat">Gagal membangun: ' + esc(e.message || String(e)) + '</p>';
        if (pre && log) el.appendChild(pre);
        if ($('#bk-mulai')) $('#bk-mulai').disabled = false;
      });
    }
    function selesai(jalur, n, o) {
      var el = $('#bk-hasil');
      if (!el) { IDE.toast('APK siap: ' + jalur); return; }
      var android = IDE.berkas.android();
      el.innerHTML = '<div class="bk-siap"><b>' + esc(o.label) + ' ' + esc(o.versi) + '</b><span>' + esc(jalur) + ' · ' + ukuran(n) + (o.targetSdk ? ' · target SDK ' + o.targetSdk : '') + '</span></div>' +
        '<div class="deret"><button class="tombol utama" id="bk-simpan">' + (android ? 'Simpan ke penyimpanan HP' : 'Unduh APK') + '</button><button class="tombol" id="bk-lagi">Bungkus lagi</button></div>' +
        '<p class="catatan">' + (android ? 'Sesudah disimpan, buka berkasnya dari aplikasi File lalu pilih Pasang (izinkan memasang dari sumber ini sekali). ' : '') +
        (o.catatan || 'Untuk memperbarui aplikasi yang sudah terpasang, naikkan versinya lalu bungkus lagi dari JRG IDE ini: tanda tangannya sama.') + '</p>';
      $('#bk-simpan').onclick = function () {
        IDE.berkas.ekspor(api, S.info, jalur, false, S.berkas).then(function (j) {
          if (j === 'diunduh') IDE.toast('Diunduh');
          else if (j !== 'ditanyakan') IDE.toast('Tidak bisa: ' + j);
        }, K.gagal);
      };
      $('#bk-lagi').onclick = function () { $('#bk-mulai').disabled = false; el.innerHTML = ''; };
    }

    return { lembar: lembar, kenali: kenali };
  };
})(window.IDE);
