// The page: canvas, input, storage, sound output. Everything about the game itself is in the Rust runtime (web/src).
import { makeService } from './service.js';
import { makeAssetCache } from './asset-cache.js';
import { startupFiles, shouldPrefetch } from './prefetch.js';
import { PRESETS, AUTO_CAPS, nextAutoCap, readPreferences, savePreferences, readLineOverride, renderBounds } from './preferences.js';
const $ = (i) => document.getElementById(i), canvas = $('canvas'), field = $('field'), q = new URLSearchParams(location.search);
const settings = $('settings'), storage = () => window.localStorage;
const prefs = readPreferences(storage);
let linesOverride = readLineOverride(q.get('lines')), statsOverride = q.has('stats');
const say = (t) => { if ($('say').textContent !== t) $('say').textContent = t; };
const bar = (f) => {
  const meter = $('line');
  if (f === null) { meter.removeAttribute('aria-valuenow'); meter.firstElementChild.style.width = ''; return; }
  const value = Math.max(0, Math.min(100, Math.round(f * 100)));
  if (meter.getAttribute('aria-valuenow') === String(value)) return;
  meter.setAttribute('aria-valuenow', value); meter.firstElementChild.style.width = `${value}%`;
};
let M = null, ready = false, poll = 0; const V = '', SIZE = 47e6; // written by tools/site: version and unpacked size of the program

// ---- size: as many dots as the screen has, except where the graphics chip or the memory is weak ----
// light: little memory or few cores (cheap phone, Chromebook). phone: other touch devices. full: computers, Macs always (some browsers give false numbers to protect privacy). ?device= tries one out.
const DEVICE = ['light', 'phone', 'full'].includes(q.get('device')) ? q.get('device') : /Macintosh/.test(navigator.userAgent) && !matchMedia('(pointer: coarse)').matches ? 'full' : (navigator.deviceMemory ?? 8) <= 4 || (navigator.hardwareConcurrency || 8) <= 4 ? 'light' : matchMedia('(pointer: coarse)').matches ? 'phone' : 'full';
// Lines after the picture proved too slow here; forgotten after a week, so that one bad evening does not blur the game for ever.
const slower = (() => {
  try {
    const [n, t] = JSON.parse(storage().slower);
    return Date.now() - t < 7 * 864e5 ? readLineOverride(n) : 0;
  } catch { return 0; }
})();
function size() {
  const cap = linesOverride || PRESETS[prefs.graphics] || Math.min(slower || Infinity, AUTO_CAPS[DEVICE]);
  return renderBounds(innerWidth, innerHeight, devicePixelRatio || 1, cap);
}
let dots = size();
const showRenderTarget = () => { $('render-target').textContent = `Render target: ${dots[0]} × ${dots[1]}`; };
showRenderTarget();
/** A graphics chip that cannot keep up although the game itself is quick enough: fewer dots from the next start on. About 30 pictures is not weakness: browsers do that to save power. */
let slow = 0, seen = 0; function weak(s) {
  if (!ready || document.hidden || settings.open || !document.hasFocus() || prefs.graphics !== 'auto' || linesOverride || s[5] == seen) return; seen = s[5]; slow = s[0] > 5 && s[0] < 45 && !(s[0] > 27 && s[0] < 33) && s[1] < 11 ? slow + 1 : Math.max(0, slow - 1);
  if (slow === 60) {
    const next = nextAutoCap(Math.min(...dots));
    if (next) try { storage().slower = JSON.stringify([next, Date.now()]); } catch {}
  }
}

