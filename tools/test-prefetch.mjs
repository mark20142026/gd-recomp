import assert from 'node:assert/strict';
import test from 'node:test';
import { startupFiles, shouldPrefetch } from '../web/site/prefetch.js';

test('overlaps small startup reads without competing with Wasm for image.bin', async () => {
  const calls = [];
  let release;
  const downloaded = new Promise(resolve => { release = resolve; });
  const read = startupFiles(async (path, priority) => { calls.push([path, priority]); return [200, path]; }, downloaded);
  await Promise.resolve();
  assert.deepEqual(calls, [['files.txt', 'low'], ['rebase.bin', 'low']]);
  assert.deepEqual(await read('files.txt'), [200, 'files.txt']);
  release(true);
  assert.deepEqual(await read('image.bin'), [200, 'image.bin']);
  assert.deepEqual(await read('rebase.bin'), [200, 'rebase.bin']);
  assert.deepEqual(await read('files.txt'), [200, 'files.txt']);
  assert.deepEqual(await read('Resources/sprite.png'), [200, 'Resources/sprite.png']);
  assert.deepEqual(calls.slice(2), [['image.bin', 'low'], ['files.txt', undefined], ['Resources/sprite.png', undefined]]);
});
test('preserves HTTP misses, retries transport failures only on demand', async () => {
  const calls = [];
  const read = startupFiles(async (path, priority) => {
    calls.push([path, priority]);
    if (path === 'files.txt') return [404, null];
    if (path === 'rebase.bin' && priority) throw Error('connection');
    return [0, new Uint8Array([1])];
  }, Promise.resolve(false));
  assert.deepEqual(await read('files.txt'), [404, null]);
  assert.equal((await read('rebase.bin'))[0], 0);
  assert.equal((await read('image.bin'))[0], 0);
  assert.deepEqual(calls, [['files.txt', 'low'], ['rebase.bin', 'low'], ['rebase.bin', undefined], ['image.bin', undefined]]);
});

test('startup overlap respects measured latency and data-saving preferences', () => {
  assert.equal(shouldPrefetch({ latency: 5 }), false);
  assert.equal(shouldPrefetch({ latency: 120 }), true);
  assert.equal(shouldPrefetch({ force: true, saveData: true }), false);
  assert.equal(shouldPrefetch({ force: true, effectiveType: '3g' }), false);
  assert.equal(shouldPrefetch({ force: true, bypass: true }), false);
  assert.equal(shouldPrefetch({ force: true, latency: 5 }), true);
});
