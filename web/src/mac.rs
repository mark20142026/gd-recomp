//! The rest of the Mac: encryption, main queue, picture reading (unused), Steam (absent), sqlite (absent).
use crate::*;
use std::collections::BTreeMap;
use std::sync::Mutex;

static SET: Mutex<Option<BTreeMap<String, String>>> = Mutex::new(None); const FILE: &str = "/save/settings.txt";
fn set<T>(f: impl FnOnce(&mut BTreeMap<String, String>) -> T) -> T { f(SET.lock().unwrap().get_or_insert_with(|| files::read(FILE).map(|d| String::from_utf8_lossy(&d).lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.to_string(), b.to_string())).collect()).unwrap_or_default())) }
pub fn setting(k: &str) -> Option<String> { set(|m| m.get(k).cloned()) }
pub fn set_setting(k: &str, v: &str) { let t = set(|m| { m.insert(k.into(), v.into()); m.iter().map(|(a, b)| format!("{a}\t{b}\n")).collect::<String>() }); files::write(FILE, t.into_bytes()) }
/// The player's number for the game's servers: made up once, then kept.
pub fn uuid() -> String { if let Some(u) = setting("uuid") { return u } let b: Vec<u8> = (0..16).map(|_| (service::random() * 256.0) as u8).collect(); let h: String = b.iter().map(|x| format!("{x:02X}")).collect(); let u = format!("{}-{}-4{}-A{}-{}", &h[..8], &h[8..12], &h[13..16], &h[17..20], &h[20..]); set_setting("uuid", &u); u }

unsafe fn crypt(c: A) {
    use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit}; let (dec, opt, key, kl, iv, src, n) = (c.i(0) == 1, c.u(2), c.x(3), c.n(4), c.x(5), c.x(6), c.n(7)); let (dst, room, moved) = (c.stack(0), c.stack(1) as usize, c.stack(2));
    if c.i(1) != 0 || kl != 32 { stop(&format!("CCCrypt: algorithm {}, key {kl}", c.i(1))) } let k = aes::Aes256::new_from_slice(bytes(key, 32)).unwrap(); let mut d = bytes(src, n).to_vec(); let ecb = opt & 2 != 0; let mut last: [u8; 16] = if iv != 0 && !ecb { rd(iv) } else { [0; 16] };
    if !dec && opt & 1 != 0 { let p = 16 - n % 16; d.extend(std::iter::repeat_n(p as u8, p)) } if d.len() % 16 != 0 { return c.reti(-4303) }
    for b in d.chunks_exact_mut(16) { let b: &mut [u8; 16] = b.try_into().unwrap(); if dec { let was = *b; k.decrypt_block(b.into()); if !ecb { for i in 0..16 { b[i] ^= last[i] } last = was } } else { if !ecb { for i in 0..16 { b[i] ^= last[i] } } k.encrypt_block(b.into()); last = *b } }
    if dec && opt & 1 != 0 { let p = d.last().copied().unwrap_or(0) as usize; if p == 0 || p > 16 { return c.reti(-4304) } d.truncate(d.len() - p) } if d.len() > room { return c.reti(-4301) }
    std::ptr::copy_nonoverlapping(d.as_ptr(), dst as usize as *mut u8, d.len()); if moved != 0 { wr(moved, d.len() as u64) } c.ret(0)
}
/// A block that is kept for later has to leave the stack.
unsafe fn keep(b: u64) -> u64 { let desc = rd::<u64>(b + 24); let n = rd::<u64>(desc + 8) as usize; let p = alloc(n); std::ptr::copy_nonoverlapping(b as usize as *const u8, p as usize as *mut u8, n); if rd::<u32>(b + 8) & 1 << 25 != 0 { let c = threads::me(); let old = *c.0; c.call(rd::<u64>(desc + 16), &[p, b]); *c.0 = old } p }
/// There is no Steam in a browser: an object whose every function answers 0 (nobody signed in, no achievements).
fn steam() -> u64 { static O: std::sync::OnceLock<u64> = std::sync::OnceLock::new(); *O.get_or_init(|| unsafe { extern "C-unwind" fn zero(c: *mut C) { A(c).ret(0) } let (t, o, p) = (alloc(8 * 256), alloc(16), alloc(16)); for k in 0..256 { wr(t + 8 * k, address(zero)) } wr(o, t); wr(p, o); p }) }
system! { find;
    "_CCCrypt" => |c| crypt(c);
    "_dispatch_get_global_queue" => |c| c.ret(1); "_dispatch_sync" => |c| { let b = c.x(1); c.call(rd::<u64>(b + 16), &[b]); };
    "_dispatch_async" => |c| { let global = c.x(0) == 1; let b = keep(c.x(1)); let f = move || { enter("a queued block", unsafe { rd::<u64>(b + 16) }, &[b]); }; if global { threads::spawn("queue", f) } else { game::later(f) } };
    "_dispatch_once_f" => |c| { let (o, x, f) = (c.x(0), c.x(1), c.x(2)); if rd::<u64>(o) == 0 { wr(o, !0u64); c.call(f, &[x]); } };
    "__Block_object_assign" => |c| wr(c.x(0), c.x(1)); "__Block_object_dispose" => |c| {};
    "_CGLLockContext" | "_CGLUnlockContext" | "_CGDisplayHideCursor" | "_CGDisplayShowCursor" | "_CGEventCreate" | "_CGEventCreateMouseEvent" | "_CGEventPost" | "_CGEventSetType" => |c| c.ret(0); "_CGEventGetLocation" => |c| { let (x, y) = game::mouse(); c.setd(0, x); c.setd(1, y) };
    "_CFBundleGetMainBundle" | "_CFBundleCopyExecutableURL" | "_CFBundleCopyPrivateFrameworksURL" | "_CFBundleCreate" | "_CFURLCreateWithFileSystemPath" | "_CFURLGetFileSystemRepresentation" => |c| c.ret(0);
    "_SteamInternal_SteamAPI_Init" => |c| c.ret(0); "_SteamInternal_ContextInit" => |c| c.ret(steam());
    "_SteamAPI_GetHSteamUser" | "_SteamAPI_RegisterCallback" | "_SteamAPI_RunCallbacks" | "_SteamAPI_Shutdown" | "_SteamAPI_UnregisterCallback"  | "_SteamInternal_FindOrCreateUserInterface" => |c| c.ret(0);
    "_sqlite3_open" | "_sqlite3_prepare_v2" | "_sqlite3_step" | "_sqlite3_bind_text" => |c| c.ret(1); "_sqlite3_column_text" | "_sqlite3_close" | "_sqlite3_finalize" | "_sqlite3_reset" => |c| c.ret(0);
    "_CVDisplayLinkCreateWithActiveCGDisplays" => |c| { wr(c.x(0), 1u64); c.ret(0) }; "_CVDisplayLinkSetOutputCallback" => |c| { game::timer(c.x(1), c.x(2)); c.ret(0) }; "_CVDisplayLinkIsRunning" => |c| c.ret(1); "_CVDisplayLinkStart" | "_CVDisplayLinkStop" | "_CVDisplayLinkRelease" | "_CVDisplayLinkSetCurrentCGDisplayFromOpenGLContext" => |c| c.ret(0);
}
