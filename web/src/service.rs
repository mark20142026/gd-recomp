//! What only the page's main thread can do: files from the site, saves, requests, text fields. The caller waits until it is done.
use crate::threads::{wait, wake};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};

#[repr(C)]
struct Ask { state: AtomicU32, op: *const u8, op_len: usize, arg: *const u8, arg_len: usize, body: *const u8, body_len: usize, into: *mut u8, out: *mut u8, out_len: usize, status: i32 }
extern "C" { fn js_service(a: *mut Ask); fn js_log(p: *const u8, n: usize); fn js_fatal(p: *const u8, n: usize); fn emscripten_random() -> f32; }
fn send(op: &str, arg: &str, body: &[u8], into: *mut u8) -> (i32, *mut u8, usize) {
    let mut a = Ask { state: AtomicU32::new(0), op: op.as_ptr(), op_len: op.len(), arg: arg.as_ptr(), arg_len: arg.len(), body: body.as_ptr(), body_len: body.len(), into, out: std::ptr::null_mut(), out_len: 0, status: -1 };
    let p = &raw mut a; unsafe { js_service(p); while (*p).state.load(SeqCst) == 0 { wait(&(*p).state, 0, f64::INFINITY) } ((*p).status, std::ptr::read_volatile(&(*p).out), std::ptr::read_volatile(&(*p).out_len)) }
}
/// Status (0 = fine, or the number the server answered) and the data.
pub fn ask(op: &str, arg: &str, body: &[u8]) -> (i32, Vec<u8>) { let t = crate::game::real(); let (s, p, n) = send(op, arg, body, std::ptr::null_mut()); let ms = (crate::game::real() - t) * 1000.0; if ms > 8.0 && crate::threads::this() == 1 && crate::harness::looking() { log(&format!("the picture waited {ms:.0} ms for {op} {arg}")) } if p.is_null() { return (s, vec![]) } unsafe { (s, Vec::from_raw_parts(p, n, n)) } }
/// Called by the page when an answer is there.
#[no_mangle]
unsafe extern "C" fn gdw_answer(a: *mut Ask, status: i32, out: *mut u8, n: usize) { (*a).status = status; (*a).out = out; (*a).out_len = n; (*a).state.store(1, SeqCst); wake(&(*a).state, 1); }
#[no_mangle]
unsafe extern "C" fn gdw_alloc(n: usize) -> *mut u8 { let mut v = Vec::<u8>::with_capacity(n.max(1)); let p = v.as_mut_ptr(); std::mem::forget(v); p }
pub fn file(p: &str) -> Option<Vec<u8>> { let (s, v) = ask("file", p, &[]); (s == 0).then_some(v) }
pub fn fetch_into(p: &str, at: u64) { let (s, ..) = send("file", p, &[], at as usize as *mut u8); if s != 0 { crate::stop(&format!("{p} did not load: {s}")) } }
pub fn log(s: &str) { unsafe { js_log(s.as_ptr(), s.len()) } }
pub fn fatal(s: &str) { unsafe { js_fatal(s.as_ptr(), s.len()) } }
pub fn random() -> f64 { unsafe { emscripten_random() as f64 } }
