/* JRG IDE — js/git.js
   Sisi Git di laci: status, beda, tahap, commit, cabang, riwayat, tarik/dorong/klon. Pelayannya src/git.jrg
   (git di PATH, atau git Ubuntu JRG IDE++). Rancangan: ide/README.md, "Git". */
(function (IDE) {
  'use strict';
  var U = IDE.util, esc = U.esc, $ = U.$, ikon = IDE.ikon;

  function induk(n) { var i = n.lastIndexOf('/'); return i < 0 ? '' : n.slice(0, i); }
  function ekor(n) { return n.slice(n.lastIndexOf('/') + 1); }
  /* Huruf keadaan porcelain jadi label pendek dan kelas warna. */
  var KEADAAN = { M: ['M', 'ubah'], A: ['A', 'baru'], D: ['D', 'hapus'], R: ['R', 'ganti'], C: ['C', 'baru'], U: ['!', 'konflik'], '?': ['U', 'baru'] };
  var KATA = { M: 'diubah', A: 'baru', D: 'dihapus', R: 'diganti nama', C: 'disalin', U: 'konflik', '?': 'belum dilacak' };
  function label(h) { var k = KEADAAN[h] || [h, 'ubah']; return '<span class="g-st gs-' + k[1] + '">' + esc(k[0]) + '</span>'; }

  /* Beda bersatu (`git diff`) jadi baris berwarna dengan nomor baris baru, gaya yang sama dengan riwayat berkas. */
  function gambarBeda(t) {
    var keluar = [], baru = 0, lama = 0, tambah = 0, buang = 0;
    t.replace(/\n$/, '').split('\n').forEach(function (b) {
      var h = /^@@ -(\d+)(?:,\d+)? \+(\d+)/.exec(b);
      if (h) { lama = +h[1]; baru = +h[2]; keluar.push('<span class="bd-lewat">' + esc(b) + '</span>'); return; }
      if (/^(diff --git|index |--- |\+\+\+ |new file|deleted file|similarity|rename |old mode|new mode)/.test(b)) return;
      if (b[0] === '+') { tambah++; keluar.push('<span class="bd-plus"><i>' + (baru++) + '</i>' + esc(b) + '</span>'); }
      else if (b[0] === '-') { buang++; keluar.push('<span class="bd-min"><i>' + (lama++) + '</i>' + esc(b) + '</span>'); }
      else if (b[0] === ' ') { lama++; keluar.push('<span class="bd-sama"><i>' + (baru++) + '</i>' + esc(b) + '</span>'); }
      else if (b) keluar.push('<span class="bd-lewat">' + esc(b) + '</span>');
    });
    if (!keluar.length) return '<p class="catatan">Tidak ada beda teks (berkas biner, atau cuma mode yang berubah).</p>';
    return '<p class="catatan"><b class="bd-plus-t">+' + tambah + '</b> <b class="bd-min-t">−' + buang + '</b></p><pre class="beda">' + keluar.slice(0, 6000).join('') + '</pre>';
  }

  IDE.git = function (K) {
    var api = K.api, S = K.S, D = null, sibuk = false;

    function repoAktif() {
      var t = S.tab[S.aktif];
      /* Repo pilihan yang foldernya sudah diganti nama atau dihapus dilupakan; dulu sisi Git macet di "folder tidak sah". */
      if (S.atur.gitRepo && S.folder.indexOf(S.atur.gitRepo) < 0) { delete S.atur.gitRepo; K.simpanAtur(); }
      if (S.atur.gitRepo !== undefined && S.atur.gitRepo !== null) return S.atur.gitRepo;
      return t ? induk(t.nama) : '';
    }
    function nama(j) { return D.repo ? D.repo + '/' + j : j; }

    /* ---------- isi sisi Git ---------- */
    function gambar(wadah) {
      wadah.innerHTML = '<p class="catatan">Membaca keadaan git…</p>';
      var dir = repoAktif();
      return api('/api/git?dir=' + encodeURIComponent(dir)).then(function (d) {
        if (d.repo === null && d.lain && d.lain.length && S.atur.gitRepo === undefined && d.lain.indexOf(dir) < 0) {
          return api('/api/git?dir=' + encodeURIComponent(d.lain[0]));
        }
        return d;
      }).then(function (d) { D = d; tulis(wadah); }).catch(function (e) {
        wadah.innerHTML = '<p class="catatan galat">' + esc(e.message || String(e)) + '</p>';
      });
    }
    function tulis(w) {
      var g = D.git || {};
      if (!g.ada) {
        w.innerHTML = g.linux ?
          '<p class="catatan">Git belum terpasang di Linux.</p><div class="deret"><button class="tombol utama" id="g-pasang">Pasang git</button></div>' :
          g.bisa_linux ? '<p class="catatan">Git berjalan di Linux JRG IDE++. Pasang Linux dulu (sekali, ±300 MB), lalu git dari sini.</p>' +
            '<div class="deret"><button class="tombol utama" id="g-linux">Buka Linux</button></div>' :
          '<p class="catatan">Git tidak ada di perangkat ini. Di HP, git tersedia di JRG IDE++ (lewat Linux-nya).</p>';
        if ($('#g-pasang')) $('#g-pasang').onclick = function () { jalankanLama('Pasang git', { aksi: 'pasang' }, 'Memasang git dari Ubuntu'); };
        if ($('#g-linux')) $('#g-linux').onclick = function () { K.lembarLinux(); };
        return;
      }
      if (D.repo === null || D.repo === undefined) {
        var dir = repoAktif(), atas = dir.split('/')[0];
        w.innerHTML = (atas ? '<p class="catatan">Folder <b>' + esc(atas) + '</b> belum memakai git.</p><div class="deret"><button class="tombol utama" id="g-init">Mulai git di ' + esc(atas) + '</button></div>' :
          '<p class="catatan">Buka berkas di sebuah folder proyek untuk melihat git-nya, atau klon repositori.</p>') +
          pilihRepo() + '<div class="deret"><button class="tombol" id="g-klon">' + ikon('unduh') + 'Klon repositori</button></div>';
        if ($('#g-init')) $('#g-init').onclick = function () {
          api('/api/git/aksi', { aksi: 'init', repo: atas }).then(function () { S.atur.gitRepo = atas; K.simpanAtur(); IDE.toast('Repo git dibuat di ' + atas); gambar(w); }).catch(K.gagal);
        };
        pasangPilihRepo(w);
        $('#g-klon').onclick = lembarKlon;
        return;
      }
      var s = D.status, siap = [], ubah = [], konflik = [], inf = D.info || { remote: [], stash: 0 };
      if (s.galat) { w.innerHTML = '<p class="catatan galat">' + esc(s.galat) + '</p>'; return; }
      /* Konflik (UU, AA, DD, AU, ...) punya bagiannya sendiri: ia bukan "ditahap" maupun "diubah" biasa. */
      s.berkas.forEach(function (b, i) {
        if (b.x === 'U' || b.y === 'U' || (b.x === 'A' && b.y === 'A') || (b.x === 'D' && b.y === 'D')) { konflik.push(i); return; }
        if (b.x !== ' ' && b.x !== '?') siap.push(i);
        if (b.y !== ' ') ubah.push(i);
      });
      var baris = function (i, apa) {
        var b = s.berkas[i], h = apa === 'siap' ? b.x : b.y;
        return '<div class="baris folder berkas git-b"><button class="nm-berkas" data-g-beda="' + i + '" data-g-apa="' + apa + '">' + IDE.ikonBerkas(b.jalur) +
          '<span class="nm"><b>' + esc(ekor(b.jalur)) + '</b><span>' + (induk(b.jalur) ? esc(induk(b.jalur)) + ' · ' : '') + (KATA[h] || '') + (b.lama ? ' · dari ' + esc(b.lama) : '') + '</span></span>' + label(h) + '</button>' +
          (apa === 'siap' ? '<button class="tb kecil" data-g-batal="' + i + '" aria-label="Batal tahap ' + esc(b.jalur) + '">−</button>' :
            '<button class="tb kecil" data-g-tahap="' + i + '" aria-label="Tahap ' + esc(b.jalur) + '">' + ikon('tambah') + '</button>') + '</div>';
      };
      var asal = inf.remote.filter(function (r) { return r.nama === 'origin'; })[0] || inf.remote[0];
      var tertunda = inf.merge || inf.rebase;
      w.innerHTML = '<div class="git">' +
        '<div class="g-kepala"><button class="tombol kecil" id="g-repo">' + IDE.ikonFolder(D.repo || 'repo') + '<span>' + esc(D.repo || 'folder berkas') + '</span></button>' +
          '<button class="tombol kecil mono" id="g-cabang" title="Cabang">⎇ ' + esc(s.cabang || '?') + '</button>' +
          (s.hulu ? '<span class="g-selisih" title="' + esc(s.hulu) + '">' + (s.maju ? '↑' + s.maju + ' ' : '') + (s.mundur ? '↓' + s.mundur : '') + (!s.maju && !s.mundur ? 'sinkron' : '') + '</span>' : '<span class="g-selisih">tanpa hulu</span>') + '<button class="tb kecil g-segar" id="g-segar" aria-label="Segarkan">↻</button></div>' +
        (asal ? '<p class="g-remote mono" title="' + esc(asal.url) + '">' + esc(asal.nama) + ' · ' + esc(alamatPendek(asal.url)) + '</p>' :
          '<div class="g-ajak"><span class="catatan">Belum ada remote, jadi belum bisa didorong.</span><button class="tb-teks" id="g-atur-remote">Atur remote</button></div>') +
        (tertunda ? '<div class="g-tunda"><b>' + (inf.rebase ? 'Rebase' : 'Penggabungan') + ' belum selesai</b><span>' + (konflik.length ?
          konflik.length + ' berkas konflik: buka, pilih isi yang benar di antara tanda <<<<<<< dan >>>>>>>, lalu Tandai selesai. Sesudah semuanya, Commit.' :
          'Tidak ada konflik tersisa: Commit untuk menyelesaikannya.') + '</span><button class="tombol kecil bahaya" id="g-batal-merge">Batalkan ' + (inf.rebase ? 'rebase' : 'penggabungan') + '</button></div>' : '') +
        '<div class="deret g-jaring"><button class="tombol kecil" id="g-tarik">Tarik</button><button class="tombol kecil" id="g-dorong">Dorong' + (s.maju ? ' ' + s.maju : '') + '</button>' +
          '<button class="tombol kecil" id="g-ambil">Ambil</button><button class="tombol kecil" id="g-riwayat">Riwayat</button>' +
          (ubah.length || siap.length ? '<button class="tombol kecil" id="g-stash" title="git stash: perubahan disimpan dan pohon kerja dibersihkan">Simpan sementara</button>' : '') +
          (inf.stash ? '<button class="tombol kecil" id="g-stash-pop">Ambil simpanan (' + inf.stash + ')</button>' : '') + '</div>' +
        '<textarea class="isian" id="g-pesan" rows="2" aria-label="Pesan commit" placeholder="Pesan commit" autocapitalize="sentences" spellcheck="false">' + esc(S.gitPesan || '') + '</textarea>' +
        '<div class="deret"><button class="tombol utama" id="g-commit"' + (!konflik.length && (siap.length || ubah.length || tertunda) ? '' : ' disabled') + '>' +
          (konflik.length ? 'Selesaikan konflik dulu' : siap.length ? 'Commit ' + siap.length + ' berkas' : ubah.length ? 'Commit semua (' + ubah.length + ')' : tertunda ? 'Commit penggabungan' : 'Tidak ada perubahan') + '</button>' +
          '<label class="g-ubah"><input type="checkbox" id="g-ubah"> Ubah commit terakhir</label></div>' +
        (konflik.length ? '<h4 class="g-judul g-judul-konflik">Konflik <span>' + konflik.length + '</span></h4>' + konflik.map(function (i) {
          var b = s.berkas[i];
          return '<div class="baris folder berkas git-b"><button class="nm-berkas" data-g-buka="' + i + '">' + IDE.ikonBerkas(b.jalur) +
            '<span class="nm"><b>' + esc(ekor(b.jalur)) + '</b><span>' + (induk(b.jalur) ? esc(induk(b.jalur)) + ' · ' : '') + 'konflik, ketuk untuk membuka</span></span>' + label('U') + '</button>' +
            '<button class="tombol kecil" data-g-tahap="' + i + '">Tandai selesai</button></div>';
        }).join('') : '') +
        (siap.length ? '<h4 class="g-judul">Ditahap <span>' + siap.length + '</span><button class="tb-teks" id="g-batal-semua">Batal semua</button></h4>' + siap.map(function (i) { return baris(i, 'siap'); }).join('') : '') +
        '<h4 class="g-judul">Perubahan <span>' + ubah.length + '</span>' + (ubah.length ? '<button class="tb-teks" id="g-tahap-semua">Tahap semua</button>' : '') + '</h4>' +
        (ubah.length ? ubah.map(function (i) { return baris(i, 'ubah'); }).join('') : '<p class="catatan">Pohon kerja bersih.</p>') +
        '</div>';
      $('#g-pesan').oninput = function () { S.gitPesan = this.value; };
      $('#g-segar').onclick = function () { gambar(w); };
      $('#g-repo').onclick = lembarRepo;
      $('#g-cabang').onclick = lembarCabang;
      $('#g-riwayat').onclick = lembarRiwayat;
      $('#g-tarik').onclick = function () { jalankanLama('Tarik', { aksi: 'tarik', repo: D.repo }, 'git pull'); };
      $('#g-dorong').onclick = function () { jalankanLama('Dorong', { aksi: 'dorong', repo: D.repo, hulu: s.hulu }, 'git push'); };
      $('#g-ambil').onclick = function () { jalankanLama('Ambil', { aksi: 'ambil', repo: D.repo }, 'git fetch'); };
      $('#g-commit').onclick = function () { commit(w, siap.length === 0); };
      if ($('#g-tahap-semua')) $('#g-tahap-semua').onclick = function () { aksi(w, 'tahap', ubah.map(function (i) { return s.berkas[i].jalur; })); };
      if ($('#g-batal-semua')) $('#g-batal-semua').onclick = function () { aksi(w, 'batal', siap.map(function (i) { return s.berkas[i].jalur; })); };
      U.$$('[data-g-tahap]', w).forEach(function (b) { b.onclick = function () { aksi(w, 'tahap', [s.berkas[+b.getAttribute('data-g-tahap')].jalur]); }; });
      U.$$('[data-g-batal]', w).forEach(function (b) { b.onclick = function () { aksi(w, 'batal', [s.berkas[+b.getAttribute('data-g-batal')].jalur]); }; });
      U.$$('[data-g-beda]', w).forEach(function (b) { b.onclick = function () { lembarBeda(w, +b.getAttribute('data-g-beda'), b.getAttribute('data-g-apa')); }; });
      U.$$('[data-g-buka]', w).forEach(function (b) { b.onclick = function () { K.buka(nama(s.berkas[+b.getAttribute('data-g-buka')].jalur)); }; });
      if ($('#g-atur-remote')) $('#g-atur-remote').onclick = lembarRepo;
      if ($('#g-batal-merge')) $('#g-batal-merge').onclick = function () {
        var t = this;
        if (t.getAttribute('data-yakin') !== '1') { t.setAttribute('data-yakin', '1'); t.textContent = 'Yakin? Isi sebelum penggabungan kembali'; return; }
        K.simpanSemua().then(function () { return api('/api/git/aksi', { aksi: 'batal_merge', repo: D.repo, rebase: !!inf.rebase }); })
          .then(function () { K.segarkanTab(); K.muatBerkas(); gambar(w); }).catch(K.gagal);
      };
      var sementara = function (apa, pesan) {
        K.simpanSemua().then(function () { return api('/api/git/aksi', { aksi: apa, repo: D.repo }); })
          .then(function () { IDE.toast(pesan); K.segarkanTab(); K.muatBerkas(); gambar(w); }).catch(K.gagal);
      };
      if ($('#g-stash')) $('#g-stash').onclick = function () { sementara('stash', 'Perubahan disimpan sementara; pohon kerja bersih'); };
      if ($('#g-stash-pop')) $('#g-stash-pop').onclick = function () { sementara('stash_pop', 'Simpanan terakhir dikembalikan'); };
    }
    /* Alamat remote dipendekkan untuk kepala: host/pemilik/repo, tanpa skema dan token. */
    function alamatPendek(u) {
      return String(u).replace(/^[a-z]+:\/\//, '').replace(/^[^@/]*@/, '').replace(/\.git$/, '');
    }
    /* Simpan berkas yang belum tersimpan dulu, supaya git melihat isi yang sedang disunting. */
    function aksi(w, apa, jalur) {
      if (sibuk) return Promise.resolve();
      sibuk = true;
      return K.simpanSemua().then(function () { return api('/api/git/aksi', { aksi: apa, repo: D.repo, jalur: jalur }); })
        .then(function () { sibuk = false; return gambar(w); }).catch(function (e) { sibuk = false; K.gagal(e); });
    }
    function commit(w, semua) {
      var pesan = $('#g-pesan').value.trim();
      if (!pesan) { $('#g-pesan').focus(); IDE.toast('Tulis pesan commit dulu'); return; }
      K.simpanSemua().then(function () {
        return api('/api/git/aksi', { aksi: 'commit', repo: D.repo, pesan: pesan, semua: semua, ubah: $('#g-ubah').checked });
      }).then(function (h) {
        S.gitPesan = '';
        IDE.toast((h.keluaran || 'Ter-commit').split('\n')[0]);
        K.muatBerkas();
        gambar(w);
      }).catch(function (e) {
        if (String(e.message) === 'identitas') lembarIdentitas(function () { commit(w, semua); });
        else K.gagal(e);
      });
    }

    /* ---------- lembar ---------- */
    function lembarBeda(w, i, apa) {
      var b = D.status.berkas[i], baru = apa === 'ubah' && b.y === '?';
      K.lembar(ekor(b.jalur) + (apa === 'siap' ? ' · ditahap' : ''), '<p class="catatan">Memuat beda…</p>');
      api('/api/git/aksi', { aksi: 'beda', repo: D.repo, jalur: [b.jalur], siap: apa === 'siap', baru: baru }).then(function (h) {
        var hapus = (apa === 'siap' ? b.x : b.y) === 'D';
        $('#lembar .isi').innerHTML = '<p class="catatan mono">' + esc(nama(b.jalur)) + '</p>' + gambarBeda(h.keluaran) +
          '<div class="deret">' + (hapus ? '' : '<button class="tombol" id="gb-buka">Buka berkas</button>') +
          (apa === 'siap' ? '<button class="tombol" id="gb-batal">Batal tahap</button>' : '<button class="tombol utama" id="gb-tahap">Tahap</button>') +
          (apa === 'ubah' && !baru ? '<button class="tombol bahaya" id="gb-buang">Buang perubahan</button>' : '') +
          (baru ? '<button class="tombol bahaya" id="gb-hapus-baru">Hapus berkas ini</button>' : '') + '</div>';
        if ($('#gb-buka')) $('#gb-buka').onclick = function () { K.tutupLembar(); K.buka(nama(b.jalur)); };
        if ($('#gb-tahap')) $('#gb-tahap').onclick = function () { K.tutupLembar(); aksi(w, 'tahap', [b.jalur]); };
        if ($('#gb-batal')) $('#gb-batal').onclick = function () { K.tutupLembar(); aksi(w, 'batal', [b.jalur]); };
        if ($('#gb-hapus-baru')) $('#gb-hapus-baru').onclick = function () {
          var t = this;
          if (t.getAttribute('data-yakin') !== '1') { t.setAttribute('data-yakin', '1'); t.textContent = 'Yakin? Berkas baru ini belum pernah di-commit'; return; }
          K.tutupLembar();
          aksi(w, 'hapus_baru', [b.jalur]).then(function () { K.muatBerkas(); });
        };
        if ($('#gb-buang')) $('#gb-buang').onclick = function () {
          var t = this;
          if (t.getAttribute('data-yakin') !== '1') { t.setAttribute('data-yakin', '1'); t.textContent = 'Yakin? Ketuk lagi untuk membuang'; return; }
          K.tutupLembar();
          aksi(w, 'buang', [b.jalur]).then(function () { K.segarkanTab(nama(b.jalur)); });
        };
      }).catch(function (e) { $('#lembar .isi').innerHTML = '<p class="catatan galat">' + esc(e.message) + '</p>'; });
    }
    function pilihRepo(judul) {
      var lain = (D.lain || []).filter(function (r) { return r !== D.repo; });
      return lain.length ? (judul === false ? '' : '<p class="catatan">Repo lain di folder berkas:</p>') + lain.map(function (r) {
        return '<button class="baris folder" data-g-repo="' + esc(r) + '">' + IDE.ikonFolder(r) + '<span class="nm"><b>' + esc(r) + '</b></span></button>';
      }).join('') : '';
    }
    function pasangPilihRepo(w) {
      U.$$('[data-g-repo]', w).forEach(function (b) {
        b.onclick = function () { S.atur.gitRepo = b.getAttribute('data-g-repo'); K.simpanAtur(); K.tutupLembar(); gambar($('#git-isi')); };
      });
    }
    function lembarRepo() {
      var asal = D && D.repo !== null && D.repo !== undefined && D.info ? (D.info.remote.filter(function (r) { return r.nama === 'origin'; })[0] || {}).url || '' : null;
      K.lembar('Repo git',
        (asal !== null ? '<p class="subjudul">Remote origin · ' + esc(D.repo || 'folder berkas') + '</p>' +
          '<input class="isian mono" id="gr-url" placeholder="https://github.com/nama/repo.git" value="' + esc(asal) + '" autocapitalize="off" autocorrect="off" spellcheck="false" inputmode="url">' +
          '<div class="deret"><button class="tombol utama" id="gr-simpan">Simpan remote</button><button class="tombol" id="gr-masuk">Masuk ke host</button></div>' +
          '<p class="catatan">Tarik, dorong, dan ambil memakai remote ini. Dorongan pertama sebuah cabang menautkannya ke origin.</p>' : '') +
        '<p class="subjudul">Repo lain</p>' + (pilihRepo(false) || '<p class="catatan">Tidak ada repo lain di folder berkas.</p>') +
        '<div class="deret"><button class="tombol" id="gr-ikut">Ikuti berkas yang dibuka</button><button class="tombol" id="gr-klon">' + ikon('unduh') + 'Klon repositori</button></div>' +
        '<p class="catatan">Bawaannya repo tempat berkas yang sedang dibuka berada.</p>');
      if ($('#gr-simpan')) $('#gr-simpan').onclick = function () {
        var url = $('#gr-url').value.trim();
        if (!url) { IDE.toast('Isi alamat remote-nya'); return; }
        api('/api/git/aksi', { aksi: 'remote', repo: D.repo, nama: 'origin', url: url }).then(function () { K.tutupLembar(); IDE.toast('Remote origin disimpan'); gambar($('#git-isi')); }).catch(K.gagal);
      };
      if ($('#gr-masuk')) $('#gr-masuk').onclick = function () { lembarMasuk(hostDari($('#gr-url').value)); };
      pasangPilihRepo($('#lembar'));
      $('#gr-ikut').onclick = function () { delete S.atur.gitRepo; K.simpanAtur(); K.tutupLembar(); gambar($('#git-isi')); };
      $('#gr-klon').onclick = lembarKlon;
    }
    function lembarKlon() {
      K.lembar('Klon repositori',
        '<input class="isian mono" id="gk-url" placeholder="https://github.com/nama/repo.git" autocapitalize="off" autocorrect="off" spellcheck="false" inputmode="url">' +
        '<input class="isian mono" id="gk-nama" placeholder="Nama folder" autocapitalize="off" autocorrect="off" spellcheck="false">' +
        '<div class="deret"><button class="tombol utama" id="gk-mulai">Klon</button></div>' +
        '<p class="catatan">Repo publik langsung bisa. Repo pribadi: <button class="tb-teks" id="gk-masuk">Masuk ke host</button> dulu dengan token.</p>');
      $('#gk-masuk').onclick = function () { var u = $('#gk-url').value, n = $('#gk-nama').value; lembarMasuk(hostDari(u), function () { lembarKlon(); $('#gk-url').value = u; $('#gk-nama').value = n; }); };
      $('#gk-url').oninput = function () {
        var m = /([^/:]+?)(\.git)?\/?$/.exec(this.value.trim());
        if (m && !$('#gk-nama').getAttribute('data-ubah')) $('#gk-nama').value = m[1];
      };
      $('#gk-nama').oninput = function () { this.setAttribute('data-ubah', '1'); };
      $('#gk-mulai').onclick = function () {
        var url = $('#gk-url').value.trim(), nm = $('#gk-nama').value.trim();
        if (!url || !nm) { IDE.toast('Isi alamat dan nama foldernya'); return; }
        jalankanLama('Klon ' + nm, { aksi: 'klon', url: url, nama: nm }, 'git clone', function () { S.atur.gitRepo = nm; K.simpanAtur(); K.muatBerkas(); });
      };
    }
    function hostDari(u) {
      var m = /^(?:https?:\/\/)?(?:[^@/]*@)?([^/:]+)/.exec(String(u || '').trim());
      return m && /\./.test(m[1]) ? m[1] : 'github.com';
    }
    /* Masuk lewat HTTPS dengan token: disimpan pembantu kredensial `store` git, jadi repo pribadi bisa diklon, ditarik,
       dan didorong tanpa terminal. Sandi akun GitHub tidak diterima git sejak 2021; yang dipakai token akses. */
    function lembarMasuk(host, lanjut) {
      K.lembar('Masuk ke host git',
        '<input class="isian mono" id="gm-host" placeholder="github.com" value="' + esc(host || 'github.com') + '" autocapitalize="off" autocorrect="off" spellcheck="false">' +
        '<input class="isian" id="gm-pengguna" placeholder="Nama pengguna" autocapitalize="off" autocorrect="off" spellcheck="false">' +
        '<input class="isian mono" id="gm-token" type="password" placeholder="Token akses" autocapitalize="off" autocorrect="off" spellcheck="false">' +
        '<div class="deret"><button class="tombol utama" id="gm-masuk">Masuk</button><button class="tombol" id="gm-keluar">Keluar dari host ini</button></div>' +
        '<p class="catatan">GitHub: Settings > Developer settings > Personal access tokens, izin repo (Contents: read and write). Token disimpan ' +
        'git di ~/.git-credentials perangkat ini sebagai teks polos; Keluar menghapusnya.</p>');
      $('#gm-masuk').onclick = function () {
        api('/api/git/aksi', { aksi: 'masuk', host: $('#gm-host').value, pengguna: $('#gm-pengguna').value, token: $('#gm-token').value })
          .then(function () { IDE.toast('Masuk ke ' + $('#gm-host').value.trim()); K.tutupLembar(); if (lanjut) lanjut(); }).catch(K.gagal);
      };
      $('#gm-keluar').onclick = function () {
        api('/api/git/aksi', { aksi: 'keluar', host: $('#gm-host').value }).then(function () { IDE.toast('Token untuk ' + $('#gm-host').value.trim() + ' dihapus'); }).catch(K.gagal);
      };
    }
    function lembarIdentitas(lanjut) {
      K.lembar('Penulis commit',
        '<p class="catatan">Nama dan surel ini tercatat di tiap commit (git config --global).</p>' +
        '<input class="isian" id="gi-nama" placeholder="Nama" autocapitalize="words">' +
        '<input class="isian" id="gi-surel" placeholder="surel@contoh.id" type="email" autocapitalize="off">' +
        '<div class="deret"><button class="tombol utama" id="gi-simpan">Simpan dan commit</button></div>');
      $('#gi-simpan').onclick = function () {
        api('/api/git/aksi', { aksi: 'identitas', repo: D.repo, nama: $('#gi-nama').value, surel: $('#gi-surel').value })
          .then(function () { K.tutupLembar(); D.identitas = { nama: $('#gi-nama').value }; lanjut(); }).catch(K.gagal);
      };
    }
    function lembarCabang() {
      K.lembar('Cabang', '<p class="catatan">Memuat cabang…</p>');
      api('/api/git/aksi', { aksi: 'cabang', repo: D.repo }).then(function (h) {
        $('#lembar .isi').innerHTML = h.keluaran.map(function (c) {
          return '<button class="baris folder" data-g-cb="' + esc(c) + '"' + (c === D.status.cabang ? ' aria-current="true"' : '') + '><span class="nm"><b class="mono">⎇ ' + esc(c) + '</b>' +
            (c === D.status.cabang ? '<span>cabang sekarang</span>' : '') + '</span></button>';
        }).join('') +
          '<input class="isian mono" id="gc-baru" placeholder="nama-cabang-baru" autocapitalize="off" autocorrect="off" spellcheck="false">' +
          '<div class="deret"><button class="tombol" id="gc-buat">Buat dan pindah</button></div>' +
          '<p class="catatan">Pindah cabang mengganti isi berkas di folder repo; simpan dulu yang sedang disunting.</p>';
        var pindah = function (c, baru) {
          K.simpanSemua().then(function () { return api('/api/git/aksi', { aksi: 'pindah', repo: D.repo, nama: c, baru: baru }); })
            .then(function () { K.tutupLembar(); IDE.toast('Di cabang ' + c); K.muatBerkas(); K.segarkanTab(); gambar($('#git-isi')); }).catch(K.gagal);
        };
        U.$$('#lembar [data-g-cb]').forEach(function (b) { b.onclick = function () { if (b.getAttribute('data-g-cb') !== D.status.cabang) pindah(b.getAttribute('data-g-cb'), false); }; });
        $('#gc-buat').onclick = function () { var n = $('#gc-baru').value.trim(); if (n) pindah(n, true); };
      }).catch(function (e) { $('#lembar .isi').innerHTML = '<p class="catatan galat">' + esc(e.message) + '</p>'; });
    }
    function lembarRiwayat() {
      K.lembar('Riwayat · ' + (D.repo || 'repo'), '<p class="catatan">Memuat riwayat…</p>');
      api('/api/git/aksi', { aksi: 'riwayat', repo: D.repo }).then(function (h) {
        $('#lembar .isi').innerHTML = h.keluaran.length ? h.keluaran.map(function (c) {
          return '<button class="baris" data-g-c="' + esc(c.id) + '"><span class="nm"><b>' + esc(c.pesan) + '</b><span><span class="mono">' + esc(c.id) + '</span> · ' + esc(c.penulis) + ' · ' + esc(c.kapan) + '</span></span></button>';
        }).join('') : '<p class="catatan">Belum ada commit.</p>';
        U.$$('#lembar [data-g-c]').forEach(function (b) {
          b.onclick = function () {
            var id = b.getAttribute('data-g-c');
            $('#lembar .isi').innerHTML = '<p class="catatan">Memuat ' + esc(id) + '…</p>';
            api('/api/git/aksi', { aksi: 'lihat', repo: D.repo, id: id }).then(function (x) {
              var t = x.keluaran, i = t.indexOf('\ndiff --git');
              var kepala = i < 0 ? t : t.slice(0, i), isi = i < 0 ? '' : t.slice(i + 1);
              $('#lembar .isi').innerHTML = '<pre class="bk-log">' + esc(kepala.trim()) + '</pre>' + (isi ? gambarBeda(isi) : '') +
                '<div class="deret"><button class="tombol" id="gh-kembali">Kembali ke riwayat</button></div>';
              $('#gh-kembali').onclick = lembarRiwayat;
            }).catch(K.gagal);
          };
        });
      }).catch(function (e) { $('#lembar .isi').innerHTML = '<p class="catatan galat">' + esc(e.message) + '</p>'; });
    }

    /* Tarik, dorong, ambil, klon, pasang: proses di pelayan, lognya dibaca tiap 800 md seperti Gradle di Bungkus. */
    function jalankanLama(judul, badan, ket, sesudah) {
      var log = '', id = -1;
      K.lembar(judul, '<div class="meter berjalan" id="gl-meter"><i></i></div><p class="catatan" id="gl-ket">' + esc(ket) + '</p><pre class="bk-log" id="gl-log"></pre>' +
        '<div class="deret"><button class="tombol" id="gl-henti">Hentikan</button></div>');
      $('#gl-henti').onclick = function () { if (id >= 0) api('/api/hentikan', { id: id }).catch(function () {}); };
      var tampil = function () { var p = $('#gl-log'); if (p) { p.textContent = log.replace(/\r(?!\n)/g, '\n').split('\n').slice(-300).join('\n'); p.scrollTop = p.scrollHeight; } };
      return K.simpanSemua().then(function () { return api('/api/git/mulai', badan); }).then(function (h) {
        id = h.id;
        return (function baca() {
          return api('/api/baca', { id: id, tunggu: 2000, kumpul: 250 }).then(function (b) {
            log += (b.keluaran || '') + (b.galat || '');
            tampil();
            /* Kemajuan dari baris terakhir `Receiving objects:  45%` / `Writing objects:` / `Resolving deltas:`. */
            var kemajuan = log.match(/(Receiving objects|Writing objects|Resolving deltas|Counting objects|Compressing objects|Unpacking objects):\s+(\d+)%/g);
            if (kemajuan && $('#gl-meter')) {
              var akhir = /(\w+ \w+):\s+(\d+)%/.exec(kemajuan[kemajuan.length - 1]);
              $('#gl-meter').classList.remove('berjalan'); $('#gl-meter').querySelector('i').style.width = akhir[2] + '%';
              $('#gl-ket').textContent = ket + ' · ' + ({ 'Receiving objects': 'mengunduh', 'Writing objects': 'mengirim', 'Resolving deltas': 'menyusun', 'Counting objects': 'menghitung', 'Compressing objects': 'memampatkan', 'Unpacking objects': 'membongkar' }[akhir[1]] || akhir[1]) + ' ' + akhir[2] + '%';
            }
            if (!b.selesai) return baca();
            var el = $('#lembar .isi');
            if (!el || !$('#gl-log')) return;
            el.querySelector('.meter').remove();
            $('#gl-henti').remove();
            /* Kegagalan yang sering, dengan jalan keluarnya sebagai tombol. */
            var masuk = /could not read Username|Authentication failed|terminal prompts disabled|Invalid username or (password|token)|returned error: 40[13]/.test(log);
            var kunci = /Permission denied \(publickey\)|Host key verification failed/.test(log);
            var tanpaRemote = /No configured push destination|does not appear to be a git repository|no tracking information/.test(log);
            var tolakDorong = /\[rejected\]|non-fast-forward|fetch first/.test(log);
            var kosong = /remote HEAD refers to nonexistent ref|You appear to have cloned an empty repository/.test(log);
            $('#gl-ket').innerHTML = b.sukses ? (kosong ? '<b>Selesai, tapi kosong.</b> Repo itu belum punya commit di cabang bawaannya; folder berisi .git saja.' : '<b>Selesai.</b>') :
              '<span class="galat">' + (masuk ? 'Repo ini butuh masuk (atau tokennya tidak berlaku).' :
                kunci ? 'Alamat SSH butuh kunci SSH di perangkat ini; pakai alamat HTTPS dan Masuk dengan token.' :
                tanpaRemote ? 'Repo ini belum punya remote (atau cabangnya belum tertaut).' :
                tolakDorong ? 'Ditolak: remote punya commit yang belum ada di sini. Tarik dulu, lalu dorong lagi.' :
                b.kode === 130 || b.kode === 143 || b.kode === -1 ? 'Dihentikan.' : 'Gagal (kode ' + b.kode + '); lognya di bawah.') + '</span>' +
              (masuk ? ' <button class="tb-teks" id="gl-masuk">Masuk ke host</button>' : tanpaRemote && D && D.repo !== null ? ' <button class="tb-teks" id="gl-remote">Atur remote</button>' :
                tolakDorong ? ' <button class="tb-teks" id="gl-tarik">Tarik sekarang</button>' : '');
            var ulang = function () { jalankanLama(judul, badan, ket, sesudah); };
            if ($('#gl-masuk')) $('#gl-masuk').onclick = function () { lembarMasuk(hostDari(badan.url || ((D && D.info && D.info.remote[0]) || {}).url), ulang); };
            if ($('#gl-remote')) $('#gl-remote').onclick = lembarRepo;
            if ($('#gl-tarik')) $('#gl-tarik').onclick = function () { jalankanLama('Tarik', { aksi: 'tarik', repo: D.repo }, 'git pull'); };
            if (b.sukses && sesudah) sesudah();
            if (b.sukses) { K.muatBerkas(); K.segarkanTab(); if ($('#git-isi')) gambar($('#git-isi')); }
            if (b.sukses && badan.aksi === 'pasang') { K.segarkanInfo().then(function () { if ($('#git-isi')) gambar($('#git-isi')); }); }
          });
        })();
      }).catch(function (e) { var k = $('#gl-ket'); if (k) k.innerHTML = '<span class="galat">' + esc(e.message || String(e)) + '</span>'; });
    }

    /* Beda satu berkas (relatif folder berkas) terhadap commit terakhir repo-nya; dipakai Asisten AI. */
    function bedaBerkas(namaBerkas) {
      var dir = namaBerkas.indexOf('/') > 0 ? namaBerkas.slice(0, namaBerkas.lastIndexOf('/')) : '';
      K.lembar(namaBerkas.split('/').pop(), '<p class="catatan">Memuat beda…</p>');
      api('/api/git?dir=' + encodeURIComponent(dir)).then(function (g) {
        if (g.repo === null || g.repo === undefined || !g.status || g.status.galat) {
          $('#lembar .isi').innerHTML = '<p class="catatan">Folder ini belum memakai git, jadi tidak ada versi pembanding. Mulai git dari sisi Git supaya ' +
            'perubahan AI berikutnya bisa dibandingkan dan dibatalkan.</p><div class="deret"><button class="tombol" id="gb-buka">Buka berkas</button></div>';
          $('#gb-buka').onclick = function () { K.tutupLembar(); K.buka(namaBerkas); };
          return;
        }
        var rel = g.repo ? namaBerkas.slice(g.repo.length + 1) : namaBerkas;
        var b = g.status.berkas.filter(function (x) { return x.jalur === rel; })[0];
        if (!b) { $('#lembar .isi').innerHTML = '<p class="catatan">Sama dengan commit terakhir.</p>'; return; }
        return api('/api/git/aksi', { aksi: 'beda', repo: g.repo, jalur: [rel], baru: b.y === '?' }).then(function (h) {
          $('#lembar .isi').innerHTML = '<p class="catatan mono">' + esc(namaBerkas) + '</p>' + gambarBeda(h.keluaran) +
            '<div class="deret"><button class="tombol" id="gb-buka">Buka berkas</button></div>';
          $('#gb-buka').onclick = function () { K.tutupLembar(); K.buka(namaBerkas); };
        });
      }).catch(function (e) { $('#lembar .isi').innerHTML = '<p class="catatan galat">' + esc(e.message || e) + '</p>'; });
    }

    return { gambar: gambar, bedaBerkas: bedaBerkas };
  };
})(window.IDE);
