//! A small Objective-C: the game's 8 classes run their own converted methods, the few Mac classes they build on are played here.
use crate::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;

pub enum Kind { Plain(HashMap<String, u64>), Str(Vec<u8>), Num(f64), Arr(Vec<u64>), Dict(Dict), Data(Vec<u8>), Event(Event), Pool(usize) }
#[derive(Default)]
pub struct Dict { keys: Vec<u64>, vals: Vec<u64>, at: HashMap<Vec<u8>, usize> }
#[derive(Clone, Default)]
pub struct Event { pub time: f64, pub x: f64, pub y: f64, pub dx: f64, pub dy: f64, pub key: u32, pub mods: u64, pub text: String }
struct Obj { rc: u32, kind: Kind }
struct Class { name: String, sup: u64, inst: HashMap<String, u64>, meta: HashMap<String, u64>, size: usize }
#[derive(Clone, Copy)]
enum Target { Game(u64), System(u64) }
#[derive(Default)]
struct World { objs: HashMap<u64, Obj>, classes: HashMap<u64, Class>, names: HashMap<String, u64>, seen: HashMap<(u64, u64, bool), Target> }
static W: Mutex<Option<World>> = Mutex::new(None);
fn w<T>(f: impl FnOnce(&mut World) -> T) -> T { f(W.lock().unwrap().get_or_insert_with(World::default)) }
thread_local! { static POOL: RefCell<Vec<u64>> = const { RefCell::new(vec![]) }; }

