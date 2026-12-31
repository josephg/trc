//! Why a body gives no code: it is wrong, or it has something in it that the reader does not know yet.

use crate::door::Defaults;
use crate::token::Symbol;

/// What the reader does not know yet, a variant for each construct. There is none for "other": who meets something new
/// gives it a name. None of these is an error of the program.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Missing {
    /// A constant that a type needs, as a length or an argument, and that must be worked out.
    ConstantOfType,
    /// The same, and that failed, which was told.
    WrongConstant,
    /// `pattern_type!(u32 is 1..)` in a declaration.
    PatternType,
    /// An `impl Trait` where nobody can say what it stands for.
    ImplTrait,
    /// `[x; _]` of what has to be dropped, when it shows later that there is none.
    RepeatedNone,
    /// A macro other than `format_args!`, which must be expanded.
    Macro,
    /// `async || ..`
    AsyncClosure,
    /// `try { .. }`
    TryBlock,
    /// `const || ..`
    ConstClosure,
    /// `static || ..`
    StaticClosure,

    /// `become f(x)`
    Become,
    /// `for<'a> |x| ..`
    ClosureBinder,
    /// `use || ..`
    UseClosure,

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
    /// `let x: impl T`
    ImplInBody,
    /// `unsafe<'a> T`
    UnsafeBinder,
    /// An attribute on a statement or an expression.
    AttributeInBody,
    /// A closure that the door has no number for.
    ClosureOutOfTable,
    /// A type that has itself in it, or larger and larger ones: an error of its declaration (E0072).
    TypeWithinItself,
    /// An arm with a guard whose pattern has more than a thousand choices that do not exclude each other.
    TooManyAlternatives,
    /// A `break` or the like that drops more than 65,535 values, or a value of which more parts are left to drop.
    TooManyDrops,
    /// More than 65,535 arguments of a call or of `format_args!`.
    TooManyArguments,
    /// More than 65,535 lifetimes of one `for<..>`, or `fn` type or signature.
    TooManyLifetimes,
    /// An enum with more than 16 million variants.
    TooManyVariants,
    /// `&b as &_` where only what follows tells that it is a `&T` of a `Box<T>`.
    LateDeref,
    /// `&C`, where only the value of `C` tells whether it lives for ever: of its type, some values change behind a `&`
    /// or are dropped.
    ConstantByValue,
    /// `&U { a: 1 }` of a union, a constant.
    UnionInConstant,
    /// `match x { C => .., .. }`, where only the parts of the constant's value could tell whether all is covered.
    ConstantInMatch,
}

impl Missing {
    /// The feature that a program must have for this, and rustc's error for one that has it not: the code and the words.
    /// Then it is no gap of ours but wrong.
    pub fn needs_feature(self) -> Option<(&'static str, u16, &'static str)> {
        use Missing::*;
        Some(match self {
            Become => ("explicit_tail_calls", 658, "`become` expression is experimental"),
            ClosureBinder => ("closure_lifetime_binder", 658, "`for<...>` binders for closures are experimental"),
            ForAwait => ("async_for_loop", 658, "`for await` loops are experimental"),
            PostfixMatch => ("postfix_match", 658, "postfix match is experimental"),
            MoveExpression => ("move_expr", 658, "`move(expr)` syntax is experimental"),
            Yeet => ("yeet_expr", 658, "`do yeet` expression is experimental"),
            NeverPattern => ("never_patterns", 658, "`!` patterns are experimental"),
            MutRefPattern => ("mut_ref", 658, "mutable by-reference bindings are experimental"),
            GuardPattern => ("guard_patterns", 658, "guard patterns are experimental"),
            UnsafeBinder => ("unsafe_binders", 658, "unsafe binder types are experimental"),
            ConstClosure => ("const_closures", 658, "const closures are experimental"),
            ImplInBody => {
                ("impl_trait_in_bindings", 562, "`impl Trait` is not allowed in the type of variable bindings")
            }
            // One that is no coroutine is wrong with any feature.
            StaticClosure => ("coroutines", 697, "closures cannot be static"),
            _ => return None,
        })
    }
}

