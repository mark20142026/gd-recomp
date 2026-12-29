//! Whole program: functions, blocks, calls, jump tables and exception tables -> sharded C / C++.
//!
//! Registers are C locals. Arguments and results travel through the context `C`; what a callee really reads is worked out for the
//! whole program first, so a call only stores that. Saved registers (x19-x28) never travel: every function has its own.
use crate::insn::*;
use crate::macho::MachO;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

const BASE: u64 = 0x1_0000_0000;
const ARGS: u64 = 0x1ff | 0xff << 32;                       // x0-x8, v0-v7
const RETS: u64 = 0b11 | 0b1111 << 32;                      // x0 x1, v0-v3
const CLOBBER: u64 = 0x3ffff | 0xff << 32 | 0xffff << 48;   // x0-x17, v0-v7, v16-v31

fn uleb(d: &[u8], p: &mut usize) -> u64 { let (mut r, mut s) = (0, 0); loop { let b = d[*p]; *p += 1; r |= ((b & 127) as u64) << s; s += 7; if b < 128 { return r } } }
fn u32at(d: &[u8], o: usize) -> u32 { u32::from_le_bytes(d[o..o + 4].try_into().unwrap()) }

fn function_starts(d: &[u8], start: u64) -> Vec<u64> {
    let (mut o, n) = (32, u32at(d, 16)); let mut v = vec![];
    for _ in 0..n {
        if u32at(d, o) == 0x26 { let (mut p, e) = (u32at(d, o + 8) as usize, (u32at(d, o + 8) + u32at(d, o + 12)) as usize); let mut a = start; while p < e { let k = uleb(d, &mut p); if k == 0 { break } a += k; v.push(a) } }
        o += u32at(d, o + 4) as usize;
    }
    v
}
/// function address -> address of its exception table
fn lsdas(m: &MachO) -> HashMap<u64, u64> {
    let t0 = m.segments.iter().find(|s| s.name == "__TEXT").unwrap().vmaddr; let Some(s) = m.find_section("__TEXT", "__unwind_info") else { return HashMap::new() }; let b = s.offset as usize; let d = m.data;
    let (io, ic) = (u32at(d, b + 20) as usize, u32at(d, b + 24) as usize);
    let first = u32at(d, b + io + 8) as usize; let last = u32at(d, b + io + (ic - 1) * 12 + 8) as usize;
    (first..last).step_by(8).map(|o| (t0 + u32at(d, b + o) as u64, t0 + u32at(d, b + o + 4) as u64)).collect()
}
#[derive(Clone, Debug)]
struct Site { from: u64, to: u64, pad: u64, action: u64 }
fn sites(m: &MachO, f: u64, lsda: u64) -> Vec<Site> {
    let d = m.data; let mut p = m.va_to_off(lsda).unwrap();
    assert_eq!(d[p], 0xff, "landing pad base"); p += 1; let tt = d[p]; p += 1; if tt != 0xff { uleb(d, &mut p); }
    let enc = d[p]; p += 1; assert_eq!(enc, 1, "call site encoding"); let len = uleb(d, &mut p) as usize; let e = p + len; let mut v = vec![];
    while p < e { let (a, l, pad, act) = (uleb(d, &mut p), uleb(d, &mut p), uleb(d, &mut p), uleb(d, &mut p)); v.push(Site { from: f + a, to: f + a + l, pad: if pad == 0 { 0 } else { f + pad }, action: act }) }
    v
}

/// (registers read before being written, registers fully written) of a C statement
fn regs(s: &str) -> (u64, u64) {
    let b = s.as_bytes(); let (mut u, mut d, mut i) = (0u64, 0u64, 0);
    while i < b.len() {
        let start = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_' || b[i - 1] == b'.');
        if start && (b[i] == b'x' || b[i] == b'v') && i + 1 < b.len() && b[i + 1].is_ascii_digit() {
            let mut j = i + 1; while j < b.len() && b[j].is_ascii_digit() { j += 1 }
            if j == b.len() || !(b[j].is_ascii_alphabetic() || b[j] == b'_') {
                let n: u64 = s[i + 1..j].parse().unwrap(); let bit = 1u64 << (n + if b[i] == b'v' { 32 } else { 0 });
                if j < b.len() && b[j] == b'=' && b.get(j + 1) != Some(&b'=') {
                    // x1=x1+... reads first: look at the right side before marking it written
                    let e = s[j..].find(';').map(|k| j + k).unwrap_or(b.len()); let (ru, _) = regs(&s[j + 1..e]); u |= ru & !d; d |= bit; i = e; continue;
                } else if d & bit == 0 { u |= bit }
            }
            i = j; continue;
        }
        i += 1;
    }
    (u, d)
}

enum Call { Fn(usize), Import(usize), Objc(u64), Ind(String), SetJmp }
enum Kind { Op, Jump(u64), Cond(String, u64), Call(Call), Tail(Call), CondTail(String, usize), Switch(String, Vec<u64>), Ret, Trap }
struct Ins { va: u64, text: String, kind: Kind, uses: u64, defs: u64, fuse: bool, fset: bool }
struct Func { va: u64, end: u64, ins: Vec<Ins>, leaders: BTreeSet<u64>, sites: Vec<Site>, lsda: u64 }

/// What one module adds to the common tables.
#[derive(Default)]
pub struct Part { pub funcs: Vec<(u64, String)>, pub inits: Vec<u64>, pub binds: Vec<(u64, i64, String)>, pub rebases: Vec<u64>, pub blobs: Vec<(u64, Vec<u8>)>, pub top: u64, pub data: (u64, u64), pub code: (u64, u64), pub written: Vec<String>, pub main: u64 }

