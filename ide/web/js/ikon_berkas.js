/* JRG IDE — js/ikon_berkas.js
   Ikon berwarna per jenis berkas dan folder (pohon berkas, cari, riwayat). Digambar sendiri, 24x24. */
(function () {
  'use strict';
  var IDE = window.IDE;
  function kotak(w, t, wt, uk) {
    return '<rect x="2.5" y="2.5" width="19" height="19" rx="3.5" fill="' + w + '"/>' + teks(t, wt, uk || 9, 20, 19.5, 'end');
  }
  function heks(w, t, uk) {
    return '<path d="M12 2l8.7 5v10L12 22l-8.7-5V7z" fill="' + w + '"/>' + teks(t, '#fff', uk || 10, 12, 15.6);
  }
  function teks(t, w, uk, x, y, jangkar) {
    return '<text x="' + (x || 12) + '" y="' + (y || 16) + '" fill="' + w + '" font-size="' + uk + '" text-anchor="' + (jangkar || 'middle') + '">' + t + '</text>';
  }
  function perisai(a, b, t) {
    return '<path d="M4 2.5h16l-1.5 16.5L12 21.5 5.5 19z" fill="' + a + '"/><path d="M12 4v16l5.2-1.7L18.5 4z" fill="' + b + '"/>' + teks(t, '#fff', 9, 12, 15.5);
  }
  function dok(w, t, uk) {
    return '<path d="M6 2.5h8.5L19.5 7.5V21a.5.5 0 01-.5.5H6a1 1 0 01-1-1v-17a1 1 0 011-1z" fill="' + w + '"/>' + teks(t, '#fff', uk, 12, 17.2);
  }
  var G = {
    lua: '<circle cx="10.5" cy="13.5" r="8.5" fill="#3D4FD1"/><circle cx="13.8" cy="10.2" r="2.7" fill="#fff"/><circle cx="20.3" cy="3.7" r="2.3" fill="#3D4FD1"/>',
    py: '<path d="M11.9 2.3C7.4 2.3 7.6 4.3 7.6 4.3v2.1H12V7H5.8S3 6.7 3 11.4s2.5 4.6 2.5 4.6H7v-2.2s-.1-2.6 2.5-2.6h4.3s2.4 0 2.4-2.3V4.8s.4-2.5-4.3-2.5z" fill="#3776AB"/>' +
      '<circle cx="9.6" cy="4.5" r=".85" fill="#fff"/>' +
      '<path d="M12.1 21.7c4.5 0 4.3-2 4.3-2v-2.1H12V17h6.2s2.8.3 2.8-4.4-2.5-4.6-2.5-4.6H17v2.2s.1 2.6-2.5 2.6h-4.3s-2.4 0-2.4 2.3v4.1s-.4 2.5 4.3 2.5z" fill="#FFD43B"/>' +
      '<circle cx="14.4" cy="19.5" r=".85" fill="#fff"/>',
    js: kotak('#F7DF1E', 'JS', '#1E1E1E'),
    ts: kotak('#3178C6', 'TS', '#fff'),
    html: perisai('#E44D26', '#F16529', '5'),
    css: perisai('#1572B6', '#33A9DC', '3'),
    scss: '<circle cx="12" cy="12" r="9.5" fill="#CF649A"/>' + teks('S', '#fff', 12, 12, 16.3),
    json: teks('{ }', '#F5C542', 11, 12, 15.8),
    md: '<rect x="2" y="5.5" width="20" height="13" rx="2.5" fill="none" stroke="#7FA7E8" stroke-width="1.8"/><path d="M5.5 15.5v-7l2.5 3 2.5-3v7M15.5 8.5v6.5M13 12.5l2.5 2.8 2.5-2.8" fill="none" stroke="#7FA7E8" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>',
    c: heks('#5C6BC0', 'C'),
    cpp: heks('#00599C', 'C++', 7),
    h: heks('#A074C4', 'H'),
    cs: heks('#68217A', 'C#', 8),
    rs: '<circle cx="12" cy="12" r="8.6" fill="none" stroke="#DEA584" stroke-width="2.6" stroke-dasharray="2.1 1.5"/><circle cx="12" cy="12" r="6.2" fill="#DEA584"/>' + teks('R', '#2B1D14', 9, 12, 15.2),
    go: teks('GO', '#00ADD8', 10, 12, 15.5),
    java: '<path d="M5.5 11h10.5v3.5a5.2 5.2 0 01-10.5 0z" fill="#E76F00"/><path d="M16 12h1.4a2 2 0 010 4H15" fill="none" stroke="#E76F00" stroke-width="1.6"/>' +
      '<path d="M8.8 9c-1.2-1.5 1.2-2.6 0-4.5M12.3 9c-1.2-1.5 1.2-2.6 0-4.5M4.5 21h13" fill="none" stroke="#5382A1" stroke-width="1.6" stroke-linecap="round"/>',
    kt: '<path d="M3 3h18L12 12l9 9H3z" fill="#7F52FF"/><path d="M3 3h9L3 12z" fill="#E44857"/>',
    php: '<ellipse cx="12" cy="12" rx="10.5" ry="6.5" fill="#777BB3"/>' + teks('php', '#fff', 7.5, 12, 14.6),
    rb: '<path d="M7 3.5h10l4.2 5.3L12 20.5 2.8 8.8z" fill="#CC342D"/><path d="M2.8 8.8h18.4M7 3.5l5 5.3 5-5.3M12 8.8v11.7" fill="none" stroke="#fff" stroke-opacity=".45" stroke-width="1"/>',
    sh: '<rect x="2.5" y="4" width="19" height="16" rx="3" fill="#2B3A2A"/><path d="M6.5 9l3.5 3-3.5 3M12 15.5h5.5" fill="none" stroke="#89E051" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>',
    sql: '<ellipse cx="12" cy="6" rx="7.5" ry="3" fill="#E9A23B"/><path d="M4.5 6v12c0 1.7 3.4 3 7.5 3s7.5-1.3 7.5-3V6c0 1.7-3.4 3-7.5 3S4.5 7.7 4.5 6z" fill="#C67F1C"/>' +
      '<path d="M4.5 12c0 1.7 3.4 3 7.5 3s7.5-1.3 7.5-3" fill="none" stroke="#E9A23B" stroke-width="1.2"/>',
    gambar: '<rect x="2.5" y="3.5" width="19" height="17" rx="3" fill="#26A69A"/><circle cx="8.5" cy="9" r="2" fill="#E0F2F1"/><path d="M3 18l5.5-5.5 3.5 3.5 3-3 6 6V18.5a2 2 0 01-2 2H5a2 2 0 01-2-2z" fill="#E0F2F1"/>',
    svg: '<rect x="2.5" y="3.5" width="19" height="17" rx="3" fill="#F4A12A"/><path d="M6 16c3-9 9-9 12 0" fill="none" stroke="#fff" stroke-width="2"/><circle cx="6" cy="16" r="1.6" fill="#fff"/><circle cx="18" cy="16" r="1.6" fill="#fff"/>',
    suara: '<path d="M9 17.5V5l11-2v12.5" fill="none" stroke="#EF5350" stroke-width="2"/><circle cx="6.5" cy="17.5" r="3" fill="#EF5350"/><circle cx="17.5" cy="15.5" r="3" fill="#EF5350"/>',
    video: '<rect x="2.5" y="5" width="14" height="14" rx="2.5" fill="#EC407A"/><path d="M16.5 10l5-3v10l-5-3z" fill="#EC407A"/>',
    arsip: '<rect x="4" y="2.5" width="16" height="19" rx="2.5" fill="#B5A642"/><path d="M12 2.5v2h-1.6v2H12v2h-1.6v2H12v2" fill="none" stroke="#3B3514" stroke-width="1.6"/><rect x="10" y="13" width="4" height="5" rx="1" fill="#3B3514"/>',
    apk: '<path d="M4 16a8 8 0 0116 0z" fill="#3DDC84"/><circle cx="9" cy="12.6" r="1" fill="#1B2A1F"/><circle cx="15" cy="12.6" r="1" fill="#1B2A1F"/><path d="M7 7.5l1.6 2.6M17 7.5l-1.6 2.6" stroke="#3DDC84" stroke-width="1.6" stroke-linecap="round"/><rect x="4" y="17" width="16" height="3.5" rx="1.2" fill="#3DDC84"/>',
    pdf: '<path d="M6 2.5h8.5L19.5 7.5V21a.5.5 0 01-.5.5H6a1 1 0 01-1-1v-17a1 1 0 011-1z" fill="#E53935"/>' + teks('PDF', '#fff', 6.5, 12, 17),
    atur: '<path d="M12 8.6a3.4 3.4 0 100 6.8 3.4 3.4 0 000-6.8z" fill="none" stroke="#9AA4B2" stroke-width="2"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1" stroke="#9AA4B2" stroke-width="2.2" stroke-linecap="round"/>',
    wasm: kotak('#654FF0', 'WA', '#fff'),
    xml: teks('&lt;/&gt;', '#E37933', 9, 12, 15.5),
    teks: '<path d="M6 2.5h8.5L19.5 7.5V21a.5.5 0 01-.5.5H6a1 1 0 01-1-1v-17a1 1 0 011-1z" fill="#8A94A3"/><path d="M8 11h8M8 14h8M8 17h5" stroke="#fff" stroke-width="1.4" stroke-linecap="round"/>',
    tabel: '<rect x="3" y="4" width="18" height="16" rx="2.5" fill="#43A047"/><path d="M3 9.5h18M3 14.7h18M9 4v16M15 4v16" stroke="#E8F5E9" stroke-width="1.2"/>',
    dart: '<path d="M5 9l7-7 7 3v9l-7 7-7-3z" fill="#0175C2"/><path d="M5 9l9 9 5-4" fill="#13B9FD"/>',
    swift: '<rect x="2.5" y="2.5" width="19" height="19" rx="5" fill="#F05138"/><path d="M6 12c3 3 7 4 10 2-1 2.5-5 4-8.5 2M8 7c2 2.5 4.5 4.5 7.5 6 1-3-1-6-3.5-8" fill="none" stroke="#fff" stroke-width="1.6" stroke-linecap="round"/>',
    r: '<ellipse cx="11" cy="11" rx="9" ry="6.5" fill="#9DA1A8"/>' + teks('R', '#276DC3', 12, 13, 19),
    zig: teks('Z', '#F7A41D', 15, 12, 17.5),
    hs: teks('λ', '#A88BE8', 16, 12, 17.5),
    ex: '<path d="M12 2.5c4 5 6.5 9 6.5 12.5a6.5 6.5 0 01-13 0C5.5 11.5 8 7.5 12 2.5z" fill="#7B4E99"/>',
    vue: '<path d="M2 4h4l6 10 6-10h4L12 21z" fill="#41B883"/><path d="M6 4h3l3 5 3-5h3l-6 10z" fill="#35495E"/>',
    git: '<path d="M12 2.2l9.8 9.8-9.8 9.8L2.2 12z" fill="#F05032"/><path d="M9 7.5l3 3m0 0v6m0-6l3 3" fill="none" stroke="#fff" stroke-width="1.5" stroke-linecap="round"/><circle cx="12" cy="16.8" r="1.3" fill="#fff"/><circle cx="15" cy="13.5" r="1.3" fill="#fff"/>',
    kunci: '<rect x="5" y="10.5" width="14" height="10.5" rx="2" fill="#C9A227"/><path d="M8 10.5V8a4 4 0 018 0v2.5" fill="none" stroke="#C9A227" stroke-width="2"/>',
    coffee: '<path d="M4.5 9h12.5v4.5a5.5 5.5 0 01-5.5 5.5h-1.5a5.5 5.5 0 01-5.5-5.5z" fill="#8D6E4F"/><path d="M17 10.5h1.3a2.3 2.3 0 010 4.6h-1.6" fill="none" stroke="#8D6E4F" stroke-width="1.7"/>' +
      '<ellipse cx="10.75" cy="9" rx="6.25" ry="1.7" fill="#D7B58A"/><path d="M8.5 5.8c-1-1.2 1-2 0-3.3M12.8 5.8c-1-1.2 1-2 0-3.3" fill="none" stroke="#B9A58C" stroke-width="1.4" stroke-linecap="round"/>',
    scm: '<circle cx="12" cy="12" r="9.5" fill="#B3262B"/>' + teks('λ', '#fff', 14, 12, 16.8),
    prolog: '<path d="M4.5 9L3.8 3.2 8.5 5.5a9 9 0 017 0l4.7-2.3L19.5 9a7.8 7.8 0 01-7.5 11.5A7.8 7.8 0 014.5 9z" fill="#E08A2E"/><circle cx="8.8" cy="11" r="2.8" fill="#fff"/><circle cx="15.2" cy="11" r="2.8" fill="#fff"/>' +
      '<circle cx="8.8" cy="11" r="1.2" fill="#2B1D14"/><circle cx="15.2" cy="11" r="1.2" fill="#2B1D14"/><path d="M12 13.2l1.4 1.9L12 16.8l-1.4-1.7z" fill="#7A3E0C"/>',
    perl: heks('#39457E', 'PL', 8),
    asm: '<rect x="5" y="5" width="14" height="14" rx="2" fill="#6E7F8D"/><path d="M8.5 2.5V5M12 2.5V5M15.5 2.5V5M8.5 19v2.5M12 19v2.5M15.5 19v2.5M2.5 8.5H5M2.5 12H5M2.5 15.5H5M19 8.5h2.5M19 12h2.5M19 15.5h2.5" stroke="#A9B7C2" stroke-width="1.5"/>' + teks('01', '#fff', 7.5, 12, 14.8),
    fortran: kotak('#734F96', 'F', '#fff', 13),
    julia: '<circle cx="12" cy="7" r="4.3" fill="#389826"/><circle cx="6.8" cy="16" r="4.3" fill="#CB3C33"/><circle cx="17.2" cy="16" r="4.3" fill="#9558B2"/>',
    clj: '<circle cx="12" cy="12" r="9.5" fill="#5881D8"/><path d="M12 2.5a9.5 9.5 0 010 19 4.75 4.75 0 010-9.5 4.75 4.75 0 000-9.5z" fill="#8FB5FE"/>',
    erl: kotak('#A90533', 'E', '#fff', 13),
    nim: '<path d="M2.5 8l3.5 2 3-4 3 3 3-3 3 4 3.5-2-2 8.5a12 12 0 01-15 0z" fill="#F3D400"/>',
    svelte: '<rect x="2.5" y="2.5" width="19" height="19" rx="5" fill="#FF3E00"/>' + teks('S', '#fff', 13, 12, 16.6),
    skema: '<path d="M12 3l7.8 4.5v9L12 21l-7.8-4.5v-9z" fill="none" stroke="#E535AB" stroke-width="1.5"/><g fill="#E535AB"><circle cx="12" cy="3.5" r="1.8"/><circle cx="19.5" cy="7.7" r="1.8"/><circle cx="19.5" cy="16.3" r="1.8"/><circle cx="12" cy="20.5" r="1.8"/><circle cx="4.5" cy="16.3" r="1.8"/><circle cx="4.5" cy="7.7" r="1.8"/></g>',
    beda: '<rect x="3" y="3" width="18" height="18" rx="3" fill="#455A64"/><path d="M12 6v6M9 9h6" stroke="#7CE3A8" stroke-width="2" stroke-linecap="round"/><path d="M9 16.5h6" stroke="#FF7586" stroke-width="2" stroke-linecap="round"/>',
    biner: '<rect x="3" y="3" width="18" height="18" rx="3" fill="#546E7A"/><circle cx="12" cy="12" r="3.2" fill="none" stroke="#fff" stroke-width="1.8"/><path d="M12 6v2.5M12 15.5V18M6 12h2.5M15.5 12H18" stroke="#fff" stroke-width="1.8" stroke-linecap="round"/>',
    doc: dok('#2B6CC4', 'W', 9), xls: dok('#1E8E4E', 'X', 9), ppt: dok('#D35230', 'P', 9),
    font: teks('Aa', '#E57373', 11, 12, 16),
    docker: '<path d="M2.5 12h17c.6-1 2-1.5 3-1-.5 4-4 8-10.5 8C6 19 3 16 2.5 12z" fill="#2496ED"/><path d="M5 9h3v2.5H5zM8.6 9h3v2.5h-3zM12.2 9h3v2.5h-3zM8.6 6h3v2.5h-3zM12.2 6h3v2.5h-3z" fill="#2496ED"/>'
  };
  var EKST = {
    lua: 'lua', py: 'py', pyw: 'py', pyi: 'py', ipynb: 'py', js: 'js', mjs: 'js', cjs: 'js', jsx: 'js', ts: 'ts', tsx: 'ts', mts: 'ts',
    html: 'html', htm: 'html', xhtml: 'html', css: 'css', scss: 'scss', sass: 'scss', less: 'css', json: 'json', jsonc: 'json', json5: 'json',
    md: 'md', markdown: 'md', c: 'c', cpp: 'cpp', cc: 'cpp', cxx: 'cpp', 'c++': 'cpp', h: 'h', hpp: 'h', hh: 'h', hxx: 'h', cs: 'cs',
    rs: 'rs', go: 'go', java: 'java', class: 'java', jar: 'java', kt: 'kt', kts: 'kt', php: 'php', rb: 'rb', sh: 'sh', bash: 'sh', zsh: 'sh',
    fish: 'sh', bat: 'sh', cmd: 'sh', ps1: 'sh', sql: 'sql', db: 'sql', sqlite: 'sql', sqlite3: 'sql',
    png: 'gambar', jpg: 'gambar', jpeg: 'gambar', gif: 'gambar', webp: 'gambar', bmp: 'gambar', ico: 'gambar', avif: 'gambar', svg: 'svg',
    mp3: 'suara', wav: 'suara', ogg: 'suara', flac: 'suara', m4a: 'suara', opus: 'suara', mp4: 'video', webm: 'video', mkv: 'video', mov: 'video',
    zip: 'arsip', tar: 'arsip', gz: 'arsip', tgz: 'arsip', xz: 'arsip', bz2: 'arsip', '7z': 'arsip', rar: 'arsip', zst: 'arsip',
    apk: 'apk', aab: 'apk', pdf: 'pdf', toml: 'atur', yaml: 'atur', yml: 'atur', ini: 'atur', conf: 'atur', cfg: 'atur', env: 'atur', properties: 'atur',
    wasm: 'wasm', wat: 'wasm', xml: 'xml', txt: 'teks', log: 'teks', csv: 'tabel', tsv: 'tabel', dart: 'dart', swift: 'swift', r: 'r',
    zig: 'zig', hs: 'hs', ex: 'ex', exs: 'ex', vue: 'vue', lock: 'kunci', ttf: 'font', otf: 'font', woff: 'font', woff2: 'font', s: 'asm', asm: 'asm', nasm: 'asm',
    coffee: 'coffee', scm: 'scm', ss: 'scm', rkt: 'scm', lisp: 'scm', el: 'scm', pl: 'prolog', prolog: 'prolog', pm: 'perl', f: 'fortran', f90: 'fortran', f95: 'fortran', f03: 'fortran',
    jl: 'julia', clj: 'clj', cljs: 'clj', edn: 'clj', erl: 'erl', nim: 'nim', svelte: 'svelte', graphql: 'skema', gql: 'skema', proto: 'skema',
    diff: 'beda', patch: 'beda', exe: 'biner', dll: 'biner', so: 'biner', dylib: 'biner', a: 'biner', o: 'biner', bin: 'biner',
    doc: 'doc', docx: 'doc', odt: 'doc', rtf: 'doc', xls: 'xls', xlsx: 'xls', ods: 'xls', ppt: 'ppt', pptx: 'ppt', odp: 'ppt', gradle: 'atur', keystore: 'kunci', jks: 'kunci', pem: 'kunci'
  };
  var NAMA = { dockerfile: 'docker', makefile: 'atur', 'cmakelists.txt': 'atur', '.gitignore': 'git', '.gitattributes': 'git', '.gitmodules': 'git',
    'cargo.lock': 'kunci', 'package.json': 'js', 'license': 'teks', readme: 'md' };
  function svg(isi, kelas) {
    return '<svg class="ik ikb' + (kelas ? ' ' + kelas : '') + '" viewBox="0 0 24 24" aria-hidden="true">' + isi + '</svg>';
  }
  /* Berkas bernama `constructor` tidak boleh mengenai milik Object. */
  function ambil(t, k) { return Object.prototype.hasOwnProperty.call(t, k) ? t[k] : ''; }
  /* `nama`: nama atau jalur berkas. Jenis yang tidak dikenal memakai ikon garis biasa. */
  IDE.ikonBerkas = function (nama) {
    var dasar = String(nama || '').split('/').pop(), kecil = dasar.toLowerCase(), m = /\.([a-z0-9+]+)$/.exec(kecil), e = m ? m[1] : '';
    /* Dua logo milik JRG, sama dengan yang dipasang pemasang JRG di pengelola berkas komputer. */
    if (e === 'jrg') return '<img class="ik ik-jrg" src="/web/aset/berkas-jrg.svg" alt="">';
    if (kecil === 'jrgm.toml') return '<img class="ik ik-jrg" src="/web/aset/berkas-jrgm-toml.svg" alt="">';
    var k = ambil(NAMA, kecil) || ambil(NAMA, kecil.replace(/\.[a-z0-9]+$/, '')) || ambil(EKST, e);
    return k ? svg(G[k]) : IDE.ikon('berkas');
  };
  var WARNA_FOLDER = [
    [/^(src|sumber|lib|pkg|kode|source)$/, '#5B8DEF'], [/^(web|www|public|static|html|halaman)$/, '#26C6DA'],
    [/^(aset|assets|img|images|gambar|media|res|ikon|icons)$/, '#26A69A'], [/^(uji|test|tests|spec|__tests__)$/, '#7CB342'],
    [/^(contoh|examples?|demo|sampel)$/, '#FFB300'], [/^(docs?|dokumentasi|panduan)$/, '#AB7DF6'],
    [/^(target|build|dist|out|bin|\.bangun)$/, '#E57373'], [/^(node_modules|vendor|\.git|\.venv|venv|__pycache__)$/, '#78838F'],
    [/^(js|scripts?)$/, '#E6C619'], [/^(css|styles?)$/, '#42A5F5'], [/^(linux|android|varian)$/, '#3DDC84']
  ];
  IDE.ikonFolder = function (nama) {
    var n = String(nama || '').split('/').pop().toLowerCase(), w = '';
    for (var i = 0; i < WARNA_FOLDER.length && !w; i++) if (WARNA_FOLDER[i][0].test(n)) w = WARNA_FOLDER[i][1];
    if (!w) return svg('<path d="M2.5 6.5a2 2 0 012-2h5l2 2.2h8a2 2 0 012 2V18a2 2 0 01-2 2h-15a2 2 0 01-2-2z" fill="currentColor" opacity=".9"/>', 'ikf');
    return svg('<path d="M2.5 6.5a2 2 0 012-2h5l2 2.2h8a2 2 0 012 2V18a2 2 0 01-2 2h-15a2 2 0 01-2-2z" fill="' + w + '"/>' +
      '<path d="M2.5 9.5h19" stroke="#000" stroke-opacity=".18" stroke-width="1"/>');
  };
})();
