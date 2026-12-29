// The thin edge between the Rust runtime and the page. Runs in every thread; the parts marked "sync/async" run on the page's thread.
addToLibrary({
  js_log: (p, n) => { const t = '[gd] ' + UTF8Decoder.decode(HEAPU8.slice(p, p + n)); if (globalThis.process?.versions?.node) require('node:fs').writeSync(1, t + '\n'); else console.log(t); },
  js_log__deps: ['$UTF8Decoder'],
  js_fatal__proxy: 'async', js_fatal: (p, n) => { Module.gd.fatal(new TextDecoder().decode(HEAPU8.slice(p, p + n))); },
  js_counts: (n) => { if (globalThis.glCount && process.env.COUNT) { console.log('per picture:', Object.entries(glCount).map(([k, v]) => [k, v / n]).filter((x) => x[1] > 0.5).sort((a, b) => b[1] - a[1]).map(([k, v]) => `${k} ${v.toFixed(1)}`).join(', ')); for (const k in glCount) glCount[k] = 0; } },
  js_stack: () => { console.log(new Error('stack').stack.split('\n').slice(2, 60).join('\n')); },
  js_service__proxy: 'async', js_service: (a) => { Module.gd.service(a); },
  js_keyboard__proxy: 'async', js_keyboard: (on) => { Module.gd.keyboard(on); },
  js_size__proxy: 'sync', js_size: () => { const [w, h] = Module.gd.size(); return w * 65536 + h; },
  js_big__proxy: 'sync', js_big: () => Module.gd.big?.() ? 1 : 0,
  js_canvas__deps: ['$GL'],
  js_canvas: (w, h) => {
    const c = globalThis.gdCanvas || (typeof OffscreenCanvas == 'undefined' ? null : GL.offscreenCanvases?.canvas?.offscreenCanvas); if (globalThis.process?.versions?.node) { // tests without pictures
      if (!GLctx) { const made = {}; const count = globalThis.glCount = {}; GLctx = new Proxy({}, { get: (_, k) => made[k] ??= ((f) => typeof f == 'function' && process.env.COUNT ? (...a) => { count[k] = (count[k] || 0) + 1; return f(...a); } : f)( typeof k != 'string' ? undefined : k == k.toUpperCase() ? 1 : k == 'getParameter' ? (n) => n == 0x1F02 ? 'WebGL 2.0' : n == 0x1F00 || n == 0x1F01 ? 'test' : 4096 : /^get(Shader|Program)Parameter$/.test(k) ? (_, n) => n == 0x8B86 || n == 0x8B89 ? 0 : 1 : k == 'checkFramebufferStatus' ? () => 0x8CD5 : /^(get.*InfoLog|getShaderSource)$/.test(k) ? () => '' : k == 'getSupportedExtensions' ? () => [] : k == 'getError' ? () => 0 : /^(create|getUniformLocation|fenceSync)/.test(k) ? () => ({}) : () => undefined) }); GL.currentContext = { GLctx, version: 2 }; } return 1; }
    if (!c) return 0;
    globalThis.gdCanvas = c; c.width = w; c.height = h; if (globalThis.gdGL) return 1;
    const o = { alpha: false, antialias: false, depth: true, stencil: true, premultipliedAlpha: true, preserveDrawingBuffer: false, powerPreference: 'high-performance', majorVersion: 2, minorVersion: 0, enableExtensionsByDefault: 1 };
    const x = GL.createContext(c, o); if (!x) return 0; GL.makeContextCurrent(x); globalThis.gdGL = x; return 1;
  },
  js_frames: (f) => {
    const run = globalThis.requestAnimationFrame || (process.env.SPEC ? (g) => setImmediate(() => g(performance.now())) : (g) => setTimeout(() => g(performance.now()), 16));
    let last = 0; const step = (t) => { last = performance.now(); try { if ({{{ makeDynCall('idi', 'f') }}}(t, 0)) run(step); } catch (e) { const t = stringToNewUTF8('BROKEN ' + e + '\n' + e.stack); _js_fatal(t, lengthBytesUTF8(UTF8ToString(t))); throw e; } }; run(step); setInterval(() => { if (performance.now() - last > 300) {{{ makeDynCall('idi', 'f') }}}(0, 1); }, 250); // a hidden page gets no pictures, but it still has to pause and save
    runtimeKeepalivePush();
  }, js_frames__deps: ['$runtimeKeepalivePush', '$stringToNewUTF8', '$UTF8ToString', '$lengthBytesUTF8', 'js_fatal'],
});
