use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct Segment {
    pub name: String,
    pub vmaddr: u64,
    pub vmsize: u64,
    pub fileoff: u64,
    pub filesize: u64,
    pub initprot: u32,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone)]
pub struct Section {
    pub sectname: String,
    pub segname: String,
    pub addr: u64,
    pub size: u64,
    pub offset: u32,
    pub flags: u32,
}

#[derive(Debug, Clone)]
pub struct Bind {
    pub addr: u64,
    pub sym: String,
    pub addend: i64,
    pub kind: &'static str,
}

#[derive(Debug)]
pub struct MachO<'a> {
    pub data: &'a [u8],
    pub segments: Vec<Segment>,
    pub main_entry: u64,
    pub rebase_addrs: Vec<u64>,
    pub binds: Vec<Bind>,
    pub stubs: BTreeMap<u64, String>,
    pub objc_stubs: BTreeMap<u64, String>,
    pub mod_init_funcs: Vec<u64>,
    pub unwind_funcs: Vec<u64>,
    pub text_addr: u64,
    pub text_size: u64,
    pub text_off: usize,
}

fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

fn rd_u16(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([d[o], d[o + 1]])
}
fn rd_u32(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}
fn rd_u64(d: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(d[o..o + 8].try_into().unwrap())
}

fn read_uleb128(d: &[u8], p: &mut usize) -> u64 {
    let mut res = 0u64;
    let mut shift = 0;
    loop {
        let byte = d[*p];
        *p += 1;
        res |= ((byte & 0x7f) as u64) << shift;
        if (byte & 0x80) == 0 {
            break;
        }
        shift += 7;
    }
    res
}

fn read_sleb128(d: &[u8], p: &mut usize) -> i64 {
    let mut res = 0i64;
    let mut shift = 0;
    let mut byte;
    loop {
        byte = d[*p];
        *p += 1;
        res |= ((byte & 0x7f) as i64) << shift;
        shift += 7;
        if (byte & 0x80) == 0 {
            break;
        }
    }
    if shift < 64 && (byte & 0x40) != 0 {
        res |= !0i64 << shift;
    }
    res
}

