//! gdw — runs the converted game in a browser. The game lives in a worker with real threads (shared memory); everything a Mac would
//! offer is here, looked up by the names the game asks for. Pointers in the game's memory are 8 bytes, the upper half is zero.
#[path = "../../app/src/ctx.rs"]
#[allow(dead_code)]
mod ctx;
#[path = "../../app/src/eh.rs"]
#[allow(dead_code)]
mod eh;
#[path = "../../src/hooks.rs"]
#[allow(dead_code)]
mod hooks;
#[path = "../../app/src/harness.rs"]
mod harness;
mod audio;
mod clib;
mod fallback_assets;
mod files;
mod game;
mod gl;
mod mac;
mod net;
mod objc;
mod pictures;
mod service;
mod sort;
mod testing;
mod text;
mod threads;
use ctx::*;
mod clock { pub use crate::game::{restart, seed as f_srand}; }
mod frames { pub static WANT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX); }

pub fn trace() -> bool { false }
#[macro_export]
macro_rules! log { ($($a:tt)*) => { $crate::service::log(&format!($($a)*)) } }

// ---- the registers seen from a system function: arguments in, result out ----
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct A(pub *mut C);
impl A {
    pub fn x(self, i: usize) -> u64 { unsafe { (&raw const (*self.0).x[i]).read_volatile() } } // all 8 bytes: see W64 in runtime/rt.h
    pub fn i(self, i: usize) -> i32 { self.x(i) as i32 }
    pub fn u(self, i: usize) -> u32 { self.x(i) as u32 }
    pub fn n(self, i: usize) -> usize { self.x(i) as usize }
    pub fn p<T>(self, i: usize) -> *mut T { self.x(i) as usize as *mut T }
    pub fn f(self, i: usize) -> f32 { unsafe { (&raw const (*self.0).v[i]).read_volatile().s() } }
    pub fn d(self, i: usize) -> f64 { unsafe { (&raw const (*self.0).v[i]).read_volatile().d() } }
    pub fn cstr(self, i: usize) -> &'static [u8] { cstr(self.x(i)) }
    pub fn str(self, i: usize) -> String { String::from_utf8_lossy(self.cstr(i)).into_owned() }
    /// Arguments on the stack: the ninth and following, and everything behind "...".
    pub fn stack(self, i: usize) -> u64 { unsafe { rd::<u64>((*self.0).sp + 8 * i as u64) } }
    pub fn rest(self) -> u64 { unsafe { (*self.0).sp } }
    pub fn ret(self, v: u64) { unsafe { (*self.0).x[0] = v } }
    pub fn reti(self, v: i32) { self.ret(v as u32 as u64) }
    pub fn retl(self, v: i64) { self.ret(v as u64) }
    pub fn retf(self, v: f32) { unsafe { (*self.0).v[0] = V::of(v) } }
    pub fn retd(self, v: f64) { self.setd(0, v) }
    pub fn setd(self, i: usize, v: f64) { unsafe { (*self.0).v[i] = V([v.to_bits(), 0]) } }
    pub fn setf(self, i: usize, v: f32) { unsafe { (*self.0).v[i] = V::of(v) } }
    pub fn setx(self, i: usize, v: u64) { unsafe { (*self.0).x[i] = v } }
    /// Calls a function pointer of the game (or one of ours).
    pub unsafe fn call(self, f: u64, a: &[u64]) -> u64 { for (i, v) in a.iter().enumerate() { self.setx(i, *v) } call_indirect(self.0, f); self.x(0) }
}
pub unsafe fn rd<T>(a: u64) -> T { (a as usize as *const T).read_unaligned() }
pub unsafe fn wr<T>(a: u64, v: T) { (a as usize as *mut T).write_unaligned(v) }
pub fn cstr(a: u64) -> &'static [u8] { if a == 0 { return b"" } unsafe { std::ffi::CStr::from_ptr(a as usize as *const _).to_bytes() } }
pub fn bytes(a: u64, n: usize) -> &'static [u8] { if n == 0 { return &[] } unsafe { std::slice::from_raw_parts(a as usize as *const u8, n) } }
#[cfg(not(feature = "guard"))]
pub fn alloc(n: usize) -> u64 { unsafe { libc::calloc(1, n.max(1)) as usize as u64 } }
#[cfg(not(feature = "guard"))]
pub fn free(a: u64) { unsafe { libc::free(a as usize as *mut _) } }
#[cfg(feature = "guard")]
pub use guard::{alloc, free};
/// For tests (feature "guard"): every block has marked borders that are looked at when it is given back, and returned memory is filled
/// with nonsense and kept back for a while, so that writing too far and using something after its end show up where they happen.
#[cfg(feature = "guard")]
pub mod guard {
    use super::*; use std::sync::Mutex; use std::collections::VecDeque;
    const LIVE: u64 = 0x5afe_b10c_5afe_b10c; const DEAD: u64 = 0xdead_b10c_dead_b10c; const EDGE: u8 = 0xE7; pub const PAD: usize = 32;
    static KEPT: Mutex<(VecDeque<(u64, usize)>, usize)> = Mutex::new((VecDeque::new(), 0));
    pub fn alloc(n: usize) -> u64 { unsafe { let p = libc::calloc(1, n + 2 * PAD) as usize as u64; if p == 0 { return 0 } wr(p, LIVE); wr(p + 8, n as u64); std::ptr::write_bytes((p + 16) as usize as *mut u8, EDGE, PAD - 16); std::ptr::write_bytes((p as usize + PAD + n) as *mut u8, EDGE, PAD); p + PAD as u64 } }
    pub fn size(a: u64) -> usize { unsafe { rd::<u64>(a - PAD as u64 + 8) as usize } }
    pub fn look(a: u64, what: &str) -> usize { unsafe { let p = a - PAD as u64; let m = rd::<u64>(p); if m != LIVE { stop(&format!("{what}: {a:#x} is {}", if m == DEAD { "given back already" } else { "no block" })) } let n = rd::<u64>(p + 8) as usize; for (from, k) in [(p + 16, PAD - 16), (a + n as u64, PAD)] { if let Some(i) = bytes(from, k).iter().position(|b| *b != EDGE) { stop(&format!("{what}: block {a:#x} of {n} bytes was overwritten {} it, at {i}: {:x?}", if from < a { "before" } else { "behind" }, bytes(from, k))) } } n } }
    /// Who points at this address? Logs every live block that contains it, with its first word (the kind of object).
    pub fn holders(t: u64) { unsafe { let end = (core::arch::wasm32::memory_size(0) * 65536) as u64; let mut a = img(); let mut n = 0; while a + 8 <= end { if rd::<u64>(a) == t && n < 60 { let mut b = a & !15; let mut k = 0; while b > 0x2000000 && k < 200000 && !(rd::<u64>(b) == LIVE && b + 32 + rd::<u64>(b + 8) > a) { b -= 16; k += 1; if rd::<u64>(b) == DEAD && b + 32 + rd::<u64>(b + 8) > a { break } } let live = rd::<u64>(b) == LIVE; if live { let o = b + PAD as u64; let v = rd::<u64>(o); let name = if v > img() && v < img() + 0x2000000 { let f = rd::<u64>(v + 16); if f > img() && f < img() + 0x2000000 { name_of(f) } else { String::new() } } else { String::new() }; log!("  held by block {o:#x} size {} at +{:#x}, kind {:#x} {name}", rd::<u64>(b + 8), a - o, v.wrapping_sub(img())); n += 1 } else if a < 0x2000000 { log!("  held by the game's data at {:#x}", a - img()); n += 1 } } a += 8 } log!("  {n} places") } }
    pub fn free(a: u64) { if a == 0 { return } unsafe {
        let n = look(a, "free"); let p = a - PAD as u64; wr(p, DEAD); std::ptr::write_bytes(a as usize as *mut u8, 0xD5, n); let mut k = KEPT.lock().unwrap(); k.0.push_back((a, n)); k.1 += n;
        while k.1 > 48 << 20 || k.0.len() > 60000 { let (a, n) = k.0.pop_front().unwrap(); k.1 -= n; if let Some(i) = bytes(a, n).iter().position(|b| *b != 0xD5) { let w: Vec<u64> = (0..4).map(|j| rd::<u64>(a + (i as u64 & !7) + 8 * j)).collect(); drop(k); stop(&format!("block {a:#x} of {n} bytes was written to after its end, at {i}: {w:x?}")) } libc::free((a - PAD as u64) as usize as *mut _) }
    } }
}
/// A copy with a zero at the end, as C wants it.
pub fn cdup(s: &[u8]) -> u64 { let p = alloc(s.len() + 1); unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), p as usize as *mut u8, s.len()) } p }

