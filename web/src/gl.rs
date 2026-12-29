//! OpenGL of a Mac on top of WebGL 2. Two things are missing there and are done here: drawing straight from the program's memory, and
//! writing into a mapped buffer.
use crate::*;
use std::cell::UnsafeCell;
use std::collections::HashMap;

macro_rules! ext { ($($n:ident($($a:ident: $t:ty),*) $(-> $r:ty)?;)*) => { extern "C" { $(fn $n($($a: $t),*) $(-> $r)?;)* } } }
ext! {
    glActiveTexture(a: u32); glAttachShader(a: u32, b: u32); glBindAttribLocation(a: u32, b: u32, c: *const u8); glBindBuffer(a: u32, b: u32); glBindFramebuffer(a: u32, b: u32); glBindRenderbuffer(a: u32, b: u32); glBindTexture(a: u32, b: u32); glBindVertexArray(a: u32);
    glBlendEquation(a: u32); glBlendFunc(a: u32, b: u32); glBufferData(a: u32, n: usize, p: *const u8, u: u32); glBufferSubData(a: u32, o: usize, n: usize, p: *const u8); glCheckFramebufferStatus(a: u32) -> u32; glClear(a: u32); glClearColor(a: f32, b: f32, c: f32, d: f32); glClearDepthf(a: f32); glClearStencil(a: i32);
    glCompileShader(a: u32); glCompressedTexImage2D(a: u32, b: i32, c: u32, d: i32, e: i32, f: i32, g: i32, p: *const u8); glCreateProgram() -> u32; glCreateShader(a: u32) -> u32; glDeleteBuffers(n: i32, p: *const u32); glDeleteFramebuffers(n: i32, p: *const u32); glDeleteProgram(a: u32); glDeleteRenderbuffers(n: i32, p: *const u32); glDeleteShader(a: u32); glDeleteTextures(n: i32, p: *const u32); glDeleteVertexArrays(n: i32, p: *const u32);
    glDepthFunc(a: u32); glDepthMask(a: u8); glDisable(a: u32); glDisableVertexAttribArray(a: u32); glDrawArrays(a: u32, b: i32, c: i32); glDrawElements(a: u32, b: i32, c: u32, d: u32); glEnable(a: u32); glEnableVertexAttribArray(a: u32); glFramebufferRenderbuffer(a: u32, b: u32, c: u32, d: u32); glFramebufferTexture2D(a: u32, b: u32, c: u32, d: u32, e: i32);
    glGenBuffers(n: i32, p: *mut u32); glGenFramebuffers(n: i32, p: *mut u32); glGenRenderbuffers(n: i32, p: *mut u32); glGenTextures(n: i32, p: *mut u32); glGenVertexArrays(n: i32, p: *mut u32); glGenerateMipmap(a: u32); glGetBooleanv(a: u32, p: *mut u8); glGetError() -> u32; glGetFloatv(a: u32, p: *mut f32); glGetIntegerv(a: u32, p: *mut i32);
    glGetProgramInfoLog(a: u32, n: i32, l: *mut i32, p: *mut u8); glGetProgramiv(a: u32, b: u32, p: *mut i32); glGetShaderInfoLog(a: u32, n: i32, l: *mut i32, p: *mut u8); glGetShaderSource(a: u32, n: i32, l: *mut i32, p: *mut u8); glGetShaderiv(a: u32, b: u32, p: *mut i32); glGetString(a: u32) -> *const u8; glGetUniformLocation(a: u32, p: *const u8) -> i32; glIsEnabled(a: u32) -> u8; glLineWidth(a: f32); glLinkProgram(a: u32); glPixelStorei(a: u32, b: i32); glReadPixels(a: i32, b: i32, c: i32, d: i32, e: u32, f: u32, p: *mut u8); glRenderbufferStorage(a: u32, b: u32, c: i32, d: i32);
    glScissor(a: i32, b: i32, c: i32, d: i32); glShaderSource(a: u32, n: i32, p: *const *const u8, l: *const i32); glStencilFunc(a: u32, b: i32, c: u32); glStencilMask(a: u32); glStencilOp(a: u32, b: u32, c: u32); glTexImage2D(a: u32, b: i32, c: i32, d: i32, e: i32, f: i32, g: u32, h: u32, p: *const u8); glTexParameteri(a: u32, b: u32, c: i32);
    glUniform1f(l: i32, a: f32); glUniform1i(l: i32, a: i32); glUniform2f(l: i32, a: f32, b: f32); glUniform2fv(l: i32, n: i32, p: *const f32); glUniform2i(l: i32, a: i32, b: i32); glUniform2iv(l: i32, n: i32, p: *const i32); glUniform3f(l: i32, a: f32, b: f32, c: f32); glUniform3fv(l: i32, n: i32, p: *const f32); glUniform3i(l: i32, a: i32, b: i32, c: i32); glUniform3iv(l: i32, n: i32, p: *const i32); glUniform4f(l: i32, a: f32, b: f32, c: f32, d: f32); glUniform4fv(l: i32, n: i32, p: *const f32); glUniform4i(l: i32, a: i32, b: i32, c: i32, d: i32); glUniform4iv(l: i32, n: i32, p: *const i32); glUniformMatrix3fv(l: i32, n: i32, t: u8, p: *const f32); glUniformMatrix4fv(l: i32, n: i32, t: u8, p: *const f32);
    glUseProgram(a: u32); glVertexAttribPointer(a: u32, b: i32, c: u32, d: u8, e: i32, p: u32); glViewport(a: i32, b: i32, c: i32, d: i32);
}
#[derive(Clone, Copy, Default, Debug)] struct Attr { on: bool, n: i32, ty: u32, norm: u8, stride: i32, at: u64, buf: u32 }
/// What the graphics chip was told last: saying it again costs time in a browser.
#[derive(Default)] struct Told { unit: u32, tex: [u32; 8], on: HashMap<u32, bool>, blend: (u32, u32), program: u32, vao: u32, frame: u32, view: [i32; 4], buffer: u32 }
#[derive(Default)] struct S { told: Told, vao: u32, vaos: HashMap<u32, ([Attr; 8], u32)>, array: u32, sizes: HashMap<u32, usize>, map: HashMap<u32, (u64, usize)>, stream: Vec<u32>, turn: usize, index: Vec<u32>, turn_i: usize, pub draws: u32, pub sent: usize, strings: HashMap<u32, u64> }
struct Cell(UnsafeCell<Option<S>>); unsafe impl Sync for Cell {} static ST: Cell = Cell(UnsafeCell::new(None)); // drawing happens on the main thread only
#[allow(clippy::mut_from_ref)] fn s() -> &'static mut S { unsafe { (*ST.0.get()).get_or_insert_with(S::default) } }
impl S { fn a(&mut self) -> &mut ([Attr; 8], u32) { self.vaos.entry(self.vao).or_default() } }
/// The vertex array the game chose last; passed on only when something uses it.
unsafe fn vao() { let s = s(); if s.told.vao != s.vao { s.told.vao = s.vao; glBindVertexArray(s.vao) } }
unsafe fn array(b: u32) { let t = &mut s().told; if t.buffer != b { t.buffer = b; glBindBuffer(ARRAY, b) } }
unsafe fn switch(k: u32, on: bool) { if known(k) && s().told.on.insert(k, on) != Some(on) { if on { glEnable(k) } else { glDisable(k) } } }
pub fn numbers() -> (u32, usize) { let s = s(); let r = (s.draws, s.sent); s.draws = 0; s.sent = 0; r }
const ARRAY: u32 = 0x8892; const ELEMENT: u32 = 0x8893; const STREAM: u32 = 0x88E0;
fn width(ty: u32) -> usize { match ty { 0x1400 | 0x1401 => 1, 0x1402 | 0x1403 => 2, _ => 4 } }
unsafe fn next(v: &mut Vec<u32>, turn: &mut usize) -> u32 { if v.is_empty() { v.resize(64, 0); glGenBuffers(64, v.as_mut_ptr()) } *turn = (*turn + 1) % 64; v[*turn] }
/// Vertices that lie in the program's memory are handed over for this one drawing.
unsafe fn hand_over(first: usize, count: usize) {
    vao();
    let s = s();
    let attributes = s.a().0;
    // At most eight attributes can be active; avoid a heap allocation on each streamed draw.
    let mut active = [(0usize, Attr::default()); 8];
    let mut nactive = 0;
    for (index, attr) in attributes.into_iter().enumerate() {
        if attr.on && attr.buf == 0 && attr.at != 0 {
            active[nactive] = (index, attr);
            nactive += 1;
        }
    }
    let on = &mut active[..nactive];
    on.sort_unstable_by_key(|(index, attr)| (attr.at, *index));
    let mut k = 0; while k < on.len() { // attributes of the same records go together
        let base = on[k].1; let size = |a: &Attr| a.n as usize * width(a.ty); let step = if base.stride == 0 { size(&base) } else { base.stride as usize }; let mut e = k + 1; while e < on.len() && on[e].1.stride as usize == step && on[e].1.at + size(&on[e].1) as u64 <= base.at + step as u64 { e += 1 }
        let last = &on[e - 1].1; let n = (count - 1) * step + (last.at - base.at) as usize + size(last); let b = next(&mut s.stream, &mut s.turn); array(b); glBufferData(ARRAY, n, (base.at as usize + first * step) as *const u8, STREAM); s.sent += n;
        for (i, a) in &on[k..e] { glVertexAttribPointer(*i as u32, a.n, a.ty, a.norm, step as i32, (a.at - base.at) as u32); } k = e;
    }
}
/// For tests: the first drawings WebGL refuses.
unsafe fn check(what: &str) { static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); if !cfg!(feature = "check") || N.load(std::sync::atomic::Ordering::Relaxed) > 6 { return } let e = glGetError(); if e != 0 { N.fetch_add(1, std::sync::atomic::Ordering::Relaxed); let s = s(); let a = s.a().0; log!("GL error {e:#x} at {what}, vao {} array {} {:?}", s.vao, s.array, a.iter().enumerate().filter(|x| x.1.on).map(|(i, a)| (i, *a, s.sizes.get(&a.buf).copied())).collect::<Vec<_>>()); stack() } }
unsafe fn draw_arrays(c: A) { let (m, f, n) = (c.u(0), c.i(1), c.i(2)); if n <= 0 { return } vao(); let st = s(); st.draws += 1; let own = st.a().0.iter().any(|a| a.on && a.buf == 0 && a.at != 0); if own { hand_over(f as usize, n as usize); glDrawArrays(m, 0, n) } else { glDrawArrays(m, f, n) } }
unsafe fn draw_elements(c: A) {
    let (m, n, ty, at) = (c.u(0), c.i(1), c.u(2), c.x(3)); if n <= 0 { return } vao(); let st = s(); st.draws += 1; let el = st.a().1; if el != 0 { return glDrawElements(m, n, ty, at as u32) }
    let w = width(ty); let top = match w { 1 => bytes(at, n as usize).iter().copied().max().unwrap() as usize, 2 => (0..n as u64).map(|k| rd::<u16>(at + 2 * k)).max().unwrap() as usize, _ => (0..n as u64).map(|k| rd::<u32>(at + 4 * k)).max().unwrap() as usize };
    hand_over(0, top + 1); let b = next(&mut st.index, &mut st.turn_i); glBindBuffer(ELEMENT, b); glBufferData(ELEMENT, n as usize * w, at as usize as *const u8, STREAM); st.sent += n as usize * w; glDrawElements(m, n, ty, 0); glBindBuffer(ELEMENT, 0);
}
unsafe fn source(c: A) {
    let mut t = String::new(); for k in 0..c.x(1) { let p = rd::<u64>(c.x(2) + 8 * k); let n = if c.x(3) == 0 { -1 } else { rd::<i32>(c.x(3) + 4 * k) }; t += &String::from_utf8_lossy(if n < 0 { cstr(p) } else { bytes(p, n as usize) }); }
    let t = t.lines().filter(|l| !l.trim_start().starts_with("#version")).collect::<Vec<_>>().join("\n"); let t = format!("precision highp float;\nprecision highp int;\n{t}\0"); let p = t.as_ptr(); glShaderSource(c.u(0), 1, &p, std::ptr::null());
}
unsafe fn compiled(sh: u32) { let mut ok = 0; glGetShaderiv(sh, 0x8B81, &mut ok); if ok == 0 { let mut b = vec![0u8; 2000]; let mut n = 0; glGetShaderInfoLog(sh, 2000, &mut n, b.as_mut_ptr()); log!("shader: {}", String::from_utf8_lossy(&b[..n as usize])) } }
unsafe fn floats(p: *mut u8) -> *const f32 { p as *const f32 }
/// Formats a Mac knows by other names.
fn format(f: u32) -> u32 { match f { 0x8058 => 0x1908, 0x8051 => 0x1907, 0x80E1 => 0x1908, 0x8056 | 0x8057 => 0x1908, f => f } }

