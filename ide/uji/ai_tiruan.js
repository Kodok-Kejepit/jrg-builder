// ide/uji/ai_tiruan.js — penyedia tiruan kompatibel OpenAI untuk menguji Asisten AI tanpa kunci: node ai_tiruan.js <port>.
// Skenario agen: baca berkas, tandai baris yang salah dan usulkan perbaikannya, lalu ringkas. Menjawab CORS seperti
// penyedia yang bisa dipanggil dari halaman.
'use strict';
const http = require('http');
const port = +process.argv[2] || 48990;
const CORS = { 'Access-Control-Allow-Origin': '*', 'Access-Control-Allow-Headers': 'content-type, authorization', 'Access-Control-Allow-Methods': 'POST, OPTIONS' };
const panggil = (id, nama, arg) => ({ id, type: 'function', function: { name: nama, arguments: JSON.stringify(arg) } });
http.createServer((req, res) => {
  if (req.method === 'OPTIONS') { res.writeHead(204, CORS); res.end(); return; }
  let badan = '';
  req.on('data', (d) => { badan += d; });
  req.on('end', () => {
    let d = {};
    try { d = JSON.parse(badan); } catch (e) { /* badan rusak: dijawab pesan biasa */ }
    const pesan = d.messages || [], alat = pesan.filter((m) => m.role === 'tool').length;
    const sistem = (pesan[0] && pesan[0].content) || '';
    const berkas = (/Berkas yang sedang dibuka: (\S+)/.exec(sistem) || [])[1] || 'aiapp/hitung.py';
    let m;
    if (!d.tools) m = { role: 'assistant', content: 'Tanpa alat. Contoh:\n```py\nprint(1)\n```' };
    else if (alat === 0) m = { role: 'assistant', content: null, tool_calls: [panggil('c1', 'baca_berkas', { jalur: berkas })] };
    else if (alat === 1) m = { role: 'assistant', content: 'Baris 2 mengurangi, padahal namanya tambah.', tool_calls: [
      panggil('c2', 'tandai_masalah', { masalah: [{ jalur: berkas, baris: 2, pesan: 'mengurangi, harusnya menjumlah', jenis: 'galat' }] }),
      panggil('c3', 'tulis_berkas', { jalur: berkas, isi: 'def tambah(a, b):\n    return a + b\n', alasan: 'operator - diganti +' })] };
    else m = { role: 'assistant', content: 'Selesai: ' + pesan.filter((x) => x.role === 'tool').map((x) => x.content.split('\n')[0]).slice(-2).join('; ') };
    res.writeHead(200, Object.assign({ 'Content-Type': 'application/json' }, CORS));
    res.end(JSON.stringify({ id: 'tiruan', object: 'chat.completion', model: d.model || 'tiruan', choices: [{ index: 0, message: m, finish_reason: m.tool_calls ? 'tool_calls' : 'stop' }] }));
  });
}).listen(port, '127.0.0.1');
