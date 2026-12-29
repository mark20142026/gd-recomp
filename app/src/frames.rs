//! Looks at every finished frame: counts them, and saves some as pictures (GDR_SHOTS="60,300,900" -> build/shots/*.ppm via GDR_SHOTDIR).
use crate::ctx::text;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;
use std::time::Instant;

type Flush = unsafe extern "C-unwind" fn(u64, u64);
static REAL: OnceLock<Flush> = OnceLock::new(); static N: AtomicU64 = AtomicU64::new(0); static LAST: AtomicU64 = AtomicU64::new(0); static START: OnceLock<Instant> = OnceLock::new();
extern "C" {
    fn objc_getClass(n: *const i8) -> u64; fn sel_registerName(n: *const i8) -> u64; fn class_getInstanceMethod(c: u64, s: u64) -> u64; fn method_setImplementation(m: u64, f: u64) -> u64;
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, f: u32, t: u32, p: *mut c_void); fn glGetIntegerv(k: u32, p: *mut i32); fn glGetError() -> u32; fn glGetString(k: u32) -> *const i8;
}
/// Set by a test: save the next frame under this name.
pub static WANT: AtomicU64 = AtomicU64::new(u64::MAX);
fn shots() -> &'static Vec<u64> { static S: OnceLock<Vec<u64>> = OnceLock::new(); S.get_or_init(|| std::env::var("GDR_SHOTS").map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect()).unwrap_or_default()) }
unsafe extern "C-unwind" fn flush(o: u64, s: u64) {
    let n = N.fetch_add(1, Relaxed) + 1; let t = START.get_or_init(Instant::now).elapsed().as_millis() as u64;
    if n == 1 { eprintln!("[gdr] first frame, OpenGL {}", text(glGetString(0x1F02))) }
    let want = WANT.swap(u64::MAX, Relaxed); if want != u64::MAX || shots().contains(&n) {
        let n = if want != u64::MAX { want } else { n };
        let mut v = [0i32; 4]; glGetIntegerv(0x0BA2, v.as_mut_ptr()); let (w, h) = (v[2], v[3]); let mut p = vec![0u8; (w * h * 4) as usize]; glReadPixels(0, 0, w, h, 0x1908, 0x1401, p.as_mut_ptr() as _);
        let mut out = format!("P6 {w} {h} 255\n").into_bytes(); for y in (0..h as usize).rev() { for x in 0..w as usize { let i = (y * w as usize + x) * 4; out.extend_from_slice(&p[i..i + 3]) } }
        let d = std::env::var("GDR_SHOTDIR").unwrap_or("/tmp".into()); let _ = std::fs::create_dir_all(&d); let _ = std::fs::write(format!("{d}/{n:06}.ppm"), out); eprintln!("[gdr] frame {n} saved, {w} x {h}, at {t} ms, GL error {:#x}", glGetError());
    }
    if n % 240 == 0 { let l = LAST.swap(t, Relaxed); eprintln!("[gdr] frame {n}: {:.1} FPS", 240_000.0 / (t - l).max(1) as f64) }
    REAL.get().unwrap()(o, s)
}
pub fn watch() { unsafe {
    let m = class_getInstanceMethod(objc_getClass(c"NSOpenGLContext".as_ptr()), sel_registerName(c"flushBuffer".as_ptr()));
    let _ = REAL.set(std::mem::transmute::<u64, Flush>(method_setImplementation(m, flush as *const () as u64)));
} }