extern "C" { fn js_canvas(w: i32, h: i32) -> i32; }
pub fn start(w: i32, h: i32) -> bool { unsafe { js_canvas(w, h) > 0 } }

system! { find;
    "_glActiveTexture" => |c| { let u = c.u(0); let t = &mut s().told; if t.unit != u { t.unit = u; glActiveTexture(u) } }; "_glAlphaFunc" => |c| {}; "_glAttachShader" => |c| glAttachShader(c.u(0), c.u(1)); "_glBindAttribLocation" => |c| glBindAttribLocation(c.u(0), c.u(1), c.p(2));
    "_glBindBuffer" => |c| { if c.u(0) == ARRAY { s().array = c.u(1) } else { if c.u(0) == ELEMENT { vao(); if s().a().1 == c.u(1) { return } s().a().1 = c.u(1) } glBindBuffer(c.u(0), c.u(1)) } };
    "_glBindFramebuffer" => |c| { let f = c.u(1); if s().told.frame != f { s().told.frame = f; glBindFramebuffer(c.u(0), f) } }; "_glBindRenderbuffer" => |c| glBindRenderbuffer(c.u(0), c.u(1)); "_glBindTexture" => |c| { let t = &mut s().told; let u = (t.unit.max(0x84C0) - 0x84C0) as usize; if u < 8 { if t.tex[u] == c.u(1) { return } t.tex[u] = c.u(1) } glBindTexture(c.u(0), c.u(1)) }; "_glBindVertexArrayAPPLE" => |c| s().vao = c.u(0);
    "_glBlendEquation" => |c| glBlendEquation(c.u(0)); "_glBlendFunc" => |c| { let b = (c.u(0), c.u(1)); if s().told.blend != b { s().told.blend = b; glBlendFunc(b.0, b.1) } };
    "_glBufferData" => |c| { if c.u(0) == ARRAY { array(s().array) } else { vao() } let st = s(); let b = if c.u(0) == ARRAY { st.array } else { st.a().1 }; st.sizes.insert(b, c.n(1)); st.sent += c.n(1); glBufferData(c.u(0), c.n(1), c.p(2), c.u(3)) };
    "_glBufferSubData" => |c| { if c.u(0) == ARRAY { array(s().array) } else { vao() } s().sent += c.n(2); glBufferSubData(c.u(0), c.n(1), c.n(2), c.p(3)) };
    "_glMapBuffer" => |c| { let st = s(); let b = if c.u(0) == ARRAY { st.array } else { st.a().1 }; let n = st.sizes.get(&b).copied().unwrap_or(0); let m = st.map.entry(b).or_insert((0, 0)); if m.1 < n { free(m.0); *m = (alloc(n), n) } c.ret(m.0) };
    "_glUnmapBuffer" => |c| { if c.u(0) == ARRAY { array(s().array) } else { vao() } let st = s(); let b = if c.u(0) == ARRAY { st.array } else { st.a().1 }; let n = st.sizes.get(&b).copied().unwrap_or(0); if let Some(m) = st.map.get(&b) { st.sent += n; glBufferSubData(c.u(0), 0, n, m.0 as usize as *const u8) } c.ret(1) };
    "_glCheckFramebufferStatus" => |c| c.ret(glCheckFramebufferStatus(c.u(0)) as u64); "_glClear" => |c| glClear(c.u(0)); "_glClearColor" => |c| glClearColor(c.f(0), c.f(1), c.f(2), c.f(3)); "_glClearDepth" => |c| glClearDepthf(c.d(0) as f32); "_glClearStencil" => |c| glClearStencil(c.i(0));
    "_glCompileShader" => |c| { glCompileShader(c.u(0)); compiled(c.u(0)) }; "_glCompressedTexImage2D" => |c| glCompressedTexImage2D(c.u(0), c.i(1), c.u(2), c.i(3), c.i(4), c.i(5), c.i(6), c.p(7)); "_glCreateProgram" => |c| c.ret(glCreateProgram() as u64); "_glCreateShader" => |c| c.ret(glCreateShader(c.u(0)) as u64);
    "_glDeleteBuffers" => |c| { for k in 0..c.x(0) { let b = rd::<u32>(c.x(1) + 4 * k); if let Some(m) = s().map.remove(&b) { free(m.0) } if s().array == b { s().array = 0 } if s().told.buffer == b { s().told.buffer = 0 } } glDeleteBuffers(c.i(0), c.p(1)) }; "_glDeleteFramebuffers" => |c| { for k in 0..c.x(0) { if rd::<u32>(c.x(1) + 4 * k) == s().told.frame { s().told.frame = 0 } } glDeleteFramebuffers(c.i(0), c.p(1)) }; "_glDeleteProgram" => |c| glDeleteProgram(c.u(0)); "_glDeleteRenderbuffers" => |c| glDeleteRenderbuffers(c.i(0), c.p(1)); "_glDeleteShader" => |c| glDeleteShader(c.u(0)); "_glDeleteTextures" => |c| { for k in 0..c.x(0) { let t = rd::<u32>(c.x(1) + 4 * k); for u in s().told.tex.iter_mut() { if *u == t { *u = 0 } } } glDeleteTextures(c.i(0), c.p(1)) }; "_glDeleteVertexArraysAPPLE" => |c| { for k in 0..c.x(0) { let v = rd::<u32>(c.x(1) + 4 * k); if v != 0 { s().vaos.remove(&v); if s().vao == v { s().vao = 0 } if s().told.vao == v { s().told.vao = 0 } } } glDeleteVertexArrays(c.i(0), c.p(1)) };
    "_glDepthFunc" => |c| glDepthFunc(c.u(0)); "_glDepthMask" => |c| glDepthMask(c.x(0) as u8); "_glDisable" => |c| switch(c.u(0), false); "_glEnable" => |c| switch(c.u(0), true);
    "_glEnableVertexAttribArray" => |c| { vao(); s().a().0[c.n(0)].on = true; glEnableVertexAttribArray(c.u(0)) }; "_glDisableVertexAttribArray" => |c| { vao(); s().a().0[c.n(0)].on = false; glDisableVertexAttribArray(c.u(0)) };
    "_glDrawArrays" => |c| { draw_arrays(c); check("arrays") }; "_glDrawElements" => |c| { draw_elements(c); check("elements") };
    "_glFramebufferRenderbuffer" => |c| glFramebufferRenderbuffer(c.u(0), c.u(1), c.u(2), c.u(3)); "_glFramebufferTexture2D" => |c| glFramebufferTexture2D(c.u(0), c.u(1), c.u(2), c.u(3), c.i(4));
    "_glGenBuffers" => |c| glGenBuffers(c.i(0), c.p(1)); "_glGenFramebuffers" => |c| glGenFramebuffers(c.i(0), c.p(1)); "_glGenRenderbuffers" => |c| glGenRenderbuffers(c.i(0), c.p(1)); "_glGenTextures" => |c| glGenTextures(c.i(0), c.p(1)); "_glGenVertexArraysAPPLE" => |c| glGenVertexArrays(c.i(0), c.p(1)); "_glGenerateMipmap" => |c| glGenerateMipmap(c.u(0));
    "_glGetBooleanv" => |c| glGetBooleanv(c.u(0), c.p(1)); "_glGetError" => |c| c.ret(0); "_glGetFloatv" => |c| if c.u(0) == 0x0BA2 { wr(c.x(1), s().told.view.map(|v| v as f32)) } else { glGetFloatv(c.u(0), c.p(1)) }; "_glGetIntegerv" => |c| match c.u(0) { 0x8CA6 => wr(c.x(1), s().told.frame), 0x0BA2 => wr(c.x(1), s().told.view), k => glGetIntegerv(k, c.p(1)) }; // asking the chip would mean waiting for it "_glIsEnabled" => |c| c.ret(if known(c.u(0)) { glIsEnabled(c.u(0)) as u64 } else { 0 });
    "_glGetProgramInfoLog" => |c| glGetProgramInfoLog(c.u(0), c.i(1), c.p(2), c.p(3)); "_glGetProgramiv" => |c| glGetProgramiv(c.u(0), c.u(1), c.p(2)); "_glGetShaderInfoLog" => |c| glGetShaderInfoLog(c.u(0), c.i(1), c.p(2), c.p(3)); "_glGetShaderSource" => |c| glGetShaderSource(c.u(0), c.i(1), c.p(2), c.p(3)); "_glGetShaderiv" => |c| glGetShaderiv(c.u(0), c.u(1), c.p(2));
    "_glGetString" => |c| { let k = c.u(0); let v = *s().strings.entry(k).or_insert_with(|| match k { 0x1F02 => cdup(b"2.1 WebGL"), 0x1F03 => cdup(b"GL_ARB_framebuffer_object GL_EXT_framebuffer_object GL_APPLE_vertex_array_object GL_ARB_vertex_buffer_object GL_EXT_packed_depth_stencil GL_ARB_texture_non_power_of_two"), k => cdup(std::ffi::CStr::from_ptr(glGetString(k) as *const _).to_bytes()) }); c.ret(v) };
    "_glGetUniformLocation" => |c| c.reti(glGetUniformLocation(c.u(0), c.p(1))); "_glLineWidth" => |c| glLineWidth(c.f(0)); "_glLinkProgram" => |c| glLinkProgram(c.u(0)); "_glPixelStorei" => |c| glPixelStorei(c.u(0), c.i(1)); "_glReadPixels" => |c| glReadPixels(c.i(0), c.i(1), c.i(2), c.i(3), c.u(4), c.u(5), c.p(6));
    "_glRenderbufferStorage" => |c| glRenderbufferStorage(c.u(0), c.u(1), c.i(2), c.i(3)); "_glScissor" => |c| glScissor(c.i(0), c.i(1), c.i(2), c.i(3)); "_glShaderSource" => |c| source(c); "_glStencilFunc" => |c| glStencilFunc(c.u(0), c.i(1), c.u(2)); "_glStencilMask" => |c| glStencilMask(c.u(0)); "_glStencilOp" => |c| glStencilOp(c.u(0), c.u(1), c.u(2));
    "_glTexImage2D" => |c| glTexImage2D(c.u(0), c.i(1), format(c.u(2)) as i32, c.i(3), c.i(4), c.i(5), c.u(6), c.u(7), c.stack(0) as usize as *const u8); "_glTexParameteri" => |c| glTexParameteri(c.u(0), c.u(1), c.i(2));
    "_glUniform1f" => |c| glUniform1f(c.i(0), c.f(0)); "_glUniform1i" => |c| glUniform1i(c.i(0), c.i(1)); "_glUniform2f" => |c| glUniform2f(c.i(0), c.f(0), c.f(1)); "_glUniform2fv" => |c| glUniform2fv(c.i(0), c.i(1), c.p(2)); "_glUniform2i" => |c| glUniform2i(c.i(0), c.i(1), c.i(2)); "_glUniform2iv" => |c| glUniform2iv(c.i(0), c.i(1), c.p(2));
    "_glUniform3f" => |c| glUniform3f(c.i(0), c.f(0), c.f(1), c.f(2)); "_glUniform3fv" => |c| glUniform3fv(c.i(0), c.i(1), c.p(2)); "_glUniform3i" => |c| glUniform3i(c.i(0), c.i(1), c.i(2), c.i(3)); "_glUniform3iv" => |c| glUniform3iv(c.i(0), c.i(1), c.p(2));
    "_glUniform4f" => |c| glUniform4f(c.i(0), c.f(0), c.f(1), c.f(2), c.f(3)); "_glUniform4fv" => |c| glUniform4fv(c.i(0), c.i(1), floats(c.p(2))); "_glUniform4i" => |c| glUniform4i(c.i(0), c.i(1), c.i(2), c.i(3), c.i(4)); "_glUniform4iv" => |c| glUniform4iv(c.i(0), c.i(1), c.p(2));
    "_glUniformMatrix3fv" => |c| glUniformMatrix3fv(c.i(0), c.i(1), c.x(2) as u8, c.p(3)); "_glUniformMatrix4fv" => |c| glUniformMatrix4fv(c.i(0), c.i(1), c.x(2) as u8, c.p(3)); "_glUseProgram" => |c| if s().told.program != c.u(0) { s().told.program = c.u(0); glUseProgram(c.u(0)) };
    "_glVertexAttribPointer" => |c| { let st = s(); let b = st.array; let k = c.n(0); st.a().0[k] = Attr { on: st.a().0[k].on, n: c.i(1), ty: c.u(2), norm: (c.x(3) & 1) as u8, stride: c.i(4), at: c.x(5), buf: b }; if b != 0 { vao(); array(b); glVertexAttribPointer(c.u(0), c.i(1), c.u(2), (c.x(3) & 1) as u8, c.i(4), c.u(5)) } };
    "_glViewport" => |c| { let v = [c.i(0), c.i(1), c.i(2), c.i(3)]; if s().told.view != v { s().told.view = v; glViewport(v[0], v[1], v[2], v[3]) } };
}
/// Switches WebGL has; the others (old fixed pictures, alpha test) mean nothing to shaders.
fn known(k: u32) -> bool { matches!(k, 0x0BE2 | 0x0B44 | 0x0B71 | 0x0BD0 | 0x8037 | 0x809E | 0x80A0 | 0x0C11 | 0x0B90) }
