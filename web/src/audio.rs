//! The sound card: the game's sound engine believes it talks to a Mac's. A thread of its own asks it for sound and fills a ring that
//! the browser's audio thread empties, so that slow frames do not make the sound stutter.
use crate::*;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
pub const RATE: f64 = 48000.0; const RING: u32 = 16384; const BLOCK: u32 = 256;
/// read and write count frames; alive is set by the audio thread. 2 floats per frame follow.
#[repr(C)] struct Ring { read: AtomicU32, write: AtomicU32, alive: AtomicU32, late: AtomicU32, data: [f32; RING as usize * 2] }
static mut R: Ring = Ring { read: AtomicU32::new(0), write: AtomicU32::new(0), alive: AtomicU32::new(0), late: AtomicU32::new(0), data: [0.0; RING as usize * 2] };
static CB: AtomicU64 = AtomicU64::new(0); static TO: AtomicU64 = AtomicU64::new(0); static ON: AtomicBool = AtomicBool::new(false); static FORMAT: std::sync::Mutex<(u32, u32, u32)> = std::sync::Mutex::new((9, 2, 32)); // flags (1 = float), channels, bits
/// Frames that wait in the ring: more is safer, less is quicker. Grows when the sound broke off.
static GOAL: AtomicU32 = AtomicU32::new(1536);
#[no_mangle] extern "C" fn gdw_ring() -> *const Ring { &raw const R as *const Ring }
fn card() {
    let c = threads::me().0; let list = alloc(24); let buf = alloc(BLOCK as usize * 8 * 4); let flags = alloc(8); let stamp = alloc(64); let mut time = 0.0f64; let r = unsafe { &mut *(&raw mut R) }; let mut last = game::real() * 1e6; let mut late = 0;
    while ON.load(SeqCst) {
        let (rd_, w) = (r.read.load(SeqCst), r.write.load(SeqCst)); let full = w.wrapping_sub(rd_);
        if r.alive.load(SeqCst) == 0 { let n = game::real() * 1e6; let gone = ((n - last) * RATE / 1e6) as u32; if gone > 0 { r.read.store(rd_.wrapping_add(gone.min(full)), SeqCst); last = n } } else { last = game::real() * 1e6; let l = r.late.load(SeqCst); if l != late { late = l; let g = GOAL.load(SeqCst); if g < 6144 { GOAL.store(g + 512, SeqCst) } } }
        if full >= GOAL.load(SeqCst) { std::thread::sleep(std::time::Duration::from_micros(2000)); continue }
        let (fl, ch, bits) = *FORMAT.lock().unwrap(); let size = BLOCK * ch * bits / 8;
        unsafe {
            wr(list, 1u32); wr(list + 8, ch); wr(list + 12, size); wr(list + 16, buf); wr(stamp, time); wr(stamp + 56, 1u32); wr(flags, 0u32);
            enter("the sound engine", CB.load(SeqCst), &[TO.load(SeqCst), flags, stamp, 0, BLOCK as u64, list]); let _ = c; time += BLOCK as f64;
            for k in 0..BLOCK { let at = (w.wrapping_add(k) % RING) as usize * 2; for s in 0..2 { let i = (k * ch + s.min(ch - 1)) as u64; r.data[at + s as usize] = if fl & 1 != 0 { rd::<f32>(buf + 4 * i) } else if bits == 16 { rd::<i16>(buf + 2 * i) as f32 / 32768.0 } else { rd::<i32>(buf + 4 * i) as f32 / 2147483648.0 } } }
        }
        r.write.store(w.wrapping_add(BLOCK), SeqCst);
    }
}
const fn four(s: &[u8; 4]) -> u32 { u32::from_be_bytes(*s) }
unsafe fn property(c: A, only_size: bool) {
    let (sel, size, d) = (rd::<u32>(c.x(1)), c.x(4), if only_size { 0 } else { c.x(5) }); let put32 = |v: u32| { wr(size, 4u32); if d != 0 { wr(d, v) } };
    if sel == four(b"dOut") || sel == four(b"dev#") || sel == four(b"dIn ") || sel == four(b"stm#") { put32(1) } else if sel == four(b"nsrt") { wr(size, 8u32); if d != 0 { wr(d, RATE) } }
    else if sel == four(b"lnam") || sel == four(b"uid ") || sel == four(b"name") { wr(size, 8u32); if d != 0 { let s = objc::mk("Browser"); objc::send(s, "retain", &[]); wr(d, s) } }
    else if sel == four(b"slay") { wr(size, 24u32); if d != 0 { wr(d, 1u32); wr(d + 8, 2u32); wr(d + 12, 0u32); wr(d + 16, 0u64) } }
    else if sel == four(b"srnd") { wr(size, 12u32); if d != 0 { wr(d, 101u32 << 16 | 2); wr(d + 4, 0u64) } } // stereo
    else { log!("sound card: {}", String::from_utf8_lossy(&sel.to_be_bytes())); if d != 0 { std::ptr::write_bytes(d as usize as *mut u8, 0, rd::<u32>(size) as usize) } else { wr(size, 4u32) } } c.ret(0)
}
system! { find;
    "_AudioComponentFindNext" => |c| c.ret(1); "_AudioComponentInstanceNew" => |c| { wr(c.x(1), 1u64); c.ret(0) };
    "_AudioComponentInstanceDispose" | "_AudioObjectAddPropertyListener" | "_AudioObjectRemovePropertyListener" | "_AudioUnitInitialize" | "_AudioUnitUninitialize" => |c| c.ret(0); "_AudioUnitRender" => |c| c.reti(-1);
    "_AudioObjectGetPropertyData" => |c| property(c, false); "_AudioObjectGetPropertyDataSize" => |c| property(c, true);
    "_AudioUnitGetProperty" => |c| { let (id, d, size) = (c.u(1), c.x(4), c.x(5)); match id { 8 => { let (f, ch, b) = *FORMAT.lock().unwrap(); wr(d, RATE); for (k, v) in [four(b"lpcm"), f, ch * b / 8, 1, ch * b / 8, ch, b, 0].iter().enumerate() { wr(d + 8 + 4 * k as u64, *v) } wr(size, 40u32) } 14 => wr(d, 4096u32), _ => { log!("sound card: get {id}"); let n = rd::<u32>(size); std::ptr::write_bytes(d as usize as *mut u8, 0, n as usize) } } c.ret(0) };
    "_AudioUnitSetProperty" => |c| { let (id, d) = (c.u(1), c.x(4)); match id { 23 => { CB.store(rd(d), SeqCst); TO.store(rd(d + 8), SeqCst) } 19 | 2000 | 2003 => {} 8 => { *FORMAT.lock().unwrap() = (rd(d + 12), rd(d + 28), rd(d + 32)); log!("sound: {} Hz, {:?}", rd::<f64>(d), *FORMAT.lock().unwrap()) } _ => log!("sound card: set {id} = {}", rd::<u32>(d)) } c.ret(0) };
    "_AudioOutputUnitStart" => |c| { if !ON.swap(true, SeqCst) { threads::spawn("sound", card); service::ask("sound", "", &[]); } c.ret(0) }; "_AudioOutputUnitStop" => |c| { ON.store(false, SeqCst); c.ret(0) };
}
