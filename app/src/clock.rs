//! A display clock of our own for tests: calls the game's frame function as fast as it can, also while the screen is off or locked.
//! Stands in for CVDisplayLink when GDR_SPEC is set.
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
static CB: AtomicU64 = AtomicU64::new(0); static CTX: AtomicU64 = AtomicU64::new(0); static ON: AtomicBool = AtomicBool::new(false);
type Frame = unsafe extern "C-unwind" fn(u64, *const c_void, *const c_void, u64, *mut u64, u64) -> i32;
#[repr(C)] struct Stamp { version: u32, scale: i32, video: i64, host: u64, rate: f64, period: i64, rest: [u64; 4] }
unsafe extern "C" fn create(o: *mut u64) -> i32 { *o = 0x4744_5201; 0 }
unsafe extern "C" fn callback(_: u64, f: u64, x: u64) -> i32 { CB.store(f, SeqCst); CTX.store(x, SeqCst); 0 }
unsafe extern "C" fn nothing() -> i32 { 0 }
unsafe extern "C" fn running(_: u64) -> u8 { ON.load(SeqCst) as u8 }
unsafe extern "C" fn stop(_: u64) -> i32 { ON.store(false, SeqCst); 0 }
unsafe extern "C" fn start(l: u64) -> i32 {
    if ON.swap(true, SeqCst) { return 0 }
    std::thread::Builder::new().stack_size(64 << 20).spawn(move || unsafe { let mut n = 0i64; while ON.load(SeqCst) { n += 1; FRAMES.fetch_add(1, SeqCst); let t = Stamp { version: 0, scale: 60000, video: n * 1000, host: FRAMES.load(SeqCst) * 400_000, rate: 1.0, period: 1000, rest: [0; 4] }; let mut out = 0; let p = &t as *const Stamp as *const c_void;
        std::mem::transmute::<u64, Frame>(CB.load(SeqCst))(l, p, p, 0, &mut out, CTX.load(SeqCst)); if n % 8 == 0 { std::thread::sleep(std::time::Duration::from_micros(200)) } } }).unwrap(); 0
}
/// Time for tests: advances with the frames drawn, never with the real clock, so that two runs see the same.
static FRAMES: AtomicU64 = AtomicU64::new(0);
fn micros() -> u64 { 1_798_390_000_000_000 + FRAMES.load(SeqCst) * 16_667 }
unsafe extern "C" fn f_gettimeofday(t: *mut libc::timeval, _: *mut c_void) -> i32 { let m = micros(); (*t).tv_sec = (m / 1_000_000) as _; (*t).tv_usec = (m % 1_000_000) as _; 0 }
unsafe extern "C" fn f_time(t: *mut i64) -> i64 { let v = (micros() / 1_000_000) as i64; if !t.is_null() { *t = v } v }
#[repr(C)] struct Timeb { time: i64, ms: u16, zone: i16, dst: i16 }
unsafe extern "C" fn f_ftime(t: *mut Timeb) -> i32 { let m = micros(); *t = Timeb { time: (m / 1_000_000) as i64, ms: (m / 1000 % 1000) as u16, zone: 0, dst: 0 }; 0 }
unsafe extern "C" fn f_nanos() -> u64 { micros() * 1000 }
unsafe extern "C" fn f_micros() -> u64 { micros() }
unsafe extern "C" fn f_clock() -> u64 { micros() - 1_798_390_000_000_000 }
// rand() per thread: loading and sound threads must not take numbers away from the game loop
thread_local! { static RAND: std::cell::Cell<u64> = const { std::cell::Cell::new(1) }; }
pub unsafe extern "C" fn f_srand(s: u32) { RAND.set(s as u64 | 1 << 40) }
unsafe extern "C" fn f_rand() -> i32 { let v = RAND.get().wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); RAND.set(v); (v >> 33) as i32 & 0x7fff_ffff }
unsafe extern "C" fn f_random(_: *mut c_void) -> u32 { static N: AtomicU64 = AtomicU64::new(1); (N.fetch_add(1, SeqCst).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as u32 }
/// Tests make no sound: FMOD gets its silent output before it starts.
unsafe extern "C" fn quiet_init(sys: u64, channels: i32, flags: u32, extra: u64) -> i32 {
    let f = |n: &std::ffi::CStr| crate::load::plain_symbol(&format!("_{}", n.to_str().unwrap()));
    let out: extern "C" fn(u64, i32) -> i32 = std::mem::transmute(f(c"_ZN4FMOD6System9setOutputE15FMOD_OUTPUTTYPE")); let init: extern "C" fn(u64, i32, u32, u64) -> i32 = std::mem::transmute(f(c"_ZN4FMOD6System4initEijPv"));
    // GDR_WAV=file (streams and mixing inside update(), no threads, as in the browser): what would be heard goes into a file, mixed in step with the frames
    static WAV: std::sync::OnceLock<Option<std::ffi::CString>> = std::sync::OnceLock::new(); let wav = WAV.get_or_init(|| std::env::var("GDR_WAV").ok().map(|w| std::ffi::CString::new(w).unwrap()));
    if wav.is_some() { SOUND.store(sys, SeqCst) } let extra = wav.as_ref().map(|w| w.as_ptr() as u64).unwrap_or(extra); let r = out(sys, if wav.is_some() { 5 } else { 2 }); if r != 0 { eprintln!("[gdr] silent output refused: {r}"); libc::_exit(5) } init(sys, channels, if wav.is_some() { flags | 3 } else { flags }, extra)
}
pub fn seconds() -> f64 { FRAMES.load(SeqCst) as f64 / 60.0 }
/// The game waits for a song in a loop. Without threads the sound engine only works when asked, so it is asked here.
static SOUND: AtomicU64 = AtomicU64::new(0);
unsafe extern "C" fn open_state(sound: u64, state: u64, percent: u64, starving: u64, busy: u64) -> i32 {
    let f = |n: &str| crate::load::plain_symbol(n); let sys = SOUND.load(SeqCst);
    if sys != 0 { std::mem::transmute::<u64, extern "C" fn(u64) -> i32>(f("__ZN4FMOD6System6updateEv"))(sys); }
    std::mem::transmute::<u64, extern "C" fn(u64, u64, u64, u64, u64) -> i32>(f("__ZN4FMOD5Sound12getOpenStateEP14FMOD_OPENSTATEPjPbS4_"))(sound, state, percent, starving, busy)
}
/// Every level starts at the same time.
pub fn restart() { FRAMES.store(1_000_000, SeqCst) }
pub fn symbol(s: &str) -> Option<u64> {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); if !*T.get_or_init(|| std::env::var_os("GDR_SPEC").is_some()) { return None }
    unsafe extern "C" fn clean(n: usize) -> *mut c_void { libc::calloc(1, n.max(1)) } // new memory is always zero, so that runs can be compared
    Some(match s { "__ZN4FMOD6System4initEijPv" => quiet_init as *const () as u64, "__ZN4FMOD5Sound12getOpenStateEP14FMOD_OPENSTATEPjPbS4_" => open_state as *const () as u64, "_gettimeofday" => f_gettimeofday as *const () as u64, "_time" => f_time as *const () as u64, "_rand" => f_rand as *const () as u64, "_srand" => f_srand as *const () as u64, "_ftime" => f_ftime as *const () as u64, "_clock" => f_clock as *const () as u64, "__ZNSt3__16chrono12steady_clock3nowEv" => f_nanos as *const () as u64, "__ZNSt3__16chrono12system_clock3nowEv" => f_micros as *const () as u64, "__ZNSt3__113random_deviceclEv" => f_random as *const () as u64,
        "__Znwm" | "__Znam" | "_malloc" => clean as *const () as u64, "_CVDisplayLinkCreateWithActiveCGDisplays" => create as *const () as u64, "_CVDisplayLinkSetOutputCallback" => callback as *const () as u64, "_CVDisplayLinkSetCurrentCGDisplayFromOpenGLContext" | "_CVDisplayLinkRelease" => nothing as *const () as u64,
        "_CVDisplayLinkIsRunning" => running as *const () as u64, "_CVDisplayLinkStart" => start as *const () as u64, "_CVDisplayLinkStop" => stop as *const () as u64, _ => return None })
}
