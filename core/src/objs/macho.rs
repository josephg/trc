//! Object files of Mach-O, for arm64.
use super::file::*;
use super::{ListKind, Part, Sec, K};

/// What the relocations of a section need of it: its address in the file, by which they count, and where they are.
struct Relocs {
    address: usize,
    offset: usize,
    count: usize,
}

pub(super) fn read(path: String, b: &'static [u8]) -> File {
    if n32(b, 0) != 0xFEED_FACF || n32(b, 4) != 0x0100_000C || n32(b, 12) != 1 {
        no(&path, "an object file for another target");
    }
    let mut f = File { path, secs: vec![], syms: vec![], rels: vec![] };
    let mut relocs: Vec<Relocs> = vec![];
    let mut symbols = None;
    let mut at = 32;
    for _ in 0..n32(b, 16) {
        match n32(b, at) {
            // A segment, with its sections.
            0x19 => {
                for i in 0..n32(b, at + 64) {
                    let p = at + 72 + i * 80;
                    relocs.push(Relocs { address: n64(b, p + 32), offset: n32(b, p + 56), count: n32(b, p + 60) });
                    let sec = section(&f.path, b, p);
                    f.secs.push(sec);
                }
            }
            // Where the symbols are, how many, and where their names are.
            2 => symbols = Some((n32(b, at + 8), n32(b, at + 12), n32(b, at + 16))),
            _ => {}
        }
        at += n32(b, at + 4);
    }
    if let Some((from, count, names)) = symbols {
        f.syms = (0..count).map(|i| symbol(b, from + i * 16, names, &relocs)).collect();
    }
    for i in 0..relocs.len() {
        if let Some(bytes) = f.secs[i].as_ref().map(|s| s.bytes) {
            read_relocations(&mut f, b, i, bytes, &relocs);
        }
    }
    f.pointers_are_data();
    f
}

/// The section whose header is at `p`, or `None` if it is left out.
fn section(path: &str, b: &'static [u8], p: usize) -> Option<Sec> {
    let (name, segment, size, offset) = (text16(b, p), text16(b, p + 16), n64(b, p + 40), n32(b, p + 48));
    let kind = n32(b, p + 64) & 255;
    if size == 0 || matches!(segment, "__LD" | "__DWARF" | "__LLVM") || name == "__eh_frame" {
        return None;
    }
    match kind {
        10 | 22 => no(path, "code that runs before `main`"),
        20 | 21 => no(path, "thread-local data"),
        _ => {}
    }
    let is_zero = matches!(kind, 1 | 12 | 18);
    Some(Sec {
        bytes: if is_zero { &[] } else { &b[offset..offset + size] },
        size,
        align: 1 << n32(b, p + 52),
        data: segment != "__TEXT",
        at: 0,
        part: match kind {
            9 => Some(Part { list: ListKind::AtStart, order: 0 }),
            17 | 18 => Some(Part { list: ListKind::Threads, order: is_zero as u32 }),
            19 => Some(Part { list: ListKind::Descriptors, order: 0 }),
            _ => None,
        },
    })
}

/// The symbol at `p`, whose name is in the table at `names`.
fn symbol(b: &'static [u8], p: usize, names: usize, sections: &[Relocs]) -> Sym {
    let (kind, section, about, value) = (b[p + 4], b[p + 5] as usize, n16(b, p + 6), n64(b, p + 8));
    let name = text(b, names + n32(b, p));
    // Those for debuggers count as nothing.
    let for_debuggers = kind & 0xe0 != 0;
    let def = match kind & 14 {
        _ if for_debuggers => Def::Zero,
        0 if value != 0 => Def::Common { size: value, align: 1 << (about >> 8 & 15) },
        0 => Def::None { weak: false },
        14 => Def::Sec(section - 1, value as i64 - sections[section - 1].address as i64),
        _ => Def::Zero,
    };
    Sym {
        name: name.strip_prefix('_').unwrap_or(name),
        def,
        global: !for_debuggers && kind & 1 != 0,
        weak: about & 0x80 != 0 && kind & 14 == 14,
    }
}

/// Those of section `sec`, which has these bytes.
fn read_relocations(f: &mut File, b: &[u8], sec: usize, bytes: &[u8], sections: &[Relocs]) {
    let Relocs { offset, count, .. } = sections[sec];
    // What some say is for the one behind them: what is added, and what is subtracted.
    let (mut add, mut minus) = (0i64, None);
    for p in (offset..offset + count * 8).step_by(8) {
        let (at, w) = (n32(b, p), n32(b, p + 4));
        let (number, len, is_symbol, kind) = (w & 0xff_ffff, w >> 25 & 3, w >> 27 & 1 != 0, w >> 28);
        let raw = |v: i64| {
            if is_symbol {
                (Raw::Sym(number), v)
            } else {
                (Raw::Sec(number - 1, v - sections[number - 1].address as i64), 0)
            }
        };
        let in_place = || {
            if len == 3 {
                n64(bytes, at) as i64
            } else {
                n32(bytes, at) as i32 as i64
            }
        };
        let (kind, (to, a)) = match kind {
            10 => {
                add = ((number as i64) << 40) >> 40;
                continue;
            }
            1 => {
                minus = Some(match raw(0).0 {
                    Raw::Sym(s) => match f.syms[s].def {
                        Def::Sec(s, o) => (s, o),
                        _ => no(&f.path, "the difference to a symbol from elsewhere"),
                    },
                    Raw::Sec(s, _) => (s, 0),
                });
                continue;
            }
            0 => match minus.take() {
                Some(m) => (K::Diff(m, 1 << len), raw(in_place())),
                None if len == 3 => (K::Abs, raw(in_place())),
                _ => no(&f.path, "a short pointer"),
            },
            2 => (K::Branch, raw(0)),
            3 | 8 => (K::Page, raw(0)),
            4 => (K::Off, raw(0)),
            5 => (K::GotPage, raw(0)),
            6 => (K::GotOff, raw(0)),
            7 => (K::Got, raw(0)),
            9 => (K::TlvOff, raw(0)),
            _ => no(&f.path, &format!("relocation {kind}")),
        };
        f.rels.push(RawRel { sec, at, kind, to, add: a + std::mem::take(&mut add) });
    }
}

fn text16(b: &'static [u8], at: usize) -> Name {
    std::str::from_utf8(b[at..at + 16].split(|c| *c == 0).next().unwrap()).unwrap_or("?")
}