// ---- classes ----
/// The address that stands for a Mac class.
fn system_class(n: &str) -> u64 { w(|w| { if let Some(c) = w.names.get(n) { return *c } let p = alloc(64); unsafe { wr(p, p) } w.names.insert(n.into(), p); w.classes.insert(p, Class { name: n.into(), sup: 0, inst: HashMap::new(), meta: HashMap::new(), size: 16 }); p }) }
pub fn data(s: &str) -> Option<u64> {
    if let Some(n) = s.strip_prefix("_OBJC_CLASS_$_").or(s.strip_prefix("_OBJC_METACLASS_$_")) { return Some(system_class(n)) }
    static M: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None); let mut m = M.lock().unwrap(); if let Some(a) = m.get_or_insert_with(HashMap::new).get(s) { return Some(*a) }
    let a = match s {
        "___CFConstantStringClassReference" => system_class("NSString"), "__objc_empty_cache" | "__NSConcreteStackBlock" | "__NSConcreteGlobalBlock" | "__dispatch_main_q" | "_kCFAllocatorDefault" => alloc(64), "_NSApp" => { let p = alloc(8); unsafe { wr(p, single("NSApplication")) } p }
        _ if s.starts_with("_NS") && ["AttributeName", "LanguageCode", "TypeString", "PboardType"].iter().any(|e| s.ends_with(e)) => { let p = alloc(8); unsafe { wr(p, new_str(&s[1..])) } p }
        _ => return None };
    m.as_mut().unwrap().insert(s.into(), a); Some(a)
}
unsafe fn methods(ml: u64) -> HashMap<String, u64> {
    let mut m = HashMap::new(); if ml == 0 { return m } let (fl, n) = (rd::<u32>(ml), rd::<u32>(ml + 4));
    for k in 0..n as u64 { if fl & 0x8000_0000 != 0 { let e = ml + 8 + 12 * k; let f = |j: u64| (e + 4 * j).wrapping_add(rd::<i32>(e + 4 * j) as i64 as u64); m.insert(A::sel(rd::<u64>(f(0))), f(2)); } else { let e = ml + 8 + 24 * k; m.insert(A::sel(rd::<u64>(e)), rd::<u64>(e + 16)); } } m
}
impl A { fn sel(a: u64) -> String { String::from_utf8_lossy(cstr(a)).into_owned() } }
pub unsafe fn load() {
    let i = img();
    for k in 0..8 { let cl = rd::<u64>(i + 0xac7998 + 8 * k); let meta = rd::<u64>(cl); let ro = |c: u64| rd::<u64>(c + 32) & !7; let c = Class { name: A::sel(rd::<u64>(ro(cl) + 24)), sup: rd::<u64>(cl + 8), size: rd::<u32>(ro(cl) + 8) as usize, inst: methods(rd::<u64>(ro(cl) + 32)), meta: methods(rd::<u64>(ro(meta) + 32)) }; w(|w| { w.names.insert(c.name.clone(), cl); w.classes.insert(cl, c); }) }
    let cat = rd::<u64>(i + 0xac79d8); let on = rd::<u64>(cat + 8); let (a, b) = (methods(rd::<u64>(cat + 16)), methods(rd::<u64>(cat + 24))); w(|w| if let Some(c) = w.classes.get_mut(&on) { c.inst.extend(a); c.meta.extend(b) } else { log!("category of an unknown class") });
}
/// Our own version of one of the game's methods.
pub fn replace(cls: &str, sel: &str, f: Func) { w(|w| { let c = w.names[cls]; w.classes.get_mut(&c).unwrap().inst.insert(sel.into(), address(f)); }) }
// ---- objects ----
fn put(cls: u64, size: usize, kind: Kind) -> u64 { let p = alloc(size.max(16)); unsafe { wr(p, cls) } w(|w| w.objs.insert(p, Obj { rc: 1, kind })); p }
pub fn new(cls: &str, kind: Kind) -> u64 { let c = system_class(cls); auto(put(c, 16, kind)) }
pub fn single(cls: &str) -> u64 { let k = format!("shared {cls}"); if let Some(p) = w(|w| w.names.get(&k).copied()) { return p } let p = put(system_class(cls), 16, Kind::Plain(HashMap::new())); w(|w| w.names.insert(k, p)); p }
pub fn auto(o: u64) -> u64 { POOL.with_borrow_mut(|p| p.push(o)); o }
/// A string that stays.
fn new_str(s: &str) -> u64 { let mut v = s.as_bytes().to_vec(); v.push(0); put(system_class("NSString"), 16, Kind::Str(v)) }
pub fn mk(s: &str) -> u64 { auto(new_str(s)) }
fn retain(o: u64) -> u64 { w(|w| if let Some(x) = w.objs.get_mut(&o) { x.rc += 1 }); o }
pub fn release(o: u64) {
    let dead = w(|w| w.objs.get_mut(&o).map(|x| { x.rc = x.rc.saturating_sub(1); x.rc == 0 }).unwrap_or(false)); if !dead { return }
    let own = w(|w| w.classes.get(&unsafe { rd::<u64>(o) }).is_some_and(|c| !c.inst.is_empty())); if own { send(o, "dealloc", &[]); } else { gone(o) }
}
fn gone(o: u64) { let Some(x) = w(|w| w.objs.remove(&o)) else { return }; match x.kind { Kind::Arr(v) => v.into_iter().for_each(release), Kind::Dict(d) => d.keys.into_iter().chain(d.vals).for_each(release), Kind::Pool(n) => drain(n), _ => {} } free(o) }
pub fn drain(to: usize) { loop { let Some(o) = POOL.with_borrow_mut(|p| if p.len() > to { p.pop() } else { None }) else { return }; release(o) } }
/// The text of a string object (also constants in the game's own data), or something readable for others.
pub fn string(o: u64) -> String { String::from_utf8_lossy(&utf8(o)).into_owned() }
fn utf8(o: u64) -> Vec<u8> {
    if o == 0 { return b"(null)".to_vec() }
    if let Some(v) = w(|w| w.objs.get(&o).map(|x| match &x.kind { Kind::Str(v) => v[..v.len() - 1].to_vec(), Kind::Num(n) => n.to_string().into_bytes(), Kind::Data(d) => d.clone(), _ => b"(object)".to_vec() })) { return v }
    if o >= img() && o < img() + 0x2000000 { unsafe { let (fl, p, n) = (rd::<u32>(o + 8), rd::<u64>(o + 16), rd::<u64>(o + 24)); if fl & 0x10 != 0 { return String::from_utf16_lossy(&(0..n).map(|k| rd::<u16>(p + 2 * k)).collect::<Vec<_>>()).into_bytes() } return bytes(p, n as usize).to_vec() } } b"?".to_vec()
}
fn array(v: Vec<u64>) -> u64 { new("NSArray", Kind::Arr(v)) }
fn items(o: u64) -> Vec<u64> { w(|w| match w.objs.get(&o).map(|x| &x.kind) { Some(Kind::Arr(v)) => v.clone(), Some(Kind::Dict(d)) => d.keys.clone(), _ => vec![] }) }
pub fn data_of(o: u64) -> Vec<u8> { w(|w| match w.objs.get(&o).map(|x| &x.kind) { Some(Kind::Data(v)) => v.clone(), _ => vec![] }) }
fn event(o: u64) -> Event { w(|w| match w.objs.get(&o).map(|x| &x.kind) { Some(Kind::Event(e)) => e.clone(), _ => Event::default() }) }
fn number(o: u64) -> f64 { w(|w| match w.objs.get(&o).map(|x| &x.kind) { Some(Kind::Num(n)) => Some(*n), _ => None }).unwrap_or_else(|| { let s = string(o); s.trim().parse().unwrap_or(match s.as_str() { "YES" | "true" | "yes" => 1.0, _ => 0.0 }) }) }
fn set_key(o: u64, k: u64, v: u64) { let n = utf8(k); retain(k); retain(v); w(|w| if let Some(Kind::Dict(d)) = w.objs.get_mut(&o).map(|x| &mut x.kind) { if let Some(i) = d.at.get(&n) { d.vals[*i] = v } else { d.at.insert(n, d.keys.len()); d.keys.push(k); d.vals.push(v) } }) }
fn get_key(o: u64, k: u64) -> u64 { let n = utf8(k); w(|w| match w.objs.get(&o).map(|x| &x.kind) { Some(Kind::Dict(d)) => d.at.get(&n).map(|i| d.vals[*i]).unwrap_or(0), _ => 0 }) }
fn dict() -> u64 { new("NSDictionary", Kind::Dict(Dict::default())) }
fn become_(o: u64, k: Kind) { w(|w| if let Some(x) = w.objs.get_mut(&o) { x.kind = k }) }
/// Remembers what "setSomething:" was given, so that "something" can answer it.
fn note(o: u64, k: &str, v: u64) { w(|w| if let Some(Kind::Plain(m)) = w.objs.get_mut(&o).map(|x| &mut x.kind) { m.insert(k.into(), v); }) }
fn noted(o: u64, k: &str) -> Option<u64> { w(|w| match w.objs.get(&o).map(|x| &x.kind) { Some(Kind::Plain(m)) => m.get(k).copied(), _ => None }) }

