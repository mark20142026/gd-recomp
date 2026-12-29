//! Puts the game's image into memory, connects it to the system libraries, and registers its Objective-C classes.
use crate::{ctx::*, eh, Game, GAME};
use libc::*;
use std::ffi::CString;
use std::sync::OnceLock;

const TEXT_END: u64 = 0x9a0000; // end of the game's __TEXT

unsafe extern "C-unwind" fn nothing(_: *mut C) {}
unsafe extern "C-unwind" fn long_jump(c: *mut C) { extern "C-unwind" { fn longjmp(b: *mut c_void, v: i32) -> !; } longjmp(*((*c).x[0] as *const *mut c_void), (*c).x[1] as i32) }
/// Thread-local variable: x0 = {function, key, offset}. All other registers stay as they are.
pub unsafe extern "C-unwind" fn tlv(c: *mut C) {
    static K: OnceLock<pthread_key_t> = OnceLock::new(); let k = *K.get_or_init(|| { let mut k = 0; pthread_key_create(&mut k, Some(std::mem::transmute(free as unsafe extern "C" fn(*mut c_void)))); k });
    let mut b = pthread_getspecific(k); if b.is_null() { b = calloc(1, 4096); pthread_setspecific(k, b); } (*c).x[0] = b as u64 + *(((*c).x[0] + 16) as *const u64)
}
/// System functions that need more than passing on.
fn replaced(s: &str) -> Option<Func> {
    Some(match s { "___cxa_allocate_exception" => eh::alloc, "___cxa_free_exception" => eh::free, "___cxa_throw" => eh::throw, "___cxa_begin_catch" => eh::begin, "___cxa_end_catch" => eh::end, "___cxa_rethrow" => eh::rethrow,
        "__Unwind_Resume" => eh::resume, "_longjmp" => long_jump, "___chkstk_darwin" => nothing, "__tlv_bootstrap" => tlv, _ => return None })
}
/// GDR_ORIGINAL=1: run the game's own machine code instead of the converted code, for comparison.
fn original() -> bool { std::env::var_os("GDR_ORIGINAL").is_some() }
fn symbol(s: &str) -> u64 {
    static LIBS: OnceLock<()> = OnceLock::new();
    LIBS.get_or_init(|| for l in ["@rpath/libfmod.dylib", "@rpath/libsteam_api.dylib", "/usr/lib/libsqlite3.dylib", "/usr/lib/libcurl.4.dylib", "/usr/lib/libz.1.dylib", "/usr/lib/libc++.1.dylib", "/usr/lib/libobjc.A.dylib",
        "/System/Library/Frameworks/Cocoa.framework/Cocoa", "/System/Library/Frameworks/OpenGL.framework/OpenGL", "/System/Library/Frameworks/CoreVideo.framework/CoreVideo", "/System/Library/Frameworks/ImageIO.framework/ImageIO", "/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices"] {
        let n = CString::new(l).unwrap(); unsafe { if dlopen(n.as_ptr(), RTLD_NOW | RTLD_GLOBAL).is_null() { eprintln!("[gdr] {}", text(dlerror())) } } });
    if let Some(a) = crate::clock::symbol(s) { return a }
    plain_symbol(s)
}
/// The same without what tests replace.
pub fn plain_symbol(s: &str) -> u64 {
    if !original() && std::env::var_os("GDR_MACLIBS").is_none() && replaced(s).is_none() { if let Some(o) = exports().get(s) { return img() + *o as u64 } }
    if original() { if s == "__tlv_bootstrap" { extern "C" { fn tlv_native(); } return tlv_native as *const () as u64 } } else if let Some(f) = replaced(s) { return f as *const () as u64 }
    let n = CString::new(&s[1..]).unwrap(); unsafe { dlsym(RTLD_DEFAULT, n.as_ptr()) as u64 }
}
extern "C" { fn pthread_jit_write_protect_np(on: i32); fn sys_icache_invalidate(p: *mut c_void, n: usize); }

