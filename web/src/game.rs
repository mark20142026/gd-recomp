//! The game's life in the page: start, one call per picture, input, clock.
use crate::*;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Mutex, OnceLock};

static SIZE: AtomicU64 = AtomicU64::new(1280 << 32 | 720);
pub fn screen() -> (f64, f64) { let s = SIZE.load(SeqCst); ((s >> 32) as f64, (s & 0xffff_ffff) as f64) }
// ---- clock ----
/// In tests time goes by with the pictures drawn, as on the Mac (app/src/clock.rs).
static TEST: AtomicBool = AtomicBool::new(false); static TICK: AtomicU64 = AtomicU64::new(0); const DAY: f64 = 1_798_390_000_000_000.0;
pub fn test(on: bool) { TEST.store(on, SeqCst) }
pub fn testing() -> bool { TEST.load(SeqCst) }
pub fn restart() { TICK.store(1_000_000, SeqCst) }
fn ticks() -> f64 { DAY + TICK.load(SeqCst) as f64 * 16_667.0 }
pub fn counted() -> u64 { static N: AtomicU64 = AtomicU64::new(1); (N.fetch_add(1, SeqCst).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as u32 as u64 }
/// Real seconds, for our own measurements.
pub fn real() -> f64 { begin().elapsed().as_secs_f64() }
pub fn awake() -> f64 { if testing() { TICK.load(SeqCst) as f64 / 60.0 } else { uptime() / 1e6 } }
pub fn cpu() -> f64 { if testing() { ticks() - DAY } else { uptime() } }
fn begin() -> std::time::Instant { static T: OnceLock<std::time::Instant> = OnceLock::new(); *T.get_or_init(std::time::Instant::now) }
/// Microseconds since 1970, and since the start.
pub fn now() -> f64 { if TEST.load(SeqCst) { return ticks() } let p = BEAT.get(); if p.0 { return p.1 } std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros() as f64).unwrap_or(0.0) }
pub fn uptime() -> f64 { if TEST.load(SeqCst) { return ticks() } begin().elapsed().as_nanos() as f64 / 1000.0 + 1e6 }
thread_local! { static RAND: Cell<u64> = const { Cell::new(1) }; }
pub fn seed(s: u32) { RAND.set(s as u64 | 1 << 40) }
pub fn random() -> i32 { let v = RAND.get().wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); RAND.set(v); (v >> 33) as i32 & 0x7fff_ffff }
// ---- the main thread's list of things to do ----
type Job = Box<dyn FnOnce() + Send>;
static LATER: Mutex<Vec<Job>> = Mutex::new(vec![]);
pub fn later(f: impl FnOnce() + Send + 'static) { LATER.lock().unwrap().push(Box::new(f)) }
// ---- input: the page's thread writes, the game reads before each picture ----
#[repr(C)] #[derive(Clone, Copy, Debug)] struct In { kind: u32, id: i32, x: f32, y: f32, key: u32, mods: u32, ch: u32 }
static INPUT: Mutex<Vec<In>> = Mutex::new(vec![]); static MOUSE: AtomicU64 = AtomicU64::new(0);
#[no_mangle] extern "C" fn gdw_input(kind: u32, id: i32, x: f32, y: f32, key: u32, mods: u32, ch: u32) { INPUT.lock().unwrap().push(In { kind, id, x, y, key, mods, ch }) }
pub fn mouse() -> (f64, f64) { let m = MOUSE.load(SeqCst); (f32::from_bits((m >> 32) as u32) as f64, f32::from_bits(m as u32) as f64) }
fn touch(slot: u64, i: &In) {
    let d = enter("director", img() + 0x3e19b0, &[]); let v: u64 = unsafe { rd(d + 192) }; if v == 0 { return } let p = alloc(16); unsafe { wr(p, i.id); wr(p + 4, i.x); wr(p + 8, i.y) }
    let c = threads::me(); c.setd(0, uptime() / 1e6); enter("a touch", unsafe { rd(rd::<u64>(v) + slot) }, &[v, 1, p, p + 4, p + 8]); free(p)
}
fn input() {
    let l = std::mem::take(&mut *INPUT.lock().unwrap()); let view = VIEW.load(SeqCst);
    for i in l {
        let h = screen().1; let ev = || objc::input(objc::Event { time: uptime() / 1e6, x: i.x as f64, y: h - i.y as f64, dx: if i.kind == 5 { i.x as f64 } else { 0.0 }, dy: if i.kind == 5 { i.y as f64 } else { 0.0 }, key: i.key, mods: i.mods as u64, text: char::from_u32(i.ch).filter(|c| *c != '\0').map(String::from).unwrap_or_default() });
        if matches!(i.kind, 0..=2 | 6) { MOUSE.store((i.x.to_bits() as u64) << 32 | (h as f32 - i.y).to_bits() as u64, SeqCst) }
        match i.kind { 0 => { if i.mods != 0 { fingers(true) } touch(144, &i) } 1 => touch(152, &i), 2 => touch(160, &i), 3 => { if i.key < 200 { fingers(false) } objc::send(view, "keyDownExec:", &[ev()]); } 4 => { objc::send(view, "keyUpExec:", &[ev()]); } 5 => { objc::send(view, "scrollWheelExec:", &[ev()]); } 6 => { let e = ev(); objc::send(view, "mouseMoved:", &[e]); }
            7 => { quiet(true) } 8 => { quiet(false) } 10 => fingers(true), 9 => reshape(i.x as u32, i.y as u32), _ => {} }
    }
}
/// The page went into the background: pause, silence, save. A phone may close it at any moment after that.
fn quiet(away: bool) {
    let app = enter("the app", app_get(), &[]); let v = |s: u64| unsafe { rd::<u64>(rd::<u64>(app) + s) }; let _ = v;
    if away { objc::send(CONTROLLER.load(SeqCst), "applicationWillResignActive:", &[0]); if app != 0 { enter("saving", img() + SAVE.load(SeqCst) as u64, &[app, 1]); } } else { objc::send(CONTROLLER.load(SeqCst), "applicationWillBecomeActive:", &[0]); }
}
static SAVE: AtomicU32 = AtomicU32::new(0); fn app_get() -> u64 { img() + offset("AppDelegate::get") as u64 }
/// Where a function of the game lies, by its name.
pub fn offset(n: &str) -> u32 { (0..fn_count()).find(|k| fn_name(*k) == n).map(|k| fn_off()[k]).unwrap_or_else(|| stop(&format!("no function {n}"))) }
// ---- window ----
static VIEW: AtomicU64 = AtomicU64::new(0); static CONTROLLER: AtomicU64 = AtomicU64::new(0);
pub fn view(v: u64) { VIEW.store(v, SeqCst) }
pub fn window(_w: u64) {}
/// The size the window has now, while the screen on show was built for another shape (0: none).
static NEXT: AtomicU64 = AtomicU64::new(0);
/// A screen of the game keeps the shape it was built with. So it is shown whole, with bars, until the game builds the next one.
fn reshape(w: u32, h: u32) {
    if w < 16 || h < 16 { return } let (a, b) = screen(); let k = (w as f64 / a).min(h as f64 / b); let (fw, fh) = ((a * k).round() as u32, (b * k).round() as u32);
    if w.abs_diff(fw) <= 2 && h.abs_diff(fh) <= 2 { NEXT.store(0, SeqCst); resize(w, h) } else { NEXT.store((w as u64) << 32 | h as u64, SeqCst); resize(fw, fh) }
}
/// Dots the game draws now: width in the upper half.
#[no_mangle] extern "C" fn gdw_size() -> u32 { let s = SIZE.load(SeqCst); ((s >> 32) << 16 | s & 0xffff) as u32 }
fn resize(w: u32, h: u32) { if w < 16 || h < 16 { return } SIZE.store((w as u64) << 32 | h as u64, SeqCst); gl::start(w as i32, h as i32); let (w, h) = screen(); objc::sendf(CONTROLLER.load(SeqCst), "handleWindowResize:Center:", &[0, 0], &[0.0, 0.0, w, h]); }
// ---- frames ----
static TIMER: AtomicU64 = AtomicU64::new(0); static TO: AtomicU64 = AtomicU64::new(0); static READY: AtomicBool = AtomicBool::new(false); static FRAMES: AtomicU32 = AtomicU32::new(0);
pub fn timer(f: u64, x: u64) { TIMER.store(f, SeqCst); TO.store(x, SeqCst) }
static REGS: AtomicU32 = AtomicU32::new(0);
/// The game's registers, for looking at them after a crash.
#[no_mangle] extern "C" fn gdw_regs() -> u32 { REGS.load(SeqCst) }
/// The last pictures: when the browser asked for them, when we began, the step the game took (all ms), our own time. For measuring evenness.
static mut TRACE: [[f32; 4]; 4096] = [[0.0; 4]; 4096]; #[no_mangle] extern "C" fn gdw_trace() -> *const f32 { &raw const TRACE as *const f32 }
// ---- the display's beat ----
// The game moves everything by the time since the last picture. Browsers tell the time of day in whole milliseconds and wake us a little early or
// late, so the steps wobbled by 4-12 % (stutter at full 60 pictures, 2026-12-28). While the director measures its step it is told the beat instead.
thread_local! { /// (asked for right now, microseconds since 1970)
    static BEAT: Cell<(bool, f64)> = const { Cell::new((false, 0.0)) }; static PACE: Cell<Pace> = const { Cell::new(Pace { last: 0.0, period: 0.0, clock: 0.0, zero: 0.0, seen: 0 }) }; }
#[derive(Clone, Copy)] struct Pace { last: f64, period: f64, clock: f64, zero: f64, seen: u32 }
/// `asked`: when the browser asked for this picture (ms). One step is a whole number of display periods unless the display itself is uneven.
fn beat(asked: f64) {
    let mut p = PACE.get(); let d = asked - p.last; p.last = asked;
    if p.seen == 0 || !(0.5..250.0).contains(&d) { let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros() as f64).unwrap_or(0.0); p.clock = wall.max(p.clock + 1000.0); p.zero = p.clock - asked * 1000.0; p.seen = p.seen.max(1); }
    else {
        if p.period == 0.0 { p.period = d } let n = (d / p.period).round().max(1.0); let even = (d - n * p.period).abs() < 0.35 * p.period;
        if even { p.seen = (p.seen + 1).min(1500); p.period += (d / n - p.period) / p.seen.max(8) as f64 } else { p.seen = p.seen.saturating_sub(12).max(1); if p.seen == 1 { p.period = d } }
        p.clock += if even { n * p.period } else { d } * 1000.0; p.clock += (p.zero + asked * 1000.0 - p.clock) * 0.008; // never drifts away from the real time
    }
    PACE.set(p); BEAT.set((false, p.clock));
}
extern "C-unwind" fn frame(asked: f64, hidden: u32) -> i32 {
    if !READY.load(SeqCst) { return 1 } if hidden != 0 { input(); return 1 } beat(asked); TICK.fetch_add(1, SeqCst); REGS.store(threads::me().0 as usize as u32, SeqCst); let t = real(); input(); let jobs = std::mem::take(&mut *LATER.lock().unwrap()); for j in jobs { j() } unsafe { harness::tour(threads::me().0, FRAMES.load(SeqCst)) }
    let f = TIMER.load(SeqCst); if f != 0 { enter("a frame", f, &[1, 0, 0, 0, 0, TO.load(SeqCst)]); } objc::drain(0);
    let n = FRAMES.fetch_add(1, SeqCst) + 1; if n == 1 { log!("first frame after {:.1} s", real()) } let d = enter("director", img() + 0x3e19b0, &[]); unsafe { static mut ZERO: f64 = 0.0; if ZERO == 0.0 { ZERO = asked } (*(&raw mut TRACE))[n as usize % 4096] = [(asked - ZERO) as f32, (t * 1000.0) as f32, rd::<f32>(d + 168) * 1000.0, ((real() - t) * 1000.0) as f32]; }
    measure((real() - t) * 1e6);
    if crate::frames::WANT.load(SeqCst) != u64::MAX { log!("picture ready"); return 0 } 1 // a test wants to look at this picture: stop here
}
/// What the page shows and tests read: pictures, time per picture, drawings, bytes handed to the graphics chip.
static mut STATS: [f32; 8] = [0.0; 8];
#[no_mangle] extern "C" fn gdw_stats() -> *const f32 { &raw const STATS as *const f32 }
/// MB in use. Walks through the whole memory (10-20 ms, everybody else waits): only for tests, never while playing.
#[no_mangle] extern "C" fn gdw_in_use() -> f32 { clib::in_use() as f32 / 1048576.0 }
fn measure(us: f64) { thread_local! { static SUM: Cell<(u32, f64, f64, f64)> = const { Cell::new((0, 0.0, 0.0, 0.0)) }; } let (n, s, top, since) = SUM.get(); let (n, s, top) = (n + 1, s + us, top.max(us)); let now = real() * 1e6; if now - since > 1e6 { let (d, b) = gl::numbers(); unsafe { js_counts(n); STATS = [n as f32 * 1e6 / (now - since) as f32, (s / n as f64 / 1000.0) as f32, (top / 1000.0) as f32, d as f32 / n as f32, b as f32 / n as f32, FRAMES.load(SeqCst) as f32, 0.0, 0.0] } SUM.set((0, 0.0, 0.0, now)) } else { SUM.set((n, s, top, since)) } }
#[no_mangle] extern "C" fn gdw_ready() -> i32 { (FRAMES.load(SeqCst) > 0) as i32 }
extern "C" { fn js_counts(n: u32); fn js_frames(f: extern "C-unwind" fn(f64, u32) -> i32); fn js_keyboard(on: i32); fn js_size() -> u32; fn js_big() -> i32; }
pub unsafe fn start(args: u64, zero: u64) {
    let s = js_size() as u64; let s = (s >> 16) << 32 | s & 0xffff; SIZE.store(s, SeqCst); if !gl::start((s >> 32) as i32, s as i32) { log!("no WebGL 2"); return service::fatal("This browser has no WebGL 2.") }
    objc::replace("EAGLView", "becomeFirstResponder", keyboard_on); objc::replace("EAGLView", "resignFirstResponder", keyboard_off);
    SAVE.store(offset("AppDelegate::trySaveGame"), SeqCst); js_frames(frame); enter("the game", img() + main_off() as u64, &[1, args, zero, zero]);
}
unsafe extern "C-unwind" fn keyboard_on(c: *mut C) { js_keyboard(READY.load(SeqCst) as i32); A(c).ret(1) }
unsafe extern "C-unwind" fn keyboard_off(c: *mut C) { js_keyboard(0); A(c).ret(1) }
fn launch(c: A) {
    let k = objc::send(objc::class_named("AppController"), "alloc", &[]); let k = objc::send(k, "init", &[]); CONTROLLER.store(k, SeqCst); objc::send(k, "applicationDidFinishLaunching:", &[0]); READY.store(true, SeqCst); log!("the game is up after {:.1} s", real()); c.ret(0)
}
pub fn quit(code: i32) -> ! { log!("the game ended: {code}"); service::ask("ended", "", &[]); loop { std::thread::sleep(std::time::Duration::from_secs(1000)) } }
/// Fingers instead of keys: then the buttons on the screen belong there (the Mac version of the game has them, but never shows them).
/// Which pictures "automatic" means here: medium on phones and weak devices, on computers whatever the game itself finds right for the window.
fn pictures() -> u64 { static P: OnceLock<u64> = OnceLock::new(); *P.get_or_init(|| if harness::big() { 3 } else if files::only_medium_textures() { 2 } else if unsafe { js_big() } != 0 { 0 } else { 2 }) }
static FINGERS: AtomicBool = AtomicBool::new(false); static PANEL: AtomicU64 = AtomicU64::new(0);
fn fingers(on: bool) { if FINGERS.swap(on, SeqCst) != on { let p = PANEL.load(SeqCst); if p != 0 { buttons(p) } } }
/// Arrow buttons of a platformer level.
fn buttons(p: u64) { let on = FINGERS.load(SeqCst) && unsafe { rd::<u8>(p + 596) } != 0; enter("buttons", img() + 0x42692c, &[p, on as u64]); }
pub unsafe fn hook(c: *mut C, k: usize, o: Func) {
    let a = A(c);
    match crate::hooks::HOOKS[k].1 {
        "GameManager::getGameVariable" => { let fingers = FINGERS.load(SeqCst) && a.cstr(1) == b"0024"; o(c); if fingers { a.ret(1) } } // the pause button is shown together with the pointer
        "PlatformToolbox::toggleFullScreen" => {}
        "UILayer::togglePlatformerMode" => { let p = a.x(0); PANEL.store(p, SeqCst); o(c); buttons(p) }
        "UILayer::toggleMenuVisibility" => { let (p, on) = (a.x(0), a.x(1) & 1); PANEL.store(p, SeqCst); o(c); if on != 0 { buttons(p) } }
        "UILayer::ccTouchBegan" => { let (p, t) = (a.x(0), a.x(1)); PANEL.store(p, SeqCst); if FINGERS.load(SeqCst) && rd::<u8>(p + 596) != 0 { a.setx(1, 0); a.setx(2, t); call_indirect(c, img() + 0x4280ec); if a.x(0) & 1 != 0 { return a.ret(1) } a.setx(0, p); a.setx(1, t) } o(c) }
        "CCDirector::setupScreenScale" => { if a.i(3) == 0 { a.setx(3, pictures()) } o(c) } // "automatic" would take the big pictures on a sharp phone screen: medium unless the player chose otherwise
        "CCDirector::updateContentScale" => { if a.i(1) == 0 { a.setx(1, pictures()) } o(c) }
        "CCTime::gettimeofdayCocos2d" => { let t = BEAT.get().1; BEAT.set((t > 0.0, t)); o(c); BEAT.set((false, t)) }
        "CCScene::create" => { let n = NEXT.swap(0, SeqCst); if n != 0 { let keep = *c; resize((n >> 32) as u32, n as u32); *c = keep } o(c) }
        "PlayLayer::onQuit" => { o(c); later(|| { let app = enter("the app", app_get(), &[]); if app != 0 { enter("saving", img() + SAVE.load(SeqCst) as u64, &[app, 0]); } }) } // a page can be closed at any time
        "CCImage::initWithString" => text::draw(a),
        _ => harness::hook(c, k, harness::Orig(o as usize as u64)),
    }
}
system! { find; "_NSApplicationMain" => |c| launch(c); }
