/* JRG IDE — js/latar.js
   Latar dari foto atau video milik pemakai. Medianya disimpan UTUH di IndexedDB peramban (tanpa
   kompres ulang) dan diputar dari URL blob; pelayan JRG tidak ikut membawanya. */
(function (IDE) {
  'use strict';

  var DB = 'jrgide', TOKO = 'latar', KUNCI = 'media';
  var POKOK = ['--bg', '--bg-2', '--bg-3', '--c-bg', '--c-bg2'];
  var el = null, media = null, url = '', info = null;
  /* Gambar latar diolah SEKALI ke ukuran layar (dan kaburnya dipanggang): filter CSS di atas foto
     beresolusi penuh dihitung ulang GPU tiap bingkai, termasuk tiap kedip kursor. */
  var asli = null, urlOlah = '', kunciOlah = '', timerOlah = 0, nomorOlah = 0, aturAkhir = {};

  function db() {
    return new Promise(function (ok, gagal) {
      var r = indexedDB.open(DB, 1);
      r.onupgradeneeded = function () { r.result.createObjectStore(TOKO); };
      r.onsuccess = function () { ok(r.result); };
      r.onerror = function () { gagal(r.error || new Error('IndexedDB tidak bisa dibuka')); };
    });
  }
  function aksi(mode, kerja) {
    return db().then(function (d) {
      return new Promise(function (ok, gagal) {
        var t = d.transaction(TOKO, mode), r = kerja(t.objectStore(TOKO));
        t.oncomplete = function () { d.close(); ok(r && r.result); };
        t.onerror = t.onabort = function () { d.close(); gagal(t.error || new Error('penyimpanan latar gagal')); };
      });
    });
  }

  /* "#14171C" → "rgba(20, 23, 28, a)"; warna lain dibiarkan (sudah ada di tema). */
  function tembus(warna, a) {
    var m = /^#([0-9a-f]{6})$/i.exec(warna.trim());
    if (!m) return warna;
    var n = parseInt(m[1], 16);
    return 'rgba(' + (n >> 16) + ', ' + ((n >> 8) & 255) + ', ' + (n & 255) + ', ' + a + ')';
  }

  function siapkanEl() {
    if (el) return;
    el = document.createElement('div');
    el.className = 'latar'; el.id = 'latar'; el.setAttribute('aria-hidden', 'true');
    el.innerHTML = '<div class="latar-media"></div><div class="latar-redup"></div>';
    document.body.insertBefore(el, document.body.firstChild);
    /* Video berhenti saat aplikasi tidak terlihat: tidak ada dekode yang terbuang di latar belakang. */
    document.addEventListener('visibilitychange', function () { putar(); });
    window.addEventListener('resize', function () { if (info && info.jenis === 'gambar' && media) olah(aturAkhir); });
  }
  function putar() {
    if (!media || media.tagName !== 'VIDEO') return;
    if (document.hidden || !info || !info.gerak) media.pause();
    else { var p = media.play(); if (p && p.catch) p.catch(function () { /* diputar saat ketukan berikutnya */ }); }
  }

  /* `rekam`: {blob, jenis: 'gambar'|'video', nama, ukuran} atau null; `atur`: pengaturan IDE. */
  function pasang(rekam) {
    siapkanEl();
    if (url) { URL.revokeObjectURL(url); url = ''; }
    if (urlOlah) { URL.revokeObjectURL(urlOlah); urlOlah = ''; }
    el.firstChild.innerHTML = '';
    media = null; asli = null; kunciOlah = ''; nomorOlah++;
    if (!rekam) return;
    url = URL.createObjectURL(rekam.blob);
    if (rekam.jenis === 'video') {
      media = document.createElement('video');
      media.muted = true; media.loop = true; media.playsInline = true; media.autoplay = true;
      media.setAttribute('playsinline', ''); media.setAttribute('disablepictureinpicture', ''); media.setAttribute('disableremoteplayback', '');
      media.preload = 'auto';
    } else {
      media = document.createElement('img');
      media.decoding = 'async'; media.alt = '';
      asli = new Image();
      asli.decoding = 'async';
      asli.src = url;
    }
    media.src = url;
    el.firstChild.appendChild(media);
  }

  function terapkan(atur) {
    siapkanEl();
    var akar = document.documentElement, app = document.getElementById('app'), ada = !!(info && media);
    akar.classList.toggle('ada-latar', ada);
    POKOK.forEach(function (k) { app.style.removeProperty(k); app.style.removeProperty(k + '-p'); });
    el.hidden = !ada;
    if (!ada) return;
    var gaya = getComputedStyle(akar), a = (100 - (+atur.latarTembus || 0)) / 100;
    POKOK.forEach(function (k) {
      var w = gaya.getPropertyValue(k).trim();
      app.style.setProperty(k + '-p', w);
      app.style.setProperty(k, tembus(w, a));
    });
    el.style.setProperty('--latar-redup', String((+atur.latarRedup || 0) / 100));
    media.style.objectFit = atur.latarIsi === 'utuh' ? 'contain' : 'cover';
    /* Kabur cuma untuk gambar: filter di atas video dihitung ulang tiap bingkai. Skala menutup tepi yang ikut kabur. */
    media.style.filter = '';
    media.style.transform = info.jenis === 'gambar' && +atur.latarKabur > 0 ? 'scale(1.06)' : '';
    info.gerak = atur.latarGerak !== false;
    aturAkhir = atur;
    if (info.jenis === 'gambar') olah(atur);
    putar();
  }

  function olah(atur) {
    clearTimeout(timerOlah);
    timerOlah = setTimeout(function () { olahKini(+atur.latarKabur || 0, atur.latarIsi === 'utuh'); }, 120);
  }
  function olahKini(kabur, utuh) {
    if (!media || media.tagName !== 'IMG' || !asli) return;
    var n = ++nomorOlah, gambar = asli, sasaran = media;
    var kerja = function () {
      if (n !== nomorOlah) return;
      var w = gambar.naturalWidth, h = gambar.naturalHeight;
      if (!w || !h) return;
      var dpr = Math.min(window.devicePixelRatio || 1, 3), L = Math.max(innerWidth, innerHeight) * dpr;
      var s = Math.min(1, Math.max(L / w, L / h));
      var tampil = utuh ? Math.min(innerWidth / w, innerHeight / h) : Math.max(innerWidth / w, innerHeight / h);
      var kunci = [s.toFixed(3), kabur, kabur ? tampil.toFixed(4) : 0, w, h].join();
      if (kunci === kunciOlah) return;
      if (s > 0.8 && !kabur) { pakai(sasaran, url, kunci, false); return; }
      var c = document.createElement('canvas');
      c.width = Math.max(1, Math.round(w * s)); c.height = Math.max(1, Math.round(h * s));
      var x = c.getContext('2d');
      if (kabur) {
        if (!('filter' in x)) { sasaran.style.filter = 'blur(' + kabur + 'px)'; pakai(sasaran, url, kunci, false); return; }
        x.filter = 'blur(' + (kabur * s / tampil).toFixed(1) + 'px)';
      }
      x.drawImage(gambar, 0, 0, c.width, c.height);
      c.toBlob(function (b) {
        if (n !== nomorOlah || !b) return;
        pakai(sasaran, URL.createObjectURL(b), kunci, true);
      }, 'image/webp', 0.9);
    };
    if (gambar.complete && gambar.naturalWidth) kerja();
    else gambar.onload = kerja;
  }
  function pakai(sasaran, u, kunci, olahan) {
    if (sasaran !== media) { if (olahan) URL.revokeObjectURL(u); return; }
    var lama = urlOlah;
    urlOlah = olahan ? u : '';
    kunciOlah = kunci;
    sasaran.src = u;
    if (lama) URL.revokeObjectURL(lama);
  }

  function muat(atur) {
    if (!window.indexedDB) return Promise.resolve(null);
    return aksi('readonly', function (s) { return s.get(KUNCI); }).then(function (r) {
      info = r ? { jenis: r.jenis, nama: r.nama, ukuran: r.ukuran } : null;
      pasang(r || null);
      terapkan(atur);
      return info;
    }).catch(function () { return null; });
  }

  /* `f`: File dari pemilih. Jawabannya info media, atau galat yang menyebut sebabnya. */
  function simpan(f, atur) {
    var jenis = /^video\//.test(f.type) ? 'video' : /^image\//.test(f.type) ? 'gambar' : '';
    if (!jenis && /\.(mp4|webm|mkv|mov|m4v|3gp)$/i.test(f.name)) jenis = 'video';
    if (!jenis && /\.(png|jpe?g|gif|webp|avif|bmp|svg)$/i.test(f.name)) jenis = 'gambar';
    if (!jenis) return Promise.reject(new Error('`' + f.name + '` bukan gambar atau video'));
    if (!window.indexedDB) return Promise.reject(new Error('peramban ini tidak punya IndexedDB, jadi latar tidak bisa disimpan'));
    var rekam = { blob: f, jenis: jenis, nama: f.name, ukuran: f.size };
    return aksi('readwrite', function (s) { return s.put(rekam, KUNCI); }).then(function () {
      info = { jenis: jenis, nama: f.name, ukuran: f.size };
      pasang(rekam);
      terapkan(atur);
      return info;
    });
  }

  function hapus(atur) {
    return aksi('readwrite', function (s) { return s.delete(KUNCI); }).catch(function () { /* sudah tidak ada */ }).then(function () {
      info = null; pasang(null); terapkan(atur);
    });
  }

  /* Toko kunci-nilai yang sama, dipakai juga oleh logo (js/logo.js). */
  var toko = {
    ambil: function (k) { return window.indexedDB ? aksi('readonly', function (s) { return s.get(k); }) : Promise.resolve(null); },
    taruh: function (k, v) { return aksi('readwrite', function (s) { return s.put(v, k); }); },
    buang: function (k) { return aksi('readwrite', function (s) { return s.delete(k); }); }
  };
  IDE.latar = { muat: muat, simpan: simpan, hapus: hapus, terapkan: terapkan, toko: toko, info: function () { return info; } };
})(window.IDE);
