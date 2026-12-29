// What the runtime asks the page's thread for (see web/src/service.rs). Used by the page and by the test runner in Node.
export function makeService(M, os) {
  const text = new TextDecoder();
  const str = (p, n) => text.decode(M().HEAPU8.slice(p, p + n));
  return async (a) => {
    const m = M(), h = m.HEAPU32, i = a >> 2;
    const op = str(h[i + 1], h[i + 2]), arg = str(h[i + 3], h[i + 4]), body = m.HEAPU8.slice(h[i + 5], h[i + 5] + h[i + 6]), into = h[i + 7];
    let status = 0, data = null;
    try { [status, data] = await os[op](arg, body); } catch (e) { console.warn('service', op, arg.slice(0, 200), e); status = -1; }
    let p = 0, n = 0;
    if (data) { n = data.length; p = into || m._gdw_alloc(n); m.HEAPU8.set(data, p); if (into) p = 0; }
    m._gdw_answer(a, status, p, n);
  };
}
