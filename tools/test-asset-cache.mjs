import assert from 'node:assert/strict';
import test from 'node:test';
import { makeAssetCache } from '../web/site/asset-cache.js';
const path = name => 'Resources/' + name;

test('coalesces requests, reuses bytes, and never caches misses', async () => {
  const hits = new Map();
  const read = makeAssetCache(async key => {
    hits.set(key, (hits.get(key) || 0) + 1);
    return key.endsWith('none') ? [404, null] : [0, new Uint8Array([5, 6, 7])];
  }, 16);
  const a = await Promise.all([read(path('A')), read(path('A')), read(path('A'))]);
  assert.deepEqual(a.map(r => [...r[1]]), [[5, 6, 7], [5, 6, 7], [5, 6, 7]]);
  await read(path('A')); assert.equal(hits.get(path('A')), 1);
  await read(path('none')); await read(path('none')); assert.equal(hits.get(path('none')), 2);
});

test('bounds memory and leaves audio and oversized objects uncached', async () => {
  const hits = new Map();
  const read = makeAssetCache(async key => {
    hits.set(key, (hits.get(key) || 0) + 1);
    return [0, new Uint8Array(key.endsWith('big') ? 12 : 4)];
  }, 12);
  for (const k of ['A', 'B', 'C', 'A', 'D', 'A', 'B', 'file.ogg', 'file.ogg', 'big', 'big']) await read(path(k));
  assert.equal(hits.get(path('A')), 1);
  assert.equal(hits.get(path('B')), 2);
  assert.equal(hits.get(path('file.ogg')), 2);
  assert.equal(hits.get(path('big')), 2);
});

test('retries rejected requests and supports bypass', async () => {
  let n = 0;
  const read = makeAssetCache(async () => { if (!n++) throw Error('offline'); return [0, new Uint8Array([1])]; }, 8);
  await assert.rejects(read(path('A')), /offline/);
  await read(path('A')); await read(path('A')); assert.equal(n, 2);
  const bypass = makeAssetCache(async () => { n++; return [0, new Uint8Array([1])]; }, 0);
  await bypass(path('A')); await bypass(path('A')); assert.equal(n, 4);
});
