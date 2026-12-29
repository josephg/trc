//! Why a body gives no code: it is wrong, or it has something in it that the reader does not know yet.

/// What the reader does not know yet, a variant for each construct. There is none for "other": who meets something new
/// gives it a name. None of these is an error of the program.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Missing {
    /// A constant that a type needs, as a length or an argument, and that must be worked out.
    ConstantOfType,
    /// A call of a pointer to a C function that takes any number of arguments.
    VariadicPointer,
    /// A call of a fn that wants features of the processor, where they may be lacking.
    FeaturesOfFn,
    /// `[x; _]` of what has to be dropped, when it shows later that there is none.
    RepeatedNone,
    /// A macro other than `format_args!`, which must be expanded.
    Macro,
    /// `const { .. }`
    ConstBlock,
    /// `async { .. }`, `async || ..`
    AsyncBlock,
    /// The use of an `async fn`.
    AsyncCall,
    /// `.await`
    Await,
    /// `try { .. }`
    TryBlock,
    /// `const || ..`
    ConstClosure,
    /// `static || ..`
    StaticClosure,
    /// `yield x`
    Yield,
    /// `become f(x)`
    Become,
    /// `c".."`
    CStringLiteral,
    /// `for<'a> |x| ..`
    ClosureBinder,
    /// `use || ..`
    UseClosure,
    /// `gen { .. }`
    GenBlock,
    /// `for await x in y`
    ForAwait,
    /// `x.match { .. }`
    PostfixMatch,
    /// `move(x)`, within a closure.
    MoveExpression,
    /// `do yeet x`
    Yeet,
    /// `reuse a::b;`
    Delegation,
    /// `&pin mut x`
    Pinned,
    /// `!` as a pattern.
    NeverPattern,
    /// `mut ref x`
    MutRefPattern,
    /// `(a if b)` as a pattern.
    GuardPattern,
    /// `dyn` as a name, in edition 2015.
    DynAsName,
    /// `let a: S<T>= b`, where `>=` or `>>=` ends a type.
    EqBehindAngle,
    /// `let x: impl T`
    ImplInBody,
    /// `unsafe<'a> T`
    UnsafeBinder,
    /// `super let`
    SuperLet,
    /// An attribute on a statement or an expression.
    AttributeInBody,
    /// A closure that the door has no number for.
    ClosureOutOfTable,
    /// `let f = ..; { fn f() {} f() }`: an item in a block hides the variable around it.
    ItemHidesVariable,
    /// A type that has itself in it, or larger and larger ones: an error of its declaration (E0072).
    TypeWithinItself,
    /// An arm with a guard whose pattern has more than a thousand choices that do not exclude each other.
    TooManyAlternatives,
    /// A `break` or the like that drops more than 65,535 values.
    TooManyDrops,
    /// `&C`, where only the value of `C` tells whether it lives for ever: of its type, some values change behind a `&`
    /// or are dropped.
    ConstantByValue,
    /// `&(&1 as *const i32)`, a constant that has an address in it which was made a raw pointer, or a cast of one.
    PointerInConstant,
    /// `&U { a: 1 }` of a union, a constant.
    UnionInConstant,
    /// `& &C[N]` and `&(2 * C[N])`, constants only if there is such an element.
    ElementOfConstant,
    /// `&(1 / C)`, a constant only if `C` is not 0.
    DivisorByName,
    /// `E::A as _`, a number whose type only what follows tells.
    CastOfEnumToldLate,
    /// `if let` and `&& let` in the guard of an arm.
    LetInGuard,
    /// `A..=B` in a pattern, where an end is a constant with a name.
    NameInRange,
    /// `match x { C => .., .. }`, where only the parts of the constant's value could tell whether all is covered.
    ConstantInMatch,
    /// `f(a, 4)` for `f::<4>(a)`, as some fns for vectors allow.
    ConstantAsArgument,
    /// `-1.0`, `1.0..=2.0` in a pattern.
    FloatInRange,
    /// `ref`, `mut` or `&` in a pattern below a reference that was not written, before edition 2024.
    BindingModeUnderReference,
}