// ---- storage ----
const db = new Promise((ok, no) => { const r = indexedDB.open('gd', 1); r.onupgradeneeded = () => { r.result.createObjectStore('data'); r.result.createObjectStore('list'); }; r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
const tx = async (mode, f) => { const d = await db; return new Promise((ok, no) => { const t = d.transaction(['data', 'list'], mode, { durability: 'strict' }); let r = f(t.objectStore('data'), t.objectStore('list')); t.oncomplete = () => ok(r?.result); t.onerror = t.onabort = () => no(t.error); }); };
navigator.storage?.persist?.().catch(() => {});
async function list() { const d = await db; return new Promise((ok, no) => { const o = []; const c = d.transaction('list').objectStore('list').openCursor(); c.onsuccess = () => { const x = c.result; if (!x) return ok(o); o.push(`${x.key}\t${x.value[0]}\t${x.value[1]}`); x.continue(); }; c.onerror = () => no(c.error); }); }

// ---- files ----
const enc = new TextEncoder(), requests = new AbortController(); let got = 0, all = 0;
async function load(p, priority = 'auto') {
  for (let k = 0; ; k++) {
    try {
      const r = await fetch(p.split('/').map(encodeURIComponent).join('/') + (p.startsWith('Resources/') ? '' : V), { priority, signal: requests.signal }); if (r.status == 401 || r.status == 403) { fatal(accessExpired); return [r.status, null]; } if (!r.ok) return [r.status, null];
      return [0, new Uint8Array(await r.arrayBuffer())];
    } catch (e) { if (requests.signal.aborted || k >= 5) throw e; await new Promise((f) => setTimeout(f, 400 << k)); }
  }
}
const accessExpired = 'This browser no longer has access. Reopen the private game link and sign in again if asked.';
let requestFile = load;
const assetBudget = q.has('nocache') ? 0 : ({ light: 16, phone: 24, full: 32 }[DEVICE] * 1048576);
const os = {
  file: makeAssetCache(path => requestFile(path), assetBudget),
  saves: async () => [0, enc.encode((await list()).join('\n'))],
  load: async (p) => { const d = await tx('readonly', (a) => a.get(p)); return d ? [0, new Uint8Array(d)] : [1, null]; },
  save: async (p, b) => { await tx('readwrite', (a, l) => { a.put(b, p); l.put([b.length, Date.now() / 1000 | 0], p); }); return [0, null]; },
  delete: async (p) => { await tx('readwrite', (a, l) => { a.delete(p); l.delete(p); }); return [0, null]; },
  http: async (a, body) => { const [m, u] = [a.slice(0, a.indexOf(' ')), a.slice(a.indexOf(' ') + 1)]; if (/^https?:\/\/www\.google\.com/.test(u)) return navigator.onLine ? [200, enc.encode('ok')] : [-1, null]; // the game only asks whether there is a network
    const r = await fetch(`relay?u=${encodeURIComponent(u)}`, m == 'GET' ? {} : { method: 'POST', body, headers: { 'content-type': 'application/x-www-form-urlencoded' } }); return [r.status, new Uint8Array(await r.arrayBuffer())]; },
  text: async (a, b) => [0, drawText(a, new TextDecoder().decode(b))],
  paste: async () => { try { return [0, enc.encode(await navigator.clipboard.readText())]; } catch { return [1, null]; } },
  copy: async (_, b) => { try { await navigator.clipboard.writeText(new TextDecoder().decode(b)); } catch { } return [0, null]; },
  open: async (u) => { if (/^https?:/.test(u)) window.open(u, '_blank', 'noopener'); return [0, null]; },
  sound: async () => { wantSound = true; startSound(); return [0, null]; },
  spec: async () => q.has('spec') ? [0, enc.encode(q.get('spec').replaceAll(';', '\n').replaceAll(':', ' '))] : [1, null], out: async () => [0, null],
  ended: async () => { releaseInputs(); ready = false; dead = true; requests.abort(); clearInterval(poll); soundState(); $('cover').hidden = false; $('line').hidden = true; $('retry').hidden = false; $('cover-tip').hidden = true; say('The game has ended. Reload to play again.'); return [0, null]; },
};
// ---- text the game has no picture font for: answer is width, height (4 bytes each), then the dots ----
function drawText(a, t) {
  let [w, h, align, size, font] = a.split('|'); w = +w; h = +h; align = +align; size = +size; const c = new OffscreenCanvas(1, 1), f = `${size}px ${/bold/i.test(font) ? 'bold ' : ''}"${font.replace(/["\\]|\.\w+$/g, '')}", system-ui, sans-serif`.replace(/^(\S+) (bold )/, '$2$1 '), m = c.getContext('2d'); m.font = f;
  const lines = []; for (const p of t.split('\n')) { let l = ''; for (const x of p.split(/(?<= )/)) { if (w && l && m.measureText((l + x).trimEnd()).width > w) { lines.push(l.trimEnd()); l = ''; } l += x; } lines.push(l); }
  const high = Math.ceil(size * 1.2), W = Math.max(1, w || Math.ceil(Math.max(...lines.map((l) => m.measureText(l).width)))), H = Math.max(1, h || high * lines.length); c.width = W; c.height = H; const x = c.getContext('2d'); x.font = f; x.fillStyle = '#fff'; x.textBaseline = 'middle';
  const across = align & 15, down = align >> 4, top = down == 2 ? H - high * lines.length : down == 3 ? (H - high * lines.length) / 2 : 0; x.textAlign = across == 2 ? 'right' : across == 3 ? 'center' : 'left';
  lines.forEach((l, i) => x.fillText(l, across == 2 ? W : across == 3 ? W / 2 : 0, top + high * (i + 0.5))); const d = x.getImageData(0, 0, W, H).data, o = new Uint8Array(8 + d.length); new DataView(o.buffer).setUint32(0, W, true); new DataView(o.buffer).setUint32(4, H, true); for (let i = 0; i < d.length; i += 4) o.fill(d[i + 3], 8 + i, 12 + i); return o; // white, multiplied by its opacity
}
// ---- sound: browsers allow it after the first touch ----
let wantSound = false, ac = null, node = null, gain = null, startingSound = null;
const soundState = () => {
  if (!ac || !node || ac.state == 'closed') return;
  const paused = document.hidden || settings.open || dead || prefs.volume === 0;
  if (paused ? ac.state == 'running' : ac.state != 'running')
    (paused ? ac.suspend() : ac.resume()).catch(() => {});
};
function startSound() {
  if (node) { soundState(); return; }
  if (!wantSound || !M?._gdw_ring || q.has('silent') || document.hidden || settings.open || dead || prefs.volume === 0) return;
  if (startingSound || !navigator.userActivation?.hasBeenActive) return;
  startingSound = (async () => {
    ac = new AudioContext({ sampleRate: 48000, latencyHint: 'interactive' });
    // Resume while the gesture is still active; Firefox may otherwise leave it suspended.
    ac.resume().catch(() => {});
    await ac.audioWorklet.addModule('sound.js');
    node = new AudioWorkletNode(ac, 'gd', { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { memory: M.wasmMemory.buffer, at: M._gdw_ring() } });
    gain = ac.createGain(); gain.gain.value = prefs.volume / 100; node.connect(gain); gain.connect(ac.destination);
    soundState();
  })().catch((e) => {
    ac?.close().catch(() => {}); ac = null; node = null; gain = null;
    console.warn('Audio could not start; try interacting again.', e);
  }).finally(() => { startingSound = null; });
}
// ---- input ----
const put = (kind, id = 0, x = 0, y = 0, key = 0, mods = 0, ch = 0) => { if (ready) M._gdw_input(kind, id, x, y, key, mods, ch); };
/** From the page to the game's dots; the picture may have bars at two sides (see reshape in web/src/game.rs). */
const spot = (e) => { const r = canvas.getBoundingClientRect(), n = M._gdw_size() >>> 0, w = n >>> 16, h = n & 65535, k = Math.min(r.width / w, r.height / h); return [(e.clientX - r.left - (r.width - w * k) / 2) / k, (e.clientY - r.top - (r.height - h * k) / 2) / k]; };
const down = new Map(), heldKeys = new Map();
const slot = () => { let n = 0; const used = new Set([...down.values()].map(d => d.n)); while (used.has(n)) n++; return n; };
function releaseInputs() {
  const pointers = [...down]; down.clear();
  for (const [pointer, d] of pointers) {
    put(2, d.n, d.x, d.y);
    try { if (canvas.hasPointerCapture(pointer)) canvas.releasePointerCapture(pointer); } catch {}
  }
  for (const { key, mods } of heldKeys.values()) put(4, 0, 0, 0, key, mods);
  heldKeys.clear();
}
canvas.addEventListener('pointerdown', (e) => {
  e.preventDefault(); startSound();
  if (!ready || settings.open || e.button > 0) return;
  lastY = e.clientY;
  try { canvas.setPointerCapture(e.pointerId); } catch {}
  const n = slot(), [x, y] = spot(e);
  down.set(e.pointerId, { n, x, y });
  put(0, n, x, y, 0, e.pointerType === 'mouse' ? 0 : 1);
});
canvas.addEventListener('pointermove', (e) => {
  if (!ready || settings.open) return;
  const d = down.get(e.pointerId);
  if (!d) { if (e.pointerType === 'mouse') put(6, 0, ...spot(e)); return; }
  [d.x, d.y] = spot(e); put(1, d.n, d.x, d.y);
});
for (const type of ['pointerup', 'pointercancel', 'lostpointercapture']) canvas.addEventListener(type, (e) => {
  const d = down.get(e.pointerId);
  if (!d) return;
  down.delete(e.pointerId);
  if (type === 'pointerup') [d.x, d.y] = spot(e);
  put(2, d.n, d.x, d.y); startSound();
  if (type === 'pointerup' && e.pointerType === 'touch') whole();
});
canvas.addEventListener('contextmenu', e => e.preventDefault());
canvas.addEventListener('wheel', (e) => { if (settings.open) return; e.preventDefault(); const k = e.deltaMode ? 12 : 0.4; put(5, 0, -e.deltaX * k, -e.deltaY * k); }, { passive: false });
const KEYS = { KeyA: 0, KeyS: 1, KeyD: 2, KeyF: 3, KeyH: 4, KeyG: 5, KeyZ: 6, KeyX: 7, KeyC: 8, KeyV: 9, KeyB: 11, KeyQ: 12, KeyW: 13, KeyE: 14, KeyR: 15, KeyY: 16, KeyT: 17, Digit1: 18, Digit2: 19, Digit3: 20, Digit4: 21, Digit6: 22, Digit5: 23, Equal: 24, Digit9: 25, Digit7: 26, Minus: 27, Digit8: 28, Digit0: 29, BracketRight: 30, KeyO: 31, KeyU: 32, BracketLeft: 33, KeyI: 34, KeyP: 35, Enter: 36, KeyL: 37, KeyJ: 38, Quote: 39, KeyK: 40, Semicolon: 41, Backslash: 42, Comma: 43, Slash: 44, KeyN: 45, KeyM: 46, Period: 47, Tab: 48, Space: 49, Backquote: 50, Backspace: 51, Escape: 53, NumpadEnter: 76, F5: 96, F6: 97, F7: 98, F3: 99, F8: 100, F9: 101, F11: 103, F10: 109, F12: 111, Home: 115, PageUp: 116, Delete: 117, F4: 118, End: 119, F2: 120, PageDown: 121, F1: 122, ArrowLeft: 123, ArrowRight: 124, ArrowDown: 125, ArrowUp: 126 };
const mods = (e) => (e.shiftKey ? 1 << 17 : 0) | (e.altKey ? 1 << 19 : 0) | (e.ctrlKey || e.metaKey ? 1 << 20 : 0);
function key(e, kind) {
  const held = heldKeys.get(e.code);
  if (kind === 4 && held) {
    heldKeys.delete(e.code); put(4, 0, 0, 0, held.key, held.mods, held.ch); return;
  }
  if (kind === 4 || settings.open || e.target?.closest?.('button, select, dialog') || (e.code === 'Tab' && !typing)) return;
  startSound(); const k = KEYS[e.code]; if (!ready || k === undefined || e.isComposing) return;
  if (typing && e.target === field && e.key.length === 1 && !e.ctrlKey && !e.metaKey) return;
  if (e.metaKey && !['KeyV', 'KeyC', 'KeyX', 'KeyA'].includes(e.code)) return;
  e.preventDefault(); if (e.repeat && !['Backspace', 'ArrowLeft', 'ArrowRight'].includes(e.code)) return;
  const c = e.code === 'Backspace' ? 127 : e.code === 'Enter' ? 13 : e.code === 'Tab' ? 9 : e.code === 'Escape' ? 27 : e.key.length === 1 ? e.key.codePointAt(0) : 0;
  const flags = mods(e); heldKeys.set(e.code, { key: k, mods: flags, ch: c }); put(3, 0, 0, 0, k, flags, c);
}
addEventListener('keydown', (e) => key(e, 3)); addEventListener('keyup', (e) => key(e, 4));
// the phone's keyboard writes into an invisible field; what changes there goes to the game letter by letter
// (phones rewrite whole words while one types, so the old and the new text are compared)
let typing = false, was = '', lastY = 0; const PAD = '\u2007'.repeat(24), letter = (c) => { put(3, 0, 0, 0, c == 127 ? 51 : 200, 0, c); put(4, 0, 0, 0, c == 127 ? 51 : 200, 0, 0); };
const fresh = () => { field.value = was = PAD; field.setSelectionRange(PAD.length, PAD.length); };
field.addEventListener('input', (e) => {
  const a = [...was], b = [...field.value]; let k = 0; while (k < a.length && k < b.length && a[k] == b[k]) k++;
  for (let i = k; i < a.length; i++) letter(127); for (const c of b.slice(k)) if (c != '\u2007') letter(c.codePointAt(0)); was = field.value; if (!e.isComposing && b.length < 6) fresh();
});
function keyboard(on) { typing = !!on && !settings.open; if (typing) { fresh(); field.focus({ preventScroll: true }); } else { field.blur(); if (!settings.open) canvas.focus({ preventScroll: true }); lift(); fit(); } }
/** Moves the picture up when the phone's keyboard would cover the field that was tapped. */
const lift = () => { const k = typing ? navigator.virtualKeyboard?.boundingRect.height || 0 : 0; canvas.style.transform = k ? `translateY(${-Math.max(0, Math.min(k, lastY + 50 - (innerHeight - k)))}px)` : ''; };
if (navigator.virtualKeyboard) { navigator.virtualKeyboard.overlaysContent = true; navigator.virtualKeyboard.addEventListener('geometrychange', lift); }
/** A phone: whole screen, sideways. Allowed only while a finger lifts. */
async function switchFullscreen() {
  if (document.fullscreenElement) return document.exitFullscreen();
  if (!document.documentElement.requestFullscreen) throw new Error('Fullscreen is unavailable in this browser.');
  return document.documentElement.requestFullscreen({ navigationUI: 'hide' });
}
function whole() {
  if (!prefs.touchFullscreen || !matchMedia('(pointer: coarse)').matches || document.fullscreenElement || typing || q.has('spec')) return;
  switchFullscreen().then(() => screen.orientation?.lock?.('landscape')).catch(() => {});
}
// ---- page ----
let paused = false;
function syncPause() {
  const next = document.hidden || settings.open;
  if (ready && next !== paused) { paused = next; if (paused) releaseInputs(); put(paused ? 7 : 8); }
  soundState();
}
document.addEventListener('visibilitychange', () => { if (document.hidden) releaseInputs(); syncPause(); });
addEventListener('blur', releaseInputs);
function resizeGame() {
  if (typing && ready) return;
  const s = size();
  if (s[0] !== dots[0] || s[1] !== dots[1]) { dots = s; showRenderTarget(); put(9, 0, ...s); }
}
let later = 0;
const fit = () => { clearTimeout(later); later = setTimeout(resizeGame, 150); };
addEventListener('resize', fit);
let dead = false;
function fatal(t) {
  console.error(t); if (dead) return;
  releaseInputs(); ready = false; dead = true; requests.abort(); clearInterval(poll);
  keyboard(0); soundState();
  if (t.startsWith('BROKEN')) t = t.split('\n')[0].slice(7);
  $('cover').hidden = false; $('line').hidden = true; $('retry').hidden = false; $('cover-tip').hidden = true;
  say(t.startsWith('This browser') ? t : `Couldn't start or continue the game. Your saved progress stays in this browser.\n(${t})`);
  if (!settings.open) $('retry').focus({ preventScroll: true });
}
$('retry').addEventListener('click', () => location.reload());
$('graphics').value = prefs.graphics;
$('volume').value = prefs.volume;
$('volume-value').textContent = `${prefs.volume}%`;
$('show-stats').checked = prefs.stats || statsOverride;
$('touch-fullscreen').checked = prefs.touchFullscreen;
const savePrefs = () => savePreferences(storage, prefs);
$('graphics').addEventListener('change', (e) => { prefs.graphics = e.target.value; linesOverride = 0; savePrefs(); resizeGame(); });
$('volume').addEventListener('input', (e) => {
  prefs.volume = +e.target.value; $('volume-value').textContent = `${prefs.volume}%`;
  if (gain && ac) gain.gain.setTargetAtTime(prefs.volume / 100, ac.currentTime, .02);
  startSound(); soundState();
});
$('volume').addEventListener('change', savePrefs);
$('show-stats').addEventListener('change', (e) => { prefs.stats = e.target.checked; statsOverride = false; $('stats').hidden = !prefs.stats; savePrefs(); });
$('touch-fullscreen').addEventListener('change', (e) => { prefs.touchFullscreen = e.target.checked; savePrefs(); });
$('options').addEventListener('click', () => {
  releaseInputs(); if (typing) keyboard(0);
  $('settings-status').textContent = '';
  settings.showModal(); syncPause();
});
settings.addEventListener('close', () => { syncPause(); if (ready) canvas.focus({ preventScroll: true }); startSound(); });
const updateFullscreen = () => { $('fullscreen').textContent = document.fullscreenElement ? 'Exit fullscreen' : 'Enter fullscreen'; fit(); };
document.addEventListener('fullscreenchange', updateFullscreen);
$('fullscreen').disabled = !document.fullscreenEnabled;
if ($('fullscreen').disabled) $('fullscreen').title = 'Not available in this browser window';
$('fullscreen').addEventListener('click', () => {
  switchFullscreen().then(() => { $('settings-status').textContent = ''; }).catch(() => { $('settings-status').textContent = 'Fullscreen is unavailable here.'; });
});
const gd = { service: makeService(() => M, os), fatal, keyboard, size: () => dots, big: () => prefs.graphics === 'native' || (prefs.graphics === 'auto' && DEVICE === 'full' && !slower) };
if (!self.crossOriginIsolated) fatal('This browser cannot run the game here (no shared memory).');
else try {
  const n = SIZE; let have = 0, progress = 0, downloading = true, hasLength = false;
  let notifyWasmTransferred;
  const wasmTransferred = new Promise(resolve => { notifyWasmTransferred = resolve; });
  const drawProgress = () => {
    if (!progress) progress = requestAnimationFrame(() => { progress = 0; if (!dead && !ready && downloading && hasLength) bar(Math.min(1, have / hasLength) * 0.9); });
  };
/** The program: compiled while it loads; a connection that breaks off is tried again. */
  const program = async () => { for (let k = 0; ; k++) { try {
    const r = await fetch('gd.wasm' + V, { priority: 'high', signal: requests.signal }); if (r.status == 401 || r.status == 403) { fatal(accessExpired); return null; } if (!r.ok) {
      const error = new Error(`the program did not load (${r.status})`);
      if (r.status >= 400 && r.status < 500 && r.status != 408 && r.status != 429) { fatal(String(error)); return null; }
      throw error;
    }
    have = 0;
    const length = Number(r.headers.get('content-length'));
    // Fetch exposes decoded bytes, but a compressed response's content-length is encoded.
    hasLength = r.headers.get('content-encoding') ? (V ? n : 0) : length;
    if (!hasLength) bar(null);
    const body = r.body.pipeThrough(new TransformStream({
      transform(c, q) { have += c.length; drawProgress(); q.enqueue(c); },
      flush() { notifyWasmTransferred(true); },
    }));
    const compiled = await WebAssembly.compileStreaming(new Response(body, { headers: { 'content-type': 'application/wasm' } }));
    downloading = false; bar(null); say('Starting game…'); return compiled;
  } catch (e) { if (requests.signal.aborted) return null; if (k >= 5) throw e; console.warn('program', e); say('Connection lost, trying again'); await new Promise((f) => setTimeout(f, 500 << k)); say('Downloading game…'); } } };
  const module = program().then(m => { notifyWasmTransferred(!!m); return m; }).catch((e) => { notifyWasmTransferred(false); fatal(String(e)); return null; });
  const network = navigator.connection;
  const glueUrl = document.querySelector('script[src^="gd.js"]')?.src;
  const glue = glueUrl && performance.getEntriesByName(glueUrl).at(-1);
  const latency = glue?.transferSize > 0 && glue?.requestStart > 0 ? glue.responseStart - glue.requestStart : 0;
  const prefetch = shouldPrefetch({ bypass: q.has('noprefetch'), force: q.has('prefetch'), saveData: network?.saveData, effectiveType: network?.effectiveType, latency });
  document.documentElement.dataset.gdPrefetch = prefetch ? 'on' : 'off';
  if (prefetch) requestFile = startupFiles(load, wasmTransferred);
  // The memory has its full size from the start: Safari's threads do not notice when shared memory grows and then crash. Untouched memory costs nothing.
  let wasmMemory = null; for (const mb of [768, 512, 384, 256]) { try { wasmMemory = new WebAssembly.Memory({ initial: mb * 16, maximum: mb * 16, shared: true }); break; } catch { } } if (!wasmMemory) throw new Error('not enough memory for the game');
  const opt = { gd, canvas, wasmMemory, noExitRuntime: true, instantiateWasm: (i, ok) => { module.then((m) => m && WebAssembly.instantiate(m, i).then((x) => ok(x, m))).catch((e) => fatal(String(e))); return {}; } }; M = opt;
  M = await createGD(opt); globalThis.M = M; globalThis.saves = list;
  if (!dead) poll = setInterval(() => { const s = M.HEAPF32.subarray(M._gdw_stats() >> 2, (M._gdw_stats() >> 2) + 8); if (!ready && !dead && M._gdw_ready()) { ready = true; $('cover').hidden = true; const actual = M._gdw_size() >>> 0; if ((actual >>> 16) !== dots[0] || (actual & 65535) !== dots[1]) put(9, 0, ...dots); syncPause(); startSound(); fit(); if (matchMedia('(pointer: coarse)').matches) put(10); if (!settings.open) canvas.focus(); } weak(s); if (prefs.stats || statsOverride) { $('stats').hidden = false; $('stats').textContent = `${s[0].toFixed(0)} FPS  ${s[1].toFixed(1)} ms, top ${s[2].toFixed(1)}\n${s[3].toFixed(0)} draws  ${(s[4] / 1024).toFixed(0)} KB\nreserved ${(M.HEAPU8.length / 1048576).toFixed(0)} MB`; } }, 250);
} catch (e) { fatal(String(e)); }
