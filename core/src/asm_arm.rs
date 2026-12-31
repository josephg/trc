//! A small assembler for arm64: what `asm!` in crates uses, see docs/design/simd.md. One line in, one word out.
use crate::{arm64::logimm, asm::*};

/// An operand.
#[derive(Clone, Debug, PartialEq)]
enum O {
    /// A general register: number, 64 bits, is it `sp`?
    R(u32, bool, bool),
    /// `q0`, `d0`, `s0`, `h0`, `b0`: number and log2 of the bytes.
    F(u32, u32),
    /// `v0.8h`: number, log2 of the bytes of a lane, 128 bits.
    V(u32, u32, bool),
    /// `v0.h[1]`.
    L(u32, u32, u32),
    I(i64),
    /// `[x0, #8]!` and others: base, offset, 1 before or 2 after.
    M(u32, i64, u32),
    /// `[x0, w1, uxtw #2]`: base, index, option, amount if given.
    X(u32, u32, u32, Option<i64>),
    /// `lsl #3`, `uxtw`: 0 lsl, 1 lsr, 2 asr, 3 ror; 8 + option. The amount.
    S(u32, i64),
    W(String),
}
use O::*;
type R = Result<u32, crate::asm::Refused>;
const CONDS: [&str; 18] =
    ["eq", "ne", "hs", "lo", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt", "le", "al", "nv", "cs", "cc"];
fn cond(s: &str) -> Option<u32> {
    CONDS.iter().position(|c| *c == s).map(|i| match i {
        16 => 2,
        17 => 3,
        i => i as u32,
    })
}
/// op0, op1, CRn, CRm, op2.
const REGS: &[(&str, [u32; 5])] = &[
    ("nzcv", [3, 3, 4, 2, 0]),
    ("daif", [3, 3, 4, 2, 1]),
    ("dit", [3, 3, 4, 2, 5]),
    ("ssbs", [3, 3, 4, 2, 6]),
    ("fpcr", [3, 3, 4, 4, 0]),
    ("fpsr", [3, 3, 4, 4, 1]),
    ("tpidr_el0", [3, 3, 13, 0, 2]),
    ("tpidrro_el0", [3, 3, 13, 0, 3]),
    ("tpidr_el1", [3, 0, 13, 0, 4]),
    ("tpidr2_el0", [3, 3, 13, 0, 5]),
    ("cntfrq_el0", [3, 3, 14, 0, 0]),
    ("cntpct_el0", [3, 3, 14, 0, 1]),
    ("cntvct_el0", [3, 3, 14, 0, 2]),
    ("cntvctss_el0", [3, 3, 14, 0, 6]),
    ("ctr_el0", [3, 3, 0, 0, 1]),
    ("dczid_el0", [3, 3, 0, 0, 7]),
    ("rndr", [3, 3, 2, 4, 0]),
    ("rndrrs", [3, 3, 2, 4, 1]),
    ("midr_el1", [3, 0, 0, 0, 0]),
    ("mpidr_el1", [3, 0, 0, 0, 5]),
    ("revidr_el1", [3, 0, 0, 0, 6]),
    ("currentel", [3, 0, 4, 2, 2]),
    ("sctlr_el1", [3, 0, 1, 0, 0]),
    ("pmccntr_el0", [3, 3, 9, 13, 0]),
    ("id_aa64pfr0_el1", [3, 0, 0, 4, 0]),
    ("id_aa64pfr1_el1", [3, 0, 0, 4, 1]),
    ("id_aa64zfr0_el1", [3, 0, 0, 4, 4]),
    ("id_aa64smfr0_el1", [3, 0, 0, 4, 5]),
    ("id_aa64dfr0_el1", [3, 0, 0, 5, 0]),
    ("id_aa64isar0_el1", [3, 0, 0, 6, 0]),
    ("id_aa64isar1_el1", [3, 0, 0, 6, 1]),
    ("id_aa64isar2_el1", [3, 0, 0, 6, 2]),
    ("id_aa64isar3_el1", [3, 0, 0, 6, 3]),
    ("id_aa64mmfr0_el1", [3, 0, 0, 7, 0]),
    ("id_aa64mmfr1_el1", [3, 0, 0, 7, 1]),
    ("id_aa64mmfr2_el1", [3, 0, 0, 7, 2]),
    ("id_aa64mmfr3_el1", [3, 0, 0, 7, 3]),
];
fn sysreg(s: &str) -> Option<u32> {
    let r = REGS.iter().find(|r| r.0 == s).map(|r| r.1).or_else(|| {
        let l: Vec<u32> = s
            .strip_prefix('s')?
            .split('_')
            .map(|x| x.trim_start_matches('c').parse().ok())
            .collect::<Option<_>>()?;
        l.try_into().ok()
    })?;
    if r[0] < 2 || r[0] > 3 || r[1] > 7 || r[2] > 15 || r[3] > 15 || r[4] > 7 {
        return None;
    }
    Some((r[0] - 2) << 19 | r[1] << 16 | r[2] << 12 | r[3] << 8 | r[4] << 5)
}
const BARRIERS: [(&str, u32); 12] = [
    ("sy", 15),
    ("st", 14),
    ("ld", 13),
    ("ish", 11),
    ("ishst", 10),
    ("ishld", 9),
    ("nsh", 7),
    ("nshst", 6),
    ("nshld", 5),
    ("osh", 3),
    ("oshst", 2),
    ("oshld", 1),
];

/// `x1`, `wzr`, `sp`, `v0.8h` and so on.
fn reg(s: &str) -> Option<O> {
    match s {
        "sp" => return Some(R(31, true, true)),
        "wsp" => return Some(R(31, false, true)),
        "xzr" => return Some(R(31, true, false)),
        "wzr" => return Some(R(31, false, false)),
        "lr" => return Some(R(30, true, false)),
        "fp" => return Some(R(29, true, false)),
        _ => {}
    }
    let num = |t: &str| {
        t.parse::<u32>()
            .ok()
            .filter(|n| *n < 32 && (t.len() == 1 || !t.starts_with('0')))
    };
    let (c, t) = s.split_at_checked(1)?;
    if c == "x" || c == "w" {
        return num(t).filter(|n| *n < 31).map(|n| R(n, c == "x", false));
    }
    if let Some(z) = "bhsdq".find(c) {
        return num(t).map(|n| F(n, z as u32));
    }
    if c != "v" {
        return None;
    }
    let (n, l) = t.split_once('.')?;
    let n = num(n)?;
    if let Some((c, i)) = l.split_once('[') {
        let z = "bhsd".find(c).filter(|_| c.len() == 1)? as u32;
        let i: u32 = i.strip_suffix(']')?.parse().ok()?;
        return (i < 16 >> z).then_some(L(n, z, i));
    }
    let (c, z) = l.split_at_checked(l.len().checked_sub(1)?)?;
    let z = "bhsd".find(z)? as u32;
    let c: u32 = c.parse().ok()?;
    match c << z {
        16 => Some(V(n, z, true)),
        8 => Some(V(n, z, false)),
        _ => None,
    }
}
fn shift(s: &str) -> Option<O> {
    let (n, a) = s
        .split_once(char::is_whitespace)
        .or_else(|| s.find('#').map(|i| s.split_at(i)))
        .unwrap_or((s, ""));
    let k =
        ["lsl", "lsr", "asr", "ror", "", "", "", "", "uxtb", "uxth", "uxtw", "uxtx", "sxtb", "sxth", "sxtw", "sxtx"]
            .iter()
            .position(|x| *x == n && !n.is_empty())?;
    let a = a.trim();
    if a.is_empty() {
        return (k >= 8).then_some(S(k as u32, 0));
    }
    Some(S(k as u32, num(a.strip_prefix('#').unwrap_or(a))?))
}
fn operand(s: &str) -> Result<O, crate::asm::Refused> {
    let bad = || crate::asm::Refused::from(format!("invalid operand `{s}`"));
    if let Some(t) = s.strip_prefix('#') {
        return num(t).map(I).ok_or_else(bad);
    }
    if let Some(t) = s.strip_prefix('[') {
        let (t, w) = if let Some(t) = t.strip_suffix("]!") {
            (t, 1)
        } else {
            (t.strip_suffix(']').ok_or_else(bad)?, 0)
        };
        let l = split(t);
        let Some(R(b, true, _)) = reg(&l[0]) else {
            return Err(bad().into());
        };
        if b == 31 && l[0] != "sp" {
            return Err(bad().into());
        }
        if l.len() == 1 {
            return Ok(M(b, 0, w));
        }
        if let Some(R(i, x, false)) = reg(&l[1]) {
            if w != 0 || l.len() > 3 {
                return Err(bad().into());
            }
            let (o, n) = match l.get(2) {
                None => (3, None),
                Some(s) => match shift(s) {
                    Some(S(0, n)) => (3, Some(n)),
                    Some(S(k @ (10 | 11 | 14 | 15), n)) => (k - 8, s.contains('#').then_some(n)),
                    _ => return Err(bad().into()),
                },
            };
            if x != (o & 1 != 0) {
                return Err(bad().into());
            }
            return Ok(X(b, i, o, n));
        }
        if l.len() != 2 {
            return Err(bad().into());
        }
        return num(l[1].strip_prefix('#').unwrap_or(&l[1])).map(|n| M(b, n, w)).ok_or_else(bad);
    }
    if let Some(r) = reg(s) {
        return Ok(r);
    }
    if let Some(x) = shift(s) {
        return Ok(x);
    }
    if let Some(n) = num(s) {
        return Ok(I(n));
    }
    Ok(W(s.to_string()))
}
/// The size of a load or store by the end of its name: `b`, `h`, or that of the register.
fn width(s: &str, x: bool) -> Option<u32> {
    match s {
        "" => Some(2 + x as u32),
        "b" if !x => Some(0),
        "h" if !x => Some(1),
        _ => None,
    }
}
/// Acquire and release at the end of the name of an atomic operation, and its size.
fn order(s: &str, x: bool) -> Option<(u32, u32, u32)> {
    let (o, s) = if let Some(s) = s.strip_prefix("al") {
        ((1, 1), s)
    } else if let Some(s) = s.strip_prefix('a') {
        ((1, 0), s)
    } else if let Some(s) = s.strip_prefix('l') {
        ((0, 1), s)
    } else {
        ((0, 0), s)
    };
    Some((o.0, o.1, width(s, x)?))
}

/// The bits that say of which size the floats are: `h`, `s` or `d`.
fn kind(lg: &u32) -> u32 {
    [3, 0, 1][*lg as usize - 1]
}
/// The word of instruction `n` with the operands `l`. `to(label)`: how far it is, in bytes.
pub fn one(n: &str, l: &[String], to: &dyn Fn(&str) -> Result<i64, crate::asm::Refused>) -> R {
    let bad = || crate::asm::Refused::from(format!("invalid operands for instruction `{n}`, or it is not known here"));
    if let Some(c) = n.strip_prefix("b.") {
        let [a] = l else { return Err(bad().into()) };
        let d = near(to(a)?, 19)?;
        return Ok(0x5400_0000 | d << 5 | cond(c).ok_or_else(bad)?);
    }
    match n {
        "b" | "bl" => {
            let [a] = l else { return Err(bad().into()) };
            return Ok(if n == "b" { 0x1400_0000 } else { 0x9400_0000 } | near(to(a)?, 26)?);
        }
        "cbz" | "cbnz" => {
            let [r, a] = l else { return Err(bad().into()) };
            let Some(R(r, x, false)) = reg(r) else {
                return Err(bad().into());
            };
            return Ok(0x3400_0000 | (x as u32) << 31 | ((n == "cbnz") as u32) << 24 | near(to(a)?, 19)? << 5 | r);
        }
        "tbz" | "tbnz" => {
            let [r, i, a] = l else { return Err(bad().into()) };
            let (Some(R(r, x, false)), Ok(I(i))) = (reg(r), operand(i)) else {
                return Err(bad().into());
            };
            if i < 0 || i > if x { 63 } else { 31 } {
                return Err(bad().into());
            }
            return Ok(0x3600_0000
                | (i as u32 >> 5) << 31
                | ((n == "tbnz") as u32) << 24
                | (i as u32 & 31) << 19
                | near(to(a)?, 14)? << 5
                | r);
        }
        "adr" => {
            let [r, a] = l else { return Err(bad().into()) };
            let Some(R(r, true, false)) = reg(r) else {
                return Err(bad().into());
            };
            let d = to(a)?;
            if !(-(1 << 20)..1 << 20).contains(&d) {
                return Err(bad().into());
            }
            let d = d as u32;
            return Ok(0x1000_0000 | (d & 3) << 29 | (d >> 2 & 0x7ffff) << 5 | r);
        }
        _ => {}
    }
    let o: Vec<O> = l.iter().map(|x| operand(x)).collect::<Result<_, _>>()?;
    let sf = |x: bool| (x as u32) << 31;
    // Three registers, or two if the first is also the second: like the assemblers do for none of these.
    Ok(match (n, &o[..]) {
        ("nop", []) => 0xd503_201f,
        ("yield", []) => 0xd503_203f,
        ("wfe", []) => 0xd503_205f,
        ("wfi", []) => 0xd503_207f,
        ("sev", []) => 0xd503_209f,
        ("sevl", []) => 0xd503_20bf,
        ("csdb", []) => 0xd503_229f,
        ("clrex", []) => 0xd503_3f5f,
        ("sb", []) => 0xd503_30ff,
        ("eret", []) => 0xd69f_03e0,
        ("paciasp", []) => 0xd503_233f,
        ("autiasp", []) => 0xd503_23bf,
        ("pacibsp", []) => 0xd503_237f,
        ("autibsp", []) => 0xd503_23ff,
        ("xpaclri", []) => 0xd503_20ff,
        ("bti", []) => 0xd503_241f,
        ("bti", [W(s)]) => {
            0xd503_241f
                | match &s[..] {
                    "c" => 1,
                    "j" => 2,
                    "jc" => 3,
                    _ => return Err(bad().into()),
                } << 6
        }
        ("hint", [I(i @ 0..128)]) => 0xd503_201f | (*i as u32) << 5,
        ("isb", []) => 0xd503_3fdf,
        ("isb", [W(s)]) if s == "sy" => 0xd503_3fdf,
        ("isb", [I(i @ 0..16)]) => 0xd503_30df | (*i as u32) << 8,
        ("dmb" | "dsb", [W(_) | I(0..16)]) => {
            let v = match &o[0] {
                W(s) => BARRIERS.iter().find(|b| b.0 == s).ok_or_else(bad)?.1,
                I(i) => *i as u32,
                _ => 0,
            };
            (if n == "dmb" { 0xd503_30bf } else { 0xd503_309f }) | v << 8
        }
        ("svc" | "hvc" | "smc" | "brk" | "hlt" | "udf", [I(i @ 0..65536)]) => {
            *i as u32 * if n == "udf" { 1 } else { 32 }
                | match n {
                    "svc" => 0xd400_0001,
                    "hvc" => 0xd400_0002,
                    "smc" => 0xd400_0003,
                    "brk" => 0xd420_0000,
                    "hlt" => 0xd440_0000,
                    _ => 0,
                }
        }
        ("ret", []) => 0xd65f_03c0,
        ("ret" | "br" | "blr", [R(r, true, false)]) => {
            (match n {
                "ret" => 0xd65f_0000,
                "br" => 0xd61f_0000,
                _ => 0xd63f_0000,
            }) | r << 5
        }
        ("mrs", [R(r, true, false), W(s)]) => 0xd530_0000 | sysreg(s).ok_or_else(bad)? | r,
        ("msr", [W(s), R(r, true, false)]) => 0xd510_0000 | sysreg(s).ok_or_else(bad)? | r,
        ("msr", [W(s), I(i @ 0..16)]) => {
            let (a, b) = match &s[..] {
                "dit" => (3, 2),
                "ssbs" => (3, 1),
                "daifset" => (3, 6),
                "daifclr" => (3, 7),
                "pan" => (0, 4),
                "uao" => (0, 3),
                "spsel" => (0, 5),
                _ => return Err(bad().into()),
            };
            0xd500_401f | a << 16 | (*i as u32) << 8 | b << 5
        }
        ("dc" | "ic", [W(s), R(r, true, false)]) => {
            let (a, m, b) = match (n, &s[..]) {
                ("dc", "zva") => (3, 4, 1),
                ("dc", "ivac") => (0, 6, 1),
                ("dc", "cvac") => (3, 10, 1),
                ("dc", "cvau") => (3, 11, 1),
                ("dc", "civac") => (3, 14, 1),
                ("dc", "cvap") => (3, 12, 1),
                ("ic", "ivau") => (3, 5, 1),
                _ => return Err(bad().into()),
            };
            0xd508_7000 | a << 16 | m << 8 | b << 5 | r
        }
        ("ic", [W(s)]) => match &s[..] {
            "iallu" => 0xd508_751f,
            "ialluis" => 0xd508_711f,
            _ => return Err(bad().into()),
        },
        ("prfm", [W(s), M(b, i, 0)]) if i & 7 == 0 && (0..32768).contains(i) => {
            let v = (|| {
                let (a, r) = s.split_at_checked(3)?;
                let (l, k) = r.split_at_checked(2)?;
                Some(
                    ["pld", "pli", "pst"].iter().position(|x| *x == a)? << 3
                        | ["l1", "l2", "l3"].iter().position(|x| *x == l)? << 1
                        | ["keep", "strm"].iter().position(|x| *x == k)?,
                )
            })()
            .ok_or_else(bad)?;
            0xf980_0000 | (*i as u32 >> 3) << 10 | b << 5 | v as u32
        }
        // Between registers.
        ("mov", [R(d, x, ds), R(m, y, ms)]) if x == y => {
            if *ds || *ms {
                0x1100_0000 | sf(*x) | m << 5 | d
            } else {
                0x2a00_03e0 | sf(*x) | m << 16 | d
            }
        }
        ("mov", [R(d, x, _), I(i)]) => {
            let v = if *x {
                *i as u64
            } else {
                if !(-(1i64 << 31)..1 << 32).contains(i) {
                    return Err(bad().into());
                }
                *i as u32 as u64
            };
            let all = if *x { u64::MAX } else { u32::MAX as u64 };
            let hw = |v: u64| {
                (0..if *x { 4 } else { 2 })
                    .find(|h| v & !(0xffff << (16 * h)) == 0)
                    .map(|h| h << 21 | ((v >> (16 * h)) as u32) << 5)
            };
            if let Some(h) = hw(v) {
                0x5280_0000 | sf(*x) | h | d
            } else if let Some(h) = hw(!v & all) {
                0x1280_0000 | sf(*x) | h | d
            } else if let Some(e) = logimm(v, *x) {
                0x3200_03e0 | sf(*x) | e | d
            } else {
                return Err(format!("`{}` does not fit into one instruction", l[1]).into());
            }
        }
        ("movz" | "movk" | "movn", [R(d, x, false), I(i @ 0..65536), r @ ..]) => {
            let h = match r {
                [] => 0,
                [S(0, h)] if h & 15 == 0 && *h < if *x { 64 } else { 32 } => *h as u32 / 16,
                _ => return Err(bad().into()),
            };
            (match n {
                "movz" => 0x5280_0000,
                "movk" => 0x7280_0000,
                _ => 0x1280_0000,
            }) | sf(*x)
                | h << 21
                | (*i as u32) << 5
                | d
        }
        ("mov", [V(d, 0, q), V(m, 0, p)]) if p == q => 0x0ea0_1c00 | (*q as u32) << 30 | m << 16 | m << 5 | d,
        ("mov" | "umov", [R(d, x, false), L(v, z, i)]) if *z == 2 + *x as u32 || n == "umov" && !x && *z < 2 => {
            0x0e00_3c00 | (*x as u32) << 30 | (i << 1 | 1) << z << 16 | v << 5 | d
        }
        ("smov", [R(d, x, false), L(v, z, i)]) if *z < 2 + *x as u32 => {
            0x0e00_2c00 | (*x as u32) << 30 | (i << 1 | 1) << z << 16 | v << 5 | d
        }
        ("mov" | "ins", [L(v, z, i), R(s, x, false)]) if (*z == 3) == *x => {
            0x4e00_1c00 | (i << 1 | 1) << z << 16 | s << 5 | v
        }
        ("mov" | "ins", [L(v, z, i), L(s, y, j)]) if z == y => {
            0x6e00_0400 | (i << 1 | 1) << z << 16 | (j << z) << 11 | s << 5 | v
        }
        ("dup", [V(d, z, q), R(s, x, false)]) if (*z == 3) == *x => {
            0x0e00_0c00 | (*q as u32) << 30 | 1 << z << 16 | s << 5 | d
        }
        ("dup", [V(d, z, q), L(s, y, i)]) if z == y => {
            0x0e00_0400 | (*q as u32) << 30 | (i << 1 | 1) << z << 16 | s << 5 | d
        }
        ("movi", [V(d, 0, q), I(i @ 0..256)]) => {
            0x0f00_e400 | (*q as u32) << 30 | (*i as u32 >> 5) << 16 | (*i as u32 & 31) << 5 | d
        }
        ("fmov", [F(d, a @ 1..=3), F(s, b)]) if a == b => 0x1e20_4000 | kind(a) << 22 | s << 5 | d,
        ("fmov", [F(d, a @ (2 | 3)), R(s, x, false)]) if *a == 2 + *x as u32 => {
            0x1e27_0000 | sf(*x) | kind(a) << 22 | s << 5 | d
        }
        ("fmov", [R(d, x, false), F(s, a @ (2 | 3))]) if *a == 2 + *x as u32 => {
            0x1e26_0000 | sf(*x) | kind(a) << 22 | s << 5 | d
        }
        (
            "fcvtzs" | "fcvtzu" | "fcvtns" | "fcvtnu" | "fcvtms" | "fcvtmu" | "fcvtps" | "fcvtpu",
            [R(d, x, false), F(s, a @ 1..=3)],
        ) => {
            0x1e20_0000
                | sf(*x)
                | kind(a) << 22
                | match &n[4..5] {
                    "n" => 0,
                    "p" => 1,
                    "m" => 2,
                    _ => 3,
                } << 19
                | (n.ends_with('u') as u32) << 16
                | s << 5
                | d
        }
        ("fjcvtzs", [R(d, false, false), F(s, 3)]) => 0x1e7e_0000 | s << 5 | d,
        ("scvtf" | "ucvtf", [F(d, a @ 1..=3), R(s, x, false)]) => {
            0x1e22_0000 | sf(*x) | kind(a) << 22 | ((n == "ucvtf") as u32) << 16 | s << 5 | d
        }
        ("fcvt", [F(d, a @ 1..=3), F(s, b @ 1..=3)]) if a != b => {
            0x1e22_4000 | kind(b) << 22 | kind(a) << 15 | s << 5 | d
        }
        (
            "fsqrt" | "fabs" | "fneg" | "frintn" | "frintp" | "frintm" | "frintz" | "frinta" | "frintx" | "frinti",
            [F(d, a @ 1..=3), F(s, b)],
        ) if a == b => {
            0x1e20_4000
                | kind(a) << 22
                | match n {
                    "fabs" => 1,
                    "fneg" => 2,
                    "fsqrt" => 3,
                    "frintn" => 8,
                    "frintp" => 9,
                    "frintm" => 10,
                    "frintz" => 11,
                    "frinta" => 12,
                    "frintx" => 14,
                    _ => 15,
                } << 15
                | s << 5
                | d
        }
        (
            "fadd" | "fsub" | "fmul" | "fdiv" | "fmax" | "fmin" | "fmaxnm" | "fminnm" | "fnmul",
            [F(d, a @ 1..=3), F(s, b), F(m, c)],
        ) if a == b && b == c => {
            0x1e20_0800
                | kind(a) << 22
                | m << 16
                | match n {
                    "fmul" => 0,
                    "fdiv" => 1,
                    "fadd" => 2,
                    "fsub" => 3,
                    "fmax" => 4,
                    "fmin" => 5,
                    "fmaxnm" => 6,
                    "fminnm" => 7,
                    _ => 8,
                } << 12
                | s << 5
                | d
        }
        ("fmadd" | "fmsub" | "fnmadd" | "fnmsub", [F(d, a @ 1..=3), F(s, b), F(m, c), F(r, e)])
            if a == b && b == c && c == e =>
        {
            0x1f00_0000
                | kind(a) << 22
                | (n.starts_with("fn") as u32) << 21
                | m << 16
                | (n.ends_with("sub") as u32) << 15
                | r << 10
                | s << 5
                | d
        }
        ("fcmp" | "fcmpe", [F(s, a @ 1..=3), F(m, b)]) if a == b => {
            0x1e20_2000 | kind(a) << 22 | m << 16 | s << 5 | ((n == "fcmpe") as u32) << 4
        }
        ("fadd" | "fsub" | "fmul" | "fdiv", [V(d, a @ 1..=3, q), V(s, b, p), V(m, c, r)])
            if a == b && b == c && p == q && q == r && (*q || *a < 3) =>
        {
            let (half, others) = match n {
                "fadd" => (0x0e40_1400, 0x0e20_d400),
                "fsub" => (0x0ec0_1400, 0x0ea0_d400),
                "fmul" => (0x2e40_1c00, 0x2e20_dc00),
                _ => (0x2e40_3c00, 0x2e20_fc00),
            };
            (if *a == 1 { half } else { others | (a - 2) << 22 }) | (*q as u32) << 30 | m << 16 | s << 5 | d
        }
        ("fcvtl" | "fcvtl2", [V(d, a @ (2 | 3), true), V(s, b, q)]) if b + 1 == *a && *q == (n == "fcvtl2") => {
            0x0e21_7800 | (*q as u32) << 30 | (a - 2) << 22 | s << 5 | d
        }
        ("fcvtn" | "fcvtn2", [V(d, b, q), V(s, a @ (2 | 3), true)]) if b + 1 == *a && *q == (n == "fcvtn2") => {
            0x0e21_6800 | (*q as u32) << 30 | (a - 2) << 22 | s << 5 | d
        }
        ("cnt", [V(d, 0, q), V(s, 0, p)]) if p == q => 0x0e20_5800 | (*q as u32) << 30 | s << 5 | d,
        ("mvn" | "not", [V(d, 0, q), V(s, 0, p)]) if p == q => 0x2e20_5800 | (*q as u32) << 30 | s << 5 | d,
        ("neg" | "abs", [V(d, z, q), V(s, y, p)]) if p == q && y == z && (*q || *z < 3) => {
            0x0e20_b800 | ((n == "neg") as u32) << 29 | (*q as u32) << 30 | z << 22 | s << 5 | d
        }
        ("addv", [F(d, z), V(s, y, q)]) if z == y && (*z < 2 || *z == 2 && *q) => {
            0x0e31_b800 | (*q as u32) << 30 | z << 22 | s << 5 | d
        }
        ("shrn" | "shrn2", [V(d, z, q), V(s, y, true), I(i)])
            if *q == (n == "shrn2") && z + 1 == *y && *i > 0 && *i <= 8 << z =>
        {
            0x0f00_8400 | (*q as u32) << 30 | ((16 << z) - *i as u32) << 16 | s << 5 | d
        }
        ("add" | "sub" | "cmeq" | "cmgt" | "cmge" | "cmhi" | "cmhs", [V(d, z, q), V(s, y, p), V(m, x, r)])
            if z == y && y == x && p == q && q == r && (*q || *z < 3) =>
        {
            0x0e20_0400
                | match n {
                    "add" => 0x8000,
                    "sub" => 0x2000_8000,
                    "cmeq" => 0x2000_8800,
                    "cmgt" => 0x3000,
                    "cmge" => 0x3800,
                    "cmhi" => 0x2000_3000,
                    _ => 0x2000_3800,
                }
                | (*q as u32) << 30
                | z << 22
                | m << 16
                | s << 5
                | d
        }
        ("and" | "orr" | "eor" | "bic" | "orn" | "bsl" | "bit" | "bif", [V(d, 0, q), V(s, 0, p), V(m, 0, r)])
            if p == q && q == r =>
        {
            0x0e20_1c00
                | match n {
                    "and" => 0,
                    "bic" => 1 << 22,
                    "orr" => 2 << 22,
                    "orn" => 3 << 22,
                    "eor" => 1 << 29,
                    "bsl" => 1 << 29 | 1 << 22,
                    "bit" => 1 << 29 | 2 << 22,
                    _ => 1 << 29 | 3 << 22,
                }
                | (*q as u32) << 30
                | m << 16
                | s << 5
                | d
        }
        ("aese" | "aesd" | "aesmc" | "aesimc", [V(d, 0, true), V(s, 0, true)]) => {
            0x4e28_4800
                | match n {
                    "aese" => 0,
                    "aesd" => 1,
                    "aesmc" => 2,
                    _ => 3,
                } << 12
                | s << 5
                | d
        }
        // Sums. `cmp` and `neg` have a register less.
        ("cmp" | "cmn", [R(a, x, s), r @ ..]) if !r.is_empty() => {
            return sum(if n == "cmp" { 3 } else { 1 }, (31, *x, false), (*a, *s), r).ok_or_else(bad)
        }
        ("neg" | "negs", [R(d, x, false), r @ ..]) if matches!(r, [R(..), ..]) => {
            return sum(2 | (n == "negs") as u32, (*d, *x, false), (31, false), r).ok_or_else(bad)
        }
        ("add" | "adds" | "sub" | "subs", [R(d, x, ds), R(a, y, s), r @ ..])
            if x == y && !r.is_empty() && !(*ds && n.len() == 4) =>
        {
            return sum((n.starts_with('s') as u32) << 1 | (n.len() == 4) as u32, (*d, *x, *ds), (*a, *s), r)
                .ok_or_else(bad)
        }
        ("adc" | "adcs" | "sbc" | "sbcs", [R(d, x, false), R(a, y, false), R(b, z, false)]) if x == y && y == z => {
            0x1a00_0000
                | sf(*x)
                | ((n[..1] == *"s") as u32) << 30
                | ((n.len() == 4) as u32) << 29
                | b << 16
                | a << 5
                | d
        }
        ("ngc" | "ngcs", [R(d, x, false), R(b, z, false)]) if x == z => {
            0x5a00_03e0 | sf(*x) | ((n.len() == 4) as u32) << 29 | b << 16 | d
        }
        // Bits.
        ("mvn", [R(d, x, false), r @ ..]) if !r.is_empty() => {
            return bits(1, true, (*d, *x, false), 31, r).ok_or_else(bad)
        }
        ("tst", [R(a, x, false), r @ ..]) if !r.is_empty() => {
            return bits(3, false, (31, *x, false), *a, r).ok_or_else(bad)
        }
        ("and" | "ands" | "orr" | "eor" | "bic" | "bics" | "orn" | "eon", [R(d, x, ds), R(a, y, false), r @ ..])
            if x == y && !r.is_empty() =>
        {
            return bits(
                match n {
                    "and" | "bic" => 0,
                    "orr" | "orn" => 1,
                    "eor" | "eon" => 2,
                    _ => 3,
                },
                matches!(n, "bic" | "bics" | "orn" | "eon"),
                (*d, *x, *ds),
                *a,
                r,
            )
            .ok_or_else(bad)
        }
        (
            "lsl" | "lsr" | "asr" | "ror" | "lslv" | "lsrv" | "asrv" | "rorv",
            [R(d, x, false), R(a, y, false), R(b, z, false)],
        ) if x == y && y == z => {
            0x1ac0_2000
                | sf(*x)
                | match &n[..3] {
                    "lsl" => 0,
                    "lsr" => 1,
                    "asr" => 2,
                    _ => 3,
                } << 10
                | b << 16
                | a << 5
                | d
        }
        ("lsl" | "lsr" | "asr" | "ror", [R(d, x, false), R(a, y, false), I(i)])
            if x == y && *i >= 0 && *i < 32 << *x as u32 =>
        {
            let (w, i) = (32 << *x as u32, *i as u32);
            match n {
                "ror" => 0x1380_0000 | sf(*x) | (*x as u32) << 22 | a << 16 | i << 10 | a << 5 | d,
                "lsl" => field(2, *x, (w - i) % w, w - 1 - i, *a, *d),
                "lsr" => field(2, *x, i, w - 1, *a, *d),
                _ => field(0, *x, i, w - 1, *a, *d),
            }
        }
        ("extr", [R(d, x, false), R(a, y, false), R(b, z, false), I(i)])
            if x == y && y == z && *i >= 0 && *i < 32 << *x as u32 =>
        {
            0x1380_0000 | sf(*x) | (*x as u32) << 22 | b << 16 | (*i as u32) << 10 | a << 5 | d
        }
        ("ubfx" | "sbfx" | "bfxil" | "ubfiz" | "sbfiz" | "bfi", [R(d, x, false), R(a, y, false), I(i), I(c)])
            if x == y && *i >= 0 && *c > 0 && i + c <= 32 << *x as u32 =>
        {
            let (w, i, c) = (32 << *x as u32, *i as u32, *c as u32);
            let k = match &n[..1] {
                "u" => 2,
                "s" => 0,
                _ => 1,
            };
            if n.ends_with('x') || n == "bfxil" {
                field(k, *x, i, i + c - 1, *a, *d)
            } else {
                field(k, *x, (w - i) % w, c - 1, *a, *d)
            }
        }
        ("uxtb" | "uxth", [R(d, false, false), R(a, false, false)]) => {
            field(2, false, 0, if n == "uxtb" { 7 } else { 15 }, *a, *d)
        }
        ("sxtb" | "sxth" | "sxtw", [R(d, x, false), R(a, false, false)]) if *x || n != "sxtw" => field(
            0,
            *x,
            0,
            match n {
                "sxtb" => 7,
                "sxth" => 15,
                _ => 31,
            },
            *a,
            *d,
        ),
        ("clz" | "cls" | "rbit" | "rev" | "rev16", [R(d, x, false), R(a, y, false)]) if x == y => {
            0x5ac0_0000
                | sf(*x)
                | match n {
                    "rbit" => 0,
                    "rev16" => 1,
                    "rev" => 2 + *x as u32,
                    "clz" => 4,
                    _ => 5,
                } << 10
                | a << 5
                | d
        }
        ("rev32", [R(d, true, false), R(a, true, false)]) => 0xdac0_0800 | a << 5 | d,
        // Products.
        ("mul" | "mneg", [R(d, x, false), R(a, y, false), R(b, z, false)]) if x == y && y == z => {
            0x1b00_7c00 | sf(*x) | ((n == "mneg") as u32) << 15 | b << 16 | a << 5 | d
        }
        ("madd" | "msub", [R(d, x, false), R(a, y, false), R(b, z, false), R(c, w, false)])
            if x == y && y == z && z == w =>
        {
            0x1b00_0000 | sf(*x) | ((n == "msub") as u32) << 15 | b << 16 | c << 10 | a << 5 | d
        }
        ("smull" | "umull", [R(d, true, false), R(a, false, false), R(b, false, false)]) => {
            0x9b20_7c00 | ((n == "umull") as u32) << 23 | b << 16 | a << 5 | d
        }
        (
            "smaddl" | "umaddl" | "smsubl" | "umsubl",
            [R(d, true, false), R(a, false, false), R(b, false, false), R(c, true, false)],
        ) => {
            0x9b20_0000
                | (n.starts_with('u') as u32) << 23
                | ((&n[2..5] == "sub") as u32) << 15
                | b << 16
                | c << 10
                | a << 5
                | d
        }
        ("smulh" | "umulh", [R(d, true, false), R(a, true, false), R(b, true, false)]) => {
            0x9b40_7c00 | ((n == "umulh") as u32) << 23 | b << 16 | a << 5 | d
        }
        ("sdiv" | "udiv", [R(d, x, false), R(a, y, false), R(b, z, false)]) if x == y && y == z => {
            0x1ac0_0800 | sf(*x) | ((n == "sdiv") as u32) << 10 | b << 16 | a << 5 | d
        }
        (
            "crc32b" | "crc32h" | "crc32w" | "crc32x" | "crc32cb" | "crc32ch" | "crc32cw" | "crc32cx",
            [R(d, false, false), R(a, false, false), R(b, x, false)],
        ) if *x == n.ends_with('x') => {
            0x1ac0_4000
                | sf(*x)
                | ((n.len() == 7) as u32) << 12
                | match n.as_bytes()[n.len() - 1] {
                    b'b' => 0,
                    b'h' => 1,
                    b'w' => 2,
                    _ => 3,
                } << 10
                | b << 16
                | a << 5
                | d
        }
        // By a condition.
        ("csel" | "csinc" | "csinv" | "csneg", [R(d, x, false), R(a, y, false), R(b, z, false), W(c)])
            if x == y && y == z =>
        {
            pick(n, *x, *d, *a, *b, cond(c).ok_or_else(bad)?)
        }
        ("cset" | "csetm", [R(d, x, false), W(c)]) => pick(
            if n == "cset" { "csinc" } else { "csinv" },
            *x,
            *d,
            31,
            31,
            cond(c).filter(|c| *c < 14).ok_or_else(bad)? ^ 1,
        ),
        ("cinc" | "cinv" | "cneg", [R(d, x, false), R(a, y, false), W(c)]) if x == y => pick(
            match n {
                "cinc" => "csinc",
                "cinv" => "csinv",
                _ => "csneg",
            },
            *x,
            *d,
            *a,
            *a,
            cond(c).filter(|c| *c < 14).ok_or_else(bad)? ^ 1,
        ),
        ("fcsel", [F(d, a @ 1..=3), F(s, b), F(m, e), W(c)]) if a == b && b == e => {
            0x1e20_0c00 | kind(a) << 22 | m << 16 | cond(c).ok_or_else(bad)? << 12 | s << 5 | d
        }
        ("ccmp" | "ccmn", [R(a, x, false), b, I(f @ 0..16), W(c)]) => {
            let (b, i) = match b {
                R(b, y, false) if x == y => (*b, 0),
                I(b @ 0..32) => (*b as u32, 1),
                _ => return Err(bad().into()),
            };
            0x3a40_0000
                | sf(*x)
                | ((n == "ccmp") as u32) << 30
                | b << 16
                | cond(c).ok_or_else(bad)? << 12
                | i << 11
                | a << 5
                | *f as u32
        }
        // Pairs.
        ("ldp" | "stp" | "ldnp" | "stnp" | "ldpsw", [a, b, M(m, i, w), r @ ..]) => {
            let (i, w) = match r {
                [] => (*i, *w),
                [I(j)] if *i == 0 && *w == 0 => (*j, 2),
                _ => return Err(bad().into()),
            };
            let (t, u, z, c) = match (a, b) {
                (R(t, x, false), R(u, y, false)) if x == y => {
                    (*t, *u, 2 + *x as u32, if n == "ldpsw" { 1 << 30 } else { sf(*x) })
                }
                (F(t, x), F(u, y)) if x == y && *x > 1 => (*t, *u, *x, 1 << 26 | (x - 2) << 30),
                _ => return Err(bad().into()),
            };
            let z = if n == "ldpsw" { 2 } else { z };
            if i & ((1 << z) - 1) != 0 || !(-64..64).contains(&(i >> z)) || n.len() == 4 && w != 0 {
                return Err(bad().into());
            }
            0x2800_0000
                | c
                | match w {
                    0 if n.len() == 4 => 0,
                    0 => 2,
                    1 => 3,
                    _ => 1,
                } << 23
                | (n.starts_with('l') as u32) << 22
                | ((i >> z) as u32 & 127) << 15
                | u << 10
                | m << 5
                | t
        }
        // Exclusive and ordered.
        ("ldxp" | "ldaxp", [R(a, x, false), R(b, y, false), M(m, 0, 0)]) if x == y => {
            0x887f_0000 | (*x as u32) << 30 | ((n == "ldaxp") as u32) << 15 | b << 10 | m << 5 | a
        }
        ("stxp" | "stlxp", [R(s, false, false), R(a, x, false), R(b, y, false), M(m, 0, 0)]) if x == y => {
            0x8820_0000 | (*x as u32) << 30 | s << 16 | ((n == "stlxp") as u32) << 15 | b << 10 | m << 5 | a
        }
        (
            "casp" | "caspa" | "caspl" | "caspal",
            [R(a, x, false), R(a1, y, false), R(b, z, false), R(b1, w, false), M(m, 0, 0)],
        ) if x == y && y == z && z == w && a & 1 == 0 && b & 1 == 0 && *a1 == a + 1 && *b1 == b + 1 => {
            let (q, l) = match &n[4..] {
                "" => (0, 0),
                "a" => (1, 0),
                "l" => (0, 1),
                _ => (1, 1),
            };
            0x0820_7c00 | (*x as u32) << 30 | q << 22 | a << 16 | l << 15 | m << 5 | b
        }
        // LSE128: a pair at once.
        (
            "ldclrp" | "ldclrpa" | "ldclrpl" | "ldclrpal" | "ldsetp" | "ldsetpa" | "ldsetpl" | "ldsetpal" | "swpp"
            | "swppa" | "swppl" | "swppal",
            [R(a, true, false), R(b, true, false), M(m, 0, 0)],
        ) => {
            let (k, s) = if let Some(s) = n.strip_prefix("ldclrp") {
                (1, s)
            } else if let Some(s) = n.strip_prefix("ldsetp") {
                (3, s)
            } else {
                (8, &n[4..])
            };
            let (q, l) = match s {
                "" => (0, 0),
                "a" => (1, 0),
                "l" => (0, 1),
                _ => (1, 1),
            };
            0x1920_0000 | q << 23 | l << 22 | b << 16 | k << 12 | m << 5 | a
        }
        ("ldiapp", [R(a, x, false), R(b, y, false), M(m, 0, 0)]) if x == y => {
            0x9940_1800 | (*x as u32) << 30 | b << 16 | m << 5 | a
        }
        ("stilp", [R(a, x, false), R(b, y, false), M(m, 0, 0)]) if x == y => {
            0x9900_1800 | (*x as u32) << 30 | b << 16 | m << 5 | a
        }
        (_, [R(s, x, false), R(t, y, false), M(m, 0, 0)]) => {
            if let Some(w) = n.strip_prefix("stxr").and_then(|r| width(r, *y)).filter(|_| !x) {
                0x0800_7c00 | w << 30 | s << 16 | m << 5 | t
            } else if let Some(w) = n.strip_prefix("stlxr").and_then(|r| width(r, *y)).filter(|_| !x) {
                0x0800_fc00 | w << 30 | s << 16 | m << 5 | t
            } else if x != y {
                return Err(bad().into());
            } else if let Some((a, l, w)) = n.strip_prefix("cas").and_then(|r| order(r, *x)) {
                0x08a0_7c00 | w << 30 | a << 22 | s << 16 | l << 15 | m << 5 | t
            } else if let Some((a, l, w)) = n.strip_prefix("swp").and_then(|r| order(r, *x)) {
                0x3820_8000 | w << 30 | a << 23 | l << 22 | s << 16 | m << 5 | t
            } else {
                let (k, r) = fetch(n.strip_prefix("ld").ok_or_else(bad)?).ok_or_else(bad)?;
                let (a, l, w) = order(r, *x).ok_or_else(bad)?;
                0x3820_0000 | w << 30 | a << 23 | l << 22 | s << 16 | k << 12 | m << 5 | t
            }
        }
        (_, [R(t, x, false), M(m, 0, 0)])
            if ["ldxr", "ldaxr", "ldar", "stlr", "ldapr", "ldlar", "stllr"]
                .iter()
                .any(|p| n.strip_prefix(p).is_some_and(|r| width(r, *x).is_some())) =>
        {
            let (p, c) = [
                ("ldxr", 0x085f_7c00),
                ("ldaxr", 0x085f_fc00),
                ("ldar", 0x08df_fc00),
                ("stlr", 0x089f_fc00),
                ("ldapr", 0x38bf_c000),
                ("ldlar", 0x08df_7c00),
                ("stllr", 0x089f_7c00u32),
            ]
            .into_iter()
            .find(|p| n.starts_with(p.0))
            .unwrap();
            c | width(&n[p.len()..], *x).unwrap() << 30 | m << 5 | t
        }
        (_, [R(t, x, false), M(m, 0, 0)]) if n.strip_prefix("st").and_then(fetch).is_some() => {
            let (k, r) = fetch(&n[2..]).unwrap();
            let (a, l, w) = order(r, *x).filter(|o| o.0 == 0).ok_or_else(bad)?;
            0x3820_001f | w << 30 | a << 23 | l << 22 | t << 16 | k << 12 | m << 5
        }
        // Loads and stores.
        (_, [R(..) | F(..), M(..) | X(..), ..]) => return memory(n, &o).ok_or_else(bad),
        _ => return Err(bad().into()),
    })
}
/// The operation of an atomic one, and what is left of the name.
fn fetch(n: &str) -> Option<(u32, &str)> {
    [("add", 0), ("clr", 1), ("eor", 2), ("set", 3), ("smax", 4), ("smin", 5), ("umax", 6), ("umin", 7)]
        .into_iter()
        .find_map(|(p, k)| n.strip_prefix(p).map(|r| (k, r)))
}
/// A distance as `bits` bits of words.
fn near(d: i64, bits: u32) -> R {
    if d & 3 != 0 || d >> 2 != (d >> 2) << (64 - bits) >> (64 - bits) {
        return Err("the label is too far away".into());
    }
    Ok((d >> 2) as u32 & ((1 << bits) - 1))
}
fn field(k: u32, x: bool, r: u32, s: u32, a: u32, d: u32) -> u32 {
    0x1300_0000 | (x as u32) << 31 | k << 29 | (x as u32) << 22 | r << 16 | s << 10 | a << 5 | d
}
fn pick(n: &str, x: bool, d: u32, a: u32, b: u32, c: u32) -> u32 {
    0x1a80_0000
        | (x as u32) << 31
        | matches!(n, "csinv" | "csneg") as u32 * (1 << 30)
        | matches!(n, "csinc" | "csneg") as u32 * (1 << 10)
        | b << 16
        | c << 12
        | a << 5
        | d
}
/// `k`: 1 sets flags, 2 subtracts. `d`: number, 64 bits, is it `sp`? `a` likewise. Then `r`: a number, or a register
/// that may be shifted or extended.
fn sum(mut k: u32, d: (u32, bool, bool), a: (u32, bool), r: &[O]) -> Option<u32> {
    let x = (d.1 as u32) << 31;
    match r {
        [I(i)] | [I(i), S(0, 0)] | [I(i), S(0, 12)] => {
            if a.0 == 31 && !a.1 || d.0 == 31 && !d.2 && k & 1 == 0 {
                return None;
            }
            let mut i = if r.len() == 2 && r[1] == S(0, 12) { i << 12 } else { *i };
            if i < 0 {
                k ^= 2;
                i = -i;
            }
            let (i, s) = if i < 4096 {
                (i, 0)
            } else if i & 4095 == 0 && i < 1 << 24 {
                (i >> 12, 1)
            } else {
                return None;
            };
            Some(0x1100_0000 | x | k << 29 | s << 22 | (i as u32) << 10 | a.0 << 5 | d.0)
        }
        [R(m, y, false), r @ ..] => {
            let ext = d.2 || a.1;
            let (o, n) = match r {
                [] if ext => (if d.1 { 3 } else { 2 }, 0),
                [S(0, n)] if ext => (if d.1 { 3 } else { 2 }, *n),
                [S(o, n)] if *o >= 8 => (o - 8, *n),
                [] | [S(0..=2, _)] if *y == d.1 => {
                    let (s, n) = match r {
                        [S(s, n)] => (*s, *n),
                        _ => (0, 0),
                    };
                    if n < 0 || n >= 32 << d.1 as u32 {
                        return None;
                    }
                    return Some(0x0b00_0000 | x | k << 29 | s << 22 | m << 16 | (n as u32) << 10 | a.0 << 5 | d.0);
                }
                _ => return None,
            };
            if !(0..5).contains(&n) || *y != (o & 3 == 3) || a.0 == 31 && !a.1 || d.0 == 31 && !d.2 && k & 1 == 0 {
                return None;
            }
            Some(0x0b20_0000 | x | k << 29 | m << 16 | o << 13 | (n as u32) << 10 | a.0 << 5 | d.0)
        }
        _ => None,
    }
}
/// `k`: 0 and, 1 or, 2 exclusive or, 3 and with flags.
fn bits(k: u32, not: bool, d: (u32, bool, bool), a: u32, r: &[O]) -> Option<u32> {
    let x = (d.1 as u32) << 31;
    match r {
        [I(i)] if k == 3 || d.0 != 31 || d.2 => {
            let v = if not { !*i } else { *i };
            if !d.1 && !(-(1i64 << 31)..1 << 32).contains(i) {
                return None;
            }
            Some(0x1200_0000 | x | k << 29 | logimm(if d.1 { v as u64 } else { v as u32 as u64 }, d.1)? | a << 5 | d.0)
        }
        [R(m, y, false), r @ ..] if *y == d.1 && !d.2 => {
            let (s, n) = match r {
                [] => (0, 0),
                [S(s @ 0..=3, n)] => (*s, *n),
                _ => return None,
            };
            if n < 0 || n >= 32 << d.1 as u32 {
                return None;
            }
            Some(0x0a00_0000 | x | k << 29 | s << 22 | (not as u32) << 21 | m << 16 | (n as u32) << 10 | a << 5 | d.0)
        }
        _ => None,
    }
}
fn memory(n: &str, o: &[O]) -> Option<u32> {
    let (r, near) = if let Some(r) = n.strip_prefix("ldur") {
        (r, true)
    } else if let Some(r) = n.strip_prefix("stur") {
        (r, true)
    } else {
        (n.strip_prefix("ldr").or(n.strip_prefix("str"))?, false)
    };
    let load = n.starts_with('l');
    // Size, and the bits that say what it is.
    let (t, z, c) = match (&o[0], r) {
        (F(t, z), "") => (
            *t,
            *z,
            1 << 26
                | if *z == 4 {
                    (load as u32) << 22 | 1 << 23
                } else {
                    z << 30 | (load as u32) << 22
                },
        ),
        (R(t, x, false), "sb" | "sh" | "sw") if load && (*x || r != "sw") => {
            let z = match r {
                "sb" => 0,
                "sh" => 1,
                _ => 2,
            };
            (*t, z, z << 30 | if *x { 2 } else { 3 } << 22)
        }
        (R(t, x, false), _) => {
            let z = width(r, *x)?;
            (*t, z, z << 30 | (load as u32) << 22)
        }
        _ => return None,
    };
    let c = c | 0x3800_0000 | t;
    match &o[1..] {
        [M(m, i, 0)] if !near && *i >= 0 && i & ((1 << z) - 1) == 0 && i >> z < 4096 => {
            Some(c | 1 << 24 | ((i >> z) as u32) << 10 | m << 5)
        }
        [M(m, i, 0)] if (-256..256).contains(i) => Some(c | (*i as u32 & 511) << 12 | m << 5),
        [M(m, i, 1)] if !near && (-256..256).contains(i) => Some(c | 3 << 10 | (*i as u32 & 511) << 12 | m << 5),
        [M(m, 0, 0), I(i)] if !near && (-256..256).contains(i) => Some(c | 1 << 10 | (*i as u32 & 511) << 12 | m << 5),
        [X(m, i, k, a)] if !near && a.is_none_or(|a| a == 0 || a == z as i64) => Some(
            c | 1 << 21 | 2 << 10 | i << 16 | k << 13 | (a.is_some_and(|a| a != 0 || z == 0) as u32) << 12 | m << 5,
        ),
        _ => None,
    }
}
