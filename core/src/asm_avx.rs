//! AVX and AVX-512 for `asm_x86`: the instructions with vectors whose names begin with `v`, and those with masks. One
//! table says what they are; which of the two ways to write them down, VEX or EVEX, follows from the operands. VEX is
//! shorter, only EVEX knows 512 bits, masks, broadcasts and the registers from 16 on.
use crate::asm_x86::{immediate, operand, rest, To, M, O, O::*, VECS};

/// Which operands there are, the destination first.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    /// A register, a register or memory.
    Two,
    /// The same with a constant.
    TwoBy,
    /// One register more between them.
    Three,
    ThreeBy,
    /// The first is the register or memory, the second the register; a constant.
    Extract,
    /// As `Two`, or with this opcode the other way around, to memory.
    Move(u32),
    /// A register, memory; the other way around.
    Load,
    Store,
    /// As `Move`, but between two registers there is a third one, whose upper elements stay.
    MoveOne(u32),
    /// A register, the mask in a register, memory; or with this opcode memory, mask, register.
    Masked(u32),
}
use Form::*;

/// What the operand that may be memory is.
#[derive(Clone, Copy, PartialEq)]
enum Source {
    /// As long as the others.
    Full,
    /// log2 of its bytes; a register that holds it is as long as that takes.
    Fixed(u32),
    /// As long as the others, but of `vmovddup` with 128 bits only the lower half is read.
    Doubled,
}
use Source::*;

/// Which of the two ways exist.
#[derive(Clone, Copy, PartialEq)]
enum Ways {
    Both,
    /// AVX only.
    Vex,
    /// AVX-512 only.
    Evex,
}
use Ways::*;

struct Instruction {
    /// 0, 0x66, 0xf2 or 0xf3.
    prefix: u32,
    /// With 0x38, 0x3a or 5 before it if it is of these tables.
    opcode: u32,
    /// Does it work on elements of 8 bytes? EVEX says so in W.
    long: bool,
    /// Does VEX say so too?
    vex_long: bool,
    form: Form,
    source: Source,
    ways: Ways,
}

