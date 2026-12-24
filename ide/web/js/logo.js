/* JRG IDE — js/logo.js
   Pembuat ikon: gambar pemakai dipotong ke satu bentuk di kanvas 512 px, lalu jadi logo IDE
   (PNG di IndexedDB, sama dengan latar) atau PNG di proyek untuk `[android] ikon`. */
(function (IDE) {
  'use strict';

  var UK = 512, BAWAAN = '/web/aset/logo.png', SUMBER_BAWAAN = '/web/aset/logo-512.jpg', KUNCI = 'logo';
  var BENTUK = [['bulat', 'Kotak bulat'], ['squircle', 'Squircle'], ['lingkaran', 'Lingkaran'], ['hex', 'Hex'],
    ['tetes', 'Tetes air'], ['daun', 'Daun'], ['berlian', 'Berlian'], ['kotak', 'Kotak']];
  var url = '';

  /* Poligon bersudut tumpul: `r` jari-jari lengkung tiap sudut (arcTo, ada di WebView lama). */
  function poli(c, titik, r) {
    var n = titik.length, a = titik[n - 1], b = titik[0];
    c.moveTo((a[0] + b[0]) / 2, (a[1] + b[1]) / 2);
    for (var i = 0; i < n; i++) {
      var p = titik[i], q = titik[(i + 1) % n];
      c.arcTo(p[0], p[1], q[0], q[1], r);
    }
    c.closePath();
  }
  function kotakBulat(c, x, y, s, r) { poli(c, [[x, y], [x + s, y], [x + s, y + s], [x, y + s]], r); }

  /* Jalur bentuk di dalam kotak (x, y, s). */
  function jalur(c, bentuk, x, y, s) {
    var cx = x + s / 2, cy = y + s / 2, i;
    c.beginPath();
    if (bentuk === 'kotak') c.rect(x, y, s, s);
    else if (bentuk === 'bulat') kotakBulat(c, x, y, s, s * 0.22);
    else if (bentuk === 'lingkaran') c.arc(cx, cy, s / 2, 0, Math.PI * 2);
    else if (bentuk === 'squircle') {
      for (i = 0; i <= 96; i++) {
        var t = i / 96 * Math.PI * 2, co = Math.cos(t), si = Math.sin(t);
        var px = cx + s / 2 * Math.sign(co) * Math.pow(Math.abs(co), 0.5), py = cy + s / 2 * Math.sign(si) * Math.pow(Math.abs(si), 0.5);
        if (i) c.lineTo(px, py); else c.moveTo(px, py);
      }
      c.closePath();
    } else if (bentuk === 'hex') {
      var h = [];
      for (i = 0; i < 6; i++) { var a = (i * 60 - 90) * Math.PI / 180; h.push([cx + s / 2 * Math.cos(a), cy + s / 2 * Math.sin(a)]); }
      poli(c, h, s * 0.07);
    } else if (bentuk === 'berlian') poli(c, [[cx, y], [x + s, cy], [cx, y + s], [x, cy]], s * 0.09);
    else if (bentuk === 'daun') {
      var R = s * 0.5, k = s * 0.08;
      c.moveTo(x + R, y); c.lineTo(x + s - k, y); c.arcTo(x + s, y, x + s, y + k, k);
      c.lineTo(x + s, y + s - R); c.arcTo(x + s, y + s, x + s - R, y + s, R);
      c.lineTo(x + k, y + s); c.arcTo(x, y + s, x, y + s - k, k);
      c.lineTo(x, y + R); c.arcTo(x, y, x + R, y, R);
      c.closePath();
    } else if (bentuk === 'tetes') {
      /* Lingkaran di bawah dan dua garis singgung dari puncaknya. */
      var Rt = s * 0.36, oy = y + s - Rt, pu = y + s * 0.02, d = oy - pu, f = Math.acos(Rt / d);
      var ka = Math.atan2(-Math.cos(f), Math.sin(f)), ki = Math.atan2(-Math.cos(f), -Math.sin(f));
      c.moveTo(cx, pu); c.lineTo(cx + Rt * Math.sin(f), oy - Rt * Math.cos(f));
      c.arc(cx, oy, Rt, ka, ki, false);
      c.closePath();
    }
  }

  /* Gaya bingkai bercahaya: warna garis (gradasi diagonal) dan warna pendarnya. */
  var GAYA = {
    neon: { w: ['#3ca8ff', '#6f5bff', '#8046ff'], p: 'rgba(96,120,255,.95)' },
    aurora: { w: ['#2af5c5', '#3ca8ff', '#b06bff'], p: 'rgba(60,220,210,.85)' },
    emas: { w: ['#fff1b8', '#e0a83a', '#8a5a12', '#ffe08a'], p: 'rgba(255,190,80,.75)' },
    api: { w: ['#ffd23f', '#ff6a2a', '#ff2d55'], p: 'rgba(255,90,40,.9)' },
    es: { w: ['#ffffff', '#9fe8ff', '#5aa8ff'], p: 'rgba(150,220,255,.9)' },
    pelangi: { w: ['#ff4d6d', '#ffb13b', '#4dff88', '#3ca8ff', '#b06bff', '#ff4d6d'], p: 'rgba(255,255,255,.65)', putar: true },
    mawar: { w: ['#ff9ad5', '#ff5fa2', '#c86bff'], p: 'rgba(255,110,190,.85)' },
    kaca: { w: ['rgba(255,255,255,.95)', 'rgba(255,255,255,.35)', 'rgba(255,255,255,.8)'], p: 'rgba(255,255,255,.5)' }
  };
  var BINGKAI = [['tanpa', 'Tanpa'], ['neon', 'Neon'], ['aurora', 'Aurora'], ['emas', 'Emas'], ['api', 'Api'], ['es', 'Es'],
    ['pelangi', 'Pelangi'], ['mawar', 'Mawar'], ['kaca', 'Kaca']];
  /* Templat: gabungan bingkai, latar, dan isi yang sudah dicocokkan. */
  var TEMPLAT = [
    ['neon', 'Neon JRG', { bingkai: 'neon', latar: 'nebula', dalam: '#06060b', tebal: 7, pendar: 70 }],
    ['aurora', 'Aurora', { bingkai: 'aurora', latar: 'nebula', dalam: '#04080a', tebal: 7, pendar: 75 }],
    ['emas', 'Emas', { bingkai: 'emas', latar: 'gradasi', warna: '#2a1a05', warna2: '#000000', dalam: '#0b0904', tebal: 8, pendar: 45 }],
    ['api', 'Api', { bingkai: 'api', latar: 'gradasi', warna: '#3a0808', warna2: '#050000', dalam: '#0a0303', tebal: 7, pendar: 70 }],
    ['es', 'Es', { bingkai: 'es', latar: 'nebula', dalam: '#050912', tebal: 6, pendar: 65 }],
    ['pelangi', 'Pelangi', { bingkai: 'pelangi', latar: 'warna', warna: '#07070c', dalam: '#050508', tebal: 7, pendar: 55 }],
    ['mawar', 'Mawar', { bingkai: 'mawar', latar: 'gradasi', warna: '#2b0a2a', warna2: '#06030a', dalam: '#08050a', tebal: 7, pendar: 70 }],
    ['kaca', 'Kaca', { bingkai: 'kaca', latar: 'kabur', dalam: '', tebal: 5, pendar: 40 }],
    ['polos', 'Polos', { bingkai: 'tanpa', latar: 'transparan', dalam: '' }]
  ];

  function rgba(hex, a) {
    var h = String(hex || '#000').replace('#', '');
    if (h.length === 3) h = h.replace(/./g, '$&$&');
    var n = parseInt(h, 16) || 0;
    return 'rgba(' + (n >> 16 & 255) + ',' + (n >> 8 & 255) + ',' + (n & 255) + ',' + a + ')';
  }
  /* Kabut angkasa dengan debu bintang; acaknya berbenih, jadi pratinjau dan hasilnya sama. */
  function nebula(c, U, w) {
    var benih = 7, acak = function () { benih = (benih * 16807) % 2147483647; return benih / 2147483647; };
    c.fillStyle = '#04040c'; c.fillRect(0, 0, U, U);
    [[.22, .2, .75, w[0], .6], [.8, .82, .75, w[w.length - 1], .6], [.5, .5, .55, '#1c2380', .35]].forEach(function (g) {
      var r = c.createRadialGradient(g[0] * U, g[1] * U, 0, g[0] * U, g[1] * U, g[2] * U);
      r.addColorStop(0, /^#/.test(g[3]) ? rgba(g[3], g[4]) : g[3]); r.addColorStop(1, 'rgba(0,0,0,0)');
      c.fillStyle = r; c.fillRect(0, 0, U, U);
    });
    for (var i = 0; i < 110; i++) {
      var x = acak() * U, y = acak() * U, t = acak();
      c.fillStyle = 'rgba(210,222,255,' + (0.15 + t * t * 0.85).toFixed(2) + ')';
      c.beginPath(); c.arc(x, y, (0.4 + t * 1.3) * U / 512, 0, Math.PI * 2); c.fill();
    }
  }
  function goresan(c, gaya, x, y, s) {
    if (gaya.putar && c.createConicGradient) {
      var k = c.createConicGradient(-Math.PI / 4, x + s / 2, y + s / 2);
      gaya.w.forEach(function (w, i) { k.addColorStop(i / (gaya.w.length - 1), w); });
      return k;
    }
    var g = c.createLinearGradient(x, y, x + s, y + s);
    gaya.w.forEach(function (w, i) { g.addColorStop(i / (gaya.w.length - 1), w); });
    return g;
  }
  /* Bingkai bercahaya di jalur yang sudah dibuat `buatJalur`: tiga lapis pendar, garis, lalu inti terang. */
  function gambarBingkai(c, buatJalur, gaya, x, y, s, tebal, pendar) {
    var g = goresan(c, gaya, x, y, s), kuat = (pendar == null ? 60 : +pendar) / 60;
    c.save();
    c.lineJoin = 'round';
    c.strokeStyle = g; c.lineWidth = tebal;
    if (kuat > 0) [5, 2.2, .9].forEach(function (k) {
      c.shadowColor = gaya.p; c.shadowBlur = tebal * k * kuat * 1.4;
      buatJalur(); c.stroke();
    });
    c.shadowBlur = 0;
    buatJalur(); c.stroke();
    c.globalCompositeOperation = 'lighter';
    c.strokeStyle = 'rgba(255,255,255,.38)'; c.lineWidth = Math.max(1, tebal * .32);
    buatJalur(); c.stroke();
    c.restore();
  }
  function gambarTeks(c, o, cx, cy, ruang) {
    var t = String(o.teks || '').trim();
    if (!t) return;
    var uk = ruang * (+o.ukuranTeks || 55) / 100;
    c.save();
    c.font = '600 ' + uk + "px 'Chakra Petch', 'Plus Jakarta Sans', system-ui, sans-serif";
    var m = c.measureText(t), lebar = m.width;
    if (lebar > ruang * .86) { uk *= ruang * .86 / lebar; c.font = '600 ' + uk + "px 'Chakra Petch', 'Plus Jakarta Sans', system-ui, sans-serif"; m = c.measureText(t); }
    var naik = m.actualBoundingBoxAscent || uk * .7, turun = m.actualBoundingBoxDescent || 0;
    c.textAlign = 'center'; c.textBaseline = 'alphabetic';
    c.fillStyle = o.warnaTeks || '#FFFFFF';
    c.shadowColor = 'rgba(0,0,0,.35)'; c.shadowBlur = uk * .06;
    c.fillText(t, cx, cy + (naik - turun) / 2);
    c.restore();
  }

  /* `o`: {gambar, bentuk, zoom, putar, geserX, geserY, ruang, tepi, warnaTepi, latar: 'transparan'|'warna'|'gradasi'|'nebula'|'kabur',
     warna, warna2, bingkai, tebal, pendar, dalam, teks, warnaTeks, ukuranTeks, lencana}.
     `bidang` {m, s}: ikon HP penuh — desainnya di kotak (m, m, s), latar sampai tepi kanvas, bentuknya milik peluncur. */
  function gambar(kanvas, o, bidang) {
    var c = kanvas.getContext('2d'), U = kanvas.width, sk = U / UK;
    var m = bidang ? bidang.m : U * (+o.ruang || 0) / 200, s = bidang ? bidang.s : U - 2 * m;
    if (bidang) sk = s / UK;
    var gaya = o.bingkai && GAYA[o.bingkai], tebal = (+o.tebal || 7) * 2 * sk;
    c.clearRect(0, 0, U, U);
    c.save();
    if (!bidang) { jalur(c, o.bentuk, m, m, s); c.clip(); }
    var g = o.gambar, iw = g ? g.naturalWidth || g.width : 0, ih = g ? g.naturalHeight || g.height : 0;
    if (o.latar === 'warna') { c.fillStyle = o.warna || '#0B1230'; c.fillRect(0, 0, U, U); }
    else if (o.latar === 'gradasi') {
      var lg = c.createLinearGradient(0, 0, U, U);
      lg.addColorStop(0, o.warna || '#0B1230'); lg.addColorStop(1, o.warna2 || '#000000');
      c.fillStyle = lg; c.fillRect(0, 0, U, U);
    } else if (o.latar === 'nebula') nebula(c, U, (gaya || GAYA.neon).w);
    if (g && iw && o.latar === 'kabur') {
      var kb = Math.max(U / iw, U / ih) * 1.25;
      c.filter = 'blur(' + Math.round(U / 24) + 'px)';
      c.drawImage(g, U / 2 - iw * kb / 2, U / 2 - ih * kb / 2, iw * kb, ih * kb);
      c.filter = 'none';
    }
    /* Bingkai: di dalam bentuk dengan ruang untuk pendarnya; ikon HP penuh memakai kotak bersudut bulat yang
       mengisi bagian terlihat (seperti ikon APK JRG IDE), supaya cocok dengan topeng squircle dan kotak bulat. */
    var fx = m, fs = s, buatJalur = null;
    if (gaya) {
      if (bidang) { fs = s * .935; fx = m + (s - fs) / 2; buatJalur = function () { c.beginPath(); kotakBulat(c, fx, fx, fs, fs * .19); }; }
      else { var ins = s * .075 + tebal / 2; fx = m + ins; fs = s - 2 * ins; buatJalur = function () { jalur(c, o.bentuk, fx, fx, fs); }; }
      c.save(); buatJalur(); c.clip();
      if (o.dalam) { c.fillStyle = o.dalam; c.fillRect(0, 0, U, U); }
    }
    var cx = fx + fs / 2;
    if (g && iw) {
      var z = Math.max(fs / iw, fs / ih) * (+o.zoom || 100) / 100, w = iw * z, h = ih * z;
      c.save();
      c.translate(cx + fs * (+o.geserX || 0) / 100, cx + fs * (+o.geserY || 0) / 100);
      if (+o.putar) c.rotate(+o.putar * Math.PI / 180);
      c.drawImage(g, -w / 2, -h / 2, w, h);
      c.restore();
    }
    gambarTeks(c, o, cx, cx, fs);
    var lt = String(o.lencana || '').trim();
    if (lt) {
      /* Lencana di pojok kanan bawah, dipotong lengkung bingkainya (seperti ++ di ikon JRG IDE++). */
      var bw = fs * .34, bh = fs * .2, bx = fx + fs - bw, by = fx + fs - bh;
      var lgr = goresan(c, gaya || GAYA.neon, bx, by, bw);
      c.save();
      if (!gaya) { c.beginPath(); kotakBulat(c, bx, by, bw, bh * 2); c.clip(); }
      c.fillStyle = lgr; c.beginPath(); poli(c, [[bx, by], [bx + bw * 2, by], [bx + bw * 2, by + bh * 2], [bx, by + bh * 2]], bh * .35); c.fill();
      c.fillStyle = '#fff'; c.textAlign = 'center'; c.textBaseline = 'middle';
      c.font = '600 ' + (bh * .62) + "px 'Chakra Petch', 'Plus Jakarta Sans', system-ui, sans-serif";
      c.fillText(lt, bx + bw * .52, by + bh * .52);
      c.restore();
    }
    if (gaya) { c.restore(); gambarBingkai(c, buatJalur, gaya, fx, fx, fs, tebal, o.pendar); }
    if (+o.tepi > 0 && !bidang) {
      jalur(c, o.bentuk, m, m, s);
      c.lineWidth = 2 * o.tepi * U / UK;
      c.strokeStyle = o.warnaTepi || '#FFFFFF';
      c.stroke();
    }
    c.restore();
    return kanvas;
  }
  function kanvas(u) { var k = document.createElement('canvas'); k.width = k.height = u || UK; return k; }
  function png(o) {
    return new Promise(function (ok, gagal) {
      gambar(kanvas(UK), o).toBlob(function (b) { if (b) ok(b); else gagal(new Error('kanvas tidak bisa jadi PNG')); }, 'image/png');
    });
  }
  function muatGambar(src) {
    return new Promise(function (ok, gagal) {
      var g = new Image();
      g.onload = function () { ok(g); };
      g.onerror = function () { gagal(new Error('gambar tidak bisa dibaca')); };
      g.src = src;
    });
  }

  /* Logo IDE: semua img.logo dan favicon mengikuti `url()`. */
  function sekarang() { return url || BAWAAN; }
  function terapkan() {
    var u = sekarang();
    Array.prototype.forEach.call(document.querySelectorAll('img.logo'), function (i) { if (i.getAttribute('src') !== u) i.src = u; });
    var l = document.querySelector('link[rel=icon]');
    if (l) l.href = u;
  }
  function pasang(blob) {
    if (url) URL.revokeObjectURL(url);
    url = blob ? URL.createObjectURL(blob) : '';
    terapkan();
  }
  function muat() {
    return IDE.latar.toko.ambil(KUNCI).then(function (b) { if (b) pasang(b); }, function () { /* logo bawaan */ });
  }
  function simpan(blob) { return IDE.latar.toko.taruh(KUNCI, blob).then(function () { pasang(blob); }); }
  function hapus() { return IDE.latar.toko.buang(KUNCI).then(function () { pasang(null); }, function () { pasang(null); }); }

  IDE.logo = { BENTUK: BENTUK, BINGKAI: BINGKAI, TEMPLAT: TEMPLAT, SUMBER_BAWAAN: SUMBER_BAWAAN, UK: UK, gambar: gambar, kanvas: kanvas, png: png, muatGambar: muatGambar, jalur: jalur,
    url: sekarang, khusus: function () { return !!url; }, terapkan: terapkan, muat: muat, simpan: simpan, hapus: hapus };
})(window.IDE);
