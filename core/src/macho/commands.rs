//! The load commands, which say what is in the file and what the loader is to do.
use super::BASE;

/// The kinds of load commands, with the names of <mach-o/loader.h>.
pub(super) mod lc {
    pub const SYMTAB: u32 = 2;
    pub const LOAD_DYLIB: u32 = 0xc;
    pub const ID_DYLIB: u32 = 0xd;
    pub const LOAD_DYLINKER: u32 = 0xe;
    pub const SEGMENT_64: u32 = 0x19;
    pub const UUID: u32 = 0x1b;
    pub const CODE_SIGNATURE: u32 = 0x1d;
    pub const BUILD_VERSION: u32 = 0x32;
    /// This bit: a loader that does not know the command must not run the program.
    const REQUIRED: u32 = 0x8000_0000;
    pub const RPATH: u32 = 0x1c | REQUIRED;
    pub const MAIN: u32 = 0x28 | REQUIRED;
    pub const DYLD_CHAINED_FIXUPS: u32 = 0x34 | REQUIRED;
}
/// Size of a segment command, and of each section in it.
const SEGMENT: u32 = 72;
pub(super) const SECTION: u32 = 80;

/// Kinds of sections.
pub(super) mod section {
    pub const REGULAR: u32 = 0;
    pub const INIT_FUNCS: u32 = 9;
    pub const THREAD_DATA: u32 = 0x11;
    pub const THREAD_VARS: u32 = 0x13;
    /// It has instructions, and nothing else.
    pub const CODE: u32 = 0x8000_0400;
    pub const DEBUG: u32 = 0x0200_0000;
}
/// What may be done with the bytes of a segment.
pub(super) const READ: u32 = 1;
pub(super) const READ_WRITE: u32 = 3;
pub(super) const READ_RUN: u32 = 5;

/// Bytes that grow. Numbers are little-endian.
#[derive(Default)]
pub(super) struct Bytes(pub Vec<u8>);

impl Bytes {
    pub fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes())
    }

    pub fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes())
    }

    pub fn u32s(&mut self, l: &[u32]) {
        for v in l {
            self.u32(*v);
        }
    }

    pub fn u64(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes())
    }

    /// A name in a field of 16 bytes.
    pub fn name(&mut self, s: &str) {
        let mut b = [0u8; 16];
        b[..s.len()].copy_from_slice(s.as_bytes());
        self.0.extend(b)
    }
}

/// The load commands, which say what is in the file and what the loader is to do.
#[derive(Default)]
pub(super) struct Commands {
    pub bytes: Bytes,
    pub count: u32,
}

impl Commands {
    pub fn add(&mut self, kind: u32, size: u32) -> &mut Bytes {
        self.count += 1;
        self.bytes.u32s(&[kind, size]);
        &mut self.bytes
    }

    /// One with a text behind the numbers `head`; the first of them is where the text begins.
    pub fn add_text(&mut self, kind: u32, head: &[u32], text: &str) {
        let size = 8 + head.len() * 4 + (text.len() + 1);
        let size = size.next_multiple_of(8);
        let end = self.bytes.0.len() + size;
        let b = self.add(kind, size as u32);
        b.u32s(head);
        b.0.extend(text.as_bytes());
        b.0.resize(end, 0);
    }

    pub fn load_library(&mut self, name: &str) {
        // Behind the place of the name: a time, then the version that it has and the oldest that would do, both 1.0.
        self.add_text(lc::LOAD_DYLIB, &[24, 2, 0x10000, 0x10000], name);
    }

    /// `sections`: how many of them are to follow.
    pub fn segment(&mut self, name: &str, memory: Extent, file: Extent, allowed: u32, sections: u32) {
        let b = self.add(lc::SEGMENT_64, SEGMENT + SECTION * sections);
        b.name(name);
        b.u64(memory.at);
        b.u64(memory.size);
        b.u64(file.at);
        b.u64(file.size);
        // At most, and at first; the sections; no flags.
        b.u32s(&[allowed, allowed, sections, 0]);
    }

    /// `at`: in the file. `align`: the power of two.
    pub fn section(&mut self, name: &str, segment: &str, memory: Extent, at: usize, align: u32, kind: u32) {
        let b = &mut self.bytes;
        b.name(name);
        b.name(segment);
        b.u64(memory.at);
        b.u64(memory.size);
        // Where its relocations are and how many: none, a program has no such.
        b.u32s(&[at as u32, align, 0, 0, kind, 0, 0, 0]);
    }
}

/// So many bytes from there on.
#[derive(Clone, Copy)]
pub(super) struct Extent {
    pub at: u64,
    pub size: u64,
}

/// In the file.
pub(super) fn file(at: usize, size: usize) -> Extent {
    Extent { at: at as u64, size: size as u64 }
}

/// In memory, of what has the offset `at` there.
pub(super) fn memory(at: usize, size: usize) -> Extent {
    Extent { at: BASE + at as u64, size: size as u64 }
}
