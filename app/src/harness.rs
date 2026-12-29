//! Plays a level with scripted clicks and a fixed frame time, and writes down the state after every physics step (GDR_SPEC=file).
//! Works the same for the original and the converted code, so the two files can be compared byte by byte.
//! "short" writes 2 numbers per step (step, hash of the player), and at the end one hash per word of player and level.
//! File: "level 1", "steps 3000", "dt 0.016666668", "speed 4", "press 120", "release 126", "out path", "noclip", "seed 1"
use crate::{call_indirect, ctx::*};
#[cfg(not(target_family = "wasm"))]
use crate::{eh, game};
use std::cell::UnsafeCell;
use std::io::Write;

/// The watched function's own code.
#[derive(Clone, Copy)]
pub struct Orig(pub u64);
#[cfg(not(target_family = "wasm"))]
impl Orig { pub unsafe fn call(self, c: *mut C) { if game().original { eh::eh_hostcall(c, self.0) } else { std::mem::transmute::<u64, Func>(self.0)(c) } } }
#[cfg(target_family = "wasm")]
impl Orig { pub unsafe fn call(self, c: *mut C) { std::mem::transmute::<usize, Func>(self.0 as usize)(c) } }

const RC: u64 = 20; const PLAYER: usize = 0xbf0; const LAYER: usize = 14904;
#[derive(Default)]
struct S { on: bool, level: u64, steps: u32, dt: f32, speed: u32, seed: u64, noclip: bool, clicks: Vec<(u32, bool, u64)>, shots: Vec<u32>, short: bool, words: Vec<u64>, out: String, wait: i32, layer: u64, players: Vec<u64>, step: u32, sdt: f32, file: Option<std::io::BufWriter<Box<dyn Write>>>, t: Option<std::time::Instant>, stay: bool, bench: bool, trace: bool, tour: u32, old: u64, big: bool, scene: String }
struct Cell(UnsafeCell<Option<S>>); unsafe impl Sync for Cell {} static ST: Cell = Cell(UnsafeCell::new(None)); // only the game's main loop touches it
#[allow(clippy::mut_from_ref)]
fn st() -> &'static mut S { unsafe { (*ST.0.get()).get_or_insert_with(S::default) } }