// ---- plists ----
fn plist(t: &str) -> u64 {
    fn text(s: &str) -> String { if !s.contains('&') { return s.into() } s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&") }
    fn value(t: &str, p: &mut usize) -> Option<u64> { loop {
        *p += t[*p..].find('<')? + 1; let e = *p + t[*p..].find('>')?; let tag = &t[*p..e]; *p = e + 1;
        if tag.starts_with(['?', '!']) || tag.starts_with("plist") { continue } if tag.starts_with('/') { return None }
        let empty = tag.ends_with('/'); let name = tag.trim_end_matches('/').split_whitespace().next().unwrap_or("");
        return Some(match name { "true" => mk("1"), "false" => mk("0"),
            "dict" => { let d = dict(); if !empty { while let Some(k) = value(t, p) { let v = value(t, p)?; set_key(d, k, v) } } d }
            "array" => { let mut v = vec![]; if !empty { while let Some(x) = value(t, p) { v.push(retain(x)) } } array(v) }
            _ => { if empty { mk("") } else { let e = *p + t[*p..].find('<')?; let s = text(&t[*p..e]); *p = e + t[e..].find('>')? + 1; mk(&s) } } })
    } }
    let mut p = 0; value(t, &mut p).unwrap_or(0)
}
// ---- messages ----
fn lookup(key: u64, sel: u64, class_side: bool, from: Option<u64>) -> Target {
    w(|w| {
        if from.is_none() { if let Some(t) = w.seen.get(&(key, sel, class_side)) { return *t } }
        let n = A::sel(sel); let mut k = from.unwrap_or(key); let t = loop { let Some(c) = w.classes.get(&k) else { break Target::System(k) }; if let Some(f) = (if class_side { &c.meta } else { &c.inst }).get(&n) { break Target::Game(*f) } if c.sup == 0 { break Target::System(k) } k = c.sup };
        if from.is_none() { w.seen.insert((key, sel, class_side), t); } t
    })
}
fn is_class(o: u64) -> bool { w(|w| w.classes.contains_key(&o)) }
fn class_of(o: u64) -> u64 { if o == 0 { 0 } else { unsafe { rd::<u64>(o) } } }
unsafe fn dispatch(c: A, from: Option<u64>) {
    let (o, s) = (c.x(0), c.x(1)); if o == 0 { c.ret(0); for i in 0..4 { c.setd(i, 0.0) } return }
    let side = is_class(o); match lookup(if side { o } else { class_of(o) }, s, side, from) { Target::Game(f) => call_indirect(c.0, f), Target::System(k) => system(c, k, side) }
}
unsafe extern "C-unwind" fn msg_send(c: *mut C) { dispatch(A(c), None) }
unsafe extern "C-unwind" fn msg_super(c: *mut C) { let c = A(c); let p = c.x(0); let (o, k) = (rd::<u64>(p), rd::<u64>(p + 8)); c.setx(0, o); let sup = w(|w| w.classes.get(&k).map(|c| c.sup)).unwrap_or(0); dispatch(c, Some(sup)) }
/// Sends a message from here; keeps the registers of a running call.
pub fn send(o: u64, sel: &str, a: &[u64]) -> u64 { sendf(o, sel, a, &[]) }
pub fn sendf(o: u64, sel: &str, a: &[u64], f: &[f64]) -> u64 {
    if o == 0 { return 0 } let s = selector(sel); let c = threads::me(); let old = unsafe { *c.0 };
    c.setx(1, s); for (i, v) in a.iter().enumerate() { c.setx(2 + i, *v) } for (i, v) in f.iter().enumerate() { c.setd(i, *v) } let side = is_class(o);
    let r = match lookup(if side { o } else { class_of(o) }, s, side, None) { Target::Game(f) => { let x = unsafe { (*c.0).x }; enter(sel, f, &[o, x[1], x[2], x[3], x[4], x[5]]) } Target::System(k) => { c.setx(0, o); unsafe { system(c, k, side) } c.x(0) } }; unsafe { *c.0 = old } r
}
pub fn class_named(n: &str) -> u64 { w(|w| w.names.get(n).copied()).unwrap_or(0) }
fn selector(s: &str) -> u64 { static M: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None); *M.lock().unwrap().get_or_insert_with(HashMap::new).entry(s.into()).or_insert_with(|| cdup(s.as_bytes())) }
fn responds(o: u64, s: u64) -> bool { matches!(lookup(if is_class(o) { o } else { class_of(o) }, s, is_class(o), None), Target::Game(_)) }
fn kind_of(o: u64, k: u64) -> bool { let mut x = if is_class(o) { o } else { class_of(o) }; let base = |n: &str| match n { "NSDictionary" | "NSMutableDictionary" => 1, "NSArray" | "NSMutableArray" => 2, "NSString" | "NSMutableString" => 3, _ => 0 }; loop { if x == k { return true } let Some((s, n)) = w(|w| w.classes.get(&x).map(|c| (c.sup, c.name.clone()))) else { return false }; let kn = w(|w| w.classes.get(&k).map(|c| c.name.clone())).unwrap_or_default(); if kn == "NSObject" || (base(&n) != 0 && base(&n) == base(&kn)) { return true } if s == 0 { return false } x = s } }
fn rect(c: A, x: f64, y: f64, w: f64, h: f64) { c.setd(0, x); c.setd(1, y); c.setd(2, w); c.setd(3, h) }

