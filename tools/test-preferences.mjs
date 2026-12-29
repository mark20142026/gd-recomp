import assert from 'node:assert/strict';
import test from 'node:test';
import { DEFAULTS, normalizePreferences, readPreferences, readLineOverride, nextAutoCap, savePreferences, renderBounds } from '../web/site/preferences.js';

test('validates persisted preferences and tolerates unavailable storage', () => {
  assert.deepEqual(normalizePreferences({ graphics: 'constructor', volume: 900, stats: 1 }), { ...DEFAULTS, volume: 100 });
  assert.deepEqual(readPreferences(() => { throw Error('disabled'); }), DEFAULTS);
  const local = new Map(), storage = () => ({ getItem: key => local.get(key), setItem: (key, value) => local.set(key, value) });
  savePreferences(storage, { graphics: 'speed', volume: 32.4, stats: true });
  assert.deepEqual(readPreferences(storage), { graphics: 'speed', volume: 32, stats: true, touchFullscreen: false });
});
test('caps the canvas backing store without changing orientation or aspect', () => {
  assert.deepEqual(renderBounds(800, 420, 2, 240), [457, 240]);
  assert.deepEqual(renderBounds(420, 800, 2, 240), [240, 457]);
  assert.deepEqual(renderBounds(850, 450, 2, Infinity), [1700, 900]);
  assert.deepEqual(renderBounds(850, 480, 1, 420, true), [850, 480]);
  assert.deepEqual(renderBounds(850, 480, 1, 420, false), [744, 420]);
  assert.equal(readLineOverride('-10'), 0); assert.equal(readLineOverride('abc'), 0); assert.equal(readLineOverride('240'), 240);
});

test('adaptive quality only steps down and stops at the playable floor', () => {
  assert.equal(nextAutoCap(720), 540);
  assert.equal(nextAutoCap(480), 360);
  assert.equal(nextAutoCap(360), 240);
  assert.equal(nextAutoCap(240), 0);
});
