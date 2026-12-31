//! Object files of C compilers in static libraries (ELF x86-64, Mach-O arm64): which of them a program needs, and their
//! sections and relocations in one form for both. Sections that are not written go behind the code, the others in front
//! of our data. What one of them defines is an import with a place of its own in the program.
use crate::{glob::*, link::align_up};
use std::collections::HashMap;

mod asked;
mod elf;
mod file;
mod load;
mod macho;

pub use asked::Asked;
pub use file::File;

/// Where something is: section and offset, a fn or static of ours (as in `G::exports`), or address 0.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Sec(usize, i64),
    Own(LinkedBits),
    Zero,
}
#[derive(Clone, Copy, Debug)]
pub enum To {
    At(Spot),
    Import(usize),
}
/// S: address of the symbol, A: addend, P: place, G: place of the pointer to the symbol. `Abs`: S + A, 8 bytes; `Rel`:
/// S + A - P, 4 bytes; `Rel8`: 8 bytes; `Got`: G + A - P. The others are those of ARM.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum K {
    Abs,
    Rel,
    Rel8,
    Got,
    Branch,
    Page,
    Off,
    GotPage,
    GotOff,
    // S + A minus the other symbol, in so many bytes
    Diff(To2, u8),

    // of a thread-local variable: its distance from the thread pointer; the load of that from the GOT; a call for its
    // address, or for the start of all
    Tp,
    TpLoad,
    TpCall,
    TpStart,

    // on macOS: the place of its descriptor, for a load from there; how far its first value is behind those of all
    TlvOff,
    TlvAt,
}
/// The symbol that is subtracted: section and offset.
pub type To2 = (usize, i64);
pub struct Rel {
    pub sec: usize,
    pub at: usize,
    pub kind: K,
    pub to: To,
    pub add: i64,
}
struct Sec {
    bytes: &'static [u8],
    size: usize,
    align: usize,
    data: bool,
    at: usize,
    /// If it is part of a list: which, and what comes first in there.
    part: Option<Part>,
}

/// The files of a program together have one of each of these, in the data.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum ListKind {
    /// Fns that the loader calls: before `main`, at the end, before all of the first.
    AtStart,
    AtEnd,
    BeforeAll,
    /// What each thread gets a copy of. Zeros come last.
    Threads,
    /// On macOS the descriptors of that.
    Descriptors,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Part {
    list: ListKind,
    order: u32,
}

/// Where a list is in the data of C libraries. Its size is 0 if there is none.
#[derive(Clone, Copy, Default)]
pub struct Span {
    pub at: usize,
    pub size: usize,
}

/// The object files that a program needs, put together.
#[derive(Default)]
pub struct Objects {
    secs: Vec<Sec>,
    pub rels: Vec<Rel>,
    /// Sizes and alignment of the two parts, and where they are in the image: behind the code, and in the data.
    pub text: usize,
    pub data: usize,
    pub align: usize,
    pub text_at: usize,
    pub data_at: usize,
    /// By `ListKind`.
    lists: [Span; 5],
    /// The size and the alignment of what each thread gets a copy of: of the libraries, and once everything has its
    /// place, of the whole program.
    pub thread_size: usize,
    pub thread_align: usize,
    /// Imports that are in the program.
    pub local: HashMap<usize, Spot>,
}

impl Objects {
    /// Counted from `data_at`.
    pub fn list(&self, kind: ListKind) -> Span {
        self.lists[kind as usize]
    }

