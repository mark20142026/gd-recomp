export const PRESETS = Object.freeze({ auto: 0, speed: 240, balanced: 480, sharp: 720, native: Infinity });
export const AUTO_CAPS = Object.freeze({ light: 480, phone: 720, full: Infinity });
export const DEFAULTS = Object.freeze({ graphics: 'auto', volume: 100, stats: false, touchFullscreen: false });
const KEY = 'gd.web.preferences.v1';

export function normalizePreferences(raw) {
  const x = raw && typeof raw === 'object' ? raw : {};
  const graphics = typeof x.graphics === 'string' && Object.hasOwn(PRESETS, x.graphics) ? x.graphics : DEFAULTS.graphics;
  const volume = Number.isFinite(x.volume) ? Math.min(100, Math.max(0, Math.round(x.volume))) : DEFAULTS.volume;
  return { graphics, volume, stats: x.stats === true, touchFullscreen: x.touchFullscreen === true };
}
export function readPreferences(storage) {
  try { return normalizePreferences(JSON.parse(storage().getItem(KEY))); }
  catch { return { ...DEFAULTS }; }
}
export function savePreferences(storage, values) {
  try { storage().setItem(KEY, JSON.stringify(normalizePreferences(values))); }
  catch { /* private browsing can deny storage; settings still apply for this tab */ }
}
export function readLineOverride(text) {
  const n = Number(text);
  return Number.isFinite(n) && n >= 144 && n <= 4320 ? Math.round(n) : 0;
}
export function renderBounds(width, height, dpr, cap, softCap = false) {
  const w = Math.max(1, width), h = Math.max(1, height), short = Math.min(w, h);
  const desired = short * dpr;
  const scale = desired <= cap * (softCap ? 1.25 : 1) ? dpr : cap / short;
  return [Math.max(16, Math.round(w * scale)), Math.max(16, Math.round(h * scale))];
}

export function nextAutoCap(current) {
  // Leave enough margin to make the lower setting meaningful; never raise quality.
  return [240, 360, 480, 540, 720, 900, 1080].findLast(n => n <= current * 0.85) || 0;
}