pub unsafe fn load(hostenter: u64) {
    let d = std::env::current_exe().unwrap().parent().unwrap().join("../GameCode"); let im = std::fs::read(d.join("image.bin")).expect("GameCode/image.bin"); let rb = std::fs::read(d.join("rebase.bin")).expect("GameCode/rebase.bin");
    let size = (im.len() as u64 + 0x3fff) & !0x3fff; let n = fn_count(); let stubs = (n as u64 * 16 + 1024 + 0x3fff) & !0x3fff;
    let p = mmap(std::ptr::null_mut(), (size + stubs) as usize, PROT_READ | PROT_WRITE | PROT_EXEC, MAP_PRIVATE | MAP_ANON | MAP_JIT, -1, 0); assert!(p != MAP_FAILED, "no memory for the image");
    // code and constants stay in the executable mapping; the parts that are written to get ordinary memory
    for m in modules() { let e = (m[3] + 0x3fff) & !0x3fff; assert!(m[2] & 0x3fff == 0 && mmap((p as u64 + m[2]) as _, (e - m[2]) as usize, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON | MAP_FIXED, -1, 0) != MAP_FAILED, "no memory for the data") }
    IMG = p as u64; let i = img(); pthread_jit_write_protect_np(0); std::ptr::copy_nonoverlapping(im.as_ptr(), p as *mut u8, im.len());
    for o in rb.chunks_exact(4) { let q = (i + u32::from_le_bytes(o.try_into().unwrap()) as u64) as *mut u64; q.write_unaligned(q.read_unaligned().wrapping_add(i.wrapping_sub(BASE))) }
    // functions of the game that a library may replace (weak): if none does, the slot already holds the game's own
    let mut missing = vec![]; let mut own = std::collections::HashMap::new();
    for b in binds() { let q = (i + b.at as u64) as *mut u64; let s = symbol(text(b.sym)); if s != 0 { q.write_unaligned(s.wrapping_add(b.add as u64)) } else { let v = q.read_unaligned(); if v >= i && v < i + size { own.insert(text(b.sym), v); } else { missing.push(text(b.sym)) } } }
    let off = fn_off(); let code = off[n - 1] as u64 + 4; let mut tramp = vec![0u64; crate::hooks::HOOKS.len()]; let mut index = vec![0u16; (code / 4) as usize]; let pool = (i + size) as *mut u32; *(pool as *mut u64) = hostenter;
    // the converted game needs none of the original instructions: erase them, so that they can never run by accident
    if !original() { for m in modules() { std::ptr::write_bytes((i + m[0]) as *mut u8, 0, (m[1] - m[0]) as usize) } eprintln!("[gdr] original code erased: {} bytes", modules().iter().map(|m| m[1] - m[0]).sum::<u64>()) }
    for (k, o) in off.iter().enumerate() {
        index[*o as usize / 4] = (k + 1) as u16; let q = pool.add(4 + 4 * k); let k = k as u32;
        *q = 0x5280_0010 | (k & 0xffff) << 5; *q.add(1) = 0x72a0_0010 | (k >> 16) << 5;                                    // mov w16, k
        *q.add(2) = 0x5800_0011 | ((pool.offset_from(q.add(2)) as u32) & 0x7ffff) << 5; *q.add(3) = 0xd61f_0220;           // ldr x17, =hostenter; br x17
        let s = (i + *o as u64) as *mut u32;
        if original() { let Some(h) = crate::hooks::HOOKS.iter().position(|h| h.0 == *o) else { continue }; let t = pool.add(4 + 4 * n + 2 * h); let first = *s; assert!(first & 0x1f00_0000 != 0x1000_0000 && first & 0x7c00_0000 != 0x1400_0000, "first instruction of a hook");
            *t = first; *t.add(1) = 0x1400_0000 | (s.add(1).offset_from(t.add(1)) as u32 & 0x3ff_ffff); tramp[h] = t as u64 }
        *s = 0x1400_0000 | (q.offset_from(s) as u32 & 0x3ff_ffff);
    }
    pthread_jit_write_protect_np(1); sys_icache_invalidate(p, (size + stubs) as usize);
    let names = imports(); let sys: Vec<u64> = names.iter().map(|s| match symbol(s) { 0 => own.get(s).copied().unwrap_or(0), a => a }).collect(); missing.extend(names.iter().zip(&sys).filter(|(_, a)| **a == 0).map(|(s, _)| *s));
    eprintln!("[gdr] {n} functions, {} system functions, image at {i:#x}, missing: {missing:?}", names.len());
    let _ = GAME.set(Game { size, text: code, index, over: names.iter().map(|s| replaced(s)).collect(), sys, original: original(), tramp });
    if original() { unwind() }
}

