//! A small assembler for x86-64, Intel syntax: what `asm!` in crates uses, see docs/design/simd.md. One line in, its
//! bytes out. The encodings are those of clang.
use crate::asm::*;

/// A place in memory: log2 of its size if it says so, base, index, scale, distance, and a label for one relative to the
/// code.
#[derive(Clone, Debug, PartialEq, Default)]
struct M {
    z: Option<u32>,
    base: Option<u32>,
    index: Option<u32>,
    scale: u32,
    off: i64,
    to: Option<String>,
    abs: bool,
}
#[derive(Clone, Debug, PartialEq)]
enum O {
    /// Number, log2 of the bytes, `ah` and others.
    R(u32, u32, bool),
    /// Number, log2 of the bytes.
    X(u32, u32),
    I(i64),
    A(M),
    W(String),
}
use O::*;
const NAMES: [&str; 8] = ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di"];
fn reg(s: &str) -> Option<O> {
    if let Some(i) = NAMES.iter().position(|n| *n == s) {
        return Some(R(i as u32, 1, false));
    }
    if let Some(i) = s.strip_prefix('e').and_then(|s| NAMES.iter().position(|n| *n == s)) {
        return Some(R(i as u32, 2, false));
    }
    if let Some(i) = s.strip_prefix('r').and_then(|s| NAMES.iter().position(|n| *n == s)) {
        return Some(R(i as u32, 3, false));
    }
    if let Some(i) = ["al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil"]
        .iter()
        .position(|n| *n == s)
    {
        return Some(R(i as u32, 0, false));
    }
    if let Some(i) = ["ah", "ch", "dh", "bh"].iter().position(|n| *n == s) {
        return Some(R(i as u32 + 4, 0, true));
    }
    for (p, z) in [("xmm", 4), ("ymm", 5)] {
        if let Some(n) = s.strip_prefix(p) {
            return n.parse().ok().filter(|n| *n < 16).map(|n| X(n, z));
        }
    }
    let t = s.strip_prefix('r')?;
    let (n, z) = if let Some(n) = t.strip_suffix('d') {
        (n, 2)
    } else if let Some(n) = t.strip_suffix('w') {
        (n, 1)
    } else if let Some(n) = t.strip_suffix('b') {
        (n, 0)
    } else {
        (t, 3)
    };
    n.parse().ok().filter(|n| (8..16).contains(n)).map(|n| R(n, z, false))
}
fn operand(s: &str) -> Result<O, String> {
    let bad = || format!("invalid operand `{s}`");
    let l = s.to_ascii_lowercase();
    if let Some(r) = reg(&l) {
        return Ok(r);
    }
    if let Some(n) = num(&l) {
        return Ok(I(n));
    }
    if let Some(i) = s.find('[') {
        let mut m = M::default();
        let w = l[..i].trim();
        let w = w.strip_suffix("ptr").unwrap_or(w).trim();
        if !w.is_empty() {
            m.z = Some(
                ["byte", "word", "dword", "qword", "xmmword", "ymmword"]
                    .iter()
                    .position(|x| *x == w)
                    .or((w == "oword").then_some(4))
                    .ok_or_else(bad)? as u32,
            );
        }
        let t = s[i + 1..].trim().strip_suffix(']').ok_or_else(bad)?;
        // Terms with their signs.
        let (mut a, mut neg, mut d) = (0, false, 0);
        let mut terms = vec![];
        for (j, c) in t.char_indices().chain([(t.len(), '+')]) {
            match c {
                '(' => d += 1,
                ')' => d -= 1,
                '+' | '-'
                    if d == 0
                        && (j == t.len()
                            || !t[a..j].trim().is_empty() && !t[a..j].trim_end().ends_with(['*', '<', '>'])) =>
                {
                    terms.push((neg, t[a..j].trim()));
                    neg = c == '-';
                    a = j + 1;
                }
                _ => {}
            }
        }
        for (neg, x) in terms {
            let y = x.to_ascii_lowercase();
            if let Some(n) = num(&y) {
                m.off = m.off.wrapping_add(if neg { -n } else { n });
                continue;
            }
            if neg {
                return Err(bad());
            }
            if y == "rip" {
                continue;
            }
            if let Some((p, q)) = y.split_once('*') {
                let (r, n) = match (reg(p.trim()), num(q)) {
                    (Some(r), Some(n)) => (r, n),
                    _ => match (reg(q.trim()), num(p)) {
                        (Some(r), Some(n)) => (r, n),
                        _ => return Err(bad()),
                    },
                };
                let R(r, 3, _) = r else { return Err(bad()) };
                if !matches!(n, 1 | 2 | 4 | 8) || m.index.is_some() || r == 4 {
                    return Err(bad());
                }
                (m.index, m.scale) = (Some(r), n.trailing_zeros());
                continue;
            }
            match reg(&y) {
                Some(R(r, 3, _)) if m.base.is_none() => m.base = Some(r),
                Some(R(r, 3, _)) if m.index.is_none() && r != 4 => m.index = Some(r),
                Some(R(4, 3, _)) if m.index.is_some_and(|_| m.scale == 0) => (m.index, m.base) = (m.base, Some(4)),
                Some(R(4, 3, _)) if m.index.is_none() => (m.index, m.base) = (m.base, Some(4)),
                None if m.to.is_none() => m.to = Some(x.to_string()),
                _ => return Err(bad()),
            }
        }
        if m.to.is_some() && (m.base.is_some() || m.index.is_some()) {
            return Err(bad());
        }
        if m.off != m.off as i32 as i64 {
            return Err(bad());
        }
        m.abs = m.base.is_none() && m.index.is_none() && m.to.is_none();
        return Ok(A(m));
    }
    Ok(W(s.to_string()))
}
/// How an instruction is written down: prefix (0x66, 0xf2, 0xf3), REX.W, opcode with 0x0f, 0x0f38 or 0x0f3a before it.
#[derive(Clone, Copy)]
struct E {
    pre: u32,
    w: bool,
    op: u32,
}
/// The bytes of `e` with the number `r` in the register field and `m` in the other; `tail` bytes follow. `low`: a
/// register of 8 bits needs REX.
fn put(e: E, r: u32, m: &O, low: bool, tail: u32, to: &dyn Fn(&str) -> Result<i64, String>) -> Result<Vec<u8>, String> {
    let mut o = vec![];
    if e.pre != 0 {
        o.push(e.pre as u8);
    }
    let (x, b) = match m {
        R(n, ..) | X(n, _) => (0, *n),
        A(m) => (m.index.unwrap_or(0), m.base.unwrap_or(0)),
        _ => return Err("invalid operand".into()),
    };
    let rex = (e.w as u32) << 3 | (r >> 3) << 2 | (x >> 3) << 1 | b >> 3;
    if rex != 0 || low {
        o.push(0x40 | rex as u8);
    }
    if e.op > 0xffff {
        o.push((e.op >> 16) as u8);
    }
    if e.op > 0xff {
        o.push((e.op >> 8) as u8);
    }
    o.push(e.op as u8);
    rest(&mut o, r, m, tail, to)?;
    Ok(o)
}
/// ModRM and what belongs to it.
fn rest(o: &mut Vec<u8>, r: u32, m: &O, tail: u32, to: &dyn Fn(&str) -> Result<i64, String>) -> Result<(), String> {
    let r = (r & 7) << 3;
    match m {
        R(n, ..) | X(n, _) => o.push((0xc0 | r | n & 7) as u8),
        A(m) if m.to.is_some() => {
            o.push((r | 5) as u8);
            let d = to(m.to.as_ref().unwrap())? + m.off - (o.len() as i64 + 4 + tail as i64);
            o.extend(i32::try_from(d).map_err(|_| "the label is too far away")?.to_le_bytes());
        }
        A(m) => {
            let d = m.off as i32;
            let Some(b) = m.base else {
                o.push((r | 4) as u8);
                o.push((m.scale << 6 | m.index.unwrap_or(4) << 3 & 0x38 | 5) as u8);
                o.extend(d.to_le_bytes());
                return Ok(());
            };
            let k = if d == 0 && b & 7 != 5 {
                0
            } else if d as i8 as i32 == d {
                1
            } else {
                2
            };
            if m.index.is_some() || b & 7 == 4 {
                o.push((k << 6 | r | 4) as u8);
                o.push((m.scale << 6 | (m.index.unwrap_or(4) & 7) << 3 | b & 7) as u8);
            } else {
                o.push((k << 6 | r | b & 7) as u8);
            }
            match k {
                0 => {}
                1 => o.push(d as u8),
                _ => o.extend(d.to_le_bytes()),
            }
        }
        _ => return Err("invalid operand".into()),
    }
    Ok(())
}
const CONDS: [(&str, u32); 30] = [
    ("o", 0),
    ("no", 1),
    ("b", 2),
    ("c", 2),
    ("nae", 2),
    ("ae", 3),
    ("nb", 3),
    ("nc", 3),
    ("e", 4),
    ("z", 4),
    ("ne", 5),
    ("nz", 5),
    ("be", 6),
    ("na", 6),
    ("a", 7),
    ("nbe", 7),
    ("s", 8),
    ("ns", 9),
    ("p", 10),
    ("pe", 10),
    ("np", 11),
    ("po", 11),
    ("l", 12),
    ("nge", 12),
    ("ge", 13),
    ("nl", 13),
    ("le", 14),
    ("ng", 14),
    ("g", 15),
    ("nle", 15),
];
fn cond(n: &str, p: &str) -> Option<u32> {
    let s = n.strip_prefix(p)?;
    CONDS.iter().find(|c| c.0 == s).map(|c| c.1)
}
/// Those without operands.
const PLAIN: &[(&str, &[u8])] = &[
    ("nop", &[0x90]),
    ("pause", &[0xf3, 0x90]),
    ("cpuid", &[0x0f, 0xa2]),
    ("syscall", &[0x0f, 0x05]),
    ("sysret", &[0x0f, 0x07]),
    ("sysretq", &[0x48, 0x0f, 0x07]),
    ("sysenter", &[0x0f, 0x34]),
    ("rdtsc", &[0x0f, 0x31]),
    ("rdtscp", &[0x0f, 0x01, 0xf9]),
    ("xgetbv", &[0x0f, 0x01, 0xd0]),
    ("xsetbv", &[0x0f, 0x01, 0xd1]),
    ("mfence", &[0x0f, 0xae, 0xf0]),
    ("lfence", &[0x0f, 0xae, 0xe8]),
    ("sfence", &[0x0f, 0xae, 0xf8]),
    ("ud2", &[0x0f, 0x0b]),
    ("int3", &[0xcc]),
    ("hlt", &[0xf4]),
    ("cli", &[0xfa]),
    ("sti", &[0xfb]),
    ("clc", &[0xf8]),
    ("stc", &[0xf9]),
    ("cmc", &[0xf5]),
    ("cld", &[0xfc]),
    ("std", &[0xfd]),
    ("ret", &[0xc3]),
    ("retq", &[0xc3]),
    ("leave", &[0xc9]),
    ("pushfq", &[0x9c]),
    ("pushf", &[0x9c]),
    ("popfq", &[0x9d]),
    ("popf", &[0x9d]),
    ("iretq", &[0x48, 0xcf]),
    ("wrmsr", &[0x0f, 0x30]),
    ("rdmsr", &[0x0f, 0x32]),
    ("rdpmc", &[0x0f, 0x33]),
    ("wbinvd", &[0x0f, 0x09]),
    ("invd", &[0x0f, 0x08]),
    ("swapgs", &[0x0f, 0x01, 0xf8]),
    ("clts", &[0x0f, 0x06]),
    ("endbr64", &[0xf3, 0x0f, 0x1e, 0xfa]),
    ("emms", &[0x0f, 0x77]),
    ("vzeroupper", &[0xc5, 0xf8, 0x77]),
    ("vzeroall", &[0xc5, 0xfc, 0x77]),
    ("cbw", &[0x66, 0x98]),
    ("cwde", &[0x98]),
    ("cdqe", &[0x48, 0x98]),
    ("cwd", &[0x66, 0x99]),
    ("cdq", &[0x99]),
    ("cqo", &[0x48, 0x99]),
    ("lahf", &[0x9f]),
    ("sahf", &[0x9e]),
    ("fninit", &[0xdb, 0xe3]),
    ("fwait", &[0x9b]),
    ("wait", &[0x9b]),
    ("fld1", &[0xd9, 0xe8]),
    ("fldz", &[0xd9, 0xee]),
    ("xabort", &[]),
    ("xend", &[0x0f, 0x01, 0xd5]),
    ("xtest", &[0x0f, 0x01, 0xd6]),
    ("serialize", &[0x0f, 0x01, 0xe8]),
    ("monitor", &[0x0f, 0x01, 0xc8]),
    ("mwait", &[0x0f, 0x01, 0xc9]),
    ("rdpkru", &[0x0f, 0x01, 0xee]),
    ("wrpkru", &[0x0f, 0x01, 0xef]),
    ("vmcall", &[0x0f, 0x01, 0xc1]),
    ("vmmcall", &[0x0f, 0x01, 0xd9]),
    ("movsb", &[0xa4]),
    ("movsw", &[0x66, 0xa5]),
    ("movsq", &[0x48, 0xa5]),
    ("stosb", &[0xaa]),
    ("stosw", &[0x66, 0xab]),
    ("stosd", &[0xab]),
    ("stosq", &[0x48, 0xab]),
    ("cmpsb", &[0xa6]),
    ("cmpsw", &[0x66, 0xa7]),
    ("cmpsq", &[0x48, 0xa7]),
    ("scasb", &[0xae]),
    ("scasw", &[0x66, 0xaf]),
    ("scasd", &[0xaf]),
    ("scasq", &[0x48, 0xaf]),
    ("lodsb", &[0xac]),
    ("lodsw", &[0x66, 0xad]),
    ("lodsd", &[0xad]),
    ("lodsq", &[0x48, 0xad]),
];
/// With a vector and a vector or memory: prefix, opcode, size of the memory. Those with a `v` before them have the same
/// numbers.
const VECS: &[(&str, u32, u32, u32)] = &[
    ("movaps", 0, 0x28, 4),
    ("movups", 0, 0x10, 4),
    ("movapd", 0x66, 0x28, 4),
    ("movupd", 0x66, 0x10, 4),
    ("movdqa", 0x66, 0x6f, 4),
    ("movdqu", 0xf3, 0x6f, 4),
    ("sqrtsd", 0xf2, 0x51, 3),
    ("sqrtss", 0xf3, 0x51, 2),
    ("sqrtpd", 0x66, 0x51, 4),
    ("sqrtps", 0, 0x51, 4),
    ("addsd", 0xf2, 0x58, 3),
    ("addss", 0xf3, 0x58, 2),
    ("subsd", 0xf2, 0x5c, 3),
    ("subss", 0xf3, 0x5c, 2),
    ("mulsd", 0xf2, 0x59, 3),
    ("mulss", 0xf3, 0x59, 2),
    ("divsd", 0xf2, 0x5e, 3),
    ("divss", 0xf3, 0x5e, 2),
    ("ucomisd", 0x66, 0x2e, 3),
    ("ucomiss", 0, 0x2e, 2),
    ("cvtss2sd", 0xf3, 0x5a, 2),
    ("cvtsd2ss", 0xf2, 0x5a, 3),
    ("cvtps2pd", 0, 0x5a, 3),
    ("cvtpd2ps", 0x66, 0x5a, 4),
    ("addps", 0, 0x58, 4),
    ("addpd", 0x66, 0x58, 4),
    ("mulps", 0, 0x59, 4),
    ("mulpd", 0x66, 0x59, 4),
    ("xorps", 0, 0x57, 4),
    ("xorpd", 0x66, 0x57, 4),
    ("andps", 0, 0x54, 4),
    ("andpd", 0x66, 0x54, 4),
    ("orps", 0, 0x56, 4),
    ("pxor", 0x66, 0xef, 4),
    ("pand", 0x66, 0xdb, 4),
    ("por", 0x66, 0xeb, 4),
    ("pandn", 0x66, 0xdf, 4),
    ("paddb", 0x66, 0xfc, 4),
    ("paddw", 0x66, 0xfd, 4),
    ("paddd", 0x66, 0xfe, 4),
    ("paddq", 0x66, 0xd4, 4),
    ("psubb", 0x66, 0xf8, 4),
    ("psubd", 0x66, 0xfa, 4),
    ("psubq", 0x66, 0xfb, 4),
    ("pcmpeqb", 0x66, 0x74, 4),
    ("pcmpeqw", 0x66, 0x75, 4),
    ("pcmpeqd", 0x66, 0x76, 4),
    ("pcmpgtb", 0x66, 0x64, 4),
    ("pminub", 0x66, 0xda, 4),
    ("pmaxub", 0x66, 0xde, 4),
    ("punpcklqdq", 0x66, 0x6c, 4),
    ("punpckhqdq", 0x66, 0x6d, 4),
    ("pshufb", 0x66, 0x3800, 4),
    ("aesenc", 0x66, 0x38dc, 4),
    ("aesenclast", 0x66, 0x38dd, 4),
    ("aesdec", 0x66, 0x38de, 4),
    ("aesdeclast", 0x66, 0x38df, 4),
    ("aesimc", 0x66, 0x38db, 4),
    ("ptest", 0x66, 0x3817, 4),
];
/// Opcode and, in the place of a register, which one it is.
const SHIFTS: [(&str, u32, u32); 10] = [
    ("psrlw", 0x71, 2),
    ("psraw", 0x71, 4),
    ("psllw", 0x71, 6),
    ("psrld", 0x72, 2),
    ("psrad", 0x72, 4),
    ("pslld", 0x72, 6),
    ("psrlq", 0x73, 2),
    ("psrldq", 0x73, 3),
    ("psllq", 0x73, 6),
    ("pslldq", 0x73, 7),
];

