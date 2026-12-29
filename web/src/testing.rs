//! What the automatic player (app/src/harness.rs) needs here: instructions from the page or the test runner, and a place for its notes.
use crate::service;
use std::io::Write;
pub fn spec() -> Option<String> { let (s, v) = service::ask("spec", "", &[]); (s == 0).then(|| String::from_utf8_lossy(&v).into_owned()) }
struct Out(String);
impl Write for Out { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { service::ask("out", &self.0, b); Ok(b.len()) } fn flush(&mut self) -> std::io::Result<()> { Ok(()) } }
pub fn output(p: &str) -> Box<dyn Write> { Box::new(Out(p.into())) }
pub fn over() -> ! { crate::game::quit(0) }
/// Opens a screen of the game without the way through its menus.
pub unsafe fn scene(c: *mut crate::ctx::C, what: &str) {
    use crate::{harness::call, *}; let (n, arg) = what.split_once(' ').unwrap_or((what, ""));
    let string = |t: &str| { let p = alloc(24); if t.len() < 23 { std::ptr::copy_nonoverlapping(t.as_ptr(), p as usize as *mut u8, t.len()); wr(p + 23, t.len() as u8) } else { wr(p, cdup(t.as_bytes())); wr(p + 8, t.len() as u64); wr(p + 16, 1u64 << 63 | (t.len() as u64 + 1)) } p };
    let s = match n { "creator" => call(c, 0x2272fc, &[]), "garage" => call(c, 0x2e1db8, &[]), "levels" => call(c, 0x396ec4, &[arg.parse().unwrap_or(0)]), "find" => call(c, 0x6152f0, &[0]), "gauntlets" => call(c, 0x4ed710, &[0]), "secret" => call(c, 0x3fe584, &[]),
        "search" => { let o = call(c, 0x4dded0, &[0, string(arg)]); call(c, 0x3ea3d8, &[o]) } _ => return log!("no screen {n}") };
    let d = call(c, 0x3e19b0, &[]); call(c, 0x3e3400, &[d, s]);
}