pub unsafe fn objc() {
    extern "C" { fn sel_registerName(s: *const c_char) -> u64; fn objc_readClassPair(c: u64, info: u64) -> u64; fn object_getClass(o: u64) -> u64; fn class_replaceMethod(c: u64, s: u64, imp: u64, t: *const c_char) -> u64; }
    let at = |a: u64| (img() + a - BASE) as *mut u64;
    let sel = at(0x100aca5e0); for k in 0..0xf10 / 8 { *sel.add(k) = sel_registerName(*sel.add(k) as _) }
    let mut ok = 0;
    for k in 0..8 {
        let cl = *at(0x100ac7998).add(k) as *mut u64;
        for o in [cl, *cl as *mut u64] { let ro = (*o.add(4) & !7) as *mut u64; *ro.add(5) = 0 } // protocol lists: nobody asks for them
        if objc_readClassPair(cl as u64, at(0x100ac7a10) as u64) != 0 { ok += 1 }
    }
    // the one category: its methods are added by hand
    let cat = *at(0x100ac79d8) as *const u64;
    for meta in 0..2 {
        let ml = *cat.add(2 + meta); if ml == 0 { continue } let mut cl = *cat.add(1); if meta == 1 { cl = object_getClass(cl) } let (fl, n) = (*(ml as *const u32), *((ml + 4) as *const u32));
        for k in 0..n as u64 { if fl & 0x8000_0000 != 0 { let e = (ml + 8 + 12 * k) as *const i32; let f = |j: usize| e.add(j) as u64 + *e.add(j) as i64 as u64; class_replaceMethod(cl, *(f(0) as *const u64), f(2), f(1) as _); }
            else { let e = (ml + 8 + 24 * k) as *const u64; class_replaceMethod(cl, sel_registerName(*e as _), *e.add(2), *e.add(1) as _); } }
    }
    eprintln!("[gdr] {ok} of 8 Objective-C classes ready");
}

/// Exceptions of the original code need its unwind tables known to the system.
unsafe fn unwind() {
    #[repr(C)] struct Info { base: u64, dwarf: u64, dwarf_len: u64, compact: u64, compact_len: u64 }
    extern "C" { fn __unw_add_find_dynamic_unwind_sections(f: extern "C" fn(u64, *mut Info) -> i32) -> i32; }
    extern "C" fn find(a: u64, i: *mut Info) -> i32 { if a < img() || a >= img() + TEXT_END { return 0 } unsafe { *i = Info { base: img(), dwarf: 0, dwarf_len: 0, compact: img() + 0x9806c4, compact_len: 0x1b990 } } 1 }
    eprintln!("[gdr] ORIGINAL code; unwind tables registered: {}", __unw_add_find_dynamic_unwind_sections(find) == 0);
}
/// What tlv_native in native_asm.S calls.
#[no_mangle]
unsafe extern "C" fn tlv_address(d: *const u64) -> u64 { let mut c: C = std::mem::zeroed(); c.x[0] = d as u64; tlv(&mut c); c.x[0] }