/// A level is being watched in real time ("stay").
#[allow(dead_code)]
pub fn looking() -> bool { let s = st(); s.stay && s.layer != 0 }
/// "big": textures as the Mac chooses them (positions of some objects depend on the size of their picture).
#[allow(dead_code)]
pub fn big() -> bool { st().big }
/// "tour N": all main levels one after the other in one go, N seconds each, left as a player leaves them. The step to take now: open or leave.
#[cfg(target_family = "wasm")]
pub unsafe fn tour(c: *mut C, frame: u32) {
    const L: [u64; 27] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 3001, 5001, 5002, 5003, 5004]; let s = st(); if s.tour == 0 { return } let len = s.tour * 60; let (n, k) = (frame / len, frame % len); let l = L[(n as usize * 5 + s.seed as usize) % 27];
    if k == 30 { let r = *c; let m = call(c, 0x4767c4, &[]); let l = call(c, 0x494d00, &[m, l, 0]); let sc = call(c, 0x70e94, &[l, 0]); let d = call(c, 0x3e19b0, &[]); call(c, 0x3e3400, &[d, sc]); *c = r }
    if s.layer != 0 && k > 60 && k < len - 75 && k % 7 == 0 { let r = *c; let v = (frame as u64).wrapping_mul(0x9e3779b97f4a7c15) >> 60; call(c, 0x1014bc, &[s.layer, v & 1, if l > 5000 { 1 + (v >> 1) % 3 } else { 1 }, 1]); *c = r }
    if k == len - 70 && s.layer != 0 { eprintln!("tour {n}: level {l} was fine, {:.1} MB in use", crate::clib::in_use() as f64 / 1048576.0); let p = s.layer; s.layer = 0; s.players.clear(); let r = *c; call(c, 0x76f2c, &[p]); *c = r; s.old = p }
    if s.old != 0 && k == 28 { let v = *(s.old as *const u64); eprintln!("left level: vtable {v:#x}, held {} times", *((s.old + RC) as *const u32)); #[cfg(feature = "guard")] if n < 3 { crate::guard::holders(s.old) } s.old = 0 }
}
/// Everything by its own clock and as fast as it goes; not with "stay": that plays on in real time, for looking and measuring.
#[allow(dead_code)]
pub fn testing() -> bool { let s = st(); s.on && !s.stay }
#[cfg(not(target_family = "wasm"))]
fn spec() -> Option<String> { std::env::var("GDR_SPEC").ok().map(|p| std::fs::read_to_string(p).expect("GDR_SPEC")) }
#[cfg(not(target_family = "wasm"))]
fn output(p: &str) -> Box<dyn Write> { Box::new(std::fs::File::create(p).expect("out")) }
#[cfg(not(target_family = "wasm"))]
fn over() -> ! { unsafe { libc::_exit(0) } }
#[cfg(target_family = "wasm")]
use crate::testing::{output, over, spec};
#[cfg(target_family = "wasm")]
macro_rules! eprintln { ($($a:tt)*) => { crate::log!($($a)*) } }
pub fn init() {
    let Some(text) = spec() else { return }; let s = st(); *s = S { on: true, level: 1, steps: 2400, dt: 1.0 / 60.0, speed: 1, seed: 1, wait: -1, ..Default::default() };
    for l in text.lines() { let w: Vec<&str> = l.split_whitespace().collect(); let n = || w[1].parse::<f64>().unwrap_or(0.0);
        match w.first().copied().unwrap_or("") { "level" => s.level = n() as u64, "steps" => s.steps = n() as u32, "dt" => s.dt = w[1].parse().unwrap(), "speed" => s.speed = n() as u32, "seed" => s.seed = n() as u64, "press" | "release" => s.clicks.push((n() as u32, w[0] == "press", w.get(2).and_then(|b| b.parse().ok()).unwrap_or(1))), "shot" => s.shots.push(n() as u32), "short" => s.short = true, "out" => s.out = w[1].into(), "noclip" => s.noclip = true, "stay" => s.stay = true, "bench" => s.bench = true, "trace" => s.trace = true, "tour" => { s.tour = n() as u32; s.stay = true; s.noclip = true } "big" => s.big = true, "scene" => { s.scene = w[1..].join(" "); s.stay = true } _ => {} } }
    if let Ok(o) = std::env::var("GDR_OUT") { s.out = o }
    #[cfg(not(target_family = "wasm"))]
    unsafe { extern "C" { fn objc_getClass(n: *const i8) -> u64; fn sel_registerName(n: *const i8) -> u64; fn class_getInstanceMethod(c: u64, s: u64) -> u64; fn method_setImplementation(m: u64, f: u64) -> u64; } extern "C" fn no(_: u64, _: u64, _: u64) {}
        method_setImplementation(class_getInstanceMethod(objc_getClass(c"NSWindow".as_ptr()), sel_registerName(c"toggleFullScreen:".as_ptr())), no as *const () as u64);
        // tests are invisible: no Dock icon, never in front, a fully transparent window behind everything
        extern "C" fn front(w: u64, _: u64, _: u64) { extern "C" { fn objc_msgSend(); } unsafe { let sel = |n: &std::ffi::CStr| sel_registerName(n.as_ptr()); let f: extern "C" fn(u64, u64, f64) = std::mem::transmute(objc_msgSend as *const ()); f(w, sel(c"setAlphaValue:"), 0.0); let g: extern "C" fn(u64, u64, u64) = std::mem::transmute(objc_msgSend as *const ()); g(w, sel(c"setIgnoresMouseEvents:"), 1); g(w, sel(c"orderBack:"), 0) } }
        let swap = |cl: &std::ffi::CStr, s: &std::ffi::CStr, f: u64| { let m = class_getInstanceMethod(objc_getClass(cl.as_ptr()), sel_registerName(s.as_ptr())); if m != 0 { method_setImplementation(m, f); } };
        extern "C" fn uptime(_: u64, _: u64) -> f64 { crate::clock::seconds() } swap(c"NSProcessInfo", c"systemUptime", uptime as *const () as u64);
        swap(c"NSWindow", c"makeKeyAndOrderFront:", front as *const () as u64); swap(c"NSWindow", c"orderFront:", front as *const () as u64); swap(c"NSApplication", c"activateIgnoringOtherApps:", no as *const () as u64); swap(c"NSApplication", c"activate", no as *const () as u64);
        extern "C" { fn objc_msgSend(); } let g: extern "C" fn(u64, u64, u64) -> u64 = std::mem::transmute(objc_msgSend as *const ()); let app = g(objc_getClass(c"NSApplication".as_ptr()), sel_registerName(c"sharedApplication".as_ptr()), 0); g(app, sel_registerName(c"setActivationPolicy:".as_ptr()), 2); swap(c"NSApplication", c"setActivationPolicy:", no as *const () as u64); }
}
/// Calls a function of the game with integer arguments.
pub unsafe fn call(c: *mut C, at: u32, a: &[u64]) -> u64 { let sp = (*c).sp; (&mut (*c).x)[..a.len()].copy_from_slice(a); (*c).sp = sp - 512; call_indirect(c, img() + at as u64); (*c).sp = sp; (*c).x[0] }
/// Pointers differ from run to run; everything else must not.
#[cfg(target_family = "wasm")]
fn plain(w: u64) -> u64 { w } // the comparison sorts them out
#[cfg(not(target_family = "wasm"))]
fn plain(w: u64) -> u64 { if w >= img() && w < img() + game().size { return 0xffff_0000_0000_0000 | (w - img()) } if (0x1_0000_0000..0x8000_0000_0000).contains(&w) { 0xfffe_0000_0000_0000 | if std::env::var_os("GDR_RAW").is_some() { w } else { 0 } } else { w } }
unsafe fn record(s: &mut S) {
    let f = s.file.get_or_insert_with(|| std::io::BufWriter::with_capacity(1 << 20, output(&s.out)));
    let mut b: Vec<u64> = vec![s.step as u64]; for k in 0..PLAYER / 8 { b.push(plain(*(s.players[0] as *const u64).add(k))) }
    for k in 0..LAYER / 8 { b.push(plain(*(s.layer as *const u64).add(k))) }
    if s.short { // one hash per word over the whole run, and one of the player per step
        s.words.resize(b.len(), 0); for (h, x) in s.words.iter_mut().zip(&b) { *h = (*h ^ x).wrapping_mul(0x9e3779b97f4a7c15).rotate_left(29) }
        for o in [0x8, 0x7c8, 0x9c0, 0xa48, 0xb50] { b[1 + o / 8] = 0 } let h = b[1..1 + PLAYER / 8].iter().fold(0u64, |a, x| (a ^ x).wrapping_mul(0x9e3779b97f4a7c15).rotate_left(29)); b = vec![b[0], h] }
    f.write_all(std::slice::from_raw_parts(b.as_ptr() as *const u8, b.len() * 8)).unwrap();
}
unsafe fn finish(s: &mut S, why: &str) -> ! { if let Some(f) = &mut s.file { f.write_all(std::slice::from_raw_parts(s.words.as_ptr() as *const u8, s.words.len() * 8)).unwrap(); f.flush().unwrap() } eprintln!("[gdr] {why} at step {}, {:.3} s", s.step, s.t.map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0)); over() }

