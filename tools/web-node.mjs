// Runs the browser version without a browser: no pictures (graphics calls are ignored), no sound. node tools/web-node.mjs [seconds]
import fs from 'node:fs'; import { createRequire } from 'node:module'; import path from 'node:path';
import { makeService } from '../web/site/service.js';
const dir = path.resolve(import.meta.dirname, '../build/web/site'), require = createRequire(import.meta.url); let M; const saves = new Map(), enc = new TextEncoder();
const os = {
  file: async (p) => process.env.FILES && console.log('file', p, fs.existsSync(`${dir}/${p}`) ? fs.statSync(`${dir}/${p}`).size : 0) || fs.existsSync(`${dir}/${p}`) ? [0, new Uint8Array(fs.readFileSync(`${dir}/${p}`))] : [404, null],
  saves: async () => [0, enc.encode([...saves].map(([k, v]) => `${k}\t${v.length}\t1700000000\n`).join(''))],
  load: async (p) => saves.has(p) ? [0, saves.get(p)] : [1, null], save: async (p, b) => { saves.set(p, b); console.log('saved', p, b.length); return [0, null]; }, delete: async (p) => { saves.delete(p); return [0, null]; },
  http: async (a) => { console.log('request', a); return [-1, null]; }, paste: async () => [1, null], copy: async () => [0, null], open: async (u) => { console.log('open', u); return [0, null]; }, text: async (a) => { console.log('text', a); return [1, null]; }, spec: async () => process.env.SPEC ? [0, new Uint8Array(fs.readFileSync(process.env.SPEC))] : [1, null], out: async (_, b) => { fs.appendFileSync(process.env.OUT, b); return [0, null]; }, sound: async () => [0, null], ended: async () => { process.exit(0); },
};
if (process.env.OUT) fs.writeFileSync(process.env.OUT, '');
const gd = { service: makeService(() => M, os), fatal: (s) => { console.log('FATAL', s, 'memory', M.HEAPU8.length / 1048576); setTimeout(() => process.exit(3), 300); }, keyboard() {}, size: () => (process.env.SIZE || '1280x720').split('x').map(Number) };
const opt = { gd, canvas: { id: 'canvas', transferControlToOffscreen: () => new MessageChannel().port1 }, noExitRuntime: true, print: console.log, printErr: console.log }; M = opt;
require(`${dir}/gd.js`)(opt).then((m) => { M = m; }); if (process.env.WAV) { const parts = []; let at = -1; const t = setInterval(() => { if (!M._gdw_ring) return; const r = M._gdw_ring() >> 2, w = Atomics.load(M.HEAPU32, r + 1); if (at < 0) { at = w; return; } for (; at != w; at = (at + 1) >>> 0) { const p = r + 4 + (at & 16383) * 2; parts.push(M.HEAPF32[p], M.HEAPF32[p + 1]); } }, 20); process.on('exit', () => fs.writeFileSync(process.env.WAV, new Uint8Array(new Float32Array(parts).buffer))); }
setTimeout(() => { const s = M._gdw_stats() >> 2; console.log('stats', [...M.HEAPF32.slice(s, s + 6)]); console.log('time is up'); process.exit(0); }, 1000 * (process.argv[2] || 20));
