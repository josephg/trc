//! Why a body gives no code: it is wrong, or it has something in it that the reader does not know yet.

/// What the reader does not know yet, a variant for each construct. There is none for "other": who meets something new
/// gives it a name. None of these is an error of the program.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Missing {
    /// A constant that a type needs, as a length or an argument, and that must be worked out.
    ConstantOfType,
    /// A macro other than `format_args!`, which must be expanded.
    Macro,
    /// `const { .. }`
    ConstBlock,
    /// `async { .. }`, `async || ..`
    AsyncBlock,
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
    /// `super let`
    SuperLet,
    /// An attribute on a statement or an expression.
    AttributeInBody,
    /// A closure that the door has no number for.
    ClosureOutOfTable,
    /// `unsafe<'a> T`
    UnsafeBinder,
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
            $($(#[$doc])* $name,)*
        }
        impl Wrong {
            /// rustc's number for it.
            pub fn code(self) -> Option<u16> {
                match self {
                    Wrong::Syntax => None,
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
    AssignOpToNoPlace 67,
    ReturnWithoutValue 69,
    AssignToNoPlace 70,
    GenericArgCount 107,
    FnAsPattern 164,
    NoSuchAssocType 220,
    OutsideLoop 268,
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
