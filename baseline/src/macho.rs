//! Direct Mach-O executable writer for arm64 macOS: chained fixups and an ad-hoc signature, no linker.
//!
//! File layout: `__TEXT` (header, load commands, code), `__DATA_CONST` (import pointers, rodata),
//! `__DATA` (mutable statics), `__LINKEDIT` (fixups, symbols, signature).
use crate::arm64::adrp;
use crate::codegen::{CodeGen, FixTarget};
use crate::ir::DataSection;
use crate::sha256::{hash, hash_pages};
use crate::util::align_up;

const PAGE: u64 = 0x4000;
const BASE: u64 = 0x1_0000_0000;
/// Space reserved for the header and load commands, in words.
pub const HEADER_WORDS: usize = 256;
const IDENT: &[u8] = b"minibase.out\0\0\0\0";

#[derive(Default)]
struct Bytes(Vec<u8>);
impl Bytes {
    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    fn u32s(&mut self, vs: &[u32]) {
        vs.iter().for_each(|&v| self.u32(v));
    }
    fn u64s(&mut self, vs: &[u64]) {
        vs.iter().for_each(|&v| self.0.extend(v.to_le_bytes()));
    }
    fn be32s(&mut self, vs: &[u32]) {
        vs.iter().for_each(|&v| self.0.extend(v.to_be_bytes()));
    }
    fn name16(&mut self, s: &str) {
        let mut b = [0; 16];
        b[..s.len()].copy_from_slice(s.as_bytes());
        self.0.extend(b);
    }
    fn align(&mut self, a: usize) {
        self.0.resize(self.0.len().next_multiple_of(a), 0);
    }
    fn len(&self) -> u32 {
        self.0.len() as u32
    }
}

struct Segment {
    name: &'static str,
    section: &'static str,
    /// Offset from the image base, and in the file.
    off: u64,
    file_size: u64,
    vm_size: u64,
    /// Offsets of pointers within the segment, ascending.
    pointers: Vec<u32>,
}

/// Stores the fixup chain through the pointers of a segment. Before this, each pointer slot holds its target
/// (an offset from the image base) or, with the top bit set, an import index.
fn link_chain(bytes: &mut [u8], pointers: &[u32]) {
    for (i, &at) in pointers.iter().enumerate() {
        let next = match pointers.get(i + 1) {
            Some(&n) if n as u64 / PAGE == at as u64 / PAGE => (n - at) as u64 / 4,
            _ => 0,
        };
        let slot = &mut bytes[at as usize..at as usize + 8];
        let v = u64::from_le_bytes((&*slot).try_into().unwrap()) | next << 51;
        slot.copy_from_slice(&v.to_le_bytes());
    }
}

fn chained_fixups(le: &mut Bytes, segments: &[Segment], imports: &[&str]) {
    // starts_in_image: __PAGEZERO, __TEXT, data segments, __LINKEDIT.
    let mut starts = Bytes::default();
    let seg_count = segments.len() + 3;
    let head = (4 + 4 * seg_count).next_multiple_of(8);
    let mut offsets = vec![0u32; seg_count];
    for (i, s) in segments.iter().enumerate().filter(|(_, s)| !s.pointers.is_empty()) {
        offsets[i + 2] = head as u32 + starts.len();
        let pages = s.file_size / PAGE;
        starts.u32(22 + 2 * pages as u32);
        starts.u16(PAGE as u16);
        starts.u16(6); // DYLD_CHAINED_PTR_64_OFFSET
        starts.u64s(&[s.off]);
        starts.u32(0);
        starts.u16(pages as u16);
        let mut first = vec![0xFFFFu16; pages as usize];
        for &p in s.pointers.iter().rev() {
            first[(p as u64 / PAGE) as usize] = (p as u64 % PAGE) as u16;
        }
        first.into_iter().for_each(|p| starts.u16(p));
        starts.align(8);
    }
    let starts_off = 32;
    let imports_off = starts_off + head as u32 + starts.len();
    let symbols_off = imports_off + 4 * imports.len() as u32;
    le.u32s(&[0, starts_off, imports_off, symbols_off, imports.len() as u32, 1, 0, 0]);
    le.u32(seg_count as u32);
    le.u32s(&offsets);
    le.align(8);
    le.0.extend(starts.0);
    let mut name_off = 1;
    for n in imports {
        le.u32(1 | name_off << 9); // from the first dylib
        name_off += n.len() as u32 + 2;
    }
    le.0.push(0);
    for n in imports {
        le.0.extend(format!("_{n}\0").bytes());
    }
    le.align(8);
}

