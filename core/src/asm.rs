//! `asm!`: the text becomes machine code here, by an assembler of our own, see docs/design/simd.md.
use crate::{
    cg::{Reloc, RelocTarget},
    glob::res,
    glob::G,
    ir::{op, ri, rk, Ir, Ref, OBJ, TMP},
    target::{Arch, Target},
};
use std::{collections::HashMap, rc::Rc};

/// Of a register. `Low`: one of the first 16 vectors, or of the first four registers of x86; `Clobber`: only its name
/// may be given; `Label`: the name of a block; `Mask`: `k1` to `k7`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Class {
    Reg,
    Vreg,
    Low,
    Byte,
    Abcd,
    Ymm,
    Zmm,
    Mask,
    Clobber,
    Const,
    Label,
}
impl Class {
    /// A register that is no vector?
    pub fn general(self) -> bool {
        matches!(self, Class::Reg | Class::Byte | Class::Abcd)
    }
    /// May two operands of these classes want the same register?
    pub fn shares(self, other: Class) -> bool {
        self.general() == other.general() && (self == Class::Mask) == (other == Class::Mask)
    }
}
pub fn class(t: &Target, s: &str) -> Option<Class> {
    Some(match (t.arch, s) {
        (_, "reg") => Class::Reg,
        (Arch::Arm64, "vreg") => Class::Vreg,
        (Arch::Arm64, "vreg_low16") => Class::Low,
        (Arch::X64, "reg_abcd") => Class::Abcd,
        (Arch::X64, "reg_byte") => Class::Byte,
        (Arch::X64, "xmm_reg") => Class::Vreg,
        (Arch::X64, "ymm_reg") => Class::Ymm,
        (Arch::X64, "zmm_reg") => Class::Zmm,
        (Arch::X64, "kreg") => Class::Mask,
        _ => return None,
    })
}
const X86: [&str; 8] = ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di"];
/// The register that is called `s`.
/// Why text of assembly can't be turned into code.
pub enum Refused {
    /// The text is wrong, as this says.
    Wrong(String),
    /// It is right, but derust can't do it.
    ByUs(String),
    /// The short form of a jump doesn't lead that far.
    TooFar,
}
impl Refused {
    #[cold]
    pub fn by_us(text: impl Into<String>) -> Refused {
        Refused::ByUs(text.into())
    }
    /// The same, said of the `asm!` at `tok`.
    #[cold]
    pub fn raise(self, tok: u32) -> ! {
        match self {
            Refused::Wrong(text) => crate::glob::fail(tok, format!("in `asm!`: {text}")),
            Refused::ByUs(text) => crate::fail::unsupported(tok, text),
            Refused::TooFar => crate::fail::internal("a short jump in `asm!` leads too far"),
        }
    }
    /// Said of the operand at `tok`, which has a register that is not there.
    #[cold]
    pub fn raise_plainly(self, tok: u32) -> ! {
        match self {
            Refused::Wrong(text) => crate::glob::fail(tok, text),
            Refused::ByUs(_) | Refused::TooFar => self.raise(tok),
        }
    }
}
impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Wrong(text) | Refused::ByUs(text) => f.write_str(text),
            Refused::TooFar => f.write_str("too far for a short jump"),
        }
    }
}
impl<T: Into<String>> From<T> for Refused {
    fn from(text: T) -> Refused {
        Refused::Wrong(text.into())
    }
}
pub fn register(t: &Target, s: &str) -> Result<(Class, u32), crate::asm::Refused> {
    let no = |m: &str| Err(format!("invalid register `{s}`: {m}").into());
    let n = |p: &str| {
        s.strip_prefix(p)
            .filter(|n| !n.starts_with('0') || n.len() == 1)
            .and_then(|n| n.parse::<u32>().ok())
    };
    if t.arch == Arch::X64 {
        let low = |s: &str| X86.iter().position(|x| *x == s).map(|i| i as u32);
        match s {
            "rsp" | "esp" | "sp" | "spl" => return no("the stack pointer cannot be used as an operand for inline asm"),
            "rbp" | "ebp" | "bp" | "bpl" => return no("the frame pointer cannot be used as an operand for inline asm"),
            "rbx" | "ebx" | "bx" | "bl" | "bh" => {
                return no("rbx is used internally by LLVM and cannot be used as an operand for inline asm")
            }
            "rip" | "eip" | "ip" => return no("the instruction pointer cannot be used as an operand for inline asm"),
            "k0" => return no("the k0 AVX mask register cannot be used as an operand for inline asm"),
            "ah" | "ch" | "dh" => return Err(crate::asm::Refused::by_us(format!("unsupported: register `{s}` in `asm!`"))),
            "al" | "cl" | "dl" | "sil" | "dil" => {
                return Ok((
                    Class::Byte,
                    ["al", "cl", "dl", "", "", "", "sil", "dil"]
                        .iter()
                        .position(|x| *x == s)
                        .unwrap() as u32,
                ))
            }
            _ => {}
        }
        if let Some(i) = low(s).or_else(|| s.strip_prefix(['r', 'e']).and_then(low)) {
            return Ok((Class::Reg, i));
        }
        if let Some(r) = s.strip_prefix('r') {
            let (c, r) = if let Some(r) = r.strip_suffix('b') {
                (Class::Byte, r)
            } else {
                (Class::Reg, r.strip_suffix(['w', 'd']).unwrap_or(r))
            };
            if let Some(i) = r.parse().ok().filter(|i| (8..16).contains(i)) {
                return Ok((c, i));
            }
        }
        if let Some(i) = n("xmm").filter(|i| *i < 16) {
            return Ok((Class::Vreg, i));
        }
        if let Some(i) = n("ymm").filter(|i| *i < 16) {
            return Ok((Class::Ymm, i));
        }
        if let Some(i) = n("zmm").filter(|i| *i < 16) {
            return Ok((Class::Zmm, i));
        }
        if let Some(i) = n("k").filter(|i| *i < 8) {
            return Ok((Class::Mask, i));
        }
        if n("mm")
            .or_else(|| n("tmm"))
            .or_else(|| s.strip_prefix("st(").and_then(|s| s.strip_suffix(')')?.parse().ok()))
            .is_some_and(|i| i < 8)
            || n("xmm").or_else(|| n("ymm")).or_else(|| n("zmm")).is_some_and(|i| i < 32)
        {
            return Ok((Class::Clobber, 0));
        }
        return no("unknown register");
    }
    match s {
        "sp" | "wsp" => return no("the stack pointer cannot be used as an operand for inline asm"),
        "xzr" | "wzr" => return no("the zero register cannot be used as an operand for inline asm"),
        "x29" | "fp" | "w29" => return no("the frame pointer cannot be used as an operand for inline asm"),
        "x19" | "w19" => return no("x19 is used internally by LLVM and cannot be used as an operand for inline asm"),
        "x18" | "w18" if t.os == "macos" => return no("x18 is a reserved register on this target"),
        "lr" => return Ok((Class::Reg, 30)),
        "ffr" => return Ok((Class::Clobber, 0)),
        _ => {}
    }
    if let Some(i) = n("x").or_else(|| n("w")).filter(|i| *i < 31) {
        return Ok((Class::Reg, i));
    }
    if let Some(i) = ["v", "b", "h", "s", "d", "q"].iter().find_map(|p| n(p)).filter(|i| *i < 32) {
        return Ok((if i < 16 { Class::Low } else { Class::Vreg }, i));
    }
    if n("p").is_some_and(|i| i < 16) {
        return Ok((Class::Clobber, 0));
    }
    no("unknown register")
}
/// Those to choose from. The caller of a fn keeps nothing in any of them.
pub fn pool(t: &Target, c: Class) -> &'static [u32] {
    const V: &[u32] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    match (t.arch, c) {
        (Arch::Arm64, Class::Reg) => {
            &[8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7, 17, 16, 20, 21, 22, 23, 24, 25, 26, 27, 28]
        }
        (Arch::Arm64, Class::Vreg) => &[
            16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12,
            13, 14, 15,
        ],
        (Arch::X64, Class::Reg | Class::Byte) => &[0, 1, 2, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        (Arch::X64, Class::Abcd) => &[0, 1, 2],
        (_, Class::Low | Class::Vreg | Class::Ymm | Class::Zmm) => V,
        // k0 stands for no mask at all.
        (_, Class::Mask) => &V[1..8],
        _ => &[],
    }
}
/// Does a fn have to give it back as it was?
pub fn kept(t: &Target, c: Class, r: u32) -> bool {
    if t.arch == Arch::X64 {
        c.general() && r > 11
    } else if c == Class::Reg {
        (19..31).contains(&r)
    } else {
        (8..16).contains(&r)
    }
}
/// Bytes for each operand in the block of memory. `whole`: may one be all of a register of AVX-512?
pub fn slot(t: &Target, whole: bool) -> u32 {
    if whole {
        64
    } else if t.arch == Arch::X64 {
        32
    } else {
        16
    }
}
/// What it is called in the text, with the modifier `m`.
pub fn regname(t: &Target, c: Class, r: u32, m: Option<char>) -> Result<String, crate::asm::Refused> {
    if t.arch == Arch::X64 {
        let i = r as usize;
        let byte = if r > 7 {
            format!("r{r}b")
        } else {
            ["al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil"][i].to_string()
        };
        return Ok(match (c, m) {
            (Class::Reg | Class::Abcd, None | Some('r')) => {
                if r > 7 {
                    format!("r{r}")
                } else {
                    format!("r{}", X86[i])
                }
            }
            (Class::Reg | Class::Abcd, Some('e')) => {
                if r > 7 {
                    format!("r{r}d")
                } else {
                    format!("e{}", X86[i])
                }
            }
            (Class::Reg | Class::Abcd, Some('x')) => {
                if r > 7 {
                    format!("r{r}w")
                } else {
                    X86[i].to_string()
                }
            }
            (Class::Reg | Class::Abcd, Some('l')) | (Class::Byte, None) => byte,
            (Class::Abcd, Some('h')) => ["ah", "ch", "dh"][i].to_string(),
            (Class::Vreg, None) | (Class::Vreg | Class::Ymm | Class::Zmm, Some('x')) => format!("xmm{r}"),
            (Class::Ymm, None) | (Class::Vreg | Class::Ymm | Class::Zmm, Some('y')) => format!("ymm{r}"),
            (Class::Zmm, None) | (Class::Vreg | Class::Ymm | Class::Zmm, Some('z')) => format!("zmm{r}"),
            (Class::Mask, None) => format!("k{r}"),
            _ => return Err("invalid asm template modifier for this register class".into()),
        });
    }
    match (c, m) {
        (Class::Reg, None | Some('x')) => Ok(if r == 30 { "lr".into() } else { format!("x{r}") }),
        (Class::Reg, Some('w')) => Ok(format!("w{r}")),
        (Class::Vreg | Class::Low, None | Some('v')) => Ok(format!("v{r}")),
        (Class::Vreg | Class::Low, Some(m @ ('b' | 'h' | 's' | 'd' | 'q'))) => Ok(format!("{m}{r}")),
        _ => Err("invalid asm template modifier for this register class".into()),
    }
}

