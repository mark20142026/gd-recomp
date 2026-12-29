//! gdr — runs the converted game as a Mac app, on the Mac's own system libraries.
//!
//! Converted code and system libraries share one memory, so pointers, strings and objects are passed as they are. The game's image
//! is copied to IMG. Where a function of the game began there is now a jump into `hostenter`, so that system libraries can call the
//! game (Objective-C methods, threads, comparison functions).
mod clock;
mod ctx;
mod eh;
mod harness;
#[path = "../../src/hooks.rs"]
mod hooks;
mod frames;
mod load;
mod tests;
use ctx::*;
use std::ffi::c_void;
use std::sync::OnceLock;

std::arch::global_asm!(include_str!("../../runtime/native_asm.S"));

pub struct Game { pub size: u64, pub text: u64, pub index: Vec<u16>, pub sys: Vec<u64>, pub over: Vec<Option<Func>>, pub original: bool, pub tramp: Vec<u64> }
pub static GAME: OnceLock<Game> = OnceLock::new();
pub fn game() -> &'static Game { GAME.get().unwrap() }
pub fn trace() -> bool { static T: OnceLock<bool> = OnceLock::new(); *T.get_or_init(|| std::env::var_os("GDR_TRACE").is_some()) }

// ---- threads: each has its own registers and its own stack for the game ----
const STACK: usize = 8 << 20;
static KEY: OnceLock<libc::pthread_key_t> = OnceLock::new();
extern "C" fn thread_end(p: *mut c_void) { unsafe { let c = p as *mut C; libc::munmap((*c).host, STACK); libc::free(p) } }
pub fn context() -> *mut C {
    unsafe {
        let k = *KEY.get_or_init(|| { let mut k = 0; libc::pthread_key_create(&mut k, Some(thread_end)); k });
        let mut c = libc::pthread_getspecific(k) as *mut C;
        if c.is_null() {
            let mut p = std::ptr::null_mut(); libc::posix_memalign(&mut p, 16, size_of::<C>()); libc::memset(p, 0, size_of::<C>()); c = p as *mut C;
            (*c).host = libc::mmap(std::ptr::null_mut(), STACK, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0);
            (*c).sp = (*c).host as u64 + STACK as u64 - 4096; libc::pthread_setspecific(k, p);
        }
        c
    }
}

// ---- messages ----
pub fn name_of(a: u64) -> String {
    if a >= img() && a < img() + game().size { let k = fn_at(a - img()); return format!("{:#x} {}", a - img() + BASE, fn_name(k)) }
    unsafe { let mut i: libc::Dl_info = std::mem::zeroed(); if libc::dladdr(a as _, &mut i) != 0 && !i.dli_sname.is_null() { text(i.dli_sname).into() } else { format!("{a:#x}") } }
}
extern "C" { fn backtrace(a: *mut *mut c_void, n: i32) -> i32; fn hostenter(); }
pub fn stack() {
    let mut a = [std::ptr::null_mut(); 100]; let n = unsafe { backtrace(a.as_mut_ptr(), 100) };
    for p in &a[1..n as usize] { let s = name_of(*p as u64); if s == "hostcall" || s.starts_with("eh_") { continue } match s.strip_prefix("f_").and_then(|h| u64::from_str_radix(h, 16).ok()) { Some(o) => eprintln!("    {}", name_of(img() + o)), None => eprintln!("    [{s}]") } }
}
pub fn stop(why: &str) -> ! { eprintln!("[gdr] {why}"); stack(); unsafe { libc::_exit(134) } }
#[no_mangle]
unsafe extern "C" fn rt_trap(_: *mut C, at: u64, why: *const std::ffi::c_char) -> ! { stop(&format!("stopped at {at:#x}: {}", text(why))) }

