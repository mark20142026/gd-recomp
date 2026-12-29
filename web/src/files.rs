//! Files: the game's own ones come from the site when they are asked for, everything it writes stays in the browser's storage.
use crate::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};

pub const RES: &str = "/app/Contents/Resources"; pub const SAVE: &str = "/save";
#[derive(Clone)]
struct Entry { size: u64, time: i64, data: Weak<Vec<u8>> }
static OWN: Mutex<Option<HashMap<String, Entry>>> = Mutex::new(None); static SITE: OnceLock<HashMap<String, u64>> = OnceLock::new(); static SEEN: Mutex<Option<HashMap<String, Weak<Vec<u8>>>>> = Mutex::new(None);
fn own<T>(f: impl FnOnce(&mut HashMap<String, Entry>) -> T) -> T { f(OWN.lock().unwrap().get_or_insert_with(HashMap::new)) }
fn list(t: &[u8]) -> Vec<(String, u64, i64)> { String::from_utf8_lossy(t).lines().filter_map(|l| { let mut p = l.split('\t'); Some((p.next()?.to_string(), p.next()?.parse().ok()?, p.next().and_then(|t| t.parse().ok()).unwrap_or(1_700_000_000))) }).collect() }
pub fn start() {
    let _ = SITE.set(list(&service::file("files.txt").expect("files.txt")).into_iter().map(|(n, s, _)| (n, s)).collect());
    let l = list(&service::ask("saves", "", &[]).1); log!("{} files on the site, {} saved here", SITE.get().unwrap().len(), l.len()); own(|m| for (n, size, time) in l { m.insert(n, Entry { size, time, data: Weak::new() }); });
}
/// One spelling per file: no "//", "." or "..".
fn clean(p: &str) -> String { let mut v: Vec<&str> = vec![]; for s in p.split('/') { match s { "" | "." => {} ".." => { v.pop(); } s => v.push(s) } } if !p.starts_with('/') { return format!("{RES}/{}", v.join("/")) } format!("/{}", v.join("/")) }
fn relative(p: &str) -> Option<&str> { p.strip_prefix(RES)?.strip_prefix('/') }
pub fn only_medium_textures() -> bool {
    raw_site("GJ_GameSheet-hd.png").is_some() && raw_site("GJ_GameSheet-uhd.png").is_none()
}
fn raw_site(n: &str) -> Option<(&'static str, u64)> {
    SITE.get()?.get_key_value(n).map(|(k, s)| (k.as_str(), *s))
}
fn on_site(p: &str) -> Option<(&'static str, u64)> {
    let n = relative(p)?;
    raw_site(n).or_else(|| fallback_assets::density_aliases(n)?.iter().find_map(|alias| raw_site(alias)))
}
fn icon_choice(n: &str) -> Option<(&str, String, &'static str, u64, &str)> {
    let (requested, default, ext) = fallback_assets::icon_default(n)?;
    // The fallback texture and its atlas must come from the same resolution.
    for scale in ["-hd", "@2x", ""] {
        let png = format!("icons/{default}{scale}.png");
        let plist = format!("icons/{default}{scale}.plist");
        if let (Some((image, size)), Some((atlas, asize))) = (raw_site(&png), raw_site(&plist)) {
            return if ext == "png" { Some((requested, default, image, size, ext)) }
                   else { Some((requested, default, atlas, asize, ext)) };
        }
    }
    None
}
fn read_site(n: &str) -> Option<Arc<Vec<u8>>> {
    if let Some(d) = SEEN.lock().unwrap().get_or_insert_with(HashMap::new).get(n).and_then(|w| w.upgrade()) { return Some(d) }
    let a = Arc::new(service::file(&format!("Resources/{n}"))?);
    SEEN.lock().unwrap().as_mut().unwrap().insert(n.into(), Arc::downgrade(&a));
    Some(a)
}
fn fallback(p: &str) -> Option<Arc<Vec<u8>>> {
    let n = relative(p)?;
    if let Some(bytes) = fallback_assets::effect(n) { return Some(bytes) }
    let (requested, default, source, _, ext) = icon_choice(n)?;
    let bytes = read_site(source)?;
    if ext == "png" { return Some(bytes) }
    // Cocos looks up frames by requested icon ID. Adapt the default atlas's XML names, not its art.
    let xml = std::str::from_utf8(&bytes).ok()?;
    Some(Arc::new(xml.replace(&default, requested).into_bytes()))
}
fn fallback_size(p: &str) -> Option<u64> {
    let n = relative(p)?;
    if let Some(bytes) = fallback_assets::effect(n) { return Some(bytes.len() as u64) }
    let (requested, default, _, size, ext) = icon_choice(n)?;
    if ext == "png" || requested.len() == default.len() { return Some(size) }
    Some(fallback(p)?.len() as u64)
}
#[cfg(feature = "asset-trace")]
fn trace_absent(path: &str) {
    // Opt-in diagnostics for incomplete local resource bundles. Do not log saved files.
    if !path.starts_with(RES) { return }
    static LOGGED: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);
    let mut logged = LOGGED.lock().unwrap();
    let seen = logged.get_or_insert_with(Default::default);
    if seen.len() < 200 && seen.insert(path.into()) { log!("resource not in bundle: {path}"); }
}
pub fn size(p: &str) -> Option<(u64, i64)> { let p = clean(p); own(|m| m.get(&p).map(|e| (e.size, e.time))).or_else(|| on_site(&p).map(|s| s.1).or_else(|| fallback_size(&p)).map(|s| (s, 1_700_000_000))) }
fn is_dir(p: &str) -> bool { let p = clean(p); if p == "/" || p == SAVE || p == RES { return true } let q = format!("{p}/"); own(|m| m.keys().any(|k| k.starts_with(&q))) || p.strip_prefix(RES).and_then(|r| r.strip_prefix('/')).is_some_and(|r| SITE.get().unwrap().keys().any(|k| k.starts_with(r) && k.as_bytes().get(r.len()) == Some(&b'/'))) || made(&p, false) }
fn made(p: &str, new: bool) -> bool { static D: Mutex<Vec<String>> = Mutex::new(vec![]); let mut d = D.lock().unwrap(); if new { d.push(p.into()) } d.iter().any(|x| x == p) }
pub fn exists(p: &str) -> bool { size(p).is_some() || is_dir(p) }
pub fn read(p: &str) -> Option<Arc<Vec<u8>>> {
    let p = clean(p);
    if let Some(e) = own(|m| m.get(&p).cloned()) { if let Some(d) = e.data.upgrade() { return Some(d) } let (s, v) = service::ask("load", &p, &[]); if s != 0 { return None } let a = Arc::new(v); own(|m| if let Some(e) = m.get_mut(&p) { e.data = Arc::downgrade(&a) }); return Some(a) }
    if let Some((n, _)) = on_site(&p) { return read_site(n) }
    if let Some(data) = fallback(&p) { return Some(data) }
    #[cfg(feature = "asset-trace")]
    trace_absent(&p);
    None
}
pub fn write(p: &str, d: Vec<u8>) { let p = clean(p); let (s, _) = service::ask("save", &p, &d); if s != 0 { log!("could not save {p}: {s}") } own(|m| m.insert(p, Entry { size: d.len() as u64, time: (game::now() / 1e6) as i64, data: Weak::new() })); }
pub fn remove(p: &str) -> bool { let p = clean(p); if own(|m| m.remove(&p)).is_none() { return false } service::ask("delete", &p, &[]); true }
fn rename(a: &str, b: &str) -> bool { let Some(d) = read(a) else { return false }; if own(|m| !m.contains_key(&clean(a))) { return false } write(b, d.to_vec()); remove(a) }
fn children(p: &str) -> Vec<(String, bool)> {
    let p = clean(p); let q = format!("{p}/"); let mut v: Vec<(String, bool)> = vec![]; let mut add = |r: &str| { let (n, d) = match r.split_once('/') { Some((n, _)) => (n, true), None => (r, false) }; if !v.iter().any(|x| x.0 == n) { v.push((n.into(), d)) } };
    own(|m| for k in m.keys() { if let Some(r) = k.strip_prefix(&q) { add(r) } }); if let Some(r) = q.strip_prefix(RES).and_then(|r| r.strip_prefix('/')) { for k in SITE.get().unwrap().keys() { if let Some(s) = k.strip_prefix(r) { add(s) } } } v
}