unsafe fn system(c: A, cls: u64, side: bool) {
    let (o, sel) = (c.x(0), A::sel(c.x(1))); let name = w(|w| w.classes.get(&cls).map(|k| k.name.clone())).unwrap_or_default(); let a = c.x(2); let s = |i| string(c.x(i)); let (sw, sh) = game::screen();
    let r: u64 = match sel.as_str() {
        // objects
        "alloc" | "allocWithZone:" | "new" if side => { let size = w(|w| w.classes.get(&o).map(|k| k.size)).unwrap_or(16); let n = name.as_str(); let k = match n { "NSAutoreleasePool" => Kind::Pool(POOL.with_borrow(|p| p.len())), "NSMutableDictionary" | "NSDictionary" => Kind::Dict(Dict::default()), "NSMutableArray" | "NSArray" => Kind::Arr(vec![]), "NSString" | "NSMutableString" => Kind::Str(vec![0]), _ => Kind::Plain(HashMap::new()) }; put(o, size, k) }
        "init" | "self" => o, "retain" => retain(o), "autorelease" => auto(o), "release" | "drain" => { release(o); 0 } "dealloc" => { gone(o); 0 } "copy" | "mutableCopy" => { let k = w(|w| w.objs.get(&o).map(|x| match &x.kind { Kind::Str(v) => Some(Kind::Str(v.clone())), Kind::Data(v) => Some(Kind::Data(v.clone())), _ => None })).flatten(); match k { Some(k) => put(class_of(o), 16, k), None => retain(o) } }
        "class" => if side { o } else { class_of(o) }, "superclass" => w(|w| w.classes.get(&class_of(o)).map(|c| c.sup)).unwrap_or(0), "isKindOfClass:" | "isMemberOfClass:" => kind_of(o, a) as u64, "respondsToSelector:" => responds(o, a) as u64, "conformsToProtocol:" => 0, "hash" => o,
        "isEqual:" | "isEqualToString:" => (o == a || utf8(o) == utf8(a) && w(|w| w.objs.get(&o).is_none_or(|x| matches!(x.kind, Kind::Str(_) | Kind::Num(_))))) as u64,
        "performSelector:" => send(o, &A::sel(a), &[]), "performSelector:withObject:" => send(o, &A::sel(a), &[c.x(3)]), "performSelector:withObject:withObject:" => send(o, &A::sel(a), &[c.x(3), c.x(4)]),
        "performSelectorOnMainThread:withObject:waitUntilDone:" => { let (n, x, wait) = (A::sel(a), c.x(3), c.x(4) & 1 != 0); if threads::this() == 1 && wait { send(o, &n, &[x]); } else { retain(o); retain(x); game::later(move || { send(o, &n, &[x]); release(o); release(x) }) } 0 }
        // text
        "stringWithUTF8String:" => mk(&A::sel(a)), "stringWithCString:encoding:" => mk(&A::sel(a)), "stringWithString:" => { let v = if name == "NSMutableString" { utf8(a) } else { utf8(a) }; mk(&String::from_utf8_lossy(&v)) } "string" if side => mk(""), "stringWithFormat:" => { let v = clib::format(&utf8(a), clib::args(c.rest())); mk(&String::from_utf8_lossy(&v)) }
        "UTF8String" | "cStringUsingEncoding:" | "fileSystemRepresentation" => { if let Some(p) = w(|w| w.objs.get(&o).and_then(|x| if let Kind::Str(v) = &x.kind { Some(v.as_ptr() as usize as u64) } else { None })) { p } else if o >= img() && o < img() + 0x2000000 && rd::<u32>(o + 8) & 0x10 == 0 { rd::<u64>(o + 16) } else { let t = mk(&string(o)); return c.ret(send(t, "UTF8String", &[])) } }
        "length" => { let d = w(|w| w.objs.get(&o).and_then(|x| if let Kind::Data(v) = &x.kind { Some(v.len()) } else { None })); d.unwrap_or_else(|| string(o).encode_utf16().count()) as u64 } "characterAtIndex:" => string(o).encode_utf16().nth(a as usize).unwrap_or(0) as u64,
        "intValue" | "integerValue" => { let v = number(o); return c.reti(v as i32) } "boolValue" => (number(o) != 0.0) as u64, "floatValue" => { let v = number(o); c.retf(v as f32); return } "doubleValue" => { let v = number(o); c.retd(v); return }
        "numberWithInt:" => new("NSNumber", Kind::Num(c.i(2) as f64)), "numberWithBool:" => new("NSNumber", Kind::Num((a & 1) as f64)), "numberWithFloat:" => new("NSNumber", Kind::Num(c.f(0) as f64)), "numberWithDouble:" => new("NSNumber", Kind::Num(c.d(0))),
        "stringByAppendingPathComponent:" => mk(&format!("{}/{}", s(0).trim_end_matches('/'), s(2))), "isAbsolutePath" => string(o).starts_with('/') as u64, "stringByTrimmingCharactersInSet:" => mk(string(o).trim()), "whitespaceAndNewlineCharacterSet" => single("NSCharacterSet"),
        "rangeOfString:" => { let h = string(o); match h.find(&s(2)) { Some(p) => { c.setx(1, s(2).encode_utf16().count() as u64); h[..p].encode_utf16().count() as u64 } None => { c.setx(1, 0); i64::MAX as u64 } } } "substringWithRange:" => { let v: Vec<u16> = string(o).encode_utf16().skip(a as usize).take(c.n(3)).collect(); mk(&String::from_utf16_lossy(&v)) }
        "appendString:" => { let mut v = utf8(o); v.extend(utf8(a)); v.push(0); become_(o, Kind::Str(v)); 0 } "insertString:atIndex:" => { let v = string(o); let n = c.n(3).min(v.len()); let mut v = format!("{}{}{}", &v[..n], s(2), &v[n..]).into_bytes(); v.push(0); become_(o, Kind::Str(v)); 0 }
        "dataUsingEncoding:" => new("NSData", Kind::Data(utf8(o))), "componentsFromLocaleIdentifier:" => { let d = dict(); let k = rd::<u64>(data("_NSLocaleLanguageCode").unwrap()); set_key(d, k, mk(s(2).split(['-', '_']).next().unwrap_or("en"))); d }
        // collections
        "array" | "arrayWithObject:" if side => { let v = if sel == "array" { vec![] } else { vec![retain(a)] }; array(v) } "dictionary" if side => dict(), "count" => items(o).len() as u64, "objectAtIndex:" => items(o).get(a as usize).copied().unwrap_or(0), "firstObject" => items(o).first().copied().unwrap_or(0),
        "addObject:" => { retain(a); w(|w| if let Some(Kind::Arr(v)) = w.objs.get_mut(&o).map(|x| &mut x.kind) { v.push(a) }); 0 } "allKeys" => { let v = items(o); v.iter().for_each(|x| { retain(*x); }); array(v) }
        "objectForKey:" | "stringForKey:" if name.contains("Dictionary") => get_key(o, a), "setObject:forKey:" if name.contains("Dictionary") => { set_key(o, c.x(3), a); 0 }
        "dictionaryWithObjectsAndKeys:" => { let d = dict(); let mut n = clib::args(c.rest()); let mut v = a; while v != 0 { let k = n(); set_key(d, k, v); v = n() } d }
        "countByEnumeratingWithState:objects:count:" => { let st = a; if rd::<u64>(st) != 0 { 0 } else { let (p, n) = w(|w| match w.objs.get(&o).map(|x| &x.kind) { Some(Kind::Arr(v)) => (v.as_ptr() as usize as u64, v.len()), Some(Kind::Dict(d)) => (d.keys.as_ptr() as usize as u64, d.keys.len()), _ => (0, 0) }); wr(st, 1u64); wr(st + 8, p); wr(st + 16, o); n as u64 } }
        // files
        "dictionaryWithContentsOfFile:" | "arrayWithContentsOfFile:" => files::read(&s(2)).map(|d| plist(&String::from_utf8_lossy(&d))).unwrap_or(0),
        "dataWithContentsOfFile:" => files::read(&s(2)).map(|d| new("NSData", Kind::Data(d.to_vec()))).unwrap_or(0), "dataWithBytes:length:" | "dataWithBytesNoCopy:length:" => { let d = bytes(a, c.n(3)).to_vec(); if sel.contains("NoCopy") { free(a) } new("NSData", Kind::Data(d)) }
        "bytes" | "mutableBytes" => w(|w| match w.objs.get(&o).map(|x| &x.kind) { Some(Kind::Data(v)) => v.as_ptr() as usize as u64, _ => 0 }), "writeToFile:atomically:" => { let d = if name == "NSData" { data_of(o) } else { utf8(o) }; files::write(&s(2), d); 1 }
        "fileExistsAtPath:" => files::exists(&s(2)) as u64, "createDirectoryAtPath:withIntermediateDirectories:attributes:error:" => 1, "resourcePath" | "bundlePath" => mk(files::RES), "pathForResource:ofType:inDirectory:" => { let (n, t, d) = (s(2), if c.x(3) == 0 { "".into() } else { s(3) }, if c.x(4) == 0 { "".into() } else { s(4) }); let p = format!("{}{}{n}{}{t}", files::RES, if d.is_empty() { "/".into() } else { format!("/{d}/") }, if t.is_empty() { "" } else { "." }); if files::exists(&p) { mk(&p) } else { 0 } }
        // settings of the system
        "objectForKey:" | "stringForKey:" if name == "NSUserDefaults" => { let k = s(2); if k == "AppleLanguages" { array(vec![new_str("en")]) } else { mac::setting(&k).map(|v| mk(&v)).unwrap_or(0) } } "setObject:forKey:" if name == "NSUserDefaults" => { mac::set_setting(&s(3), &s(2)); 0 } "synchronize" => 1,
        "mainBundle" | "defaultManager" | "standardUserDefaults" | "processInfo" | "sharedApplication" | "mainScreen" | "generalPasteboard" | "sharedWorkspace" | "sharedFontManager" | "currentContext" if side => single(&name), "systemUptime" => { c.retd(game::awake()); return } "isMainThread" => (threads::this() == 1) as u64,
        "stringForType:" => { let (st, v) = service::ask("paste", "", &[]); if st == 0 { mk(&String::from_utf8_lossy(&v)) } else { 0 } } "setString:forType:" => { service::ask("copy", "", &utf8(a)); 1 } "declareTypes:owner:" => 1,
        "URLWithString:" | "fileURLWithPath:" => { let u = new("NSURL", Kind::Plain(HashMap::new())); note(u, "path", retain(a)); u } "openURL:" => { service::ask("open", &string(noted(a, "path").unwrap_or(0)), &[]); 1 }
        // window and view: one of each, as big as the page
        "frame" | "bounds" | "visibleFrame" => return rect(c, 0.0, 0.0, sw, sh), "contentRectForFrameRect:styleMask:" | "contentRectForFrameRect:" | "frameRectForContentRect:" | "convertPoint:fromView:" | "convertRectToBacking:" => return, "backingScaleFactor" => { c.retd(1.0); return } "styleMask" => 15, "isZoomed" => 0, "isFullScreen" => 0,
        "locationInWindow" => { let e = event(o); c.setd(0, e.x); c.setd(1, e.y); return } "timestamp" => { c.retd(event(o).time); return } "deltaX" | "scrollingDeltaX" => { c.retd(event(o).dx); return } "deltaY" | "scrollingDeltaY" => { c.retd(event(o).dy); return } "keyCode" => event(o).key as u64, "modifierFlags" => event(o).mods, "characters" | "charactersIgnoringModifiers" => mk(&event(o).text), "eventNumber" => 0,
        "initWithFrame:pixelFormat:" | "initWithFrame:" => { if noted(o, "openGLContext").is_none() { let x = single("NSOpenGLContext"); note(o, "openGLContext", x); note(o, "pixelFormat", a); } o }
        "CGLContextObj" | "CGLPixelFormatObj" => 1, "makeCurrentContext" | "flushBuffer" | "update" => 0, "makeKeyAndOrderFront:" => { game::window(o); 0 } "becomeFirstResponder" | "makeFirstResponder:" | "resignFirstResponder" => 1, "terminate:" => { game::quit(0); 0 }
        "setContentView:" => { note(o, "contentView", a); game::view(a); 0 }
        n if text::message(c, &name, n) => return,
        n if n.starts_with("init") => o,
        n if n.starts_with("set") && n.ends_with(':') && n.matches(':').count() == 1 => { let k = format!("{}{}", n[3..4].to_lowercase(), &n[4..n.len() - 1]); note(o, &k, a); 0 }
        n => { if let Some(v) = noted(o, n) { v } else { unknown(&name, n); for i in 0..4 { c.setd(i, 0.0) } 0 } }
    };
    c.ret(r)
}
fn unknown(cls: &str, sel: &str) { static S: Mutex<Vec<String>> = Mutex::new(vec![]); let k = format!("[{cls} {sel}]"); let mut s = S.lock().unwrap(); if !s.contains(&k) { log!("not played: {k}"); s.push(k) } }