pub struct Lifter<'a> { m: &'a MachO<'a>, code: Vec<Insn>, text: u64, funcs: Vec<Func>, index: HashMap<u64, usize>, imports: Vec<String>, names: HashMap<u64, String>, taken: BTreeSet<u64>, pub notes: BTreeMap<String, Vec<String>> }

/// Instructions a function may have to count as tiny.
const TINY: usize = 16;
impl<'a> Lifter<'a> {
    pub fn new(m: &'a MachO<'a>, dis: &str, names: HashMap<u64, String>, imports: Vec<String>) -> Self {
        let code: Vec<Insn> = dis.lines().filter_map(parse_line).collect(); let text = code[0].va;
        assert!(code.iter().enumerate().all(|(i, x)| x.va == text + 4 * i as u64), "gap in the disassembly");
        Lifter { m, code, text, funcs: vec![], index: HashMap::new(), imports, names, taken: BTreeSet::new(), notes: BTreeMap::new() }
    }
    fn note(&mut self, k: &str, v: String) { self.notes.entry(k.into()).or_default().push(v) }
    fn at(&self, va: u64) -> &Insn { &self.code[((va - self.text) / 4) as usize] }
    fn import(&mut self, s: &str) -> usize { if let Some(i) = self.imports.iter().position(|x| x == s) { i } else { self.imports.push(s.into()); self.imports.len() - 1 } }

    /// constant put into a register by adrp / adr / add somewhere before
    fn constant(&self, reg: &str, before: u64, lo: u64, depth: u32) -> Option<u64> {
        if depth > 4 { return None } let k = rn(reg); let mut va = before;
        while va > lo && before - va < 2000 {
            va -= 4; let i = self.at(va); let op = i.op.as_str();
            if i.a.first().map(|d| d.starts_with(['x', 'w']) && rn(d) == k).unwrap_or(false) && !op.starts_with("st") && !matches!(op, "cmp" | "cmn" | "tst" | "cbz" | "cbnz" | "tbz" | "tbnz" | "ccmp" | "blr" | "br") {
                return match op { "adr" | "adrp" => Some(imm(&i.a[1]) as u64), "add" if i.a[2].starts_with('#') => Some(self.constant(&i.a[1], va, lo, depth + 1)? + ((imm(&i.a[2]) as u64) << i.a.get(3).map(|s| imm(s.split_once(' ').unwrap().1)).unwrap_or(0))), "mov" if i.a[1].starts_with('x') => self.constant(&i.a[1], va, lo, depth + 1), _ => None };
            }
        }
        None
    }
    /// "cmp w8, #n; b.hi" before a jump table: its number of entries
    fn table_size(&self, br: u64, f: u64) -> Option<u64> {
        let mut va = br; while va > f && br - va < 100 { va -= 4; let i = self.at(va); if i.op != "b.hi" && i.op != "b.hs" { continue }
            let extra = (i.op == "b.hi") as u64; let mut c = va; while c > f && va - c < 24 { c -= 4; let k = self.at(c); if k.op == "cmp" { // "lsr w9, w8, #1; cmp w9, #n" compares half the index
                let mut sh = 0; let mut q = c; while q > f && c - q < 16 { q -= 4; let d = self.at(q); if d.a.first() == Some(&k.a[0]) { if d.op == "lsr" && d.a[2].starts_with('#') { sh = imm(&d.a[2]) } break } }
                let last = |n: u64| ((extra + n) << sh); return Some(last(if k.a[1].starts_with('#') { imm(&k.a[1]) as u64 } else { let mut m = c; loop { m -= 4; if m < f || c - m > 60 { return None } let d = self.at(m); if d.a.first().map(|x| x.len() > 1 && rn_ok(x) && rn(x) == rn(&k.a[1])).unwrap_or(false) { if d.op == "mov" && d.a[1].starts_with('#') { break imm(&d.a[1]) as u64 } return None } } })) } } return None }
        None
    }
    fn jump_table(&self, br: u64, f: u64, end: u64) -> Option<Vec<u64>> {
        let r0 = &self.at(br).a[0]; let mut va = br; let mut add = None;
        while va > f && br - va < 64 { va -= 4; let i = self.at(va); if i.a.first() == Some(r0) { if i.op == "add" && i.a.len() == 4 && i.a[3] == "lsl #2" { add = Some(i.clone()) } break } }
        let add = add?; let base = self.constant(&add.a[1], add.va, f, 0)?; let ix = rn(&add.a[2]); let mut va = add.va;
        while va > f && add.va - va < 64 {
            va -= 4; let i = self.at(va);
            if (i.op == "ldrb" || i.op == "ldrh") && rn(&i.a[0]) == ix {
                let p = split_args(i.a[1].trim_matches(['[', ']'])); let tab = self.constant(&p[0], va, f, 0)?; let sz = if i.op == "ldrb" { 1 } else { 2 };
                let mut t = vec![]; let mut o = self.m.va_to_off(tab)?; let d = self.m.data;
                let size = self.table_size(br, f); for k in 0..size.unwrap_or(4096) { let e = if sz == 1 { d[o] as u64 } else { d[o] as u64 | (d[o + 1] as u64) << 8 }; o += sz; let x = base + e * 4; if x < f || x >= end { assert!(size.is_none(), "jump table at {br:#x}: entry {k} leads out of the function"); break } t.push(x) }
                t.sort(); t.dedup(); return Some(t);
            }
        }
        None
    }

