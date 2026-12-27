//! The registers of x86-64, with the parts of each as LLVM names them.

use std::fmt;

/// Which part of an integer register.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Part {
    Quad,
    Double,
    Word,
    Low,
    High,
}

/// How much of a vector register.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Width {
    Zmm,
    Ymm,
    Xmm,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Reg {
    Int(u8, Part),
    Vec(u8, Width),
    Mask(u8),
    Mmx(u8),
    X87(u8),
    Segment(u8),
    Control(u8),
    Debug(u8),
    /// All that `eflags` has of results. The carry and the others are parts of it.
    Flags,
    Carry,
    OtherFlags,
    Direction,
    X87Status,
    X87Control,
    Mxcsr,
    Rip,
    ShadowStack,
}

const INT: [&str; 16] =
    ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15"];
const SEGMENTS: [&str; 6] = ["es", "cs", "ss", "ds", "fs", "gs"];
const SINGLE: [(Reg, &str, &str); 9] = [
    (Reg::Carry, "CF", "cf"),
    (Reg::OtherFlags, "OF_SF_ZF", "of, sf, zf"),
    (Reg::Flags, "EFLAGS", "eflags"),
    (Reg::Direction, "DF", "df"),
    (Reg::X87Status, "FPSW", "fpsw"),
    (Reg::X87Control, "FPCW", "fpcw"),
    (Reg::Mxcsr, "MXCSR", "mxcsr"),
    (Reg::Rip, "RIP", "rip"),
    (Reg::ShadowStack, "SSP", "ssp"),
];
const PARTS: [Part; 5] = [Part::Quad, Part::Double, Part::Word, Part::Low, Part::High];
const WIDTHS: [Width; 3] = [Width::Zmm, Width::Ymm, Width::Xmm];

impl Reg {
    pub const COUNT: usize = 256;
    pub const RSP: Reg = Reg::Int(4, Part::Quad);

    /// A number of its own for each register, below `COUNT`.
    pub fn index(self) -> usize {
        let at = |start: usize, n: u8| start + n as usize;
        match self {
            Reg::Int(n, part) => at(PARTS.len() * n as usize, part as u8),
            Reg::Vec(n, width) => at(80 + WIDTHS.len() * n as usize, width as u8),
            Reg::Mask(n) => at(176, n),
            Reg::Mmx(n) => at(184, n),
            Reg::X87(n) => at(192, n),
            Reg::Segment(n) => at(200, n),
            Reg::Control(n) => at(208, n),
            Reg::Debug(n) => at(224, n),
            Reg::Flags => 240,
            Reg::Direction => 241,
            Reg::X87Status => 242,
            Reg::X87Control => 243,
            Reg::Mxcsr => 244,
            Reg::Rip => 245,
            Reg::ShadowStack => 246,
            Reg::Carry => 247,
            Reg::OtherFlags => 248,
        }
    }

    /// The register that this one is a part of, or itself.
    pub fn whole(self) -> Reg {
        match self {
            Reg::Int(n, _) => Reg::Int(n, Part::Quad),
            Reg::Vec(n, _) => Reg::Vec(n, Width::Zmm),
            other => other,
        }
    }

    /// The parts of it, without itself.
    pub fn parts(self) -> impl Iterator<Item = Reg> {
        let (ints, vectors): (&[Part], &[Width]) = match self {
            Reg::Int(n, part) => {
                let has_high = n < 4;
                let parts: &[Part] = match part {
                    Part::Quad => &PARTS[1..],
                    Part::Double => &PARTS[2..],
                    Part::Word => &PARTS[3..],
                    Part::Low | Part::High => &[],
                };
                (
                    if has_high || parts.is_empty() {
                        parts
                    } else {
                        &parts[..parts.len() - 1]
                    },
                    &[],
                )
            }
            Reg::Vec(_, width) => (&[], &WIDTHS[width as usize + 1..]),
            _ => (&[], &[]),
        };
        let number = match self {
            Reg::Int(n, _) | Reg::Vec(n, _) => n,
            _ => 0,
        };
        let flags: &[Reg] = if self == Reg::Flags {
            &[Reg::Carry, Reg::OtherFlags]
        } else {
            &[]
        };
        let ints = ints.iter().map(move |&part| Reg::Int(number, part));
        ints.chain(vectors.iter().map(move |&width| Reg::Vec(number, width)))
            .chain(flags.iter().copied())
    }

    /// The registers that it is a part of, without itself.
    pub fn wholes(self) -> impl Iterator<Item = Reg> {
        let (ints, vectors): (&[Part], &[Width]) = match self {
            Reg::Int(_, Part::High) => (&PARTS[..3], &[]),
            Reg::Int(_, part) => (&PARTS[..part as usize], &[]),
            Reg::Vec(_, width) => (&[], &WIDTHS[..width as usize]),
            _ => (&[], &[]),
        };
        let number = match self {
            Reg::Int(n, _) | Reg::Vec(n, _) => n,
            _ => 0,
        };
        let ints = ints.iter().map(move |&part| Reg::Int(number, part));
        ints.chain(vectors.iter().map(move |&width| Reg::Vec(number, width)))
    }

