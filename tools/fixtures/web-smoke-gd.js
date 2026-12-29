// Test double for Emscripten's JS glue, not a build of Geometry Dash.
// app.js still streams/instantiates genuine (synthetic) Wasm and uses its real
// input, storage, startup, cross-origin isolation and audio-worklet code.
globalThis.createGD = async (opt) => {
  const wasm = await new Promise(resolve => opt.instantiateWasm({}, resolve));
  const memory = opt.wasmMemory;
  const worker = new Worker('fixture-worker.js');
  const heap = new Uint8Array(memory.buffer);
  worker.postMessage(memory.buffer);
  const u32 = new Uint32Array(memory.buffer);
  const enc = new TextEncoder();
  const events = [];
  let finish;
  let next = 16384;
  const reserve = n => { const p = next; next += n; return p; };
  const runtime = {
    ...opt, HEAPU8: heap, HEAPU32: u32, HEAPF32: new Float32Array(memory.buffer),
    _gdw_alloc: reserve, _gdw_size: () => (320 << 16) | 180, _gdw_ring: () => 1 << 20,
    _gdw_stats: () => 512, _gdw_ready: () => wasm.exports.answer() === 42 && Atomics.load(u32, 0) === 42,
    _gdw_input: (...args) => events.push(args),
    _gdw_answer: (_, status, p, n) => finish([status, heap.slice(p, p + n)]),
  };
  globalThis.gdFixture = {
    events,
    call: async (operation, arg = '', body = []) => {
      // Mimic web/src/service.rs's eight-word request ABI.
      next = 16384;
      const place = data => { const p = reserve(data.length); heap.set(data, p); return [p, data.length]; };
      u32.set([0, ...place(enc.encode(operation)), ...place(enc.encode(arg)), ...place(body), 0], 1024 >> 2);
      const answer = new Promise(resolve => { finish = resolve; });
      await opt.gd.service(1024);
      return answer;
    },
  };
  return runtime;
};