    pub fn run(&mut self) {
        let ls = lsdas(self.m); let end = self.text + 4 * self.code.len() as u64;
        let mut starts: BTreeSet<u64> = function_starts(self.m.data, self.m.segments.iter().find(|s| s.name == "__TEXT").unwrap().vmaddr).into_iter().filter(|a| *a >= self.text && *a < end).collect();
        starts.extend(self.m.unwind_funcs.iter().filter(|a| **a >= self.text && **a < end));
        // functions that only exist as a pointer: in data, or put together by adrp + add
        let mut more: Vec<u64> = self.m.rebase_addrs.iter().filter_map(|a| self.m.read_u64_va(*a)).collect(); more.extend(&self.m.mod_init_funcs);
        for k in 1..self.code.len() { let (a, b) = (&self.code[k - 1], &self.code[k]); if a.op == "adrp" && b.op == "add" && b.a.len() == 3 && b.a[1] == a.a[0] && b.a[2].starts_with('#') { more.push(imm(&a.a[1]) as u64 + imm(&b.a[2]) as u64) } }
        more.sort(); more.dedup(); self.taken = more.iter().copied().collect(); if let Some(sec) = self.m.find_section("__TEXT", "__objc_methlist") { for a in (sec.addr..sec.addr + sec.size).step_by(4) { if let Some(v) = self.m.read_u32_va(a) { self.taken.insert((a as i64 + v as i32 as i64) as u64); } } } for t in more { if t >= self.text && t < end && t & 3 == 0 && starts.insert(t) { self.note("function known only by a pointer", format!("{t:#x}")) } }
        // calls into the middle of nowhere are starts as well
        for i in &self.code { if i.op == "bl" { let t = imm(&i.a[0]) as u64; if t < end { starts.insert(t); } } }
        // jumps from one function into another
        loop {
            let v: Vec<u64> = starts.iter().copied().collect(); let mut more = vec![];
            for i in &self.code { if i.op == "b" || i.op.starts_with("b.") || matches!(i.op.as_str(), "cbz" | "cbnz" | "tbz" | "tbnz") {
                let t = imm(i.a.last().unwrap()) as u64; if t >= end || t < self.text { continue }
                let k = v.partition_point(|s| *s <= i.va) - 1; let (s, e) = (v[k], v.get(k + 1).copied().unwrap_or(end)); if (t < s || t >= e) && !starts.contains(&t) { more.push((i.va, t)) } } }
            if more.is_empty() { break }
            for (a, t) in more { self.note("jump into the middle of another function", format!("{a:#x} -> {t:#x}")); starts.insert(t); }
        }
        let v: Vec<u64> = starts.into_iter().collect(); self.index = v.iter().enumerate().map(|(i, a)| (*a, i)).collect();
        for (k, f) in v.iter().enumerate() { let e = v.get(k + 1).copied().unwrap_or(end); let x = self.function(*f, e, &ls); self.funcs.push(x) }
    }
    fn target(&mut self, t: u64) -> Call {
        if let Some(i) = self.index.get(&t) { return Call::Fn(*i) }
        if let Some(s) = self.m.stubs.get(&t).cloned() { if s == "_setjmp" { return Call::SetJmp } return Call::Import(self.import(&s)) }
        if self.m.objc_stubs.contains_key(&t) { // adrp x1; ldr x1, [x1, #n]
            let o = self.m.va_to_off(t).unwrap(); let (a, b) = (u32at(self.m.data, o), u32at(self.m.data, o + 4)); let im = ((((a >> 5) & 0x7ffff) << 2 | (a >> 29) & 3) as i64) << 43 >> 31;
            self.import("_objc_msgSend"); return Call::Objc(((t & !0xfff) as i64 + im) as u64 + ((b >> 10) & 0xfff) as u64 * 8) }
        panic!("call to {t:#x}")
    }
    fn function(&mut self, f: u64, end: u64, ls: &HashMap<u64, u64>) -> Func {
        let lsda = ls.get(&f).copied().unwrap_or(0); let sites = if lsda != 0 { sites(self.m, f, lsda) } else { vec![] };
        let mut out = vec![]; let mut leaders = BTreeSet::from([f]); let mut fl = Fl::Mat; let mut va = f;
        for s in &sites { if s.pad != 0 { leaders.insert(s.pad); } }
        while va < end { // find leaders first
            let i = self.at(va); let o = i.op.as_str();
            if o == "b" || o.starts_with("b.") || matches!(o, "cbz" | "cbnz" | "tbz" | "tbnz") { let t = imm(i.a.last().unwrap()) as u64; if t >= f && t < end { leaders.insert(t); } leaders.insert(va + 4); }
            if matches!(o, "ret" | "br" | "brk") { leaders.insert(va + 4); }
            if o == "br" { if let Some(t) = self.jump_table(va, f, end) { leaders.extend(t) } }
            va += 4;
        }
        // which blocks need flags from before
        let need = self.flags_needed(f, end, &leaders); va = f;
        while va < end {
            if leaders.contains(&va) { fl = Fl::Mat }
            let i = self.at(va).clone(); let o = i.op.as_str(); let inside = |t: u64| t >= f && t < end;
            let mut pre = String::new(); let last = leaders.contains(&(va + 4)) || va + 4 == end;
            let fbefore = fl.clone();
            let kind = match o {
                "b" => { let t = imm(&i.a[0]) as u64; if inside(t) { Kind::Jump(t) } else { Kind::Tail(self.target(t)) } }
                "bl" => Kind::Call(self.target(imm(&i.a[0]) as u64)),
                "blr" => { pre = format!("u64 t_={};", r(&i.a[0])); Kind::Call(Call::Ind("t_".into())) }
                "br" => { pre = format!("u64 t_={};", r(&i.a[0])); match self.jump_table(va, f, end) { Some(t) => Kind::Switch("t_".into(), t), None => Kind::Tail(Call::Ind("t_".into())) } }
                "ret" => Kind::Ret, "brk" => Kind::Trap,
                _ if o.starts_with("b.") || matches!(o, "cbz" | "cbnz" | "tbz" | "tbnz") => {
                    let c = match o { "cbz" => format!("{}==0", r(&i.a[0])), "cbnz" => format!("{}!=0", r(&i.a[0])), "tbz" => format!("!({}>>{}&1)", r(&i.a[0]), imm(&i.a[1])), "tbnz" => format!("({}>>{}&1)", r(&i.a[0]), imm(&i.a[1])), _ => cond(&o[2..], &fl) };
                    let t = imm(i.a.last().unwrap()) as u64; if inside(t) { Kind::Cond(c, t) } else { match self.target(t) { Call::Fn(k) => Kind::CondTail(c, k), _ => panic!("conditional jump to a system function") } } }
                _ => match translate(&i, &mut fl) { Ok(s) => { pre = s; Kind::Op } Err(e) => { self.note("not converted", format!("{va:#x} {e}")); pre = format!("rt_trap(c,{va:#x}ull,\"not converted\");"); Kind::Op } },
            };
            let mut text = pre;
            if last && fl != Fl::Mat {
                let succ_need = match &kind { Kind::Jump(t) => need.contains(t), Kind::Cond(_, t) => need.contains(t) || need.contains(&(va + 4)), Kind::Op => need.contains(&(va + 4)), Kind::Switch(_, t) => t.iter().any(|x| need.contains(x)), _ => false };
                if succ_need { text += materialize(&fl) }
            }
            let s = match &kind { Kind::Cond(c, _) | Kind::CondTail(c, _) => format!("{text}{c}"), _ => text.clone() }; let (u, d) = regs(&s);
            out.push(Ins { va, text, kind, uses: u, defs: d, fuse: false, fset: fbefore != fl }); va += 4;
        }
        Func { va: f, end, ins: out, leaders, sites, lsda }
    }
    fn flags_needed(&self, f: u64, end: u64, leaders: &BTreeSet<u64>) -> BTreeSet<u64> {
        let uses = |i: &Insn| { let o = i.op.as_str(); o.starts_with("b.") || matches!(o, "csel" | "csinc" | "csinv" | "csneg" | "cset" | "csetm" | "cinc" | "cneg" | "fcsel" | "ccmp" | "ccmn" | "fccmp" | "adc") };
        let sets = |i: &Insn| matches!(i.op.as_str(), "cmp" | "cmn" | "tst" | "subs" | "adds" | "ands" | "negs" | "bics" | "fcmp" | "bl" | "blr" | "ccmp" | "ccmn" | "fccmp");
        let mut need = BTreeSet::new(); let mut through: Vec<(u64, Vec<u64>)> = vec![]; let l: Vec<u64> = leaders.iter().copied().filter(|a| *a < end).collect();
        for (k, s) in l.iter().enumerate() {
            let e = l.get(k + 1).copied().unwrap_or(end); let mut va = *s; let mut done = false;
            while va < e { let i = self.at(va); if uses(i) { need.insert(*s); done = true; break } if sets(i) { done = true; break } va += 4 }
            if !done { let i = self.at(e - 4); let mut t = vec![]; let o = i.op.as_str(); if o == "b" || matches!(o, "cbz" | "cbnz" | "tbz" | "tbnz") { t.push(imm(i.a.last().unwrap()) as u64) } if !matches!(o, "b" | "ret" | "br" | "brk") && e < end { t.push(e) } if o == "br" { if let Some(x) = self.jump_table(e - 4, f, end) { t.extend(x) } } through.push((*s, t)) }
        }
        loop { let mut more = false; for (s, t) in &through { if !need.contains(s) && t.iter().any(|x| need.contains(x)) { need.insert(*s); more = true } } if !more { return need } }
    }