    pub fn overlaps(self, other: Reg) -> bool {
        self == other || self.parts().any(|x| x == other) || other.parts().any(|x| x == self)
    }

    /// By the name that LLVM's tables have for it, `RAX`, `XMM3`, `EFLAGS`.
    pub fn from_llvm(name: &str) -> Option<Reg> {
        if let Some((reg, ..)) = SINGLE.iter().find(|x| x.1 == name) {
            return Some(*reg);
        }
        let name = name.to_ascii_lowercase();
        let numbered = |prefix: &str, limit: u8| {
            let n: u8 = name.strip_prefix(prefix)?.parse().ok()?;
            (n < limit).then_some(n)
        };
        for (prefix, width) in [("xmm", Width::Xmm), ("ymm", Width::Ymm), ("zmm", Width::Zmm)] {
            if let Some(n) = numbered(prefix, 32) {
                return Some(Reg::Vec(n, width));
            }
        }
        let several: [(&str, u8, fn(u8) -> Reg); 6] = [
            ("k", 8, Reg::Mask),
            ("mm", 8, Reg::Mmx),
            ("st", 8, Reg::X87),
            ("fp", 8, Reg::X87),
            ("cr", 16, Reg::Control),
            ("dr", 16, Reg::Debug),
        ];
        if let Some(found) = several
            .iter()
            .find_map(|(prefix, limit, make)| numbered(prefix, *limit).map(make))
        {
            return Some(found);
        }
        if let Some(n) = SEGMENTS.iter().position(|x| *x == name) {
            return Some(Reg::Segment(n as u8));
        }
        (0..16)
            .flat_map(|n| PARTS.map(|part| Reg::Int(n, part)))
            .find(|reg| reg.to_string() == name)
    }
}

impl fmt::Display for Reg {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Reg::Int(n, part) => {
                let name = INT[n as usize];
                match (n, part) {
                    (0..=7, Part::Quad) => write!(f, "r{name}"),
                    (0..=7, Part::Double) => write!(f, "e{name}"),
                    (0..=3, Part::Low) => write!(f, "{}l", &name[..1]),
                    (0..=3, Part::High) => write!(f, "{}h", &name[..1]),
                    (4..=7, Part::Low) => write!(f, "{name}l"),
                    (_, Part::Double) => write!(f, "{name}d"),
                    (8.., Part::Word) => write!(f, "{name}w"),
                    (8.., Part::Low) => write!(f, "{name}b"),
                    (8.., Part::Quad) | (_, Part::Word) => write!(f, "{name}"),
                    (_, Part::High) => write!(f, "{name}h"),
                }
            }
            Reg::Vec(n, Width::Zmm) => write!(f, "zmm{n}"),
            Reg::Vec(n, Width::Ymm) => write!(f, "ymm{n}"),
            Reg::Vec(n, Width::Xmm) => write!(f, "xmm{n}"),
            Reg::Mask(n) => write!(f, "k{n}"),
            Reg::Mmx(n) => write!(f, "mm{n}"),
            Reg::X87(n) => write!(f, "st{n}"),
            Reg::Segment(n) => write!(f, "{}", SEGMENTS[n as usize]),
            Reg::Control(n) => write!(f, "cr{n}"),
            Reg::Debug(n) => write!(f, "dr{n}"),
            single => {
                let found = SINGLE.iter().find(|x| x.0 == single);
                write!(f, "{}", found.expect("all others are in the table").2)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_and_wholes() {
        let eax = Reg::Int(0, Part::Double);
        let text = |x: Vec<Reg>| x.iter().map(Reg::to_string).collect::<Vec<_>>().join(" ");
        assert_eq!(text(eax.parts().collect()), "ax al ah");
        assert_eq!(text(eax.wholes().collect()), "rax");
        assert_eq!(text(Reg::Int(9, Part::Quad).parts().collect()), "r9d r9w r9b");
        assert_eq!(text(Reg::Vec(3, Width::Xmm).wholes().collect()), "zmm3 ymm3");
        assert_eq!(text(Reg::Int(0, Part::High).wholes().collect()), "rax eax ax");
    }

    #[test]
    fn numbers_are_different() {
        let all = ["RAX", "EAX", "AX", "AL", "AH", "SPL", "R15B", "XMM31", "ZMM0", "K7", "EFLAGS", "MXCSR", "CR15"];
        let mut numbers: Vec<_> = all.iter().map(|x| Reg::from_llvm(x).expect(x).index()).collect();
        numbers.sort();
        numbers.dedup();
        assert_eq!(numbers.len(), all.len());
    }
}
