//! gd-lifter: work/gd_arm64 + work/dis.txt -> build/gen/*.c
#[allow(dead_code)]
mod insn;
#[path = "hooks.rs"]
mod hooks;
mod lift;
#[allow(dead_code)]
mod macho;
use std::collections::HashMap;

/// "bool PlayerObject::update(float) = win 0x.., m1 0x1234" -> address and name
fn geode_names() -> HashMap<u64, String> {
    let mut out = HashMap::new(); let mut class = String::new();
    for f in ["GeometryDash", "Cocos2d", "Extras"] {
        let path = format!("work/geode/{f}.bro");
        let t = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if f == "Extras" && e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => panic!("missing or unreadable symbol input {path}: {e}"),
        };
        for l in t.lines() {
            let s = l.trim();
            if let Some(c) = s.strip_prefix("class ") { class = c.split([' ', ':', '{']).next().unwrap().to_string(); if let Some(r) = c.strip_prefix("cocos2d::") { class = r.split([' ', ':', '{']).next().unwrap().to_string() } }
            let Some(p) = s.find("m1 0x") else { continue }; let h: String = s[p + 5..].chars().take_while(|c| c.is_ascii_hexdigit()).collect();
            let sig = s.split(" = ").next().unwrap(); let n = sig.split('(').next().unwrap().split_whitespace().last().unwrap_or("?").to_string();
            out.insert(0x1_0000_0000 + u64::from_str_radix(&h, 16).unwrap(), format!("{class}::{n}"));
        }
    }
    for required in ["AppDelegate::get", "AppDelegate::trySaveGame"] {
        assert!(out.values().any(|name| name == required), "work/geode symbol input is missing {required}");
    }
    out
}
fn exports(f: &str) -> Vec<(u64, String)> { std::fs::read_to_string(f).unwrap_or_default().lines().filter_map(|l| { let (a, n) = l.split_once(' ')?; Some((u64::from_str_radix(a, 16).ok()?, n.to_string())) }).collect() }
fn main() {
    let mut game_names = Some(geode_names());
    std::fs::create_dir_all("build/gen").unwrap(); let (mut parts, mut imports, mut ex) = (vec![], vec![], vec![]);
    // libraries first: their start-up code has to run before the game's
    for (file, dis, tag) in [("work/support_arm64", "work/support.dis.txt", "s"), ("work/fmod_arm64", "work/fmod.dis.txt", "m"), ("work/gd_arm64", "work/dis.txt", "")] {
        let data = std::fs::read(file).unwrap_or_else(|_| panic!("{file}: run tools/modules")); let m = macho::MachO::parse(&data).expect("Mach-O"); println!("== {file}");
        let e = exports(&dis.replace("dis.txt", "exports")); let own = if tag.is_empty() { vec![] } else { e.clone() }; let names = if tag.is_empty() { game_names.take().unwrap() } else { e.iter().cloned().collect() }; if !tag.is_empty() { ex.extend(e) }
        let mut l = lift::Lifter::new(&m, &std::fs::read_to_string(dis).expect(dis), names, std::mem::take(&mut imports)); l.run(); let (p, i) = l.emit("build/gen", 12000, tag, &own); parts.push(p); imports = i;
    }
    lift::tables("build/gen", &parts, &imports, &ex);
}