/// System functions by name.
#[macro_export]
macro_rules! system { ($f:ident; $($($n:literal)|+ => |$c:ident| $b:expr;)*) => {
    pub fn $f(s: &str) -> Option<$crate::ctx::Func> { Some(match s { $($($n)|+ => { #[allow(unused_unsafe, unused_variables)] unsafe extern "C-unwind" fn f(c: *mut $crate::ctx::C) { let $c = $crate::A(c); $b; } f })* _ => return None }) }
} }

pub const HOST: u64 = 1 << 33;
pub fn address(f: Func) -> u64 { HOST | f as usize as u64 }
pub unsafe extern "C-unwind" fn call_indirect(c: *mut C, t: u64) {
    let k = if t >> 32 != 0 { t as u32 } else if t < img() { stop(&format!("call of a null function ({t:#x})")) } else { rd::<u32>(t) };
    if k == 0 { stop(&format!("call into the middle of {}", name_of(t))) }
    std::mem::transmute::<usize, Func>(k as usize)(c)
}
pub unsafe fn can_catch(f: u64, ti: u64, thrown: u64, o: &mut u64) -> bool { threads::me().call(f, &[ti, thrown, o as *mut u64 as usize as u64]) & 255 != 0 }
pub fn name_of(a: u64) -> String { if a >= img() && a < img() + 0x2000000 { format!("{:#x} {}", a - img(), fn_name(fn_at(a - img()))) } else { format!("{a:#x}") } }
extern "C" { fn js_stack(); }
pub fn stack() { unsafe { js_stack() } }
pub fn stop(why: &str) -> ! { log!("STOP: {why}"); stack(); service::fatal(why); unsafe { libc::abort() } }
#[no_mangle]
unsafe extern "C" fn rt_trap(_: *mut C, at: u64, why: *const std::ffi::c_char) -> ! { stop(&format!("stopped at {at:#x}: {}", text(why))) }
extern "C" { fn eh_jmpbuf_size() -> i32; fn eh_longjmp(b: u32, v: i32) -> !; }
#[no_mangle]
unsafe extern "C" fn rt_jmpbuf(b: u64) -> *mut libc::c_void { let p = libc::malloc(eh_jmpbuf_size() as usize); wr(b, p as usize as u64); p }
unsafe extern "C-unwind" fn long_jump(c: *mut C) { let c = A(c); eh_longjmp(rd::<u64>(c.x(0)) as u32, c.i(1)) }
/// The converted version of a watched function was called; `o` is its own code.
#[no_mangle]
unsafe extern "C-unwind" fn rt_hook(c: *mut C, k: u32, o: Func) { game::hook(c, k as usize, o) }

extern "C" { static mut rt_sys: Func; } // the converter's table: one place per system function

fn own(s: &str) -> Option<Func> {
    Some(match s { "___cxa_allocate_exception" => eh::alloc, "___cxa_free_exception" => eh::free, "___cxa_throw" => eh::throw, "___cxa_begin_catch" => eh::begin, "___cxa_end_catch" => eh::end, "___cxa_rethrow" => eh::rethrow,
        "__Unwind_Resume" => eh::resume, "_longjmp" => long_jump, _ => return None })
}
fn function(s: &str) -> Option<Func> { own(s).or_else(|| threads::find(s)).or_else(|| game::find(s)) }
fn system_function(s: &str) -> Option<Func> { clib::find(s).or_else(|| clib::math(s)).or_else(|| files::find(s)).or_else(|| gl::find(s)).or_else(|| objc::find(s)).or_else(|| objc::sends(s)).or_else(|| mac::find(s)).or_else(|| pictures::find(s)).or_else(|| audio::find(s)).or_else(|| net::find(s)) }
pub fn symbol(s: &str) -> u64 {
    if let Some(f) = function(s) { return address(f) }
    if let Some(o) = exports().get(s) { return img() + *o as u64 }
    if let Some(f) = system_function(s) { return address(f) }
    clib::data(s).or_else(|| objc::data(s)).unwrap_or(0)
}
unsafe extern "C-unwind" fn missing(_: *mut C) { stop("a system function that does not exist here was called") }

unsafe fn load() {
    let i = img(); service::fetch_into("image.bin", i); // memory is empty before
    let rb = service::file("rebase.bin").expect("rebase.bin");
    for o in rb.chunks_exact(4) { let q = i + u32::from_le_bytes(o.try_into().unwrap()) as u64; wr(q, rd::<u64>(q).wrapping_add(i.wrapping_sub(BASE))) }
    let mut lost = vec![]; let mut weak = std::collections::HashMap::new(); let mut known = std::collections::HashMap::new();
    for b in binds() { let q = i + b.at as u64; let n = text(b.sym); let s = *known.entry(n).or_insert_with(|| symbol(n));
        if s != 0 { wr(q, s.wrapping_add(b.add as u64)) } else { let v = rd::<u64>(q); if v >= i && v < i + 0x2000000 { weak.insert(n, v); } else { lost.push(n); wr(q, address(missing)) } } }
    for (k, o) in fn_off().iter().enumerate() { wr(i + *o as u64, func(k) as usize as u32) }
    let names = imports();
    for (k, n) in names.iter().enumerate() {
        let a = match symbol(n) { 0 => weak.get(n).copied().unwrap_or(0), a => a };
        *(&raw mut rt_sys).add(k) = (if a == 0 { lost.push(n); missing } else if a >> 32 != 0 { std::mem::transmute::<usize, Func>(a as u32 as usize) } else { std::mem::transmute::<usize, Func>(rd::<u32>(a) as usize) });
    }
    lost.sort(); lost.dedup(); log!("{} functions, {} system functions, missing: {lost:?}", fn_count(), names.len());
    objc::load();
}
/// Calls into the game from outside; an exception nobody catches is the end.
pub fn enter(what: &str, f: u64, a: &[u64]) -> u64 {
    unsafe { let c = threads::me(); for (i, v) in a.iter().enumerate() { c.setx(i, *v) } let o = eh::eh_run(c.0, f); if o != 0 { stop(&format!("{what} threw {} and nobody caught it", eh::type_name(o))) } c.x(0) }
}
#[export_name = "__main_argc_argv"]
extern "C-unwind" fn main(_: i32, _: u32) -> i32 {
    std::panic::set_hook(Box::new(|p| { log!("PANIC: {p}"); stack() }));
    unsafe {
        files::start(); load(); harness::init(); game::test(harness::testing());
        let args = { let p = alloc(16); wr(p, cdup(b"/app/Contents/MacOS/Geometry Dash")); p }; let zero = alloc(16);
        let l = inits(); for (n, i) in l.iter().enumerate() { enter(&format!("start-up function {n}"), img() + *i as u64, &[1, args, zero, zero]); }
        log!("all {} start-up functions ran", l.len());
        game::start(args, zero);
    }
    0
}
