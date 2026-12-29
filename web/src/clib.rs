//! The C library as the game knows it: 8-byte pointers and longs, Apple's layouts, "..." arguments on the stack.
use crate::*;
use std::cell::RefCell;

extern "C" { fn snprintf(b: *mut u8, n: usize, f: *const u8, ...) -> i32; fn strtod(s: *const u8, e: *mut u32) -> f64; fn strtof(s: *const u8, e: *mut u32) -> f32; }

// ---- printf ----
/// `next` gives the next argument, whatever its type: all are 8 bytes wide.
pub fn format(f: &[u8], mut next: impl FnMut() -> u64) -> Vec<u8> {
    let mut o = Vec::with_capacity(f.len() + 32); let mut i = 0;
    while i < f.len() {
        if f[i] != b'%' { o.push(f[i]); i += 1; continue }
        let s = i; i += 1; let (mut left, mut zero, mut flags) = (false, false, vec![]);
        while i < f.len() && b"-+ #0'".contains(&f[i]) { match f[i] { b'-' => left = true, b'0' => zero = true, b'\'' => {} x => flags.push(x) } i += 1 }
        let mut num = |i: &mut usize| -> Option<i64> { if f.get(*i) == Some(&b'*') { *i += 1; return Some(next() as i32 as i64) } let a = *i; while *i < f.len() && f[*i].is_ascii_digit() { *i += 1 } std::str::from_utf8(&f[a..*i]).unwrap().parse().ok() };
        let mut width = num(&mut i).unwrap_or(0); if width < 0 { left = true; width = -width }
        let prec = if f.get(i) == Some(&b'.') { i += 1; Some(num(&mut i).unwrap_or(0)).filter(|p| *p >= 0) } else { None };
        let (mut long, mut short) = (false, 0); while i < f.len() && b"hlqjztL".contains(&f[i]) { if f[i] == b'h' { short += 1 } else { long = true } i += 1 }
        let Some(&k) = f.get(i) else { o.extend(&f[s..]); break }; i += 1;
        let mut sign: Vec<u8> = vec![]; let mut plain = true;
        let mut body: Vec<u8> = match k {
            b'%' => { o.push(b'%'); continue }
            b'd' | b'i' => { let v = next(); let v = if long { v as i64 } else if short == 1 { v as i16 as i64 } else if short > 1 { v as i8 as i64 } else { v as i32 as i64 }; if v < 0 { sign.push(b'-') } else if flags.contains(&b'+') { sign.push(b'+') } else if flags.contains(&b' ') { sign.push(b' ') } v.unsigned_abs().to_string().into_bytes() }
            b'u' | b'x' | b'X' | b'o' => { let v = next(); let v = if long { v } else if short == 1 { v as u16 as u64 } else if short > 1 { v as u8 as u64 } else { v as u32 as u64 }; if flags.contains(&b'#') && v != 0 { sign.extend(match k { b'x' => &b"0x"[..], b'X' => b"0X", b'o' => b"0", _ => b"" }) } match k { b'u' => v.to_string(), b'x' => format!("{v:x}"), b'X' => format!("{v:X}"), _ => format!("{v:o}") }.into_bytes() }
            b'p' => { sign.extend(b"0x"); format!("{:x}", next()).into_bytes() }
            b'c' => { plain = false; let v = next(); if long { char::from_u32(v as u32).unwrap_or('?').to_string().into_bytes() } else { vec![v as u8] } }
            b's' | b'S' => { plain = false; let a = next(); if a == 0 { b"(null)".to_vec() } else if long || k == b'S' { wide(a).into_bytes() } else if let Some(p) = prec { let mut v = vec![]; while (v.len() as i64) < p { let b = unsafe { rd::<u8>(a + v.len() as u64) }; if b == 0 { break } v.push(b) } v } else { cstr(a).to_vec() } }
            b'@' => { plain = false; let a = next(); objc::string(a).into_bytes() }
            b'n' => { let a = next(); unsafe { if long { wr(a, o.len() as u64) } else { wr(a, o.len() as u32) } } continue }
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A' => {
                let v = f64::from_bits(next()); let mut spec = vec![b'%']; if flags.contains(&b'#') { spec.push(b'#') } let mut b = vec![0u8; 400];
                let n = unsafe { if let Some(p) = prec { spec.extend(b".*"); spec.extend([k, 0]); snprintf(b.as_mut_ptr(), b.len(), spec.as_ptr(), p as i32, v.abs()) } else { spec.extend([k, 0]); snprintf(b.as_mut_ptr(), b.len(), spec.as_ptr(), v.abs()) } };
                b.truncate(n.clamp(0, 399) as usize); if v.is_sign_negative() && !v.is_nan() { sign.push(b'-') } else if flags.contains(&b'+') { sign.push(b'+') } else if flags.contains(&b' ') { sign.push(b' ') } if !v.is_finite() { zero = false } plain = false; b }
            _ => { o.extend(&f[s..i]); continue }
        };
        if plain { if let Some(p) = prec { zero = false; if p == 0 && body == b"0" { body.clear() } while (body.len() as i64) < p { body.insert(0, b'0') } } }
        if zero && !left { while ((body.len() + sign.len()) as i64) < width { body.insert(0, b'0') } }
        let pad = (width - (body.len() + sign.len()) as i64).max(0) as usize;
        if !left { o.extend(std::iter::repeat_n(b' ', pad)) } o.extend(sign); o.extend(body); if left { o.extend(std::iter::repeat_n(b' ', pad)) }
    }
    o
}
/// The arguments from address `a` on.
pub fn args(mut a: u64) -> impl FnMut() -> u64 { move || { let v = unsafe { rd::<u64>(a) }; a += 8; v } }
pub fn wide(mut a: u64) -> String { let mut s = String::new(); unsafe { loop { let v = rd::<u32>(a); if v == 0 { return s } s.push(char::from_u32(v).unwrap_or('?')); a += 4 } } }
unsafe fn put(b: u64, n: usize, s: &[u8]) -> i32 { if n > 0 { let k = s.len().min(n - 1); std::ptr::copy_nonoverlapping(s.as_ptr(), b as usize as *mut u8, k); wr(b + k as u64, 0u8) } s.len() as i32 }