    /// For every function: which argument registers it reads (through its calls as well). Then the text.
    pub fn emit(&mut self, dir: &str, shard: usize, tag: &str, exported: &[(u64, String)]) -> (Part, Vec<String>) {
        let game = tag.is_empty();
        let n = self.funcs.len(); let mut livein = vec![0u64; n];
        struct Flow { blocks: Vec<(usize, usize)>, succ: Vec<Vec<usize>>, valid: Vec<u64>, kept: Vec<u64> }
        let mut flows = vec![];
        for f in &self.funcs {
            let ix = |a: u64| ((a - f.va) / 4) as usize; let l: Vec<usize> = f.leaders.iter().filter(|a| **a < f.end).map(|a| ix(*a)).collect(); let cnt = f.ins.len();
            let blocks: Vec<(usize, usize)> = l.iter().enumerate().map(|(k, s)| (*s, l.get(k + 1).copied().unwrap_or(cnt))).collect();
            let bl: HashMap<usize, usize> = l.iter().enumerate().map(|(k, s)| (*s, k)).collect();
            let succ: Vec<Vec<usize>> = blocks.iter().enumerate().map(|(k, (s, e))| {
                let mut v = match &f.ins[e - 1].kind { Kind::Jump(t) => vec![bl[&ix(*t)]], Kind::Cond(_, t) => { let mut v = vec![bl[&ix(*t)]]; if k + 1 < blocks.len() { v.push(k + 1) } v } Kind::Switch(_, t) => t.iter().map(|x| bl[&ix(*x)]).collect(), Kind::Ret | Kind::Tail(_) | Kind::Trap => vec![], _ => if k + 1 < blocks.len() { vec![k + 1] } else { vec![] } };
                if !f.sites.is_empty() { for i in &f.ins[*s..*e] { if let Kind::Call(_) = i.kind { if let Some(t) = f.sites.iter().find(|t| i.va >= t.from && i.va < t.to && t.pad != 0) { v.push(bl[&ix(t.pad)]) } } } }
                v.sort(); v.dedup(); v }).collect();
            // which registers may hold something meaningful before each instruction
            let mut inb = vec![0u64; blocks.len()]; inb[0] = ARGS; let mut valid = vec![0u64; cnt]; let mut work: Vec<usize> = vec![0]; let mut seen = vec![false; blocks.len()]; seen[0] = true;
            while let Some(b) = work.pop() {
                let mut v = inb[b]; for k in blocks[b].0..blocks[b].1 { valid[k] = v; let i = &f.ins[k]; if let Kind::Call(_) = i.kind { v = v & !CLOBBER | RETS } else { v |= i.defs } }
                for &s in &succ[b] { if inb[s] | v != inb[s] || !seen[s] { inb[s] |= v; seen[s] = true; work.push(s) } }
            }
            let mut ink = vec![!0u64; blocks.len()]; let mut kept = vec![0u64; cnt]; let mut work: Vec<usize> = (0..blocks.len()).rev().collect();
            while let Some(b) = work.pop() { let mut v = ink[b]; for k in blocks[b].0..blocks[b].1 { kept[k] = v; let i = &f.ins[k]; if let Kind::Call(_) = i.kind { v = 0 } else { v &= !i.defs } } for &s in &succ[b] { if ink[s] & v != ink[s] { ink[s] &= v; work.push(s) } } }
            flows.push(Flow { blocks, succ, valid, kept });
        }
        if game { for h in crate::hooks::HOOKS { livein[*self.index.get(&(BASE + h.0 as u64)).unwrap_or_else(|| panic!("hook {}", h.1))] = ARGS } } // a hook may read everything
        let call_uses = |c: &Call, valid: u64, li: &[u64]| match c { Call::Fn(k) => li[*k] & valid, _ => ARGS & valid };
        let step = |i: &Ins, valid: u64, live: u64, li: &[u64], want: u64| -> u64 { match &i.kind {
            Kind::Ret => want & valid | i.uses, Kind::Tail(c) => call_uses(c, valid, li) | i.uses, Kind::CondTail(_, k) => live | li[*k] & valid | i.uses,
            Kind::Call(c) => (live & !CLOBBER | call_uses(c, valid, li)) | i.uses, Kind::Trap => 0, _ => live & !i.defs | i.uses } };
        let solve = |k: usize, li: &[u64], funcs: &[Func], flows: &[Flow], want: u64| -> Vec<u64> { // live at the end of each block
            let (f, fl) = (&funcs[k], &flows[k]); let nb = fl.blocks.len(); let (mut lin, mut lout) = (vec![0u64; nb], vec![0u64; nb]); let mut ch = true;
            while ch { ch = false; for b in (0..nb).rev() { let o = fl.succ[b].iter().fold(0, |a, s| a | lin[*s]); let mut l = o; for j in (fl.blocks[b].0..fl.blocks[b].1).rev() { l = step(&f.ins[j], fl.valid[j], l, li, want) } lout[b] = o; if l != lin[b] { lin[b] = l; ch = true } } }
            lout.push(lin[0]); lout };
        let mut callers: Vec<Vec<usize>> = vec![vec![]; n];
        for (k, f) in self.funcs.iter().enumerate() { for i in &f.ins { if let Kind::Call(Call::Fn(t)) | Kind::Tail(Call::Fn(t)) | Kind::CondTail(_, t) = &i.kind { callers[*t].push(k) } } }
        for c in &mut callers { c.sort(); c.dedup() }
        let open: BTreeSet<u64> = exported.iter().map(|e| e.0).chain(crate::hooks::HOOKS.iter().filter(|_| game).map(|h| h.0 as u64 + BASE)).chain(self.taken.iter().copied()).collect();
        let mut want: Vec<u64> = (0..n).map(|k| if callers[k].is_empty() || open.contains(&self.funcs[k].va) { RETS } else { 0 }).collect();
        let mut work: BTreeSet<usize> = (0..n).collect();
        while let Some(k) = work.pop_last() {
            let lout = solve(k, &livein, &self.funcs, &flows, want[k]); let l = *lout.last().unwrap() & ARGS; if l | livein[k] != livein[k] { livein[k] |= l; work.extend(&callers[k]) }
            let (f, fl) = (&self.funcs[k], &flows[k]);
            for (bi, (s, e)) in fl.blocks.iter().enumerate() { let mut l = lout[bi]; for j in (*s..*e).rev() {
                let need = match &f.ins[j].kind { Kind::Call(Call::Fn(t)) => Some((*t, l & RETS)), Kind::Tail(Call::Fn(t)) | Kind::CondTail(_, t) => Some((*t, want[k])), _ => None };
                if let Some((t, m)) = need { if want[t] | m != want[t] { want[t] |= m; work.insert(t); } } l = step(&f.ins[j], fl.valid[j], l, &livein, want[k]) } }
            if let Kind::Op | Kind::Cond(..) | Kind::CondTail(..) = f.ins.last().unwrap().kind { if let Some(t) = self.index.get(&f.end) { if want[*t] | want[k] != want[*t] { want[*t] |= want[k]; work.insert(*t); } } }
        }
        // functions that read registers no caller may pass
        let odd: Vec<String> = (0..n).filter_map(|k| { let l = *solve(k, &livein, &self.funcs, &flows, want[k]).last().unwrap() & !ARGS & !(0x3ffu64 << 19) & !(0x3u64 << 29) & !(0xffu64 << 40) & !(1 << 18); (l != 0).then(|| format!("{:#x} reads {l:#x}", self.funcs[k].va)) }).collect();
        for o in odd { self.note("reads a register that is not an argument", o) }

        // Tiny functions without calls are built into their callers: quicker, and Safari's compiler puts small functions together wrongly.
        let tiny: Vec<bool> = self.funcs.iter().map(|f| f.ins.len() <= TINY && f.sites.is_empty() && f.lsda == 0 && f.ins.iter().all(|i| matches!(i.kind, Kind::Op | Kind::Jump(_) | Kind::Cond(..) | Kind::Ret)) && matches!(f.ins.last().unwrap().kind, Kind::Ret | Kind::Jump(_)) && !(game && crate::hooks::HOOKS.iter().any(|h| h.0 as u64 == f.va - BASE))).collect(); let mut small = String::new();
        let mut files: [(String, usize, usize); 2] = [(String::new(), 0, 0), (String::new(), 0, 0)]; let mut written = BTreeSet::new();
        for k in 0..n {
            let f = &self.funcs[k]; let fl = &flows[k]; let lout = solve(k, &livein, &self.funcs, &flows, want[k]); let mut b = String::new(); let mut used = 0u64;
            let mut live = vec![0u64; f.ins.len()]; // after each instruction
            for (bi, (s, e)) in fl.blocks.iter().enumerate() { let mut l = lout[bi]; for j in (*s..*e).rev() { live[j] = l; l = step(&f.ins[j], fl.valid[j], l, &livein, want[k]) } }
            let targets: BTreeSet<u64> = f.ins.iter().flat_map(|i| match &i.kind { Kind::Jump(t) | Kind::Cond(_, t) => vec![*t], Kind::Switch(_, t) => t.clone(), _ => vec![] }).chain(f.sites.iter().map(|s| s.pad)).collect();
            let name = |r: u64| if r < 32 { format!("x{r}") } else { format!("v{}", r - 32) }; let slot = |r: u64| if r < 32 { format!("c->x[{r}]") } else { format!("c->v[{}]", r - 32) };
            let stores = |m: u64| -> String { (0..64).filter(|r| m >> r & 1 == 1).map(|r| if r < 32 { format!("{}={};", slot(r), name(r)) } else { format!("{}.l={}.l;", slot(r), name(r)) }).collect() }; // floating point arguments are at most 64 bits
            let loads = |m: u64| -> String { (0..64).filter(|r| m >> r & 1 == 1).map(|r| if r < 32 { format!("{}=RX({r});", name(r)) } else { format!("{}=RV({});", name(r), r - 32) }).collect() };
            let invoke = |c: &Call| match c { Call::Fn(t) if tiny[*t] => format!("i_{:x}(c);", self.funcs[*t].va - BASE), Call::Fn(t) => format!("f_{:x}(c);", self.funcs[*t].va - BASE), Call::Import(i) => format!("call_import(c,{i});/*{}*/", self.imports[*i].replace("*/", "")), Call::Objc(s) => format!("c->x[1]=ld_u64(IMG+{:#x}ull);call_import(c,{});", s - BASE, self.imports.iter().position(|x| x == "_objc_msgSend").unwrap()), Call::Ind(t) => format!("call_indirect(c,{t});"), Call::SetJmp => unreachable!() };
            for (j, i) in f.ins.iter().enumerate() {
                if targets.contains(&i.va) { writeln!(b, "L{:x}:;", i.va - BASE).unwrap() }
                let v = fl.valid[j]; let t = &drop_saves(&i.text, v); let (u, d) = regs(t); used |= u | d | i.uses & v | i.defs;
                match &i.kind {
                    Kind::Op => { if !t.is_empty() { writeln!(b, "{t}").unwrap() } }
                    Kind::Jump(x) => writeln!(b, "{t}goto L{:x};", x - BASE).unwrap(),
                    Kind::Cond(c, x) => writeln!(b, "{t}if({c}) goto L{:x};", x - BASE).unwrap(),
                    Kind::Switch(e, x) => { write!(b, "{{{t}switch({e}-IMG){{").unwrap(); for a in x { write!(b, "case {:#x}:goto L{:x};", a - BASE, a - BASE).unwrap() } writeln!(b, "default:rt_trap(c,{:#x}ull,\"jump table\");}}}}", i.va).unwrap() }
                    Kind::Ret => { let m = want[k] & v & !fl.kept[j]; used |= m; writeln!(b, "{}return;", stores(m)).unwrap() }
                    Kind::Trap => writeln!(b, "rt_trap(c,{:#x}ull,\"brk\");", i.va).unwrap(),
                    Kind::Call(Call::SetJmp) => { used |= 1; writeln!(b, "x0=(u64)(i64)setjmp(*(jmp_buf*)rt_jmpbuf(x0));").unwrap() }
                    Kind::Tail(Call::SetJmp) => panic!("setjmp as a tail call"),
                    Kind::Tail(c) => { let m = call_uses(c, v, &livein); used |= m; writeln!(b, "{{{t}{}c->sp=sp;{}return;}}", stores(m), invoke(c)).unwrap() }
                    Kind::CondTail(c, x) => { let m = livein[*x] & v; used |= m; writeln!(b, "{t}if({c}){{{}c->sp=sp;f_{:x}(c);return;}}", stores(m), self.funcs[*x].va - BASE).unwrap() }
                    Kind::Call(c) => {
                        let m = call_uses(c, v, &livein); let back = RETS & live[j]; used |= m | back;
                        let site = f.sites.iter().find(|s| i.va >= s.from && i.va < s.to);
                        match site { Some(s) if s.pad != 0 => { used |= 3; writeln!(b, "{{{t}{}c->sp=sp;try{{{}}}catch(GuestThrow&e_){{if(!rt_land(c,e_,IMG+{:#x}ull,{}))throw;x0=RX(0);x1=RX(1);goto L{:x};}}{}}}", stores(m), invoke(c), f.lsda - BASE, s.action, s.pad - BASE, loads(back)).unwrap() }
                            _ => writeln!(b, "{{{t}{}c->sp=sp;{}{}}}", stores(m), invoke(c), loads(back)).unwrap() } }
                }
            }
            match f.ins.last().unwrap().kind { Kind::Jump(_) | Kind::Tail(_) | Kind::Ret | Kind::Trap | Kind::Switch(..) => {}
                Kind::Call(_) => writeln!(b, "rt_trap(c,{:#x}ull,\"came back from a function that never returns\");", f.end).unwrap(),
                _ => match self.index.get(&f.end) { Some(t) => { let m = livein[*t]; used |= m; writeln!(b, "{}c->sp=sp;f_{:x}(c);", stores(m), f.end - BASE).unwrap() } None => {} } }
            let hk = if !game { None } else { crate::hooks::HOOKS.iter().position(|h| h.0 as u64 == f.va - BASE) }; let li = livein[k]; let mut h = format!("// {:#x} {}\nvoid {}_{:x}(C*c){{u64 sp=W64(c->sp);u32 N=0,Z=0,CF=0,O=0;u64 FA=0,FB=0;double DA=0,DB=0;float SA=0,SB=0;", f.va, self.names.get(&f.va).map(|s| s.replace('\\', "")).unwrap_or_default(), if hk.is_some() { "o" } else { "f" }, f.va - BASE); used |= li;
            for r in 0..64u64 { if used >> r & 1 == 1 { let g = li >> r & 1 == 1; if r < 32 { write!(h, "u64 x{r}={};", if g { format!("RX({r})") } else { "0".into() }).unwrap() } else { write!(h, "V v{}={};", r - 32, if g { format!("RV({})", r - 32) } else { "{}".into() }).unwrap() } } }
            if tiny[k] { let b0 = f.va - BASE; small += &format!("FI void i_{b0:x}(C*c){{"); small += h.split_once("(C*c){").unwrap().1; small.push('\n'); small += &b; small += "}\n"; h = h[..h.find("(C*c){").unwrap()].to_string() + "(C*c){"; b = format!("i_{b0:x}(c);\n"); }
            let q = (f.lsda != 0) as usize; files[q].0 += &h; files[q].0 += "\n"; files[q].0 += &b; files[q].0 += "}\n"; if let Some(k) = hk { writeln!(files[q].0, "void f_{0:x}(C*c){{rt_hook(c,{k},o_{0:x});}}", f.va - BASE).unwrap() } files[q].1 += f.ins.len();
            for (q, x) in files.iter_mut().enumerate() { if x.1 >= shard || (k + 1 == n && x.1 > 0) {
                let nm = if q == 0 { format!("{tag}c{:03}.c", x.2) } else { format!("{tag}e{:03}.cpp", x.2) }; let body = std::mem::take(&mut x.0);
                put(&format!("{dir}/{nm}"), &format!("#include \"all.h\"\n#include \"{tag}tiny.h\"\n#include <setjmp.h>\n{}{body}{}", if q == 1 { "extern \"C\" {void*rt_jmpbuf(u64);\n" } else { "void*rt_jmpbuf(u64);\n" }, if q == 1 { "}\n" } else { "" })); written.insert(nm); x.1 = 0; x.2 += 1 } }
        }
        put(&format!("{dir}/{tag}tiny.h"), &format!("#pragma once\n{small}")); println!("{} tiny functions built into their callers", tiny.iter().filter(|t| **t).count());
        let segs: Vec<_> = self.m.segments.iter().filter(|s| s.name != "__LINKEDIT" && s.name != "__PAGEZERO").collect();
        let part = Part { funcs: self.funcs.iter().map(|f| (f.va - BASE, self.names.get(&f.va).cloned().unwrap_or_default())).collect(), inits: self.m.mod_init_funcs.iter().map(|a| a - BASE).collect(), binds: self.m.binds.iter().map(|b| (b.addr - BASE, b.addend, b.sym.clone())).collect(),
            rebases: self.m.rebase_addrs.iter().map(|a| a - BASE).collect(), blobs: segs.iter().filter(|s| s.filesize > 0).map(|s| (s.vmaddr - BASE, self.m.data[s.fileoff as usize..(s.fileoff + s.filesize) as usize].to_vec())).collect(),
            top: segs.iter().map(|s| s.vmaddr + s.vmsize).max().unwrap() - BASE, data: (segs.iter().filter(|s| s.name != "__TEXT").map(|s| s.vmaddr).min().unwrap() - BASE, segs.iter().map(|s| s.vmaddr + s.vmsize).max().unwrap() - BASE), code: (self.text - BASE, self.text + 4 * self.code.len() as u64 - BASE), written: written.into_iter().collect(), main: self.m.main_entry - BASE };
        println!("{n} functions, {} instructions, {} imports, {} files", self.code.len(), self.imports.len(), part.written.len());
        let tables = self.funcs.iter().flat_map(|f| &f.ins).filter(|i| matches!(i.kind, Kind::Switch(..))).count(); let sized = self.funcs.iter().flat_map(|f| f.ins.iter().map(move |i| (f.va, i))).filter(|(f, i)| matches!(i.kind, Kind::Switch(..)) && self.table_size(i.va, *f).is_some()).count(); println!("{sized} of the jump tables have a known size"); let ind = self.funcs.iter().flat_map(|f| &f.ins).filter(|i| matches!(i.kind, Kind::Tail(Call::Ind(_)))).count(); println!("{tables} jump tables, {ind} indirect tail calls, {} functions with exception tables", self.funcs.iter().filter(|f| f.lsda != 0).count());
        for (k, v) in &self.notes { println!("{}x {k}: {}", v.len(), v.iter().take(6).cloned().collect::<Vec<_>>().join(" | ")) }
        let _ = self.funcs.iter().flat_map(|f| &f.ins).map(|i| i.fuse || i.fset).count();
        (part, std::mem::take(&mut self.imports))
    }
}
/// The tables of all modules together: declarations, functions, system functions, links, exported names, and the memory image.
pub fn tables(dir: &str, parts: &[Part], imports: &[String], exports: &[(u64, String)]) {
    let mut head = String::from("#pragma once\n#include \"../../runtime/rt.h\"\n#ifdef __cplusplus\n#include \"../../runtime/eh.h\"\nextern \"C\" {\n#endif\n"); let mut funcs: Vec<&(u64, String)> = parts.iter().flat_map(|p| &p.funcs).collect(); funcs.sort();
    for f in &funcs { writeln!(head, "void f_{:x}(C*c);", f.0).unwrap() } head += "void rt_hook(C*c,u32 k,void(*o)(C*));\n#ifdef __cplusplus\n}\n#endif\n"; put(&format!("{dir}/all.h"), &head);
    for (a, n) in exports { let o = a - BASE; if parts.iter().any(|p| o >= p.code.0 && o < p.code.1) { assert!(funcs.binary_search_by_key(&o, |f| f.0).is_ok(), "{n} at {o:#x} is not a function") } }
    let mut t = String::from("#include \"all.h\"\n#include \"../../runtime/tables.h\"\n"); let clean = |s: &str| s.replace(['\\', '"'], "");
    writeln!(t, "const u32 FN_COUNT={};\nconst u32 FN_OFF[]={{", funcs.len()).unwrap(); for f in &funcs { write!(t, "{:#x},", f.0).unwrap() } t += "};\nvoid (*const FN[])(C*)={\n"; for f in &funcs { write!(t, "f_{:x},", f.0).unwrap() } t += "};\nconst char*const FN_NAME[]={\n"; for f in &funcs { writeln!(t, "\"{}\",", clean(&f.1)).unwrap() }
    t += "};\nconst char*const IMPORTS[]={\n"; for s in imports { writeln!(t, "\"{s}\",").unwrap() } writeln!(t, "0}};\n#ifdef __wasm__\nvoid(*rt_sys[{}])(C*);\n#endif\nconst u32 MAIN={:#x}u;\nconst u32 INITS[]={{", imports.len(), parts.last().unwrap().main).unwrap(); for a in parts.iter().flat_map(|p| &p.inits) { write!(t, "{a:#x},").unwrap() }
    t += "0};\nconst Bind BINDS[]={\n"; for b in parts.iter().flat_map(|p| &p.binds) { writeln!(t, "{{{:#x}u,{},\"{}\"}},", b.0, b.1, b.2).unwrap() } t += "{0,0,0}};\nconst Bind EXPORTS[]={\n"; for e in exports { writeln!(t, "{{{:#x}u,0,\"{}\"}},", e.0 - BASE, e.1).unwrap() } t += "{0,0,0}};\nconst u32 MODULES[][4]={\n"; for p in parts { writeln!(t, "{{{:#x},{:#x},{:#x},{:#x}}},", p.code.0, p.code.1, p.data.0, p.data.1).unwrap() } t += "{0,0,0,0}};\n"; put(&format!("{dir}/tables.c"), &t);
    let mut keep: BTreeSet<&str> = parts.iter().flat_map(|p| &p.written).map(|s| s.as_str()).collect(); keep.insert("tables.c");
    for e in std::fs::read_dir(dir).unwrap().flatten() { let s = e.file_name().into_string().unwrap(); if (s.ends_with(".c") || s.ends_with(".cpp")) && !keep.contains(s.as_str()) { std::fs::remove_file(e.path()).unwrap() } }
    let mut im = vec![0u8; parts.iter().map(|p| p.top).max().unwrap() as usize]; for (o, b) in parts.iter().flat_map(|p| &p.blobs) { im[*o as usize..*o as usize + b.len()].copy_from_slice(b) } std::fs::write(format!("{dir}/image.bin"), im).unwrap();
    std::fs::write(format!("{dir}/rebase.bin"), parts.iter().flat_map(|p| &p.rebases).flat_map(|a| (*a as u32).to_le_bytes()).collect::<Vec<u8>>()).unwrap();
}
/// Only touches files whose content changed, so that only those are compiled again.
fn put(p: &str, s: &str) { if std::fs::read_to_string(p).map(|o| o != s).unwrap_or(true) { std::fs::write(p, s).unwrap() } }
/// an integer register's name
fn rn_ok(s: &str) -> bool { s.starts_with(['w', 'x']) && s[1..].chars().all(|c| c.is_ascii_digit()) }

/// Saving x19-x30 and d8-d15 at the start of a function: here every function has its own, so what is saved then is never read.
fn drop_saves(t: &str, valid: u64) -> String {
    if !t.contains("st_") { return t.to_string() }
    let mut out = String::new(); let mut rest = t;
    while let Some(p) = rest.find("st_u64(") {
        let e = p + rest[p..].find(");").unwrap() + 2; let last = rest[p..e - 2].rsplit(',').next().unwrap();
        let bit = last.strip_prefix('x').and_then(|n| n.parse::<u64>().ok()).filter(|n| (19..=30).contains(n)).or(last.strip_prefix('v').and_then(|n| n.strip_suffix(".l")).and_then(|n| n.parse::<u64>().ok()).filter(|n| (8..=15).contains(n)).map(|n| n + 32));
        out += &rest[..p]; if bit.map(|b| valid >> b & 1 == 1).unwrap_or(true) { out += &rest[p..e] } rest = &rest[e..];
    }
    out + rest
}
