//! From bytes to instructions, by the table in forms.rs. What is not in the table is unknown, never guessed.

use crate::forms::{
    Bit, Encoding, Field, Form, Forms, Key, Map, ModRm, OperandForm, OperandSize, Prefix, RegisterClass,
};
use crate::registers::{Part, Reg, Width};
use std::fmt;
use std::rc::Rc;

/// A place in memory.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    pub base: Option<Reg>,
    pub index: Option<Reg>,
    pub scale: u8,
    pub offset: i64,
    pub segment: Option<Reg>,
    pub bytes: Option<u16>,
    layout: Layout,
}

/// In which order LLVM has the parts of a place among its operands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Layout {
    /// Base, scale, index, offset, segment.
    Full,
    /// The address, and for the source the segment.
    Text,
    /// Offset, segment.
    Absolute,
}

impl Place {
    /// With their numbers among the parts.
    pub fn registers(&self) -> Vec<(usize, Reg)> {
        let (index, segment) = if self.layout == Layout::Full { (2, 4) } else { (0, 1) };
        let all = [(0, self.base), (index, self.index), (segment, self.segment)];
        all.into_iter().filter_map(|(at, reg)| Some((at, reg?))).collect()
    }

    /// Not several, by a vector of addresses, and not one of a string.
    pub fn is_one_place(&self) -> bool {
        self.layout != Layout::Text && !matches!(self.index, Some(Reg::Vec(..)))
    }

    /// Base, index and offset, or a scaled index: 1 cycle more on Zen ([Zen 4] 2.12).
    pub fn is_complex(&self) -> bool {
        self.index.is_some() && (self.scale > 1 || self.base.is_some() && self.offset != 0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Operand {
    Reg(Reg),
    Memory(Place),
    /// A number, or a condition.
    Number(i64),
}

/// What LLVM's rules look at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Reg(Reg),
    NoReg,
    Number(i64),
}

#[derive(Clone, Debug)]
pub struct Inst {
    pub form: Rc<Form>,
    pub operands: Vec<Operand>,
    pub address: u64,
    pub length: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failure {
    /// The bytes end within an instruction.
    End,
    /// No such instruction is in the table.
    Unknown,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Failure::End => "the code ends within an instruction",
            Failure::Unknown => "unknown instruction",
        })
    }
}

impl Inst {
    /// Each with the number that LLVM gives it, or its first part.
    pub fn numbered_operands(&self) -> impl Iterator<Item = (usize, &Operand)> {
        let mut next = 0;
        self.form.operands.iter().zip(&self.operands).map(move |(form, operand)| {
            let at = next;
            next += form.slots();
            (at, operand)
        })
    }

    pub fn explicit_defs(&self) -> impl Iterator<Item = (usize, Option<Reg>)> + '_ {
        self.operands[..self.form.defs].iter().enumerate().map(|(n, x)| match x {
            Operand::Reg(reg) => (n, Some(*reg)),
            _ => (n, None),
        })
    }

    /// How many operands LLVM has for what it reads.
    pub fn explicit_uses(&self) -> usize {
        self.form.operands.iter().map(|x| x.slots()).sum::<usize>() - self.form.defs
    }

    /// The operand that LLVM numbers so.
    pub fn llvm_operand(&self, number: usize) -> Option<Slot> {
        let (at, operand) = self.numbered_operands().take_while(|(at, _)| *at <= number).last()?;
        let reg = |x: Option<Reg>| x.map_or(Slot::NoReg, Slot::Reg);
        Some(match operand {
            Operand::Reg(reg) => Slot::Reg(*reg),
            Operand::Number(n) => Slot::Number(*n),
            Operand::Memory(place) => match (place.layout, number - at) {
                (Layout::Full, 0) | (Layout::Text, 0) => reg(place.base),
                (Layout::Full, 1) => Slot::Number(place.scale as i64),
                (Layout::Full, 2) => reg(place.index),
                (Layout::Full, 3) | (Layout::Absolute, 0) => Slot::Number(place.offset),
                _ => reg(place.segment),
            },
        })
    }

    pub fn place(&self) -> Option<&Place> {
        self.operands.iter().find_map(|x| match x {
            Operand::Memory(place) => Some(place),
            _ => None,
        })
    }

    /// All that are named in it, also within addresses.
    pub fn registers(&self) -> Vec<Reg> {
        let of = |x: &Operand| match x {
            Operand::Reg(reg) => vec![*reg],
            Operand::Memory(place) => place.registers().into_iter().map(|x| x.1).collect(),
            Operand::Number(_) => vec![],
        };
        self.operands.iter().flat_map(of).collect()
    }

    /// Where a direct jump or call goes.
    pub fn target(&self) -> Option<u64> {
        let relative = |x: &OperandForm| matches!(x, OperandForm::Relative { .. });
        let at = self.form.operands.iter().position(relative)?;
        match self.operands[at] {
            Operand::Number(n) => Some((self.address + self.length as u64).wrapping_add_signed(n)),
            _ => None,
        }
    }

    pub fn is_conditional_jump(&self) -> bool {
        self.form.is_branch && self.form.operands.contains(&OperandForm::Condition)
    }

    pub fn condition(&self) -> Option<i64> {
        let at = self.form.operands.iter().position(|x| *x == OperandForm::Condition)?;
        match self.operands[at] {
            Operand::Number(n) => Some(n),
            _ => None,
        }
    }
}