impl<'a> MachO<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, String> {
        let magic = rd_u32(data, 0);
        if magic != 0xfeedfacf {
            return Err(format!("not a 64-bit little-endian Mach-O: {magic:#x}"));
        }
        let ncmds = rd_u32(data, 16) as usize;
        let mut segments = Vec::new();
        let mut dyld_info = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
        let mut main_off = 0u64;
        let mut off = 32usize;

        for _ in 0..ncmds {
            let cmd = rd_u32(data, off);
            let cmdsize = rd_u32(data, off + 4) as usize;
            match cmd {
                0x19 => {
                    // LC_SEGMENT_64
                    let name = cstr(&data[off + 8..off + 24]);
                    let vmaddr = rd_u64(data, off + 24);
                    let vmsize = rd_u64(data, off + 32);
                    let fileoff = rd_u64(data, off + 40);
                    let filesize = rd_u64(data, off + 48);
                    let initprot = rd_u32(data, off + 60);
                    let nsects = rd_u32(data, off + 64) as usize;
                    let mut sections = Vec::with_capacity(nsects);
                    let mut soff = off + 72;
                    for _ in 0..nsects {
                        let sectname = cstr(&data[soff..soff + 16]);
                        let segname = cstr(&data[soff + 16..soff + 32]);
                        let addr = rd_u64(data, soff + 32);
                        let size = rd_u64(data, soff + 40);
                        let offset = rd_u32(data, soff + 48);
                        let flags = rd_u32(data, soff + 64);
                        sections.push(Section { sectname, segname, addr, size, offset, flags });
                        soff += 80;
                    }
                    segments.push(Segment { name, vmaddr, vmsize, fileoff, filesize, initprot, sections });
                }
                0x22 | 0x80000022 => {
                    // LC_DYLD_INFO / LC_DYLD_INFO_ONLY
                    dyld_info = (
                        rd_u32(data, off + 8) as usize,
                        rd_u32(data, off + 12) as usize,
                        rd_u32(data, off + 16) as usize,
                        rd_u32(data, off + 20) as usize,
                        rd_u32(data, off + 24) as usize,
                        rd_u32(data, off + 28) as usize,
                        rd_u32(data, off + 32) as usize,
                        rd_u32(data, off + 36) as usize,
                    );
                }
                0x80000028 => {
                    // LC_MAIN
                    main_off = rd_u64(data, off + 8);
                }
                _ => {}
            }
            off += cmdsize;
        }

        let text_vmaddr = segments.iter().find(|s| s.name == "__TEXT").ok_or("no __TEXT")?.vmaddr;
        let main_entry = text_vmaddr + main_off;

        let rebase_addrs = parse_rebase(data, &segments, dyld_info.0, dyld_info.1);
        let mut binds = Vec::new();
        parse_bind(data, &segments, dyld_info.2, dyld_info.3, "bind", &mut binds);
        parse_bind(data, &segments, dyld_info.4, dyld_info.5, "weak", &mut binds);
        parse_lazy_bind(data, &segments, dyld_info.6, dyld_info.7, &mut binds);

        let mut bind_map: BTreeMap<u64, String> = BTreeMap::new();
        for b in &binds {
            bind_map.insert(b.addr, b.sym.clone());
        }

        let mut m = Self {
            data,
            segments,
            main_entry,
            rebase_addrs,
            binds,
            stubs: BTreeMap::new(),
            objc_stubs: BTreeMap::new(),
            mod_init_funcs: Vec::new(),
            unwind_funcs: Vec::new(),
            text_addr: 0,
            text_size: 0,
            text_off: 0,
        };

        if let Some(sec) = m.find_section("__TEXT", "__text").cloned() {
            m.text_addr = sec.addr;
            m.text_size = sec.size;
            m.text_off = sec.offset as usize;
        }

        // Parse __stubs: each 12-byte stub is adrp x16, page; ldr x16, [x16, #off]; br x16
        if let Some(sec) = m.find_section("__TEXT", "__stubs").cloned() {
            let n = (sec.size / 12) as usize;
            for i in 0..n {
                let va = sec.addr + (i as u64) * 12;
                let fo = sec.offset as usize + i * 12;
                let i0 = rd_u32(data, fo);
                let i1 = rd_u32(data, fo + 4);
                let i2 = rd_u32(data, fo + 8);
                if (i0 & 0x9f00_0000) == 0x9000_0000 && (i1 & 0xffc0_0000) == 0xf940_0000 && i2 == 0xd61f_0200 {
                    let immlo = ((i0 >> 29) & 3) as i64;
                    let immhi = ((i0 >> 5) & 0x7ffff) as i64;
                    let imm = ((immhi << 2) | immlo) << 12;
                    let imm = (imm << 31) >> 31; // sign-extend 33 bits
                    let page = ((va as i64 & !0xfff) + imm) as u64;
                    let loff = (((i1 >> 10) & 0xfff) as u64) * 8;
                    let ptr_va = page + loff;
                    if let Some(sym) = bind_map.get(&ptr_va) {
                        m.stubs.insert(va, sym.clone());
                    }
                }
            }
        }

        // Parse __objc_stubs: adrp x1, selref_page; ldr x1, [x1, #off]; adrp x16, got_page; ldr x16, [x16, #off]; br x16
        if let Some(sec) = m.find_section("__TEXT", "__objc_stubs").cloned() {
            let stride = 32usize;
            let n = (sec.size as usize) / stride;
            for i in 0..n {
                let va = sec.addr + (i * stride) as u64;
                let fo = sec.offset as usize + i * stride;
                if fo + 16 > data.len() { break; }
                let i0 = rd_u32(data, fo);
                let i1 = rd_u32(data, fo + 4);
                if (i0 & 0x9f00_0000) == 0x9000_0000 && (i1 & 0xffc0_0000) == 0xf940_0000 {
                    let immlo = ((i0 >> 29) & 3) as i64;
                    let immhi = ((i0 >> 5) & 0x7ffff) as i64;
                    let imm = ((immhi << 2) | immlo) << 12;
                    let imm = (imm << 31) >> 31;
                    let page = ((va as i64 & !0xfff) + imm) as u64;
                    let loff = (((i1 >> 10) & 0xfff) as u64) * 8;
                    let selref_va = page + loff;
                    if let Some(sel_ptr) = m.read_u64_va(selref_va) {
                        let sel_name = m.read_cstr_va(sel_ptr);
                        m.objc_stubs.insert(va, sel_name);
                    }
                }
            }
        }

        // __mod_init_func
        if let Some(sec) = m.find_section("__DATA_CONST", "__mod_init_func").cloned() {
            let n = (sec.size / 8) as usize;
            for i in 0..n {
                m.mod_init_funcs.push(rd_u64(data, sec.offset as usize + i * 8));
            }
        }

        // __unwind_info exact function entries
        if let Some(sec) = m.find_section("__TEXT", "__unwind_info").cloned() {
            let base = sec.offset as usize;
            let idx_off = rd_u32(data, base + 20) as usize;
            let idx_cnt = rd_u32(data, base + 24) as usize;
            let mut set = BTreeSet::new();
            for i in 0..idx_cnt.saturating_sub(1) {
                let sl_off = rd_u32(data, base + idx_off + i * 12 + 4) as usize;
                let sl_base = base + sl_off;
                let kind = rd_u32(data, sl_base);
                match kind {
                    2 => {
                        let entry_off = rd_u16(data, sl_base + 4) as usize;
                        let count = rd_u16(data, sl_base + 6) as usize;
                        for j in 0..count {
                            let func_off = rd_u32(data, sl_base + entry_off + j * 8) as u64;
                            set.insert(text_vmaddr + func_off);
                        }
                    }
                    3 => {
                        let first_func = rd_u32(data, base + idx_off + i * 12) as u64;
                        let entry_off = rd_u16(data, sl_base + 4) as usize;
                        let count = rd_u16(data, sl_base + 6) as usize;
                        for j in 0..count {
                            let raw = rd_u32(data, sl_base + entry_off + j * 4) as u64;
                            let func_off = first_func + (raw & 0x00ff_ffff);
                            set.insert(text_vmaddr + func_off);
                        }
                    }
                    _ => {}
                }
            }
            m.unwind_funcs = set.into_iter().collect();
        }

        Ok(m)
    }

    pub fn find_section(&self, seg: &str, sect: &str) -> Option<&Section> {
        self.segments
            .iter()
            .find(|s| s.name == seg)
            .and_then(|s| s.sections.iter().find(|sc| sc.sectname == sect))
    }

    pub fn va_to_off(&self, va: u64) -> Option<usize> {
        for s in &self.segments {
            if s.filesize > 0 && va >= s.vmaddr && va < s.vmaddr + s.filesize {
                return Some((s.fileoff + (va - s.vmaddr)) as usize);
            }
        }
        None
    }

    pub fn read_u32_va(&self, va: u64) -> Option<u32> {
        let o = self.va_to_off(va)?;
        if o + 4 > self.data.len() { return None; }
        Some(rd_u32(self.data, o))
    }

    pub fn read_u64_va(&self, va: u64) -> Option<u64> {
        let o = self.va_to_off(va)?;
        if o + 8 > self.data.len() { return None; }
        Some(rd_u64(self.data, o))
    }

    pub fn read_cstr_va(&self, va: u64) -> String {
        let Some(o) = self.va_to_off(va) else { return String::new() };
        cstr(&self.data[o..])
    }

    pub fn parse_objc_selrefs(&self) -> Vec<(u64, String)> {
        let mut out = Vec::new();
        if let Some(sec) = self.find_section("__DATA", "__objc_selrefs") {
            let n = (sec.size / 8) as usize;
            for i in 0..n {
                let va = sec.addr + (i as u64) * 8;
                if let Some(ptr) = self.read_u64_va(va) {
                    out.push((va, self.read_cstr_va(ptr)));
                }
            }
        }
        out
    }
}

