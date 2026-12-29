//! Text that is not drawn with the game's own picture fonts: the page draws it with the fonts of the device.
use crate::*;
pub fn message(_c: A, _class: &str, _sel: &str) -> bool { false }
/// CCImage::initWithString(text, width, height, alignment, font, size): fills the picture like CCImage::initWithImageData does.
pub unsafe fn draw(c: A) {
    let (o, t) = (c.x(0), c.x(1)); if t == 0 { return c.ret(0) } let size = (c.u(6) as i32).max(1); let (s, d) = service::ask("text", &format!("{}|{}|{}|{size}|{}", c.i(2), c.i(3), c.i(4), c.str(5)), cstr(t));
    if s != 0 || d.len() < 12 { return c.ret(0) } let n = |k: usize| u32::from_le_bytes(d[k..k + 4].try_into().unwrap()); let (w, h) = (n(0), n(4)); let p = enter("memory", symbol("__Znam"), &[(w * h * 4) as u64]); std::ptr::copy_nonoverlapping(d[8..].as_ptr(), p as usize as *mut u8, d.len() - 8);
    wr(o + 56, w as u16); wr(o + 58, h as u16); wr(o + 60, 8u32); wr(o + 64, p); wr(o + 72, 1u8); wr(o + 73, 1u8); c.ret(1)
}