// ---- scanf ----
unsafe fn scan(s: &[u8], f: &[u8], mut next: impl FnMut() -> u64) -> i32 {
    let (mut i, mut p, mut n) = (0, 0, 0); let space = |p: &mut usize| while *p < s.len() && s[*p].is_ascii_whitespace() { *p += 1 };
    while i < f.len() {
        let k = f[i]; i += 1;
        if k.is_ascii_whitespace() { space(&mut p); continue }
        if k != b'%' { if s.get(p) != Some(&k) { return if n == 0 && p >= s.len() { -1 } else { n } } p += 1; continue }
        let skip = f.get(i) == Some(&b'*'); if skip { i += 1 } let a = i; while i < f.len() && f[i].is_ascii_digit() { i += 1 } let w: usize = std::str::from_utf8(&f[a..i]).unwrap().parse().unwrap_or(usize::MAX);
        let (mut long, mut short) = (false, 0); while i < f.len() && b"hlqjzt".contains(&f[i]) { if f[i] == b'h' { short += 1 } else { long = true } i += 1 }
        let k = f[i]; i += 1; if k == b'n' { let a = next(); if long { wr(a, p as u64) } else { wr(a, p as u32) } continue }
        if !matches!(k, b'c' | b'[' | b'%') { space(&mut p) } if p >= s.len() { return if n == 0 { -1 } else { n } }
        let end = p.saturating_add(w).min(s.len());
        match k {
            b'%' => { if s[p] != b'%' { return n } p += 1 }
            b'd' | b'i' | b'u' | b'x' | b'X' | b'o' => {
                let mut q = p; let neg = s[q] == b'-'; if neg || s[q] == b'+' { q += 1 } let mut base = match k { b'x' | b'X' => 16, b'o' => 8, _ => 10 };
                if (base == 16 || k == b'i') && q + 1 < end && s[q] == b'0' && s[q + 1] | 32 == b'x' { q += 2; base = 16 } else if k == b'i' && s.get(q) == Some(&b'0') { base = 8 }
                let b = q; let mut v = 0u64; while q < end { let Some(d) = (s[q] as char).to_digit(base) else { break }; v = v.wrapping_mul(base as u64).wrapping_add(d as u64); q += 1 } if q == b { return n } p = q; if neg { v = v.wrapping_neg() }
                if !skip { let a = next(); if long { wr(a, v) } else if short == 1 { wr(a, v as u16) } else if short > 1 { wr(a, v as u8) } else { wr(a, v as u32) } n += 1 } }
            b'f' | b'e' | b'g' | b'a' | b'E' | b'G' | b'F' => { let mut z = s[p..end].to_vec(); z.push(0); let mut e = 0u32; let v = strtod(z.as_ptr(), &mut e); let l = e as usize - z.as_ptr() as usize; if l == 0 { return n } p += l; if !skip { let a = next(); if long { wr(a, v) } else { wr(a, v as f32) } n += 1 } }
            b's' => { let b = p; while p < end && !s[p].is_ascii_whitespace() { p += 1 } if !skip { let a = next(); put(a, usize::MAX, &s[b..p]); n += 1 } }
            b'c' => { let l = if w == usize::MAX { 1 } else { w }; if p + l > s.len() { return n } if !skip { let a = next(); std::ptr::copy_nonoverlapping(s[p..].as_ptr(), a as usize as *mut u8, l); n += 1 } p += l }
            b'[' => { let not = f[i] == b'^'; if not { i += 1 } let b = i; i += 1; while f[i] != b']' { i += 1 } let set = &f[b..i]; i += 1;
                let has = |c: u8| { let mut j = 0; while j < set.len() { if j + 2 < set.len() && set[j + 1] == b'-' { if c >= set[j] && c <= set[j + 2] { return true } j += 3 } else { if set[j] == c { return true } j += 1 } } false };
                let b = p; while p < end && has(s[p]) != not { p += 1 } if p == b { return n } if !skip { let a = next(); put(a, usize::MAX, &s[b..p]); n += 1 } }
            _ => stop(&format!("scanf %{}", k as char)),
        }
    }
    n
}
// ---- numbers from text ----
unsafe fn integer(c: A, unsigned: bool) {
    let s = c.cstr(0); let mut p = 0; let mut base = c.u(2); while p < s.len() && s[p].is_ascii_whitespace() { p += 1 } let neg = s.get(p) == Some(&b'-'); if neg || s.get(p) == Some(&b'+') { p += 1 }
    if (base == 0 || base == 16) && s.len() > p + 2 && s[p] == b'0' && s[p + 1] | 32 == b'x' && s[p + 2].is_ascii_hexdigit() { p += 2; base = 16 } if base == 0 { base = if s.get(p) == Some(&b'0') { 8 } else { 10 } }
    let b = p; let (mut v, mut over) = (0u128, false); while p < s.len() { let Some(d) = (s[p] as char).to_digit(base) else { break }; v = v * base as u128 + d as u128; if v > u64::MAX as u128 { over = true; v = u64::MAX as u128 } p += 1 }
    if c.x(1) != 0 { wr(c.x(1), if p == b { c.x(0) } else { c.x(0) + p as u64 }) }
    let r = if unsigned { if over { set_errno(34); u64::MAX } else if neg { (v as u64).wrapping_neg() } else { v as u64 } } else { let m = if neg { 1u128 << 63 } else { (1u128 << 63) - 1 }; if v > m { set_errno(34); v = m } if neg { (v as u64).wrapping_neg() } else { v as u64 } }; c.ret(r)
}
unsafe fn real(s: u64, e: u64) -> f64 { let mut q = 0u32; let v = strtod(s as usize as *const u8, &mut q); if e != 0 { wr(e, q as u64) } v }
unsafe fn realf(s: u64, e: u64) -> f32 { let mut q = 0u32; let v = strtof(s as usize as *const u8, &mut q); if e != 0 { wr(e, q as u64) } v }
fn atoi(s: &[u8]) -> i64 { let s = s.trim_ascii_start(); let (neg, s) = match s.first() { Some(b'-') => (true, &s[1..]), Some(b'+') => (false, &s[1..]), _ => (false, s) }; let mut v = 0i64; for b in s { if !b.is_ascii_digit() { break } v = v.saturating_mul(10).saturating_add((b - b'0') as i64) } if neg { -v } else { v } }

