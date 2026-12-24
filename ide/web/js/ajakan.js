/* JRG IDE — js/ajakan.js: kartu yang mengenalkan JRG IDE++ dari JRG IDE (versi Play), dan lembar
   perbandingan dua versinya. Muncul paling cepat di pembukaan kedua, sekali per pembukaan, dan diam
   seminggu sesudah "Nanti saja"; tiga kali ditutup berarti tidak muncul lagi. */
(function (IDE) {
  'use strict';

  var U = IDE.util, esc = U.esc;
  var KUNCI = 'jrgide.ajakan', RILIS = 'https://github.com/Kodok-Kejepit/jrg/releases/latest';
  var TUNDA = 25000, SEMINGGU = 7 * 864e5, BATAS_TOLAK = 3;

  function baca() { try { return JSON.parse(localStorage.getItem(KUNCI) || '{}') || {}; } catch (e) { return {}; } }
  function tulis(k) { try { localStorage.setItem(KUNCI, JSON.stringify(k)); } catch (e) { /* tanpa penyimpanan: muncul lagi lain kali */ } }

  var BARIS = [
    ['JRG: interpreter, VM, uji, rapikan', true, true],
    ['Lua, JavaScript, SQL, Python di peramban', true, true],
    ['Bungkus proyek jadi APK', true, true],
    ['Terminal Linux sungguhan (Ubuntu, pkg install)', false, true],
    ['C, C++, Rust, Go, Java, Kotlin, PHP…', false, true],
    ['Mesin Native: JRG jadi kode mesin', false, true],
    ['Jalan di latar, dengan notifikasi', false, true]
  ];

  function salin(teks) {
    if (navigator.clipboard && navigator.clipboard.writeText) return navigator.clipboard.writeText(teks);
    return new Promise(function (ok, gagal) {
      var t = document.createElement('textarea');
      t.value = teks; t.style.position = 'fixed'; t.style.opacity = '0';
      document.body.appendChild(t); t.select();
      var b = false;
      try { b = document.execCommand('copy'); } catch (e) { b = false; }
      t.remove();
      if (b) ok(); else gagal(new Error('papan klip tidak bisa dipakai'));
    });
  }

  /* `K`: { lembar, tutupLembar, android }. */
  IDE.ajakan = function (K) {
    function lembarPlus() {
      var android = K.android();
      K.lembar('JRG IDE++',
        '<div class="aj-kepala"><img src="/web/aset/ikon-plus.png" alt=""><div><b>JRG IDE++</b><span>Saudara JRG IDE yang lebih bertenaga: satu HP, satu ruang kerja, semua bahasa.</span></div></div>' +
        '<table class="aj-banding"><thead><tr><th></th><th>JRG IDE</th><th>JRG IDE++</th></tr></thead><tbody>' +
        BARIS.map(function (b) {
          return '<tr><td>' + esc(b[0]) + '</td><td>' + (b[1] ? '<i class="ya"></i>' : '<i class="tidak"></i>') + '</td><td><i class="ya"></i></td></tr>';
        }).join('') +
        '<tr><td>Tersedia di</td><td>Play Store</td><td>Halaman rilis JRG</td></tr></tbody></table>' +
        '<p class="catatan">JRG IDE++ tidak ada di Play Store: aplikasi Play wajib menargetkan Android baru, dan Android baru melarang aplikasi menjalankan program yang diunduhnya sendiri, padahal itulah inti terminal Linux. ' +
        'APK-nya diambil dari halaman rilis JRG, dan bisa dipasang berdampingan dengan JRG IDE (berkas, port, dan pengaturannya terpisah).</p>' +
        '<p class="mono catatan aj-tautan">' + esc(RILIS) + '</p>' +
        '<div class="kisi"><button class="tombol utama" id="aj-salin">Salin tautan unduhan</button>' +
        (android ? '' : '<button class="tombol" id="aj-buka">Buka halaman rilis</button>') + '</div>');
      document.getElementById('aj-salin').onclick = function () {
        salin(RILIS).then(function () { IDE.toast('Tautan disalin. Tempel di peramban untuk mengunduh JRG IDE++.'); },
          function () { IDE.toast('Tidak bisa menyalin; ketuk lama tautannya lalu salin.'); });
      };
      var buka = document.getElementById('aj-buka');
      if (buka) buka.onclick = function () { window.open(RILIS, '_blank', 'noopener'); };
    }

    function kartu() {
      if (document.querySelector('.ajakan')) return;
      var el = document.createElement('div');
      el.className = 'ajakan';
      el.setAttribute('role', 'dialog');
      el.setAttribute('aria-label', 'Kenalan dengan JRG IDE++');
      el.innerHTML = '<img src="/web/aset/ikon-plus.png" alt="">' +
        '<div><b>Mau yang lebih bertenaga? Coba JRG IDE++</b>' +
        '<p>Terminal Linux sungguhan, C/C++, Rust, Go dan Java, plus mesin Native yang mengompilasi JRG jadi kode mesin.</p>' +
        '<div class="aj-tombol"><button class="tombol utama kecil" data-aj="lihat">Kenalan dulu</button>' +
        '<button class="tombol kecil" data-aj="nanti">Nanti saja</button></div></div>' +
        '<button class="aj-x" data-aj="nanti" aria-label="Tutup">×</button>';
      document.body.appendChild(el);
      requestAnimationFrame(function () { requestAnimationFrame(function () { el.classList.add('on'); }); });
      var tutup = function () { el.classList.remove('on'); setTimeout(function () { el.remove(); }, 450); };
      el.onclick = function (e) {
        var b = e.target.closest('[data-aj]');
        if (!b) return;
        var k = baca();
        if (b.getAttribute('data-aj') === 'nanti') { k.tolak = (k.tolak || 0) + 1; k.diam = Date.now(); tulis(k); tutup(); return; }
        k.dilihat = true; k.diam = Date.now(); tulis(k);
        tutup(); lembarPlus();
      };
    }

    return {
      lembar: lembarPlus,
      /* Dipanggil sekali sesudah IDE siap. */
      mulai: function () {
        if (IDE.varian === 'terminal' || !K.android()) return;
        var k = baca();
        k.buka = (k.buka || 0) + 1;
        tulis(k);
        if (k.buka < 2 || k.dilihat || (k.tolak || 0) >= BATAS_TOLAK || (k.diam && Date.now() - k.diam < SEMINGGU)) return;
        /* Tidak menimpa lembar yang terbuka atau ketikan yang sedang berjalan; empat kali sibuk = lain kali saja. */
        var coba = function (n) {
          var sibuk = document.querySelector('#lembar.is-on') || document.activeElement && /TEXTAREA|INPUT/.test(document.activeElement.tagName);
          if (!sibuk) kartu();
          else if (n < 4) setTimeout(function () { coba(n + 1); }, TUNDA);
        };
        setTimeout(function () { coba(0); }, TUNDA);
      }
    };
  };
})(window.IDE);