type Row = (&'static str, u32, u32, bool, Form, Source, Ways);
/// Those that differ from the ones without the `v`, or that only exist with it.
const TABLE: &[Row] = &[
    ("vmovaps", 0, 0x28, false, Move(0x29), Full, Both),
    ("vmovapd", 0x66, 0x28, true, Move(0x29), Full, Both),
    ("vmovups", 0, 0x10, false, Move(0x11), Full, Both),
    ("vmovupd", 0x66, 0x10, true, Move(0x11), Full, Both),
    ("vmovntps", 0, 0x2b, false, Store, Full, Both),
    ("vmovntpd", 0x66, 0x2b, true, Store, Full, Both),
    ("vmovntdq", 0x66, 0xe7, false, Store, Full, Both),
    ("vmovntdqa", 0x66, 0x382a, false, Load, Full, Both),
    ("vmovdqa", 0x66, 0x6f, false, Move(0x7f), Full, Vex),
    ("vmovdqu", 0xf3, 0x6f, false, Move(0x7f), Full, Vex),
    ("vmovdqa32", 0x66, 0x6f, false, Move(0x7f), Full, Evex),
    ("vmovdqa64", 0x66, 0x6f, true, Move(0x7f), Full, Evex),
    ("vmovdqu8", 0xf2, 0x6f, false, Move(0x7f), Full, Evex),
    ("vmovdqu16", 0xf2, 0x6f, true, Move(0x7f), Full, Evex),
    ("vmovdqu32", 0xf3, 0x6f, false, Move(0x7f), Full, Evex),
    ("vmovdqu64", 0xf3, 0x6f, true, Move(0x7f), Full, Evex),
    ("vmovss", 0xf3, 0x10, false, MoveOne(0x11), Fixed(2), Both),
    ("vmovsd", 0xf2, 0x10, true, MoveOne(0x11), Fixed(3), Both),
    ("vmovsh", 0xf3, 0x0510, false, MoveOne(0x0511), Fixed(1), Evex),
    ("vmovddup", 0xf2, 0x12, true, Two, Doubled, Both),
    ("vmovshdup", 0xf3, 0x16, false, Two, Full, Both),
    ("vmovsldup", 0xf3, 0x12, false, Two, Full, Both),
    ("vbroadcastss", 0x66, 0x3818, false, Two, Fixed(2), Both),
    ("vbroadcastsd", 0x66, 0x3819, true, Two, Fixed(3), Both),
    ("vpbroadcastb", 0x66, 0x3878, false, Two, Fixed(0), Both),
    ("vpbroadcastw", 0x66, 0x3879, false, Two, Fixed(1), Both),
    ("vpbroadcastd", 0x66, 0x3858, false, Two, Fixed(2), Both),
    ("vpbroadcastq", 0x66, 0x3859, true, Two, Fixed(3), Both),
    ("vsqrtps", 0, 0x51, false, Two, Full, Both),
    ("vsqrtpd", 0x66, 0x51, true, Two, Full, Both),
    ("vucomiss", 0, 0x2e, false, Two, Fixed(2), Both),
    ("vucomisd", 0x66, 0x2e, true, Two, Fixed(3), Both),
    ("vaesimc", 0x66, 0x38db, false, Two, Full, Vex),
    ("vptest", 0x66, 0x3817, false, Two, Full, Vex),
    ("vsubps", 0, 0x5c, false, Three, Full, Both),
    ("vsubpd", 0x66, 0x5c, true, Three, Full, Both),
    ("vdivps", 0, 0x5e, false, Three, Full, Both),
    ("vdivpd", 0x66, 0x5e, true, Three, Full, Both),
    ("vminps", 0, 0x5d, false, Three, Full, Both),
    ("vminpd", 0x66, 0x5d, true, Three, Full, Both),
    ("vmaxps", 0, 0x5f, false, Three, Full, Both),
    ("vmaxpd", 0x66, 0x5f, true, Three, Full, Both),
    ("vorpd", 0x66, 0x56, true, Three, Full, Both),
    ("vandnps", 0, 0x55, false, Three, Full, Both),
    ("vandnpd", 0x66, 0x55, true, Three, Full, Both),
    ("vhaddps", 0xf2, 0x7c, false, Three, Full, Vex),
    ("vhaddpd", 0x66, 0x7c, true, Three, Full, Vex),
    ("vaddsubps", 0xf2, 0xd0, false, Three, Full, Vex),
    ("vaddsubpd", 0x66, 0xd0, true, Three, Full, Vex),
    ("vunpcklps", 0, 0x14, false, Three, Full, Both),
    ("vunpcklpd", 0x66, 0x14, true, Three, Full, Both),
    ("vunpckhps", 0, 0x15, false, Three, Full, Both),
    ("vunpckhpd", 0x66, 0x15, true, Three, Full, Both),
    ("vpandd", 0x66, 0xdb, false, Three, Full, Evex),
    ("vpandq", 0x66, 0xdb, true, Three, Full, Evex),
    ("vpandnd", 0x66, 0xdf, false, Three, Full, Evex),
    ("vpandnq", 0x66, 0xdf, true, Three, Full, Evex),
    ("vpord", 0x66, 0xeb, false, Three, Full, Evex),
    ("vporq", 0x66, 0xeb, true, Three, Full, Evex),
    ("vpxord", 0x66, 0xef, false, Three, Full, Evex),
    ("vpxorq", 0x66, 0xef, true, Three, Full, Evex),
    ("vshufps", 0, 0xc6, false, ThreeBy, Full, Both),
    ("vshufpd", 0x66, 0xc6, true, ThreeBy, Full, Both),
    ("vblendps", 0x66, 0x3a0c, false, ThreeBy, Full, Vex),
    ("vblendpd", 0x66, 0x3a0d, true, ThreeBy, Full, Vex),
    ("vpermilps", 0x66, 0x3a04, false, TwoBy, Full, Both),
    ("vpermilps", 0x66, 0x380c, false, Three, Full, Both),
    ("vpermilpd", 0x66, 0x3a05, true, TwoBy, Full, Both),
    ("vpermilpd", 0x66, 0x380d, true, Three, Full, Both),
    ("vpshufd", 0x66, 0x70, false, TwoBy, Full, Both),
    ("vperm2f128", 0x66, 0x3a06, false, ThreeBy, Full, Vex),
    ("vperm2i128", 0x66, 0x3a46, false, ThreeBy, Full, Vex),
    ("vshuff32x4", 0x66, 0x3a23, false, ThreeBy, Full, Evex),
    ("vshuff64x2", 0x66, 0x3a23, true, ThreeBy, Full, Evex),
    ("vshufi32x4", 0x66, 0x3a43, false, ThreeBy, Full, Evex),
    ("vshufi64x2", 0x66, 0x3a43, true, ThreeBy, Full, Evex),
    ("vpternlogd", 0x66, 0x3a25, false, ThreeBy, Full, Evex),
    ("vpternlogq", 0x66, 0x3a25, true, ThreeBy, Full, Evex),
    ("vinsertf128", 0x66, 0x3a18, false, ThreeBy, Fixed(4), Vex),
    ("vinserti128", 0x66, 0x3a38, false, ThreeBy, Fixed(4), Vex),
    ("vinsertf32x4", 0x66, 0x3a18, false, ThreeBy, Fixed(4), Evex),
    ("vinsertf64x2", 0x66, 0x3a18, true, ThreeBy, Fixed(4), Evex),
    ("vinserti32x4", 0x66, 0x3a38, false, ThreeBy, Fixed(4), Evex),
    ("vinserti64x2", 0x66, 0x3a38, true, ThreeBy, Fixed(4), Evex),
    ("vinsertf32x8", 0x66, 0x3a1a, false, ThreeBy, Fixed(5), Evex),
    ("vinsertf64x4", 0x66, 0x3a1a, true, ThreeBy, Fixed(5), Evex),
    ("vinserti32x8", 0x66, 0x3a3a, false, ThreeBy, Fixed(5), Evex),
    ("vinserti64x4", 0x66, 0x3a3a, true, ThreeBy, Fixed(5), Evex),
    ("vextractf128", 0x66, 0x3a19, false, Extract, Fixed(4), Vex),
    ("vextracti128", 0x66, 0x3a39, false, Extract, Fixed(4), Vex),
    ("vextractf32x4", 0x66, 0x3a19, false, Extract, Fixed(4), Evex),
    ("vextractf64x2", 0x66, 0x3a19, true, Extract, Fixed(4), Evex),
    ("vextracti32x4", 0x66, 0x3a39, false, Extract, Fixed(4), Evex),
    ("vextracti64x2", 0x66, 0x3a39, true, Extract, Fixed(4), Evex),
    ("vextractf32x8", 0x66, 0x3a1b, false, Extract, Fixed(5), Evex),
    ("vextractf64x4", 0x66, 0x3a1b, true, Extract, Fixed(5), Evex),
    ("vextracti32x8", 0x66, 0x3a3b, false, Extract, Fixed(5), Evex),
    ("vextracti64x4", 0x66, 0x3a3b, true, Extract, Fixed(5), Evex),
    ("vmaskmovps", 0x66, 0x382c, false, Masked(0x382e), Full, Vex),
    ("vmaskmovpd", 0x66, 0x382d, true, Masked(0x382f), Full, Vex),
];

/// What the name `n` means with this many operands.
fn find(n: &str, operands: usize) -> Option<Instruction> {
    if let Some(i) = multiply_add(n) {
        return Some(i);
    }
    // What `vpermilps` is depends on the operands: `one` tries the next row then.
    if let Some(&(_, prefix, opcode, long, form, source, ways)) = TABLE.iter().filter(|x| x.0 == n).nth(operands) {
        return Some(Instruction { prefix, opcode, long, vex_long: false, form, source, ways });
    }
    if operands != 0 || TABLE.iter().any(|x| x.0 == n) {
        return None;
    }
    // As the one without the `v`, with a register more.
    let &(name, prefix, opcode, size) = VECS.iter().find(|x| Some(x.0) == n.strip_prefix('v'))?;
    if name.starts_with("mov") || name.starts_with("cvtp") {
        return None;
    }
    // Comparisons have masks as their result with EVEX, and `vpand` has another name.
    let only_vex =
        name.starts_with("pcmp") || name.starts_with("aes") || matches!(name, "pand" | "pandn" | "por" | "pxor");
    Some(Instruction {
        prefix,
        opcode,
        long: name == "cvtsd2ss" || name != "cvtss2sd" && ["pd", "sd", "q"].iter().any(|end| name.ends_with(end)),
        vex_long: false,
        form: Three,
        source: if size == 4 { Full } else { Fixed(size) },
        ways: if only_vex { Vex } else { Both },
    })
}
/// `vfmadd213sd` and the like.
fn multiply_add(n: &str) -> Option<Instruction> {
    // The longer names before those that they begin with.
    const KINDS: [(&str, u32); 6] =
        [("vfmaddsub", 6), ("vfmsubadd", 7), ("vfmadd", 8), ("vfmsub", 10), ("vfnmadd", 12), ("vfnmsub", 14)];
    let (kind, code) = KINDS.iter().find(|k| n.starts_with(k.0))?;
    let (order, elements) = n[kind.len()..].split_at_checked(3)?;
    let order = ["132", "213", "231"].iter().position(|x| *x == order)? as u32;
    let kind = ["ps", "pd", "ss", "sd"].iter().position(|x| *x == elements)? as u32;
    let (long, scalar) = (kind & 1 != 0, kind > 1);
    if scalar && *code < 8 {
        return None;
    }
    Some(Instruction {
        prefix: 0x66,
        opcode: 0x3890 + 16 * order + code + scalar as u32,
        long,
        vex_long: long,
        form: Three,
        source: if scalar { Fixed(2 + long as u32) } else { Full },
        ways: Both,
    })
}

/// What stands in braces behind an operand.
#[derive(Default)]
struct Marks {
    /// `{k2}`; 0 for none.
    mask: u32,
    /// `{z}`: elements that the mask leaves out become 0.
    zero: bool,
    /// `{1to8}`: so many copies of one element.
    copies: u32,
}
/// Takes the marks from the end of `s`.
fn marked(s: &str) -> Result<(&str, Marks), crate::asm::Refused> {
    let (mut s, mut marks) = (s.trim(), Marks::default());
    while let Some((before, mark)) = s.strip_suffix('}').and_then(|s| s.rsplit_once('{')) {
        let mark = mark.trim().to_ascii_lowercase();
        if mark == "z" {
            marks.zero = true;
        } else if let Some(mask) = mask_register(&mark).filter(|k| *k != 0) {
            marks.mask = mask;
        } else if let Some(copies) = mark.strip_prefix("1to").and_then(|n| n.parse().ok()) {
            marks.copies = copies;
        } else {
            return Err(crate::asm::Refused::by_us(format!("unsupported: `{{{mark}}}` in an instruction")));
        }
        s = before.trim();
    }
    Ok((s, marks))
}
fn mask_register(s: &str) -> Option<u32> {
    s.strip_prefix('k')?.parse().ok().filter(|k| *k < 8)
}

/// The code of the instruction `n` with the operands `l`; `None` if it is not of this module.
pub fn one(n: &str, l: &[String], to: &To) -> Result<Option<Vec<u8>>, crate::asm::Refused> {
    if n.starts_with('k') {
        return masks(n, l, to);
    }
    let Some(first) = find(n, 0) else { return Ok(None) };
    let (mut operands, mut marks) = (vec![], Marks::default());
    for (i, s) in l.iter().enumerate() {
        let (s, m) = marked(s)?;
        operands.push(operand(s)?);
        if (m.mask != 0 || m.zero) && i != 0 || m.zero && m.mask == 0 {
            return Err(format!("a mask in the wrong place of `{n}`").into());
        }
        marks.mask |= m.mask;
        marks.zero |= m.zero;
        marks.copies |= m.copies;
    }
    // There are no copies of single bytes, and a comparison has no result to mask.
    let no_copies = n.starts_with("vp") && n.ends_with(['b', 'w']) || n.ends_with("dup");
    let too_long = n == "vaesimc" && operands.iter().any(|o| matches!(o, X(_, 5)));
    if marks.copies != 0 && no_copies || marks.mask != 0 && n.starts_with("vucom") || too_long {
        return Err(format!("invalid operands for instruction `{n}`").into());
    }
    // Those that `asm_x86` knows, with a register more than here.
    if n.starts_with("vf") && l.len() == 4 {
        return Ok(None);
    }
    let mut instruction = first;
    for row in 1.. {
        if let Some(code) = encode(&instruction, &operands, &marks, to)? {
            return Ok(Some(code));
        }
        match find(n, row).filter(|_| multiply_add(n).is_none()) {
            Some(next) => instruction = next,
            None => break,
        }
    }
    Err(format!("invalid operands for instruction `{n}`, or it is not known here").into())
}
/// `None` if the operands do not fit.
fn encode(i: &Instruction, operands: &[O], marks: &Marks, to: &To) -> Result<Option<Vec<u8>>, crate::asm::Refused> {
    let none = O::X(0, 4);
    // Register, register between, register or memory, constant; is it the opcode that stores?
    let (reg, between, other, constant, stores) = match (i.form, operands) {
        (Two | Move(_), [reg @ X(..), other]) => (reg, None, other, None, None),
        (Load, [reg, other @ A(_)]) if marks.mask == 0 => (reg, None, other, None, None),
        (Store, [other @ A(_), reg]) if marks.mask == 0 => (reg, None, other, None, None),
        (Move(op), [other @ A(_), reg]) => (reg, None, other, None, Some(op)),
        (MoveOne(_), [reg, other @ A(_)]) => (reg, None, other, None, None),
        (MoveOne(op), [other @ A(_), reg]) => (reg, None, other, None, Some(op)),
        (MoveOne(_), [reg, between, other @ X(..)]) => (reg, Some(between), other, None, None),
        (TwoBy, [reg, other, I(v)]) => (reg, None, other, Some(*v), None),
        (Three, [reg, between, other]) => (reg, Some(between), other, None, None),
        (ThreeBy, [reg, between, other, I(v)]) => (reg, Some(between), other, Some(*v), None),
        (Extract, [other, reg, I(v)]) => (reg, None, other, Some(*v), None),
        (Masked(_), [reg, between, other @ A(_)]) => (reg, Some(between), other, None, None),
        (Masked(op), [other @ A(_), between, reg]) => (reg, Some(between), other, None, Some(op)),
        _ => return Ok(None),
    };
    let (X(r, length), X(v, v_length)) = (reg, between.unwrap_or(&none)) else {
        return Ok(None);
    };
    if between.is_some() && length != v_length || constant.is_some_and(|c| !(-128..256).contains(&c)) {
        return Ok(None);
    }
    // One number, not a vector of them: that is in the lowest element of a register of 128 bits.
    let scalar = matches!(i.source, Fixed(..4)) && matches!(i.form, Three | MoveOne(_)) || i.opcode == 0x2e;
    // Parts are smaller than what they are put into, and 256 bits of a `double` are the least to fill with copies.
    let fits = match i.source {
        _ if scalar => *length == 4,
        Fixed(4 | 5) => *length > 4 && matches!(i.source, Fixed(z) if z < *length),
        _ if i.opcode == 0x3819 || matches!(i.opcode, 0x3a23 | 0x3a43 | 0x3a06 | 0x3a46) => *length > 4,
        _ => true,
    };
    // log2 of the bytes that are read or written there.
    let element = 2 + i.long as u32;
    let size = match i.source {
        _ if marks.copies != 0 => element,
        Fixed(size) => size,
        Doubled if *length == 4 => 3,
        Full | Doubled => *length,
    };
    let other_fits = match other {
        A(M { z, .. }) => z.is_none_or(|z| z == size),
        X(_, y) => {
            marks.copies == 0
                && *y
                    == if size == 3 && i.source == Doubled {
                        4
                    } else {
                        size.max(4)
                    }
        }
        _ => false,
    };
    let copies_fit = marks.copies == 0
        || i.source == Full
            && matches!(other, A(_))
            && !matches!(i.form, Move(_) | Load | Store)
            && marks.copies == 1 << (*length - element);
    if !fits || !other_fits || !copies_fit || marks.zero && matches!(operands[0], A(_)) {
        return Ok(None);
    }
    let high = |o: &O| matches!(o, X(16.., _));
    let evex =
        i.ways == Evex || *length == 6 || marks.mask != 0 || marks.copies != 0 || high(reg) || high(other) || *v > 15;
    if evex && i.ways == Vex {
        return Ok(None);
    }
    let place = Place {
        r: *r,
        v: *v,
        other,
        length: if scalar { 4 } else { *length },
        tail: constant.is_some() as u32,
    };
    let opcode = stores.unwrap_or(i.opcode);
    let mut code = if evex {
        with_evex(i, opcode, &place, marks, size, to)?
    } else {
        with_vex(i.prefix, opcode, i.vex_long, &place, to)?
    };
    if let Some(v) = constant {
        code.push(v as u8);
    }
    Ok(Some(code))
}

/// The operands of an instruction with VEX or EVEX: the register field, the register in between, register or memory,
/// log2 of the bytes of a vector, and how many bytes follow.
pub struct Place<'a> {
    pub r: u32,
    pub v: u32,
    pub other: &'a O,
    pub length: u32,
    pub tail: u32,
}
/// The registers that the bits X and B extend: index and base, or the upper half of the number of a register.
fn index_and_base(other: &O) -> Result<(u32, u32), crate::asm::Refused> {
    match other {
        R(n, ..) | X(n, _) => Ok((n >> 1 & 8, *n & 15)),
        A(m) => Ok((m.index.unwrap_or(0), m.base.unwrap_or(0))),
        _ => Err("invalid operand".into()),
    }
}
/// How VEX and EVEX say what the prefix is, and in which table the opcode.
fn prefix_and_map(prefix: u32, opcode: u32) -> (u32, u32) {
    let prefix = [0, 0x66, 0xf3, 0xf2].iter().position(|p| *p == prefix).unwrap() as u32;
    let map = match opcode >> 8 {
        0x38 => 2,
        0x3a => 3,
        // Of f16.
        5 => 5,
        _ => 1,
    };
    (prefix, map)
}
pub fn with_vex(prefix: u32, opcode: u32, long: bool, p: &Place, to: &To) -> Result<Vec<u8>, crate::asm::Refused> {
    let (x, b) = index_and_base(p.other)?;
    let (prefix, map) = prefix_and_map(prefix, opcode);
    let last = (!p.v & 15) << 3 | (p.length == 5) as u32 * 4 | prefix;
    let mut code = if x < 8 && b < 8 && map == 1 && !long {
        vec![0xc5, ((p.r < 8) as u32 * 128 | last) as u8]
    } else {
        let extended = (p.r < 8) as u32 * 128 | (x < 8) as u32 * 64 | (b < 8) as u32 * 32;
        vec![0xc4, (extended | map) as u8, ((long as u32) << 7 | last) as u8]
    };
    code.push(opcode as u8);
    rest(&mut code, p.r, p.other, p.tail, 0, to)?;
    Ok(code)
}
/// `size`: log2 of the bytes in memory. A distance of one byte counts in units of that.
fn with_evex(i: &Instruction, opcode: u32, p: &Place, marks: &Marks, size: u32, to: &To) -> Result<Vec<u8>, crate::asm::Refused> {
    let (x, b) = index_and_base(p.other)?;
    let (prefix, map) = prefix_and_map(i.prefix, opcode);
    let clear = |bit: u32, on: bool| (!on as u32) << bit;
    let extended = clear(7, p.r & 8 != 0) | clear(6, x & 8 != 0) | clear(5, b & 8 != 0) | clear(4, p.r & 16 != 0) | map;
    let second = (i.long as u32) << 7 | (!p.v & 15) << 3 | 4 | prefix;
    let copies = (marks.copies != 0) as u32;
    let third = (marks.zero as u32) << 7 | (p.length - 4) << 5 | copies << 4 | clear(3, p.v & 16 != 0) | marks.mask;
    let mut code = vec![0x62, extended as u8, second as u8, third as u8, opcode as u8];
    rest(&mut code, p.r, p.other, p.tail, size, to)?;
    Ok(code)
}

