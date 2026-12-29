//! The kinds of instructions, `Op`, and one table of what each of them does: what it reads, what it gives, what else
//! happens. Who wants to know that asks here and keeps no list of kinds. A kind without a row does not compile.
//!
//! What the operands mean stands beside each row. How an instruction looks is in `ir.rs`: `ty`, `a`, `b`, `x`, and more
//! words in `extra`.
use crate::ir::{Inst, Ref, NARGS, NOREF};
use crate::lex::k;

/// Which of its words are values, each a `Ref`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reads {
    Nothing,
    A,
    B,
    Both,
    /// `a` and `b`, if they are not `NOREF`.
    Given,
    /// In `extra[a..]`: where to, an offset, from where or what, and an offset or a number.
    Moved,
    /// In `extra[b..]`: the number of arguments and flags, where the result goes or `NOREF`, the arguments.
    Called,
    /// `a`, and in `extra[b..]`: the old value and the new one.
    Swapped,
}
/// What type the value has that it gives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gives {
    Nothing,
    /// `ty`. For all others that is the type of something else.
    Own,
    Bool,
    /// An address, a size, or the second word of a result.
    Word,
    /// A number of 64 bits with a sign, whatever the discriminant has.
    Discriminant,
}
/// What happens besides that.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does {
    /// It only computes, and costs so little that it may be done in vain.
    Little,
    /// It only computes.
    Computes,
    /// It only loads: what is written meanwhile makes a difference.
    Loads,
    /// The compiler evaluates a constant, now at the latest. That may be an error, or a panic of the program.
    Evaluates,
    /// It may copy a constant to a place of its own, but nothing that others know of.
    Copies,
    /// It only computes, or panics.
    Checks,
    /// It changes a local.
    Sets,
    /// It writes to memory.
    Writes,
    /// Other threads may see it or change what is read. It keeps its place among all that has to do with memory.
    Syncs,
    /// Code from elsewhere runs: it reads and writes, and may panic.
    Calls,
    /// A label or a jump.
    Leads,
    /// It leaves the body.
    Returns,
    /// It ends the program or begins a panic.
    Stops,
    /// Nothing: it says something of what is before or behind it.
    Says,
    /// Not in a finished body: `Fx::elab` and `Fx::states` replace it.
    Early,
}
/// What there is to know of a kind.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub reads: Reads,
    pub gives: Gives,
    pub does: Does,
}