macro_rules! wrongs {
    ($($(#[$doc:meta])* $name:ident $code:literal,)*) => {
        /// What is wrong with a body.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum Wrong {
            /// The text is no Rust. rustc has no code for it.
            Syntax,
            /// `ref`, `mut` or `&` in a pattern below a reference that was not written. rustc has no code for it.
            BindingMode,
            $($(#[$doc])* $name,)*
        }
        impl Wrong {
            /// rustc's number for it.
            pub fn code(self) -> Option<u16> {
                match self {
                    Wrong::Syntax | Wrong::BindingMode => None,
                    $(Wrong::$name => Some($code),)*
                }
            }
        }
    };
}

wrongs! {
    /// A `match` that leaves something out.
    NotAllArms 4,
    /// A pattern in `let` that does not always fit.
    CanFail 5,
    PatternCount 23,
    /// Of a `#[non_exhaustive]` type of another crate nobody makes a value or names all fields.
    MayGetMore 639,
    ExplicitDrop 40,
    FieldTwiceInPattern 25,
    NoSuchFieldInPattern 26,
    PatternLeavesOutField 27,
    /// A range in a pattern, of something without an order.
    RangeOfOthers 29,
    /// Several items fit.
    Ambiguous 34,
    NoSuchCastToBool 54,
    ClosureArgCount 57,
    ArgCount 61,
    FieldTwice 62,
    FieldLeftOut 63,
    UnionFieldCount 784,
    AssignOpToNoPlace 67,
    ReturnWithoutValue 69,
    AssignToNoPlace 70,
    GenericArgCount 107,
    FnAsPattern 164,
    NoSuchAssocType 220,
    OutsideLoop 268,
    /// A field in a pattern or value that is not visible here.
    PrivateField 451,
    /// A question about traits that leads to itself.
    Endless 275,
    TraitNotThere 277,
    TypeNotKnown 282,
    ImplNotKnown 283,
    Mismatch 308,
    IfWithoutElse 317,
    NoAssignOp 368,
    NoBinaryOp 369,
    NoSuchTrait 405,
    NotInAllAlternatives 408,
    NameTwiceInPattern 416,
    NoSuchStruct 422,
    NotAValue 423,
    NoSelf 424,
    NoSuchName 425,
    NoSuchLabel 426,
    NoSuchPath 433,
    SliceCount 527,
    SliceTooShort 528,
    SliceOfOthers 529,
    BindsLikeStatic 530,
    NoSuchPattern 531,
    NoPattern 532,
    NoTupleStruct 533,
    NoSuchFieldOfVariant 559,
    NoSuchFieldOfStruct 560,
    /// Only `unsafe` code may do this.
    NeedsUnsafe 133,
    BreakWithValue 571,
    NotAType 573,
    NotAStruct 574,
    NotInTrait 576,
    ClosureParamCount 593,
    NoSuchMember 599,
    NoSuchOperator 600,
    CastToChar 604,
    NoSuchCast 605,
    CastNeedsStep 606,
    NoIndex 608,
    NoFieldOfType 609,
    NoFieldOfNumber 610,
    NoDeref 614,
    MethodAsField 615,
    NotCallable 618,
    ClosureParamTypes 631,
    MethodOfOpenNumber 689,
    ContinueOfBlock 696,
    TupleForNamed 769,
    /// The type behind an `impl Trait` is that itself, or has it in it.
    OpaqueOfItself 720,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Problem {
    Wrong(Wrong),
    Missing(Missing),
}

impl From<Wrong> for Problem {
    fn from(wrong: Wrong) -> Self {
        Problem::Wrong(wrong)
    }
}

impl From<Missing> for Problem {
    fn from(missing: Missing) -> Self {
        Problem::Missing(missing)
    }
}