const CONDITIONS: [&str; 16] = ["o", "no", "b", "ae", "e", "ne", "be", "a", "s", "ns", "p", "np", "l", "ge", "le", "g"];

impl fmt::Display for Inst {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let form = &self.form;
        if form.lock {
            write!(f, "lock ")?;
        }
        if form.rep {
            write!(f, "rep ")?;
        }
        write!(f, "{}", form.mnemonic)?;
        if let Some(n) = self.condition() {
            write!(f, "{}", CONDITIONS[n as usize & 15])?;
        }
        let mut separator = " ";
        let is_shown = |x: &OperandForm| !matches!(x, OperandForm::Tied(_) | OperandForm::Condition);
        for (_, operand) in form.operands.iter().zip(&self.operands).filter(|(x, _)| is_shown(x)) {
            write!(f, "{separator}")?;
            separator = ", ";
            match (self.target(), operand) {
                (Some(target), Operand::Number(_)) => write!(f, "{target:#x}")?,
                (_, Operand::Number(n)) if (-9..=9).contains(n) => write!(f, "{n}")?,
                (_, Operand::Number(n)) if *n < 0 => write!(f, "-{:#x}", n.unsigned_abs())?,
                (_, Operand::Number(n)) => write!(f, "{n:#x}")?,
                (_, Operand::Reg(reg)) => write!(f, "{reg}")?,
                (_, Operand::Memory(place)) => write!(f, "{place}")?,
            }
        }
        Ok(())
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some(segment) = self.segment {
            write!(f, "{segment}:")?;
        }
        write!(f, "[")?;
        let mut plus = "";
        if let Some(base) = self.base {
            write!(f, "{base}")?;
            plus = " + ";
        }
        if let Some(index) = self.index {
            write!(f, "{plus}{index}")?;
            if self.scale > 1 {
                write!(f, "*{}", self.scale)?;
            }
            plus = " + ";
        }
        match self.offset {
            0 if !plus.is_empty() => {}
            n if n < 0 && !plus.is_empty() => write!(f, " - {:#x}", n.unsigned_abs())?,
            n => write!(f, "{plus}{n:#x}")?,
        }
        write!(f, "]")
    }
}

struct Bytes<'a> {
    all: &'a [u8],
    at: usize,
}

impl Bytes<'_> {
    fn next(&mut self) -> Result<u8, Failure> {
        let byte = self.peek()?;
        self.at += 1;
        Ok(byte)
    }

    fn peek(&self) -> Result<u8, Failure> {
        self.all.get(self.at).copied().ok_or(Failure::End)
    }

    /// A signed number.
    fn number(&mut self, bytes: u8) -> Result<i64, Failure> {
        let end = self.at + bytes as usize;
        let part = self.all.get(self.at..end).ok_or(Failure::End)?;
        self.at = end;
        let fill = if part.last().is_some_and(|x| x & 0x80 != 0) {
            0xff
        } else {
            0
        };
        let mut whole = [fill; 8];
        whole[..part.len()].copy_from_slice(part);
        Ok(i64::from_le_bytes(whole))
    }
}

