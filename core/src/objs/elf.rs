//! Object files of ELF, for x86-64.
use super::file::*;
use super::{ListKind, Part, Sec, K};

pub(super) fn read(path: String, b: &'static [u8], bsd: bool) -> File {
    if n16(b, 16) != 1 || n16(b, 18) != 62 {
        no(&path, "an object file for another target");
    }
    let headers = n64(b, 40);
    let sections = 0..n16(b, 60);
    let header = |i: usize| Header::read(b, headers + i * 64);
    let names = header(n16(b, 62)).offset;
    let mut f = File { path, secs: vec![], syms: vec![], rels: vec![] };
    for h in sections.clone().map(header) {
        let sec = section(&f.path, b, &h, text(b, names + h.name), bsd);
        f.secs.push(sec);
    }
    for h in sections.clone().map(header).filter(|h| h.kind == SYMTAB) {
        let strings = header(h.link).offset;
        for p in h.entries() {
            let s = symbol(&f.path, b, p, strings);
            f.syms.push(s);
        }
    }
    for h in sections.map(header) {
        if h.kind == REL && f.secs[h.info].is_some() {
            no(&f.path, "relocations without addends");
        }
        if h.kind != RELA || f.secs[h.info].is_none() {
            continue;
        }
        for p in h.entries() {
            if let Some(r) = relocation(&f, b, p, h.info) {
                f.rels.push(r);
            }
        }
    }
    f.pointers_are_data();
    f
}

/// Kinds of sections, with the names of <elf.h>.
const SYMTAB: usize = 2;
const RELA: usize = 4;
const NOBITS: usize = 8;
const REL: usize = 9;
const INIT_ARRAY: usize = 14;
const FINI_ARRAY: usize = 15;
const PREINIT_ARRAY: usize = 16;
/// Flags of sections.
const WRITE: usize = 1;
const ALLOC: usize = 2;
const TLS: usize = 0x400;

struct Header {
    name: usize,
    kind: usize,
    flags: usize,
    offset: usize,
    size: usize,
    /// Of a table of symbols: the section with their names. Of one of relocations: the section that they are for.
    link: usize,
    info: usize,
    align: usize,
}

impl Header {
    fn read(b: &[u8], p: usize) -> Header {
        Header {
            name: n32(b, p),
            kind: n32(b, p + 4),
            flags: n64(b, p + 8),
            offset: n64(b, p + 24),
            size: n64(b, p + 32),
            link: n32(b, p + 40),
            info: n32(b, p + 44),
            align: n64(b, p + 48),
        }
    }

    /// Where the entries of a table are: those of symbols and of relocations have 24 bytes.
    fn entries(&self) -> impl Iterator<Item = usize> + use<> {
        (self.offset..self.offset + self.size).step_by(24)
    }
}

/// Section `h`, or `None` if it is left out.
fn section(path: &str, b: &'static [u8], h: &Header, name: &str, bsd: bool) -> Option<Sec> {
    let of_threads = h.flags & TLS != 0;
    // A fn without any code, as clang makes one that is never to be reached, may still be referred to.
    let plain = matches!(h.kind, 1 | NOBITS) && !of_threads;
    let keep = h.flags & ALLOC != 0 && (h.size != 0 || plain) && name != ".eh_frame" && !name.starts_with(".note");
    if !keep {
        return None;
    }
    if bsd && matches!(h.kind, INIT_ARRAY | PREINIT_ARRAY) {
        no(path, "code that runs before `main`");
    }
    let list = match h.kind {
        _ if of_threads => Some(ListKind::Threads),
        _ if bsd => None,
        INIT_ARRAY => Some(ListKind::AtStart),
        FINI_ARRAY => Some(ListKind::AtEnd),
        PREINIT_ARRAY => Some(ListKind::BeforeAll),
        _ => None,
    };
    if !of_threads && list.is_some() && h.size % 8 != 0 {
        no(path, "an odd list of fns");
    }
    let order = if of_threads {
        (h.kind == NOBITS) as u32
    } else {
        name.rsplit('.').next().unwrap().parse().unwrap_or(1 << 16)
    };
    Some(Sec {
        bytes: if h.kind == NOBITS {
            &[]
        } else {
            &b[h.offset..h.offset + h.size]
        },
        size: h.size,
        align: h.align.max(1),
        data: h.flags & WRITE != 0,
        at: 0,
        part: list.map(|list| Part { list, order }),
    })
}

/// The symbol at `p`, whose name is in the table at `strings`.
fn symbol(path: &str, b: &'static [u8], p: usize, strings: usize) -> Sym {
    let (info, section, value) = (b[p + 4], n16(b, p + 6), n64(b, p + 8));
    if info & 15 == 10 {
        no(path, "a fn chosen at the start");
    }
    let weak = info >> 4 == 2;
    let def = match section {
        0 => Def::None { weak },
        0xfff1 => Def::Zero,
        0xfff2 => Def::Common { size: n64(b, p + 16), align: value },
        0xffff => no(path, "so many sections"),
        _ => Def::Sec(section, value as i64),
    };
    Sym { name: text(b, strings + n32(b, p)), def, global: info >> 4 != 0, weak }
}

/// The relocation at `p`, for section `sec`, if there is anything to do.
fn relocation(f: &File, b: &[u8], p: usize, sec: usize) -> Option<RawRel> {
    let (at, kind, symbol, add) = (n64(b, p), n32(b, p + 8), n32(b, p + 12), n64(b, p + 16) as i64);
    let kind = match kind {
        0 => return None,
        1 => K::Abs,
        2 | 4 => K::Rel,
        24 => K::Rel8,
        9 | 41 | 42 => K::Got,
        23 | 21 => K::Tp,
        22 => K::TpLoad,
        19 => K::TpCall,
        20 => K::TpStart,
        10 | 11 => no(&f.path, "code that is not position-independent (compile it with -fPIC)"),
        _ => no(&f.path, &format!("relocation {kind}")),
    };
    // The calls behind these are taken out with them.
    (f.syms[symbol].name != "__tls_get_addr").then_some(RawRel { sec, at, kind, to: Raw::Sym(symbol), add })
}
