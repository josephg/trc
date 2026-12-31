//! What the pass asks of the compiler. All of it is cold: `Rows` keeps the answers.

use crate::ir::{Body, Op, Ty};
use crate::rows::{Row, Variant};
use crate::soft::Soft;
use derust_body::code::{ClosureId, Code};
use derust_body::items::{ConstId, FnId};
use derust_body::token::Symbol;
use derust_body::types::Ty as Term;
use derust_traits::items::{CoroutineKind, ParamKind};

/// Why a body gets no instructions here. Each kind has a name, so that the list can only get shorter. It says no more,
/// as every step gives one of these or what it made, and that has to fit into two registers.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Refused {
    // Not built yet.
    /// A field of a constant that is an enum: of which variant is not said, and it may be one that is not there.
    FieldOfConstantEnum,
    /// To `dyn`, or to a struct that ends in something without a size.
    Unsize,
    /// A call by the table of an object.
    Object,
    /// A cast that is none between numbers, thin pointers and arrays.
    Cast,
    /// A parameter or local whose type has no size.
    Unsized,
    /// An intrinsic for which core has no body.
    Intrinsic,
    /// A type that the compiler can't name yet.
    Type,
    /// A loop with two ways in.
    Loop,
    FormatName,
    ConstantParameter,
    /// A constant that lies neither in an object nor in a register.
    ConstantElsewhere,
    /// A panic has to drop something at an address that is worked out on some ways only.
    DropAtOpenAddress,
    /// A `transmute` between types that differ in size, or may do so: an error, which today's reader words.
    DifferentSizes,
    // The code says what cannot be: a fault of the reader or of this pass.
    NoEnd,
    NoSuchKind,
    NoSuchPart,
    NoSuchValue,
    NoSuchCapture,
    NotAType,
    NotAScalar,
    NotInMemory,
    NotCallable,
    DoesNotFit,
    VariantAsValue,
    CallWithoutArguments,
    FlagBehindReference,
    ComputedConstant,
    Literal,
}

pub type Asked<T> = Result<T, Refused>;
#[cold]
pub(crate) fn no<T>(why: Refused) -> Asked<T> {
    Err(why)
}

/// Types that instructions name by themselves.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    pub unit: Ty,
    pub never: Ty,
    pub bool_: Ty,
    pub usize_: Ty,
    pub isize_: Ty,
    pub floats: [Ty; 2],
    /// Of 1 to 8 bytes, without a sign and with one.
    pub ints: [Ty; 8],
    /// Fns that stand for something: a call of a value, of a fn pointer, a copy or `Clone`.
    pub call_value: u32,
    /// The same with what comes with a pointer to it.
    pub call_unsized: u32,
    pub call_pointer: u32,
    pub clone: u32,
    /// What the body has for a constant parameter; and for the low and the high word of a wide one.
    pub const_param: u32,
    pub const_param_words: [u32; 2],
    /// A type of 16 bytes for the arguments of routines.
    pub wide: Ty,
    pub signed_wide: Ty,
    /// `(usize, usize)`
    pub two_words: Ty,
    /// By `Routine`.
    pub routines: [u32; Routine::COUNT],
    /// What a `SIZEOF` asks to know whether an instance has checks for overflow.
    pub asks_overflow: u32,
    /// The same for the size of a type.
    pub asks_size: u32,
    /// And for its alignment.
    pub asks_align: u32,
    /// Of a tuple of two objects: how far into the table of the first the address of that of the second stands, or 0 if
    /// it is the same.
    pub asks_step: u32,
    /// Of a tuple of two types, the second the first without its size: the length of the array that is a slice there,
    /// or
    /// -1 if it is an object.
    pub asks_length: u32,
    /// An unsigned number as large as an address, and how many bits that has.
    pub word: Ty,
    pub pointer_bits: u32,
    /// WebAssembly: a number on its stack has a type, which one that is written out does not tell; nothing swaps
    /// bytes; what a C fn takes behind its parameters lies in memory, and its address is the last argument.
    pub is_wasm: bool,
    /// Fns that measure or drop a value without a size, by what comes with a pointer to it.
    pub size_of_tail: u32,
    pub align_of_tail: u32,
    pub drop_with_tail: u32,
    /// What a `SIZEOF` asks for the length of a type's name.
    pub asks_name: u32,
    /// By `CallBy`: what stands for it among type arguments.
    pub call_by: [Ty; 3],
}