// ---- open files ----
struct Open { path: String, data: Arc<Vec<u8>>, new: Option<Vec<u8>>, at: usize, end: bool, back: Vec<u8>, std: bool }
fn open(p: &str, read_: bool, write_: bool, append: bool, fresh: bool) -> Option<Box<Open>> {
    let data = if fresh { Default::default() } else { match read(p) { Some(d) => d, None if append => Default::default(), None => return None } }; let _ = read_;
    let new = write_.then(|| data.to_vec()); let at = if append { data.len() } else { 0 }; Some(Box::new(Open { path: p.into(), data, new, at, end: false, back: vec![], std: false }))
}
impl Open {
    fn all(&self) -> &[u8] { self.new.as_deref().unwrap_or(&self.data) }
    fn get(&mut self, n: usize) -> &[u8] { while let (Some(b), true) = (self.back.pop(), self.at > 0) { let _ = b; self.at -= 1 } let l = self.all().len(); let a = self.at.min(l); let e = (a + n).min(l); if a + n > l { self.end = true } self.at = e; &self.all()[a..e] }
    fn put(&mut self, s: &[u8]) { if self.std { log!("{}", String::from_utf8_lossy(s).trim_end()); return } let at = self.at; let Some(v) = &mut self.new else { return }; if v.len() < at + s.len() { v.resize(at + s.len(), 0) } v[at..at + s.len()].copy_from_slice(s); self.at += s.len() }
    fn seek(&mut self, o: i64, w: i32) -> i64 { let b = match w { 0 => 0, 1 => self.at as i64, _ => self.all().len() as i64 }; if b + o < 0 { return -1 } self.at = (b + o) as usize; self.end = false; self.back.clear(); self.at as i64 }
    fn save(&mut self) { if let Some(v) = self.new.take() { write(&self.path, v) } }
}
pub fn standard(_out: bool) -> u64 { Box::into_raw(Box::new(Open { path: "".into(), data: Default::default(), new: None, at: 0, end: true, back: vec![], std: true })) as usize as u64 }
unsafe fn h(a: u64) -> &'static mut Open { &mut *(a as usize as *mut Open) }
unsafe fn stat(c: A) { let p = c.str(0); let b = c.x(1); let (mode, s, t) = match size(&p) { Some((s, t)) => (0o100644u16, s, t), None if is_dir(&p) => (0o040755, 0, 0), None => { clib::set_errno(2); return c.reti(-1) } }; std::ptr::write_bytes(b as usize as *mut u8, 0, 144); wr(b + 4, mode); for o in [32, 48, 64, 80] { wr(b + o, t) } wr(b + 96, s); c.ret(0) }
struct Dir { left: Vec<(String, bool)>, buf: u64 }
system! { find;
    "_fopen" => |c| { let (p, m) = (c.str(0), c.str(1)); let (r, w, a, p2) = (m.contains('r'), m.contains('w'), m.contains('a'), m.contains('+')); match open(&p, r || p2, w || a || p2, a, w) { Some(f) => c.ret(Box::into_raw(f) as usize as u64), None => { clib::set_errno(2); c.ret(0) } } };
    "_fclose" => |c| { let f = h(c.x(0)); if !f.std { f.save(); drop(Box::from_raw(f)) } c.ret(0) };
    "_fread" => |c| { let (d, s, n) = (c.x(0), c.n(1), c.n(2)); if s == 0 { return c.ret(0) } let r = h(c.x(3)).get(s * n); std::ptr::copy_nonoverlapping(r.as_ptr(), d as usize as *mut u8, r.len()); c.ret((r.len() / s) as u64) };
    "_fwrite" => |c| { h(c.x(3)).put(bytes(c.x(0), c.n(1) * c.n(2))); c.ret(c.x(2)) }; "_fputs" => |c| { h(c.x(1)).put(c.cstr(0)); c.ret(1) }; "_fputc" => |c| { h(c.x(1)).put(&[c.x(0) as u8]); c.ret(c.x(0)) }; "_fputwc" => |c| c.ret(c.x(0));
    "_fprintf" => |c| { let s = clib::format(c.cstr(1), clib::args(c.rest())); h(c.x(0)).put(&s); c.reti(s.len() as i32) }; "_vfprintf" => |c| { let s = clib::format(c.cstr(1), clib::args(c.x(2))); h(c.x(0)).put(&s); c.reti(s.len() as i32) };
    "_fgets" => |c| { let (d, n) = (c.x(0), c.n(1)); let f = h(c.x(2)); let mut k = 0; while k + 1 < n { let g = f.get(1); if g.is_empty() { break } let b = g[0]; wr(d + k as u64, b); k += 1; if b == b'\n' { break } } wr(d + k as u64, 0u8); c.ret(if k == 0 { 0 } else { d }) };
    "_getc" | "_getwc" => |c| { let g = h(c.x(0)).get(1); let r = g.first().map(|b| *b as i32).unwrap_or(-1); c.reti(r) }; "_ungetc" | "_ungetwc" => |c| { let f = h(c.x(1)); if f.at > 0 { f.at -= 1; f.end = false } c.ret(c.x(0)) };
    "_fseek" | "_fseeko" => |c| { let r = h(c.x(0)).seek(c.x(1) as i64, c.i(2)); c.reti(if r < 0 { -1 } else { 0 }) }; "_ftell" | "_ftello" => |c| c.ret(h(c.x(0)).at as u64); "_rewind" => |c| { h(c.x(0)).seek(0, 0); };
    "_feof" => |c| c.ret(h(c.x(0)).end as u64); "_ferror" => |c| c.ret(0); "_fflush" | "_setbuf" => |c| c.ret(0);
    "_open" => |c| { let f = c.i(1); match open(&c.str(0), true, f & 3 != 0, f & 8 != 0, f & 0x400 != 0 || (f & 0x200 != 0 && size(&c.str(0)).is_none())) { Some(o) => c.ret(Box::into_raw(o) as usize as u64), None => { clib::set_errno(2); c.reti(-1) } } };
    "_close" => |c| { h(c.x(0)).save(); drop(Box::from_raw(h(c.x(0)))); c.ret(0) }; "_read" => |c| { let d = c.x(1); let r = h(c.x(0)).get(c.n(2)); std::ptr::copy_nonoverlapping(r.as_ptr(), d as usize as *mut u8, r.len()); c.ret(r.len() as u64) }; "_write" => |c| { h(c.x(0)).put(bytes(c.x(1), c.n(2))); c.ret(c.x(2)) }; "_lseek" => |c| { let r = h(c.x(0)).seek(c.x(1) as i64, c.i(2)); c.retl(r) };
    "_stat" => |c| stat(c); "_mkdir" => |c| { made(&clean(&c.str(0)), true); c.ret(0) }; "_umask" => |c| c.ret(0); "_remove" => |c| c.reti(if remove(&c.str(0)) { 0 } else { -1 }); "_rename" => |c| c.reti(if rename(&c.str(0), &c.str(1)) { 0 } else { -1 });
    "_opendir" => |c| { let p = c.str(0); if !is_dir(&p) { return c.ret(0) } c.ret(Box::into_raw(Box::new(Dir { left: children(&p), buf: alloc(1048) })) as usize as u64) };
    "_readdir" => |c| { let d = &mut *(c.p::<Dir>(0)); let Some((n, dir)) = d.left.pop() else { return c.ret(0) }; let b = d.buf; std::ptr::write_bytes(b as usize as *mut u8, 0, 1048); wr(b, 1u64); wr(b + 16, 1048u16); wr(b + 18, n.len() as u16); wr(b + 20, if dir { 4u8 } else { 8 }); std::ptr::copy_nonoverlapping(n.as_ptr(), (b + 21) as usize as *mut u8, n.len()); c.ret(b) };
    "_closedir" => |c| { let d = Box::from_raw(c.p::<Dir>(0)); free(d.buf); c.ret(0) };
}