macro_rules! ops {
    ($($op:ident $reads:ident $gives:ident $does:ident)*) => {
        #[allow(clippy::upper_case_acronyms)]
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(u8)]
        pub enum Op { $($op),* }
        impl Op {
            pub const ALL: &[Op] = &[$(Op::$op),*];
            const ROWS: [Row; Op::ALL.len()] =
                [$(Row { reads: Reads::$reads, gives: Gives::$gives, does: Does::$does }),*];
        }
    }
}
ops! {
//  kind    reads    gives         does
    // a and b, of type ty; for a shift b has any
    MUL     Both     Own           Checks
    DIV     Both     Own           Checks
    REM     Both     Own           Checks
    ADD     Both     Own           Checks
    SUB     Both     Own           Checks
    SHL     Both     Own           Checks
    SHR     Both     Own           Checks
    AND     Both     Own           Little
    XOR     Both     Own           Little
    OR      Both     Own           Little
    WMUL    Both     Own           Little
    WADD    Both     Own           Little
    WSUB    Both     Own           Little
    // ty: the type of the operands
    EQ      Both     Bool          Little
    NE      Both     Bool          Little
    LT      Both     Bool          Little
    GT      Both     Bool          Little
    LE      Both     Bool          Little
    GE      Both     Bool          Little
    NEG     A        Own           Checks
    NOT     A        Own           Little
    WNEG    A        Own           Little
    // a: value, b: its type
    CAST    A        Own           Little
    // local a = b
    SET     B        Nothing       Sets
    // a: pointer, b: offset
    LOAD    A        Own           Loads
    // a: pointer, b: value, x: offset
    STORE   Both     Nothing       Writes
    // a: pointer, b: offset in bytes
    PADD    A        Word          Little
    // a: pointer, b: number of the field, ty: the type that has it, whose layout is not yet known
    FIELD   A        Word          Computes
    // a: pointer, b: index, ty: type of the elements
    ELEM    Both     Word          Little
    // of a value of type ty
    COPY    Moved    Nothing       Writes
    // with a value, or with x = 1 what is at that address, so many times
    FILL    Moved    Nothing       Writes
    // unless a < b, both without a sign
    CHKIDX  Both     Nothing       Checks
    // unless a <= b
    CHKLE   Both     Nothing       Checks
    // unless a != b; ty: the type of the operands
    CHKNE   Both     Nothing       Checks
    // a: a fn, or GENF | index in `gcalls`; ty: type of the result
    CALL    Called   Own           Calls
    // In a generic body, with operands that travel as the instance says. Behind the arguments come as many types: an
    // argument with one (not NONE) is the address of the value.
    CALLG   Called   Own           Calls
    // the second register of the result of the call right before it
    RET2    Nothing  Word          Says
    // a: label
    LABEL   Nothing  Nothing       Leads
    JMP     Nothing  Nothing       Leads
    // a: condition, b: label
    BRT     A        Nothing       Leads
    BRF     A        Nothing       Leads
    // a, b: values
    RET     Given    Nothing       Returns
    // ty: type of the result, a: address of the value, b: where the caller wants it
    RETG    Given    Nothing       Returns
    // Of the enum of type ty at address a: is it of variant b (of all) | its discriminant | says that it is of variant
    // b, at a + x
    ISVAR   A        Bool          Loads
    DISC    A        Discriminant  Loads
    SETVAR  A        Nothing       Writes
    // size of ty, or what else a asks about it
    SIZEOF  Nothing  Word          Computes
    // the value, a scalar | the address of the value of const a for its arguments b, a tuple type
    ACONST  Nothing  Own           Evaluates
    ACADDR  Nothing  Word          Evaluates
    // address of the code of b, a fn item or closure type
    FNADDR  Nothing  Word          Computes
    // x: a `Trap`; a = data object with the text | a, b = tokens of the condition | 0, 0. Which: `At::kind`. 0, 1:
    // `intrinsics::abort`
    TRAP    Nothing  Nothing       Stops
    // x: a `Note`
    NOP     Nothing  Nothing       Says
    // a float literal: a = as f64, b = as f32 (constants with the bits)
    FCONST  Nothing  Own           Computes
    // the high half of the product of two u64
    UMULH   Both     Own           Computes
    // address: a, an ACADDR, or if the value there has a cell in it or needs drop b, that of a copy
    PICK    Both     Word          Copies
    // `un` b of a, of 32 or 64 bits
    UN      A        Own           Computes
    // a rotated right by b, which is of the same type
    ROR     Both     Own           Computes
    // the bits of a as a value of ty: from an integer to a float, or back
    BITS    A        Own           Computes
    // Atomic, on arm64 and x86-64: load from a, b = 1: an ordinary one will do; store b (sequentially consistent on
    // x86-64, at least release on arm64). Then those that give the old value, sequentially consistent: *a changed by
    // b; `AMAX` and `AMIN` by the sign of ty; AAND to AMIN only on arm64.
    ALOAD   A        Own           Syncs
    ASTORE  Both     Nothing       Syncs
    AXCHG   Both     Own           Syncs
    AADD    Both     Own           Syncs
    AAND    Both     Own           Syncs
    AOR     Both     Own           Syncs
    AXOR    Both     Own           Syncs
    AMAX    Both     Own           Syncs
    AMIN    Both     Own           Syncs
    // *a = the new value if it is the old one; gives what it was
    ACAS    Swapped  Own           Syncs
    // a = 1: only loads before it
    FENCE   Nothing  Nothing       Syncs
    // nobody knows what now happens to the memory at a; no instruction, see `black_box`
    HIDE    A        Nothing       Syncs
    // The value at path a (see `Path`) is there | was moved away, or is not there yet (b = token) | is of variant b, or
    // not if b has the top bit
    INITP   Nothing  Nothing       Early
    MOVEP   Nothing  Nothing       Early
    VARP    Nothing  Nothing       Early
    // drops the value of type ty at address a. Before `elab`: b = path or NONE; after: see DF_*
    DROP    A        Nothing       Calls
    // drop flag (a local) a = x, or b flags at extra[a..]
    DSET    Nothing  Nothing       Writes
    // an async body stops here, and goes on at label a
    YIELD   Nothing  Nothing       Early
    // the `SET`s behind it that say `OnlyIf::True` happen only if a is true, those with `OnlyIf::False` if not
    WHEN    A        Nothing       Says
    // The address of the copy that this thread has of the `#[thread_local]` static a, an `OBJ`; not for wasm, where
    // there is one thread. One is enough for a body, before its loops: a thread runs a call to its end. That holds for
    // a coroutine too: `Fx::states` has made one body for a single poll of it, which returns at each `YIELD`, before
    // any body is taken in or `values` sees it. What the program itself keeps across an `.await` is in the state, as
    // with rustc.
    THREAD  Nothing  Word          Computes
}
pub use Op::*;