pub unsafe fn can_catch(f: u64, ti: u64, thrown: u64, o: &mut u64) -> bool { std::mem::transmute::<u64, extern "C" fn(u64, u64, *mut u64) -> bool>(f)(ti, thrown, o) }
// ---- calls between the game and the system ----
#[no_mangle]
pub unsafe extern "C-unwind" fn call_import(c: *mut C, i: u32) {
    let g = game(); if let Some(f) = g.over[i as usize] { return f(c) }
    let s = g.sys[i as usize]; if s == 0 { stop(&format!("missing system function {}", imports()[i as usize])) } if s.wrapping_sub(img()) < g.text { return call_indirect(c, s) } eh::eh_hostcall(c, s)
}
#[no_mangle]
pub unsafe extern "C-unwind" fn call_indirect(c: *mut C, t: u64) {
    let g = game(); let o = t.wrapping_sub(img());
    if o < g.text && g.original { return eh::eh_hostcall(c, t) }
    if o < g.text { let k = g.index[(o >> 2) as usize]; if k == 0 || o & 3 != 0 { stop(&format!("call into the middle of {}", name_of(t))) } return func(k as usize - 1)(c) }
    if t == load::tlv as *const () as u64 { return load::tlv(c) }
    if t < 4096 { stop("call of a null function") }
    eh::eh_hostcall(c, t)
}
/// What native_asm.S saves when a system library calls the game: x0-x9, q0-q7, then up to the caller's stack.
#[repr(C)]
struct Frame { x: [u64; 10], v: [V; 8], saved: [u64; 22] }
#[no_mangle]
unsafe extern "C-unwind" fn host_enter(k: u32, f: *mut Frame) {
    let c = context(); let old = *c; let f = &mut *f;
    (&mut (*c).x)[..9].copy_from_slice(&f.x[..9]); (&mut (*c).v)[..8].copy_from_slice(&f.v);
    (*c).sp = (old.sp - 384) & !15; std::ptr::copy_nonoverlapping((f as *const Frame).add(1) as *const u8, (*c).sp as *mut u8, 128);
    if game().original { let h = hooks::HOOKS.iter().position(|h| h.0 == fn_off()[k as usize]).unwrap(); harness::hook(c, h, harness::Orig(game().tramp[h])) } else { func(k as usize)(c) }
    f.x[..2].copy_from_slice(&(&(*c).x)[..2]); f.v[..4].copy_from_slice(&(&(*c).v)[..4]); *c = old;
}
/// The converted version of a watched function was called; `o` is its own code.
#[no_mangle]
unsafe extern "C-unwind" fn rt_hook(c: *mut C, k: u32, o: u64) { harness::hook(c, k as usize, harness::Orig(o)) }
#[no_mangle]
unsafe extern "C" fn rt_jmpbuf(b: u64) -> *mut c_void { let p = libc::malloc(512); *(b as *mut *mut c_void) = p; p }

extern "C" fn crashed(s: i32, i: *mut libc::siginfo_t, _: *mut c_void) {
    unsafe { libc::signal(s, libc::SIG_DFL); eprintln!("[gdr] crash: {}, address {:p}", text(libc::strsignal(s)), (*i).si_addr); stack(); libc::raise(s); }
}
/// The game saves to ~/Library/Application Support/GeometryDash, where the Steam version keeps its progress. This version always gets
/// a home folder of its own, so it can never touch that; the system reads the variable at start, hence the second start.
fn own_home() {
    if std::env::var_os("CFFIXED_USER_HOME").is_some() { return }
    let h = std::path::PathBuf::from(std::env::var_os("HOME").expect("HOME")).join("Library/Application Support/GD Recomp"); for d in ["Library/Application Support", "Library/Caches", "Library/Preferences"] { std::fs::create_dir_all(h.join(d)).expect("own save folder") }
    use std::os::unix::process::CommandExt; let e = std::env::current_exe().unwrap(); let _ = std::env::set_current_dir(e.parent().unwrap());
    let x = std::process::Command::new(&e).args(std::env::args_os().skip(1)).env("CFFIXED_USER_HOME", &h).env("HOME", &h).exec(); panic!("{x}")
}
fn main() {
    own_home();
    unsafe {
        let mut a: libc::sigaction = std::mem::zeroed(); a.sa_sigaction = crashed as *const () as usize; a.sa_flags = libc::SA_SIGINFO;
        for s in [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGTRAP] { libc::sigaction(s, &a, std::ptr::null_mut()); }
        load::load(hostenter as *const () as u64); load::objc(); frames::watch(); harness::init();
        extern "C" { fn _NSGetArgc() -> *mut i32; fn _NSGetArgv() -> *mut u64; fn _NSGetEnviron() -> *mut u64; }
        let c = context(); let apple = [0u64; 2]; let args = || { (&mut (*c).x)[..4].copy_from_slice(&[*_NSGetArgc() as u64, *_NSGetArgv(), *_NSGetEnviron(), apple.as_ptr() as u64]) };
        let run = |t: u32, what: &str| { let o = eh::eh_run(c, img() + t as u64); if o != 0 { stop(&format!("{what} threw {} and nobody caught it", eh::type_name(o))) } };
        let l = inits(); for (n, i) in l.iter().enumerate() { args(); run(*i, &format!("start-up function {n}")) }
        eprintln!("[gdr] all {} start-up functions ran", l.len());
        if std::env::args().nth(1).as_deref() == Some("--test") { std::process::exit(tests::run()) }
        args(); run(main_off(), "the game"); std::process::exit((*c).x[0] as i32)
    }
}
