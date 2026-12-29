#[path = "../macho.rs"]
#[allow(dead_code)]
mod macho;

use macho::MachO;
use std::collections::BTreeMap;
use std::fs;

fn classify_arm64(insn: u32) -> &'static str {
    let op0 = (insn >> 25) & 0xf;
    match op0 {
        0b1000 | 0b1001 => {
            // Data processing -- immediate
            let op1 = (insn >> 23) & 0x7;
            match op1 {
                0b000 | 0b001 => {
                    if (insn >> 31) != 0 { "adrp" } else { "adr" }
                }
                0b010 | 0b011 => {
                    if (insn & 0x2000_0000) != 0 { "adds/subs_imm" } else { "add/sub_imm" }
                }
                0b100 => "logical_imm",
                0b101 => "mov_wide_imm",
                0b110 => "bitfield",
                0b111 => "extract",
                _ => "dp_imm_other",
            }
        }
        0b1010 | 0b1011 => {
            // Branches, exception generation, system
            if (insn & 0xfc00_0000) == 0x1400_0000 { "b" }
            else if (insn & 0xfc00_0000) == 0x9400_0000 { "bl" }
            else if (insn & 0xff00_0010) == 0x5400_0000 { "b.cond" }
            else if (insn & 0x7e00_0000) == 0x3400_0000 { "cbz/cbnz" }
            else if (insn & 0x7e00_0000) == 0x3600_0000 { "tbz/tbnz" }
            else if (insn & 0xffff_fc1f) == 0xd65f_0000 { "ret" }
            else if (insn & 0xffff_fc1f) == 0xd61f_0000 { "br" }
            else if (insn & 0xffff_fc1f) == 0xd63f_0000 { "blr" }
            else if (insn & 0xffe0_001f) == 0xd420_0000 { "brk" }
            else if (insn & 0xffe0_001f) == 0xd400_0001 { "svc" }
            else if insn == 0xd503_201f { "nop" }
            else if (insn & 0xffff_f01f) == 0xd503_201f { "hint" }
            else if (insn & 0xffff_f000) == 0xd503_3000 { "barrier" }
            else if (insn & 0xfff0_0000) == 0xd530_0000 { "mrs" }
            else if (insn & 0xfff0_0000) == 0xd510_0000 { "msr" }
            else if (insn & 0xffe0_0000) == 0xd500_0000 { "sys" }
            else { "branch_sys_other" }
        }
        0b0100 | 0b0110 | 0b1100 | 0b1110 => {
            // Loads and stores
            let top = (insn >> 24) & 0x3f;
            if (insn & 0x3f00_0000) == 0x0800_0000 { "ldst_excl/acqrel" }
            else if (insn & 0x3b00_0000) == 0x1800_0000 {
                if (insn & 0x0400_0000) != 0 { "ldr_lit_fp" } else { "ldr_lit_gp" }
            }
            else if (insn & 0x3a00_0000) == 0x2800_0000 {
                if (insn & 0x0400_0000) != 0 { "ldp/stp_fp" } else { "ldp/stp_gp" }
            }
            else if (insn & 0x3b00_0000) == 0x3900_0000 {
                if (insn & 0x0400_0000) != 0 { "ldr/str_uimm_fp" } else { "ldr/str_uimm_gp" }
            }
            else if (insn & 0x3b20_0000) == 0x3800_0000 {
                if (insn & 0x0400_0000) != 0 { "ldr/str_unsc_pre_post_fp" } else { "ldr/str_unsc_pre_post_gp" }
            }
            else if (insn & 0x3b20_0c00) == 0x3820_0800 {
                if (insn & 0x0400_0000) != 0 { "ldr/str_regoff_fp" } else { "ldr/str_regoff_gp" }
            }
            else if (insn & 0x3fe0_0c00) == 0x3820_0000 { "atomic_mem" }
            else if (insn & 0xbfe0_0000) == 0x0c00_0000 || (insn & 0xbfe0_0000) == 0x0c80_0000 { "simd_ldst_multi" }
            else if (insn & 0xbf00_0000) == 0x0d00_0000 { "simd_ldst_single" }
            else if top == 0x38 || top == 0x3c { "ldst_38_3c_other" }
            else { "ldst_other" }
        }
        0b0101 | 0b1101 => {
            // Data processing -- register
            let op1 = (insn >> 28) & 1;
            let op2 = (insn >> 21) & 0xf;
            let op3 = (insn >> 10) & 0x3f;
            if op1 == 1 && (op2 & 0b1000) != 0 {
                // 3-source (madd/msub/smaddl/umaddl/smulh/umulh)
                "dp_3src"
            } else if op1 == 1 && op2 == 0b0110 {
                if (insn >> 29) & 1 != 0 { "dp_1src" } else { "dp_2src" }
            } else if op1 == 1 && op2 == 0b0100 {
                "csel/csinc/csinv/csneg"
            } else if op1 == 1 && op2 == 0b0010 {
                "ccmp/ccmn"
            } else if op1 == 1 && op2 == 0b0000 {
                "adc/sbc"
            } else if op1 == 0 && (op2 & 0b1000) == 0 {
                "logical_shifted_reg"
            } else if op1 == 0 && (op2 & 0b1001) == 0b1000 {
                "add/sub_shifted_reg"
            } else if op1 == 0 && (op2 & 0b1001) == 0b1001 {
                "add/sub_ext_reg"
            } else {
                let _ = op3;
                "dp_reg_other"
            }
        }
        0b0111 | 0b1111 => {
            // Data processing -- SIMD and Floating Point
            if (insn & 0x5f20_0000) == 0x1e20_0000 {
                if (insn & 0x00c0_0000) == 0x00c0_0000 { "fp_3src" }
                else if (insn & 0x0020_0c00) == 0x0020_0800 { "fp_2src" }
                else if (insn & 0x0020_0c00) == 0x0020_0c00 { "fp_csel" }
                else if (insn & 0x0020_7c00) == 0x0020_2000 { "fp_cmp" }
                else if (insn & 0x0020_0c00) == 0x0020_0400 { "fp_ccmp" }
                else if (insn & 0x0020_1c00) == 0x0020_1000 { "fp_imm" }
                else if (insn & 0x0020_7c00) == 0x0020_4000 { "fp_1src" }
                else if (insn & 0x0020_0000) == 0x0020_0000 { "fp_cvt_int" }
                else { "fp_scalar_other" }
            } else if (insn & 0x9f20_0000) == 0x0e00_0000 { "simd_misc_or_3same" }
            else if (insn & 0xbf80_0000) == 0x0e00_0000 { "simd_copy" }
            else if (insn & 0x9f80_0000) == 0x0f00_0000 { "simd_mod_imm_or_shift" }
            else if (insn & 0xdf20_0000) == 0x5e00_0000 { "simd_scalar" }
            else if (insn & 0x9e00_0000) == 0x0c00_0000 { "simd_tbl_perm_ext" }
            else { "simd_fp_other" }
        }
        _ => "unclassified",
    }
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| {
        "/Users/mark/.gemini/antigravity/scratch/gd-recomp/work/gd_arm64".into()
    });
    let data = fs::read(&path).expect("read macho");
    let m = MachO::parse(&data).expect("parse macho");

    println!("Segments: {}", m.segments.len());
    for s in &m.segments {
        println!("  {:12} va={:#012x} size={:#10x} fileoff={:#x} prot={}", s.name, s.vmaddr, s.vmsize, s.fileoff, s.initprot);
    }
    println!("LC_MAIN:      {:#x}", m.main_entry);
    println!("mod_init:     {} entries", m.mod_init_funcs.len());
    println!("unwind_funcs: {} entries", m.unwind_funcs.len());
    println!("rebases:      {}", m.rebase_addrs.len());
    println!("binds:        {}", m.binds.len());
    println!("stubs mapped: {}", m.stubs.len());
    println!("objc stubs:   {}", m.objc_stubs.len());
    for (va, sym) in m.stubs.iter().take(5) {
        println!("  stub {:#x} -> {}", va, sym);
    }
    for (va, sel) in m.objc_stubs.iter().take(5) {
        println!("  objc {:#x} -> {}", va, sel);
    }

    let ninsns = (m.text_size / 4) as usize;
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut samples: BTreeMap<&'static str, (u64, u32)> = BTreeMap::new();
    for i in 0..ninsns {
        let off = m.text_off + i * 4;
        let insn = u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]);
        let cat = classify_arm64(insn);
        *counts.entry(cat).or_default() += 1;
        samples.entry(cat).or_insert((m.text_addr + (i as u64) * 4, insn));
    }
    let mut sorted: Vec<_> = counts.into_iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(&a.1));
    println!("\n=== ARM64 __text CENSUS ({} insns) ===", ninsns);
    for (cat, cnt) in sorted {
        let (sva, si) = samples[cat];
        let mark = if cat.contains("other") || cat == "unclassified" { " <-- CHECK" } else { "" };
        println!("  {:26} {:8}  (sample {:#x}: {:#010x}){}", cat, cnt, sva, si, mark);
    }
}