system! { find;
    "_objc_alloc" => |c| { let o = c.x(0); let r = send(o, "alloc", &[]); c.ret(r) }; "_objc_alloc_init" => |c| { let o = send(c.x(0), "alloc", &[]); let r = send(o, "init", &[]); c.ret(r) };
    "_objc_autorelease" => |c| c.ret(if c.x(0) == 0 { 0 } else { auto(c.x(0)) }); "_objc_release" | "_CFRelease" => |c| { let o = c.x(0); let keep = *c.0; release(o); *c.0 = keep }; "_objc_retain" | "_CFRetain" => |c| c.ret(retain(c.x(0)));
    "_objc_opt_class" => |c| { let o = c.x(0); c.ret(if is_class(o) { o } else { class_of(o) }) }; "_objc_opt_isKindOfClass" => |c| c.ret((c.x(0) != 0 && kind_of(c.x(0), c.x(1))) as u64); "_objc_opt_respondsToSelector" => |c| c.ret((c.x(0) != 0 && responds(c.x(0), c.x(1))) as u64);
    "_objc_setProperty_nonatomic" => |c| { let (p, v) = (c.x(0) + c.x(3), c.x(2)); let old = rd::<u64>(p); retain(v); wr(p, v); release(old) }; "_objc_enumerationMutation" => |c| stop("a list changed while it was read"); "_objc_sync_enter" | "_objc_sync_exit" => |c| c.ret(0);
    "_NSLog" => |c| log!("{}", String::from_utf8_lossy(&clib::format(&utf8(c.x(0)), clib::args(c.rest()))));
    "_NSSearchPathForDirectoriesInDomains" => |c| { let p = new_str(match c.i(0) { 13 => "/save/Caches", _ => "/save" }); c.ret(array(vec![p])) };
    "_CFUUIDCreate" => |c| c.ret(put(system_class("NSUUID"), 16, Kind::Plain(HashMap::new()))); "_CFUUIDCreateString" => |c| c.ret(new_str(&mac::uuid())); "_CFHash" => |c| c.ret(c.x(0));
    "_CFStringGetCString" => |c| { let v = utf8(c.x(0)); let n = v.len().min(c.n(2) - 1); std::ptr::copy_nonoverlapping(v.as_ptr(), c.p(1), n); wr(c.x(1) + n as u64, 0u8); c.ret(1) }; "_CFStringCreateWithCString" => |c| c.ret(new_str(&A::sel(c.x(1))));
}
pub fn sends(s: &str) -> Option<Func> { match s { "_objc_msgSend" => Some(msg_send), "_objc_msgSendSuper2" => Some(msg_super), _ => None } }
/// An event of the window system, as the view gets it.
pub fn input(e: Event) -> u64 { new("NSEvent", Kind::Event(e)) }
