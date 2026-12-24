/* JRG IDE — js/pekerja_sorot.js: sorotan SELURUH berkas besar di luar utas halaman (230 ms untuk 170 KB
   di laptop, jauh lebih lama di HP). Jawabannya baris HTML yang span-nya sudah ditutup per baris; sesudah jawaban
   pertama cuma bagian tengah yang berubah ({a, z, tengah}), bukan puluhan ribu baris tiap ketikan. */
self.window = self;
self.IDE = { util: { esc: function (s) { return String(s == null ? '' : s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;'); } } };
importScripts('sorot.js');
var lalu = { kunci: null, baris: null };
/* Nama untuk saran ketik (js/saran.js): sama dengan pemindaian di halaman, tanpa kata yang sedang diketik di `p`. */
function kumpulNama(teks, p) {
  var lihat = Object.create(null), semua = [], re = /[A-Za-z_$][\w$]*(?:::[A-Za-z_]\w*)*/g, m, n = 0;
  while ((m = re.exec(teks)) && n++ < 40000) {
    if (m.index <= p && m.index + m[0].length >= p) continue;
    if (m[0].length > 2 && !lihat[m[0]]) { lihat[m[0]] = 1; semua.push(m[0]); }
  }
  return semua;
}
self.onmessage = function (e) {
  var d = e.data;
  if (d.nama) { postMessage({ id: d.id, nama: kumpulNama(d.teks, d.p) }); return; }
  var baris = IDE.hl.barisSeimbang(IDE.hl.render(d.teks, d.lang)), l = lalu.kunci === d.kunci && !d.segar ? lalu.baris : null;
  lalu = { kunci: d.kunci, baris: baris };
  if (!l) { postMessage({ id: d.id, kunci: d.kunci, baris: baris }); return; }
  var n = Math.min(l.length, baris.length), a = 0, z = 0;
  while (a < n && l[a] === baris[a]) a++;
  while (z < n - a && l[l.length - 1 - z] === baris[baris.length - 1 - z]) z++;
  postMessage({ id: d.id, kunci: d.kunci, a: a, z: z, tengah: baris.slice(a, baris.length - z) });
};