/// The fourth and fifth bits of the numbers of registers, from REX, VEX or EVEX.
#[derive(Clone, Copy, Default)]
struct High {
    reg: u8,
    rm: u8,
    /// Of `rm` if it is a vector register.
    rm_vector: u8,
    index: u8,
    index_vector: u8,
}

/// All that comes before the operands.
struct Head {
    encoding: Encoding,
    map: Map,
    opcode: u8,
    /// The prefix that VEX and EVEX have within them.
    prefix: Prefix,
    high: High,
    wide: bool,
    long: bool,
    longest: bool,
    vvvv: u8,
    aaa: u8,
    zeroing: bool,
    broadcast: bool,
    legacy: LegacyPrefixes,
}

#[derive(Clone, Copy, Default)]
struct LegacyPrefixes {
    size: bool,
    address: bool,
    lock: bool,
    f3: bool,
    f2: bool,
    rex: Option<u8>,
    segment: Option<Reg>,
}

fn head(bytes: &mut Bytes) -> Result<Head, Failure> {
    let mut legacy = LegacyPrefixes::default();
    let first = loop {
        let byte = bytes.next()?;
        let mut is_rex = false;
        match byte {
            0x66 => legacy.size = true,
            0x67 => legacy.address = true,
            0xf0 => legacy.lock = true,
            0xf2 => (legacy.f2, legacy.f3) = (true, false),
            0xf3 => (legacy.f3, legacy.f2) = (true, false),
            0x26 | 0x2e | 0x36 | 0x3e => {} // Without a meaning in 64-bit code.
            0x64 | 0x65 => legacy.segment = Some(Reg::Segment(byte - 0x60)),
            0x40..=0x4f => {
                legacy.rex = Some(byte);
                is_rex = true;
            }
            _ => break byte,
        }
        if !is_rex {
            legacy.rex = None; // It only counts right before the opcode.
        }
    };
    let bit = |byte: u8, n: u8| byte >> n & 1;
    let embedded = |byte: u8| [Prefix::None, Prefix::P66, Prefix::F3, Prefix::F2][byte as usize & 3];
    let mut head = Head {
        encoding: Encoding::Legacy,
        map: Map::One,
        opcode: first,
        prefix: Prefix::Free,
        high: High::default(),
        wide: false,
        long: false,
        longest: false,
        vvvv: 0,
        aaa: 0,
        zeroing: false,
        broadcast: false,
        legacy,
    };
    match first {
        0xc5 => {
            let byte = bytes.next()?;
            head.encoding = Encoding::Vex;
            head.map = Map::F0;
            head.high.reg = (1 - bit(byte, 7)) << 3;
            head.vvvv = !byte >> 3 & 15;
            head.long = bit(byte, 2) == 1;
            head.prefix = embedded(byte);
            head.opcode = bytes.next()?;
        }
        0xc4 => {
            let (one, two) = (bytes.next()?, bytes.next()?);
            head.encoding = Encoding::Vex;
            head.map = match one & 31 {
                1 => Map::F0,
                2 => Map::F038,
                3 => Map::F03a,
                _ => return Err(Failure::Unknown),
            };
            head.high = high((1 - bit(one, 7)) << 3, (1 - bit(one, 6)) << 3, (1 - bit(one, 5)) << 3);
            head.wide = bit(two, 7) == 1;
            head.vvvv = !two >> 3 & 15;
            head.long = bit(two, 2) == 1;
            head.prefix = embedded(two);
            head.opcode = bytes.next()?;
        }
        0x62 => {
            let (one, two, three) = (bytes.next()?, bytes.next()?, bytes.next()?);
            head.encoding = Encoding::Evex;
            head.map = match one & 7 {
                1 => Map::F0,
                2 => Map::F038,
                3 => Map::F03a,
                5 => Map::Five,
                6 => Map::Six,
                _ => return Err(Failure::Unknown),
            };
            if bit(one, 3) == 1 || bit(two, 2) == 0 {
                return Err(Failure::Unknown); // Registers 16 to 31 of APX.
            }
            let (x, b) = ((1 - bit(one, 6)) << 3, (1 - bit(one, 5)) << 3);
            let high_of_vvvv = (1 - bit(three, 3)) << 4;
            head.high = High {
                reg: (1 - bit(one, 7)) << 3 | (1 - bit(one, 4)) << 4,
                rm: b,
                rm_vector: b | x << 1,
                index: x,
                index_vector: x | high_of_vvvv,
            };
            head.wide = bit(two, 7) == 1;
            head.vvvv = !two >> 3 & 15 | high_of_vvvv;
            head.prefix = embedded(two);
            head.zeroing = bit(three, 7) == 1;
            head.longest = bit(three, 6) == 1;
            head.long = bit(three, 5) == 1;
            head.broadcast = bit(three, 4) == 1;
            head.aaa = three & 7;
            head.opcode = bytes.next()?;
        }
        _ => {
            if let Some(rex) = legacy.rex {
                head.high = high(bit(rex, 2) << 3, bit(rex, 1) << 3, bit(rex, 0) << 3);
                head.wide = bit(rex, 3) == 1;
            }
            if first == 0x0f {
                head.opcode = bytes.next()?;
                head.map = match head.opcode {
                    0x38 => Map::F038,
                    0x3a => Map::F03a,
                    _ => Map::F0,
                };
                if head.map != Map::F0 {
                    head.opcode = bytes.next()?;
                }
            }
        }
    }
    Ok(head)
}

