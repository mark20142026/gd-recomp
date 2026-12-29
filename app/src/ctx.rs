//! The registers of the converted game (struct C in runtime/rt.h) and the tables the converter wrote.
use std::ffi::{c_char, c_void, CStr};

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
pub struct V(pub [u64; 2]);
impl V { pub fn s(&self) -> f32 { f32::from_bits(self.0[0] as u32) } pub fn d(&self) -> f64 { f64::from_bits(self.0[0]) } pub fn of(s: f32) -> V { V([s.to_bits() as u64, 0]) } }

#[repr(C)]
#[derive(Clone, Copy)]
pub struct C { pub x: [u64; 31], pub sp: u64, pub v: [V; 32], pub flags: [u32; 4], pub host: *mut c_void }

pub type Func = unsafe extern "C-unwind" fn(*mut C);
#[repr(C)]
pub struct Bind { pub at: u32, pub add: i64, pub sym: *const c_char }

extern "C" {
    static FN_COUNT: u32; static FN_OFF: u32; static MAIN: u32; static INITS: u32;
    static FN: Func; static IMPORTS: *const c_char; static FN_NAME: *const c_char; static BINDS: Bind; static EXPORTS: Bind; static MODULES: [u32; 4];
}
/// Where the game's image lies; the converted code reads this name.
#[cfg(not(target_family = "wasm"))]
#[no_mangle]
pub static mut IMG: u64 = 0;
#[cfg(target_family = "wasm")]
const IMG: u64 = 0x10000;
pub const BASE: u64 = 0x1_0000_0000;

#[allow(unused_unsafe)]
pub fn img() -> u64 { unsafe { IMG } }
pub fn fn_count() -> usize { unsafe { FN_COUNT as usize } }
pub fn fn_off() -> &'static [u32] { unsafe { std::slice::from_raw_parts(&raw const FN_OFF, fn_count()) } }
pub fn func(k: usize) -> Func { unsafe { *(&raw const FN).add(k) } }
pub fn main_off() -> u32 { unsafe { MAIN } }
pub fn inits() -> Vec<u32> { unsafe { let p = &raw const INITS; (0..).map(|i| *p.add(i)).take_while(|v| *v != 0).collect() } }
pub fn text(p: *const c_char) -> &'static str { unsafe { CStr::from_ptr(p) }.to_str().unwrap_or("?") }
pub fn imports() -> Vec<&'static str> { unsafe { let p = &raw const IMPORTS; (0..).map(|i| *p.add(i)).take_while(|s| !s.is_null()).map(text).collect() } }
pub fn binds() -> impl Iterator<Item = &'static Bind> { unsafe { let p = &raw const BINDS; (0..).map(move |i| &*p.add(i)).take_while(|b| !b.sym.is_null()) } }
/// Functions and data the converted libraries offer: name -> offset into the image.
pub fn exports() -> &'static std::collections::HashMap<&'static str, u32> { static M: std::sync::OnceLock<std::collections::HashMap<&'static str, u32>> = std::sync::OnceLock::new(); M.get_or_init(|| unsafe { let p = &raw const EXPORTS; (0..).map(|i| &*p.add(i)).take_while(|b| !b.sym.is_null()).map(|b| (text(b.sym), b.at)).collect() }) }
/// Code start, code end, data start, data end of every converted program.
pub fn modules() -> Vec<[u64; 4]> { unsafe { let p = &raw const MODULES; (0..).map(|i| *p.add(i)).take_while(|m| m[1] != 0).map(|m| m.map(|x| x as u64)).collect() } }
pub fn fn_name(k: usize) -> &'static str { unsafe { text(*(&raw const FN_NAME).add(k)) } }
/// The function that contains this offset into the image.
pub fn fn_at(off: u64) -> usize { fn_off().partition_point(|o| *o as u64 <= off).saturating_sub(1) }