fn seg_va(segs: &[Segment], seg_idx: usize, seg_off: u64) -> u64 {
    segs.get(seg_idx).map(|s| s.vmaddr + seg_off).unwrap_or(0)
}

fn parse_rebase(data: &[u8], segs: &[Segment], off: usize, size: usize) -> Vec<u64> {
    let mut out = Vec::new();
    let end = off + size;
    let mut p = off;
    let mut seg_idx = 0usize;
    let mut seg_off = 0u64;
    let mut rtype = 0u8;
    while p < end {
        let byte = data[p];
        p += 1;
        let op = byte & 0xf0;
        let imm = byte & 0x0f;
        match op {
            0x00 => break, // DONE
            0x10 => rtype = imm, // SET_TYPE_IMM
            0x20 => { seg_idx = imm as usize; seg_off = read_uleb128(data, &mut p); }
            0x30 => seg_off = seg_off.wrapping_add(read_uleb128(data, &mut p)),
            0x40 => seg_off = seg_off.wrapping_add((imm as u64) * 8),
            0x60 => { // DO_REBASE_ULEB_TIMES
                let count = read_uleb128(data, &mut p);
                for _ in 0..count {
                    if rtype == 1 { out.push(seg_va(segs, seg_idx, seg_off)); }
                    seg_off += 8;
                }
            }
            0x50 => { // DO_REBASE_IMM_TIMES
                let count = imm as u64;
                for _ in 0..count {
                    if rtype == 1 { out.push(seg_va(segs, seg_idx, seg_off)); }
                    seg_off += 8;
                }
            }
            0x70 => {
                let skip = read_uleb128(data, &mut p);
                if rtype == 1 { out.push(seg_va(segs, seg_idx, seg_off)); }
                seg_off += 8 + skip;
            }
            0x80 => {
                let count = read_uleb128(data, &mut p);
                let skip = read_uleb128(data, &mut p);
                for _ in 0..count {
                    if rtype == 1 { out.push(seg_va(segs, seg_idx, seg_off)); }
                    seg_off += 8 + skip;
                }
            }
            _ => {}
        }
    }
    out
}

