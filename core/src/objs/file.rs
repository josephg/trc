//! An object file as it is read, whatever its format, and the static libraries that have them.
use super::{Sec, K};
use crate::glob::*;

pub type Name = &'static str;

/// How a file defines a symbol.
#[derive(Clone, Copy)]
pub enum Def {
    None {
        weak: bool,
    },
    Sec(usize, i64),
    /// Room for a variable that several files may ask for: there is one.
    Common {
        size: usize,
        align: usize,
    },
    Zero,
}
pub struct Sym {
    pub name: Name,
    pub def: Def,
    pub global: bool,
    pub weak: bool,
}
/// Relocation as read: the symbol by its number, or a section of the file and an offset.
pub enum Raw {
    Sym(usize),
    Sec(usize, i64),
}
/// An object file. Sections that are left out have `None`.
pub struct File {
    pub(super) path: String,
    pub(super) secs: Vec<Option<Sec>>,
    pub(super) syms: Vec<Sym>,
    pub(super) rels: Vec<RawRel>,
}

/// A relocation of a file, with the numbers that its sections have there.
pub struct RawRel {
    pub sec: usize,
    pub at: usize,
    pub kind: K,
    pub to: Raw,
    pub add: i64,
}

impl File {
    /// A pointer in constants is filled in when the program starts.
    pub(super) fn pointers_are_data(&mut self) {
        for r in self.rels.iter().filter(|r| r.kind == K::Abs) {
            self.secs[r.sec].as_mut().unwrap().data = true;
        }
    }

    /// The names that others may use of it.
    pub(super) fn defined(&self) -> impl Iterator<Item = Name> + '_ {
        let is_defined = |s: &&Sym| s.global && !matches!(s.def, Def::None { .. });
        self.syms.iter().filter(is_defined).map(|s| s.name)
    }
}

pub(super) fn n16(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap()) as usize
}
pub(super) fn n32(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize
}
pub(super) fn n64(b: &[u8], at: usize) -> usize {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize
}
pub(super) fn text(b: &'static [u8], at: usize) -> Name {
    std::str::from_utf8(b[at..].split(|c| *c == 0).next().unwrap()).unwrap_or("?")
}
pub(super) fn no(path: &str, m: &str) -> ! {
    crate::fail::unsupported(0, format!("unsupported: {m} in `{path}`"))
}

/// The object files of a static library, by GNU's and BSD's rules for names.
fn members(path: &str) -> Vec<(String, &'static [u8])> {
    let b: &'static [u8] = std::fs::read(path)
        .unwrap_or_else(|e| fail(0, format!("couldn't read `{path}`: {e}")))
        .leak();
    if !b.starts_with(b"!<arch>\n") {
        no(path, "what is no static library");
    }
    let (mut at, mut l) = (8, vec![]);
    while at + 60 <= b.len() {
        let h = &b[at..at + 60];
        let num = |h: &[u8]| {
            std::str::from_utf8(h)
                .ok()
                .and_then(|s| s.trim().parse::<usize>().ok())
                .unwrap_or_else(|| fail(0, format!("`{path}` is damaged")))
        };
        let size = num(&h[48..58]);
        let mut body = b
            .get(at + 60..at + 60 + size)
            .unwrap_or_else(|| fail(0, format!("`{path}` is damaged")));
        at = (at + 60 + size).next_multiple_of(2);
        let mut name = String::from_utf8_lossy(&h[..16]).trim_end().to_string();
        if let Some(n) = name.strip_prefix("#1/") {
            let n = num(n.as_bytes());
            name = String::from_utf8_lossy(&body[..n]).trim_end_matches('\0').into();
            body = &body[n..];
        }
        if matches!(&name[..], "/" | "//" | "/SYM64/") || name.starts_with("__.SYMDEF") || body.len() < 64 {
            continue;
        }
        // Members begin at even places, those of a Mach-O file need more.
        l.push((format!("{path}({})", name.trim_end_matches('/')), body));
    }
    l
}

/// All object files of these libraries.
pub(super) fn read(g: &G, l: &[String]) -> Vec<File> {
    let mac = g.target.os == "macos";
    l.iter()
        .flat_map(|p| members(p))
        .filter(|m| !mac || !m.1.starts_with(b"BC"))
        .map(|(p, b)| {
            if b.starts_with(b"\x7fELF") && !mac {
                super::elf::read(p, b, g.target.os == "freebsd")
            } else if b.starts_with(&0xFEED_FACFu32.to_le_bytes()) && mac {
                super::macho::read(p, b)
            } else {
                no(&p, "an object file of another format")
            }
        })
        .collect()
}