/// The instructions with masks: `kmovw k2, [rdx]`, `kandb k1, k2, k3`.
fn masks(n: &str, l: &[String], to: &To) -> Result<Option<Vec<u8>>, crate::asm::Refused> {
    let bad = || format!("invalid operands for instruction `{n}`, or it is not known here");
    let (name, size) = n.split_at(n.len() - 1);
    let Some(size) = "bwdq".find(size) else {
        return Err(bad().into());
    };
    let mask = |s: &String| mask_register(&s.trim().to_ascii_lowercase());
    let vex = |prefix: u32, opcode: u32, long: bool, r: u32, v: u32, other: &O, length: u32, tail: u32| {
        with_vex(prefix, opcode, long, &Place { r, v, other, length, tail }, to)
    };
    // Prefix and W together say which size.
    let (prefix, long) = [(0x66, false), (0, false), (0x66, true), (0, true)][size];
    if name == "kmov" {
        let [a, b] = l else { return Err(bad().into()) };
        // Between a mask and a register: these have other prefixes.
        let (general, general_long) = [(0x66, false), (0, false), (0xf2, false), (0xf2, true)][size];
        let fits = |o: &O| match o {
            R(_, z, false) => *z == if size == 3 { 3 } else { 2 },
            A(m) => m.z.is_none_or(|z| z == size as u32),
            _ => false,
        };
        return Ok(Some(match (mask(a), mask(b)) {
            (Some(a), Some(b)) => vex(prefix, 0x90, long, a, 0, &X(b, 4), 4, 0)?,
            (Some(k), None) => match operand(b)? {
                o @ A(_) if fits(&o) => vex(prefix, 0x90, long, k, 0, &o, 4, 0)?,
                o @ R(..) if fits(&o) => vex(general, 0x92, general_long, k, 0, &o, 4, 0)?,
                _ => return Err(bad().into()),
            },
            (None, Some(k)) => match operand(a)? {
                o @ A(_) if fits(&o) => vex(prefix, 0x91, long, k, 0, &o, 4, 0)?,
                O::R(r, z, high) if fits(&R(r, z, high)) => vex(general, 0x93, general_long, r, 0, &X(k, 4), 4, 0)?,
                _ => return Err(bad().into()),
            },
            _ => return Err(bad().into()),
        }));
    }
    if let Some(right) = ["kshiftl", "kshiftr"].iter().position(|x| *x == name) {
        let [a, b, by] = l else { return Err(bad().into()) };
        let (Some(a), Some(b), Some(by @ 0..256)) = (mask(a), mask(b), crate::asm::num(by)) else {
            return Err(bad().into());
        };
        let opcode = 0x3a32 - 2 * right as u32 + (size > 1) as u32;
        return vex(0x66, opcode, size & 1 != 0, a, 0, &X(b, 4), 4, 1).map(|code| Some(immediate(code, by, 0)));
    }
    let masks: Option<Vec<u32>> = l.iter().map(mask).collect();
    const THREE: [(&str, u32); 6] =
        [("kand", 0x41), ("kandn", 0x42), ("kor", 0x45), ("kxnor", 0x46), ("kxor", 0x47), ("kadd", 0x4a)];
    const TWO: [(&str, u32); 3] = [("knot", 0x44), ("kortest", 0x98), ("ktest", 0x99)];
    let opcode = |table: &[(&str, u32)]| table.iter().find(|x| x.0 == name).map(|x| x.1).ok_or_else(bad);
    match masks.as_deref() {
        Some([a, b, c]) => vex(prefix, opcode(&THREE)?, long, *a, *b, &X(*c, 4), 5, 0).map(Some),
        Some([a, b]) => vex(prefix, opcode(&TWO)?, long, *a, 0, &X(*b, 4), 4, 0).map(Some),
        _ => Err(bad().into()),
    }
}