fn high(reg: u8, index: u8, rm: u8) -> High {
    High { reg, rm, rm_vector: rm, index, index_vector: index }
}

impl Head {
    /// How well the form fits, lower is better. None: not at all.
    fn fit(&self, form: &Form, modrm: Option<u8>) -> Option<u32> {
        let mut loose = 0;
        let mut allow = |is_exact: bool, price: u32| {
            if !is_exact {
                loose += price;
            }
        };
        let extension_fits = |wanted: Option<u8>, byte: u8| wanted.is_none_or(|x| x == byte >> 3 & 7);
        let fits = match (form.modrm, modrm) {
            (ModRm::Absent, _) => true,
            (ModRm::Exactly(wanted), Some(byte)) => wanted == byte,
            (ModRm::Registers { extension }, Some(byte)) => byte >= 0xc0 && extension_fits(extension, byte),
            (ModRm::Memory { extension }, Some(byte)) => byte < 0xc0 && extension_fits(extension, byte),
            (_, None) => false,
        };
        let is_set = |bit: Bit, value: bool| match bit {
            Bit::Ignored => true,
            Bit::Set => value,
            Bit::Clear => !value,
        };
        if !fits {
            return None;
        }
        if matches!(form.modrm, ModRm::Exactly(_)) {
            allow(true, 0);
        } else {
            allow(false, 1);
        }
        let legacy = &self.legacy;
        if form.encoding != Encoding::Legacy {
            let rounds = form.broadcast && matches!(form.modrm, ModRm::Registers { .. });
            let long_fits = rounds || is_set(form.long, self.long) && is_set(form.longest, self.longest);
            let evex_fits = form.encoding != Encoding::Evex
                || form.masked == (self.aaa != 0) && form.zeroing == self.zeroing && form.broadcast == self.broadcast;
            let all = form.prefix == self.prefix && is_set(form.wide, self.wide) && long_fits && evex_fits;
            return all.then_some(loose);
        }
        let prefix_fits = match form.prefix {
            Prefix::Free => true,
            Prefix::None => !legacy.size && !legacy.f2 && !legacy.f3,
            Prefix::P66 => legacy.size && !legacy.f2 && !legacy.f3,
            Prefix::F3 => legacy.f3,
            Prefix::F2 => legacy.f2,
        };
        // 41 90 exchanges eax and r8d.
        if form.short_address && !legacy.address || form.name == "NOOP" && self.high.rm != 0 {
            return None;
        }
        if !prefix_fits || form.lock && !legacy.lock || form.rep && !legacy.f3 && !legacy.f2 {
            return None;
        }
        allow(form.lock == legacy.lock, 8);
        // 90 is a nop first of all, and not `xchg eax, eax`.
        allow(
            !form
                .operands
                .iter()
                .any(|x| matches!(x, OperandForm::Register(Field::Opcode, _))),
            1,
        );
        if form.prefix == Prefix::Free {
            allow(form.rep == (legacy.f3 || legacy.f2), 4);
        }
        match form.wide {
            Bit::Set if !self.wide => return None,
            Bit::Clear => allow(!self.wide, 2),
            _ => {}
        }
        match form.size {
            OperandSize::Bits16 if !legacy.size || self.wide => return None,
            OperandSize::Bits32 if form.prefix == Prefix::Free && !self.wide => allow(!legacy.size, 6),
            OperandSize::Fixed if form.prefix == Prefix::Free => allow(!legacy.size, 1),
            _ => {}
        }
        Some(loose)
    }

