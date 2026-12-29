// The browser's audio thread: empties the ring that web/src/audio.rs fills.
registerProcessor('gd', class extends AudioWorkletProcessor {
  constructor(o) { super(); const { memory, at } = o.processorOptions; this.n = new Uint32Array(memory, at, 4); this.d = new Float32Array(memory, at + 16, 32768); this.on = false; }
  process(_, [out]) {
    const n = this.n, d = this.d, k = out[0].length, l = out[0], r = out[1] || l; Atomics.store(n, 2, 1);
    const from = Atomics.load(n, 0), have = (Atomics.load(n, 1) - from) >>> 0;
    if (have < k) { if (this.on) { this.on = false; Atomics.add(n, 3, 1); } return true; }
    if (!this.on && have < 768) return true; // after a gap: wait for a little store first
    this.on = true; for (let i = 0; i < k; i++) { const p = ((from + i) & 16383) * 2; l[i] = d[p]; r[i] = d[p + 1]; }
    Atomics.store(n, 0, (from + k) >>> 0); return true;
  }
});