/// Kinds that belong together, for patterns.
macro_rules! checked {
    () => {
        $crate::op::MUL
            | $crate::op::DIV
            | $crate::op::REM
            | $crate::op::ADD
            | $crate::op::SUB
            | $crate::op::SHL
            | $crate::op::SHR
    };
}
macro_rules! bitwise {
    () => {
        $crate::op::AND | $crate::op::XOR | $crate::op::OR
    };
}
macro_rules! wrapping {
    () => {
        $crate::op::WMUL | $crate::op::WADD | $crate::op::WSUB
    };
}
macro_rules! comparison {
    () => {
        $crate::op::EQ | $crate::op::NE | $crate::op::LT | $crate::op::GT | $crate::op::LE | $crate::op::GE
    };
}
macro_rules! check {
    () => {
        $crate::op::CHKIDX | $crate::op::CHKLE | $crate::op::CHKNE
    };
}
/// All with two operands of one type (a shift may have another one on the right) that a processor has as they are.
macro_rules! arithmetic {
    () => {
        $crate::op::checked!() | $crate::op::bitwise!() | $crate::op::wrapping!()
    };
}
macro_rules! binary {
    () => {
        $crate::op::arithmetic!() | $crate::op::comparison!()
    };
}
/// Those that change what is there and give what was.
macro_rules! exchange {
    () => {
        $crate::op::AXCHG
            | $crate::op::AADD
            | $crate::op::AAND
            | $crate::op::AOR
            | $crate::op::AXOR
            | $crate::op::AMAX
            | $crate::op::AMIN
    };
}
pub(crate) use {arithmetic, binary, bitwise, check, checked, comparison, exchange, wrapping};

impl Op {
    #[inline(always)]
    pub fn row(self) -> &'static Row {
        const { assert!(Op::ALL.len() <= 256) };
        static ROWS: [Row; Op::ALL.len()] = Op::ROWS;
        &ROWS[self as usize]
    }
    /// Has it a value, and of what type?
    #[inline(always)]
    pub fn gives(self) -> Gives {
        self.row().gives
    }
    /// Is `ty` of such an instruction the type of its value?
    #[inline(always)]
    pub fn is_typed(self) -> bool {
        self.gives() == Gives::Own
    }
    /// Is `a` a value that it reads?
    #[inline(always)]
    pub fn reads_a(self) -> bool {
        matches!(self.row().reads, Reads::A | Reads::Both | Reads::Given | Reads::Swapped)
    }
    #[inline(always)]
    pub fn reads_b(self) -> bool {
        matches!(self.row().reads, Reads::B | Reads::Both | Reads::Given)
    }
    /// Does nothing happen but that it gives its value? Then it can go if nobody needs that.
    #[inline(always)]
    pub fn only_gives(self) -> bool {
        matches!(self.row().does, Does::Little | Does::Computes | Does::Loads | Does::Evaluates | Does::Copies)
    }
    /// Does it do just that, and cost little?
    #[inline(always)]
    pub fn is_cheap(self) -> bool {
        self.row().does == Does::Little
    }
    /// May a panic come out of it?
    #[inline(always)]
    pub fn may_panic(self) -> bool {
        matches!(self.row().does, Does::Checks | Does::Calls | Does::Stops)
    }
    /// May it change memory that others look at, or must it keep its place among those that do? `STORE` and `COPY`
    /// too, and what is only for this body: flags, and the copy that `PICK` makes.
    #[inline(always)]
    pub fn may_write(self) -> bool {
        matches!(self.row().does, Does::Writes | Does::Syncs | Does::Calls | Does::Copies)
    }
    /// Does what comes behind it not follow it?
    #[inline(always)]
    pub fn ends(self) -> bool {
        matches!(self.row().does, Does::Returns | Does::Stops) || self == JMP
    }
    /// The operator that is written as token `t`, with two operands. Without a check it is `wraps()`.
    pub fn of_token(t: u32) -> Op {
        match t {
            k::STAR => MUL,
            k::SLASH => DIV,
            k::PCT => REM,
            k::PLUS => ADD,
            k::MINUS => SUB,
            k::SHL => SHL,
            k::SHR => SHR,
            k::AND => AND,
            k::XOR => XOR,
            k::OR => OR,
            k::EQEQ => EQ,
            k::NE => NE,
            k::LT => LT,
            k::GT => GT,
            k::LE => LE,
            k::GE => GE,
            _ => unreachable!("token {t} is no operator"),
        }
    }
    /// Is `b` a type?
    #[inline]
    pub fn has_type_in_b(self) -> bool {
        matches!(self, CAST | ACONST | ACADDR | FNADDR)
    }
    #[inline(always)]
    pub fn is_comparison(self) -> bool {
        matches!(self, comparison!())
    }
    /// The comparison that holds where this one does not, if neither side is a NaN.
    #[inline]
    pub fn negated(self) -> Op {
        match self {
            EQ => NE,
            NE => EQ,
            LT => GE,
            GT => LE,
            LE => GT,
            GE => LT,
            _ => unreachable!("{self:?} compares nothing"),
        }
    }
    /// The one that says the same with the sides changed.
    #[inline]
    pub fn mirrored(self) -> Op {
        match self {
            EQ => EQ,
            NE => NE,
            LT => GT,
            GT => LT,
            LE => GE,
            GE => LE,
            _ => unreachable!("{self:?} compares nothing"),
        }
    }
    /// The operator without a check for overflow.
    #[inline]
    pub const fn wraps(self) -> Op {
        match self {
            ADD => WADD,
            SUB => WSUB,
            MUL => WMUL,
            NEG => WNEG,
            o => o,
        }
    }
}

