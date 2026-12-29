#!/usr/bin/env python3
"""Compares two recordings of the harness (player and level memory after every physics step).
  compare.py original.bin converted.bin [second-original.bin]   words that already differ between two original runs are ignored"""
import array, struct, sys
PL, LA = 0xbf0 // 8, 14904 // 8; W = 1 + PL + LA
def load(p): a = array.array('Q'); a.frombytes(open(p, 'rb').read()); return a, len(a) // W
def where(k): return f'player+{(k-1)*8:#x}' if k <= PL else f'level+{(k-1-PL)*8:#x}'
def val(x): b = struct.pack('<Q', x); return f'{x:016x} (floats {struct.unpack("<2f", b)[0]:.9g}, {struct.unpack("<2f", b)[1]:.9g}; double {struct.unpack("<d", b)[0]:.17g})'
a, n = load(sys.argv[1]); b, m = load(sys.argv[2]); noise = set()
if len(sys.argv) > 3:
    c, q = load(sys.argv[3])
    for s in range(min(n, q)):
        x, y = a[s*W:(s+1)*W], c[s*W:(s+1)*W]
        if x != y: noise |= {k for k in range(W) if x[k] != y[k]}
    print(f'original against itself: {n} and {q} steps, {len(noise)} of {W} words vary by themselves:', ' '.join(where(k) for k in sorted(noise)[:14]))
first = {}
for s in range(min(n, m)):
    x, y = a[s*W:(s+1)*W], b[s*W:(s+1)*W]
    if x != y:
        for k in range(W):
            if x[k] != y[k] and k not in noise and k not in first: first[k] = (s, x[k], y[k])
print(f'original {n} steps, converted {m} steps; compared {min(n, m) * (W - len(noise)):,} values')
if n == m and not first: print('IDENTICAL'); sys.exit(0)
for k, (s, x, y) in sorted(first.items(), key=lambda t: t[1][0])[:12]: print(f'  step {s} {where(k)}: original {val(x)}\n' + ' ' * 24 + f'converted {val(y)}')
print(f'DIFFERENT: {len(first)} words'); sys.exit(1)