    fn register(&self, field: Field, class: RegisterClass, number: u8) -> Result<Reg, Failure> {
        let is_vector = matches!(class, RegisterClass::Xmm | RegisterClass::Ymm | RegisterClass::Zmm);
        let high = match field {
            Field::Reg => self.high.reg,
            Field::Rm if is_vector => self.high.rm_vector,
            Field::Rm | Field::Opcode => self.high.rm,
            Field::Vvvv | Field::Last | Field::Aaa => 0,
        };
        let n = number | high;
        let int = |part: Part| {
            if n < 16 {
                Ok(Reg::Int(n, part))
            } else {
                Err(Failure::Unknown)
            }
        };
        match class {
            RegisterClass::Bits8 => {
                let is_high = (4..8).contains(&n) && self.encoding == Encoding::Legacy && self.legacy.rex.is_none();
                if is_high {
                    Ok(Reg::Int(n - 4, Part::High))
                } else {
                    int(Part::Low)
                }
            }
            RegisterClass::Bits16 => int(Part::Word),
            RegisterClass::Bits32 => int(Part::Double),
            RegisterClass::Bits64 => int(Part::Quad),
            RegisterClass::Xmm => Ok(Reg::Vec(n, Width::Xmm)),
            RegisterClass::Ymm => Ok(Reg::Vec(n, Width::Ymm)),
            RegisterClass::Zmm => Ok(Reg::Vec(n, Width::Zmm)),
            RegisterClass::Mask => Ok(Reg::Mask(n & 7)),
            RegisterClass::Mmx => Ok(Reg::Mmx(n & 7)),
            RegisterClass::X87 => Ok(Reg::X87(n & 7)),
            RegisterClass::Segment if number < 6 => Ok(Reg::Segment(number)),
            RegisterClass::Segment => Err(Failure::Unknown),
            RegisterClass::Control => Ok(Reg::Control(n & 15)),
            RegisterClass::Debug => Ok(Reg::Debug(n & 15)),
        }
    }

    fn place(
        &self,
        bytes: &mut Bytes,
        modrm: u8,
        form: &Form,
        size: Option<u16>,
        index_class: RegisterClass,
    ) -> Result<Place, Failure> {
        let part = if self.legacy.address { Part::Double } else { Part::Quad };
        let (mode, low) = (modrm >> 6, modrm & 7);
        let mut place = Place {
            base: Some(Reg::Int(low | self.high.rm, part)),
            index: None,
            scale: 1,
            offset: 0,
            segment: self.legacy.segment,
            bytes: size,
            layout: Layout::Full,
        };
        let mut has_wide_offset = mode == 2;
        if low == 4 {
            let sib = bytes.next()?;
            place.scale = 1 << (sib >> 6);
            let index = sib >> 3 & 7;
            place.index = match index_class {
                RegisterClass::Bits64 => {
                    let n = index | self.high.index;
                    (n != 4).then_some(Reg::Int(n, part))
                }
                RegisterClass::Xmm => Some(Reg::Vec(index | self.high.index_vector, Width::Xmm)),
                RegisterClass::Ymm => Some(Reg::Vec(index | self.high.index_vector, Width::Ymm)),
                _ => Some(Reg::Vec(index | self.high.index_vector, Width::Zmm)),
            };
            place.base = Some(Reg::Int(sib & 7 | self.high.rm, part));
            if sib & 7 == 5 && mode == 0 {
                place.base = None;
                has_wide_offset = true;
            }
        } else if low == 5 && mode == 0 {
            place.base = Some(Reg::Rip);
            has_wide_offset = true;
        }
        if mode == 1 {
            place.offset = bytes.number(1)? * form.displacement_scale as i64;
        } else if has_wide_offset {
            place.offset = bytes.number(4)?;
        }
        Ok(place)
    }
}

