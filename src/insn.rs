//! One disassembled ARM64 instruction (llvm-objdump text) -> one C statement in the language of runtime/rt.h.
//! Branches and calls are handled in lift.rs; everything else is here.

#[derive(Debug, Clone)]
pub struct Insn { pub va: u64, pub raw: u32, pub op: String, pub a: Vec<String> }

/// Splits "x0, [x1, #8]!, #4" at commas outside of brackets.
pub fn split_args(s: &str) -> Vec<String> {
    let (mut out, mut depth, mut cur) = (vec![], 0, String::new());
    for ch in s.chars() {
        match ch {
            '[' | '{' => { depth += 1; cur.push(ch) }
            ']' | '}' => { depth -= 1; cur.push(ch) }
            ',' if depth == 0 => { out.push(cur.trim().to_string()); cur.clear() }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() { out.push(cur.trim().to_string()) }
    out
}

pub fn parse_line(l: &str) -> Option<Insn> {
    let (va, rest) = l.split_once(": ")?;
    let va = u64::from_str_radix(va.trim(), 16).ok()?;
    let mut it = rest.trim_start().splitn(2, char::is_whitespace);
    let raw = u32::from_str_radix(it.next()?, 16).ok()?;
    let rest = it.next()?.trim();
    let (op, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let args = args.split(" <").next().unwrap().split(';').next().unwrap().split("//").next().unwrap().trim();
    Some(Insn { va, raw, op: op.to_string(), a: split_args(args) })
}

/// What the flags hold right now, so that a condition can be written directly.
#[derive(Clone, Debug, PartialEq)]
pub enum Fl { Mat, Sub(u32), And(u32), Fcmp(bool) }

pub fn cond(c: &str, f: &Fl) -> String {
    match f {
        Fl::Mat => match c {
            "eq" => "Z", "ne" => "!Z", "hs" | "cs" => "CF", "lo" | "cc" => "!CF", "mi" => "N", "pl" => "!N", "vs" => "O", "vc" => "!O",
            "hi" => "(CF&&!Z)", "ls" => "(!CF||Z)", "ge" => "(N==O)", "lt" => "(N!=O)", "gt" => "(!Z&&N==O)", "le" => "(Z||N!=O)", "al" => "1",
            _ => panic!("condition {c}") }.into(),
        Fl::Sub(w) => {
            let (u, s) = if *w == 32 { ("(u32)", "(i32)") } else { ("(u64)", "(i64)") };
            let r = |t: &str, o: &str| format!("({t}FA {o} {t}FB)");
            match c {
                "eq" => r(u, "=="), "ne" => r(u, "!="), "hs" | "cs" => r(u, ">="), "lo" | "cc" => r(u, "<"), "hi" => r(u, ">"), "ls" => r(u, "<="),
                "ge" => r(s, ">="), "lt" => r(s, "<"), "gt" => r(s, ">"), "le" => r(s, "<="),
                "mi" => format!("({s}({u}FA-{u}FB) < 0)"), "pl" => format!("({s}({u}FA-{u}FB) >= 0)"),
                "vs" => format!("__builtin_sub_overflow({s}FA,{s}FB,&({}){{0}})", if *w == 32 { "i32" } else { "i64" }),
                "vc" => format!("!__builtin_sub_overflow({s}FA,{s}FB,&({}){{0}})", if *w == 32 { "i32" } else { "i64" }),
                _ => panic!("condition {c}"),
            }
        }
        Fl::And(w) => {
            let s = if *w == 32 { "(i32)" } else { "(i64)" };
            match c {
                "eq" => format!("({s}FA == 0)"), "ne" => format!("({s}FA != 0)"), "mi" | "lt" => format!("({s}FA < 0)"), "pl" | "ge" => format!("({s}FA >= 0)"),
                "gt" => format!("({s}FA > 0)"), "le" => format!("({s}FA <= 0)"), "hs" | "cs" | "hi" | "vs" => "0".into(), _ => "1".into(),
            }
        }
        Fl::Fcmp(d) => {
            let (a, b) = if *d { ("DA", "DB") } else { ("SA", "SB") };
            match c {
                "eq" => format!("({a} == {b})"), "ne" => format!("!({a} == {b})"), "mi" | "lo" | "cc" => format!("({a} < {b})"),
                "pl" | "hs" | "cs" => format!("!({a} < {b})"), "ls" => format!("({a} <= {b})"), "hi" => format!("!({a} <= {b})"),
                "ge" => format!("({a} >= {b})"), "lt" => format!("!({a} >= {b})"), "gt" => format!("({a} > {b})"), "le" => format!("!({a} > {b})"),
                "vs" => format!("__builtin_isunordered({a},{b})"), "vc" => format!("!__builtin_isunordered({a},{b})"),
                _ => panic!("condition {c}"),
            }
        }
    }
}
/// Writes the four flags out of what they were computed from.
pub fn materialize(f: &Fl) -> &'static str {
    match f {
        Fl::Mat => "", Fl::Sub(32) => "FSUB32(FA,FB);", Fl::Sub(_) => "FSUB64(FA,FB);",
        Fl::And(32) => "FAND32(FA);", Fl::And(_) => "FAND64(FA);", Fl::Fcmp(true) => "FFCMP(DA,DB);", Fl::Fcmp(false) => "FFCMP(SA,SB);",
    }
}

pub fn imm(s: &str) -> i64 {
    let t = s.trim().trim_start_matches('#');
    let (neg, t) = match t.strip_prefix('-') { Some(r) => (true, r), None => (false, t) };
    let v = if let Some(h) = t.strip_prefix("0x") { u64::from_str_radix(h, 16).unwrap_or_else(|_| panic!("number {s}")) } else { t.parse::<u64>().unwrap_or_else(|_| panic!("number {s}")) } as i64;
    if neg { v.wrapping_neg() } else { v }
}
fn num(v: i64) -> String { if (0..=0x7fffffff).contains(&v) { format!("{v}") } else { format!("{:#x}ull", v as u64) } }

pub fn is_w(r: &str) -> bool { r.starts_with('w') }
/// The number of an integer register; 31 = zero or stack pointer.
pub fn rn(r: &str) -> usize { match r { "sp" | "wsp" | "xzr" | "wzr" => 31, "fp" => 29, "lr" => 30, _ => r[1..].parse().unwrap_or_else(|_| panic!("register {r}")) } }
pub fn r(s: &str) -> String {
    match s { "xzr" => "0ull".into(), "wzr" => "0u".into(), "sp" => "sp".into(), "wsp" => "(u32)sp".into(),
        _ if is_w(s) => format!("(u32)x{}", rn(s)), _ => format!("x{}", rn(s)) }
}
pub fn w(d: &str, e: &str) -> String {
    match d { "xzr" | "wzr" => format!("(void)({e});"), "sp" => format!("sp={e};"), "wsp" => format!("sp=(u32)({e});"),
        _ if is_w(d) => format!("x{}=(u32)({e});", rn(d)), _ => format!("x{}={e};", rn(d)) }
}
fn vn(s: &str) -> usize { let e = s[1..].find(|c: char| !c.is_ascii_digit()).map(|i| i + 1).unwrap_or(s.len()); s[1..e].parse().unwrap_or_else(|_| panic!("vector {s}")) }
fn lane(s: &str) -> Option<usize> { let i = s.find('[')?; s[i + 1..s.find(']')?].parse().ok() }
/// second operand with shift or extension: ("x1", "lsl #2")
fn opnd(a: &str, m: Option<&String>, w32: bool) -> String {
    let base = if a.starts_with('#') { num(imm(a)) } else { r(a) };
    let Some(m) = m else { return base };
    let (k, n) = m.split_once(' ').map(|(k, n)| (k, imm(n))).unwrap_or((m.as_str(), 0));
    let t = if w32 { "u32" } else { "u64" };
    if a.starts_with('#') { return format!("{}ull", (imm(a) as u64) << n) }
    match k {
        "lsl" => format!("(({t}){base}<<{n})"), "lsr" => format!("(({t}){base}>>{n})"),
        "asr" => if w32 { format!("(u32)((i32){base}>>{n})") } else { format!("(u64)((i64){base}>>{n})") },
        "ror" => if w32 { format!("ror32({base},{n})") } else { format!("ror64({base},{n})") },
        _ => { let c = match k { "uxtb" => "u8", "uxth" => "u16", "uxtw" => "u32", "sxtb" => "i8", "sxth" => "i16", "sxtw" => "i32", "uxtx" | "sxtx" => "u64", _ => panic!("modifier {m}") };
            let e = if c.starts_with('i') { format!("({t})(i64)({c})x{}", rn(a)) } else { format!("({t})({c})x{}", rn(a)) }; format!("(({e})<<{n})") }
    }
}
/// address operand -> (statement before, address, statement after)
pub fn addr(m: &str, post: Option<&String>) -> (String, String, String) {
    let pre = m.ends_with('!');
    let p = split_args(&m.trim_end_matches('!')[1..m.trim_end_matches('!').len() - 1]);
    let b = r(&p[0]);
    if let Some(k) = post { let k = if k.starts_with('#') { num(imm(k)) } else { r(k) }; return (String::new(), b.clone(), format!("{b}+={k};")) }
    if p.len() == 1 { return (String::new(), b, String::new()) }
    let small = p[1].starts_with('#'); let e = if small { let v = imm(&p[1]); if v < 0 { format!("{b}-{}", -v) } else { format!("{b}+{v}") } } else { format!("{b}+{}", opnd(&p[1], p.get(2), false)) };
    if pre { (format!("{b}={e};"), b, String::new()) } else if small && imm(&p[1]) >= 0 { (String::new(), format!("AT({b},{})", imm(&p[1])), String::new()) } else { (String::new(), e, String::new()) }
}
/// scalar FP register: value as float/double, by its letter
fn f(s: &str) -> String { match &s[..1] { "s" => format!("v{}.s", vn(s)), "d" => format!("v{}.d", vn(s)), _ => panic!("scalar {s}") } }
fn fw(d: &str, e: &str) -> String { match &d[..1] { "s" => format!("v{}=VS({e});", vn(d)), "d" => format!("v{}=VD({e});", vn(d)), _ => panic!("scalar {d}") } }
fn fimm(s: &str) -> String { let t = s.trim_start_matches('#'); let v: f64 = t.parse().unwrap_or_else(|_| panic!("float {s}")); format!("{v:?}") }

fn load(d: &str, ty: &str, a: &str) -> String {
    match &d[..1] {
        "w" | "x" => { let e = match (ty, is_w(d)) { ("", true) => format!("ld_u32({a})"), ("", false) => format!("ld_u64({a})"), (t, true) if t.starts_with('i') => format!("(u32)(i32)ld_{t}({a})"),
            (t, false) if t.starts_with('i') => format!("(u64)(i64)ld_{t}({a})"), (t, _) => format!("ld_{t}({a})") }; w(d, &e) }
        "b" => format!("v{}=VL(ld_u8({a}));", vn(d)), "h" => format!("v{}=VL(ld_u16({a}));", vn(d)), "s" => format!("v{}=VW(ld_u32({a}));", vn(d)),
        "d" => format!("v{}=VL(ld_u64({a}));", vn(d)), "q" => format!("v{}=VQ({a});", vn(d)), _ => panic!("load {d}"),
    }
}
fn store(d: &str, ty: &str, a: &str) -> String {
    match &d[..1] {
        "w" | "x" => { let t = if !ty.is_empty() { ty } else if is_w(d) { "u32" } else { "u64" }; format!("st_{t}({a},{});", r(d)) }
        "b" => format!("st_u8({a},v{}.b);", vn(d)), "h" => format!("st_u16({a},v{}.h);", vn(d)), "s" => format!("st_u32({a},v{}.w);", vn(d)),
        "d" => format!("st_u64({a},v{}.l);", vn(d)), "q" => format!("st_vu8({a},v{}.ub);", vn(d)), _ => panic!("store {d}"),
    }
}
fn width(d: &str) -> usize { match &d[..1] { "w" | "s" => 4, "x" | "d" => 8, "q" => 16, "h" => 2, "b" => 1, _ => panic!("width {d}") } }

pub fn invert(c: &str) -> &'static str {
    match c { "eq" => "ne", "ne" => "eq", "hs" | "cs" => "lo", "lo" | "cc" => "hs", "mi" => "pl", "pl" => "mi", "vs" => "vc", "vc" => "vs", "hi" => "ls", "ls" => "hi", "ge" => "lt", "lt" => "ge", "gt" => "le", "le" => "gt", _ => panic!("condition {c}") }
}

/// Translates everything that is not control flow. `fl` is updated when the instruction sets flags.
pub fn translate(i: &Insn, fl: &mut Fl) -> Result<String, String> {
    let a = &i.a; let op = i.op.as_str(); let n = a.len();
    let w32 = n > 0 && a[0].starts_with('w');
    let bits = |s: &str| if s.starts_with('w') { 32 } else { 64 };
    let bin = |e: &str| -> String { w(&a[0], &format!("{}{e}{}", r(&a[1]), opnd(&a[2], a.get(3), w32))) };
    Ok(match op {
        "nop" | "prfm" => String::new(), "udf" => format!("rt_trap(c,{:#x}ull,\"no instruction\");", i.va),
        "mrs" if a[1].eq_ignore_ascii_case("nzcv") => { let m = materialize(fl); *fl = Fl::Mat; format!("{m}{}", w(&a[0], "(u64)(N<<31|Z<<30|CF<<29|O<<28)")) }
        "msr" if a[0].eq_ignore_ascii_case("nzcv") => { *fl = Fl::Mat; let x = r(&a[1]); format!("N={x}>>31&1;Z={x}>>30&1;CF={x}>>29&1;O={x}>>28&1;") }
        "eon" => bin("^~"),
        "extr" => { let (b, k) = (bits(&a[0]), imm(&a[3])); if k == 0 { w(&a[0], &r(&a[2])) } else { w(&a[0], &format!("({}>>{k})|({}<<{})", r(&a[2]), r(&a[1]), b as i64 - k)) } }
        "rev16" => { let x = r(&a[1]); if w32 { w(&a[0], &format!("(({x}>>8)&0xff00ffu)|(({x}&0xff00ffu)<<8)")) } else { w(&a[0], &format!("(({x}>>8)&0xff00ff00ff00ffull)|(({x}&0xff00ff00ff00ffull)<<8)")) } }
        "crc32b" | "crc32h" | "crc32w" | "crc32x" => { let n = match &op[5..] { "b" => 1, "h" => 2, "w" => 4, _ => 8 }; w(&a[0], &format!("crc32n({},{},{n})", r(&a[1]), r(&a[2]))) }
        "cinv" => { let s = r(&a[1]); w(&a[0], &format!("{}?({})~{s}:{s}", cond(&a[2], fl), if w32 { "u32" } else { "u64" })) }
        "ldaddal" | "ldadda" | "ldaddl" | "ldsetal" | "ldclral" | "swpal" | "swpa" | "swpl" => { let (_, e, _) = addr(&a[2], None); let t = if w32 { "u32" } else { "u64" }; let f = match &op[..4] { "ldad" => "fetch_add", "ldse" => "fetch_or", "ldcl" => "fetch_and", _ => "exchange_n" }; w(&a[1], &format!("__atomic_{f}(({t}*)ADR({e}),{}{},__ATOMIC_SEQ_CST)", if op.starts_with("ldclr") { "~" } else { "" }, r(&a[0]))) }
        "fmax" | "fmin" => fw(&a[0], &format!("{op}n{}({},{})", if a[0].starts_with('s') { "f" } else { "" }, f(&a[1]), f(&a[2]))),
        "fcvtl2" => format!("v{0}=V1(fl,((vf64){{v{1}.fw[2],v{1}.fw[3]}}));", vn(&a[0]), vn(&a[1])),
        "fcvtn2" => format!("v{0}=V1(fw,((vf32){{v{0}.fw[0],v{0}.fw[1],(float)v{1}.fl[0],(float)v{1}.fl[1]}}));", vn(&a[0]), vn(&a[1])),
        "adrp" | "adr" => { let v = imm(&a[1]) as u64; w(&a[0], &format!("IMG+{:#x}ull", v.wrapping_sub(0x1_0000_0000))) }
        "mov" if a[0].starts_with(['w', 'x']) || a[0] == "sp" || a[0] == "wsp" => {
            if a[1].starts_with('#') { let v = imm(&a[1]); w(&a[0], &if w32 { format!("{:#x}u", v as u32) } else { num(v) }) } else { w(&a[0], &r(&a[1])) } }
        "mov" => { let (d, l) = (vn(&a[0]), lane(&a[1]).ok_or("mov lane")?); if a[0].starts_with('s') { format!("v{d}=VW(v{}.uw[{l}]);", vn(&a[1])) } else { format!("v{d}=VL(v{}.ul[{l}]);", vn(&a[1])) } }
        "movi" => format!("v{}=VL({:#x}ull);", vn(&a[0]), imm(&a[1]) as u64),
        "movk" => { let s = a.get(2).map(|m| imm(m.split_once(' ').unwrap().1)).unwrap_or(0); let x = r(&a[0]); w(&a[0], &format!("({x}&~({:#x}ull))|{:#x}ull", 0xffffu64 << s, (imm(&a[1]) as u64 & 0xffff) << s)) }
        "add" => bin("+"), "sub" => bin("-"), "and" => bin("&"), "orr" => bin("|"), "eor" => bin("^"), "bic" => bin("&~"), "orn" => bin("|~"),
        "adc" => { let c = cond("hs", fl); bin("+").replacen(';', &format!("+{c};"), 1) }
        "mvn" => w(&a[0], &format!("~{}", opnd(&a[1], a.get(2), w32))),
        "neg" => w(&a[0], &format!("0-{}", opnd(&a[1], a.get(2), w32))),
        "mul" => bin("*"),
        "mneg" => w(&a[0], &format!("0-{}*{}", r(&a[1]), r(&a[2]))),
        "madd" => w(&a[0], &format!("{}+{}*{}", r(&a[3]), r(&a[1]), r(&a[2]))),
        "msub" => w(&a[0], &format!("{}-{}*{}", r(&a[3]), r(&a[1]), r(&a[2]))),
        "smull" => w(&a[0], &format!("(u64)((i64)(i32)x{}*(i64)(i32){})", rn(&a[1]), r(&a[2]))),
        "umull" => w(&a[0], &format!("(u64){}*(u64){}", r(&a[1]), r(&a[2]))),
        "smaddl" => w(&a[0], &format!("{}+(u64)((i64)(i32){}*(i64)(i32){})", r(&a[3]), r(&a[1]), r(&a[2]))),
        "umaddl" => w(&a[0], &format!("{}+(u64){}*(u64){}", r(&a[3]), r(&a[1]), r(&a[2]))),
        "umulh" | "smulh" => w(&a[0], &format!("{op}64({},{})", r(&a[1]), r(&a[2]))),
        "udiv" | "sdiv" => w(&a[0], &format!("{op}{}({},{})", bits(&a[0]), r(&a[1]), r(&a[2]))),
        "clz" => w(&a[0], &format!("clz{}({})", bits(&a[0]), r(&a[1]))), "rbit" => w(&a[0], &format!("__builtin_bitreverse{}({})", bits(&a[0]), r(&a[1]))),
        "rev" => w(&a[0], &format!("__builtin_bswap{}({})", bits(&a[0]), r(&a[1]))),
        "lsl" | "lsr" | "asr" | "ror" => {
            let b = bits(&a[0]); let s = if a[2].starts_with('#') { format!("{}", imm(&a[2])) } else { format!("({}&{})", r(&a[2]), b - 1) };
            w(&a[0], &match op { "lsl" => format!("{}<<{s}", r(&a[1])), "lsr" => format!("{}>>{s}", r(&a[1])), "asr" => format!("(u{b})((i{b}){}>>{s})", r(&a[1])), _ => format!("ror{b}({},{s})", r(&a[1])) }) }
        "sxtw" | "sxtb" | "sxth" => { let t = match op { "sxtw" => "i32", "sxtb" => "i8", _ => "i16" }; w(&a[0], &format!("(u64)(i64)({t})x{}", rn(&a[1]))) }
        "uxtb" => w(&a[0], &format!("(u8){}", r(&a[1]))), "uxth" => w(&a[0], &format!("(u16){}", r(&a[1]))),
        "ubfx" | "sbfx" | "ubfiz" | "sbfiz" | "bfi" | "bfxil" => {
            let b = bits(&a[0]); let (l, wd) = (imm(&a[2]) as u32, imm(&a[3]) as u32); let mask = if wd >= 64 { u64::MAX } else { (1u64 << wd) - 1 }; let s = r(&a[1]);
            match op {
                "ubfx" => w(&a[0], &format!("({s}>>{l})&{mask:#x}ull")), "ubfiz" => w(&a[0], &format!("({s}&{mask:#x}ull)<<{l}")),
                "sbfx" => w(&a[0], &format!("(u{b})((i{b})({s}<<{})>>{})", b - l - wd, b - wd)),
                "sbfiz" => w(&a[0], &format!("(u{b})((i{b})({s}<<{})>>{})", b - wd, b - wd - l)),
                "bfi" => w(&a[0], &format!("({}&~{:#x}ull)|((u64)({s}&{mask:#x}ull)<<{l})", r(&a[0]), mask << l)),
                _ => w(&a[0], &format!("({}&~{mask:#x}ull)|(({s}>>{l})&{mask:#x}ull)", r(&a[0]))),
            }
        }
        // flags
        "cmp" | "cmn" | "tst" | "subs" | "adds" | "ands" | "negs" | "bics" => {
            let (d, x, y, m) = match op { "cmp" | "cmn" | "tst" => (None, &a[0], &a[1], a.get(2)), "negs" => (Some(&a[0]), &a[0], &a[1], a.get(2)), _ => (Some(&a[0]), &a[1], &a[2], a.get(3)) };
            let b = bits(x); let y = opnd(y, m, b == 32); let x = if op == "negs" { "0".into() } else { r(x) };
            let wd = |e: &str| d.map(|d| w(d, e)).unwrap_or_default();
            match op {
                "cmp" | "subs" | "negs" => { *fl = Fl::Sub(b); format!("FA={x};FB=(u{b})({y});{}", wd(&format!("(u{b})FA-(u{b})FB"))) }
                "tst" | "ands" => { *fl = Fl::And(b); format!("FA=(u{b})({x}&{y});{}", wd("FA")) }
                "bics" => { *fl = Fl::And(b); format!("FA=(u{b})({x}&~{y});{}", wd("FA")) }
                "cmn" if a[1].starts_with('#') && imm(&a[1]) != 0 => { *fl = Fl::Sub(b); format!("FA={x};FB=(u{b})(0-(u64){y});") }
                _ => { *fl = Fl::Mat; format!("FA={x};FB=(u{b})({y});FADD{b}(FA,FB);{}", wd(&format!("(u{b})FA+(u{b})FB"))) }
            }
        }
        "ccmp" | "ccmn" => {
            let c = cond(&a[3], fl); *fl = Fl::Mat; let b = bits(&a[0]); let y = opnd(&a[1], None, b == 32);
            format!("if({c}) F{}{b}({},{y}); else FIMM({});", if op == "ccmp" { "SUB" } else { "ADD" }, r(&a[0]), imm(&a[2])) }
        "fcmp" => { let d = a[0].starts_with('d'); *fl = Fl::Fcmp(d); let y = if a[1].starts_with('#') { "0".into() } else { f(&a[1]) }; format!("{0}A={1};{0}B={y};", if d { "D" } else { "S" }, f(&a[0])) }
        "fccmp" => { let c = cond(&a[3], fl); *fl = Fl::Mat; format!("if({c}) FFCMP({},{}); else FIMM({});", f(&a[0]), f(&a[1]), imm(&a[2])) }
        "csel" | "csinc" | "csinv" | "csneg" => { let e = r(&a[2]); let t = if w32 { "u32" } else { "u64" }; let e = match op { "csel" => e, "csinc" => format!("({t})({e}+1)"), "csinv" => format!("({t})~{e}"), _ => format!("({t})(0-{e})") }; w(&a[0], &format!("{}?{}:{e}", cond(&a[3], fl), r(&a[1]))) }
        "cset" => w(&a[0], &format!("{}?1:0", cond(&a[1], fl))), "csetm" => w(&a[0], &format!("{}?~0ull:0", cond(&a[1], fl))),
        "cinc" => { let s = r(&a[1]); w(&a[0], &format!("{}?({}){s}+1:{s}", cond(&a[2], fl), if w32 { "u32" } else { "u64" })) }
        "cneg" => { let s = r(&a[1]); w(&a[0], &format!("{}?({})(0-{s}):{s}", cond(&a[2], fl), if w32 { "u32" } else { "u64" })) }
        "fcsel" => format!("v{}={}?{}:{};", vn(&a[0]), cond(&a[3], fl), if a[0].starts_with('s') { format!("VW(v{}.w)", vn(&a[1])) } else { format!("VL(v{}.l)", vn(&a[1])) }, if a[0].starts_with('s') { format!("VW(v{}.w)", vn(&a[2])) } else { format!("VL(v{}.l)", vn(&a[2])) }),
        // memory
        "ldr" | "ldur" | "ldrb" | "ldurb" | "ldrh" | "ldurh" | "ldrsb" | "ldursb" | "ldrsh" | "ldursh" | "ldrsw" | "ldursw" | "ldarb" | "ldaprb" | "ldar" | "ldapr" | "ldarh" => {
            if !a[1].starts_with('[') { return Err("literal load".into()) }
            let t = match op.trim_start_matches("ldu").trim_start_matches("ld") { "r" | "ar" | "apr" => "", "arh" => "u16", "rb" | "arb" | "aprb" => "u8", "rh" => "u16", "rsb" => "i8", "rsh" => "i16", "rsw" => "i32", x => return Err(format!("load {x}")) };
            let (p, e, q) = addr(&a[1], a.get(2)); format!("{p}{}{q}", load(&a[0], t, &e)) }
        "str" | "stur" | "strb" | "sturb" | "strh" | "sturh" | "stlrb" | "stlr" | "stlrh" => {
            let t = if op.ends_with('b') { "u8" } else if op.ends_with('h') { "u16" } else { "" }; let (p, e, q) = addr(&a[1], a.get(2));
            // "str x1, [x1, #8]!" stores the old value
            format!("{p}{}{q}", store(&a[0], t, &e)) }
        "ldp" | "ldpsw" => { let (p, e, q) = addr(&a[2], a.get(3)); let sw = op == "ldpsw"; let k = if sw { 4 } else { width(&a[0]) }; let t = if sw { "i32" } else { "" };
            format!("{{{p}adr t_=ADR({e});{q}{}{}}}", load(&a[0], t, "t_"), load(&a[1], t, &format!("t_+{k}"))) }
        "stp" => { let (p, e, q) = addr(&a[2], a.get(3)); let k = width(&a[0]); format!("{{{p}adr t_=ADR({e});{}{}{q}}}", store(&a[0], "", "t_"), store(&a[1], "", &format!("t_+{k}"))) }
        "ldadd" => { let (_, e, _) = addr(&a[2], None); w(&a[1], &format!("__atomic_fetch_add((u64*)ADR({e}),{},__ATOMIC_SEQ_CST)", r(&a[0]))) }
        "swpalb" => { let (_, e, _) = addr(&a[2], None); w(&a[1], &format!("__atomic_exchange_n((u8*)ADR({e}),(u8){},__ATOMIC_SEQ_CST)", r(&a[0]))) }
        // scalar floating point
        "fmov" => {
            let (d, s) = (&a[0], &a[1]);
            if s.starts_with('#') { fw(d, &fimm(s)) }
            else if d.starts_with('w') { w(d, &format!("v{}.w", vn(s))) } else if d.starts_with('x') { w(d, &format!("v{}.l", vn(s))) }
            else if s.starts_with('w') { format!("v{}=VW({});", vn(d), r(s)) } else if s.starts_with('x') { format!("v{}=VL({});", vn(d), r(s)) }
            else if d.starts_with('s') { format!("v{}=VW(v{}.w);", vn(d), vn(s)) } else { format!("v{}=VL(v{}.l);", vn(d), vn(s)) } }
        "fadd" | "fsub" | "fmul" | "fdiv" => fw(&a[0], &format!("{}{}{}", f(&a[1]), match op { "fadd" => "+", "fsub" => "-", "fmul" => "*", _ => "/" }, f(&a[2]))),
        "fnmul" => fw(&a[0], &format!("-({}*{})", f(&a[1]), f(&a[2]))),
        "fmaxnm" | "fminnm" => fw(&a[0], &format!("{}{}({},{})", &op[1..], if a[0].starts_with('s') { "f" } else { "" }, f(&a[1]), f(&a[2]))),
        "fmadd" | "fmsub" | "fnmadd" | "fnmsub" => { let m = if a[0].starts_with('s') { "FMA32" } else { "FMA64" }; let (x, y, z) = (f(&a[1]), f(&a[2]), f(&a[3]));
            fw(&a[0], &match op { "fmadd" => format!("{m}({x},{y},{z})"), "fmsub" => format!("{m}(-{x},{y},{z})"), "fnmadd" => format!("{m}(-{x},{y},-{z})"), _ => format!("{m}({x},{y},-{z})") }) }
        "fabd" => { let g = if a[0].starts_with('s') { "f" } else { "" }; fw(&a[0], &format!("__builtin_fabs{g}({}-{})", f(&a[1]), f(&a[2]))) }
        "fneg" => fw(&a[0], &format!("-{}", f(&a[1]))),
        "fabs" | "fsqrt" | "frintm" | "frintp" | "frintz" | "frinta" | "frintx" => { let g = if a[0].starts_with('s') { "f" } else { "" }; let k = match op { "fabs" => "__builtin_fabs", "fsqrt" => "__builtin_sqrt", "frintm" => "__builtin_floor", "frintp" => "__builtin_ceil", "frintz" => "__builtin_trunc", "frintx" => "__builtin_rint", _ => "rnda" }; fw(&a[0], &format!("{k}{g}({})", f(&a[1]))) }
        "fcvt" => fw(&a[0], &f(&a[1])),
        "scvtf" | "ucvtf" => {
            let u = op == "ucvtf"; let t = if a[0].starts_with('s') { "float" } else { "double" };
            let s = match &a[1][..1] { "w" => format!("({}){}", if u { "u32" } else { "i32" }, r(&a[1])), "x" => format!("({}){}", if u { "u64" } else { "i64" }, r(&a[1])), "s" => format!("({})v{}.w", if u { "u32" } else { "i32" }, vn(&a[1])), _ => format!("({})v{}.l", if u { "u64" } else { "i64" }, vn(&a[1])) };
            if let Some(k) = a.get(2) { fw(&a[0], &format!("({t})({s})*({t})0x1p-{}", imm(k))) } else { fw(&a[0], &format!("({t})({s})")) } }
        "fcvtzs" | "fcvtzu" | "fcvtms" | "fcvtps" | "fcvtpu" | "fcvtas" | "fcvtau" | "fcvtmu" => {
            let s = a[1].starts_with('s'); let g = if s { "f" } else { "" }; let mut e = f(&a[1]);
            if let Some(k) = a.get(2) { e = format!("{e}*0x1p{}{g}", imm(k)) }
            let e = match &op[4..5] { "z" => e, "m" => format!("__builtin_floor{g}({e})"), "p" => format!("__builtin_ceil{g}({e})"), _ => format!("rnda{g}({e})") };
            let sg = if op.ends_with('u') { "u" } else { "i" }; let k = if s { "f" } else { "d" };
            match &a[0][..1] { "w" => w(&a[0], &format!("(u32){k}2{sg}32({e})")), "x" => w(&a[0], &format!("(u64){k}2{sg}64({e})")), "s" => format!("v{}=VW((u32){k}2{sg}32({e}));", vn(&a[0])), _ => format!("v{}=VL((u64){k}2{sg}64({e}));", vn(&a[0])) } }
        "fcvtl" => format!("v{0}=V1(fl,((vf64){{v{1}.fw[0],v{1}.fw[1]}}));", vn(&a[0]), vn(&a[1])),
        "fcvtn" => format!("v{0}=V1(fw,((vf32){{(float)v{1}.fl[0],(float)v{1}.fl[1],0,0}}));", vn(&a[0]), vn(&a[1])),
        _ if op.contains('.') => return vector(i),
        _ => return Err(format!("unknown instruction {op}")),
    })
}

/// "fmul.4s v0, v1, v2" and friends.
fn vector(i: &Insn) -> Result<String, String> {
    let a = &i.a; let (op, arr) = i.op.split_once('.').unwrap(); let n = a.len();
    if op.starts_with("ld") || op.starts_with("st") { return structs(op, arr, a) }
    // view (unsigned, signed, float), elements, bits
    let (u, s, fl, cnt, bits) = match arr {
        "16b" => ("ub", "ib", "", 16, 8), "8b" => ("ub", "ib", "", 8, 8), "8h" => ("uh", "ih", "", 8, 16), "4h" => ("uh", "ih", "", 4, 16),
        "4s" => ("uw", "iw", "fw", 4, 32), "2s" => ("uw", "iw", "fw", 2, 32), "2d" => ("ul", "il", "fl", 2, 64),
        "s" => ("uw", "iw", "fw", 1, 32), "d" => ("ul", "il", "fl", 1, 64), "b" => ("ub", "ib", "", 1, 8), "h" => ("uh", "ih", "", 1, 16), _ => return Err(format!("arrangement {arr}")) };
    let half = cnt * bits == 64; let d = vn(&a[0]);
    let out = |e: String| if half { format!("v{d}=LO({e});") } else { format!("v{d}={e};") };
    let v = |k: usize| format!("v{}", vn(&a[k]));
    let two = |m: &str, o: &str| out(format!("V1({m},{}.{m}{o}{}.{m})", v(1), v(2)));
    let ty = |m: &str| match m { "ub" => "vu8", "ib" => "vi8", "uh" => "vu16", "ih" => "vi16", "uw" => "vu32", "iw" => "vi32", "ul" => "vu64", "il" => "vi64", "fw" => "vf32", _ => "vf64" };
    let ety = |m: &str| match m { "ub" => "u8", "ib" => "i8", "uh" => "u16", "ih" => "i16", "uw" => "u32", "iw" => "i32", "ul" => "u64", "il" => "i64", "fw" => "float", _ => "double" };
    let cmp = |m: &str, o: &str| -> String { let y = if a[2].starts_with('#') { format!("({}){{0}}", ty(m)) } else { format!("{}.{m}", v(2)) }; out(format!("V1({s},({})({}.{m}{o}{y}))", ty(s), v(1))) };
    let map = |m: &str, e: String| out(format!("MAPV({m},{},{e})", 128 / bits));
    Ok(match op {
        "movi" | "mvni" => {
            let mut k = imm(&a[1]) as u64; if let Some(m) = a.get(2) { k <<= imm(m.split_once(' ').unwrap().1) } if op == "mvni" { k = !k }
            let e = match bits { 8 => (k & 255) * 0x0101010101010101, 16 => (k & 0xffff) * 0x0001000100010001, 32 => (k & 0xffffffff) * 0x0000000100000001, _ => k };
            if arr == "2d" { format!("v{d}=VL2({e:#x}ull,{e:#x}ull);") } else if half { format!("v{d}=VL({e:#x}ull);") } else { format!("v{d}=VL2({e:#x}ull,{e:#x}ull);") } }
        "fmov" => { let k = fimm(&a[1]); map(fl, k) }
        "bic" if a[1].starts_with('#') => { let mut k = imm(&a[1]) as u64; if let Some(m) = a.get(2) { k <<= imm(m.split_once(' ').unwrap().1) } map(u, format!("v{d}.{u}[i]&({})~{k:#x}ull", ety(u))) }
        "bic" | "orr" if a[1].starts_with('#') => { let mut k = imm(&a[1]) as u64; if let Some(m) = a.get(2) { k <<= imm(m.split_once(' ').unwrap().1) } map(u, if op == "orr" { format!("v{d}.{u}[i]|({}){k:#x}ull", ety(u)) } else { format!("v{d}.{u}[i]&({})~{k:#x}ull", ety(u)) }) }
        "addp" if n == 3 => out(format!("MAPV({u},{0},i<{1}?({5})({2}.{u}[i*2]+{2}.{u}[i*2+1]):({5})({3}.{u}[(i*2)%{4}]+{3}.{u}[(i*2+1)%{4}]))", 128 / bits, cnt / 2, v(1), v(2), cnt, ety(u))),
        "faddp" if n == 2 => fw(&a[0], &format!("{0}.{fl}[0]+{0}.{fl}[1]", v(1))),
        "faddp" => out(format!("MAPV({fl},{0},i<{1}?{2}.{fl}[(i*2)%{4}]+{2}.{fl}[(i*2+1)%{4}]:{3}.{fl}[(i*2)%{4}]+{3}.{fl}[(i*2+1)%{4}])", 128 / bits, cnt / 2, v(1), v(2), cnt)),
        "fmax" | "fmin" => map(fl, format!("{op}n{}({}.{fl}[i],{}.{fl}[i])", if bits == 32 { "f" } else { "" }, v(1), v(2))),
        "fsqrt" => map(fl, format!("({})__builtin_sqrt{}({}.{fl}[i])", ety(fl), if bits == 32 { "f" } else { "" }, v(1))),
        "neg" => out(format!("V1({u},-{}.{u})", v(1))),
        "saddw" | "uaddw" => { let (dm, sm) = match (arr, &op[..1]) { ("2d", "s") => ("il", "iw"), ("2d", _) => ("ul", "uw"), ("4s", "s") => ("iw", "ih"), ("4s", _) => ("uw", "uh"), (_, "s") => ("ih", "ib"), _ => ("uh", "ub") }; map(dm, format!("{}.{dm}[i]+{}.{sm}[i]", v(1), v(2))) }
        "sshl" => map(s, format!("({})({{ int s_=(i8){}.{s}[i]; i64 x_={}.{s}[i]; s_>={bits}?0:s_>=0?(i64)((u64)x_<<s_):x_>>(s_<=-{bits}?{}:-s_); }})", ety(s), v(2), v(1), bits - 1)),
        "uqsub" => map(u, format!("{0}.{u}[i]>{1}.{u}[i]?({2})({0}.{u}[i]-{1}.{u}[i]):0", v(1), v(2), ety(u))),
        "uqxtn" | "uqxtn2" => { let (sm, mx) = match bits { 8 => ("uh", "255"), 16 => ("uw", "65535"), _ => ("ul", "0xffffffffull") }; let hi = op.ends_with('2'); let k = 128 / bits / 2; format!("{{V t_={};for(int i=0;i<{k};i++)t_.{u}[i+{}]=({})({3}.{sm}[i]>{mx}?{mx}:{3}.{sm}[i]);v{d}=t_;}}", if hi { format!("v{d}") } else { "VL(0)".into() }, if hi { k } else { 0 }, ety(u), v(1)) }
        "trn1" | "trn2" => { let o = (op == "trn2") as u8; out(format!("MAPV({u},{},i&1?{}.{u}[(i&~1)+{o}]:{}.{u}[(i&~1)+{o}])", 128 / bits, v(2), v(1))) }
        "uzp2" => out(format!("MAPV({u},{0},i<{1}?{2}.{u}[i*2+1]:{3}.{u}[(i*2+1)%{cnt}])", 128 / bits, cnt / 2, v(1), v(2))),
        "add" => two(u, "+"), "sub" => two(u, "-"), "and" => two("ul", "&"), "orr" => two("ul", "|"), "eor" => two("ul", "^"),
        "bic" => out(format!("V1(ul,{}.ul&~{}.ul)", v(1), v(2))), "mvn" => out(format!("V1(ul,~{}.ul)", v(1))),
        "mov" if a[0].contains('[') => { let l = lane(&a[0]).unwrap(); let src = if a[1].contains('[') { format!("{}.{u}[{}]", v(1), lane(&a[1]).unwrap()) } else { format!("({}){}", ety(u), r(&a[1])) }; format!("v{d}.{u}[{l}]={src};") }
        "mov" if a[0].starts_with(['w', 'x']) => w(&a[0], &format!("{}.{u}[{}]", v(1), lane(&a[1]).unwrap())),
        "umov" => w(&a[0], &format!("{}.{u}[{}]", v(1), lane(&a[1]).unwrap())),
        "mov" => out(format!("v{}", vn(&a[1]))),
        "dup" => { let src = if a[1].contains('[') { format!("{}.{u}[{}]", v(1), lane(&a[1]).unwrap()) } else { format!("({}){}", ety(u), r(&a[1])) }; format!("{{{} k_={src};{}}}", ety(u), map(u, "k_".into())) }
        "bsl" => out(format!("vbsl(v{d},{},{})", v(1), v(2))), "bit" => out(format!("vbsl({},{},v{d})", v(2), v(1))), "bif" => out(format!("vbsl({},v{d},{})", v(2), v(1))),
        "mul" if a[2].contains('[') => map(u, format!("({})({}.{u}[i]*{}.{u}[{}])", ety(u), v(1), v(2), lane(&a[2]).unwrap())),
        "mul" => two(u, "*"), "mla" => out(format!("V1({u},v{d}.{u}+{}.{u}*{}.{u})", v(1), v(2))),
        "fadd" => two(fl, "+"), "fsub" => two(fl, "-"), "fdiv" => two(fl, "/"),
        "fmul" if arr == "s" => format!("v{d}=VS({}*{}.fw[{}]);", f(&a[1]), v(2), lane(&a[2]).unwrap()),
        "fmla" if arr == "s" => format!("v{d}=VS(FMA32({},{}.fw[{}],v{d}.s));", f(&a[1]), v(2), lane(&a[2]).unwrap()),
        "fmul" if a[2].contains('[') => format!("{{{} k_={}.{fl}[{}];{}}}", ety(fl), v(2), lane(&a[2]).unwrap(), map(fl, format!("{}.{fl}[i]*k_", v(1)))),
        "fmul" => two(fl, "*"),
        "fmla" | "fmls" => { let m = if bits == 32 { "FMA32" } else { "FMA64" }; let sg = if op == "fmls" { "-" } else { "" };
            let y = if a[2].contains('[') { format!("{}.{fl}[{}]", v(2), lane(&a[2]).unwrap()) } else { format!("{}.{fl}[i]", v(2)) }; map(fl, format!("{m}({sg}{}.{fl}[i],{y},v{d}.{fl}[i])", v(1))) }
        "fneg" => out(format!("V1({fl},-{}.{fl})", v(1))),
        "fabs" => map(fl, format!("({})__builtin_fabs({}.{fl}[i])", ety(fl), v(1))),
        "fabd" => map(fl, format!("({})__builtin_fabs({}.{fl}[i]-{}.{fl}[i])", ety(fl), v(1), v(2))),
        "fmaxnm" | "fminnm" => map(fl, format!("{}{}({}.{fl}[i],{}.{fl}[i])", &op[1..], if bits == 32 { "f" } else { "" }, v(1), v(2))),
        "frinta" | "frintm" => { let g = if bits == 32 { "f" } else { "" }; map(fl, format!("{}{g}({}.{fl}[i])", if op == "frinta" { "rnda" } else { "__builtin_floor" }, v(1))) }
        "fcvtzs" => map(s, format!("{}({}.{fl}[i])", if bits == 32 { "f2i32" } else { "d2i64" }, v(1))),
        "scvtf" => map(fl, format!("({}){}.{s}[i]", ety(fl), v(1))), "ucvtf" => map(fl, format!("({}){}.{u}[i]", ety(fl), v(1))),
        "cmeq" => cmp(s, "=="), "cmgt" => cmp(s, ">"), "cmge" => cmp(s, ">="), "cmle" => cmp(s, "<="), "cmlt" => cmp(s, "<"), "cmhi" => cmp(u, ">"), "cmhs" => cmp(u, ">="),
        "fcmeq" => cmp(fl, "=="), "fcmgt" => cmp(fl, ">"), "fcmge" => cmp(fl, ">="), "fcmlt" => cmp(fl, "<"), "fcmle" => cmp(fl, "<="),
        "cmtst" => map(s, format!("({}.{s}[i]&{}.{s}[i])?-1:0", v(1), v(2))),
        "smax" | "smin" | "umax" | "umin" => { let m = if op.starts_with('s') { s } else { u }; let o = if op.ends_with("max") { ">" } else { "<" }; map(m, format!("{0}.{m}[i]{o}{1}.{m}[i]?{0}.{m}[i]:{1}.{m}[i]", v(1), v(2))) }
        "shl" => map(u, format!("({})({}.{u}[i]<<{})", ety(u), v(1), imm(&a[2]))),
        "ushr" | "sshr" => { let k = imm(&a[2]) as usize; let m = if op == "ushr" { u } else { s }; map(m, if op == "ushr" && k >= bits { "0".into() } else { format!("({})({}.{m}[i]>>{})", ety(m), v(1), k.min(bits - 1)) }) }
        "usra" => { let k = imm(&a[2]) as usize; map(u, if k >= bits { format!("v{d}.{u}[i]") } else { format!("({})(v{d}.{u}[i]+({}.{u}[i]>>{k}))", ety(u), v(1)) }) }
        "ushl" => out(format!("vushl{bits}({},{})", v(1), v(2))),
        "sshll" | "ushll" | "sshll2" | "ushll2" => { // arrangement is the wide one
            let sg = op.starts_with('s'); let hi = op.ends_with('2'); let (dm, sm) = match arr { "8h" => (if sg { "ih" } else { "uh" }, if sg { "ib" } else { "ub" }), "4s" => (if sg { "iw" } else { "uw" }, if sg { "ih" } else { "uh" }), _ => (if sg { "il" } else { "ul" }, if sg { "iw" } else { "uw" }) };
            map(dm, format!("({})(({}){}.{sm}[i{}]<<{})", ety(dm), ety(&dm.replace('i', "u")), v(1), if hi { format!("+{}", cnt) } else { String::new() }, imm(&a[2]))) }
        "xtn" => { let sm = match arr { "8b" => "uh", "4h" => "uw", _ => "ul" }; format!("{{V t_=VL(0);for(int i=0;i<{cnt};i++)t_.{u}[i]=({}){}.{sm}[i];v{d}=t_;}}", ety(u), v(1)) }
        "cnt" => map("ub", format!("(u8)popcnt8({}.ub[i])", v(1))),
        "uaddlv" | "addv" | "smaxv" | "umaxv" | "uminv" => {
            let m = if op == "smaxv" { s } else { u }; let step = match op { "uaddlv" | "addv" => format!("t_+={}.{m}[i];", v(1)), "uminv" => format!("if({0}.{m}[i]<t_)t_={0}.{m}[i];", v(1)), _ => format!("if({0}.{m}[i]>t_)t_={0}.{m}[i];", v(1)) };
            let init = if op.ends_with("addv") || op == "uaddlv" { "0".to_string() } else { format!("{}.{m}[0]", v(1)) }; let t = if op == "smaxv" { "i32" } else { "u32" };
            let o = match (&a[0][..1], op) { ("b", _) => "(u8)t_", ("h", _) => "(u16)t_", _ => "(u32)t_" }; format!("{{{t} t_={init};for(int i=0;i<{cnt};i++){{{step}}}v{d}=VL({o});}}") }
        "addp" if a[0].starts_with('d') => format!("v{d}=VL({0}.ul[0]+{0}.ul[1]);", v(1)),
        "ext" => format!("v{d}=vext({},{},{},{});", v(1), v(2), imm(&a[3]), cnt),
        "zip1" => out(format!("MAPV({u},{0},i&1?{2}.{u}[i/2]:{1}.{u}[i/2])", 128 / bits, v(1), v(2))),
        "zip2" => out(format!("MAPV({u},{0},i&1?{2}.{u}[({cnt}+i)/2%{0}]:{1}.{u}[({cnt}+i)/2%{0}])", 128 / bits, v(1), v(2))),
        "uzp1" => out(format!("MAPV({u},{0},i<{1}?{2}.{u}[i*2]:{3}.{u}[(i*2)%{cnt}])", 128 / bits, cnt / 2, v(1), v(2))),
        "rev64" | "rev32" | "rev16" => { let k = op[3..].parse::<usize>().unwrap() / bits; map(u, format!("{}.{u}[i^{}]", v(1), k - 1)) }
        "tbl" => { let l: Vec<String> = a[1].trim_matches(['{', '}', ' ']).split(',').map(|x| format!("v{}", vn(x.trim()))).collect(); out(format!("vtbl((V[]){{{}}},{},{})", l.join(","), l.len(), v(2))) }
        _ => return Err(format!("unknown vector instruction {} ({n} operands)", i.op)),
    })
}

/// ld1/ld2/ld3/ld4/st… : whole registers, interleaved, or one lane.
fn structs(op: &str, arr: &str, a: &[String]) -> Result<String, String> {
    let (list, ln) = match a[0].find('}') { Some(e) => (&a[0][1..e], lane(&a[0][e..])), None => return Err("list".into()) };
    let regs: Vec<usize> = list.split(',').map(|x| vn(x.trim())).collect(); let k = regs.len();
    let (m, t, cnt, sz) = match arr { "16b" => ("ub", "u8", 16, 1), "8b" => ("ub", "u8", 8, 1), "4s" => ("uw", "u32", 4, 4), "2s" => ("uw", "u32", 2, 4), "s" => ("uw", "u32", 1, 4), "h" => ("uh", "u16", 1, 2), "8h" => ("uh", "u16", 8, 2), "4h" => ("uh", "u16", 4, 2), "b" => ("ub", "u8", 1, 1), "d" => ("ul", "u64", 1, 8), "2d" => ("ul", "u64", 2, 8), _ => return Err(format!("arrangement {arr}")) };
    let (_, e, q) = addr(&a[1], a.get(2)); let ld = op.starts_with("ld");
    let mut s = format!("{{adr t_=ADR({e});{q}");
    if op.ends_with('r') { s += &format!("{t} k_=ld_{t}(t_);v{0}=VL(0);for(int i=0;i<{cnt};i++)v{0}.{m}[i]=k_;", regs[0]) }
    else if let Some(l) = ln { for (j, r) in regs.iter().enumerate() { s += &if ld { format!("v{r}.{m}[{l}]=ld_{t}(t_+{});", j * sz) } else { format!("st_{t}(t_+{},v{r}.{m}[{l}]);", j * sz) } } }
    else {
        for (j, r) in regs.iter().enumerate() {
            if ld { s += &format!("v{r}=VL(0);for(int i=0;i<{cnt};i++)v{r}.{m}[i]=ld_{t}(t_+(i*{k}+{j})*{sz});") }
            else { s += &format!("for(int i=0;i<{cnt};i++)st_{t}(t_+(i*{k}+{j})*{sz},v{r}.{m}[i]);") }
        }
    }
    Ok(s + "}")
}