/// Completes the executable in place in the code buffer, and returns it.
pub fn link(gen: CodeGen, rodata: DataSection, data: DataSection, imports: &[&str], entry: u32) -> Vec<u32> {
    let CodeGen { code: mut out, fixups, .. } = gen;
    let code_end = out.len() as u64 * 4;

    // ---- addresses ----
    let text_size = align_up(code_end, PAGE);
    let rodata_off = align_up(8 * imports.len() as u64, 16);
    let ro_len = align_up(rodata_off + rodata.bytes.len() as u64, 16);
    let ro_size = align_up(ro_len, PAGE);
    let mut pointers: Vec<u32> = (0..imports.len() as u32).map(|i| i * 8).collect();
    pointers.extend(sorted(&rodata.relocs).map(|(at, _)| at + rodata_off as u32));
    let mut segments = vec![Segment {
        name: "__DATA_CONST", section: "__const", off: text_size, file_size: ro_size, vm_size: ro_size, pointers,
    }];
    let data_off = text_size + ro_size;
    let data_file = align_up(data.bytes.len() as u64, PAGE);
    let data_vm = align_up(data.bytes.len() as u64 + data.zeroed as u64, PAGE);
    if data_vm > 0 {
        let pointers = sorted(&data.relocs).map(|(at, _)| at).collect();
        segments.push(Segment {
            name: "__DATA", section: "__data", off: data_off, file_size: data_file, vm_size: data_vm, pointers,
        });
    }

    // ---- code fixups ----
    for f in &fixups {
        let site = f.site as usize;
        let target = match f.target {
            FixTarget::Rodata(off) => text_size + rodata_off + off as u64,
            FixTarget::Data(off) => data_off + off as u64,
            FixTarget::Got(i) => text_size + 8 * i as u64,
            FixTarget::Code(w) => w as u64 * 4,
        };
        let pages = (target >> 12) as i64 - (site as i64 * 4 >> 12);
        let low = (target & 0xFFF) as u32;
        out[site] = adrp(out[site] & 31, pages);
        out[site + 1] |= if let FixTarget::Got(_) = f.target { low / 8 } else { low } << 10;
    }

    // ---- data ----
    out.resize(text_size as usize / 4, 0);
    let mut ro = Bytes(Vec::with_capacity(ro_size as usize));
    (0..imports.len() as u64).for_each(|i| ro.u64s(&[1 << 63 | i]));
    ro.align(16);
    ro.0.extend_from_slice(&rodata.bytes);
    ro.0.resize(ro_size as usize, 0);
    let mut rw = data.bytes;
    rw.resize(data_file as usize, 0);
    for (bytes, start, relocs) in [(&mut ro.0, rodata_off, &rodata.relocs), (&mut rw, 0, &data.relocs)] {
        for &(at, target) in relocs {
            let at = start as usize + at as usize;
            let target = text_size + rodata_off + target as u64;
            bytes[at..at + 8].copy_from_slice(&target.to_le_bytes());
        }
    }
    link_chain(&mut ro.0, &segments[0].pointers);
    append(&mut out, &ro.0);
    if let Some(s) = segments.get(1) {
        link_chain(&mut rw, &s.pointers);
        append(&mut out, &rw);
    }

    // ---- linkedit ----
    let le_off = out.len() as u64 * 4;
    let le_vm = segments.last().map(|s| s.off + s.vm_size).unwrap();
    let mut le = Bytes::default();
    chained_fixups(&mut le, &segments, imports);
    let fixups_size = le.len();
    let symoff = le.len();
    let mut strings = b"\0_main\0".to_vec();
    le.u32s(&[1, 0x010F]); // _main: N_SECT | N_EXT, section 1
    le.u64s(&[BASE + entry as u64 * 4]);
    for n in imports {
        le.u32s(&[strings.len() as u32, 0x0100_0001]); // N_UNDF | N_EXT, dylib 1
        le.u64s(&[0]);
        strings.extend(format!("_{n}\0").bytes());
    }
    let stroff = le.len();
    le.0.extend(strings);
    le.align(16);
    let sig_off = le_off + le.len() as u64;
    let hashes = sig_off.div_ceil(PAGE);
    let sig_size = 20 + 88 + IDENT.len() as u64 + 32 * hashes;
    let le_size = le.len() as u64 + sig_size;

    // ---- header ----
    let mut h = Bytes::default();
    let dataseg = 72 + 80;
    let ncmds = 13 + segments.len() as u32 - 1;
    let sizeofcmds = 72 + dataseg + dataseg * segments.len() as u32 + 72 + 16 + 32 + 24 + 56 + 24 + 80 + 24 + 24 + 16;
    h.u32s(&[0xFEED_FACF, 0x0100_000C, 0, 2, ncmds, sizeofcmds, 0x0020_0085, 0]);
    let segment = |h: &mut Bytes, name: &str, vm: [u64; 4], prot: u32, sections: u32, flags: u32| {
        h.u32s(&[0x19, 72 + 80 * sections]);
        h.name16(name);
        h.u64s(&vm);
        h.u32s(&[prot, prot, sections, flags]);
    };
    let section = |h: &mut Bytes, name: &str, seg: &str, off: u64, size: u64, align: u32, flags: u32| {
        h.name16(name);
        h.name16(seg);
        h.u64s(&[BASE + off, size]);
        h.u32s(&[off as u32, align, 0, 0, flags, 0, 0, 0]);
    };
    segment(&mut h, "__PAGEZERO", [0, BASE, 0, 0], 0, 0, 0);
    segment(&mut h, "__TEXT", [BASE, text_size, 0, text_size], 5, 1, 0);
    let code_off = HEADER_WORDS as u64 * 4;
    section(&mut h, "__text", "__TEXT", code_off, code_end - code_off, 2, 0x8000_0400);
    for s in &segments {
        let read_only = s.name == "__DATA_CONST";
        segment(&mut h, s.name, [BASE + s.off, s.vm_size, s.off, s.file_size], 3, 1, if read_only { 0x10 } else { 0 });
        if s.file_size == 0 {
            // S_ZEROFILL sections have no file offset.
            h.name16("__bss");
            h.name16(s.name);
            h.u64s(&[BASE + s.off, s.vm_size]);
            h.u32s(&[0, 4, 0, 0, 1, 0, 0, 0]);
        } else {
            section(&mut h, s.section, s.name, s.off, s.file_size, 4, 0);
        }
    }
    segment(&mut h, "__LINKEDIT", [BASE + le_vm, align_up(le_size, PAGE), le_off, le_size], 1, 0, 0);
    let le32 = le_off as u32;
    h.u32s(&[0x8000_0034, 16, le32, fixups_size]);
    h.u32s(&[0xE, 32, 12]);
    h.0.extend(b"/usr/lib/dyld\0\0\0\0\0\0\0");
    h.u32s(&[0x8000_0028, 24]);
    h.u64s(&[entry as u64 * 4, 0]);
    h.u32s(&[0xC, 56, 24, 2, 0x1_0000, 0x1_0000]);
    h.0.extend(b"/usr/lib/libSystem.B.dylib\0\0\0\0\0\0");
    let undefs = imports.len() as u32;
    h.u32s(&[2, 24, le32 + symoff, 1 + undefs, le32 + stroff, sig_off as u32 - le32 - stroff]);
    h.u32s(&[0xB, 80, 0, 0, 0, 1, 1, undefs, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    h.u32s(&[0x1B, 24]);
    let uuid_word = h.0.len() / 4;
    h.u64s(&[0, 0]);
    h.u32s(&[0x32, 24, 1, 11 << 16, 11 << 16, 0]);
    h.u32s(&[0x1D, 16, sig_off as u32, sig_size as u32]);
    assert_eq!(h.len(), 32 + sizeofcmds);
    assert!(h.0.len() <= HEADER_WORDS * 4);
    for (w, b) in out.iter_mut().zip(h.0.chunks_exact(4)) {
        *w = u32::from_le_bytes(b.try_into().unwrap());
    }
    append(&mut out, &le.0);

    // ---- signature ----
    let mut pages = hash_pages(as_bytes(&out), PAGE as usize);
    // The UUID is a digest of the contents; only the first page has to be hashed again.
    let uuid = hash(pages.as_flattened());
    for i in 0..4 {
        out[uuid_word + i] = u32::from_le_bytes(uuid[i * 4..i * 4 + 4].try_into().unwrap());
    }
    pages[0] = hash(&as_bytes(&out)[..PAGE as usize]);
    let mut sig = Bytes::default();
    let ident_end = 88 + IDENT.len() as u32;
    sig.be32s(&[0xFADE_0CC0, sig_size as u32, 1, 0, 20]);
    sig.be32s(&[0xFADE_0C02, sig_size as u32 - 20, 0x20400, 0x20002, ident_end, 88, 0, hashes as u32, sig_off as u32]);
    sig.0.extend([32, 2, 0, 14]); // hash size, SHA-256, platform, log2(page size)
    sig.be32s(&[0, 0, 0, 0, 0, 0, 0, 0, 0, text_size as u32, 0, 1]);
    sig.0.extend(IDENT);
    sig.0.extend(pages.as_flattened());
    assert_eq!(sig.0.len() as u64, sig_size);
    append(&mut out, &sig.0);
    out
}

fn sorted(relocs: &[(u32, u32)]) -> impl Iterator<Item = (u32, u32)> {
    let mut v = relocs.to_vec();
    v.sort_unstable();
    v.into_iter()
}
/// Appends bytes whose length is a multiple of four.
fn append(out: &mut Vec<u32>, bytes: &[u8]) {
    assert_eq!(bytes.len() % 4, 0);
    out.extend(bytes.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())));
}
pub fn as_bytes(words: &[u32]) -> &[u8] {
    // SAFETY: any initialised u32 slice is a valid byte slice; arm64 is little-endian.
    unsafe { std::slice::from_raw_parts(words.as_ptr().cast(), words.len() * 4) }
}
