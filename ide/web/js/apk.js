/* JRG IDE — js/apk.js
   Membungkus APK di HP, tanpa SDK Android: isi cetakan (APK IDE sendiri) dipakai ulang, manifes biner
   ditulis di sini, lalu ditandatangani skema v2 lewat WebCrypto. Rancangan: ide/README.md, "Bungkus APK". */
(function (akar) {
  'use strict';
  var IDE = akar.IDE = akar.IDE || {};
  var enc = new TextEncoder();

  /* ---------- pembantu byte ---------- */
  function gabung(bagian) {
    var n = 0, i;
    for (i = 0; i < bagian.length; i++) n += bagian[i].length;
    var o = new Uint8Array(n), p = 0;
    for (i = 0; i < bagian.length; i++) { o.set(bagian[i], p); p += bagian[i].length; }
    return o;
  }
  function u16(v) { return new Uint8Array([v & 255, (v >>> 8) & 255]); }
  function u32(v) { return new Uint8Array([v & 255, (v >>> 8) & 255, (v >>> 16) & 255, (v >>> 24) & 255]); }
  function u64(v) { return gabung([u32(v % 4294967296), u32(Math.floor(v / 4294967296))]); }
  function lp(b) { return gabung([u32(b.length), b]); }
  function baca16(b, i) { return b[i] | (b[i + 1] << 8); }
  function baca32(b, i) { return (b[i] | (b[i + 1] << 8) | (b[i + 2] << 16) | (b[i + 3] << 24)) >>> 0; }

  var TABEL_CRC = (function () {
    var t = new Uint32Array(256);
    for (var n = 0; n < 256; n++) { var c = n; for (var k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1; t[n] = c >>> 0; }
    return t;
  })();
  function crc32(b) {
    var c = 0xFFFFFFFF;
    for (var i = 0; i < b.length; i++) c = TABEL_CRC[(c ^ b[i]) & 255] ^ (c >>> 8);
    return (c ^ 0xFFFFFFFF) >>> 0;
  }
  function alir(data, ubah) {
    var s = new Blob([data]).stream().pipeThrough(ubah);
    return new Response(s).arrayBuffer().then(function (b) { return new Uint8Array(b); });
  }
  function kempis(data) { return alir(data, new CompressionStream('deflate-raw')); }
  function kembang(data) { return alir(data, new DecompressionStream('deflate-raw')); }

  /* ---------- zip: baca ---------- */
  function bacaZip(b) {
    var e = b.length - 22;
    while (e >= 0 && baca32(b, e) !== 0x06054b50) e--;
    if (e < 0) throw new Error('cetakan bukan berkas zip/APK');
    var n = baca16(b, e + 10), p = baca32(b, e + 16), isi = {};
    for (var i = 0; i < n; i++) {
      if (baca32(b, p) !== 0x02014b50) throw new Error('direktori pusat zip rusak');
      var metode = baca16(b, p + 10), kecil = baca32(b, p + 20), besar = baca32(b, p + 24);
      var nl = baca16(b, p + 28), xl = baca16(b, p + 30), kl = baca16(b, p + 32), lokal = baca32(b, p + 42);
      var nama = new TextDecoder().decode(b.subarray(p + 46, p + 46 + nl));
      var data = lokal + 30 + baca16(b, lokal + 26) + baca16(b, lokal + 28);
      isi[nama] = { nama: nama, metode: metode, mentah: b.subarray(data, data + kecil), besar: besar };
      p += 46 + nl + xl + kl;
    }
    return isi;
  }
  function ambil(entri) {
    if (!entri) return Promise.resolve(null);
    if (entri.metode === 0) return Promise.resolve(entri.mentah);
    if (entri.metode === 8) return kembang(entri.mentah);
    return Promise.reject(new Error('metode kompresi zip ' + entri.metode + ' tidak didukung'));
  }

  /* ---------- zip: tulis ----------
     `simpan`: tanpa kompresi (resources.arsc WAJIB begitu, rata 4 byte; PNG/arsip sudah mampat). */
  var SUDAH_MAMPAT = /\.(png|jpe?g|gif|webp|mp3|mp4|ogg|opus|m4a|webm|zip|gz|xz|7z|woff2?|apk|jar)$/i;
  function tulisZip(daftar, kabar) {
    var lokal = [], pusat = [], pos = 0, rantai = Promise.resolve();
    daftar.forEach(function (f, i) {
      rantai = rantai.then(function () {
        if (kabar) kabar(i, daftar.length, f.nama);
        var simpan = f.simpan || SUDAH_MAMPAT.test(f.nama) || f.data.length < 64;
        return (simpan ? Promise.resolve(f.data) : kempis(f.data)).then(function (d) {
          if (!simpan && d.length >= f.data.length) { simpan = true; d = f.data; }
          var nama = enc.encode(f.nama), crc = crc32(f.data), metode = simpan ? 0 : 8;
          var tambah = 0;
          if (simpan) { var rata = f.rata || 4; tambah = (rata - (pos + 30 + nama.length) % rata) % rata; }
          var kepala = gabung([u32(0x04034b50), u16(simpan ? 10 : 20), u16(0x0800), u16(metode), u16(0), u16(0x21),
            u32(crc), u32(d.length), u32(f.data.length), u16(nama.length), u16(tambah), nama, new Uint8Array(tambah)]);
          pusat.push(gabung([u32(0x02014b50), u16(20), u16(simpan ? 10 : 20), u16(0x0800), u16(metode), u16(0), u16(0x21),
            u32(crc), u32(d.length), u32(f.data.length), u16(nama.length), u16(0), u16(0), u16(0), u16(0), u32(0), u32(pos), nama]));
          lokal.push(kepala, d);
          pos += kepala.length + d.length;
        });
      });
    });
    return rantai.then(function () {
      var isi = gabung(lokal), cd = gabung(pusat);
      var akhir = gabung([u32(0x06054b50), u16(0), u16(0), u16(pusat.length), u16(pusat.length), u32(cd.length), u32(isi.length), u16(0)]);
      return { isi: isi, cd: cd, akhir: akhir };
    });
  }

  /* ---------- manifes biner (AXML) ----------
     Simpul: { tag, atr: [[nama, nilai, jenis]] }; nama ber-`android:` memakai id sumber daya Android. */
  var ID_ATR = {
    theme: 0x01010000, label: 0x01010001, icon: 0x01010002, name: 0x01010003, hasCode: 0x0101000c, exported: 0x01010010,
    screenOrientation: 0x0101001e, configChanges: 0x0101001f, value: 0x01010024, minSdkVersion: 0x0101020c,
    versionCode: 0x0101021b, versionName: 0x0101021c, windowSoftInputMode: 0x0101022b, targetSdkVersion: 0x01010270,
    extractNativeLibs: 0x010104ea, usesCleartextTraffic: 0x010104ec, requestLegacyExternalStorage: 0x01010603
  };
  var NS = 'http://schemas.android.com/apk/res/android';
  function axml(pohon) {
    var dgnId = [], lain = [];
    (function kumpul(s) {
      s.atr.forEach(function (a) {
        var n = a[0].replace(/^android:/, '');
        if (a[0].indexOf('android:') === 0) { if (dgnId.indexOf(n) < 0) dgnId.push(n); }
        else if (lain.indexOf(n) < 0) lain.push(n);
        if ((a[2] || 's') === 's' && lain.indexOf(String(a[1])) < 0) lain.push(String(a[1]));
      });
      if (lain.indexOf(s.tag) < 0) lain.push(s.tag);
      (s.anak || []).forEach(kumpul);
    })(pohon);
    dgnId.sort(function (a, b) { return ID_ATR[a] - ID_ATR[b]; });
    ['android', NS].forEach(function (x) { if (lain.indexOf(x) < 0) lain.push(x); });
    var str = dgnId.concat(lain.filter(function (x) { return dgnId.indexOf(x) < 0; }));
    function idx(s) { var i = str.indexOf(s); if (i < 0) throw new Error('string AXML hilang: ' + s); return i; }
    /* Kolam string UTF-16. */
    var data = [], off = [], p = 0;
    str.forEach(function (s) {
      off.push(u32(p));
      var b = new Uint8Array(2 + s.length * 2 + 2), i;
      b[0] = s.length & 255; b[1] = s.length >>> 8;
      for (i = 0; i < s.length; i++) { b[2 + i * 2] = s.charCodeAt(i) & 255; b[3 + i * 2] = s.charCodeAt(i) >>> 8; }
      data.push(b); p += b.length;
    });
    var isiStr = gabung(data), pad = (4 - isiStr.length % 4) % 4;
    var awalStr = 28 + str.length * 4, ukStr = awalStr + isiStr.length + pad;
    var kolam = gabung([u16(1), u16(28), u32(ukStr), u32(str.length), u32(0), u32(0), u32(awalStr), u32(0)].concat(off, [isiStr, new Uint8Array(pad)]));
    var peta = gabung([u16(0x0180), u16(8), u32(8 + dgnId.length * 4)].concat(dgnId.map(function (n) { return u32(ID_ATR[n]); })));
    var simpul = [gabung([u16(0x0100), u16(16), u32(24), u32(1), u32(0xFFFFFFFF), u32(idx('android')), u32(idx(NS))])];
    var baris = 1;
    (function tulis(s) {
      var atr = s.atr.map(function (a) {
        var ns = a[0].indexOf('android:') === 0, n = a[0].replace(/^android:/, ''), v = a[1], j = a[2] || 's', jenis, nilai, mentah = 0xFFFFFFFF;
        if (j === 's') { jenis = 3; nilai = idx(String(v)); mentah = nilai; }
        else if (j === 'b') { jenis = 0x12; nilai = v ? 0xFFFFFFFF : 0; }
        else if (j === 'h') { jenis = 0x11; nilai = v >>> 0; }
        else if (j === 'r') { jenis = 1; nilai = v >>> 0; }
        else { jenis = 0x10; nilai = v >>> 0; }
        return { ns: ns, id: ns ? ID_ATR[n] : 0xFFFFFFFF, b: gabung([u32(ns ? idx(NS) : 0xFFFFFFFF), u32(idx(n)), u32(mentah), u16(8), new Uint8Array([0, jenis]), u32(nilai)]) };
      });
      atr.sort(function (a, b) { return a.id - b.id; });
      simpul.push(gabung([u16(0x0102), u16(16), u32(36 + atr.length * 20), u32(baris++), u32(0xFFFFFFFF), u32(0xFFFFFFFF), u32(idx(s.tag)),
        u16(20), u16(20), u16(atr.length), u16(0), u16(0), u16(0)].concat(atr.map(function (a) { return a.b; }))));
      (s.anak || []).forEach(tulis);
      simpul.push(gabung([u16(0x0103), u16(16), u32(24), u32(baris++), u32(0xFFFFFFFF), u32(0xFFFFFFFF), u32(idx(s.tag))]));
    })(pohon);
    simpul.push(gabung([u16(0x0101), u16(16), u32(24), u32(baris), u32(0xFFFFFFFF), u32(idx('android')), u32(idx(NS))]));
    var badan = gabung([kolam, peta].concat(simpul));
    return gabung([u16(3), u16(8), u32(8 + badan.length), badan]);
  }

  /* Izin pendek (seperti `[android] izin` di jrgm.toml) -> nama Android; `mikrofon` membawa pengatur audio. */
  var IZIN = {
    internet: ['INTERNET'], kamera: ['CAMERA'], mikrofon: ['RECORD_AUDIO', 'MODIFY_AUDIO_SETTINGS'], lokasi: ['ACCESS_FINE_LOCATION', 'ACCESS_COARSE_LOCATION'],
    getar: ['VIBRATE'], penyimpanan: ['READ_EXTERNAL_STORAGE', 'WRITE_EXTERNAL_STORAGE'], notifikasi: ['POST_NOTIFICATIONS'],
    jaringan: ['ACCESS_NETWORK_STATE']
  };
  var ORIENTASI = { bebas: -1, tegak: 7, mendatar: 6 };
  /* Target SDK yang ditawarkan; minSdk tetap 26, batas bawah pustaka native di cetakan. */
  var TARGET_SDK = [28, 29, 30, 31, 32, 33, 34, 35, 36];
  function targetSah(t) { t = +t; return TARGET_SDK.indexOf(t) >= 0 ? t : 34; }
  /* Manifes aplikasi web JRG: sama dengan yang ditulis `jrgm apk` (tampilan web), satu aktivitas jrg.apk.Aktivitas. */
  function manifes(o) {
    var izin = [];
    var target = targetSah(o.targetSdk), minta = (o.izin || []).concat(['internet']);
    /* Android 13+ tidak memberi izin penyimpanan lama ke target 33 ke atas; media dibaca lewat READ_MEDIA_*. */
    if (target >= 33 && minta.indexOf('penyimpanan') >= 0) minta = minta.concat(['READ_MEDIA_IMAGES', 'READ_MEDIA_VIDEO', 'READ_MEDIA_AUDIO']);
    minta.forEach(function (z) {
      (IZIN[z] || [z]).forEach(function (a) { var p = a.indexOf('.') < 0 ? 'android.permission.' + a : a; if (izin.indexOf(p) < 0) izin.push(p); });
    });
    var meta = [['jrg.port', String(o.port)], ['jrg.entri', o.entri], ['jrg.mesin', o.mesin || 'interp'], ['jrg.impor', '']];
    return axml({ tag: 'manifest', atr: [['android:versionCode', o.kode, 'i'], ['android:versionName', o.versi], ['package', o.paket]], anak: [
      { tag: 'uses-sdk', atr: [['android:minSdkVersion', 26, 'i'], ['android:targetSdkVersion', target, 'i']] }
    ].concat(izin.map(function (p) { return { tag: 'uses-permission', atr: [['android:name', p]] }; }), [
      { tag: 'application', atr: [['android:label', o.label], ['android:icon', o.ikonId, 'r'], ['android:hasCode', true, 'b'],
        ['android:extractNativeLibs', true, 'b'], ['android:usesCleartextTraffic', true, 'b']].concat(
          (o.izin || []).indexOf('penyimpanan') >= 0 && target <= 29 ? [['android:requestLegacyExternalStorage', true, 'b']] : []), anak:
        meta.map(function (m) { return { tag: 'meta-data', atr: [['android:name', m[0]], ['android:value', m[1]]] }; }).concat([
          { tag: 'activity', atr: [['android:theme', 0x01030129, 'r'], ['android:name', 'jrg.apk.Aktivitas'], ['android:exported', true, 'b'],
            ['android:screenOrientation', ORIENTASI[o.orientasi] === undefined ? -1 : ORIENTASI[o.orientasi], 'i'],
            ['android:configChanges', 0x7b0, 'h'], ['android:windowSoftInputMode', 0x10, 'h']], anak: [
            { tag: 'intent-filter', atr: [], anak: [
              { tag: 'action', atr: [['android:name', 'android.intent.action.MAIN']] },
              { tag: 'category', atr: [['android:name', 'android.intent.category.LAUNCHER']] }] }] }]) }]) });
  }
  /* Id @mipmap/ikon dari manifes biner cetakan (atribut android:icon, jenis rujukan). */
  function idIkon(b) {
    var p = 8 + baca32(b, 12), i;
    while (p < b.length) {
      if (baca16(b, p) === 0x0102) {
        var n = baca16(b, p + 28), a = p + 36;
        for (i = 0; i < n; i++, a += 20) if (b[a + 15] === 1 && baca32(b, a + 16) >>> 24 === 0x7f) {
          var namaIdx = baca32(b, a + 4), peta = 8 + baca32(b, 12);
          if (baca16(b, peta) === 0x0180 && namaIdx < (baca32(b, peta + 4) - 8) / 4 && baca32(b, peta + 8 + namaIdx * 4) === ID_ATR.icon) return baca32(b, a + 16);
        }
      }
      p += baca32(b, p + 4);
    }
    return 0;
  }

  /* ---------- DER dan sertifikat ---------- */
  function der(tag, isi) {
    var n = isi.length, pj;
    if (n < 128) pj = [n];
    else { pj = []; while (n > 0) { pj.unshift(n & 255); n >>>= 8; } pj.unshift(0x80 | pj.length); }
    return gabung([new Uint8Array([tag].concat(pj)), isi]);
  }
  function seq() { return der(0x30, gabung([].slice.call(arguments))); }
  function oid(s) {
    var p = s.split('.').map(Number), o = [40 * p[0] + p[1]];
    p.slice(2).forEach(function (v) { var t = [v & 127]; while ((v = Math.floor(v / 128)) > 0) t.unshift(0x80 | (v & 127)); o = o.concat(t); });
    return der(6, new Uint8Array(o));
  }
  function waktu(d) {
    var z = function (n) { return (n < 10 ? '0' : '') + n; };
    var s = d.getUTCFullYear() + z(d.getUTCMonth() + 1) + z(d.getUTCDate()) + z(d.getUTCHours()) + z(d.getUTCMinutes()) + z(d.getUTCSeconds()) + 'Z';
    return d.getUTCFullYear() < 2050 ? der(0x17, enc.encode(s.slice(2))) : der(0x18, enc.encode(s));
  }
  var ALG = seq(oid('1.2.840.113549.1.1.11'), new Uint8Array([5, 0]));
  var RSA = { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' };
  function subtle() { return akar.crypto.subtle; }
  /* Kunci baru: RSA 2048 + sertifikat X.509 swatanda 50 tahun. Hasilnya bisa disimpan (base64). */
  function kunciBaru(nama) {
    var pasang;
    return subtle().generateKey({ name: RSA.name, modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256' }, true, ['sign', 'verify'])
      .then(function (k) { pasang = k; return subtle().exportKey('spki', k.publicKey); }).then(function (spki) {
        var cn = seq(der(0x31, seq(oid('2.5.4.3'), der(0x0c, enc.encode(nama || 'JRG IDE')))));
        var seri = new Uint8Array(9); akar.crypto.getRandomValues(seri.subarray(1)); seri[1] = (seri[1] & 0x7f) | 0x40; seri = seri.subarray(1);
        var kini = new Date(), habis = new Date(kini.getTime()); habis.setUTCFullYear(kini.getUTCFullYear() + 50);
        var tbs = seq(der(0xa0, der(2, new Uint8Array([2]))), der(2, seri), ALG, cn, seq(waktu(kini), waktu(habis)), cn, new Uint8Array(spki));
        return subtle().sign(RSA, pasang.privateKey, tbs).then(function (ttd) {
          var sert = seq(tbs, ALG, der(3, gabung([new Uint8Array([0]), new Uint8Array(ttd)])));
          return subtle().exportKey('pkcs8', pasang.privateKey).then(function (p8) {
            return { pkcs8: b64(new Uint8Array(p8)), sertifikat: b64(sert), spki: b64(new Uint8Array(spki)) };
          });
        });
      });
  }
  function b64(b) { var s = ''; for (var i = 0; i < b.length; i += 0x8000) s += String.fromCharCode.apply(null, b.subarray(i, i + 0x8000)); return btoa(s); }
  function unb64(s) { var t = atob(s), b = new Uint8Array(t.length); for (var i = 0; i < t.length; i++) b[i] = t.charCodeAt(i); return b; }

  /* ---------- tanda tangan APK skema v2 ---------- */
  function sha256(b) { return subtle().digest('SHA-256', b).then(function (h) { return new Uint8Array(h); }); }
  function intisari(bagian) {
    var keping = [];
    bagian.forEach(function (b) { for (var i = 0; i < b.length; i += 1048576) keping.push(b.subarray(i, Math.min(b.length, i + 1048576))); });
    return Promise.all(keping.map(function (k) { return sha256(gabung([new Uint8Array([0xa5]), u32(k.length), k])); }))
      .then(function (h) { return sha256(gabung([new Uint8Array([0x5a]), u32(keping.length)].concat(h))); });
  }
  function tandaTangan(zip, kunci) {
    var sert = unb64(kunci.sertifikat), spki = unb64(kunci.spki);
    return intisari([zip.isi, zip.cd, zip.akhir]).then(function (h) {
      var data = gabung([lp(lp(gabung([u32(0x0103), lp(h)]))), lp(lp(sert)), lp(new Uint8Array(0))]);
      return subtle().importKey('pkcs8', unb64(kunci.pkcs8), RSA, false, ['sign']).then(function (k) { return subtle().sign(RSA, k, data); })
        .then(function (ttd) {
          var penanda = lp(gabung([lp(data), lp(lp(gabung([u32(0x0103), lp(new Uint8Array(ttd))]))), lp(spki)]));
          var nilai = lp(penanda), pasangan = gabung([u64(4 + nilai.length), u32(0x7109871a), nilai]);
          var ukuran = pasangan.length + 8 + 16;
          var blok = gabung([u64(ukuran), pasangan, u64(ukuran), enc.encode('APK Sig Block 42')]);
          var akhir = zip.akhir.slice();
          akhir.set(u32(zip.isi.length + blok.length), 16);
          return gabung([zip.isi, blok, zip.cd, akhir]);
        });
    });
  }

  /* ---------- bangun ----------
     o: { cetakan (Uint8Array APK IDE), berkas: [{nama, data}] (isi assets/proyek), paket, label, versi, kode, port, entri,
          mesin, orientasi, izin, ikon: {ikon, depan, latar} (PNG, boleh kosong), pustaka: ['liblua_exe.so', ...], kunci } */
  function bangun(o, kabar) {
    var z = bacaZip(o.cetakan), lapor = kabar || function () {};
    var wajib = ['AndroidManifest.xml', 'classes.dex', 'resources.arsc', 'lib/arm64-v8a/libjrgc.so'];
    for (var i = 0; i < wajib.length; i++) if (!z[wajib[i]]) return Promise.reject(new Error('cetakan tidak lengkap: ' + wajib[i] + ' tidak ada'));
    var daftar = [];
    lapor('Membaca cetakan');
    return Promise.all(wajib.map(function (n) { return ambil(z[n]); })).then(function (isi) {
      var id = idIkon(isi[0]);
      if (!id) throw new Error('ikon cetakan tidak ditemukan di manifesnya');
      daftar.push({ nama: 'AndroidManifest.xml', data: manifes(Object.assign({}, o, { ikonId: id })) });
      daftar.push({ nama: 'classes.dex', data: isi[1] });
      daftar.push({ nama: 'resources.arsc', data: isi[2], simpan: true });
      var res = Object.keys(z).filter(function (n) { return n.indexOf('res/') === 0; }).sort();
      return Promise.all(res.map(function (n) { return ambil(z[n]); })).then(function (rd) {
        res.forEach(function (n, j) {
          var ganti = /\/ikon\.png$/.test(n) ? 'ikon' : /\/ikon_depan\.png$/.test(n) ? 'depan' : /\/ikon_latar\.png$/.test(n) ? 'latar' : '';
          daftar.push({ nama: n, data: ganti && o.ikon && o.ikon[ganti] ? o.ikon[ganti] : rd[j], simpan: /\.png$/.test(n) });
        });
        daftar.push({ nama: 'lib/arm64-v8a/libjrgc.so', data: isi[3] });
        var lain = (o.pustaka || []).filter(function (p) { return z['lib/arm64-v8a/' + p]; });
        return Promise.all(lain.map(function (p) { return ambil(z['lib/arm64-v8a/' + p]); })).then(function (ld) {
          lain.forEach(function (p, j) { daftar.push({ nama: 'lib/arm64-v8a/' + p, data: ld[j] }); });
          o.berkas.forEach(function (f) { daftar.push({ nama: 'assets/proyek/' + f.nama, data: f.data }); });
          return tulisZip(daftar, function (i, n, nama) { lapor('Memampatkan ' + (i + 1) + '/' + n + ': ' + nama.replace(/^assets\/proyek\//, '')); });
        });
      });
    }).then(function (zip) {
      lapor('Menandatangani');
      return (o.kunci ? Promise.resolve(o.kunci) : kunciBaru(o.pengembang)).then(function (k) {
        return tandaTangan(zip, k).then(function (apk) { return { apk: apk, kunci: k }; });
      });
    });
  }

  /* `1.2.3` -> 1002003, seperti `jrgm apk`; null kalau bentuknya salah. */
  function kodeVersi(v) {
    var a = String(v || '').trim().split('.'), k = 0;
    if (!a.length || a.length > 3) return null;
    for (var i = 0; i < 3; i++) {
      var s = a[i] === undefined ? '0' : a[i];
      if (!/^\d{1,3}$/.test(s)) return null;
      k = k * 1000 + +s;
    }
    return k > 0 ? k : null;
  }
  function namaPaket(label) {
    var s = String(label || '').toLowerCase().replace(/[^a-z0-9]+/g, '_').replace(/^_+|_+$/g, '');
    if (!/^[a-z]/.test(s)) s = 'app' + (s ? '_' + s : '');
    return 'id.jrg.' + s;
  }
  function paketSah(p) { return /^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$/.test(p) && p.length <= 200; }

  IDE.apk = { bangun: bangun, bacaZip: bacaZip, ambil: ambil, axml: axml, manifes: manifes, kunciBaru: kunciBaru, TARGET_SDK: TARGET_SDK, targetSah: targetSah,
    kodeVersi: kodeVersi, namaPaket: namaPaket, paketSah: paketSah, IZIN: IZIN, crc32: crc32 };
})(typeof window !== 'undefined' ? window : globalThis);
