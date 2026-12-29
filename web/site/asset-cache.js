// The Wasm service copies these bytes into guest memory; cache entries stay read-only.
export function makeAssetCache(load, budget, maxEntries = 256) {
  const values = new Map(), pending = new Map();
  let bytes = 0;
  return async key => {
    if (!budget || !key.startsWith('Resources/') || /\.(?:mp3|ogg|wav|flac|m4a|aif)$/i.test(key))
      return load(key);
    if (values.has(key)) {
      const value = values.get(key);
      values.delete(key);
      values.set(key, value);
      return value;
    }
    if (pending.has(key)) return pending.get(key);
    const future = Promise.resolve().then(() => load(key)).then(value => {
      const [status, data] = value;
      // Oversized objects would flush the useful cache; skip them rather than evict everything.
      if (status === 0 && data?.byteLength > 0 && data.byteLength <= budget / 2) {
        while (values.size && (bytes + data.byteLength > budget || values.size >= maxEntries)) {
          const key = values.keys().next().value;
          bytes -= values.get(key)[1].byteLength;
          values.delete(key);
        }
        values.set(key, value);
        bytes += data.byteLength;
      }
      return value;
    }).finally(() => pending.delete(key));
    pending.set(key, future);
    return future;
  };
}