/// The parts of `s` between commas that are in no brackets.
pub fn split(s: &str) -> Vec<String> {
    let (mut l, mut d, mut a) = (vec![], 0, 0);
    for (i, c) in s.char_indices() {
        match c {
            '[' | '(' | '{' => d += 1,
            ']' | ')' | '}' => d -= 1,
            ',' if d == 0 => {
                l.push(s[a..i].trim().to_string());
                a = i + 1;
            }
            _ => {}
        }
    }
    let e = s[a..].trim();
    if !(l.is_empty() && e.is_empty()) {
        l.push(e.to_string());
    }
    l
}
/// The value of an expression of numbers.
pub fn num(s: &str) -> Option<i64> {
    struct P<'a> {
        s: &'a [u8],
        i: usize,
    }
    impl P<'_> {
        fn sp(&mut self) -> u8 {
            while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
                self.i += 1;
            }
            self.s.get(self.i).copied().unwrap_or(0)
        }
        fn one(&mut self) -> Option<i64> {
            match self.sp() {
                b'-' => {
                    self.i += 1;
                    Some(self.one()?.wrapping_neg())
                }
                b'+' => {
                    self.i += 1;
                    self.one()
                }
                b'~' => {
                    self.i += 1;
                    Some(!self.one()?)
                }
                b'(' => {
                    self.i += 1;
                    let v = self.bin(0)?;
                    if self.sp() != b')' {
                        return None;
                    }
                    self.i += 1;
                    Some(v)
                }
                c if c.is_ascii_digit() => {
                    let a = self.i;
                    while self.s.get(self.i).is_some_and(|c| c.is_ascii_alphanumeric()) {
                        self.i += 1;
                    }
                    let t = std::str::from_utf8(&self.s[a..self.i]).ok()?.to_ascii_lowercase();
                    let v = if let Some(t) = t.strip_prefix("0x") {
                        u64::from_str_radix(t, 16)
                    } else if let Some(t) = t.strip_prefix("0b") {
                        u64::from_str_radix(t, 2)
                    } else if let Some(t) = t.strip_suffix('h') {
                        u64::from_str_radix(t, 16)
                    } else if t.len() > 1 && t.starts_with('0') {
                        u64::from_str_radix(&t, 8)
                    } else {
                        t.parse()
                    };
                    Some(v.ok()? as i64)
                }
                _ => None,
            }
        }
        fn bin(&mut self, min: u8) -> Option<i64> {
            let mut l = self.one()?;
            loop {
                let c = self.sp();
                let (p, n) = match c {
                    b'|' => (1, 1),
                    b'^' => (2, 1),
                    b'&' => (3, 1),
                    b'<' | b'>' if self.s.get(self.i + 1) == Some(&c) => (4, 2),
                    b'+' | b'-' => (5, 1),
                    b'*' | b'/' | b'%' => (6, 1),
                    _ => return Some(l),
                };
                if p <= min {
                    return Some(l);
                }
                self.i += n;
                let r = self.bin(p)?;
                l = match c {
                    b'|' => l | r,
                    b'^' => l ^ r,
                    b'&' => l & r,
                    b'<' => l.checked_shl(r.try_into().ok()?)?,
                    b'>' => l.checked_shr(r.try_into().ok()?)?,
                    b'+' => l.wrapping_add(r),
                    b'-' => l.wrapping_sub(r),
                    b'*' => l.wrapping_mul(r),
                    b'/' => l.checked_div(r)?,
                    _ => l.checked_rem(r)?,
                };
            }
        }
    }
    let mut p = P { s: s.as_bytes(), i: 0 };
    let v = p.bin(0)?;
    (p.sp() == 0 && p.i >= s.len()).then_some(v)
}
/// A line without comments: labels before it, then what it says.
struct Line {
    labels: Vec<String>,
    said: Rc<Said>,
}
/// An instruction and its operands. Lines that say the same share it: a text that a program wrote has a million of
/// them, and only some thousand that differ.
struct Said {
    op: String,
    args: Vec<String>,
    /// Its bytes on x86-64, if they do not depend on where it is.
    code: std::cell::OnceCell<Vec<u8>>,
}
fn lines(t: &Target, text: &str) -> Result<Vec<Line>, crate::asm::Refused> {
    // Between C comments, those at the end of a line; and where else a line ends.
    let mut s = String::new();
    let mut r = text;
    while let Some(i) = r.find("/*") {
        s += &r[..i];
        s.push(' ');
        r = &r[i + 2..];
        r = &r[r.find("*/").ok_or("unterminated comment")? + 2..];
    }
    s += r;
    let (ends, notes): (&str, &[&str]) = match (t.arch, t.os) {
        (Arch::Arm64, "macos") => ("%%", &["//", ";", "#!"]),
        (Arch::Arm64, _) => (";", &["//"]),
        _ => (";", &["##", "#", "//"]),
    };
    let several = s.contains(ends);
    let mut known: HashMap<String, Rc<Said>> = HashMap::default();
    let mut l = vec![];
    for s in s.lines() {
        // A line for the C preprocessor, which takes no notice of it.
        if t.arch == Arch::Arm64 && s.trim_start().starts_with('#') {
            continue;
        }
        let s = if s.bytes().any(|c| matches!(c, b'#' | b'/' | b';')) {
            notes.iter().filter_map(|n| s.find(n)).min().map_or(s, |i| &s[..i])
        } else {
            s
        };
        let mut rest = Some(s);
        while let Some(s) = rest {
            let s = match s.split_once(ends).filter(|_| several) {
                Some((s, behind)) => {
                    rest = Some(behind);
                    s
                }
                None => {
                    rest = None;
                    s
                }
            };
            let s = unquoted(s);
            let (mut s, mut labels) = (s.trim(), vec![]);
            while let Some((a, b)) = s.split_once(':') {
                let a = a.trim();
                if a.is_empty() || !a.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'$')) {
                    break;
                }
                labels.push(a.to_string());
                s = b.trim();
            }
            if labels.is_empty() && s.is_empty() {
                continue;
            }
            let said = known.get(s).cloned().unwrap_or_else(|| {
                let (op, args) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
                let said = Rc::new(Said { op: op.to_ascii_lowercase(), args: split(args), code: Default::default() });
                known.insert(s.to_string(), said.clone());
                said
            });
            l.push(Line { labels, said });
        }
    }
    Ok(l)
}
/// `s` without the quotes around names: `lea r9, [rip + "table"]`. What directives have as text is left as it is.
fn unquoted(s: &str) -> std::borrow::Cow<'_, str> {
    let is_name = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.$".contains(&c));
    if !s.contains('"') {
        return s.into();
    }
    let parts: Vec<&str> = s.split('"').collect();
    let takes_text = matches!(s.split_whitespace().next(), Some(".ascii" | ".asciz" | ".string" | ".section"));
    if parts.len() == 1 || parts.len() % 2 == 0 || takes_text || !parts.iter().skip(1).step_by(2).all(|s| is_name(s)) {
        return s.into();
    }
    parts.concat().into()
}
/// The same text in the syntax of Intel.
#[cold]
pub fn from_att(t: &Target, text: &str) -> Result<String, crate::asm::Refused> {
    let mut s = String::new();
    for l in lines(t, text)? {
        for n in &l.labels {
            s += n;
            s += ": ";
        }
        let said = &*l.said;
        let (op, args) = if said.op.is_empty() || said.op.starts_with('.') {
            (said.op.clone(), said.args.clone())
        } else {
            crate::asm_att::intel(&said.op, &said.args)?
        };
        s += &op;
        s.push(' ');
        s += &args.join(", ");
        s.push('\n');
    }
    Ok(s)
}
/// Takes what is between `.pushsection` and `.popsection` out of a text. Returns the rest, and the lines of each such
/// section that is loaded with the program. The others hold notes for tools, as `usdt` writes them, which nothing in
/// the program sees. `.ifndef` around a section says that it is there once, whoever defines what is in it.
pub fn sections(text: &str) -> Result<(String, Vec<String>), crate::asm::Refused> {
    let (mut rest, mut loaded) = (String::new(), vec![]);
    let (mut section, mut conditions): (Option<(bool, String)>, u32) = (None, 0);
    for line in text.lines() {
        let line = line.trim();
        let (op, args) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match (op, &mut section) {
            (".ifndef", None) => conditions += 1,
            (".endif", None) if conditions != 0 => conditions -= 1,
            (".pushsection", None) => {
                let flags = split(args).get(1).cloned().unwrap_or_default();
                section = Some((flags.contains('a'), String::new()));
            }
            (".popsection", Some(_)) => {
                let (is_loaded, lines) = section.take().unwrap();
                if is_loaded {
                    loaded.push(lines);
                }
            }
            (_, Some((_, lines))) => {
                *lines += line;
                *lines += "\n";
            }
            _ if conditions != 0 && !line.is_empty() => {
                return Err(crate::asm::Refused::by_us("unsupported: `.ifndef` around code"));
            }
            _ => {
                rest += line;
                rest += "\n";
            }
        }
    }
    if section.is_some() || conditions != 0 {
        return Err("unmatched `.pushsection` or `.ifndef`".into());
    }
    Ok((rest, loaded))
}
/// The data in the lines of a section, and the name of its first label.
pub fn data(t: &Target, text: &str) -> Result<(String, Vec<u8>, u32), crate::asm::Refused> {
    let (mut name, mut bytes, mut align) = (None, vec![], 1);
    for line in lines(t, text)? {
        if name.is_some() && !line.labels.is_empty() {
            return Err(crate::asm::Refused::by_us("unsupported: two labels in one section"));
        }
        name = name.or(line.labels.into_iter().next());
        if !line.said.op.is_empty() {
            align = align.max(directive(t, &line.said, &mut bytes)?);
        }
    }
    Ok((name.ok_or("a section without a label")?, bytes, align))
}
/// The labels in `text` that `.globl` makes known to others.
pub fn globals(text: &str) -> Vec<String> {
    let names = text.split(['\n', ';']).filter_map(|l| {
        let l = l.trim();
        l.strip_prefix(".globl")
            .or(l.strip_prefix(".global"))?
            .strip_prefix(char::is_whitespace)
    });
    names
        .flat_map(|l| l.split(',').map(|n| n.trim().trim_matches('"').to_string()).collect::<Vec<_>>())
        .collect()
}
/// The code of a text.
pub struct Assembled {
    pub code: Vec<u8>,
    /// Where it needs the address of which operand: `true` for a jump.
    pub refers: Vec<(u32, u32, bool)>,
    /// The largest alignment that the text asks for: the code has to begin at a multiple of this.
    pub align: u32,
    /// Where the labels are that `.globl` names.
    pub entries: HashMap<String, u32>,
}
/// `text`, whose code begins with that behind the label `name`.
pub fn entered(t: &Target, text: &str, name: &str) -> String {
    let first = text
        .split(['\n', ';'])
        .map(|l| l.trim())
        .find(|l| !l.is_empty() && !l.starts_with('.'));
    if first.is_some_and(|l| l.strip_prefix(name).is_some_and(|l| l.trim_start().starts_with(':'))) {
        return text.into();
    }
    format!("{} {name}\n{text}", if t.arch == Arch::X64 { "jmp" } else { "b" })
}
/// What stands for the operand `i` in a text of which some operands are known only later, see `late`.
pub fn mark(i: usize) -> String {
    format!("\u{1}{i}\u{1}")
}
/// The code of `text`, with `value` of the marked operands that are constants.
#[cold]
pub fn late(t: &Target, text: &str, value: &dyn Fn(usize) -> Option<i64>) -> Result<Assembled, crate::asm::Refused> {
    let mut s = String::new();
    for (i, x) in text.split('\u{1}').enumerate() {
        if i % 2 == 0 {
            s += x;
        } else if let Some(v) = value(x.parse().unwrap()) {
            s += &v.to_string();
        } else {
            s += &format!("\u{1}{x}\u{1}");
        }
    }
    assemble(t, &s)
}
/// `late` for the call of `asm_` at `x` of `b.extra`, whose operands from the third on are those of the marks.
#[cold]
pub fn operands(
    g: &G,
    b: &Ir,
    x: usize,
    tk: u32,
    text: &[u8],
    constant: &dyn Fn(Ref) -> Option<i64>,
    depth: u32,
) -> (Vec<u8>, Vec<Reloc>, u32) {
    let arg = |i: usize| b.extra[x + 4 + i];
    let addr = |i: usize| -> Option<RelocTarget> {
        let r = arg(i);
        if rk(r) == OBJ {
            return Some(RelocTarget::Object(ri(r)));
        }
        let k = b.insts.get(ri(r)).filter(|k| rk(r) == TMP && k.op() == op::FNADDR)?;
        Some(RelocTarget::Address(g.code_of(res(g, b.ltres, crate::glob::Ty::of_bits(k.b)), depth)))
    };
    let value = |i: usize| {
        if addr(i).is_some() {
            None
        } else {
            Some(constant(arg(i)).unwrap_or_else(|| crate::fail::unsupported(tk, "unsupported: this constant in `asm!`")))
        }
    };
    let made = late(g.target, std::str::from_utf8(text).unwrap(), &value).unwrap_or_else(|refused| refused.raise(tk));
    let relocs = made
        .refers
        .iter()
        .map(|&(at, i, jump)| {
            let to = match addr(i as usize).unwrap() {
                RelocTarget::Address(code) if jump => RelocTarget::Code(code),
                _ if jump => crate::fail::unsupported(tk, "unsupported: a jump to a static in `asm!`"),
                to => to,
            };
            Reloc { at, target: to.bits() }
        })
        .collect();
    (made.code, relocs, made.align)
}
pub fn assemble(t: &Target, text: &str) -> Result<Assembled, crate::asm::Refused> {
    let l = lines(t, text)?;
    let mut long = vec![t.arch != Arch::X64; l.len()];
    let mut at = vec![0usize; l.len() + 1];
    let mut out = vec![];
    let mut rel = vec![];
    let mut align = 1;
    // The operand that a name stands for.
    let sym = |s: &str| -> Option<u32> { s.strip_prefix('\u{1}')?.strip_suffix('\u{1}')?.parse().ok() };
    // The same with a distance from there, see `far_entry`.
    let sym_and_more = |s: &str| -> Option<(u32, i64)> {
        let (s, more) = s.split_once('+').unwrap_or((s, "0"));
        Some((sym(s)?, more.parse().ok()?))
    };
    // The lines with each label, in order: only numbers may be there more than once.
    let mut lines_with: HashMap<&str, Vec<usize>> = HashMap::default();
    for (i, x) in l.iter().enumerate() {
        for label in &x.labels {
            lines_with.entry(label).or_default().push(i);
        }
    }
    // Where a label is that a line names, from its own start on.
    let find = |i: usize, s: &str, at: &[usize]| -> Result<i64, crate::asm::Refused> {
        let digits = s.trim_end_matches(['b', 'f']);
        let j = if s.len() == digits.len() + 1 && !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit()) {
            lines_with.get(digits).and_then(|l| {
                let behind = l.partition_point(|j| *j <= i);
                if s.ends_with('b') {
                    l[..behind].last()
                } else {
                    l.get(behind)
                }
            })
        } else {
            lines_with.get(s).and_then(|l| l.first())
        };
        j.map(|j| at[*j] as i64 - at[i] as i64)
            .ok_or_else(|| format!("unknown label `{s}`").into())
    };
    // The first time around the distances are not known; on x86-64 jumps are as short as they can be, so again until
    // nothing moves.
    for round in 0.. {
        let (old, mut moved) = (at.clone(), false);
        out.clear();
        rel.clear();
        let mut pair = false;
        for (i, line) in l.iter().enumerate() {
            let x = &*line.said;
            at[i] = out.len();
            if let Some(code) = x.code.get().filter(|_| !pair) {
                out.extend(code);
                continue;
            }
            if x.op.is_empty() || std::mem::take(&mut pair) {
                continue;
            }
            if x.op.starts_with('.') {
                align = align.max(directive(t, x, &mut out)?);
                continue;
            }
            let named = std::cell::Cell::new(None);
            let is_asked = std::cell::Cell::new(false);
            let to = |s: &str| {
                is_asked.set(true);
                if let Some((i, more)) = sym_and_more(s.strip_suffix("@PLT").unwrap_or(s)) {
                    named.set(Some((i, more)));
                    Ok(if t.arch == Arch::X64 { FAR + more } else { more })
                } else if round == 0 {
                    find(i, s, &at).map(|_| 0)
                } else {
                    find(i, s, &old)
                }
            };
            if t.arch == Arch::X64 {
                match crate::asm_x86::one(&x.op, &x.args, !long[i], &to) {
                    Err(Refused::TooFar) => {
                        long[i] = true;
                        moved = true;
                        out.extend(crate::asm_x86::one(&x.op, &x.args, false, &to)?);
                    }
                    r => {
                        let code = r?;
                        out.extend(&code);
                        if !is_asked.get() {
                            let _ = x.code.set(code);
                        }
                    }
                }
                // The distance has to be the last of the instruction.
                if let Some((n, more)) = named.get() {
                    let k = out.len();
                    let more = more as i32;
                    if k - at[i] < 5 || out[k - 4..] != (FAR as i32 + more - (k - at[i]) as i32).to_le_bytes() {
                        return Err(crate::asm::Refused::by_us("unsupported: `sym` in this instruction"));
                    }
                    // The linker adds the distance to what is there.
                    out[k - 4..].copy_from_slice(&more.to_le_bytes());
                    // Only for a call or jump the linker heeds what is there.
                    rel.push((k as u32 - 4, n, more != 0));
                }
                continue;
            }
            // The page of an address, and in the next line where in it: they are one for the linker.
            if x.op == "adrp" {
                let no = || Refused::by_us("unsupported: `adrp` without an `add` of the same `sym` in the next line");
                let ([r, s], Some(next)) = (&x.args[..], l.get(i + 1)) else {
                    return Err(no());
                };
                let y = &*next.said;
                let ([d, a, o], Some(n)) = (&y.args[..], sym(s.strip_suffix("@PAGE").unwrap_or(s))) else {
                    return Err(no());
                };
                let o = o.trim_start_matches('#');
                if y.op != "add"
                    || !next.labels.is_empty()
                    || !a.eq_ignore_ascii_case(r)
                    || sym(o.strip_prefix(":lo12:").or_else(|| o.strip_suffix("@PAGEOFF")).unwrap_or("")) != Some(n)
                {
                    return Err(no());
                }
                let add =
                    crate::asm_arm::one("add", &[d.to_ascii_lowercase(), a.to_ascii_lowercase(), "#0".into()], &to)?;
                out.extend((0x9000_0000 | add >> 5 & 31).to_le_bytes());
                out.extend(add.to_le_bytes());
                rel.push((at[i] as u32, n, false));
                pair = true;
                continue;
            }
            let jump =
                matches!(x.op.as_str(), "b" | "bl" | "cbz" | "cbnz" | "tbz" | "tbnz" | "adr") || x.op.starts_with("b.");
            let args: Vec<String> = x
                .args
                .iter()
                .map(|a| if jump { a.clone() } else { a.to_ascii_lowercase() })
                .collect();
            out.extend(crate::asm_arm::one(&x.op, &args, &to)?.to_le_bytes());
            if let Some((n, more)) = named.get() {
                if !matches!(x.op.as_str(), "b" | "bl") || more != 0 {
                    return Err(crate::asm::Refused::by_us(format!("unsupported: `sym` in `{}`", x.op)));
                }
                rel.push((at[i] as u32, n, true));
            }
        }
        at[l.len()] = out.len();
        if round > 0 && at == old && !moved {
            break;
        }
        if round > 50 {
            return Err("labels do not come to rest".into());
        }
    }
    let globals = if text.contains(".glob") { globals(text) } else { vec![] };
    let entries = globals.into_iter().filter_map(|name| {
        let line = *lines_with.get(name.as_str())?.first()?;
        Some((name, at[line] as u32))
    });
    let entries = entries.collect();
    Ok(Assembled { code: out, refers: rel, align, entries })
}
/// A jump to `distance` bytes behind the start of the fn that is operand 0.
pub fn far_entry(distance: u32) -> String {
    format!("jmp {}+{distance}", mark(0))
}
/// For now the distance to a name of which only the linker knows where it is: too far for a short jump.
const FAR: i64 = 1 << 20;
/// Returns what the place of the code has to be a multiple of for it.
fn directive(t: &Target, x: &Said, out: &mut Vec<u8>) -> Result<u32, crate::asm::Refused> {
    let n = |s: &String| num(s).ok_or_else(|| format!("expected a number: `{s}`"));
    let size = match x.op.as_str() {
        ".byte" => 1,
        ".2byte" | ".short" | ".hword" | ".value" => 2,
        // A word of the 8086.
        ".word" if t.arch == Arch::X64 => 2,
        ".4byte" | ".long" | ".word" | ".int" | ".inst" => 4,
        ".8byte" | ".quad" | ".xword" => 8,
        ".octa" => {
            for a in &x.args {
                let digits = a.to_ascii_lowercase();
                let number = match digits.strip_prefix("0x") {
                    Some(digits) => u128::from_str_radix(digits, 16).ok(),
                    None => n(a).ok().map(|v| v as i128 as u128),
                };
                out.extend(number.ok_or_else(|| format!("expected a number: `{a}`"))?.to_le_bytes());
            }
            return Ok(1);
        }
        ".zero" | ".space" | ".skip" => {
            let count = n(x.args.first().ok_or("expected a number")?)?;
            let value = x.args.get(1).map_or(Ok(0), n)?;
            if !(0..1 << 24).contains(&count) {
                return Err(format!("`{}` of {count} bytes", x.op).into());
            }
            out.resize(out.len() + count as usize, value as u8);
            return Ok(1);
        }
        ".p2align" | ".balign" | ".align" => {
            let a = n(x.args.first().ok_or("expected a number")?)?;
            let a = if x.op == ".balign" || x.op == ".align" && t.arch == Arch::X64 && t.os != "macos" {
                a
            } else if (0..16).contains(&a) {
                1 << a
            } else {
                0
            };
            if a <= 0 || a & (a - 1) != 0 || a > 64 {
                return Err(crate::asm::Refused::by_us(format!("unsupported: `{}` of more than 64 bytes", x.op)));
            }
            while out.len() as i64 & (a - 1) != 0 {
                if t.arch == Arch::Arm64 && out.len() & 3 == 0 {
                    out.extend(0xd503_201fu32.to_le_bytes());
                } else {
                    out.push(if t.arch == Arch::X64 { 0x90 } else { 0 });
                }
            }
            return Ok(a as u32);
        }
        // For the unwinder and the debugger.
        s if s.starts_with(".cfi_") || matches!(s, ".arch" | ".arch_extension" | ".cpu") => return Ok(1),
        // For the linker, see `Collect::global_asm`. All is in the section of the code anyway.
        ".globl" | ".global" | ".type" | ".size" | ".hidden" | ".text" | ".weak" | ".private_extern" => return Ok(1),
        ".section"
            if x.args
                .first()
                .is_some_and(|s| s.starts_with(".text") || s.starts_with("__TEXT")) =>
        {
            return Ok(1)
        }
        s => return Err(crate::asm::Refused::by_us(format!("unsupported: directive `{s}`"))),
    };
    for a in &x.args {
        let v = n(a)?;
        if size < 8 && !(-(1i64 << (8 * size - 1))..1i64 << (8 * size)).contains(&v) {
            return Err(format!("`{a}` is out of range").into());
        }
        out.extend(&v.to_le_bytes()[..size]);
    }
    Ok(1)
}
#[cfg(test)]
mod tests {
    /// tools/asmtest.py has the lines and what the system's assembler makes of them.
    #[test]
    fn table() {
        let (Ok(f), Ok(t)) = (std::env::var("ASM_IN"), std::env::var("ASM_TARGET")) else {
            return;
        };
        let t = crate::target::find(&t).unwrap();
        for l in std::fs::read_to_string(f).unwrap().lines() {
            let s = if std::env::var("ASM_ATT").is_ok() {
                super::from_att(t, l)
            } else {
                Ok(l.to_string())
            };
            match s.and_then(|s| super::assemble(t, &s)) {
                Ok(b) => println!("= {} | {l}", b.code.iter().map(|b| format!("{b:02x}")).collect::<String>()),
                Err(e) => println!("= error {e} | {l}"),
            }
        }
    }
}