thread_local! { static ERRNO: u64 = alloc(16); static SCRATCH: RefCell<[u64; 3]> = const { RefCell::new([0; 3]) }; }
pub fn set_errno(v: i32) { ERRNO.with(|e| unsafe { wr(*e, v) }) }
fn scratch(k: usize) -> u64 { SCRATCH.with_borrow_mut(|s| { if s[k] == 0 { s[k] = alloc(256) } s[k] }) }

#[cfg(not(feature = "guard"))]
unsafe fn resize(p: u64, n: usize) -> u64 { let n = n.max(1); let old = if p == 0 { 0 } else { malloc_usable_size(p as u32) }; let q = libc::realloc(p as usize as *mut _, n) as usize; if q == 0 { return 0 } let have = malloc_usable_size(q as u32); if have > old { std::ptr::write_bytes((q + old) as *mut u8, 0, have - old) } q as u64 }
#[cfg(feature = "guard")]
unsafe fn resize(p: u64, n: usize) -> u64 { let q = alloc(n); if p != 0 { let k = guard::look(p, "realloc").min(n); std::ptr::copy_nonoverlapping(p as usize as *const u8, q as usize as *mut u8, k); free(p) } q }

// ---- time ----
unsafe fn to_tm(p: u64, t: &libc::tm) { for (k, v) in [t.tm_sec, t.tm_min, t.tm_hour, t.tm_mday, t.tm_mon, t.tm_year, t.tm_wday, t.tm_yday, t.tm_isdst].iter().enumerate() { wr(p + 4 * k as u64, *v) } wr(p + 40, t.tm_gmtoff as i64); wr(p + 48, scratch(2)); }
unsafe fn from_tm(p: u64) -> libc::tm { let mut t: libc::tm = std::mem::zeroed(); let g = |k: u64| rd::<i32>(p + 4 * k); t.tm_sec = g(0); t.tm_min = g(1); t.tm_hour = g(2); t.tm_mday = g(3); t.tm_mon = g(4); t.tm_year = g(5); t.tm_wday = g(6); t.tm_yday = g(7); t.tm_isdst = g(8); t }
extern "C" { fn localtime_r(t: *const i64, r: *mut libc::tm) -> u32; fn gmtime_r(t: *const i64, r: *mut libc::tm) -> u32; }
unsafe fn broken_down(c: A, f: unsafe extern "C" fn(*const i64, *mut libc::tm) -> u32) { let t = rd::<i64>(c.x(0)); let mut m = std::mem::zeroed(); f(&t, &mut m); let p = scratch(1); to_tm(p, &m); c.ret(p) }
unsafe fn date(c: A) { let t = from_tm(c.x(3)); c.ret(libc::strftime(c.p(0), c.n(1), c.p(2), &t) as u64) }