impl Known {
    /// The bytes of an address or length.
    pub fn word_size(&self) -> u32 {
        self.pointer_bits / 8
    }
}

/// What the runtime does with integers of 128 bits and floats.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Routine {
    FloatRemainder,
    /// These six panic if the result does not fit or the divisor is 0.
    Multiply,
    MultiplySigned,
    Divide,
    DivideSigned,
    Remainder,
    RemainderSigned,
    ShiftLeft,
    ShiftRight,
    ShiftRightSigned,
    ToDouble,
    SignedToDouble,
    ToSingle,
    SignedToSingle,
    DoubleTo,
    DoubleToSigned,
    // Of an `f64`, on processors that have no instruction for it.
    Floor,
    Ceil,
    Trunc,
    RoundTiesEven,
    Round,
}
impl Routine {
    pub const COUNT: usize = Routine::Round as usize + 1;
}

/// Does an operator panic if its result does not fit?
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Overflow {
    Checked,
    Wraps,
    /// Whoever makes the code of an instance says it.
    ByInstance,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CallBy {
    Once,
    Mut,
    Shared,
}

/// A fn as calls name it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Callee {
    pub number: u32,
    /// It has parameters, so calls name it with its arguments.
    pub generic: bool,
    /// `Clone::clone`: copies where that is all it does.
    pub is_clone: bool,
    /// A panic in it tells the place of the call: surely, or if the fn that is found for a trait says so.
    pub told: Option<u32>,
    /// It may be written in place of a call.
    pub intrinsic: Option<Intrinsic>,
    /// There is something to call.
    pub has_body: bool,
    /// The type of its result comes before its type arguments.
    pub takes_result: bool,
    /// It is a C fn.
    pub foreign: Option<ForeignAbi>,
    /// The processor may have an instruction for it: see `Target::as_instruction`.
    pub is_instruction: bool,
}
/// What a call has to know of a C fn or a pointer to one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ForeignAbi {
    /// It takes any number of arguments behind so many parameters.
    pub fixed: Option<u32>,
    /// Where its arguments and its result go hangs on more than on their places in the list.
    pub by_signature: bool,
    /// Of a trait, with a `self`.
    pub is_method: bool,
}
/// What is known of a type without a size.
pub struct Unsized {
    pub ends: Ends,
    /// The alignment, as far as it is known.
    pub align: u32,
    /// Does anything in it need a drop, as far as that is known?
    pub drops: bool,
    /// The number of its own `drop`, and its type arguments.
    pub own: Option<(u32, Vec<Ty>)>,
    /// The fields that need a drop, but for the last one, with their offsets.
    pub parts: Vec<(u32, Ty)>,
}
pub enum Ends {
    /// It is one: a table comes with it. `drop`: the type of the fn there that drops it.
    Object { drop: Ty },
    /// In a slice or text, whose length comes with it: so many bytes for each element, and `before` in front of them.
    /// `of`: what the elements are, if it is a slice itself.
    Elements { each: i64, before: i64, of: Option<Ty> },
    /// It is a struct, whose last field has to be asked.
    Field(LastField),
}
pub struct LastField {
    pub offset: u32,
    pub ty: Ty,
    pub drops: bool,
    /// Fields of the struct are aligned to no more than this.
    pub packed: Option<u32>,
}
/// How the arguments behind the parameters of a variadic C fn are found.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rest {
    /// There are none.
    No,
    /// All of them lie one behind the other, and a `VaList` is their address.
    OneByOne,
    /// Of the C convention of x86-64: some are in registers, which the prologue writes to memory.
    InRegisters,
}
/// Who calls a fn, and how.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Convention {
    Rust,
    C,
    /// Like that of C, but what has no size takes the place of a parameter.
    Windows,
}
/// What a fn of core does, if it is a few instructions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Intrinsic {
    /// What a `SIZEOF` with this number says of the type argument.
    Asks(u32),
    /// What one says of the program.
    AsksProgram(u32),
    /// Are there checks of this kind?
    HasChecks(Check),
    Transmute,
    /// Of the enum behind a reference.
    Discriminant,
    /// The same as a number of 64 bits, whatever the enum has.
    Number,
    /// The value behind a pointer.
    Read,
    /// A pointer so many elements further. `stays`: it may not leave what it leads into.
    Offset { stays: bool },
    /// Arithmetic that is never checked.
    Wraps(Op),
    /// The same, and whether the result is wrong.
    Overflowing(Sum),
    /// By a `u32`, of which the low bits count.
    Rotates {
        left: bool,
    },
    Unary(Unary),
    /// Rounds a float by a routine.
    Rounds(Routine),
    /// Drops what is behind a pointer.
    Drops,
    /// The size or the alignment of what is behind a pointer.
    SizeOfValue,
    AlignOfValue,
    TypeName,
    /// `Location::caller`.
    Caller,
    /// What `asm!` stands for: values in, values out.
    Assembly,
    /// Whatever is behind the pointer may be read or changed here.
    Hides,
    /// `forget`
    Forgets,
    AtomicLoad,
    AtomicStore,
    /// Changes a number in memory by this and gives what was there.
    Exchanges(Op),
    /// Gives what was there, and whether it was what was expected.
    ComparesAndSwaps,
    /// `only_compiler`: no instruction comes of it.
    Fence {
        only_compiler: bool,
    },
    /// Ends the program without a word.
    Stop,
    /// Nobody gets there.
    Nowhere,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Check {
    Overflow,
    /// `ub_checks`: whether what may not happen does not happen.
    Undefined,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sum {
    Add,
    Sub,
    Mul,
}
/// What a `UN` does, by its number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unary {
    CountOnes,
    LeadingZeros,
    TrailingZeros,
    SwapBytes,
    ReverseBits,
    Sqrt,
    Abs,
    Floor,
    Ceil,
    Trunc,
    RoundTiesEven,
    Round,
}
impl Unary {
    pub const ALL: [Unary; 12] = {
        use Unary::*;
        [
            CountOnes,
            LeadingZeros,
            TrailingZeros,
            SwapBytes,
            ReverseBits,
            Sqrt,
            Abs,
            Floor,
            Ceil,
            Trunc,
            RoundTiesEven,
            Round,
        ]
    };
}
/// What the program's flags say of something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setting {
    Is(bool),
    /// Whoever makes the code of an instance says it: what a `SIZEOF` asks.
    ByInstance(u32),
}
/// What is known of an `asm!` once its operands have types.
pub struct Assembly {
    /// The memory through which the values go in and out.
    pub block: Ty,
    pub inputs: Vec<Input>,
    /// Where each result lies in the block.
    pub outputs: Vec<u32>,
    /// The object with the code.
    pub code: u32,
    /// It is a jump into this fn, whose address is its only operand.
    pub jumps_to: Option<Ty>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input {
    Unused,
    /// It goes into a register from here in the block.
    At(u32),
    /// A constant or an address for the text: which.
    Late(usize),
}
/// How an atomic access goes with others. What is not known here is `SeqCst`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ordering {
    Relaxed,
    Release,
    Acquire,
    AcqRel,
    SeqCst,
}