macro_rules! wrongs {
    ($($(#[$doc:meta])* $name:ident $code:literal $words:literal,)*) => {
        /// What is wrong with a body.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum Wrong {
            /// The text is no Rust. rustc has no code for it.
            Syntax,
            /// `ref`, `mut` or `&` in a pattern below a reference that was not written. rustc has no code for it.
            BindingMode,
            /// It is about names of lifetimes.
            OfLifetime(OfLifetime),
            $($(#[$doc])* $name,)*
        }
        impl Wrong {
            /// rustc's number for it.
            pub fn code(self) -> Option<u16> {
                match self {
                    Wrong::Syntax | Wrong::BindingMode => None,
                    Wrong::OfLifetime(wrong) => wrong.code(),
                    // 0: rustc has none.
                    $(Wrong::$name => Some($code).filter(|code| *code != 0),)*
                }
            }
            /// In plain words, without the names and types that it is about: a `*` stands for each of `names`.
            pub fn words(self) -> &'static str {
                match self {
                    Wrong::Syntax => "syntax error",
                    Wrong::BindingMode => "`ref`, `mut` or `&` under a default binding mode",
                    Wrong::OfLifetime(wrong) => wrong.words(),
                    $(Wrong::$name => $words,)*
                }
            }
        }
    };
}

wrongs! {
    /// A `match` that leaves something out.
    NotAllArms 4 "non-exhaustive patterns",
    /// A pattern in `let` that does not always fit.
    CanFail 5 "refutable pattern in local binding",
    PatternCount 23 "this pattern has another number of fields than what it takes apart",
    /// Of a `#[non_exhaustive]` type of another crate nobody makes a value or names all fields.
    MayGetMore 639 "a `#[non_exhaustive]` type of another crate cannot be made or named in full here",
    ExplicitDrop 40 "explicit use of destructor method",
    FieldTwiceInPattern 25 "field bound multiple times in the pattern",
    NoSuchFieldInPattern 26 "the type has no such field",
    PatternLeavesOutField 27 "pattern does not mention all fields",
    /// A range in a pattern, of something without an order.
    RangeOfOthers 29 "only `char` and numeric types are allowed in range patterns",
    /// Several items fit.
    Ambiguous 34 "multiple applicable items in scope",
    NoSuchCastToBool 54 "cannot cast to `bool`",
    ClosureArgCount 57 "this function takes another number of arguments",
    ArgCount 61 "this function takes another number of arguments",
    FieldTwice 62 "field specified more than once",
    FieldLeftOut 63 "missing fields in initializer",
    UnionFieldCount 784 "union expressions should have exactly one field",
    AssignOpToNoPlace 67 "invalid left-hand side of assignment",
    /// In a constant.
    ReturnOutsideFn 572 "return statement outside of function body",
    ReturnWithoutValue 69 "`return;` in a function whose return type is not `()`",
    AssignToNoPlace 70 "invalid left-hand side of assignment",
    AmbiguousPlus 0 "ambiguous `+` in a type",
    PlusBehindType 178 "expected a path on the left-hand side of `+`",
    AssocTwice 719 "the value of an associated type is already specified",
    RelaxedTwice 203 "duplicate relaxed `Sized` bounds",
    UnsizedSelf 161 "cannot move a value whose size is not known",
    VariantWithBase 436 "functional record update syntax requires a struct",
    ConstParamAsPattern 158 "constant parameters cannot be referenced in patterns",
    GenericPattern 158 "constant pattern cannot depend on generic parameters",
    DefaultNamesSelf 393 "a type parameter whose default is `Self` must be explicitly specified",
    AssocOfSeveral 221 "ambiguous associated type in bounds",
    SelfInConst 0 "generic `Self` types are currently not permitted in anonymous constants",
    ArgsNotAllowed 109 "generic arguments are not allowed here",
    ConstraintNotAllowed 229 "associated item constraints are not allowed here",
    SeveralTraitsInObject 225 "only auto traits can be used as additional traits in a trait object",
    NoTraitInObject 224 "at least one trait is required for an object type",
    GenericArgCount 107 "wrong number of generic arguments",
    LifetimeArgCount 107 "wrong number of lifetime arguments",
    FnAsPattern 164 "expected tuple struct or tuple variant, found another item",
    NoSuchAssocType 220 "associated type not found",
    BreakInClosure 267 "`break` or `continue` inside of a closure",
    OutsideLoop 268 "`break` or `continue` outside of a loop",
    /// A field in a pattern or value that is not visible here.
    PrivateField 451 "field is private",
    /// A question about traits that leads to itself.
    Endless 275 "overflow evaluating a requirement",
    /// It was told when the constant was worked out.
    InConstant 0 "a constant in this body is wrong",
    UntoldInObject 191 "the value of an associated type of this trait must be specified",
    NotDynCompatible 38 "the trait is not dyn compatible",
    ConstantOfOtherType 0 "the constant is not of the type of its parameter",
    FutureNotSent 0 "future cannot be sent between threads safely",
    FutureNotShared 0 "future cannot be shared between threads safely",
    CoroutineNotSent 0 "coroutine cannot be sent between threads safely",
    CoroutineNotShared 0 "coroutine cannot be shared between threads safely",
    /// It is an `Fn` or `FnMut` that is asked for, and the closure is less.
    ClosureKind 525 "expected a closure that implements another `Fn` trait",
    TraitNotThere 277 "a trait bound is not satisfied",
    TypeNotKnown 282 "type annotations needed",
    ImplNotKnown 283 "type annotations needed",
    AssocNotKnown 284 "type annotations needed",
    /// An associated type is another one than a bound says.
    AssocMismatch 271 "type mismatch resolving an associated type",
    Mismatch 308 "mismatched types",
    IfWithoutElse 317 "`if` may be missing an `else` clause",
    NoAssignOp 368 "binary assignment operation cannot be applied to this type",
    NoBinaryOp 369 "binary operation cannot be applied to this type",
    NoSuchTrait 405 "cannot find this trait in this scope",
    BoundInAnotherWay 409 "variable is bound inconsistently across alternatives separated by `|`",
    NotInAllAlternatives 408 "variable is not bound in all patterns",
    NameTwiceInPattern 416 "identifier is bound more than once in the same pattern",
    NoSuchStruct 422 "cannot find this struct, variant or union type in this scope",
    NotAValue 423 "expected value, found another item",
    /// There is only a type of that name.
    OnlyType 423 "cannot find this value in this scope",
    NoSelf 424 "`self` is not a value here",
    NoSuchName 425 "cannot find this name in this scope",
    NoSuchLabel 426 "use of undeclared label",
    NoSuchPath 433 "failed to resolve this path",
    SliceCount 527 "pattern requires another number of elements than the array has",
    SliceOfUnknownLen 730 "cannot pattern-match on an array without a fixed length",
    SliceTooShort 528 "pattern requires more elements than the array has",
    SliceOfOthers 529 "expected an array or slice",
    BindsLikeStatic 530 "bindings cannot shadow this item",
    NoSuchPattern 531 "cannot find this unit struct, variant or constant in this scope",
    NoPattern 532 "expected a pattern, found another item",
    NoTupleStruct 533 "expected tuple struct or tuple variant, found another item",
    NoSuchFieldOfVariant 559 "variant has no such field",
    NoSuchFieldOfStruct 560 "struct has no such field",
    /// Only `unsafe` code may do this.
    NeedsUnsafe 133 "this is unsafe and requires an unsafe function or block",
    BreakWithValue 571 "`break` with value from a loop that has none",
    NotAType 573 "expected type, found another item",
    /// There is only a value of that name.
    OnlyValue 573 "cannot find this type in this scope",
    NotAStruct 574 "expected struct, variant or union type, found another type",
    NotInTrait 576 "cannot find this associated item in the trait",
    ClosureParamCount 593 "closure is expected to take another number of arguments",
    NoSuchMember 599 "no such method or associated item for this type in the current scope",
    NoSuchOperator 600 "cannot apply this unary operator to this type",
    CastToChar 604 "only `u8` can be cast as `char`",
    NoSuchCast 605 "non-primitive cast",
    CastOfDropped 0 "cannot cast enum into integer because it implements `Drop`",
    CastNeedsStep 606 "this cast is invalid",
    ThinToWide 607 "cannot cast thin pointer to wide pointer",
    NoIndex 608 "cannot index into a value of this type",
    NoFieldOfType 609 "no such field on this type",
    NoFieldOfNumber 610 "this is a primitive type and therefore does not have fields",
    NoDeref 614 "this type cannot be dereferenced",
    MethodAsField 615 "attempted to take value of a method",
    /// An argument of a type that C functions with `...` do not take.
    VariadicNeedsCast 617 "cannot pass this type to a variadic function",
    NotCallable 618 "expected function, found a value of another type",
    ClosureParamTypes 631 "type mismatch in closure arguments",
    MethodOfOpenNumber 689 "cannot call a method on an ambiguous numeric type",
    /// A constant names a variable of the body around it.
    VariableInConstant 435 "attempt to use a non-constant value in a constant",
    OrInChain 0 "`||` operators are not supported in let chain conditions",
    ChainBefore2024 0 "let chains are only allowed in Rust 2024 or later",
    /// A constant without a name computes with a parameter of the item around it.
    GenericInConst 0 "generic parameters may not be used in const operations",
    /// It lends a static that may change.
    ChangeableInPattern 0 "constant cannot be used as pattern",
    PatternTooComplex 0 "reached pattern complexity limit",
    ConstantForType 747 "constant provided when a type was expected",
    ImplNotAllowed 562 "`impl Trait` is not allowed outside of function and inherent method argument and return types",
    SelfInConstParam 0 "cannot use `Self` in const parameter type",
    PlaceholderInItem 121 "the placeholder `_` is not allowed within types on item signatures",
    /// Several globs give it.
    AmbiguousName 659 "this name is ambiguous",
    PrivateItem 603 "this item is private",
    OuterGeneric 401 "can't use generic parameters from outer item",
    VariableInItem 434 "can't capture dynamic environment in a fn item",
    TraitAsType 782 "expected a type, found a trait",
    NotATrait 404 "expected trait, found another item",
    /// There is only a value of that name.
    NoTraitButValue 404 "cannot find this trait in this scope",
    PrivateMember 624 "this method or associated item is private",
    PrivateFieldRead 616 "this field is private",
    AmbiguousAssocType 223 "ambiguous associated type",
    NoSuchVariant 599 "no variant or associated item of this name",
    /// `S<if a {}>` or `S<|| ()>`.
    NoConstArgument 0 "invalid const generic expression",
    ConstArgumentWithoutBraces 0 "expressions must be enclosed in braces to be used as const generic arguments",
    NotStructural 0 "constant of non-structural type in a pattern",
    PointerInPattern 0 "function pointers and raw pointers not derived from integers in patterns behave unpredictably and should not be relied upon",
    RestOfUnion 0 "`..` cannot be used in union patterns",
    NegativeBound 0 "negative bounds are not supported",
    ArgsBehindConstraint 0 "generic arguments must come before the first constraint",
    CapturesTwice 0 "duplicate `use<...>` precise capturing syntax",
    CapturesInParentheses 0 "precise capturing lists may not be parenthesized",
    CapturesInArgument 0 "`use<...>` precise capturing syntax not allowed in argument-position `impl Trait`",
    CapturesLeaveOut 0 "`impl Trait` must mention all type parameters in scope in `use<...>`",
    NoSuchCaptured 800 "cannot find type or const parameter in this scope",
    CapturedNameTwice 0 "cannot capture parameter twice",
    BreakInCondition 590 "`break` or `continue` with no label in the condition of a `while` loop",
    TemporaryRaw 745 "cannot take address of a temporary",
    RangeWithoutEnd 30 "lower bound for range pattern must be less than or equal to upper bound",
    EmptyRange 579 "lower bound for range pattern must be less than upper bound",
    UnlabeledInBlock 695 "unlabeled `break` or `continue` inside of a labeled block",
    ContinueOfBlock 696 "`continue` pointing to a labeled block",
    TupleForNamed 769 "a tuple variant or struct is written as one with names, or the other way round",
    CoroutineParams 628 "too many parameters for a coroutine (expected 0 or 1 parameters)",
    YieldOutside 627 "`yield` can only be used in `#[coroutine]` closures and `gen` blocks",
    AwaitOutsideAsync 728 "`await` is only allowed inside `async` functions and blocks",
    /// The type behind an `impl Trait` is that itself, or has it in it.
    OpaqueOfItself 720 "cannot resolve opaque type",
}

/// What is wrong with a lifetime, or with one that is left out.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum OfLifetime {
    NotDeclared(Symbol),
    /// Nothing says what one that is left out is; or several of them, in a result.
    LeftOut,
    SeveralLeftOut,
    /// A path has some, and does not show it, where it has to.
    Hidden,
    /// `'_` or `&` where each has to have a name.
    Placeholder,
    LeftOutOfRef,
    /// `fn f(_: impl Iterator<Item = &u8>)`
    InArgument,
    /// `'static` or `'_` as the name of a parameter.
    NoName(Symbol),
    Shadows(Symbol),
    /// `for<'a> fn() -> &'a u8`
    OnlyInResult(Symbol),
    /// `for<'a> Iterator<Item = &'a u8>`: the item, and the lifetime.
    OnlyInItem(Symbol, Symbol),
    /// `for<'a> T: for<'b> A<'a, 'b>`
    ForInFor,
    SeveralOfObject,
    /// Several bounds say how long an object lives.
    ObjectUnclear,
    /// `dyn Fn(&u8) -> impl A`; `impl for<'a> A<'a, B = impl C + 'a>`
    CapturedFromObject,
    CapturedFromImpl,
    /// `use<'static>`
    CapturesStatic,
    /// `&'a self::S: &S`
    InPattern(Symbol),
    /// Of an item that takes so many, another number is given.
    Count { of: Defaults, takes: u32, given: u32 },
}
impl OfLifetime {
    fn code(self) -> Option<u16> {
        use OfLifetime::*;
        Some(match self {
            NotDeclared(_) => 261,
            LeftOut | SeveralLeftOut => 106,
            Hidden => 726,
            Placeholder | LeftOutOfRef => 637,
            InArgument => 658,
            NoName(_) => 262,
            Shadows(_) => 496,
            OnlyInResult(_) => 581,
            OnlyInItem(..) => 582,
            ForInFor => 316,
            SeveralOfObject => 226,
            ObjectUnclear => 228,
            CapturedFromObject | CapturedFromImpl => 657,
            Count { .. } => 107,
            CapturesStatic | InPattern(_) => return None,
        })
    }
    fn words(self) -> &'static str {
        use OfLifetime::*;
        match self {
            NotDeclared(_) => "use of undeclared lifetime name `'*`",
            LeftOut => "missing lifetime specifier",
            SeveralLeftOut => "missing lifetime specifiers",
            Hidden => "implicit elided lifetime not allowed here",
            Placeholder => "`'_` cannot be used here",
            LeftOutOfRef => "`&` without an explicit lifetime name cannot be used here",
            InArgument => "anonymous lifetimes in `impl Trait` are unstable",
            NoName(_) => "invalid lifetime parameter name: `'*`",
            Shadows(_) => "lifetime name `'*` shadows a lifetime name that is already in scope",
            OnlyInResult(_) => {
                "return type references lifetime `'*`, which is not constrained by the fn input types"
            }
            OnlyInItem(..) => {
                "binding for associated type `*` references lifetime `'*`, which does not appear in the trait input types"
            }
            ForInFor => "nested quantification of lifetimes",
            SeveralOfObject => "only a single explicit lifetime bound is permitted",
            ObjectUnclear => "cannot deduce the lifetime bound for this trait object type from context",
            CapturedFromObject => "`impl Trait` cannot capture higher-ranked lifetime from `dyn` type",
            CapturedFromImpl => "`impl Trait` cannot capture higher-ranked lifetime from outer `impl Trait`",
            Count { .. } => "wrong number of lifetime arguments",
            InPattern(_) => "unexpected lifetime `'*` in pattern",
            CapturesStatic => {
                "expected lifetime parameter in `use<...>` precise captures list, found `'static`"
            }
        }
    }
}
impl Wrong {
    /// The names that `words` leaves open.
    pub fn names(self) -> Vec<Symbol> {
        use OfLifetime::*;
        match self {
            Wrong::OfLifetime(NotDeclared(name) | NoName(name) | Shadows(name) | OnlyInResult(name) | InPattern(name)) => vec![name],
            Wrong::OfLifetime(OnlyInItem(item, name)) => vec![item, name],
            _ => vec![],
        }
    }
}
impl From<OfLifetime> for Problem {
    fn from(wrong: OfLifetime) -> Self {
        Problem::Wrong(Wrong::OfLifetime(wrong))
    }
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