/// An `Op` as it lies in an instruction, and so in images, where any byte is a value.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct OpByte(u8);
crate::plain_keys! {
    OpByte: u8;
}
impl From<Op> for OpByte {
    #[inline(always)]
    fn from(o: Op) -> OpByte {
        OpByte::of(o)
    }
}
impl OpByte {
    #[inline(always)]
    pub const fn of(o: Op) -> OpByte {
        OpByte(o as u8)
    }
    /// For one that lies in a number, with something else above it that is cut off.
    #[inline(always)]
    pub const fn from_bits(bits: u32) -> OpByte {
        OpByte(bits as u8)
    }
    #[inline(always)]
    pub const fn bits(self) -> u8 {
        self.0
    }
    #[inline(always)]
    pub fn get(self) -> Op {
        // One that is no kind can only be in a broken image: the program stops there.
        static KINDS: [Op; 256] = {
            let mut l = [TRAP; 256];
            let mut i = 0;
            while i < Op::ALL.len() {
                l[Op::ALL[i] as usize] = Op::ALL[i];
                i += 1;
            }
            l
        };
        KINDS[self.0 as usize]
    }
}

impl Inst {
    /// The values that it reads, also those in `extra`.
    pub fn refs<'e>(&self, extra: &'e [u32]) -> impl Iterator<Item = Ref> + use<'e> {
        let (own, more): (_, &[u32]) = match self.op().row().reads {
            Reads::Nothing => ([NOREF; 2], &[]),
            Reads::A => ([self.a, NOREF], &[]),
            Reads::B => ([self.b, NOREF], &[]),
            Reads::Both | Reads::Given => ([self.a, self.b], &[]),
            Reads::Moved => ([extra[self.a as usize], extra[self.a as usize + 2]], &[]),
            Reads::Called => {
                let e = &extra[self.b as usize..];
                ([NOREF; 2], &e[1..2 + (e[0] & NARGS) as usize])
            }
            Reads::Swapped => ([self.a, NOREF], &extra[self.b as usize..][..2]),
        };
        own.into_iter().chain(more.iter().copied()).filter(|r| *r != NOREF)
    }
    /// Calls `f` with each value that it reads, also those in `extra`.
    #[inline(always)]
    pub fn each_ref(&mut self, extra: &mut [u32], mut f: impl FnMut(&mut Ref)) {
        #[inline(always)]
        fn given(r: &mut Ref, f: &mut impl FnMut(&mut Ref)) {
            if *r != NOREF {
                f(r)
            }
        }
        match self.op().row().reads {
            Reads::Nothing => {}
            Reads::A => given(&mut self.a, &mut f),
            Reads::B => given(&mut self.b, &mut f),
            Reads::Both | Reads::Given => {
                given(&mut self.a, &mut f);
                given(&mut self.b, &mut f);
            }
            Reads::Moved => {
                let e = &mut extra[self.a as usize..];
                f(&mut e[0]);
                f(&mut e[2]);
            }
            Reads::Called => {
                let e = &mut extra[self.b as usize..];
                let n = (e[0] & NARGS) as usize;
                e[1..2 + n].iter_mut().for_each(|r| given(r, &mut f));
            }
            Reads::Swapped => {
                given(&mut self.a, &mut f);
                let e = &mut extra[self.b as usize..];
                f(&mut e[0]);
                f(&mut e[1]);
            }
        }
    }
}

#[test]
fn there_and_back() {
    for &o in Op::ALL {
        assert_eq!(OpByte::of(o).get(), o);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use derust_lower::ir::Op as Other;

    #[test]
    fn core_lower_has_the_same_kinds() {
        let ours: Vec<_> = Op::ALL
            .iter()
            .map(|op| (format!("{op:?}"), format!("{:?}", op.row().does)))
            .collect();
        let theirs: Vec<_> = Other::ALL
            .iter()
            .zip(Other::DOES)
            .map(|(op, does)| (format!("{op:?}"), does.to_string()))
            .collect();
        assert_eq!(ours, theirs);
    }
}