pub struct Field {
    pub ty: Ty,
    /// As `FIELD` names it.
    pub number: u32,
    /// If the layout is known.
    pub offset: u32,
}

/// The numbers that say of which variant an enum is.
#[derive(Clone, Debug)]
pub enum Tags {
    /// Any will do, or it can't be told.
    Any,
    /// The enum has no value.
    None,
    /// From the first to the last of each run, in the integer of `1 << kind` bytes at `at`.
    Runs { at: u32, kind: u8, runs: Vec<(u64, u64)> },
}
/// What a constant is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Constants {
    Number(i64),
    /// Of 128 bits.
    Wide(u128),
    /// Its value lies there.
    Object(u32, u32),
    /// It is known only in an instance: which, and for which arguments.
    Late(u32, u32),
    /// A static: its address.
    Static(u32),
    /// Each thread has its own.
    OfThread(u32),
    /// A static of another program: its address lies there.
    Slot(u32),
}

/// One word pair that `fmt::Arguments` gets: which argument, and the fn that shows it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FormatArg {
    Show {
        arg: u32,
        by: Ty,
    },
    /// It is a width or a precision: made by this fn.
    Count {
        arg: u32,
        by: u32,
    },
}

pub trait Target {
    fn known(&self) -> Known;
    /// The compiler's type for a term within an item with these parameters. A lifetime has a row, too.
    fn ty(&mut self, term: Term, params: &[ParamKind]) -> Asked<Ty>;
    /// What there is to know of a type.
    fn row(&mut self, ty: Ty) -> Asked<Row>;
    /// What a pointer, box, array or slice leads to.
    fn inner(&mut self, ty: Ty) -> Asked<Ty>;
    /// The fields of a struct, tuple or closure, or of that variant.
    fn fields(&mut self, ty: Ty, variant: u32, out: &mut Vec<Field>) -> Asked<()>;
    /// The number of a variant of an enum, of which nothing else is asked: another variant may be told by it.
    fn discriminant(&mut self, ty: Ty, variant: u32) -> Asked<u128>;
    fn variants(&mut self, ty: Ty) -> Asked<Vec<Variant>>;
    fn callee(&mut self, id: FnId) -> Asked<Callee>;
    /// What the operators of the body, or of this closure in it, do. Once `closures` has been asked.
    fn overflow(&mut self, of: ClosureId) -> Overflow;
    /// The `asm!` that a type argument stands for, with the types of its values. `is_symbol`: which are addresses of
    /// fns and statics.
    fn assembly(&mut self, number: Ty, inputs: &[Ty], is_symbol: &[bool], outputs: &[Ty]) -> Asked<Assembly>;
    /// What the first word in `Body::extra` says of a call that may become an instruction: also which features of the
    /// processor the fn around it may use, so it is another one in each body.
    fn as_instruction(&mut self) -> u32;
    /// The fn that is called for one, and what `as_instruction` says of it.
    fn runs_assembly(&mut self) -> Asked<(u32, u32)>;
    fn has_checks(&mut self, which: Check) -> Setting;
    /// Which ordering a type argument stands for. `None`: it is none, or not known yet.
    fn ordering(&mut self, ty: Ty) -> Option<Ordering>;
    /// Does it take an instruction of its own that others see no access before or after this one?
    fn needs_fence(&mut self, how: Ordering) -> bool;
    fn needs_atomic_load(&mut self, how: Ordering) -> bool;
    fn needs_atomic_store(&mut self, how: Ordering) -> bool;
    /// The object that a `&Location` to this token leads to. `None`: only the fn's caller can tell, at run time. That
    /// does not go for a closure in it.
    fn location(&mut self, token: u32, in_closure: bool) -> Option<u32>;
    /// Which `Fn` trait this method is of.
    fn call_by(&mut self, method: FnId) -> CallBy;
    /// Whether it is one of the `AsyncFn` traits.
    fn is_async_call(&mut self, method: FnId) -> bool;
    fn is_mut(&mut self, pointer: Ty) -> bool;
    /// `*const T` or `*mut T`.
    fn is_raw(&mut self, ty: Ty) -> bool;
    /// Where two types that are the same struct, but for what it ends in, differ: the ends themselves. Of others,
    /// these.
    fn ends(&mut self, sized: Ty, unsized_: Ty) -> (Ty, Ty);
    fn is_enum(&mut self, ty: Ty) -> bool;
    /// May something in it change while it is lent? Also if that is not known, as for a parameter.
    fn has_cell(&mut self, ty: Ty) -> bool;
    /// `dyn Trait` itself, not what ends in it.
    fn is_object(&mut self, ty: Ty) -> bool;
    /// The fn whose name has this type, and its arguments.
    fn fn_named(&mut self, ty: Ty) -> Asked<(Callee, Vec<Ty>)>;
    /// Is a fn pointer one to a C fn?
    fn foreign_pointer(&mut self, ty: Ty) -> Option<ForeignAbi>;
    fn constant(&mut self, id: ConstId, args: &[Ty], ty: Ty, in_closure: bool) -> Asked<Constants>;
    /// A constant of this type whose value is what these instructions leave in their first local, and the arguments
    /// that it has here. It is evaluated once the whole body has been written.
    fn evaluate(&mut self, ty: Ty, body: &mut Body) -> Asked<(u32, u32)>;
    /// The bits of a float of this type.
    fn float(&mut self, text: Symbol, ty: Ty) -> Asked<u128>;
    /// The number of the fn that does this.
    fn soft(&mut self, what: Soft) -> Asked<u32>;
    /// The number of the fn that says that a coroutine is called although it has ended, or a panic went through it.
    fn resumed(&mut self, kind: CoroutineKind, has_panicked: bool) -> Asked<u32>;
    /// An object with the bytes of this literal, and how many. `None`: a reference to an array, which says its length
    /// itself.
    fn text(&mut self, text: Symbol) -> Asked<(u32, Option<u32>)>;
    /// An object of this type with these bytes, and the objects whose addresses stand in it.
    fn object(&mut self, ty: Ty, bytes: Vec<u8>, addresses: Vec<(u32, u32)>) -> u32;
    /// Size of a type whose layout is known.
    fn size(&mut self, ty: Ty) -> u32;
    fn align(&mut self, ty: Ty) -> u32;
    /// Is it a closure, or an object of one of the `Fn` traits, that an instruction calls? Others are called by an
    /// impl, or it isn't known yet.
    fn has_own_call(&mut self, ty: Ty) -> bool;
    /// Refuses `DifferentSizes` unless both types have one size, whatever their parameters are.
    fn may_transmute(&mut self, from: Ty, to: Ty) -> Asked<()>;
    /// What says of which variant an enum is that a `transmute` makes of a value of type `from`.
    fn valid_tags(&mut self, from: Ty, to: Ty) -> Tags;
    /// A type with a pointer to a value of this one, which has no size, that drops this value when it is dropped.
    fn held(&mut self, ty: Ty) -> Ty;
    fn without_size(&mut self, ty: Ty) -> Asked<Unsized>;
    fn array(&mut self, of: Ty, count: u32) -> Ty;
    fn tuple(&mut self, of: &[Ty]) -> Ty;
    /// What `fmt::Arguments` consists of for this text: an object, and the arguments; without any, the object is the
    /// text itself, of so many bytes.
    fn format(&mut self, text: Symbol, args: &[Ty]) -> Asked<(u32, Result<Vec<FormatArg>, u32>)>;
    /// An array of so many `fmt::Argument`.
    fn format_args(&mut self, count: u32) -> Ty;
    /// Before anything is written: gives each closure its type, and learns what the body has told.
    fn begin(&mut self, code: &Code, params: &[ParamKind]) -> Asked<()>;
    fn closure(&mut self, id: ClosureId) -> Ty;
}