pub fn one(n: &str, l: &[String], short: bool, to: &dyn Fn(&str) -> Result<i64, String>) -> Result<Vec<u8>, String> {
    // What stands before an instruction may stand before its name.
    if let Some(p) = [("lock", 0xf0), ("rep", 0xf3), ("repe", 0xf3), ("repz", 0xf3), ("repne", 0xf2), ("repnz", 0xf2)]
        .iter()
        .find(|p| p.0 == n)
    {
        let Some(a) = l.first() else { return Ok(vec![p.1]) };
        let (n, a) = a.split_once(char::is_whitespace).unwrap_or((a, ""));
        let mut args: Vec<String> = if a.is_empty() {
            vec![]
        } else {
            vec![a.trim().to_string()]
        };
        args.extend(l[1..].iter().cloned());
        let n = n.to_ascii_lowercase();
        // `rep movsb [rdi], [rsi]` says what is so anyway.
        if p.0 != "lock" {
            args.clear();
        }
        let mut o = vec![p.1];
        o.extend(one(&n, &args, short, &|s| to(s).map(|d| d - 1))?);
        return Ok(o);
    }
    if l.is_empty() {
        if let Some(p) = PLAIN.iter().find(|p| p.0 == n && !p.1.is_empty()) {
            return Ok(p.1.to_vec());
        }
    }
    let bad = || format!("invalid operands for instruction `{n}`, or it is not known here");
    let o: Vec<O> = l.iter().map(|x| operand(x)).collect::<Result<_, _>>()?;
    // Jumps to labels.
    if let Some(W(s)) = o.first().filter(|_| o.len() == 1 && !n.starts_with('f')) {
        let c = cond(n, "j");
        if c.is_some() || n == "jmp" || n == "call" {
            let d = to(s)?;
            if short && n != "call" {
                let d = i8::try_from(d - 2).map_err(|_| "far")?;
                return Ok(vec![c.map_or(0xeb, |c| 0x70 + c as u8), d as u8]);
            }
            let mut o = match c {
                Some(c) => vec![0x0f, 0x80 + c as u8],
                None => vec![if n == "jmp" { 0xe9 } else { 0xe8 }],
            };
            let d = i32::try_from(d - o.len() as i64 - 4).map_err(|_| "the label is too far away")?;
            o.extend(d.to_le_bytes());
            return Ok(o);
        }
        if n == "jrcxz" {
            return Ok(vec![0xe3, i8::try_from(to(s)? - 2).map_err(|_| "the label is too far away")? as u8]);
        }
        return Err(bad());
    }
    // An immediate operand may name a size of its own nowhere, so the memory gets it from the register.
    let size = o.iter().find_map(|x| match x {
        R(_, z, _) => Some(*z),
        A(m) => m.z.filter(|z| *z < 4),
        _ => None,
    });
    let low = |x: &O| matches!(x, R(4..=7, 0, false));
    if o.iter().any(|x| matches!(x, R(_, 0, true)))
        && o.iter().any(|x| {
            low(x)
                || matches!(x, R(_, 3, _) | R(8.., ..))
                || matches!(x, A(m) if m.base.is_some_and(|b| b > 7) || m.index.is_some_and(|b| b > 7))
        })
    {
        return Err("cannot encode a high byte register in an instruction requiring a REX prefix".into());
    }
    // General instructions: opcode `op` for bytes, `op` + 1 for the rest.
    let gen = |op: u32, z: u32, r: u32, m: &O, more: bool, tail: u32| {
        put(
            E {
                pre: if z == 1 { 0x66 } else { 0 },
                w: z == 3,
                op: if z == 0 { op } else { op | 1 },
            },
            r,
            m,
            more || low(m),
            tail,
            to,
        )
    };
    let wide = |op: u32, z: u32, r: u32, m: &O, tail: u32| {
        put(E { pre: if z == 1 { 0x66 } else { 0 }, w: z == 3, op }, r, m, false, tail, to)
    };
    let imm = |mut o: Vec<u8>, v: i64, z: u32| {
        o.extend(&v.to_le_bytes()[..1 << z.min(2)]);
        o
    };
    // Does it fit into the bytes that there are, with a sign for 64 bits?
    let fits = |v: i64, z: u32| match z {
        0 => (-128..256).contains(&v),
        1 => (-32768..65536).contains(&v),
        2 => (-(1 << 31)..1 << 32).contains(&v),
        _ => v == v as i32 as i64,
    };
    let small = |v: i64, z: u32| {
        let v = match z {
            0 => v as i8 as i64,
            1 => v as i16 as i64,
            2 => v as i32 as i64,
            _ => v,
        };
        v == v as i8 as i64
    };
    let same = |a: &O, b: &O| match (a, b) {
        (R(_, x, _), R(_, y, _)) => x == y,
        (R(_, x, _), A(m)) | (A(m), R(_, x, _)) => m.z.is_none_or(|z| z == *x),
        _ => true,
    };
    // `cmpsd` and `movsd` exist twice.
    if let Some(k) = ["add", "or", "adc", "sbb", "and", "sub", "xor", "cmp"]
        .iter()
        .position(|x| *x == n)
    {
        let k = k as u32;
        let z = size.ok_or_else(bad)?;
        return match &o[..] {
            [a @ (R(..) | A(..)), b @ R(r, ..)] if same(a, b) => gen(8 * k, z, *r, a, low(b), 0),
            [a @ R(r, ..), b @ A(_)] if same(a, b) => gen(8 * k + 2, z, *r, b, low(a), 0),
            [a @ (R(..) | A(..)), I(v)] if fits(*v, z) => {
                if z > 0 && small(*v, z) {
                    Ok(imm(wide(0x83, z, k, a, 1)?, *v, 0))
                } else if matches!(a, R(0, _, false)) {
                    let mut o = if z == 1 {
                        vec![0x66]
                    } else if z == 3 {
                        vec![0x48]
                    } else {
                        vec![]
                    };
                    o.push((8 * k + 4 + (z > 0) as u32) as u8);
                    Ok(imm(o, *v, z))
                } else {
                    Ok(imm(gen(0x80, z, k, a, false, 1 << z.min(2))?, *v, z))
                }
            }
            _ => Err(bad()),
        };
    }
    if let Some(k) = ["rol", "ror", "rcl", "rcr", "shl", "shr", "sal", "sar"]
        .iter()
        .position(|x| *x == n)
    {
        let (k, z) = (
            if n == "sal" { 4 } else { k as u32 },
            match &o[..] {
                [R(_, z, _), ..] => *z,
                [A(m), ..] => m.z.ok_or_else(bad)?,
                _ => return Err(bad()),
            },
        );
        return match &o[..] {
            [a, I(1)] | [a] => gen(0xd0, z, k, a, false, 0),
            [a, I(v @ 0..256)] => Ok(imm(gen(0xc0, z, k, a, false, 1)?, *v, 0)),
            [a, R(1, 0, false)] => gen(0xd2, z, k, a, false, 0),
            _ => Err(bad()),
        };
    }
    if let (Some(k), [a]) = (["not", "neg", "mul", "imul", "div", "idiv"].iter().position(|x| *x == n), &o[..]) {
        return gen(0xf6, size.ok_or_else(bad)?, k as u32 + 2, a, false, 0);
    }
    if let Some(c) = cond(n, "set") {
        return match &o[..] {
            [a @ R(_, 0, _)] => gen(0xf90 | 0, 0, 0, a, false, 0)
                .map(|_| ())
                .and_then(|_| put(E { pre: 0, w: false, op: 0x0f90 + c }, 0, a, low(a), 0, to)),
            [a @ A(m)] if m.z.is_none_or(|z| z == 0) => put(E { pre: 0, w: false, op: 0x0f90 + c }, 0, a, false, 0, to),
            _ => Err(bad()),
        };
    }
    if let Some(c) = cond(n, "cmov") {
        return match &o[..] {
            [a @ R(r, z @ 1.., _), b @ (R(..) | A(_))] if same(a, b) => wide(0x0f40 + c, *z, *r, b, 0),
            _ => Err(bad()),
        };
    }
    if let Some(k) = ["bt", "bts", "btr", "btc"].iter().position(|x| *x == n) {
        let z = size.filter(|z| *z > 0).ok_or_else(bad)?;
        let k = k as u32;
        return match &o[..] {
            [a @ (R(..) | A(..)), b @ R(r, ..)] if same(a, b) => wide(0x0fa3 + 8 * k, z, *r, a, 0),
            [a, I(v @ 0..256)] => Ok(imm(wide(0x0fba, z, 4 + k, a, 1)?, *v, 0)),
            _ => Err(bad()),
        };
    }
    if let Some((op, pre)) = [
        ("bsf", 0x0fbc, 0),
        ("bsr", 0x0fbd, 0),
        ("tzcnt", 0x0fbc, 0xf3),
        ("lzcnt", 0x0fbd, 0xf3),
        ("popcnt", 0x0fb8, 0xf3),
    ]
    .iter()
    .find(|x| x.0 == n)
    .map(|x| (x.1, x.2))
    {
        return match &o[..] {
            [a @ R(r, z @ 1.., _), b @ (R(..) | A(_))] if same(a, b) => {
                let mut o = if *z == 1 { vec![0x66] } else { vec![] };
                o.extend(put(E { pre, w: *z == 3, op }, *r, b, false, 0, to)?);
                Ok(o)
            }
            _ => Err(bad()),
        };
    }
    // Shifts of vectors by a constant or by what is in another one.
    if let Some(&(name, op, k)) = SHIFTS.iter().find(|x| x.0 == n.strip_prefix('v').unwrap_or(n)) {
        let by = 0xd0 + 8 * (k - 2) + op % 16;
        let count = |m: &O| {
            !name.ends_with("dq") && matches!(m, X(_, 4) | A(_)) && !matches!(m, A(m) if m.z.is_some_and(|z| z != 4))
        };
        return match &o[..] {
            [a @ X(_, 4), I(v @ 0..256)] if name == n => {
                Ok(imm(put(E { pre: 0x66, w: false, op: 0x0f00 | op }, k, a, false, 1, to)?, *v, 0))
            }
            [X(r, 4), m] if name == n && count(m) => {
                put(E { pre: 0x66, w: false, op: 0x0f00 | by }, *r, m, false, 0, to)
            }
            [X(d, y), a @ X(_, z), I(v @ 0..256)] if name != n && y == z => {
                Ok(imm(vexed(0x66, op, false, k, *d, a, *y, 1, to)?, *v, 0))
            }
            [X(d, y), X(a, z), m] if name != n && y == z && count(m) => vexed(0x66, by, false, *d, *a, m, *y, 0, to),
            _ => Err(bad()),
        };
    }
    // Vectors, also with a `v`: then there may be one register more.
    if let Some(v) = n
        .strip_prefix('v')
        .filter(|n| n.starts_with("mov") || VECS.iter().any(|x| x.0 == *n))
        .or(Some(n))
    {
        let vex = v.len() != n.len();
        // Past the caches: only to memory, or only from it.
        if let Some((pre, op)) = match v {
            "movntps" => Some((0, 0x2b)),
            "movntpd" => Some((0x66, 0x2b)),
            "movntdq" => Some((0x66, 0xe7)),
            "movntdqa" => Some((0x66, 0x382a)),
            _ => None,
        } {
            let (([X(r, y), m @ A(a)], true) | ([m @ A(a), X(r, y)], false)) = (&o[..], op == 0x382a) else {
                return Err(bad());
            };
            if a.z.is_some_and(|z| z != *y) || !vex && *y != 4 {
                return Err(bad());
            }
            if !vex {
                return put(
                    E { pre, w: false, op: if op > 0xff { 0x0f0000 | op } else { 0x0f00 | op } },
                    *r,
                    m,
                    false,
                    0,
                    to,
                );
            }
            return vexed(pre, op, false, *r, 0, m, *y, 0, to);
        }
        if let Some(&(_, pre, op, z)) = VECS.iter().find(|x| x.0 == v) {
            let ok = |m: &O, y: u32| {
                matches!(m, X(_, w) if *w == y)
                    || matches!(m, A(m) if m.z.is_none_or(|k| k == if z == 4 { y } else { z }))
            };
            let store = v.starts_with("mov");
            let (r, y, s, m, back) = match &o[..] {
                [X(r, y), m] if ok(m, *y) && (vex || *y == 4) => (*r, *y, 0, m, false),
                [m @ A(_), X(r, y)] if store && ok(m, *y) && (vex || *y == 4) => (*r, *y, 0, m, true),
                [X(r, y), X(s, w), m] if vex && y == w && !store && ok(m, *y) => (*r, *y, *s, m, false),
                _ => return Err(bad()),
            };
            let op = if back {
                if op & 0xff == 0x6f {
                    op + 0x10
                } else {
                    op + 1
                }
            } else {
                op
            };
            if !vex {
                return put(
                    E { pre, w: false, op: if op > 0xff { 0x0f0000 | op } else { 0x0f00 | op } },
                    r,
                    m,
                    false,
                    0,
                    to,
                );
            }
            return vexed(pre, op, false, r, s, m, y, 0, to);
        }
    }
    // `vfmadd213sd` and the like.
    if let Some((k, x, t)) = ["vfmadd", "vfmsub", "vfnmadd", "vfnmsub"].iter().zip(0..).find_map(|(p, k)| {
        let r = n.strip_prefix(p)?;
        let (x, t) = r.split_at_checked(r.len().checked_sub(2)?)?;
        Some((k, x, t))
    }) {
        // AMD's with a register of its own for the result.
        if let ([X(r, y), X(v, z), a, b], "", Some(t)) =
            (&o[..], x, ["ps", "pd", "ss", "sd"].iter().position(|y| *y == t))
        {
            let op = 0x3a68 + [0, 4, 16, 20][k as usize] + t as u32;
            let fits = |m: &O| {
                matches!(m, X(_, w) if w == y)
                    || matches!(m, A(m) if m.z.is_none_or(|k| k == if t > 1 { t as u32 } else { *y }))
            };
            let (w, m, i) = match (a, b) {
                (X(i, _), m) => (true, m, i),
                (m, X(i, _)) => (false, m, i),
                _ => return Err(bad()),
            };
            if y != z || t > 1 && *y != 4 || !fits(a) || !fits(b) {
                return Err(bad());
            }
            return vexed(0x66, op, w, *r, *v, m, *y, 1, to).map(|mut l| {
                l.push((i << 4) as u8);
                l
            });
        }
        let (Some(x), Some(t)) =
            (["132", "213", "231"].iter().position(|y| *y == x), ["ps", "ss", "pd", "sd"].iter().position(|y| *y == t))
        else {
            return Err(bad());
        };
        let one = t & 1 != 0;
        return match &o[..] {
            [X(r, y), X(v, z), m]
                if y == z
                    && (!one || *y == 4)
                    && (matches!(m, X(_, w) if w == y)
                        || matches!(m, A(m) if m.z.is_none_or(|k| k == if one { 2 + t as u32 / 2 } else { *y }))) =>
            {
                vexed(0x66, 0x3898 + 16 * x as u32 + 2 * k + one as u32, t > 1, *r, *v, m, *y, 0, to)
            }
            _ => Err(bad()),
        };
    }
    let vec = |pre: u32, w: bool, op: u32, r: u32, m: &O, tail: u32| put(E { pre, w, op }, r, m, false, tail, to);
    if let [A(a), b] | [b, A(a)] = &o[..] {
        if matches!(b, X(..))
            && a.z.is_some_and(|z| {
                z != match n {
                    "movd" | "vmovd" | "movss" => 2,
                    "movq" | "vmovq" | "movsd" => 3,
                    _ => z,
                }
            })
        {
            return Err(bad());
        }
    }
    match (n, &o[..]) {
        ("mov", [a, I(v)]) if matches!(a, R(..)) => {
            let R(r, z, _) = *a else { return Err(bad()) };
            if z < 3 && !fits(*v, z) {
                return Err(bad());
            }
            if z == 3 && *v == *v as i32 as i64 {
                return Ok(imm(wide(0xc7, 3, 0, a, 4)?, *v, 2));
            }
            let mut o = if z == 1 { vec![0x66] } else { vec![] };
            let rex = ((z == 3) as u8) << 3 | (r >> 3) as u8;
            if rex != 0 || low(a) {
                o.push(0x40 | rex);
            }
            o.push((if z == 0 { 0xb0 } else { 0xb8 } | r & 7) as u8);
            o.extend(&v.to_le_bytes()[..1 << z]);
            Ok(o)
        }
        ("movabs", [R(r, 3, _), I(v)]) => {
            let mut o = vec![0x48 | (*r >> 3) as u8, (0xb8 | *r & 7) as u8];
            o.extend(v.to_le_bytes());
            Ok(o)
        }
        ("mov", [a @ A(_), I(v)]) => {
            let z = size.ok_or_else(bad)?;
            if !fits(*v, z) {
                return Err(bad());
            }
            Ok(imm(gen(0xc6, z, 0, a, false, 1 << z.min(2))?, *v, z))
        }
        ("mov", [a @ (R(..) | A(_)), b @ R(..)]) if same(a, b) => {
            let R(r, z, _) = *b else { return Err(bad()) };
            gen(0x88, z, r, a, low(b), 0)
        }
        ("mov", [a @ R(..), b @ A(_)]) if same(a, b) => {
            let R(r, z, _) = *a else { return Err(bad()) };
            gen(0x8a, z, r, b, low(a), 0)
        }
        // Segment and control registers.
        ("mov", [a @ R(_, _, false), W(s)]) => {
            let R(r, z, _) = *a else { return Err(bad()) };
            let s = s.to_ascii_lowercase();
            if let Some(k) = SEGS.iter().position(|x| *x == s) {
                return if z == 0 {
                    Err(bad())
                } else {
                    wide(0x8c, z.max(2), k as u32, a, 0)
                };
            }
            let (op, k) = control(&s).ok_or_else(bad)?;
            if z != 3 {
                return Err(bad());
            }
            let _ = r;
            vec(0, false, op, k, a, 0)
        }
        ("mov", [W(s), a @ R(_, _, false)]) => {
            let R(_, z, _) = *a else { return Err(bad()) };
            let s = s.to_ascii_lowercase();
            if let Some(k) = SEGS.iter().position(|x| *x == s) {
                return if z == 0 {
                    Err(bad())
                } else {
                    wide(0x8e, z, k as u32, a, 0)
                };
            }
            let (op, k) = control(&s).ok_or_else(bad)?;
            if z != 3 {
                return Err(bad());
            }
            vec(0, false, op + 2, k, a, 0)
        }
        ("movzx" | "movsx", [a @ R(..), b]) => {
            let R(r, z, _) = *a else { return Err(bad()) };
            let s = match b {
                R(_, s, _) => *s,
                A(m) => m.z.ok_or_else(bad)?,
                _ => return Err(bad()),
            };
            if s >= z || s > 1 {
                return Err(bad());
            }
            put(
                E {
                    pre: if z == 1 { 0x66 } else { 0 },
                    w: z == 3,
                    op: if n == "movzx" { 0x0fb6 } else { 0x0fbe } + s,
                },
                r,
                b,
                low(b),
                0,
                to,
            )
        }
        ("movsxd", [R(r, z @ 2.., _), b @ (R(_, 2, _) | A(_))]) => wide(0x63, *z, *r, b, 0),
        ("lea", [R(r, z @ 1.., _), b @ A(_)]) => wide(0x8d, *z, *r, b, 0),
        ("xchg", [a, b]) if same(a, b) => {
            let z = size.ok_or_else(bad)?;
            if let (R(x, _, false), R(y, _, false)) = (a, b) {
                if z > 0 && (*x == 0 || *y == 0) && !(x == y && z == 2) {
                    let r = x | y;
                    let mut o = if z == 1 { vec![0x66] } else { vec![] };
                    let rex = ((z == 3) as u8) << 3 | (r >> 3) as u8;
                    if rex != 0 && r != 0 {
                        o.push(0x40 | rex);
                    }
                    o.push((0x90 | r & 7) as u8);
                    return Ok(o);
                }
            }
            match (a, b) {
                (R(r, ..), m) => gen(0x86, z, *r, m, low(a), 0),
                (m, R(r, ..)) => gen(0x86, z, *r, m, low(b), 0),
                _ => Err(bad()),
            }
        }
        ("test", [a @ (R(..) | A(_)), b @ R(..)]) | ("test", [b @ R(..), a @ A(_)]) if same(a, b) => {
            let R(r, z, _) = *b else { return Err(bad()) };
            gen(0x84, z, r, a, low(b), 0)
        }
        ("test", [a, I(v)]) => {
            let z = size.ok_or_else(bad)?;
            if !fits(*v, z) {
                return Err(bad());
            }
            if matches!(a, R(0, _, false)) {
                let mut o = if z == 1 {
                    vec![0x66]
                } else if z == 3 {
                    vec![0x48]
                } else {
                    vec![]
                };
                o.push(0xa8 | (z > 0) as u8);
                return Ok(imm(o, *v, z));
            }
            Ok(imm(gen(0xf6, z, 0, a, false, 1 << z.min(2))?, *v, z))
        }
        ("inc" | "dec", [a @ (R(..) | A(_))]) => gen(0xfe, size.ok_or_else(bad)?, (n == "dec") as u32, a, false, 0),
        ("imul", [R(r, z @ 1.., _), b @ (R(..) | A(_))]) => wide(0x0faf, *z, *r, b, 0),
        ("imul", [R(r, z @ 1.., _), b @ (R(..) | A(_)), I(v)]) if fits(*v, *z) => {
            if small(*v, *z) {
                Ok(imm(wide(0x6b, *z, *r, b, 1)?, *v, 0))
            } else {
                Ok(imm(wide(0x69, *z, *r, b, 1 << (*z).min(2))?, *v, *z))
            }
        }
        ("cmpxchg" | "xadd", [a @ (R(..) | A(_)), b @ R(..)]) if same(a, b) => {
            let R(r, z, _) = *b else { return Err(bad()) };
            gen(if n == "xadd" { 0x0fc0 } else { 0x0fb0 }, z, r, a, low(b), 0)
        }
        ("cmpxchg8b", [a @ A(_)]) => vec(0, false, 0x0fc7, 1, a, 0),
        ("cmpxchg16b", [a @ A(_)]) => vec(0, true, 0x0fc7, 1, a, 0),
        ("push" | "pop", [R(r, 3, _)]) => {
            let mut o = if *r > 7 { vec![0x41] } else { vec![] };
            o.push((if n == "push" { 0x50 } else { 0x58 } | *r & 7) as u8);
            Ok(o)
        }
        ("push", [I(v)]) if fits(*v, 3) => {
            if small(*v, 3) {
                Ok(vec![0x6a, *v as u8])
            } else {
                Ok(imm(vec![0x68], *v, 2))
            }
        }
        ("push", [a @ A(_)]) if size.is_none_or(|z| z == 3) => vec(0, false, 0xff, 6, a, 0),
        ("pop", [a @ A(_)]) if size.is_none_or(|z| z == 3) => vec(0, false, 0x8f, 0, a, 0),
        ("call" | "jmp", [a @ (R(_, 3, _) | A(_))]) if size.is_none_or(|z| z == 3) => {
            vec(0, false, 0xff, if n == "call" { 2 } else { 4 }, a, 0)
        }
        ("ret", [I(v @ 0..65536)]) => Ok(imm(vec![0xc2], *v, 1)),
        ("int", [I(v @ 0..256)]) => Ok(if *v == 3 { vec![0xcc] } else { vec![0xcd, *v as u8] }),
        ("xabort", [I(v @ 0..256)]) => Ok(vec![0xc6, 0xf8, *v as u8]),
        ("bswap", [R(r, z @ 2.., _)]) => {
            let mut o = vec![];
            let rex = ((*z == 3) as u8) << 3 | (*r >> 3) as u8;
            if rex != 0 {
                o.push(0x40 | rex);
            }
            o.extend([0x0f, (0xc8 | *r & 7) as u8]);
            Ok(o)
        }
        ("shld" | "shrd", [a, R(r, z @ 1.., _), c]) => {
            let op = if n == "shld" { 0x0fa4 } else { 0x0fac };
            match c {
                I(v @ 0..256) => Ok(imm(wide(op, *z, *r, a, 1)?, *v, 0)),
                R(1, 0, false) => wide(op + 1, *z, *r, a, 0),
                _ => Err(bad()),
            }
        }
        ("rdrand" | "rdseed", [a @ R(_, z @ 1.., _)]) => {
            let z = *z;
            wide(0x0fc7, z, if n == "rdrand" { 6 } else { 7 }, a, 0)
        }
        ("adcx" | "adox", [R(r, z @ 2.., _), b @ (R(..) | A(_))]) => {
            put(E { pre: if n == "adcx" { 0x66 } else { 0xf3 }, w: *z == 3, op: 0x0f38f6 }, *r, b, false, 0, to)
        }
        ("crc32", [R(r, z @ 2.., _), b]) => {
            let s = match b {
                R(_, s, _) => *s,
                A(m) => m.z.ok_or_else(bad)?,
                _ => return Err(bad()),
            };
            let mut o = if s == 1 { vec![0x66] } else { vec![] };
            o.extend(put(
                E { pre: 0xf2, w: *z == 3, op: if s == 0 { 0x0f38f0 } else { 0x0f38f1 } },
                *r,
                b,
                low(b),
                0,
                to,
            )?);
            Ok(o)
        }
        // VEX with general registers.
        ("mulx", [R(a, z @ 2.., _), R(b, _, _), m]) => vexed(0xf2, 0x38f6, *z == 3, *a, *b, m, 4, 0, to),
        ("pdep", [R(a, z @ 2.., _), R(b, _, _), m]) => vexed(0xf2, 0x38f5, *z == 3, *a, *b, m, 4, 0, to),
        ("pext", [R(a, z @ 2.., _), R(b, _, _), m]) => vexed(0xf3, 0x38f5, *z == 3, *a, *b, m, 4, 0, to),
        ("andn", [R(a, z @ 2.., _), R(b, _, _), m]) => vexed(0, 0x38f2, *z == 3, *a, *b, m, 4, 0, to),
        ("shlx" | "shrx" | "sarx" | "bzhi" | "bextr", [R(a, z @ 2.., _), m, R(b, _, _)]) => {
            let (p, op) = match n {
                "shlx" => (0x66, 0x38f7),
                "shrx" => (0xf2, 0x38f7),
                "sarx" => (0xf3, 0x38f7),
                "bzhi" => (0, 0x38f5),
                _ => (0, 0x38f7),
            };
            vexed(p, op, *z == 3, *a, *b, m, 4, 0, to)
        }
        ("rorx", [R(a, z @ 2.., _), m, I(v @ 0..256)]) => {
            Ok(imm(vexed(0xf2, 0x3af0, *z == 3, *a, 0, m, 4, 1, to)?, *v, 0))
        }
        ("ldmxcsr", [a @ A(_)]) => vec(0, false, 0x0fae, 2, a, 0),
        ("stmxcsr", [a @ A(_)]) => vec(0, false, 0x0fae, 3, a, 0),
        ("clflush", [a @ A(_)]) => vec(0, false, 0x0fae, 7, a, 0),
        ("clflushopt", [a @ A(_)]) => vec(0x66, false, 0x0fae, 7, a, 0),
        ("clwb", [a @ A(_)]) => vec(0x66, false, 0x0fae, 6, a, 0),
        ("fxsave64", [a @ A(_)]) => vec(0, true, 0x0fae, 0, a, 0),
        ("fxrstor64", [a @ A(_)]) => vec(0, true, 0x0fae, 1, a, 0),
        ("fxsave", [a @ A(_)]) => vec(0, false, 0x0fae, 0, a, 0),
        ("fxrstor", [a @ A(_)]) => vec(0, false, 0x0fae, 1, a, 0),
        ("xsave64", [a @ A(_)]) => vec(0, true, 0x0fae, 4, a, 0),
        ("xrstor64", [a @ A(_)]) => vec(0, true, 0x0fae, 5, a, 0),
        ("prefetcht0", [a @ A(_)]) => vec(0, false, 0x0f18, 1, a, 0),
        ("prefetcht1", [a @ A(_)]) => vec(0, false, 0x0f18, 2, a, 0),
        ("prefetcht2", [a @ A(_)]) => vec(0, false, 0x0f18, 3, a, 0),
        ("prefetchnta", [a @ A(_)]) => vec(0, false, 0x0f18, 0, a, 0),
        ("prefetchw", [a @ A(_)]) => vec(0, false, 0x0f0d, 1, a, 0),
        ("invlpg", [a @ A(_)]) => vec(0, false, 0x0f01, 7, a, 0),
        ("lgdt", [a @ A(_)]) => vec(0, false, 0x0f01, 2, a, 0),
        ("lidt", [a @ A(_)]) => vec(0, false, 0x0f01, 3, a, 0),
        ("sgdt", [a @ A(_)]) => vec(0, false, 0x0f01, 0, a, 0),
        ("sidt", [a @ A(_)]) => vec(0, false, 0x0f01, 1, a, 0),
        ("ltr", [a @ R(_, 1, _)]) => vec(0, false, 0x0f00, 3, a, 0),
        ("lldt", [a @ R(_, 1, _)]) => vec(0, false, 0x0f00, 2, a, 0),
        ("rdfsbase" | "rdgsbase" | "wrfsbase" | "wrgsbase", [a @ R(_, 2 | 3, _)]) => {
            let R(_, z, _) = *a else { return Err(bad()) };
            put(
                E { pre: 0xf3, w: z == 3, op: 0x0fae },
                match n {
                    "rdfsbase" => 0,
                    "rdgsbase" => 1,
                    "wrfsbase" => 2,
                    _ => 3,
                },
                a,
                false,
                0,
                to,
            )
        }
        ("fldcw", [a @ A(_)]) => vec(0, false, 0xd9, 5, a, 0),
        ("fnstcw", [a @ A(_)]) => vec(0, false, 0xd9, 7, a, 0),
        ("fstcw", [a @ A(_)]) => {
            let mut o = vec![0x9b];
            o.extend(vec(0, false, 0xd9, 7, a, 0)?);
            Ok(o)
        }
        ("fnstsw", [R(0, 1, _)]) => Ok(vec![0xdf, 0xe0]),
        ("fstsw", [R(0, 1, _)]) => Ok(vec![0x9b, 0xdf, 0xe0]),
        ("fnstenv", [a @ A(_)]) => vec(0, false, 0xd9, 6, a, 0),
        ("fld" | "fst" | "fstp", [a @ A(_)]) => {
            let k = match n {
                "fld" => 0,
                "fst" => 2,
                _ => 3,
            };
            match size {
                Some(2) => vec(0, false, 0xd9, k, a, 0),
                Some(3) => vec(0, false, 0xdd, k, a, 0),
                _ => Err(bad()),
            }
        }
        ("fld" | "fstp" | "ffree", [W(s)]) => {
            let i = s
                .to_ascii_lowercase()
                .strip_prefix("st(")
                .and_then(|s| s.strip_suffix(')'))
                .and_then(|s| s.parse::<u8>().ok())
                .filter(|i| *i < 8)
                .ok_or_else(bad)?;
            Ok(match n {
                "fld" => vec![0xd9, 0xc0 + i],
                "fstp" => vec![0xdd, 0xd8 + i],
                _ => vec![0xdd, 0xc0 + i],
            })
        }
        ("in", [R(0, z @ 0..=2, false), p]) => {
            let mut o = if *z == 1 { vec![0x66] } else { vec![] };
            match p {
                R(2, 1, _) => o.push(0xec | (*z > 0) as u8),
                I(v @ 0..256) => o.extend([0xe4 | (*z > 0) as u8, *v as u8]),
                _ => return Err(bad()),
            }
            Ok(o)
        }
        ("out", [p, R(0, z @ 0..=2, false)]) => {
            let mut o = if *z == 1 { vec![0x66] } else { vec![] };
            match p {
                R(2, 1, _) => o.push(0xee | (*z > 0) as u8),
                I(v @ 0..256) => o.extend([0xe6 | (*z > 0) as u8, *v as u8]),
                _ => return Err(bad()),
            }
            Ok(o)
        }
        // Between vectors and the rest.
        ("movd", [X(r, 4), b @ (R(_, 2, _) | A(_))]) => vec(0x66, false, 0x0f6e, *r, b, 0),
        ("movd", [a @ (R(_, 2, _) | A(_)), X(r, 4)]) => vec(0x66, false, 0x0f7e, *r, a, 0),
        ("movq", [X(r, 4), b @ R(_, 3, _)]) => vec(0x66, true, 0x0f6e, *r, b, 0),
        ("movq", [a @ R(_, 3, _), X(r, 4)]) => vec(0x66, true, 0x0f7e, *r, a, 0),
        ("movq", [X(r, 4), b @ (X(_, 4) | A(_))]) => vec(0xf3, false, 0x0f7e, *r, b, 0),
        ("movq", [a @ A(_), X(r, 4)]) => vec(0x66, false, 0x0fd6, *r, a, 0),
        ("vmovd", [X(r, 4), b @ (R(_, 2, _) | A(_))]) => vexed(0x66, 0x6e, false, *r, 0, b, 4, 0, to),
        ("vmovd", [a @ (R(_, 2, _) | A(_)), X(r, 4)]) => vexed(0x66, 0x7e, false, *r, 0, a, 4, 0, to),
        ("vmovq", [X(r, 4), b @ R(_, 3, _)]) => vexed(0x66, 0x6e, true, *r, 0, b, 4, 0, to),
        ("vmovq", [a @ R(_, 3, _), X(r, 4)]) => vexed(0x66, 0x7e, true, *r, 0, a, 4, 0, to),
        ("vmovq", [X(r, 4), b @ (X(_, 4) | A(_))]) => vexed(0xf3, 0x7e, false, *r, 0, b, 4, 0, to),
        ("vmovq", [a @ A(_), X(r, 4)]) => vexed(0x66, 0xd6, false, *r, 0, a, 4, 0, to),
        ("movntss" | "movntsd", [a @ A(m), X(r, 4)]) if m.z.is_none_or(|z| z == if n == "movntss" { 2 } else { 3 }) => {
            vec(if n == "movntss" { 0xf3 } else { 0xf2 }, false, 0x0f2b, *r, a, 0)
        }
        ("movnti", [a @ A(m), R(r, z @ 2.., _)]) if m.z.is_none_or(|k| k == *z) => {
            put(E { pre: 0, w: *z == 3, op: 0x0fc3 }, *r, a, false, 0, to)
        }
        ("movss" | "movsd", [X(r, 4), b @ (X(_, 4) | A(_))]) => {
            vec(if n == "movss" { 0xf3 } else { 0xf2 }, false, 0x0f10, *r, b, 0)
        }
        ("movss" | "movsd", [a @ A(_), X(r, 4)]) => {
            vec(if n == "movss" { 0xf3 } else { 0xf2 }, false, 0x0f11, *r, a, 0)
        }
        ("pmovmskb", [R(r, 2 | 3, _), b @ X(_, 4)]) => vec(0x66, false, 0x0fd7, *r, b, 0),
        ("vpmovmskb", [R(r, 2 | 3, _), b @ X(_, _)]) => {
            let X(_, y) = *b else { return Err(bad()) };
            vexed(0x66, 0xd7, false, *r, 0, b, y, 0, to)
        }
        ("cvtsi2sd" | "cvtsi2ss", [X(r, 4), b @ (R(_, 2 | 3, _) | A(_))]) => {
            let z = size.ok_or_else(bad)?;
            if z < 2 {
                return Err(bad());
            }
            vec(if n == "cvtsi2sd" { 0xf2 } else { 0xf3 }, z == 3, 0x0f2a, *r, b, 0)
        }
        ("cvtsd2si" | "cvtss2si" | "cvttsd2si" | "cvttss2si", [R(r, z @ 2.., _), b @ (X(_, 4) | A(_))]) => vec(
            if n.contains("sd2") { 0xf2 } else { 0xf3 },
            *z == 3,
            if n.contains("tt") { 0x0f2c } else { 0x0f2d },
            *r,
            b,
            0,
        ),
        ("pshufd", [X(r, 4), b @ (X(_, 4) | A(_)), I(v @ 0..256)]) => {
            Ok(imm(vec(0x66, false, 0x0f70, *r, b, 1)?, *v, 0))
        }
        _ => Err(bad()),
    }
}
const SEGS: [&str; 6] = ["es", "cs", "ss", "ds", "fs", "gs"];
fn control(s: &str) -> Option<(u32, u32)> {
    let (a, n) = s.split_at_checked(2)?;
    let n = n.parse().ok().filter(|n| *n < 9)?;
    match a {
        "cr" => Some((0x0f20, n)),
        "dr" if n < 8 => Some((0x0f21, n)),
        _ => None,
    }
}
/// With VEX: `r`, `v`, `m` the operands, `y` 5 for 256 bits; `op` with 0x38 or 0x3a before it, or 0x0f if nothing.
fn vexed(
    pre: u32,
    op: u32,
    w: bool,
    r: u32,
    v: u32,
    m: &O,
    y: u32,
    tail: u32,
    to: &dyn Fn(&str) -> Result<i64, String>,
) -> Result<Vec<u8>, String> {
    let (x, b) = match m {
        R(n, ..) | X(n, _) => (0, *n),
        A(m) => (m.index.unwrap_or(0), m.base.unwrap_or(0)),
        _ => return Err("invalid operand".into()),
    };
    let p = match pre {
        0 => 0,
        0x66 => 1,
        0xf3 => 2,
        _ => 3,
    };
    let map = match op >> 8 {
        0x38 => 2,
        0x3a => 3,
        _ => 1,
    };
    let last = (!v & 15) << 3 | (y == 5) as u32 * 4 | p;
    let mut o = if x < 8 && b < 8 && map == 1 && !w {
        vec![0xc5, ((r < 8) as u32 * 128 | last) as u8]
    } else {
        vec![
            0xc4,
            ((r < 8) as u32 * 128 | (x < 8) as u32 * 64 | (b < 8) as u32 * 32 | map) as u8,
            ((w as u32) << 7 | last) as u8,
        ]
    };
    o.push(op as u8);
    rest(&mut o, r, m, tail, to)?;
    Ok(o)
}
