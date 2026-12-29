//! qsort with the same order of equal elements as on a Mac (Bentley & McIlroy, as in BSD): objects of equal height keep the game's order.
pub unsafe fn qsort(a: usize, n: usize, w: usize, cmp: &mut dyn FnMut(usize, usize) -> i32) { if n > 1 && w > 0 { part(a, n, w, cmp, 2 * (n.ilog2() as i32)) } }
unsafe fn swap(a: usize, b: usize, n: usize) { if a != b && n > 0 { std::ptr::swap_nonoverlapping(a as *mut u8, b as *mut u8, n) } }
fn med(a: usize, b: usize, c: usize, cmp: &mut dyn FnMut(usize, usize) -> i32) -> usize { if cmp(a, b) < 0 { if cmp(b, c) < 0 { b } else if cmp(a, c) < 0 { c } else { a } } else if cmp(b, c) > 0 { b } else if cmp(a, c) < 0 { a } else { c } }
unsafe fn insert(a: usize, n: usize, w: usize, cmp: &mut dyn FnMut(usize, usize) -> i32, limit: usize) -> bool {
    let mut swaps = 0; let mut m = a + w; while m < a + n * w { let mut l = m; while l > a && cmp(l - w, l) > 0 { swap(l, l - w, w); l -= w; swaps += 1; if swaps > limit { return false } } m += w } true
}
unsafe fn part(mut a: usize, mut n: usize, w: usize, cmp: &mut dyn FnMut(usize, usize) -> i32, mut depth: i32) {
    loop {
        if depth <= 0 { return heap(a, n, w, cmp) } depth -= 1; if n <= 7 { insert(a, n, w, cmp, usize::MAX); return }
        let mut m = a + n / 2 * w; { let (mut l, mut e) = (a, a + (n - 1) * w); if n > 40 { let d = n / 8 * w; l = med(l, l + d, l + 2 * d, cmp); m = med(m - d, m, m + d, cmp); e = med(e - 2 * d, e - d, e, cmp) } m = med(l, m, e, cmp) }
        swap(a, m, w); let (mut pa, mut pb) = (a + w, a + w); let (mut pc, mut pd) = (a + (n - 1) * w, a + (n - 1) * w); let mut moved = false;
        loop {
            while pb <= pc { let r = cmp(pb, a); if r > 0 { break } if r == 0 { moved = true; swap(pa, pb, w); pa += w } pb += w }
            while pb <= pc { let r = cmp(pc, a); if r < 0 { break } if r == 0 { moved = true; swap(pc, pd, w); pd -= w } pc -= w }
            if pb > pc { break } swap(pb, pc, w); moved = true; pb += w; pc -= w;
        }
        let e = a + n * w; let r = (pa - a).min(pb - pa); swap(a, pb - r, r); let r = (pd - pc).min(e - pd - w); swap(pb, e - r, r);
        if !moved && insert(a, n, w, cmp, 1 + n / 4) { return }
        let r = pb - pa; if r > w { part(a, r / w, w, cmp, depth) } let r = pd - pc; if r > w { a = e - r; n = r / w } else { return }
    }
}
/// Only for lists made to be difficult.
unsafe fn heap(a: usize, n: usize, w: usize, cmp: &mut dyn FnMut(usize, usize) -> i32) {
    let mut sift = |mut i: usize, n: usize| loop { let mut c = 2 * i + 1; if c >= n { break } if c + 1 < n && cmp(a + c * w, a + (c + 1) * w) < 0 { c += 1 } if cmp(a + i * w, a + c * w) >= 0 { break } swap(a + i * w, a + c * w, w); i = c };
    for i in (0..n / 2).rev() { sift(i, n) } for e in (1..n).rev() { swap(a, a + e * w, w); sift(0, e) }
}
