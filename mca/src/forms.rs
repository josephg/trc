//! The instructions of x86-64: how each is encoded, what it reads and writes. From data/instructions.txt, which
//! tools/tables.py makes of LLVM's descriptions (see NOTICE).

use crate::model::ClassId;
use crate::registers::Reg;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Encoding {
    Legacy,
    Vex,
    Evex,
}

/// The tables of opcodes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Map {
    One,
    F0,
    F038,
    F03a,
    Five,
    Six,
}

/// The prefix that belongs to the opcode.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Prefix {
    /// There is none, and others mean what they always do.
    Free,
    /// There must be none.
    None,
    P66,
    F3,
    F2,
}

/// What the byte after the opcode has to be.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ModRm {
    /// There is none.
    Absent,
    Registers {
        extension: Option<u8>,
    },
    Memory {
        extension: Option<u8>,
    },
    Exactly(u8),
}

/// What a bit of the encoding has to be.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Bit {
    Clear,
    Set,
    Ignored,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum OperandSize {
    Fixed,
    Bits16,
    Bits32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum RegisterClass {
    Bits8,
    Bits16,
    Bits32,
    Bits64,
    Xmm,
    Ymm,
    Zmm,
    Mask,
    Mmx,
    X87,
    Segment,
    Control,
    Debug,
}

/// Where in the encoding a register is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Field {
    Reg,
    Rm,
    Vvvv,
    Opcode,
    /// The high half of the last byte.
    Last,
    /// The mask of EVEX.
    Aaa,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum OperandForm {
    Register(Field, RegisterClass),
    /// How many bytes, if that is known. `index`: vectors of addresses have a vector as index.
    Memory {
        bytes: Option<u16>,
        index: RegisterClass,
    },
    /// `movs`, `lods` and the like: by rsi, or by rdi.
    Source {
        bytes: Option<u16>,
    },
    Destination {
        bytes: Option<u16>,
    },
    /// An address without registers, of 8 bytes.
    Absolute {
        bytes: Option<u16>,
    },
    Immediate {
        bytes: u8,
    },
    /// How far to jump.
    Relative {
        bytes: u8,
    },
    /// The condition in the low half of the opcode.
    Condition,
    /// The same as the operand with this number.
    Tied(usize),
}

impl OperandForm {
    /// How many operands LLVM has for it.
    pub fn slots(self) -> usize {
        match self {
            OperandForm::Memory { .. } => 5,
            OperandForm::Source { .. } | OperandForm::Absolute { .. } => 2,
            _ => 1,
        }
    }
}

#[derive(Debug)]
pub struct Form {
    /// As LLVM names it, `VPADDBYrm`.
    pub name: String,
    pub mnemonic: String,
    pub encoding: Encoding,
    pub map: Map,
    pub opcode: u8,
    pub prefix: Prefix,
    pub modrm: ModRm,
    pub wide: Bit,
    pub size: OperandSize,
    /// 256 bits, and 512 bits.
    pub long: Bit,
    pub longest: Bit,
    pub masked: bool,
    pub zeroing: bool,
    /// One element for all, or a way to round.
    pub broadcast: bool,
    pub rounding: bool,
    pub lock: bool,
    pub rep: bool,
    /// It needs the prefix for addresses of 32 bits.
    pub short_address: bool,
    /// By what a displacement of one byte is multiplied.
    pub displacement_scale: u8,
    /// Of `operands`, how many are results. They come first.
    pub defs: usize,
    pub operands: Vec<OperandForm>,
    pub implicit_defs: Vec<Reg>,
    pub implicit_uses: Vec<Reg>,
    pub loads: bool,
    pub stores: bool,
    pub is_call: bool,
    pub is_return: bool,
    pub is_branch: bool,
    pub class: ClassId,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Key {
    pub encoding: Encoding,
    pub map: Map,
    pub opcode: u8,
}

pub struct Forms {
    by_opcode: HashMap<Key, Vec<Rc<Form>>>,
    by_name: HashMap<String, Rc<Form>>,
}

/// data/instructions.txt, to be read once per thread.
static TEXT: &str = include_str!("../data/instructions.txt");

impl Forms {
    pub fn read() -> Forms {
        let mut forms = Forms { by_opcode: HashMap::new(), by_name: HashMap::new() };
        for line in TEXT.lines().filter(|x| !x.starts_with('#')) {
            let form = Rc::new(parse(line).unwrap_or_else(|| panic!("data/instructions.txt: {line}")));
            let key = Key { encoding: form.encoding, map: form.map, opcode: form.opcode };
            forms.by_opcode.entry(key).or_default().push(form.clone());
            if let ModRm::Absent = form.modrm {
                let conditions = form.operands.contains(&OperandForm::Condition);
                let registers = form
                    .operands
                    .iter()
                    .any(|x| matches!(x, OperandForm::Register(Field::Opcode, _)));
                let others = if conditions {
                    1..16
                } else if registers {
                    1..8
                } else {
                    0..0
                };
                for n in others {
                    let key = Key { opcode: form.opcode + n, ..key };
                    forms.by_opcode.entry(key).or_default().push(form.clone());
                }
            } else if form.operands.contains(&OperandForm::Condition) {
                for n in 1..16 {
                    let key = Key { opcode: form.opcode + n, ..key };
                    forms.by_opcode.entry(key).or_default().push(form.clone());
                }
            }
            forms.by_name.insert(form.name.clone(), form);
        }
        forms
    }

    pub fn of(&self, key: Key) -> &[Rc<Form>] {
        self.by_opcode.get(&key).map_or(&[], |x| x)
    }

    pub fn named(&self, name: &str) -> Option<&Rc<Form>> {
        self.by_name.get(name)
    }
}

fn parse(line: &str) -> Option<Form> {
    let fields: Vec<&str> = line.split(' ').collect();
    let [name, mnemonic, encoding, map, opcode, prefix, modrm, attributes, defs, operands, written, read, flags, class] =
        fields[..].try_into().ok()?;
    let has = |x: &str| attributes.split(',').any(|y| y == x);
    let bit = |set: &str, ignored: &str| match (has(ignored), has(set)) {
        (true, _) => Bit::Ignored,
        (_, true) => Bit::Set,
        _ => Bit::Clear,
    };
    let registers = |x: &str| -> Option<Vec<Reg>> { x.split(',').filter(|x| *x != "-").map(Reg::from_llvm).collect() };
    Some(Form {
        name: name.to_string(),
        mnemonic: mnemonic.to_string(),
        encoding: match encoding {
            "legacy" => Encoding::Legacy,
            "vex" => Encoding::Vex,
            "evex" => Encoding::Evex,
            _ => return None,
        },
        map: match map {
            "1" => Map::One,
            "0f" => Map::F0,
            "0f38" => Map::F038,
            "0f3a" => Map::F03a,
            "5" => Map::Five,
            "6" => Map::Six,
            _ => return None,
        },
        opcode: u8::from_str_radix(opcode, 16).ok()?,
        prefix: match prefix {
            "-" => Prefix::Free,
            "none" => Prefix::None,
            "66" => Prefix::P66,
            "f3" => Prefix::F3,
            "f2" => Prefix::F2,
            _ => return None,
        },
        modrm: match modrm.split_at(1) {
            ("-", "") => ModRm::Absent,
            ("r", "") => ModRm::Registers { extension: None },
            ("m", "") => ModRm::Memory { extension: None },
            ("r", n) => ModRm::Registers { extension: Some(n.parse().ok()?) },
            ("m", n) => ModRm::Memory { extension: Some(n.parse().ok()?) },
            ("=", byte) => ModRm::Exactly(u8::from_str_radix(byte, 16).ok()?),
            _ => return None,
        },
        wide: bit("w", "wig"),
        size: match (has("o16"), has("o32")) {
            (true, _) => OperandSize::Bits16,
            (_, true) => OperandSize::Bits32,
            _ => OperandSize::Fixed,
        },
        long: bit("256", "lig"),
        longest: bit("512", "lig"),
        masked: has("k"),
        zeroing: has("z"),
        broadcast: has("b"),
        rounding: has("rc"),
        lock: has("lock"),
        rep: has("rep"),
        short_address: has("a32"),
        displacement_scale: match attributes.split(',').find_map(|x| x.strip_prefix("disp")) {
            Some(scale) => scale.parse().ok()?,
            None => 1,
        },
        defs: defs.parse().ok()?,
        operands: operands
            .split(',')
            .filter(|x| *x != "-")
            .map(parse_operand)
            .collect::<Option<_>>()?,
        implicit_defs: registers(written)?,
        implicit_uses: registers(read)?,
        loads: flags.contains('l'),
        stores: flags.contains('s'),
        is_call: flags.contains('c'),
        is_return: flags.contains('r'),
        is_branch: flags.contains('j'),
        class: ClassId(class.parse().ok()?),
    })
}

fn parse_operand(text: &str) -> Option<OperandForm> {
    if text == "cond" {
        return Some(OperandForm::Condition);
    }
    if let Some(n) = text.strip_prefix('=') {
        return Some(OperandForm::Tied(n.parse().ok()?));
    }
    let (place, rest) = text.split_once(':')?;
    let (first, index) = rest.split_once('/').unwrap_or((rest, "r64"));
    let bytes = || {
        if first == "?" {
            Some(None)
        } else {
            first.parse().ok().map(Some)
        }
    };
    let class = |name: &str| {
        Some(match name {
            "r8" => RegisterClass::Bits8,
            "r16" => RegisterClass::Bits16,
            "r32" => RegisterClass::Bits32,
            "r64" => RegisterClass::Bits64,
            "xmm" => RegisterClass::Xmm,
            "ymm" => RegisterClass::Ymm,
            "zmm" => RegisterClass::Zmm,
            "k" => RegisterClass::Mask,
            "mm" => RegisterClass::Mmx,
            "st" => RegisterClass::X87,
            "seg" => RegisterClass::Segment,
            "cr" => RegisterClass::Control,
            "dr" => RegisterClass::Debug,
            _ => return None,
        })
    };
    let register = |field: Field| Some(OperandForm::Register(field, class(first)?));
    match place {
        "reg" => register(Field::Reg),
        "rm" => register(Field::Rm),
        "vvvv" => register(Field::Vvvv),
        "opcode" => register(Field::Opcode),
        "last" => register(Field::Last),
        "aaa" => register(Field::Aaa),
        "mem" => Some(OperandForm::Memory { bytes: bytes()?, index: class(index)? }),
        "rsi" => Some(OperandForm::Source { bytes: bytes()? }),
        "rdi" => Some(OperandForm::Destination { bytes: bytes()? }),
        "abs" => Some(OperandForm::Absolute { bytes: bytes()? }),
        "imm" => Some(OperandForm::Immediate { bytes: first.parse().ok()? }),
        "rel" => Some(OperandForm::Relative { bytes: first.parse().ok()? }),
        _ => None,
    }
}
