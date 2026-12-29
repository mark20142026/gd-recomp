// The runtime asks for these in sequence before drawing its first frame.
// Let their transfers overlap Wasm compilation, but keep the operations
// one-shot and leave the existing fetch/retry path authoritative.
const STARTUP = ['files.txt', 'image.bin', 'rebase.bin'];

export function startupFiles(load, imageReady = Promise.resolve()) {
  const pending = new Map(STARTUP.map(path =>
    [path, (path === 'image.bin' ? imageReady : Promise.resolve()).then(ok => ok === false ? null : load(path, 'low')).catch(() => null)]));
  return async function file(path) {
    const task = pending.get(path);
    if (!task) return load(path);
    pending.delete(path);
    const result = await task;
    // Keep missing and denied responses authoritative, including reload logic
    // owned by the loader. Retry a thrown transport error only when requested.
    return result ?? load(path);
  };
}

export function shouldPrefetch({ bypass, force, saveData, effectiveType, latency }) {
  // The local A/B didn't show a reliable win. Only overlap automatically
  // where serial requests face real latency, and never defeat data-saving.
  if (bypass || saveData || ['slow-2g', '2g', '3g'].includes(effectiveType)) return false;
  return !!force || (Number.isFinite(latency) && latency >= 80);
}