fn parse_bind(data: &[u8], segs: &[Segment], off: usize, size: usize, kind: &'static str, out: &mut Vec<Bind>) {
    let end = off + size;
    let mut p = off;
    let mut seg_idx = 0usize;
    let mut seg_off = 0u64;
    let mut sym = String::new();
    let mut addend = 0i64;
    let mut btype = 1u8;
    while p < end {
        let byte = data[p];
        p += 1;
        let op = byte & 0xf0;
        let imm = byte & 0x0f;
        match op {
            0x00 => break,
            0x10 | 0x30 => {} // SET_DYLIB_ORDINAL_IMM / SET_DYLIB_SPECIAL_IMM
            0x20 => { let _ = read_uleb128(data, &mut p); } // SET_DYLIB_ORDINAL_ULEB
            0x40 => {
                let s = p;
                while data[p] != 0 { p += 1; }
                sym = String::from_utf8_lossy(&data[s..p]).into_owned();
                p += 1;
            }
            0x50 => btype = imm,
            0x60 => addend = read_sleb128(data, &mut p),
            0x70 => { seg_idx = imm as usize; seg_off = read_uleb128(data, &mut p); }
            0x80 => seg_off = seg_off.wrapping_add(read_uleb128(data, &mut p)),
            0x90 => {
                if btype == 1 { out.push(Bind { addr: seg_va(segs, seg_idx, seg_off), sym: sym.clone(), addend, kind }); }
                seg_off += 8;
            }
            0xa0 => {
                let skip = read_uleb128(data, &mut p);
                if btype == 1 { out.push(Bind { addr: seg_va(segs, seg_idx, seg_off), sym: sym.clone(), addend, kind }); }
                seg_off += 8 + skip;
            }
            0xb0 => {
                if btype == 1 { out.push(Bind { addr: seg_va(segs, seg_idx, seg_off), sym: sym.clone(), addend, kind }); }
                seg_off += 8 + (imm as u64) * 8;
            }
            0xc0 => {
                let count = read_uleb128(data, &mut p);
                let skip = read_uleb128(data, &mut p);
                for _ in 0..count {
                    if btype == 1 { out.push(Bind { addr: seg_va(segs, seg_idx, seg_off), sym: sym.clone(), addend, kind }); }
                    seg_off += 8 + skip;
                }
            }
            _ => {}
        }
    }
}

fn parse_lazy_bind(data: &[u8], segs: &[Segment], off: usize, size: usize, out: &mut Vec<Bind>) {
    let end = off + size;
    let mut p = off;
    let mut seg_idx = 0usize;
    let mut seg_off = 0u64;
    let mut sym = String::new();
    let mut addend = 0i64;
    while p < end {
        let byte = data[p];
        p += 1;
        let op = byte & 0xf0;
        let imm = byte & 0x0f;
        match op {
            0x00 => { sym.clear(); addend = 0; }
            0x10 | 0x30 => {} // IMM / SPECIAL_IMM (no payload)
            0x20 => { let _ = read_uleb128(data, &mut p); } // ULEB
            0x40 => {
                let s = p;
                while data[p] != 0 { p += 1; }
                sym = String::from_utf8_lossy(&data[s..p]).into_owned();
                p += 1;
            }
            0x50 => {}
            0x60 => addend = read_sleb128(data, &mut p),
            0x70 => { seg_idx = imm as usize; seg_off = read_uleb128(data, &mut p); }
            0x80 => seg_off = seg_off.wrapping_add(read_uleb128(data, &mut p)),
            0x90 => {
                out.push(Bind { addr: seg_va(segs, seg_idx, seg_off), sym: sym.clone(), addend, kind: "lazy" });
                seg_off += 8;
            }
            _ => {}
        }
    }
}
