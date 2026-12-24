/* JRG IDE — js/ai.js
   Asisten AI, bagian agen: Claude Code, Codex, Gemini CLI, OpenCode, dan 9router dipasang di Linux (linux/tamu/ai-agen) dan
   dijalankan di sesi terminal proyek; berkas yang mereka ubah dilacak (/api/ai/berubah) dan tab terbuka dimuat ulang.
   Pelayannya `pasang_rute_ai` di src/main.jrg. Rancangan: ide/README.md, "Asisten AI". */
(function (IDE) {
  'use strict';
  var U = IDE.util, esc = U.esc, $ = U.$, ikon = IDE.ikon;

  IDE.ai = function (K) {
    var api = K.api, S = K.S;
    /* Agen yang sedang dilacak: sesi terminalnya dan berkas yang sudah berubah sejak ia dimulai. */
    var lacak = { sesi: -1, nama: '', berkas: [], timer: 0 };

    /* Folder kerja agen: akar proyek berkas yang dibuka, atau folder teratasnya. */
    function folderProyek() {
      var t = S.tab[S.aktif];
      if (!t || t.nama.indexOf('/') < 0) return Promise.resolve('');
      return api('/api/proyek?nama=' + encodeURIComponent(t.nama)).then(function (p) { return p.akar || t.nama.split('/')[0]; }, function () { return t.nama.split('/')[0]; });
    }
    function perintah(a) {
      /* ai.env (Penyedia) dimuat dulu kalau ada; 9router dijalankan tanpa membuka peramban, cuma di 127.0.0.1. */
      var muat = '[ -f ~/.config/jrg-ide/ai.env ] && . ~/.config/jrg-ide/ai.env; ';
      return a.router ? '9router --no-browser --skip-update -H 127.0.0.1' : 'clear; ' + muat + a.perintah;
    }
    function jalankan(a, jendela) {
      return folderProyek().then(function (dir) {
        K.tutupLembar();
        /* Windows: tanpa PTY di IDE, agennya di jendela konsol sendiri; berkas yang diubahnya tetap dilacak. */
        if (jendela) {
          return api('/api/ai/tanda', {}).then(function () { return api('/api/ai/jendela', { id: a.id, dir: dir }); }).then(function () {
            if (a.router) { IDE.toast('9router jalan di 127.0.0.1:20128; isi Penyedia dengan alamat itu'); return; }
            mulaiLacak(0, a.nama, true);
            IDE.toast(a.nama + ' dibuka di jendela sendiri. Berkas yang diubahnya muncul di Asisten AI.');
          });
        }
        return (a.router ? Promise.resolve() : api('/api/ai/tanda', {})).then(function () { return K.jalankanDiTerminal(dir, perintah(a)); }).then(function (s) {
          if (a.router) { IDE.toast('9router jalan di 127.0.0.1:20128; isi Penyedia dengan alamat itu'); return; }
          mulaiLacak(s.id, a.nama);
          IDE.toast(a.nama + ' di ' + (dir || 'folder berkas') + '. Berkas yang diubahnya muncul di Asisten AI.');
        });
      }).catch(K.gagal);
    }
    /* Selagi sesi agennya hidup dan halaman terlihat: tiap 4 dtk, berkas yang berubah sejak ia dimulai; tab yang tidak
       kotor dimuat ulang. */
    function mulaiLacak(id, nama, jendela) {
      clearInterval(lacak.timer);
      lacak = { sesi: id, nama: nama, berkas: [], timer: 0, jendela: jendela };
      lacak.timer = setInterval(function () {
        if (!jendela && !K.term().adaSesi(id)) { clearInterval(lacak.timer); lacak.sesi = -1; segarkanDaftar(); return; }
        /* Aplikasi di latar: tidak memindai (find atas seluruh proyek); yang berubah selama itu tertangkap detak berikutnya. */
        if (document.hidden) return;
        api('/api/ai/berubah').then(function (d) {
          if (d.join('\n') === lacak.berkas.join('\n')) return;
          var baru = d.filter(function (n) { return lacak.berkas.indexOf(n) < 0; });
          lacak.berkas = d;
          K.muatBerkas(); K.segarkanTab();
          if (baru.length) IDE.toast(nama + ' mengubah ' + baru.map(function (n) { return n.split('/').pop(); }).slice(0, 3).join(', ') + (baru.length > 3 ? ' dan ' + (baru.length - 3) + ' lagi' : ''));
          segarkanDaftar();
        }).catch(function () {});
      }, 4000);
    }
    function segarkanDaftar() { if ($('#ai-ubah')) $('#ai-ubah').innerHTML = gambarUbah(); pasangUbah(); }
    function gambarUbah() {
      if (!lacak.nama) return '<p class="catatan">Belum ada agen yang dijalankan dari sini.</p>';
      return '<p class="catatan">' + esc(lacak.nama) + (lacak.jendela ? ' di jendela sendiri' : lacak.sesi >= 0 ? ' berjalan' : ' sudah selesai') + '; berkas yang diubahnya sejak dimulai:</p>' +
        (lacak.berkas.length ? lacak.berkas.map(function (n) {
          return '<div class="baris folder berkas"><button class="nm-berkas" data-ai-buka="' + esc(n) + '">' + IDE.ikonBerkas(n) + '<span class="nm"><b>' + esc(n.split('/').pop()) + '</b><span>' +
            esc(n.indexOf('/') > 0 ? n.slice(0, n.lastIndexOf('/')) : 'folder berkas') + '</span></span></button>' +
            '<button class="tombol kecil" data-ai-beda="' + esc(n) + '">Beda</button></div>';
        }).join('') : '<p class="catatan">Belum ada.</p>');
    }
    function pasangUbah() {
      U.$$('#lembar [data-ai-buka]').forEach(function (b) { b.onclick = function () { K.tutupLembar(); K.buka(b.getAttribute('data-ai-buka')); }; });
      U.$$('#lembar [data-ai-beda]').forEach(function (b) { b.onclick = function () { K.bedaGit(b.getAttribute('data-ai-beda')); }; });
    }

    function lembar() {
      K.lembar('Asisten AI', '<div id="ai-isi"><p class="catatan">Memeriksa…</p></div>');
      api('/api/ai').then(function (d) {
        var el = $('#ai-isi');
        if (!el) return;
        var tanpaLinux = !d.linux && !d.komputer;
        el.innerHTML = (d.sebab ? '<p class="catatan galat">' + esc(d.sebab) + '</p>' : '') + (tanpaLinux ? '<p class="catatan">Agen AI berjalan di Linux JRG IDE++.' + (d.bisa_linux ? ' Pasang Ubuntu atau Debian dulu.' : IDE.varian === 'terminal' ? ' Linux belum bisa dipasang di perangkat ini.' : ' Linux cuma ada di JRG IDE++.') + '</p>' +
            (d.bisa_linux ? '<div class="deret"><button class="tombol utama" id="ai-linux">Buka Linux</button></div>' : '') : '') +
          '<p class="subjudul">Agen</p>' + d.agen.map(function (a) {
            return '<div class="lx-os' + (a.ada ? ' terpasang' : '') + '"><div class="lx-kepala"><b>' + esc(a.nama) + '</b><span>' + (a.ada ? 'terpasang' : 'belum dipasang') + '</span></div>' +
              '<p class="catatan">' + esc(a.ket) + '</p>' +
              (tanpaLinux ? '' : '<div class="deret">' + (a.ada ? '<button class="tombol utama" data-ai-jalan="' + a.id + '">' + (a.router ? 'Jalankan router' : 'Jalankan di proyek ini') + '</button>' : '') +
                (d.sebab ? '' : '<button class="tombol" data-ai-pasang="' + a.id + '">' + (a.ada ? 'Perbarui' : 'Pasang') + '</button>') + '</div>') + '</div>';
          }).join('') +
          '<p class="subjudul">Penyedia</p>' +
          '<p class="catatan">Kosong: tiap agen masuk dengan akunnya sendiri (Claude: <code>claude</code> lalu ikuti petunjuknya). Diisi: agen diarahkan ke alamat ini, ' +
            'mis. 9router di <code>http://127.0.0.1:20128</code> atau server lain yang kompatibel Anthropic/OpenAI.</p>' +
          '<input class="isian mono" id="ai-url" aria-label="Alamat penyedia" placeholder="http://127.0.0.1:20128" value="' + esc(d.penyedia.url) + '" autocapitalize="off" autocorrect="off" spellcheck="false" inputmode="url">' +
          '<input class="isian mono" id="ai-kunci" type="password" aria-label="Kunci API" placeholder="' + (d.penyedia.ada_kunci ? 'kunci tersimpan (kosongkan untuk tetap)' : 'kunci API (boleh kosong)') + '" autocapitalize="off" autocorrect="off" spellcheck="false">' +
          '<div class="deret"><button class="tombol" id="ai-simpan">Simpan penyedia</button>' + (d.penyedia.url ? '<button class="tombol" id="ai-kosong">Kosongkan</button>' : '') + '</div>' +
          '<p class="catatan">Disimpan di perangkat ini ' + (d.jendela ? '' : '(izin 600) ') + 'dan di <code>~/.config/jrg-ide/ai.env</code>' + (d.komputer ? '' : ' tiap OS Linux') + '; halaman tidak membaca kuncinya lagi.</p>' +
          '<p class="subjudul">Berkas yang diubah AI</p><div id="ai-ubah">' + gambarUbah() + '</div>' + gambarAturBawaan();
        pasangUbah(); pasangAturBawaan();
        if ($('#ai-linux')) $('#ai-linux').onclick = K.lembarLinux;
        U.$$('#lembar [data-ai-jalan]').forEach(function (b) {
          b.onclick = function () { jalankan(d.agen.filter(function (a) { return a.id === b.getAttribute('data-ai-jalan'); })[0], d.jendela); };
        });
        U.$$('#lembar [data-ai-pasang]').forEach(function (b) {
          b.onclick = function () {
            var a = d.agen.filter(function (x) { return x.id === b.getAttribute('data-ai-pasang'); })[0];
            K.lembarProses('Pasang ' + a.nama, '/api/ai/pasang', { id: a.id }, d.komputer ? 'npm install ke folder JRG IDE++ sendiri (~/jrg-ide-agen)' : 'Node 22 (kalau belum) lalu npm install -g, di Linux bawaan', function (log) {
              return /JRG-AGEN-SIAP/.test(log) ? a.nama + ' siap. Buka Asisten AI lagi untuk menjalankannya.' : '';
            });
          };
        });
        $('#ai-simpan').onclick = function () {
          api('/api/ai/penyedia', { url: $('#ai-url').value, kunci: $('#ai-kunci').value, simpan_kunci: true }).then(function () { IDE.toast('Penyedia disimpan'); lembar(); }).catch(K.gagal);
        };
        if ($('#ai-kosong')) $('#ai-kosong').onclick = function () {
          api('/api/ai/penyedia', { url: '', kunci: '' }).then(function () { IDE.toast('Penyedia dikosongkan'); lembar(); }).catch(K.gagal);
        };
      }).catch(function (e) { if ($('#ai-isi')) $('#ai-isi').innerHTML = '<p class="catatan galat">' + esc(e.message || e) + '</p>'; });
    }

    /* ---------- asisten bawaan (panel AI): API kompatibel OpenAI, dipanggil langsung dari halaman ---------- */
    /* Klien HTTP JRG belum bisa HTTPS, jadi pelayan tidak bisa meneruskan; penyedia yang dipakai harus mengizinkan
       permintaan dari halaman (CORS): 9router/Ollama lokal, OpenAI, OpenRouter. Pengaturannya cuma di perangkat ini. */
    function aturBawaan() {
      try { return Object.assign({ url: '', model: '', kunci: '', agen: true }, JSON.parse(localStorage.getItem('jrgide.aiBawaan') || '{}')); }
      catch (e) { return { url: '', model: '', kunci: '', agen: true }; }
    }
    function simpanBawaan(a) { try { localStorage.setItem('jrgide.aiBawaan', JSON.stringify(a)); } catch (e) { /* tanpa penyimpanan */ } }
    var obrol = { pesan: [], tampil: [], sibuk: false, henti: false };
    var ALAT = [
      { name: 'daftar_berkas', description: 'Daftar berkas di folder berkas IDE (atau di bawah awalan jalur).', parameters: { type: 'object', properties: { awalan: { type: 'string' } } } },
      { name: 'baca_berkas', description: 'Isi satu berkas (relatif folder berkas), bernomor baris.', parameters: { type: 'object', properties: { jalur: { type: 'string' } }, required: ['jalur'] } },
      { name: 'cari', description: 'Cari teks di semua berkas; menjawab berkas:baris dan barisnya.', parameters: { type: 'object', properties: { teks: { type: 'string' } }, required: ['teks'] } },
      { name: 'tandai_masalah', description: 'Tunjukkan kesalahan atau hal yang perlu dibenahi di penyunting (talang dan panel Masalah).',
        parameters: { type: 'object', properties: { masalah: { type: 'array', items: { type: 'object', properties: { jalur: { type: 'string' }, baris: { type: 'integer' }, pesan: { type: 'string' }, jenis: { type: 'string', enum: ['galat', 'peringatan'] } }, required: ['jalur', 'baris', 'pesan'] } } }, required: ['masalah'] } },
      { name: 'tulis_berkas', description: 'Ganti seluruh isi satu berkas (atau buat baru). Pemakai melihat bedanya dan memutuskan Terapkan atau Tolak.',
        parameters: { type: 'object', properties: { jalur: { type: 'string' }, isi: { type: 'string' }, alasan: { type: 'string' } }, required: ['jalur', 'isi'] } },
      { name: 'jalankan', description: 'Jalankan satu berkas program seperti tombol Jalankan (minta izin pemakai); menjawab keluarannya.', parameters: { type: 'object', properties: { jalur: { type: 'string' } }, required: ['jalur'] } }
    ];
    function sistem() {
      var t = S.tab[S.aktif], sel = K.terpilih();
      var masalah = K.semuaMasalah().slice(0, 40).map(function (m) { return m.nama + ':' + m.baris + ': ' + m.pesan; }).join('\n');
      return 'Kamu asisten pemrograman di JRG IDE++ (HP Android). Jawab singkat dalam bahasa Indonesia, tanpa basa-basi.\n' +
        'Untuk menunjukkan kesalahan atau bagian yang perlu dibenahi, panggil tandai_masalah dengan baris yang tepat. ' +
        'Untuk mengubah berkas, panggil tulis_berkas dengan isi LENGKAP berkasnya; pemakai yang memutuskan. Baca berkas dulu sebelum mengubahnya.\n' +
        (t ? 'Berkas yang sedang dibuka: ' + t.nama + '\n' : '') + (sel ? 'Teks yang dipilih pemakai:\n' + sel.slice(0, 4000) + '\n' : '') +
        (masalah ? 'Masalah yang ditemukan pemeriksa IDE:\n' + masalah + '\n' : '');
    }
    function bernomor(t) { return t.split('\n').map(function (b, i) { return (i + 1) + '| ' + b; }).join('\n'); }
    function isiBerkas(jalur) {
      var tab = S.tab.filter(function (x) { return x.nama === jalur; })[0];
      if (tab) return Promise.resolve(tab.isi);
      return api('/api/baca?nama=' + encodeURIComponent(jalur)).then(function (d) { return d.isi; });
    }
    /* Satu kartu di obrolan yang menunggu keputusan pemakai; janji selesai dengan teks untuk model. */
    function minta(html, tombol, lain) {
      return new Promise(function (ok) {
        var i = tampilkan(Object.assign({ peran: 'alat', html: html, tombol: tombol, putus: function (v) { ok(v); } }, lain || {}));
        obrol.tampil[i].tunggu = true;
        gambarObrol();
      });
    }
    function jalankanAlat(nama, arg) {
      if (nama === 'daftar_berkas') {
        var aw = arg.awalan || '';
        return Promise.resolve(S.berkas.filter(function (f) { return f.nama.indexOf(aw) === 0; }).slice(0, 400).map(function (f) { return f.nama; }).join('\n') || '(kosong)');
      }
      if (nama === 'baca_berkas') {
        tampilkan({ peran: 'alat', html: 'Membaca <b>' + esc(arg.jalur) + '</b>' });
        return isiBerkas(arg.jalur).then(function (t) { return bernomor(t.slice(0, 60000)); }, function (e) { return 'GALAT: ' + (e.message || e); });
      }
      if (nama === 'cari') {
        tampilkan({ peran: 'alat', html: 'Mencari <b>' + esc(arg.teks) + '</b>' });
        return api('/api/cari?kata=' + encodeURIComponent(arg.teks || '')).then(function (d) { return d.slice(0, 60).map(function (x) { return x.nama + ':' + x.baris + ': ' + x.teks; }).join('\n') || '(tidak ditemukan)'; }, function (e) { return 'GALAT: ' + e.message; });
      }
      if (nama === 'tandai_masalah') {
        var d = (arg.masalah || []).filter(function (m) { return m && m.jalur && m.baris; });
        K.tandaiMasalah(d);
        tampilkan({ peran: 'alat', html: 'Menandai ' + d.length + ' masalah: ' + d.slice(0, 4).map(function (m) { return '<button class="tb-teks" data-ai-ke="' + esc(m.jalur) + ':' + (+m.baris) + '">' + esc(m.jalur.split('/').pop()) + ':' + (+m.baris) + '</button>'; }).join(' ') });
        return Promise.resolve('ditandai ' + d.length);
      }
      if (nama === 'tulis_berkas') {
        return isiBerkas(arg.jalur).then(function (t) { return t; }, function () { return null; }).then(function (lama) {
          var b = IDE.bedaBaris(lama || '', arg.isi || '');
          return minta('Usul ' + (lama === null ? 'membuat' : 'mengubah') + ' <b>' + esc(arg.jalur) + '</b>: <b class="bd-plus-t">+' + b.tambah + '</b> <b class="bd-min-t">−' + b.buang + '</b>' +
            (arg.alasan ? '<br><span>' + esc(arg.alasan) + '</span>' : ''), [['beda', 'Lihat beda'], ['ya', 'Terapkan'], ['tidak', 'Tolak']], { argJalur: arg.jalur, argIsi: arg.isi || '' }).then(function (v) {
            if (v !== 'ya') return 'pemakai menolak perubahan ' + arg.jalur;
            return K.tulisBerkas(arg.jalur, arg.isi).then(function () { return 'diterapkan: ' + arg.jalur; }, function (e) { return 'GALAT menulis: ' + e.message; });
          });
        });
      }
      if (nama === 'jalankan') {
        return minta('Minta izin menjalankan <b>' + esc(arg.jalur) + '</b>', [['ya', 'Jalankan'], ['tidak', 'Tolak']]).then(function (v) {
          if (v !== 'ya') return 'pemakai menolak menjalankan ' + arg.jalur;
          return K.jalankanTangkap(arg.jalur);
        });
      }
      return Promise.resolve('alat tidak dikenal: ' + nama);
    }
    function tampilkan(x) { obrol.tampil.push(x); gambarObrol(); return obrol.tampil.length - 1; }
    /* Teks model: blok kode ``` jadi <pre> dengan Salin dan Sisipkan; sisanya teks biasa. */
    function teksModel(t) {
      return String(t || '').split(/```/).map(function (bag, i) {
        if (i % 2 === 0) return '<p>' + esc(bag.trim()).replace(/\n/g, '<br>') + '</p>';
        var isi = bag.replace(/^[^\n]*\n/, '');
        return '<pre class="ai-kode">' + esc(isi) + '</pre><div class="deret"><button class="tb-teks" data-ai-salin>Salin</button><button class="tb-teks" data-ai-sisip>Sisipkan di kursor</button></div>';
      }).join('').replace(/<p><\/p>/g, '');
    }
    function gambarObrol() {
      var el = $('#ai-pesan');
      if (!el) return;
      el.innerHTML = obrol.tampil.length ? obrol.tampil.map(function (x, i) {
        return '<div class="ai-p ai-' + x.peran + '" data-i="' + i + '">' + (x.html || '') +
          (x.tombol && x.tunggu ? '<div class="deret">' + x.tombol.map(function (t) { return '<button class="tombol kecil' + (t[0] === 'ya' ? ' utama' : '') + '" data-ai-v="' + t[0] + '">' + esc(t[1]) + '</button>'; }).join('') + '</div>' : '') +
          (x.hasil ? '<span class="ai-hasil">' + esc(x.hasil) + '</span>' : '') + '</div>';
      }).join('') + (obrol.sibuk ? '<div class="ai-p ai-tunggu">Berpikir…</div>' : '') :
        '<p class="catatan">Tanya tentang berkas yang dibuka, atau minta AI menemukan dan membenahi yang salah. ' + (aturBawaan().agen ? 'Mode agen: AI boleh membaca, menandai, dan mengusulkan perubahan berkas (kamu yang menerapkan).' : '') + '</p>';
      el.scrollTop = el.scrollHeight;
      U.$$('#ai-pesan [data-ai-v]').forEach(function (b) {
        b.onclick = function () {
          var x = obrol.tampil[+b.closest('[data-i]').getAttribute('data-i')], v = b.getAttribute('data-ai-v');
          if (v === 'beda') { lihatBeda(x); return; }
          x.tunggu = false; x.hasil = v === 'ya' ? 'diterima' : 'ditolak'; gambarObrol(); x.putus(v);
        };
      });
      U.$$('#ai-pesan [data-ai-ke]').forEach(function (b) {
        b.onclick = function () { var p = b.getAttribute('data-ai-ke').split(':'), n = +p.pop(); K.buka(p.join(':')).then(function () { K.ke(n); }); };
      });
      U.$$('#ai-pesan [data-ai-salin]').forEach(function (b) { b.onclick = function () { var t = b.parentNode.previousSibling.textContent; (navigator.clipboard ? navigator.clipboard.writeText(t) : Promise.reject()).then(function () { IDE.toast('Disalin'); }, function () { IDE.toast('Tidak bisa menyalin'); }); }; });
      U.$$('#ai-pesan [data-ai-sisip]').forEach(function (b) { b.onclick = function () { K.sisipkan(b.parentNode.previousSibling.textContent); }; });
    }
    function lihatBeda(x) {
      var j = x.argJalur;
      if (!j) return;
      isiBerkas(j).then(function (t) { return t; }, function () { return ''; }).then(function (lama) {
        K.lembar('Usul AI · ' + j.split('/').pop(), '<p class="catatan mono">' + esc(j) + '</p>' + IDE.bedaBaris(lama, x.argIsi).html);
      });
    }
    function kirim(teks) {
      var a = aturBawaan();
      if (!a.url || !a.model) { K.lembarAi(); IDE.toast('Isi dulu alamat dan model asisten bawaan'); return; }
      if (obrol.sibuk) return;
      if (!obrol.pesan.length) obrol.pesan.push({ role: 'system', content: sistem() });
      else obrol.pesan[0] = { role: 'system', content: sistem() };
      obrol.pesan.push({ role: 'user', content: teks });
      tampilkan({ peran: 'kamu', html: '<p>' + esc(teks).replace(/\n/g, '<br>') + '</p>' });
      obrol.sibuk = true; obrol.henti = false; gambarObrol(); tombolKirim();
      var langkah = 0;
      (function putar() {
        if (obrol.henti) return Promise.resolve();
        var badan = { model: a.model, messages: obrol.pesan, temperature: 0.2 };
        if (a.agen) badan.tools = ALAT.map(function (f) { return { type: 'function', 'function': f }; });
        return perantara(a, 'chat/completions', JSON.stringify(badan)).then(function (d) {
          var m = (d.choices && d.choices[0] && d.choices[0].message) || {};
          obrol.pesan.push({ role: 'assistant', content: m.content || null, tool_calls: m.tool_calls });
          if (m.content) tampilkan({ peran: 'ai', html: teksModel(m.content) });
          if (!m.tool_calls || !m.tool_calls.length || !a.agen || ++langkah > 12) return;
          return m.tool_calls.reduce(function (j, c) {
            return j.then(function () {
              var arg = {}; try { arg = JSON.parse(c['function'].arguments || '{}'); } catch (e) { /* argumen rusak: dijawab galat */ }
              return jalankanAlat(c['function'].name, arg).then(function (h) { obrol.pesan.push({ role: 'tool', tool_call_id: c.id, content: String(h).slice(0, 60000) }); });
            });
          }, Promise.resolve()).then(putar);
        });
      })().catch(function (e) {
        tampilkan({ peran: 'galat', html: '<p>' + esc(e.message || String(e)) + '</p>' });
      }).then(function () { obrol.sibuk = false; gambarObrol(); tombolKirim(); });
    }
    /* Semua panggilan penyedia lewat pelayan IDE (/api/ai/perantara): penyedia yang menolak CORS tetap bisa dipakai, cukup
       alamat dan kunci. Jawabannya JSON penyedia apa adanya; galat jaringan dan HTTP jadi Error yang menyebut sebabnya. */
    function perantara(a, jalur, badan, ke) {
      return api('/api/ai/perantara', { url: a.url, kunci: a.kunci || '', jalur: jalur, badan: badan || '' }).then(function (h) {
        /* Galat jaringan (TLS putus, sambungan ditolak sesaat) dicoba ulang dua kali; galat HTTP penyedia tidak. */
        if (h.galat && (ke || 0) < 2 && !obrol.henti) return new Promise(function (r) { setTimeout(r, 1500 * ((ke || 0) + 1)); }).then(function () { return perantara(a, jalur, badan, (ke || 0) + 1); });
        if (h.galat) throw new Error(h.galat + ((ke || 0) ? ' (sudah dicoba ' + (ke + 1) + ' kali)' : ''));
        var d; try { d = JSON.parse(h.badan); } catch (e) { throw new Error('jawaban penyedia bukan JSON (HTTP ' + h.status + '): ' + String(h.badan).slice(0, 200)); }
        if (h.status >= 400 || d.error) throw new Error('penyedia menjawab ' + h.status + ': ' + ((d.error && (d.error.message || d.error)) || String(h.badan).slice(0, 200)));
        return d;
      });
    }
    function tombolKirim() { var b = $('#ai-kirim'); if (b) b.textContent = obrol.sibuk ? 'Hentikan' : 'Kirim'; }
    /* Panel AI (bilah bawah): obrolan, tombol cepat, dan isian. */
    function panel() {
      var el = $('#aiobrol');
      if (!el.firstChild) {
        el.innerHTML = '<div class="ai-pesan" id="ai-pesan"></div>' +
          '<div class="ai-cepat"><button class="tb-teks" data-ai-cepat="cari">Cari yang salah</button><button class="tb-teks" data-ai-cepat="jelas">Jelaskan berkas ini</button>' +
            '<button class="tb-teks" data-ai-cepat="masalah">Benahi masalah</button><button class="tb-teks" data-ai-cepat="baru">Obrolan baru</button><button class="tb-teks" data-ai-cepat="atur">Pengaturan</button></div>' +
          '<div class="ai-masuk"><textarea class="isian" id="ai-teks" aria-label="Pesan untuk AI" rows="2" placeholder="Tanya atau minta AI membenahi…" autocapitalize="sentences" spellcheck="false"></textarea>' +
            '<button class="tombol utama" id="ai-kirim">Kirim</button></div>';
        $('#ai-kirim').onclick = function () {
          if (obrol.sibuk) {
            /* Kartu yang masih menunggu keputusan dianggap ditolak, supaya putaran agennya bisa berhenti. */
            obrol.henti = true;
            obrol.tampil.forEach(function (x) { if (x.tunggu) { x.tunggu = false; x.hasil = 'dihentikan'; x.putus('tidak'); } });
            gambarObrol();
            return;
          }
          var t = $('#ai-teks').value.trim();
          if (t) { $('#ai-teks').value = ''; kirim(t); }
        };
        $('#ai-teks').onkeydown = function (e) { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); $('#ai-kirim').click(); } };
        U.$$('#aiobrol [data-ai-cepat]').forEach(function (b) {
          b.onclick = function () {
            var k = b.getAttribute('data-ai-cepat'), t = S.tab[S.aktif];
            if (k === 'atur') { K.lembarAi(); return; }
            if (k === 'baru') { obrol.pesan = []; obrol.tampil = []; K.hapusTandaAi(); gambarObrol(); return; }
            if (!t && k !== 'masalah') { IDE.toast('Buka sebuah berkas dulu'); return; }
            kirim(k === 'cari' ? 'Periksa berkas ' + t.nama + '. Tunjukkan semua kesalahan dan bagian yang perlu dibenahi dengan tandai_masalah, lalu ringkas.' :
              k === 'jelas' ? 'Jelaskan singkat apa yang dilakukan berkas ' + t.nama + '.' :
              'Benahi masalah yang ditemukan pemeriksa IDE. Baca berkasnya, lalu usulkan perubahan dengan tulis_berkas.');
          };
        });
      }
      gambarObrol(); tombolKirim();
    }
    /* Bagian pengaturan asisten bawaan di lembar Asisten AI. */
    function gambarAturBawaan() {
      var a = aturBawaan();
      return '<p class="subjudul">Asisten bawaan (panel AI)</p>' +
        '<p class="catatan">Obrolan di panel AI yang bisa membaca berkas, menandai yang salah di penyunting, dan mengusulkan perubahan. API kompatibel OpenAI: ' +
          '9router <code>http://127.0.0.1:20128/v1</code>, OpenAI <code>https://api.openai.com/v1</code>, OpenRouter <code>https://openrouter.ai/api/v1</code>, Ollama <code>http://127.0.0.1:11434/v1</code>.</p>' +
        '<input class="isian mono" id="aib-url" placeholder="http://127.0.0.1:20128/v1" value="' + esc(a.url) + '" autocapitalize="off" autocorrect="off" spellcheck="false" inputmode="url">' +
        '<div class="ai-model"><input class="isian mono" id="aib-model" placeholder="model, mis. auto atau gpt-4o-mini" value="' + esc(a.model) + '" autocapitalize="off" autocorrect="off" spellcheck="false" list="aib-daftar">' +
          '<datalist id="aib-daftar"></datalist><button class="tombol" id="aib-muat">Muat model</button></div><p class="catatan" id="aib-ket"></p>' +
        '<input class="isian mono" id="aib-kunci" type="password" placeholder="' + (a.kunci ? 'kunci tersimpan (kosongkan untuk tetap)' : 'kunci API (boleh kosong)') + '" autocapitalize="off" autocorrect="off" spellcheck="false">' +
        '<label class="centang"><input type="checkbox" id="aib-agen"' + (a.agen ? ' checked' : '') + '> Mode agen: AI boleh memakai alat (baca, cari, tandai, usul ubah, jalankan dengan izin)</label>' +
        '<div class="deret"><button class="tombol" id="aib-simpan">Simpan asisten bawaan</button></div>' +
        '<p class="catatan">Cukup alamat dan kunci API; tanpa aplikasi lain. Permintaan lewat pelayan IDE di HP ini, jadi penyedia yang menolak panggilan dari halaman (CORS) tetap bisa. Disimpan di perangkat ini saja.</p>';
    }
    function pasangAturBawaan() {
      if (!$('#aib-simpan')) return;
      /* Muat model: daftar /models penyedia (sekaligus uji alamat dan kunci); pilihan pertama dipakai kalau kosong. */
      $('#aib-muat').onclick = function () {
        var a = aturBawaan(), u = $('#aib-url').value.trim(), k = $('#aib-kunci').value.trim() || a.kunci;
        if (!/^https?:\/\//.test(u)) { IDE.toast('Alamat harus diawali http:// atau https://'); return; }
        $('#aib-ket').textContent = 'Menghubungi penyedia…';
        perantara({ url: u, kunci: k }, 'models').then(function (d) {
          var m = (d.data || d.models || []).map(function (x) { return x.id || x.name; }).filter(Boolean);
          $('#aib-daftar').innerHTML = m.map(function (x) { return '<option value="' + esc(x) + '">'; }).join('');
          if (!$('#aib-model').value && m.length) $('#aib-model').value = m[0];
          $('#aib-ket').textContent = 'Tersambung: ' + m.length + ' model' + (m.length ? ' (' + m.slice(0, 6).join(', ') + (m.length > 6 ? ', …' : '') + ')' : '') + '. Pilih di isian model.';
        }).catch(function (e) { $('#aib-ket').textContent = 'Gagal: ' + (e.message || e); });
      };
      $('#aib-simpan').onclick = function () {
        var a = aturBawaan(), u = $('#aib-url').value.trim();
        if (u && !/^https?:\/\//.test(u)) { IDE.toast('Alamat harus diawali http:// atau https://'); return; }
        a.url = u; a.model = $('#aib-model').value.trim(); a.agen = $('#aib-agen').checked;
        if ($('#aib-kunci').value.trim()) a.kunci = $('#aib-kunci').value.trim();
        if (!u) a.kunci = '';
        simpanBawaan(a); IDE.toast('Asisten bawaan disimpan');
      };
    }

    return { lembar: lembar, panel: panel, kirim: kirim, gambarAturBawaan: gambarAturBawaan, pasangAturBawaan: pasangAturBawaan };
  };
})(window.IDE);