    /// Offset in the image of a place in section `s`.
    pub fn at(&self, s: usize, off: i64) -> i64 {
        let x = &self.secs[s];
        (if x.data { self.data_at } else { self.text_at } + x.at) as i64 + off
    }
    /// Is section `s` part of that list?
    fn is_in(&self, s: usize, kind: ListKind) -> bool {
        self.secs[s].part.is_some_and(|part| part.list == kind)
    }
    /// How far the thread-local variable whose first value is at `at` in the image is from the thread pointer.
    fn tp(&self, at: i64) -> i64 {
        let from = self.data_at + self.list(ListKind::Threads).at;
        at - (from + align_up(self.thread_size, self.thread_align)) as i64
    }
    /// Copies the sections into the image and applies all relocations but `Abs`, which are for the loader. `sym`:
    /// address of a symbol, `got`: of the pointer to it.
    pub fn put(
        &self,
        img: crate::memory::Stretch,
        own: &dyn Fn(LinkedBits) -> i64,
        stub: &dyn Fn(usize) -> i64,
        got: &dyn Fn(usize) -> i64,
    ) {
        for (i, s) in self.secs.iter().enumerate() {
            if s.size != 0 {
                let at = self.at(i, 0) as usize;
                img.put(at, &s.bytes);
                img.clear(at + s.bytes.len(), s.size - s.bytes.len());
            }
        }
        for r in &self.rels {
            let p = self.at(r.sec, r.at as i64);
            let s = match r.to {
                To::At(Spot::Sec(s, o)) => self.at(s, o),
                To::At(Spot::Own(f)) => own(f),
                To::At(Spot::Zero) => 0,
                To::Import(i) => stub(i),
            };
            let g = || {
                if let To::Import(i) = r.to {
                    got(i)
                } else {
                    unreachable!()
                }
            };
            let q = p as usize;
            let w = |n: usize, v: i64| {
                if n == 4 && v != v as i32 as i64 {
                    fail(0, "program too large");
                }
                img.put(q, &v.to_le_bytes()[..n]);
            };
            let ins = || img.word(q);
            let page = |t: i64| {
                let d = ((t >> 12) - (p >> 12)) as u32;
                w(4, (ins() & 0x9f00_001f | (d & 3) << 29 | (d >> 2 & 0x7ffff) << 5) as i32 as i64);
            };
            let low = |t: i64| {
                let i = ins();
                let sh = if i & 0x3b00_0000 == 0x3900_0000 {
                    if i & 0x0480_0000 == 0x0480_0000 {
                        4
                    } else {
                        i >> 30
                    }
                } else {
                    0
                };
                w(4, (i & !(0xfff << 10) | (t as u32 & 0xfff) >> sh << 10) as i32 as i64);
            };
            match r.kind {
                K::Abs => {}
                K::Rel => w(4, s + r.add - p),
                K::Rel8 => w(8, s + r.add - p),
                K::Got => w(4, g() + r.add - p),
                K::Branch => {
                    let d = (s + r.add - p) / 4;
                    w(4, (ins() & 0xfc00_0000 | d as u32 & 0x3ff_ffff) as i32 as i64);
                }
                K::Page => page(s + r.add),
                K::Off => low(s + r.add),
                K::GotPage => page(g()),
                K::GotOff => low(g()),
                // ldr x0, [x0, x]: add x0, x0, x
                K::TlvOff => w(4, (0x9100_0000 | ins() & 0x3ff | ((s + r.add) as u32 & 0xfff) << 10) as i32 as i64),
                K::TlvAt => w(8, s + r.add - (self.data_at + self.list(ListKind::Threads).at) as i64),
                _ if !matches!(r.to, To::At(Spot::Sec(s, _)) if self.is_in(s, ListKind::Threads))
                    && r.kind != K::TpStart =>
                {
                    crate::fail::unsupported(0, "unsupported: thread-local data of another library in a C library")
                }
                K::Tp => w(4, self.tp(s) + r.add),
                // mov reg, [x] or add reg, [x], to one with the number itself.
                K::TpLoad => {
                    let b = img.part(q - 3, 3);
                    let op = match b[1] {
                        0x8b => 0xc7,
                        0x03 => 0x81,
                        _ => crate::fail::unsupported(0, "unsupported: an access to thread-local data in a C library"),
                    };
                    img.put(q - 3, &[0x48 | b[0] >> 2 & 1, op, 0xc0 | b[2] >> 3 & 7]);
                    w(4, self.tp(s) + r.add + 4);
                }
                // mov rax, fs:0; lea rax, [rax + x]: in place of `data16 lea rdi, [..]` and a call with prefixes
                K::TpCall => {
                    img.put(q - 4, &[0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0, 0x48, 0x8d, 0x80]);
                    img.put_word(q + 8, (self.tp(s) + r.add + 4) as u32);
                }
                // The same alone, for `lea rdi, [..]` and a call of 5 or 6 bytes
                K::TpStart => {
                    let long = img.byte(q + 4) == 0xff;
                    let code = [0x66, 0x66, 0x66, 0x66, 0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0];
                    img.put(q - 3, &code[!long as usize..]);
                }
                K::Diff((s0, o0), n) => w(n as usize, s + r.add - self.at(s0, o0)),
            }
        }
    }
}
