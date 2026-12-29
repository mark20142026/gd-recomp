//! Requests to the game's servers: the page sends them through our relay. The game's network thread waits here, as it does on a Mac.
use crate::*;
#[derive(Default)]
struct Easy { url: String, post: Option<Vec<u8>>, size: Option<usize>, write: u64, write_to: u64, head: u64, head_to: u64, progress: u64, progress_to: u64, xfer: u64, quiet: bool, code: u32, method: Option<String> }
unsafe fn h(a: u64) -> &'static mut Easy { &mut *(a as usize as *mut Easy) }
unsafe fn option(c: A) {
    let (e, k, v) = (h(c.x(0)), c.u(1), c.stack(0)); c.ret(0);
    match k { 10002 => e.url = A(c.0).at_text(v), 10015 | 10165 => { e.post = Some(if let Some(n) = e.size { bytes(v, n).to_vec() } else { cstr(v).to_vec() }) } 60 => { e.size = Some(v as usize).filter(|n| *n != usize::MAX); if let (Some(p), Some(n)) = (&mut e.post, e.size) { p.truncate(n) } } 47 => { if v & 1 != 0 && e.post.is_none() { e.post = Some(vec![]) } } 80 => e.post = None,
        20011 => e.write = v, 10001 => e.write_to = v, 20079 => e.head = v, 10029 => e.head_to = v, 20056 => e.progress = v, 10057 => e.progress_to = v, 20219 => e.xfer = v, 43 => e.quiet = v & 1 != 0, 10036 => e.method = Some(A(c.0).at_text(v)), _ => {} }
}
impl A { fn at_text(self, a: u64) -> String { String::from_utf8_lossy(cstr(a)).into_owned() } }
unsafe fn perform(c: A) {
    let e = h(c.x(0)); let m = e.method.clone().unwrap_or(if e.post.is_some() { "POST" } else { "GET" }.into());
    let (s, r) = service::ask("http", &format!("{m} {}", e.url), e.post.as_deref().unwrap_or(&[])); if s <= 0 { return c.ret(7) } e.code = s as u32;
    if !e.quiet { let n = r.len() as f64; let cb = if e.xfer != 0 { e.xfer } else { e.progress }; if cb != 0 { if e.xfer != 0 { c.call(cb, &[e.progress_to, n as u64, n as u64, 0, 0]); } else { c.setd(0, n); c.setd(1, n); c.setd(2, 0.0); c.setd(3, 0.0); if c.call(cb, &[e.progress_to]) as i32 != 0 { return c.ret(42) } } } }
    if e.write != 0 { for p in r.chunks(16384) { if c.call(e.write, &[p.as_ptr() as usize as u64, 1, p.len() as u64, e.write_to]) != p.len() as u64 { return c.ret(23) } } } c.ret(0)
}
system! { find;
    "_curl_global_init" | "_curl_global_cleanup" => |c| c.ret(0); "_curl_easy_init" => |c| c.ret(Box::into_raw(Box::<Easy>::default()) as usize as u64); "_curl_easy_cleanup" => |c| drop(Box::from_raw(h(c.x(0)))); "_curl_easy_reset" => |c| *h(c.x(0)) = Easy::default();
    "_curl_easy_setopt" => |c| option(c); "_curl_easy_perform" => |c| perform(c); "_curl_easy_getinfo" => |c| { let e = h(c.x(0)); match c.u(1) { 0x200002 => wr(c.stack(0), e.code as u64), k => { log!("curl info {k:#x}"); wr(c.stack(0), 0u64) } } c.ret(0) };
    "_socket" | "_connect" | "_bind" | "_listen" | "_accept" | "_send" | "_recv" | "_select" | "_getaddrinfo" | "_fcntl" | "_shutdown" | "_getsockopt" | "_setsockopt" => |c| c.reti(-1); "_freeaddrinfo" | "___darwin_check_fd_set_overflow" => |c| c.ret(0);
}