fn rune(c: u32) -> u32 { match c { 0..=8 | 14..=31 | 127 => 0x200, 9 => 0x24200, 10..=13 => 0x4200, 32 => 0x64000, 48..=57 => 0x50c00 + c - 48, 65..=70 => 0x58900 + c - 55, 71..=90 => 0x48900, 97..=102 => 0x51900 + c - 87, 103..=122 => 0x41900, 33..=126 => 0x42800, _ => 0 } }
unsafe fn sort(c: A) { let (b, n, w, f) = (c.n(0), c.n(1), c.n(2), c.x(3)); crate::sort::qsort(b, n, w, &mut |x, y| c.call(f, &[x as u64, y as u64]) as i32) }
fn utf8(c: A, dst: u64, s: u64, n: usize) -> i64 { if s == 0 { return 0 } if n == 0 { return -2 } unsafe { let b = rd::<u8>(s); if b < 128 { if dst != 0 { wr(dst, b as u32) } return (b != 0) as i64 } let l = if b >= 0xf0 { 4 } else if b >= 0xe0 { 3 } else { 2 }; if l > n { return -2 } let _ = c; match std::str::from_utf8(bytes(s, l)) { Ok(t) => { if dst != 0 { wr(dst, t.chars().next().unwrap() as u32) } l as i64 } _ => { set_errno(92); -1 } } } }

