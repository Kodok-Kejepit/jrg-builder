// Dibuat jrgc --emit-wasm. Pakai: node --stack-size=3000 <program>.wasm.mjs [argumen...]
import fs from 'node:fs';
import process from 'node:process';
import { fileURLToPath } from 'node:url';
import { WASI } from 'node:wasi';
const wasm = fileURLToPath(import.meta.url).replace(/\.mjs$/, '');
const wasi = new WASI({ version: 'preview1', args: [wasm, ...process.argv.slice(2)], env: process.env,
  preopens: { '/': '/' }, returnOnExit: true });
const mod = await WebAssembly.compile(fs.readFileSync(wasm));
let ex;
const inst = await WebAssembly.instantiate(mod, { wasi_snapshot_preview1: wasi.wasiImport,
  jrg: { batas_stack: (atas, bawah) => ex.__set_stack_limits(atas, bawah) },
  env: { jrg_stack_luap: () => { ex.__set_stack_limits(0xffffffff, 0); ex.jrg_wasm_stack_habis(); } } });
ex = inst.exports;
ex.__set_stack_limits(0xffffffff, 0);
let kode;
try { kode = wasi.start(inst); } catch (e) {
  // Stack V8 habis lebih dulu: dilaporkan lewat jalur yang sama dengan stack bayangan yang habis.
  if (!(e instanceof RangeError)) throw e;
  kode = 1;
  try { ex.__set_stack_limits(0xffffffff, 0); ex.jrg_wasm_stack_habis(); } catch (k) { if (typeof k !== 'symbol') throw e; }
}
process.exitCode = kode;
