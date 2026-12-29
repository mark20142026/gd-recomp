//! C++ exceptions inside the game: which function handles one is decided by the game's own tables.
use crate::ctx::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;

extern "C-unwind" { pub fn eh_throw(object: u64) -> !; pub fn eh_hostcall(c: *mut C, f: u64); pub fn eh_run(c: *mut C, target: u64) -> u64; }
#[derive(Clone, Copy, Default)]
struct Rec { ty: u64, dtor: u64, handlers: i32, again: bool, host: bool }
static LIVE: Mutex<Option<HashMap<u64, Rec>>> = Mutex::new(None);
thread_local! { static CAUGHT: RefCell<Vec<u64>> = const { RefCell::new(vec![]) }; }
fn rec<T>(o: u64, f: impl FnOnce(&mut Rec) -> T) -> T { let mut l = LIVE.lock().unwrap(); f(l.get_or_insert_with(HashMap::new).entry(o).or_default()) }
fn forget(o: u64) -> Rec { LIVE.lock().unwrap().get_or_insert_with(HashMap::new).remove(&o).unwrap_or_default() }
pub fn type_name(o: u64) -> String { let t = rec(o, |r| r.ty); if t == 0 { "something".into() } else { unsafe { text((*((t + 8) as *const u64) & (!0 >> 1)) as *const _).into() } } }

#[no_mangle]
extern "C" fn rt_host_exception(object: u64, ty: u64) -> u64 { rec(object, |r| *r = Rec { ty, host: true, ..Default::default() }); if crate::trace() { eprintln!("[gdr] a system library threw {}", type_name(object)) } object }

struct Rd(*const u8);
impl Rd {
    fn u8(&mut self) -> u8 { unsafe { let b = *self.0; self.0 = self.0.add(1); b } }
    fn uleb(&mut self) -> u64 { let (mut r, mut s) = (0, 0); loop { let b = self.u8(); r |= ((b & 127) as u64) << s; s += 7; if b < 128 { return r } } }
    fn sleb(&mut self) -> i64 { let (mut r, mut s) = (0i64, 0); loop { let b = self.u8(); r |= ((b & 127) as i64) << s; s += 7; if b < 128 { if s < 64 && b & 64 != 0 { r |= -1 << s } return r } } }
}
/// 1 = this function handles the exception: x0 = object, x1 = which handler.
#[no_mangle]
unsafe extern "C" fn rt_land(c: *mut C, e: *const u64, lsda: u64, action: u64) -> i32 {
    let obj = *e; let mut sel = 0i64;
    if action != 0 {
        let mut p = Rd(lsda as *const u8); p.u8(); let enc = p.u8(); let types = if enc != 0xff { let o = p.uleb(); p.0.add(o as usize) } else { std::ptr::null() };
        p.u8(); let len = p.uleb(); let mut a = Rd(p.0.add((len + action - 1) as usize)); let thrown = rec(obj, |r| r.ty); let (mut found, mut clean) = (false, false);
        loop {
            let filter = a.sleb(); let at = a.0; let next = a.sleb();
            if filter == 0 { clean = true } else if filter < 0 { sel = filter; found = true; break } else {
                assert_eq!(enc & 0x7f, 0x1b, "exception table encoding");
                let t = (types as *const i32).offset(-filter as isize); let mut ti = if t.read_unaligned() == 0 { 0 } else { t as u64 + t.read_unaligned() as i64 as u64 }; if ti != 0 && enc & 0x80 != 0 { ti = *(ti as *const u64) }
                let mut o = obj; // the type decides, base classes included (libc++abi: can_catch is the fifth virtual function)
                if ti == 0 || { crate::can_catch(*(*(ti as *const *const u64)).add(4), ti, thrown, &mut o) } { sel = filter; found = true; break }
            }
            if next == 0 { break } a.0 = at.offset(next as isize);
        }
        if !found && !clean { return 0 }
    }
    (*c).x[0] = obj; (*c).x[1] = sel as u64; 1
}

pub unsafe extern "C-unwind" fn alloc(c: *mut C) { (*c).x[0] = libc::calloc(1, (*c).x[0] as usize + 16) as u64 }
pub unsafe extern "C-unwind" fn free(c: *mut C) { forget((*c).x[0]); libc::free((*c).x[0] as _) }
pub unsafe extern "C-unwind" fn throw(c: *mut C) { let [o, ty, dtor] = [(*c).x[0], (*c).x[1], (*c).x[2]]; rec(o, |r| *r = Rec { ty, dtor, ..Default::default() }); if crate::trace() { eprintln!("[gdr] throw {}", type_name(o)); crate::stack() } eh_throw(o) }
pub unsafe extern "C-unwind" fn resume(c: *mut C) { eh_throw((*c).x[0]) }
pub unsafe extern "C-unwind" fn begin(c: *mut C) { let o = (*c).x[0]; rec(o, |r| { r.handlers += 1; r.again = false }); CAUGHT.with_borrow_mut(|v| v.push(o)) }
pub unsafe extern "C-unwind" fn end(c: *mut C) {
    let Some(o) = CAUGHT.with_borrow_mut(|v| v.pop()) else { return };
    if rec(o, |r| { r.handlers -= 1; r.handlers == 0 && !r.again }) { let r = forget(o); if !r.host { if r.dtor != 0 { (*c).x[0] = o; crate::call_indirect(c, r.dtor) } libc::free(o as _) } }
}
pub unsafe extern "C-unwind" fn rethrow(_: *mut C) { let o = CAUGHT.with_borrow(|v| *v.last().expect("rethrow without an exception")); rec(o, |r| r.again = true); eh_throw(o) }
