#!/usr/bin/env node
// npm install --no-save playwright && npx playwright install chromium firefox
// node tools/web-cross-browser.mjs --fixture
// tools/web-serve & node tools/web-cross-browser.mjs
import assert from 'node:assert/strict';
import { readFile, readdir } from 'node:fs/promises';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { setTimeout as sleep } from 'node:timers/promises';
const require = createRequire(import.meta.url);
const pw = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const fixture = process.argv.includes('--fixture');
const offlineAudio = fixture && process.env.GD_OFFLINE_AUDIO === '1';
const integer = (name, fallback, min, max) => {
  const n = +(process.env[name] || fallback);
  assert(Number.isInteger(n) && n >= min && n <= max, `${name} must be ${min}–${max}`);
  return n;
};
const loops = integer('GD_LOOPS', 3, 1, 50);
const seconds = integer('GD_SECONDS', 15, 1, 3600);
const warmup = integer('GD_WARMUP', 0, 0, 300);
const minFps = integer('GD_MIN_FPS', 5, 1, 240);
const minTourLevels = integer('GD_MIN_TOUR_LEVELS', 0, 0, 27);
const timeout = integer('GD_STARTUP_MS', 45000, 1000, 300000);
const engines = (process.env.GD_BROWSERS || 'chromium,firefox').split(',');
assert(engines.length && engines.every(name => ['chromium', 'firefox'].includes(name)), 'GD_BROWSERS = chromium,firefox');
let stage = '';
const debug = msg => { stage = msg; if (process.env.GD_VERBOSE) console.error(msg); };
const within = (p, ms, message) => Promise.race([p, sleep(ms, null, {ref:false}).then(() => { throw new Error(message); })]);
const boot = () => document.querySelector('#cover')?.hidden && !!globalThis.M;
const site = new URL('../web/site/', import.meta.url);
const missingAttempts = new Map();
let server, base = process.env.GD_URL || 'http://127.0.0.1:8765/';
const wasm = Buffer.from('0061736d010000000105016000017f03020100070a0106616e7377657200000a06010400412a0b', 'hex');
if (fixture) {
  const files = new Map((await Promise.all((await readdir(site)).map(async name => [name, await readFile(new URL(name, site))]))));
  files.set('gd.js', await readFile(new URL('./fixtures/web-smoke-gd.js', import.meta.url)));
  files.set('gd.wasm', wasm);
  files.set('files.txt', Buffer.from('synthetic fixture only\n'));
  files.set('image.bin', Buffer.from([1, 2, 3]));
  files.set('rebase.bin', Buffer.alloc(0));
  files.set('fixture-worker.js', `
onmessage = ({ data }) => {
  if (data instanceof SharedArrayBuffer) {
    Atomics.store(new Uint32Array(data), 0, 42);
    return;
  }
  try {
    const gl = data.getContext('webgl2');
    if (!gl) { postMessage({ passed: false, reason: 'getContext returned null' }); return; }
    gl.clearColor(1, 0, 0, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    const pixel = new Uint8Array(4);
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
    postMessage({ passed: pixel.join() === '255,0,0,255' && gl.getError() === gl.NO_ERROR,
      pixel: [...pixel] });
  } catch (e) { postMessage({ passed: false, reason: String(e) }); }
};`);
  const mime = { js: 'text/javascript', css: 'text/css', wasm: 'application/wasm', html: 'text/html', svg: 'image/svg+xml', webmanifest: 'application/manifest+json' };
  const requests = new Map();
  server = createServer((req, res) => {
    const url = new URL(req.url, 'http://localhost');
    const name = url.pathname.slice(1) || 'index.html';
    const caseId = req.headers.referer && new URL(req.headers.referer).searchParams.get('fixtureRetry');
    if (!url.searchParams.has('noIsolation')) {
      res.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
      res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
    }
    res.setHeader('Cache-Control', 'no-store');
    const deniedCase = req.headers.referer && new URL(req.headers.referer).searchParams.get('fixture403');
    if (name === 'gd.wasm' && deniedCase) {
      missingAttempts.set(deniedCase, (missingAttempts.get(deniedCase) || 0) + 1);
      res.writeHead(403).end();
      return;
    }
    const missingCase = req.headers.referer && new URL(req.headers.referer).searchParams.get('fixture404');
    if (name === 'gd.wasm' && missingCase) {
      missingAttempts.set(missingCase, (missingAttempts.get(missingCase) || 0) + 1);
      res.writeHead(404).end();
      return;
    }
    if (name === 'gd.wasm' && caseId) {
      const n = (requests.get(caseId) || 0) + 1;
      requests.set(caseId, n);
      if (n <= 2) {
        res.writeHead(200, { 'Content-Type': mime.wasm, 'Content-Length': wasm.length });
        res.write(wasm.subarray(0, 12));
        setTimeout(() => res.destroy(), 100);
        return;
      }
    }
    const asset = files.get(name);
    if (!asset) { res.writeHead(404).end(); return; }
    res.writeHead(200, { 'Content-Type': mime[name.split('.').at(-1)] || 'application/octet-stream' }).end(asset);
  });
  await new Promise((ok, no) => server.once('error', no).listen(0, '127.0.0.1', ok));
  base = `http://127.0.0.1:${server.address().port}/`;
}
const scenarios = (process.env.GD_SPECS || 'level:1;stay;noclip|level:14;stay;noclip|level:22;stay;noclip').split('|');
function url(params) {
  const u = new URL(base);
  for (const [k,v] of Object.entries(params)) u.searchParams.set(k, v);
  return u.href;
}
async function ready(page, u, errors, started = null) {
  const t = started ?? Date.now();
  if (started === null) await page.goto(u, { waitUntil: 'domcontentloaded', timeout });
  try { await page.waitForFunction(() => {
    const status = document.querySelector('#say')?.textContent || '';
    return document.querySelector('#cover')?.hidden && !!globalThis.M ||
      status.startsWith('The game stopped.') || status.startsWith('This browser');
  }, undefined, { timeout });
  if (!await page.evaluate(boot)) throw new Error('fatal startup'); }
  catch {
    const message = await page.locator('#say').textContent({ timeout: 2000 }).catch(() => '(no loading panel)');
    throw new Error(`Game did not become ready: ${message}; ${errors.join('; ')}`);
  }
  assert(await page.evaluate(() => crossOriginIsolated), 'page must be cross-origin isolated');
  return Date.now() - t;
}
async function exerciseFixture(page, name, i, errors) {
  let warnings = 0;
  page.on('console', m => { if (m.type() === 'warning' && m.text().startsWith('program ')) warnings++; });
  debug(name + ' boot');
  const params = i === 0 ? { fixtureRetry: name, stats: '' } : { stats: '' };
  const started = i === 0 ? Date.now() : null;
  if (i === 0) {
    await page.goto(url(params), { waitUntil: 'domcontentloaded', timeout });
    assert(!(await page.locator('#cover').isHidden()));
    // Deliberately target canvas behind the cover: boot must be safe while
    // callbacks exist and createGD has not provided the runtime exports yet.
    await page.locator('#canvas').dispatchEvent('pointermove', { pointerType: 'mouse' });
    await page.locator('#canvas').dispatchEvent('pointerdown', { pointerType: 'mouse', pointerId: 1 });
    await page.locator('#canvas').dispatchEvent('pointerup', { pointerType: 'mouse', pointerId: 1 });
  }
  const startupMs = await ready(page, url(params), errors, started);
  assert.equal(warnings, i === 0 ? 2 : 0, 'exactly two truncated streams should be retried on the first cold start');
  const key = `test-${i}`;
  debug(name + ' storage');
  const written = await within(page.evaluate(async key => {
    const fixture = gdFixture;
    // 32 storage cycles per run, binary payloads vary by cycle.
    for (let j = 0; j < 32; j++) {
      const bytes = Uint8Array.from({ length: 1024 }, (_, n) => (n + j * 7) % 256);
      const [saved] = await fixture.call('save', key, bytes);
      const [status, read] = await fixture.call('load', key);
      if (saved || status || read.length !== bytes.length || !read.every((x, k) => bytes[k] === x)) return false;
    }
    await fixture.call('sound');
    return true;
  }, key), 12000, 'Timed out during IndexedDB round trips');
  assert(written, 'binary save/read must round trip');
  // Real browser events, not direct calls to the eventual Wasm input exports.
  debug(name + ' input');
  await page.mouse.click(100, 100);
  await page.keyboard.press('Space');
  await page.setViewportSize({ width: 850, height: 450 });
  await page.waitForFunction(() => gdFixture.events.some(([kind]) => kind === 9), undefined, { timeout: 5000 });
  assert(await page.evaluate(() => {
    const e = gdFixture.events;
    return [0, 2, 3, 4].every(n => e.some(x => x[0] === n)) && e.some(x => x[0] === 3 && x[4] === 49);
  }), 'click, pointer-up and Space must reach runtime');
  debug(name + ' settings and input cleanup');
  await page.keyboard.down('Space');
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const panel = page.getByRole('dialog', { name: 'Game settings' });
  assert(await panel.isVisible());
  assert(await page.evaluate(() => {
    const e = gdFixture.events;
    const pauseAt = e.findLastIndex(([kind]) => kind === 7);
    return pauseAt > 0 && e[pauseAt - 1][0] === 4 && e[pauseAt - 1][4] === 49;
  }), 'opening settings releases the held jump key before pausing');
  const presses = await page.evaluate(() => gdFixture.events.filter(([kind]) => kind === 3).length);
  await page.keyboard.up('Space');
  await panel.getByLabel('Graphics').selectOption('speed');
  await page.waitForFunction(() => gdFixture.events.some(([kind, , x, y]) => kind === 9 && Math.min(x, y) === 240));
  await panel.getByLabel('Game volume').evaluate(el => {
    el.value = '32';
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  });
  assert.equal(await panel.locator('#volume-value').textContent(), '32%');
  await panel.getByLabel('Show FPS').uncheck();
  assert(await page.locator('#stats').isHidden());
  await page.keyboard.press('Escape');
  await panel.waitFor({ state: 'hidden', timeout: 5000 });
  await page.waitForFunction(() => document.activeElement?.id === 'canvas', undefined, { timeout: 5000 });
  assert(await page.evaluate(n => gdFixture.events.filter(([kind]) => kind === 3).length === n, presses), 'dialog keys must not jump or pause in game');
  assert(await page.evaluate(() => gdFixture.events.some(([kind]) => kind === 8)), 'closing settings resumes an active tab');
  const data = await page.evaluate(() => JSON.parse(localStorage.getItem('gd.web.preferences.v1')));
  assert.equal(data.graphics, 'speed');
  assert.equal(data.volume, 32);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  assert(await panel.isVisible());
  assert(await page.evaluate(() => {
    const box = document.querySelector('#settings').getBoundingClientRect();
    return box.left >= 0 && box.right <= innerWidth && box.top >= 0 && box.bottom <= innerHeight;
  }), 'settings panel fits a phone viewport');
  if (process.env.GD_CAPTURE_SETTINGS && i === 0) await page.screenshot({path: process.env.GD_CAPTURE_SETTINGS});
  await panel.getByRole('button', { name: 'Done' }).click();
  await panel.waitFor({ state: 'hidden' });
  await page.setViewportSize({ width: 850, height: 450 });


  debug(name + ' audio');
  if (offlineAudio) {
    // Hardware-less runners still exercise the actual worklet and validate
    // stereo PCM, but do not claim the live AudioContext path passed.
    const samples = await within(page.evaluate(async () => {
      const ac = new OfflineAudioContext(2, 1024, 48000);
      await ac.audioWorklet.addModule('sound.js');
      const memory = new SharedArrayBuffer(16 + 32768 * 4);
      const n = new Uint32Array(memory, 0, 4);
      const d = new Float32Array(memory, 16);
      for (let i = 0; i < 2048; i++) { d[i*2] = .25; d[i*2+1] = -.25; }
      Atomics.store(n, 1, 2048);
      const node = new AudioWorkletNode(ac, 'gd', {numberOfInputs: 0, outputChannelCount: [2], processorOptions: {memory, at: 0}});
      node.connect(ac.destination);
      const audio = await ac.startRendering();
      return [audio.getChannelData(0)[0], audio.getChannelData(1)[0], Atomics.load(n, 0), Atomics.load(n, 2)];
    }), 5000, 'Timed out during offline audio worklet test');
    assert.deepEqual(samples, [.25, -.25, 1024, 1], 'audio worklet must render and consume stereo samples');
  } else {
    await page.waitForFunction(() => Atomics.load(M.HEAPU32, (M._gdw_ring() >> 2) + 2) === 1, undefined, { timeout: 5000 });
  }
  await ready(page, url({ stats: '' }), errors);
  debug(name + ' settings & storage after navigation');
  assert.equal(await page.locator('#graphics').inputValue(), 'speed');
  assert.equal(await page.locator('#volume').inputValue(), '32');
  assert.equal(await page.evaluate(() => Math.min(...M.gd.size())), 240);
  const reloaded = await within(page.evaluate(async key => {
    const [listed, listing] = await gdFixture.call('saves');
    const [read, bytes] = await gdFixture.call('load', key);
    const [deleted] = await gdFixture.call('delete', key);
    const [missing] = await gdFixture.call('load', key);
    return !listed && new TextDecoder().decode(listing).includes(key + '\t1024') &&
      !read && bytes.length === 1024 && bytes[0] === 217 && !deleted && missing === 1;
  }, key), 10000, 'Timed out while checking save after navigation');
  assert(reloaded, 'save survives reload and can be listed/deleted');
  return { startupMs, wasmRetries: warnings, saveRoundTrips: 32, keyboard: true, pointer: true, resize: true, settingsLiveAndPersisted: true, audioWorklet: offlineAudio ? 'offline stereo samples' : 'live callback' };
}
const pct = (values, p) => {
  if (!values.length) return null;
  const sorted = [...values].sort((a,b) => a-b);
  return +sorted[Math.min(sorted.length - 1, Math.ceil(p * sorted.length) - 1)].toFixed(2);
};
async function exerciseGame(page, i, errors, observed) {
  const spec = scenarios[i % scenarios.length];
  const device = process.env.GD_DEVICE;
  assert(!device || ['light', 'phone', 'full'].includes(device), 'GD_DEVICE = light, phone, or full');
  const bypassPrefetch = process.env.GD_NO_PREFETCH === '1' || (process.env.GD_COMPARE_PREFETCH === '1' && i % 2 === 1);
  const startedAt = Date.now();
  const startupMs = await ready(page, url({
    ...(spec === '-' ? {} : { spec }), silent: '', stats: '',
    ...(device ? { device } : {}),
    ...(process.env.GD_LINES ? { lines: process.env.GD_LINES } : {}),
    ...(process.env.GD_NO_ASSET_CACHE ? { nocache: '' } : {}),
    ...(bypassPrefetch ? { noprefetch: '' } : process.env.GD_COMPARE_PREFETCH === '1' ? { prefetch: '' } : {}),
  }), errors);
  const expectedLevel = /^level:(\d+)(?:;|$)/.exec(spec)?.[1];
  if (expectedLevel) {
    const by = Date.now() + timeout;
    while (!observed.starts.has(expectedLevel) && Date.now() < by && !errors.length) await sleep(100);
    assert(observed.starts.has(expectedLevel), `level ${expectedLevel} did not start`);
  }
  const playableMs = Date.now() - startedAt;
  const prefetchActive = await page.evaluate(() => document.documentElement.dataset.gdPrefetch === 'on');
  const sample = () => page.evaluate(() => {
    const m = globalThis.M;
    const base = m._gdw_stats() >> 2;
    return { stats: [...m.HEAPF32.subarray(base, base + 6)], memoryMiB: m.HEAPU8.length / 1048576,
      isolated: crossOriginIsolated, visible: document.visibilityState === 'visible', ready: document.querySelector('#cover').hidden };
  });
  if (warmup) await sleep(warmup * 1000);
  const first = await sample();
  assert(first.ready && first.isolated, 'game stopped during warm-up');
  const started = Date.now();
  const samples = [];
  for (let n = 0; n < seconds; n++) {
    await sleep(1000);
    const s = await sample();
    assert(s.ready && s.isolated && s.stats.every(Number.isFinite), 'game stopped or statistics are invalid');
    if (spec !== '-' && process.env.GD_INTERACT === '1' && n % 3 === 0) {
      await page.keyboard.press('Space', { delay: 75 });
      await page.mouse.click(400, 210, { delay: 75 });
    }
    samples.push(s);
  }
  const frameCount = samples.at(-1).stats[5] - first.stats[5];
  const elapsedSeconds = (Date.now() - started) / 1000;
  const sampledFps = frameCount / elapsedSeconds;
  const traceData = await page.evaluate(frameStart => {
    const m = globalThis.M;
    const entries = performance.getEntriesByType('resource').filter(e => new URL(e.name).pathname.startsWith('/Resources/'));
    const network = { assetRequests: entries.length, assetUnique: new Set(entries.map(e=>e.name)).size };
    if (typeof m._gdw_trace !== 'function') return { gaps: [], work: [], network };
    const n = m.HEAPF32[(m._gdw_stats() >> 2) + 5] | 0;
    const a = m._gdw_trace() >> 2;
    const ts = [], work = [];
    for (let i = Math.max(1, n - 4095, frameStart); i < n; i++) {
      const row = a + (i & 4095) * 4;
      ts.push(m.HEAPF32[row]);
      if (Number.isFinite(m.HEAPF32[row + 3])) work.push(m.HEAPF32[row + 3]);
    }
    const gaps = ts.slice(1).map((v,i) => v - ts[i]).filter(x => x > 0 && Number.isFinite(x));
    return { gaps, work, network };
  }, first.stats[5]);
  const trace = traceData.gaps;
  const enoughGaps = trace.length >= 20;
  const median = enoughGaps ? pct(trace, .5) : null;
  let settingsLive = false;
  if (process.env.GD_CHECK_SETTINGS === '1') {
    debug('real-game settings');
    const before = await page.evaluate(() => {
      const n = M._gdw_size() >>> 0;
      return { size: Math.min(...M.gd.size()), actual: Math.min(n >>> 16, n & 65535), origin: performance.timeOrigin };
    });
    await page.keyboard.down('Space');
    await page.getByRole('button', { name: 'Settings', exact: true }).click();
    await page.keyboard.up('Space');
    const panel = page.getByRole('dialog', { name: 'Game settings' });
    await panel.getByLabel('Graphics').selectOption(before.size <= 240 ? 'balanced' : 'speed');
    await page.waitForFunction(old => {
      const n = M._gdw_size() >>> 0;
      return Math.min(...M.gd.size()) !== old.size && Math.min(n >>> 16, n & 65535) !== old.actual;
    }, before, { timeout: 8000 });
    await panel.getByLabel('Graphics').selectOption('speed');
    await panel.getByRole('button', { name: 'Done' }).click();
    await panel.waitFor({ state: 'hidden', timeout: 5000 });
    assert.equal(await page.evaluate(() => performance.timeOrigin), before.origin, 'settings must not reload the game');
    await page.waitForFunction(() => document.activeElement?.id === 'canvas', undefined, { timeout: 5000 });
    const after = await sample();
    await page.waitForFunction(count => M.HEAPF32[(M._gdw_stats() >> 2) + 5] > count, after.stats[5], { timeout: 8000 });
    settingsLive = true;
  }
  return { prefetch: prefetchActive, prefetchRequested: bypassPrefetch ? 'off' : process.env.GD_COMPARE_PREFETCH === '1' ? 'on' : 'auto', playableMs, settingsLive, spec: spec === '-' ? 'menu' : spec, device: device || 'auto', startupMs, warmupSeconds: warmup, sampleSeconds: +elapsedSeconds.toFixed(2), frameCount, sampledFps: +sampledFps.toFixed(2), stalled: sampledFps < 5, passesFps: sampledFps >= minFps, levelsStarted: [...observed.starts], tourLevels: [...observed.tour],
    fpsMin: Math.min(...samples.map(s => s.stats[0])), p50FrameGapMs: median, p95FrameGapMs: enoughGaps ? pct(trace,.95) : null, p99FrameGapMs: enoughGaps ? pct(trace,.99) : null, p95FrameWorkMs: pct(traceData.work, .95), ...traceData.network,
    maxFrameGapMs: trace.length ? +Math.max(...trace).toFixed(2) : null,
    longGaps: median ? trace.filter(g => g > 1.5 * median).length : null, over50ms: trace.filter(g => g > 50).length, traceGaps: trace.length,
    heapPeakMiB: Math.max(...samples.map(s => s.memoryMiB)), visible: samples.every(s=>s.visible) };
}
let failed = false;
if (!fixture) console.log('Headless timings are diagnostic; use a headed target-device run for performance sign-off.');
try {
  for (const name of engines) {
    let browser;
    try {
      const executablePath = process.env[`GD_${name.toUpperCase()}_EXECUTABLE`];
      debug(name + ' launch');
      browser = await pw[name].launch({ headless: name !== 'firefox' || process.env.GD_FIREFOX_HEADED !== '1', timeout: 20000, ...(executablePath ? { executablePath } : {}),
        ...(name === 'chromium' ? { args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] } : {}) });
      for (let i = 0; i < loops; i++) {
        const context = await browser.newContext({ viewport: { width: 800, height: 420 } });
        try {
          if (!fixture && process.env.GD_NETWORK !== '1') {
            const origin = new URL(base).origin;
            await context.route('**/*', route => {
              const u = new URL(route.request().url());
              if (u.origin !== origin || u.pathname === '/relay') return route.abort('internetdisconnected');
              return route.continue();
            });
          }
          const page = await context.newPage();
          await page.addInitScript(() => performance.setResourceTimingBufferSize(4000));
          await page.bringToFront();
          const errors = [];
          const observed = { starts: new Set(), tour: new Set() };
          page.on('console', m => {
            const message = m.text();
            const run = /\[gdr\] level (\d+) starts/.exec(message);
            const tour = /tour \d+: level (\d+) was fine/.exec(message);
            if (run) observed.starts.add(run[1]);
            if (tour) observed.tour.add(tour[1]);
          });
          if (process.env.GD_VERBOSE) {
            page.on('console', m => console.error(`[${name} ${m.type()}] ${m.text()}`));
            page.on('requestfailed', req => console.error(`[${name} network] ${req.url()} ${req.failure()?.errorText}`));
          }
          if (process.env.GD_ASSET_LOG === '1') page.on('response', r => {
            const u = new URL(r.url());
            if (r.status() >= 400 && u.origin === new URL(base).origin)
              console.error(`asset ${r.status()} ${u.pathname}`);
          });
          page.on('pageerror', e => errors.push(e.message));
          page.on('crash', () => errors.push('page crashed'));
          const result = fixture ? await exerciseFixture(page, name, i, errors) : await exerciseGame(page, i, errors, observed);
          assert.deepEqual(errors, [], 'uncaught browser errors');
          console.log(JSON.stringify({ browser: name, version: browser.version(), mode: fixture ? 'fixture-only' : 'game', run: i+1, ...result }));
          if (minTourLevels && result.tourLevels && result.tourLevels.length < minTourLevels)
            throw new Error(`tour completed ${result.tourLevels.length} of ${minTourLevels} required distinct levels`);
          if (result.passesFps === false) throw new Error(`rendering below ${minFps} presented frames/sec`);
        } catch (e) {
          failed = true;
          console.error(`${name} ${fixture ? 'fixture' : scenarios[i % scenarios.length]} run ${i+1} FAILED: ${e.message}`);
          if (fixture || process.env.GD_FAIL_FAST === '1') throw e;
        } finally { await context.close(); }
      }
      if (fixture) {
        const page = await browser.newPage();
        await page.goto(url({noIsolation:''}), {waitUntil:'domcontentloaded'});
        await page.getByText('This browser cannot run the game here (no shared memory).', { exact: true }).waitFor({ timeout: 5000 });
        console.log(JSON.stringify({ browser: name, mode:'fixture-only', noIsolation: 'friendly error displayed' }));
        await page.goto(url({ fixture404: name }), {waitUntil:'domcontentloaded', timeout});
        await page.getByText('the program did not load (404)', { exact: false }).waitFor({ timeout: 3500 });
        assert.equal(missingAttempts.get(name), 1, '404 should not be retried');
        await page.locator('#say').click();
        await page.keyboard.press('a');
        assert.equal(missingAttempts.get(name), 1, 'clicks or typing should not silently reload a failure');
        await page.getByRole('button', { name: 'Reload game' }).click();
        await page.getByText('the program did not load (404)', { exact: false }).waitFor({ timeout: 3500 });
        assert.equal(missingAttempts.get(name), 2, 'retry button explicitly reloads');
        console.log(JSON.stringify({ browser: name, mode:'fixture-only', missingWasm404: 'friendly error and explicit retry' }));
        await page.goto(url({ fixture403: `${name}-auth` }), {waitUntil:'domcontentloaded', timeout});
        await page.getByText('This browser no longer has access.', { exact: false }).waitFor({ timeout: 3500 });
        assert.equal(missingAttempts.get(`${name}-auth`), 1, 'expired access should not reload repeatedly');
        console.log(JSON.stringify({ browser: name, mode:'fixture-only', deniedWasm403: 'one attempt with reconnect guidance' }));
        const webgl2 = await within(page.evaluate(async () => {
          const worker = new Worker('fixture-worker.js');
          try {
            const canvas = document.createElement('canvas');
            canvas.width = canvas.height = 16;
            const offscreen = canvas.transferControlToOffscreen();
            const attempt = new Promise((resolve, reject) => {
              worker.onmessage = ({ data }) => resolve(data);
              worker.onerror = e => reject(new Error(e.message));
            });
            worker.postMessage(offscreen, [offscreen]);
            return await attempt;
          } catch (e) { return { passed: false, reason: String(e) }; }
          finally { worker.terminate(); }
        }), 5000, 'Timed out probing WebGL2 in a worker').catch(e => ({ passed: false, reason: e.message }));
        console.log(JSON.stringify({ browser: name, mode:'capability-probe-only', workerOffscreenWebGL2: webgl2 }));
        await page.close();
      }
    } catch (e) {
      failed = true;
      console.error(`${name} FAILED (${stage}): ${e.stack || e}`);
    } finally { await browser?.close(); }
  }
} finally { if (server) { server.closeAllConnections(); await new Promise(resolve => server.close(resolve)); } }
if (failed) process.exitCode = 1;
