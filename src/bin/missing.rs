//! Lists instruction shapes in the given listings that insn.rs cannot convert.
#[path = "../insn.rs"]
#[allow(dead_code)]
mod insn;
use std::collections::BTreeMap;
fn main() {
    std::panic::set_hook(Box::new(|_| {})); let mut m: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for f in std::env::args().skip(1) { for l in std::fs::read_to_string(&f).unwrap().lines() { let Some(i) = insn::parse_line(l) else { continue }; let o = i.op.as_str();
        if o == "b" || o.starts_with("b.") || matches!(o, "bl" | "blr" | "br" | "ret" | "brk" | "cbz" | "cbnz" | "tbz" | "tbnz") { continue }
        let j = i.clone(); let r = std::panic::catch_unwind(move || insn::translate(&j, &mut insn::Fl::Mat)); let e = match r { Ok(Ok(_)) => continue, Ok(Err(e)) => e, Err(_) => "panic".into() };
        let k = format!("{o} {}", i.a.iter().map(|a| a.chars().filter(|c| !c.is_ascii_digit()).collect::<String>()).collect::<Vec<_>>().join(",")); let x = m.entry(k).or_insert((0, format!("{:x} {} {}   {e}", i.va, o, i.a.join(", ")))); x.0 += 1; } }
    for (_, (n, e)) in m { println!("{n}x {e}") }
}