/// The instruction at the start of `code`, which is at `address`.
pub fn decode(forms: &Forms, code: &[u8], address: u64) -> Result<Inst, Failure> {
    let mut bytes = Bytes { all: &code[..code.len().min(15)], at: 0 };
    let head = head(&mut bytes)?;
    let modrm = bytes.peek().ok();
    let key = Key { encoding: head.encoding, map: head.map, opcode: head.opcode };
    let fitting = forms.of(key).iter().filter_map(|x| Some((head.fit(x, modrm)?, x)));
    let Some((_, form)) = fitting.min_by_key(|x| x.0) else {
        return Err(Failure::Unknown);
    };
    let modrm = if form.modrm == ModRm::Absent { 0 } else { bytes.next()? };
    // The place in memory comes before all numbers.
    let mut place = None;
    for operand in &form.operands {
        if let OperandForm::Memory { bytes: size, index } = *operand {
            place = Some(head.place(&mut bytes, modrm, form, size, index)?);
        }
    }
    let mut operands: Vec<Operand> = vec![];
    let address_part = if head.legacy.address { Part::Double } else { Part::Quad };
    let text = |n: u8, bytes: Option<u16>, segment: Option<Reg>| {
        let base = Some(Reg::Int(n, address_part));
        Operand::Memory(Place { base, index: None, scale: 1, offset: 0, segment, bytes, layout: Layout::Text })
    };
    for operand in &form.operands {
        operands.push(match *operand {
            OperandForm::Register(field, class) => {
                let number = match field {
                    Field::Reg => modrm >> 3 & 7,
                    Field::Rm => modrm & 7,
                    Field::Vvvv => head.vvvv,
                    Field::Opcode => head.opcode & 7,
                    Field::Last => bytes.next()? >> 4,
                    Field::Aaa => head.aaa,
                };
                Operand::Reg(head.register(field, class, number)?)
            }
            OperandForm::Memory { .. } => Operand::Memory(place.expect("it was just read")),
            OperandForm::Source { bytes } => text(6, bytes, head.legacy.segment),
            OperandForm::Destination { bytes } => text(7, bytes, None),
            OperandForm::Absolute { bytes: size } => Operand::Memory(Place {
                base: None,
                index: None,
                scale: 1,
                offset: bytes.number(if head.legacy.address { 4 } else { 8 })?,
                segment: head.legacy.segment,
                bytes: size,
                layout: Layout::Absolute,
            }),
            OperandForm::Immediate { bytes: size } | OperandForm::Relative { bytes: size } => {
                Operand::Number(bytes.number(size)?)
            }
            OperandForm::Condition => Operand::Number((head.opcode & 15) as i64),
            OperandForm::Tied(n) => operands[n],
        });
    }
    Ok(Inst { form: form.clone(), operands, address, length: bytes.at as u8 })
}

/// All instructions of a piece of code, up to the first that is unknown.
pub fn decode_all(forms: &Forms, code: &[u8], address: u64) -> (Vec<Inst>, Option<(u64, Failure)>) {
    let (mut all, mut at) = (vec![], 0);
    while at < code.len() {
        match decode(forms, &code[at..], address + at as u64) {
            Ok(inst) => {
                at += inst.length as usize;
                all.push(inst);
            }
            Err(failure) => return (all, Some((address + at as u64, failure))),
        }
    }
    (all, None)
}
