//! Threads and locks. The game's lock objects stay in its own memory: state at +16, owner +20, depth +24; conditions count at +8.
use crate::*;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};

extern "C" { fn emscripten_futex_wait(a: *const AtomicU32, v: u32, ms: f64) -> i32; fn emscripten_futex_wake(a: *const AtomicU32, n: i32) -> i32; }
pub fn wait(a: &AtomicU32, v: u32, ms: f64) { unsafe { emscripten_futex_wait(a, v, ms); } }
pub fn wake(a: &AtomicU32, n: i32) { unsafe { emscripten_futex_wake(a, n); } }
unsafe fn at(a: u64) -> &'static AtomicU32 { &*(a as usize as *const AtomicU32) }

thread_local! { static ME: Cell<*mut C> = const { Cell::new(std::ptr::null_mut()) }; static SELF: Cell<u64> = const { Cell::new(0) }; static KEYS: RefCell<Vec<u64>> = const { RefCell::new(vec![]) }; static TLV: Cell<[u64; 4]> = const { Cell::new([0; 4]) }; }
static DTORS: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(vec![]);
fn context(stack: usize) -> *mut C { unsafe { let mut p = std::ptr::null_mut(); libc::posix_memalign(&mut p, 16, size_of::<C>()); libc::memset(p, 0, size_of::<C>()); let c = p as *mut C; let s = alloc(stack); (*c).host = s as usize as *mut _; (*c).sp = (s + stack as u64 - 4096) & !15; ME.set(c); c } }
pub fn me() -> A { let c = ME.get(); A(if c.is_null() { context(if this() == 1 { 4 << 20 } else { 256 << 10 }) } else { c }) }
/// For tests: how much of its stack a thread used at most. The stack was empty (zero) at the start.
#[cfg(feature = "guard")]
pub fn deepest(c: *mut C, who: &str) { unsafe { let h = (*c).host as usize as u64; let n = guard::look(h, "stack"); let i = bytes(h, n).iter().position(|b| *b != 0).unwrap_or(n); static TOP: AtomicU32 = AtomicU32::new(0); let used = (n - i) as u32; if TOP.fetch_max(used, SeqCst) < used { log!("{who} ({}) used {} of {} KB stack", this(), used >> 10, n >> 10) } if i < 1024 { stop("a stack is full") } } }
/// Number of this thread; the game's main thread is 1.
pub fn this() -> u32 { static N: AtomicU32 = AtomicU32::new(1); thread_local! { static ID: u32 = N.fetch_add(1, SeqCst); } ID.with(|i| *i) }
fn myself() -> u64 { if SELF.get() == 0 { let p = alloc(64); unsafe { wr(p, this()) } SELF.set(p) } SELF.get() }
fn ended() { unsafe {
    for _ in 0..4 { let k = KEYS.take(); for (i, v) in k.iter().enumerate() { let d = DTORS.lock().unwrap().get(i).copied().unwrap_or(0); if *v != 0 && d != 0 { enter("end of a thread", d, &[*v]); } } if KEYS.with_borrow(|k| k.iter().all(|v| *v == 0)) { break } }
    for b in TLV.get() { if b != 0 { free(b) } } objc::drain(0); let c = ME.get(); if !c.is_null() { #[cfg(feature = "guard")] deepest(c, "a thread"); free((*c).host as usize as u64); libc::free(c as _); ME.set(std::ptr::null_mut()) }
} }
pub fn spawn(what: &'static str, f: impl FnOnce() + Send + 'static) { std::thread::Builder::new().stack_size(512 << 10).spawn(move || { f(); ended() }).unwrap_or_else(|e| stop(&format!("{what}: no thread, {e}"))); }
unsafe fn create(c: A) {
    let h = alloc(64); let (f, a) = (c.x(2), c.x(3)); wr(c.x(0), h);
    spawn("the game", move || { SELF.set(h); wr(h, this()); let r = enter("a thread", f, &[a]); wr(h + 16, r); at(h + 8).store(1, SeqCst); wake(at(h + 8), i32::MAX) }); c.ret(0)
}
/// 0 = have it now, 16 = somebody else has it
pub unsafe fn lock(m: u64, only_try: bool) -> u64 {
    let (s, me) = (at(m + 16), this()); if at(m + 20).load(SeqCst) == me && s.load(SeqCst) != 0 { at(m + 24).fetch_add(1, SeqCst); return 0 }
    if s.compare_exchange(0, 1, SeqCst, SeqCst).is_err() { if only_try { return 16 } while s.swap(2, SeqCst) != 0 { wait(s, 2, f64::INFINITY) } }
    at(m + 20).store(me, SeqCst); at(m + 24).store(0, SeqCst); 0
}
pub unsafe fn unlock(m: u64) { if at(m + 24).load(SeqCst) > 0 { at(m + 24).fetch_sub(1, SeqCst); return } at(m + 20).store(0, SeqCst); let s = at(m + 16); if s.swap(0, SeqCst) == 2 { wake(s, 1) } }

unsafe extern "C-unwind" fn tlv(c: *mut C) {
    let d = (*c).x[0]; let k = (((d - img()) >> 23) & 3) as usize; let mut t = TLV.get(); if t[k] == 0 { t[k] = alloc(4096); TLV.set(t) } (*c).x[0] = t[k] + rd::<u64>(d + 16)
}
system! { others;
    "_pthread_create" => |c| create(c); "_pthread_self" => |c| c.ret(myself()); "_pthread_mach_thread_np" => |c| c.ret(this() as u64); "_pthread_threadid_np" => |c| { wr(c.x(1), this() as u64); c.ret(0) };
    "_pthread_join" => |c| { let h = c.x(0); while at(h + 8).load(SeqCst) == 0 { wait(at(h + 8), 0, f64::INFINITY) } if c.x(1) != 0 { wr(c.x(1), rd::<u64>(h + 16)) } c.ret(0) };
    "_pthread_detach" | "_pthread_attr_init" | "_pthread_attr_destroy" | "_pthread_attr_setdetachstate" | "_pthread_attr_setschedparam" | "_pthread_attr_setschedpolicy" | "_pthread_attr_setstacksize" | "_pthread_mutexattr_init" | "_pthread_mutexattr_settype" | "_pthread_mutex_destroy" | "_pthread_cond_destroy" => |c| c.ret(0);
    "_pthread_mutex_init" => |c| { std::ptr::write_bytes(c.p::<u8>(0), 0, 64); c.ret(0) }; "_pthread_cond_init" => |c| { std::ptr::write_bytes(c.p::<u8>(0), 0, 48); c.ret(0) };
    "_pthread_mutex_lock" => |c| { let r = lock(c.x(0), false); c.ret(r) }; "_pthread_mutex_trylock" => |c| { let r = lock(c.x(0), true); c.ret(r) }; "_pthread_mutex_unlock" => |c| { unlock(c.x(0)); c.ret(0) };
    "_pthread_cond_wait" => |c| { let (q, m) = (at(c.x(0) + 8), c.x(1)); let v = q.load(SeqCst); unlock(m); wait(q, v, f64::INFINITY); lock(m, false); c.ret(0) };
    "_pthread_cond_signal" => |c| { let q = at(c.x(0) + 8); q.fetch_add(1, SeqCst); wake(q, 1); c.ret(0) }; "_pthread_cond_broadcast" => |c| { let q = at(c.x(0) + 8); q.fetch_add(1, SeqCst); wake(q, i32::MAX); c.ret(0) };
    "_pthread_key_create" => |c| { let mut d = DTORS.lock().unwrap(); d.push(c.x(1)); wr(c.x(0), d.len() as u64 - 1); c.ret(0) };
    "_pthread_setspecific" => |c| { let k = c.n(0); KEYS.with_borrow_mut(|v| { if v.len() <= k { v.resize(k + 1, 0) } v[k] = c.x(1) }); c.ret(0) }; "_pthread_getspecific" => |c| c.ret(KEYS.with_borrow(|v| v.get(c.n(0)).copied().unwrap_or(0)));
    "_mach_task_self_" => |c| c.ret(0);
    "_semaphore_create" => |c| { let p = alloc(16); wr(p, c.u(3)); wr(c.x(1), p as u32); c.ret(0) }; "_semaphore_destroy" => |c| c.ret(0);
    "_semaphore_signal" => |c| { let s = at(c.u(0).max(c.u(0)) as u64); s.fetch_add(1, SeqCst); wake(s, 1); c.ret(0) };
    "_semaphore_wait" => |c| { let s = at(c.u(0) as u64); loop { let v = s.load(SeqCst); if v > 0 { if s.compare_exchange(v, v - 1, SeqCst, SeqCst).is_ok() { break } } else { wait(s, 0, f64::INFINITY) } } c.ret(0) };
    "_usleep" => |c| { std::thread::sleep(std::time::Duration::from_micros(c.u(0) as u64)); c.ret(0) }; "_nanosleep" => |c| { std::thread::sleep(std::time::Duration::new(rd::<u64>(c.x(0)), rd::<u32>(c.x(0) + 8))); c.ret(0) };
}
pub fn find(s: &str) -> Option<Func> { if s == "__tlv_bootstrap" { Some(tlv) } else { others(s) } }