pub unsafe fn hook(c: *mut C, k: usize, o: Orig) {
    let s = st(); if !s.on { return o.call(c) }
    let a = (*c).x; let playing = s.layer != 0 && a[0] == s.layer;
    match crate::hooks::HOOKS[k].1 {
        "MenuLayer::init" => { o.call(c); if s.wait < 0 { s.wait = 3 } }
        "CCScheduler::update" => {
            if s.wait > 0 { s.wait -= 1; if s.wait == 0 {
                #[cfg(target_family = "wasm")]
                if s.tour > 0 { return o.call(c) }
                #[cfg(target_family = "wasm")]
                if !s.scene.is_empty() { let r = *c; crate::testing::scene(c, &s.scene); *c = r; return o.call(c) }
                crate::clock::restart(); let r = *c; call(c, 0x44d2a0, &[s.seed]); crate::clock::f_srand(s.seed as u32); let m = call(c, 0x4767c4, &[]); let l = call(c, 0x494d00, &[m, s.level, 0]); s.players.clear(); let sc = call(c, 0x70e94, &[l, 0]); let d = call(c, 0x3e19b0, &[]); call(c, 0x3e3400, &[d, sc]); *c = r; s.t = Some(std::time::Instant::now());
                eprintln!("[gdr] level {} starts", s.level) } }
            if !s.stay { (*c).v[0] = V::of(if s.layer != 0 { s.dt * s.speed as f32 } else { s.dt }) } o.call(c) }
        "PlayerObject::create" => { o.call(c); let p = (*c).x[0]; s.players.push(p) }
        "PlayLayer::resetLevel" => { s.layer = a[0]; let t = std::time::Instant::now(); o.call(c); if s.trace { eprintln!("restart took {:.1} ms", t.elapsed().as_secs_f64() * 1000.0) } let r = *c; call(c, 0x44d2a0, &[s.seed]); crate::clock::f_srand(s.seed as u32); *c = r }
        "GJBaseGameLayer::update" if playing && (!s.stay || s.tour > 0) => { for _ in 0..s.speed { let r = *c; (*c).x = a; (*c).v[0] = V::of(s.dt); o.call(c); *c = r } }
        "GJBaseGameLayer::processCommands" if playing => {
            let r = *c; s.sdt = r.v[0].s(); let n = s.step; for (_, down, b) in s.clicks.clone().into_iter().filter(|x| x.0 == n) { call(c, 0x1014bc, &[a[0], down as u64, b, 1]); } *c = r; o.call(c) }
        "GJBaseGameLayer::checkRepellPlayer" if playing => { o.call(c); if s.stay { s.step += 1; return } let r = *c; if !s.bench { record(s) } if s.shots.contains(&s.step) { crate::frames::WANT.store(s.step as u64, std::sync::atomic::Ordering::Relaxed) } s.step += 1; if s.step >= s.steps { finish(s, "all steps done") } *c = r }
        "PlayLayer::destroyPlayer" if playing => { // the first call checks that dying is possible at all (anti-cheat spike): let it through
            if s.step <= 1 { return o.call(c) } if s.noclip { if s.trace { let o = a[2]; if o != 0 { let f = |k: u64| *((o + k) as *const f32); eprintln!("touch {} by player {} object at {} {} turned {} | {:08x}", s.step, (a[1] != s.players[0]) as u8 + 1, f(0x9c), f(0xa0), f(0x38), *((o + 0x9c) as *const u32)) } } return } o.call(c); if a[1] == s.players[0] && !s.stay { finish(s, "died") } }
        "PlayLayer::levelComplete" if playing && !s.stay => finish(s, "level complete"),
        "PlayLayer::pauseGame" if !s.stay => {}
        "PlatformToolbox::toggleFullScreen" => {} // losing the focus must not stop a test
        _ => o.call(c),
    }
}
