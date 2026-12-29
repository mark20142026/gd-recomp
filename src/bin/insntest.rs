//! Writes build/insntest.c: every instruction shape the game uses, once as the real instruction and once converted.
//! The C program runs both with the same random registers on this Mac's processor and compares everything they changed.
#[path = "../insn.rs"]
#[allow(dead_code)]
mod insn;
use insn::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

fn shape(i: &Insn) -> String {
    let mut s = i.op.clone();
    for a in &i.a {
        s.push(' ');
        let mut p = ' ';
        for c in a.chars() { if c.is_ascii_digit() { if !p.is_ascii_digit() { s.push('N') } } else { s.push(c) } p = c }
    }
    s.replace("xzr", "xN").replace("wzr", "wN").replace("fp", "xN").replace("lr", "xN").replace("0xN", "N").replace("-N", "N")
}
fn main() {
    let per: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(4);
    let text: String = ["work/dis.txt", "work/support.dis.txt", "work/fmod.dis.txt"].iter().map(|f| std::fs::read_to_string(f).unwrap() + "\n").collect();
    let mut by: BTreeMap<String, Vec<Insn>> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for l in text.lines() {
        let Some(i) = parse_line(l) else { continue };
        let o = i.op.as_str();
        if o == "b" || o.starts_with("b.") || matches!(o, "bl" | "blr" | "br" | "ret" | "brk" | "cbz" | "cbnz" | "tbz" | "tbnz" | "adrp" | "adr" | "udf" | "prfm" | "mrs" | "msr") { continue }
        // registers the test itself needs: x18 (system), sp, and x28-x30
        if i.a.iter().any(|a| ["sp", "x18", "w18", "x28", "w28", "x29", "w29", "x30", "w30"].iter().any(|r| a.split(|c: char| !c.is_alphanumeric()).any(|t| t == *r))) { continue }
        // a base register that is also loaded or used as index makes addresses unpredictable here
        if let Some(m) = i.a.iter().find(|a| a.starts_with('[')) { let b = m[1..].split([',', ']']).next().unwrap()[1..].to_string(); if i.a.iter().filter(|a| !a.starts_with('[')).any(|a| a.len() > 1 && a[1..] == b && a.starts_with(['x', 'w'])) { continue } if m.matches(&format!("{b}")).count() > 1 && m.contains(&format!(", x{b}")) { continue } }
        let v = by.entry(shape(&i)).or_default();
        if v.len() < per && seen.insert(i.raw) { v.push(i) }
    }
    let mut c = String::from("#include \"../runtime/rt.h\"\n#include <stdio.h>\n#include <stdlib.h>\nu64 IMG;\nvoid rt_trap(C*c,u64 a,const char*w){abort();}\n");
    let (mut table, mut bad, mut n) = (String::new(), vec![], 0);
    let load: String = (0..28).filter(|k| *k != 18).map(|k| format!("u64 x{k}=c->x[{k}];")).chain((0..32).map(|k| format!("V v{k}=c->v[{k}];"))).collect();
    let save: String = (0..28).filter(|k| *k != 18).map(|k| format!("c->x[{k}]=x{k};")).chain((0..32).map(|k| format!("c->v[{k}]=v{k};"))).collect();
    writeln!(c, "#define LOADALL {load}\n#define SAVEALL {save}").unwrap();
    for (s, list) in &by {
        for i in list {
            let mut fl = Fl::Mat;
            match translate(i, &mut fl) {
                Ok(e) => {
                    let e = e + materialize(&fl);
                    let (mut mem, mut idx) = (-1i32, -1i32);
                    if let Some(m) = i.a.iter().find(|a| a.starts_with('[')) { let p = split_args(m.trim_end_matches('!').trim_matches(['[', ']'])); mem = rn(&p[0]) as i32; if p.len() > 1 && !p[1].starts_with('#') { idx = rn(&p[1]) as i32 } }
                    writeln!(c, "static void t{n}(C*c){{LOADALL u32 N=c->n,Z=c->z,CF=c->c,O=c->o;u64 FA=0,FB=0;double DA=0,DB=0;float SA=0,SB=0;(void)FA;(void)FB;(void)DA;(void)DB;(void)SA;(void)SB;{e}SAVEALL c->n=N;c->z=Z;c->c=CF;c->o=O;}}").unwrap();
                    writeln!(table, "{{t{n},{:#x}u,{mem},{idx},\"{} {}\"}},", i.raw, i.op, i.a.join(", ")).unwrap();
                    n += 1;
                }
                Err(e) => bad.push(format!("{s}: {e}")),
            }
        }
    }
    writeln!(c, "static struct {{void(*f)(C*);u32 raw;int mem,idx;const char*t;}} T[]={{\n{table}}};").unwrap();
    c += include_str!("insntest_main.c");
    std::fs::create_dir_all("build").unwrap();
    std::fs::write("build/insntest.c", c).unwrap();
    println!("{} shapes, {n} tests, {} not translated", by.len(), bad.len());
    for b in bad { println!("  {b}") }
}