/// Data the game reads directly.
pub fn data(s: &str) -> Option<u64> {
    static M: std::sync::Mutex<Option<std::collections::HashMap<String, u64>>> = std::sync::Mutex::new(None); let mut m = M.lock().unwrap(); let m = m.get_or_insert_with(Default::default); if let Some(a) = m.get(s) { return Some(*a) }
    unsafe {
        let a = match s {
            "___stack_chk_guard" => { let p = alloc(8); wr(p, 0x5bd1_e995_9e37_79b9u64); p }
            "__DefaultRuneLocale" => { let p = alloc(3208); for c in 0..256u32 { wr(p + 60 + 4 * c as u64, rune(c)); wr(p + 1084 + 4 * c as u64, if c < 128 { (c as u8).to_ascii_lowercase() as u32 } else { c }); wr(p + 2108 + 4 * c as u64, if c < 128 { (c as u8).to_ascii_uppercase() as u32 } else { c }) } p }
            "___stderrp" | "___stdoutp" | "___stdinp" => { let p = alloc(8); wr(p, files::standard(s != "___stdinp")); p }
            "___mb_cur_max" => { let p = alloc(8); wr(p, 4u32); p }
            _ => return None,
        }; m.insert(s.into(), a); Some(a)
    }
}

// Computed with double precision and rounded once: closest to Apple's results (measured), and the same on every device.
system! { math;
    "_sinf" => |c| c.retf((c.f(0) as f64).sin() as f32); "_cosf" => |c| c.retf((c.f(0) as f64).cos() as f32); "_tanf" => |c| c.retf((c.f(0) as f64).tan() as f32); "_sin" => |c| c.retd(c.d(0).sin()); "_cos" => |c| c.retd(c.d(0).cos());
    "_acos" => |c| c.retd(c.d(0).acos()); "_acosf" => |c| c.retf((c.f(0) as f64).acos() as f32); "_asinf" => |c| c.retf((c.f(0) as f64).asin() as f32); "_atanf" => |c| c.retf((c.f(0) as f64).atan() as f32); "_atan2f" => |c| c.retf((c.f(0) as f64).atan2(c.f(1) as f64) as f32);
    "_exp2f" => |c| c.retf((c.f(0) as f64).exp2() as f32); "_expf" => |c| c.retf((c.f(0) as f64).exp() as f32); "___exp10f" => |c| c.retf(10f64.powf(c.f(0) as f64) as f32); "_fmod" => |c| c.retd(c.d(0) % c.d(1)); "_fmodf" => |c| c.retf(c.f(0) % c.f(1));
    "_ldexp" => |c| c.retd(libc_ldexp(c.d(0), c.i(0))); "_ldexpf" => |c| c.retf(libc_ldexp(c.f(0) as f64, c.i(0)) as f32); "_log" => |c| c.retd(c.d(0).ln()); "_logf" => |c| c.retf((c.f(0) as f64).ln() as f32); "_log10f" => |c| c.retf((c.f(0) as f64).log10() as f32);
    "_pow" => |c| c.retd(c.d(0).powf(c.d(1))); "_powf" => |c| c.retf((c.f(0) as f64).powf(c.f(1) as f64) as f32);
    "___sincosf_stret" => |c| { let a = c.f(0) as f64; c.setf(0, a.sin() as f32); c.setf(1, a.cos() as f32) };
    "___sincos_stret" => |c| { let a = c.d(0); c.setd(0, a.sin()); c.setd(1, a.cos()) };
}
extern "C" { #[link_name = "ldexp"] fn libc_ldexp(a: f64, n: i32) -> f64; }

system! { find;
    "_malloc" => |c| c.ret(alloc(c.n(0))); "_calloc" => |c| c.ret(alloc(c.n(0) * c.n(1))); "_free" => |c| free(c.x(0));
    "_realloc" => |c| c.ret(resize(c.x(0), c.n(1)));
    "_memcpy" | "___memcpy_chk" | "_memmove" => |c| std::ptr::copy(c.p::<u8>(1), c.p::<u8>(0), c.n(2));
    "_memset" => |c| std::ptr::write_bytes(c.p::<u8>(0), c.x(1) as u8, c.n(2)); "_bzero" => |c| std::ptr::write_bytes(c.p::<u8>(0), 0, c.n(1));
    "_memset_pattern16" => |c| { let p = rd::<[u8; 16]>(c.x(1)); let (d, n) = (c.x(0), c.n(2)); let mut k = 0; while k + 16 <= n { wr(d + k as u64, p); k += 16 } std::ptr::copy_nonoverlapping(p.as_ptr(), (d as usize + k) as *mut u8, n - k) };
    "_memcmp" => |c| c.reti(libc::memcmp(c.p(0), c.p(1), c.n(2))); "_memchr" => |c| c.ret(libc::memchr(c.p(0), c.i(1), c.n(2)) as usize as u64);
    "_wmemchr" => |c| { let v = c.u(1); let r = (0..c.x(2)).map(|k| c.x(0) + 4 * k).find(|a| rd::<u32>(*a) == v).unwrap_or(0); c.ret(r) };
    "_wcslen" => |c| { let mut n = 0; while rd::<u32>(c.x(0) + 4 * n) != 0 { n += 1 } c.ret(n) };
    "_strlen" => |c| c.ret(libc::strlen(c.p(0)) as u64); "_strcmp" => |c| c.reti(libc::strcmp(c.p(0), c.p(1))); "_strncmp" => |c| c.reti(libc::strncmp(c.p(0), c.p(1), c.n(2))); "_strcasecmp" => |c| c.reti(libc::strcasecmp(c.p(0), c.p(1)));
    "_strcpy" => |c| { libc::strcpy(c.p(0), c.p(1)); }; "_strncpy" => |c| { libc::strncpy(c.p(0), c.p(1), c.n(2)); }; "_strcat" => |c| { libc::strcat(c.p(0), c.p(1)); };
    "_strchr" => |c| c.ret(libc::strchr(c.p(0), c.i(1)) as usize as u64); "_strstr" => |c| c.ret(libc::strstr(c.p(0), c.p(1)) as usize as u64); "_strtok" => |c| c.ret(libc::strtok(c.p(0), c.p(1)) as usize as u64);
    "_strerror" => |c| c.ret(cdup(format!("error {}", c.i(0)).as_bytes())); "_strerror_r" => |c| { let s = format!("error {}", c.i(0)); put(c.x(1), c.n(2), s.as_bytes()); c.ret(0) };
    "_atoi" => |c| c.reti(atoi(c.cstr(0)) as i32); "_atoll" => |c| c.retl(atoi(c.cstr(0))); "_atof" => |c| c.retd(real(c.x(0), 0));
    "_strtol" | "_strtoll" => |c| integer(c, false); "_strtoul" | "_strtoull" => |c| integer(c, true); "_strtod" | "_strtod_l" | "_strtold_l" => |c| c.retd(real(c.x(0), c.x(1))); "_strtof_l" => |c| c.retf(realf(c.x(0), c.x(1)));
    "_snprintf" => |c| { let s = format(c.cstr(2), args(c.rest())); c.reti(put(c.x(0), c.n(1), &s)) }; "_sprintf" => |c| { let s = format(c.cstr(1), args(c.rest())); c.reti(put(c.x(0), usize::MAX, &s)) };
    "_snprintf_l" => |c| { let s = format(c.cstr(3), args(c.rest())); c.reti(put(c.x(0), c.n(1), &s)) }; "_asprintf_l" => |c| { let s = format(c.cstr(2), args(c.rest())); wr(c.x(0), cdup(&s)); c.reti(s.len() as i32) };
    "_vsnprintf" => |c| { let s = format(c.cstr(2), args(c.x(3))); c.reti(put(c.x(0), c.n(1), &s)) };
    "_swprintf" => |c| { let s = String::from_utf8_lossy(&format(wide(c.x(2)).as_bytes(), args(c.rest()))).into_owned(); let (b, n) = (c.x(0), c.n(1)); let l = s.chars().count(); if l >= n { return c.reti(-1) } for (k, x) in s.chars().chain(['\0']).enumerate() { wr(b + 4 * k as u64, x as u32) } c.reti(l as i32) };
    "_printf" => |c| { let s = format(c.cstr(0), args(c.rest())); log!("{}", String::from_utf8_lossy(&s).trim_end()) }; "_puts" => |c| log!("{}", c.str(0)); "_putchar" => |c| {};
    "_sscanf" => |c| { let n = scan(c.cstr(0), c.cstr(1), args(c.rest())); c.reti(n) };
    "_qsort" => |c| sort(c);
    "_bsearch" => |c| { let (k, b, n, w, f) = (c.x(0), c.x(1), c.x(2), c.x(3), c.x(4)); let (mut l, mut h) = (0, n); while l < h { let m = (l + h) / 2; let r = c.call(f, &[k, b + m * w]) as i32; if r == 0 { return c.ret(b + m * w) } if r < 0 { h = m } else { l = m + 1 } } c.ret(0) };
    "_rand" => |c| c.reti(game::random()); "_srand" => |c| game::seed(c.u(0)); "_arc4random" => |c| c.ret(if game::testing() { game::counted() } else { (service::random() * 4294967296.0) as u64 });
    "_abort" => |c| stop("the game gave up (abort)"); "_exit" => |c| game::quit(c.i(0)); "___stack_chk_fail" => |c| stop("stack damaged"); "___chkstk_darwin" => |c| {}; "_system" => |c| c.reti(-1);
    "___assert_rtn" => |c| stop(&format!("assertion failed: {} in {}:{} {}", c.str(3), c.str(1), c.i(2), c.str(0)));
    "___error" => |c| c.ret(ERRNO.with(|e| *e));
    "_time" => |c| { let t = (game::now() / 1e6) as i64; if c.x(0) != 0 { wr(c.x(0), t) } c.retl(t) }; "_gettimeofday" => |c| { let t = game::now(); wr(c.x(0), (t / 1e6) as i64); wr(c.x(0) + 8, (t % 1e6) as i32); c.ret(0) };
    "_ftime" => |c| { let t = game::now(); wr(c.x(0), (t / 1e6) as i64); wr(c.x(0) + 8, (t / 1e3 % 1e3) as u16); wr(c.x(0) + 10, 0u32); c.ret(0) }; "_clock" => |c| c.ret(game::cpu() as u64);
    "_clock_gettime" => |c| { let t = if c.i(0) == 0 { game::now() } else { game::uptime() }; wr(c.x(1), (t / 1e6) as i64); wr(c.x(1) + 8, (t % 1e6 * 1e3) as i64); c.ret(0) }; "_clock_gettime_nsec_np" => |c| c.ret((game::uptime() * 1e3) as u64);
    "_localtime" => |c| broken_down(c, localtime_r); "_gmtime" => |c| broken_down(c, gmtime_r); "_difftime" => |c| c.retd((c.x(0) as i64 - c.x(1) as i64) as f64); "_strftime" | "_strftime_l" => |c| date(c);
    "___maskrune" => |c| c.ret((rune(c.u(0)) & c.u(1)) as u64); "___tolower" => |c| c.ret(char::from_u32(c.u(0)).map(|x| x.to_ascii_lowercase() as u32).unwrap_or(c.u(0)) as u64); "___toupper" => |c| c.ret(char::from_u32(c.u(0)).map(|x| x.to_ascii_uppercase() as u32).unwrap_or(c.u(0)) as u64);
    "____mb_cur_max_l" => |c| c.ret(4); "_mbrlen_l" => |c| c.retl(utf8(c, 0, c.x(0), c.n(1))); "_mbrtowc_l" | "_mbtowc_l" => |c| c.retl(utf8(c, c.x(0), c.x(1), c.n(2)));
    "_wcrtomb_l" => |c| { if c.x(0) == 0 { return c.ret(1) } let s = char::from_u32(c.u(1)).unwrap_or('?').to_string(); std::ptr::copy_nonoverlapping(s.as_ptr(), c.p(0), s.len()); c.ret(s.len() as u64) };
    "_mbsrtowcs_l" => |c| { let s = String::from_utf8_lossy(cstr(rd::<u64>(c.x(1)))).into_owned(); if c.x(0) != 0 { for (k, x) in s.chars().chain(['\0']).take(c.n(2)).enumerate() { wr(c.x(0) + 4 * k as u64, x as u32) } wr(c.x(1), 0u64) } c.ret(s.chars().count() as u64) };
    "_mbsnrtowcs_l" => |c| { let p = rd::<u64>(c.x(1)); let s = String::from_utf8_lossy(bytes(p, c.n(2))).into_owned(); let mut n = 0; for x in s.chars().take(c.n(3)) { if c.x(0) != 0 { wr(c.x(0) + 4 * n, x as u32) } n += 1 } if c.x(0) != 0 { wr(c.x(1), p + c.x(2)) } c.ret(n) };
    "_wcsnrtombs_l" => |c| { let p = rd::<u64>(c.x(1)); let mut o = 0u64; let mut k = 0; while k < c.x(2) { let s = char::from_u32(rd::<u32>(p + 4 * k)).unwrap_or('?').to_string(); if o + s.len() as u64 > c.x(3) { break } if c.x(0) != 0 { std::ptr::copy_nonoverlapping(s.as_ptr(), (c.x(0) + o) as usize as *mut u8, s.len()) } o += s.len() as u64; k += 1 } if c.x(0) != 0 { wr(c.x(1), p + 4 * k) } c.ret(o) };
    "_freelocale" | "_catclose" | "_dlclose" => |c| c.ret(0); "_catopen" => |c| c.retl(-1); "_catgets" => |c| c.ret(c.x(3)); "_dlopen" => |c| c.ret(0); "_dlsym" => |c| c.ret(0); "__availability_version_check" => |c| c.ret(1);
    "dyld_stub_binder" | "___gxx_personality_v0" | "__ZN10__cxxabiv119__getExceptionClassEPK17_Unwind_Exception" | "__ZN10__cxxabiv121__isOurExceptionClassEPK17_Unwind_Exception" => |c| c.ret(0);
    "___cxa_atexit" | "__tlv_atexit" => |c| c.ret(0); "___cxa_uncaught_exceptions" => |c| c.ret(0); "___cxa_get_globals_fast" => |c| c.ret(scratch(0));
}
extern "C" { fn malloc_usable_size(p: u32) -> usize; }

/// Bytes in use, and what they are made of: for finding memory that is never given back.
pub fn in_use() -> usize { #[repr(C)] struct Info { a: [i32; 10] } extern "C" { fn mallinfo() -> Info; } unsafe { mallinfo().a[7] as u32 as usize } }
