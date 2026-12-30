//! What the compiler knows by number: builtin traits and fns, `#[lang = ".."]`, intrinsics.
use crate::glob::*;
use crate::keys::{Asks, TraitId};

/// What the compiler knows of core by its `#[lang = ".."]`.
macro_rules! langs {
    ($($n:ident $s:literal)*) => {
        pub const LANGS: &[&str] = &[$($s),*]; const _: () = assert!(LANGS.len() < 255);
        #[allow(non_camel_case_types, clippy::upper_case_acronyms, dead_code)] #[derive(Clone, Copy,
            PartialEq)] #[repr(u8)] pub enum La {
            $($n),*
        }
        impl La {
            const ALL: [La; LANGS.len()] = [$(La::$n),*];
            /// The one that `#[lang = ".."]` calls `name`.
            pub fn named(name: &[u8]) -> Option<La> {
                LANGS.iter().position(|x| x.as_bytes() == name).map(|i| La::ALL[i])
            }
        }
    }
}
/// Which of these a trait, a struct or an enum is, if any, in a byte.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
#[repr(transparent)]
pub struct LangBits(u8);
impl LangBits {
    pub const NONE: LangBits = LangBits(0);
    pub fn of(lang: Option<La>) -> LangBits {
        LangBits(lang.map_or(0, |lang| lang as u8 + 1))
    }
    #[inline]
    pub fn get(self) -> Option<La> {
        La::ALL.get((self.0 as usize).wrapping_sub(1)).copied()
    }
    #[inline(always)]
    pub fn is(self, lang: La) -> bool {
        self.0 == lang as u8 + 1
    }
    #[inline(always)]
    pub fn is_some(self) -> bool {
        self.0 != 0
    }
    #[inline(always)]
    pub fn is_none(self) -> bool {
        self.0 == 0
    }
}
crate::zeroed_by! {
    LangBits = LangBits::NONE;
}
langs! { SYNC "sync" MAYBE_UNINIT "maybe_uninit" UNSAFE_CELL "unsafe_cell"
  CO_CELL "covariant_unsafe_cell" NON_NULL "non_null" PATTERN "pattern_type" NON_ZERO "non_zero"
  NANOS "nanoseconds" PHANTOM "phantom_data" ADD "add" SUB "sub" MUL "mul" DIV "div" REM "rem"
  BITAND "bitand" BITOR "bitor" BITXOR "bitxor" SHL "shl" SHR "shr"
ADD_A "add_assign" SUB_A "sub_assign" MUL_A "mul_assign" DIV_A "div_assign" REM_A "rem_assign"
BITAND_A "bitand_assign" BITOR_A "bitor_assign" BITXOR_A "bitxor_assign" SHL_A "shl_assign" SHR_A "shr_assign"
NEG "neg" NOT "not" INDEX "index" INDEX_MUT "index_mut" DEREF "deref" DEREF_MUT "deref_mut"
EQ "partial_eq" PARTIAL_ORD "partial_ord" ITERATOR "iterator" INTO_ITER "into_iterator"
FULL "RangeFull" RANGE "Range" FROM "RangeFrom" TO "RangeTo" INCL "RangeInclusive"
TO_INCL "RangeToInclusive" ORDERING "Ordering" OPTION "Option" RESULT "Result" CFROM "From" TEQ "eq"
ORD "Ord" HASH "Hash" DEFAULT "Default" DEBUG "Debug" MANUALLY "manually_drop"
ASYNC_ONCE "async_fn_once" ASYNC_MUT "async_fn_mut" ASYNC_FN "async_fn" TCOPY "copy" TCLONE "clone" TDROP "drop" TFNONCE
    "fn_once" TFNMUT
    "fn_mut"
TFN "fn" TSIZED "sized" FNPTR "fn_ptr_trait" UNSIZE "unsize" COERCE "coerce_unsized"
DISPATCH "dispatch_from_dyn" LEGACY "legacy_receiver" TRANSMUTE "transmute_trait"
STRUCTEQ "structural_peq" TRIVIAL "trivial_clone" BOX "owned_box" BOXDROP "box_drop" PIN "pin" CSTR "CStr"
POINTEE "pointee_trait" DISCR "discriminant_kind" TUPLE "tuple_trait" DESTRUCT "destruct"
DYNMETA "dyn_metadata" TRY "Try" PSIZED "pointee_sized" MSIZED "meta_sized" TRYDYN "try_as_dyn"
DISPLAY "Display" LOWER_HEX "LowerHex" UPPER_HEX "UpperHex" OCTAL "Octal" BINARY "Binary"
LOWER_EXP "LowerExp" UPPER_EXP "UpperExp" POINTER "Pointer" ARGUMENTS "format_arguments"
ARGUMENT "format_argument" FORMATTER "Formatter" FMT_ERROR "format_error"
UNPIN "unpin" FUTURE "future_trait" INTO_FUTURE "into_future" POLL "Poll" CONTEXT "Context"
UNWSTART "unwind_start" UNWMAIN "unwind_main" UNWPERS "unwind_personality" UNWSAID "unwind_said"
UNWDROP "unwind_drop" GLOBAL "global_alloc_ty" COROUTINE "coroutine" COSTATE "coroutine_state"
FUSED "fused_iterator" AITER "async_iterator" VALIST "va_list" }
/// Traits that the text of core declares and the compiler knows by number, see `collect::adopt`.
pub const ADOPTED: [(La, TraitId); 6] = [
    (La::TCOPY, COPY),
    (La::TCLONE, CLONE),
    (La::TDROP, DROP),
    (La::TFNONCE, FNONCE),
    (La::TFNMUT, FNMUT),
    (La::TFN, FN),
];
/// Derives other than of `Copy` and `Clone`: bits of `Adt::der`.
pub const DERIVES: [(&str, La); 7] = [
    ("PartialEq", La::EQ),
    ("Eq", La::TEQ),
    ("PartialOrd", La::PARTIAL_ORD),
    ("Ord", La::ORD),
    ("Hash", La::HASH),
    ("Default", La::DEFAULT),
    ("Debug", La::DEBUG),
];
/// The place of `Default` in there.
pub const DEFAULT: u32 = 5;
/// Traits known to the compiler, and `Clone::clone`. Whether a type has them follows from its structure.
pub const COPY: TraitId = TraitId::at(0);
pub const CLONE: TraitId = TraitId::at(1);
pub const FCLONE: FnId = FnId::at(0);
pub const HAND: u32 = 2;
/// `FnOnce<Args>`, `FnMut<Args>` and `Fn<Args>`, with `FnOnce::Output`; the number of such traits.
pub const FNONCE: TraitId = TraitId::at(2);
pub const FNMUT: TraitId = TraitId::at(3);
pub const FN: TraitId = TraitId::at(4);
pub const DROP: TraitId = TraitId::at(5);
pub const NBT: TraitId = TraitId::at(6);
pub const OUTPUT: ATyId = ATyId::at(0);
/// `FnOnce`, `FnMut` and `Fn`; a value is callable by one of them and those before it.
pub const FN_TRAITS: [TraitId; 3] = [FNONCE, FNMUT, FN];
/// Is it `FnOnce`, `FnMut` or `Fn`?
#[inline(always)]
pub fn is_fn_trait(tr: impl Into<Asks>) -> bool {
    CallBy::of(tr).is_some()
}
/// How a value can be called: by the trait of that name and those before it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum CallBy {
    FnOnce,
    FnMut,
    Fn,
}
impl CallBy {
    #[inline(always)]
    pub fn of(tr: impl Into<Asks>) -> Option<CallBy> {
        match tr.into().as_trait()? {
            FNONCE => Some(CallBy::FnOnce),
            FNMUT => Some(CallBy::FnMut),
            FN => Some(CallBy::Fn),
            _ => None,
        }
    }
    #[inline(always)]
    pub fn trait_id(self) -> TraitId {
        FN_TRAITS[self as usize]
    }
    pub fn name(self) -> &'static str {
        ["FnOnce", "FnMut", "Fn"][self as usize]
    }
    /// What stands for it among type arguments: with the arguments' tuple it goes along with calls of a value whose
    /// type only an instance knows.
    pub fn tag(self) -> Ty {
        [t::U8, t::U16, t::U32][self as usize]
    }
    pub fn of_tag(tag: Ty) -> Option<CallBy> {
        match tag {
            t::U8 => Some(CallBy::FnOnce),
            t::U16 => Some(CallBy::FnMut),
            t::U32 => Some(CallBy::Fn),
            _ => None,
        }
    }
}
/// The same for one that is known to be such a trait.
#[inline(always)]
pub fn fn_rank(tr: impl Into<Asks>) -> CallBy {
    CallBy::of(tr).unwrap()
}
/// Calls of values, see `Fx::call_val`: the first argument is the address of the callee (`FCALL`), or this and its
/// metadata (`FCALLM`), or a fn pointer (`FPTR`), and the only type argument its type.
pub const FCALL: FnId = FnId::at(1);
pub const FCALLM: FnId = FnId::at(2);
pub const FPTR: FnId = FnId::at(3);
/// `Drop::drop`. As an instance, for a type instead of arguments: what drops a value of that type.
pub const FDROP: FnId = FnId::at(4);
/// The same for a value at an address that is not aligned for it, in or as a field of something packed: moves it to one
/// that is.
pub const FMOVED: FnId = FnId::at(5);
/// What a fn of `FnPtr` without a body does: gives the fn pointer as the type that is its argument, also if that is a
/// struct of one pointer.
pub const FADDR: FnId = FnId::at(6);
/// Of a value with metadata: its size and its alignment, given the metadata, and what drops it, given its address too.
/// See `Fx::with_meta`.
pub const FSIZE: FnId = FnId::at(7);
pub const FALIGN: FnId = FnId::at(8);
pub const FDROPM: FnId = FnId::at(9);
/// A callable type's code for those who know nothing of it: called with the address of the value and the arguments.
/// `FONCE` drops the value too. See `Fx::shim`.
pub const FSHIM: FnId = FnId::at(10);
pub const FONCE: FnId = FnId::at(11);
/// The method of a `Fn` trait for what the compiler knows how to call: arguments are the type, that of the tuple, and
/// `CallBy::tag`. See `Fx::spread`.
pub const FSPREAD: FnId = FnId::at(12);
/// Drops a future made of an async block, given its address. See `Fx::drop_coro`.
pub const FCORO: FnId = FnId::at(13);
/// Of the future of an `async move` closure, given its address: when it begins, and when it ends. See `Fx::lent_shim`.
pub const FBEGIN: FnId = FnId::at(14);
pub const FEND: FnId = FnId::at(15);
/// The first of the routines of the runtime, which are as generic fns that do not use their parameter.
pub const FRT: FnId = FnId::at(16);
/// Number of fns that are not in the source: smaller numbers in `Instance::f` are these.
pub const NBF: FnId = FnId::at(FRT.bits() + crate::routines::N);
/// Is it one of `FCALL` to `FPTR`, a call of a value?
#[inline]
pub fn is_value_call(f: CallableBits) -> bool {
    f.as_fn().is_some_and(|f| (FCALL..=FPTR).contains(&f))
}
/// The routine of the runtime that `f` calls, see `routines.rs`.
#[inline]
pub fn routine_of(f: CallableBits) -> Option<u32> {
    f.as_fn().filter(|f| (FRT..NBF).contains(f)).map(|f| f.bits() - FRT.bits())
}
/// Those that the compiler knows. Others with `#[rustc_intrinsic]` are what their bodies say.
/// By number, see `intr`.
pub const INTRINSICS: &[&str] = &[
    "size_of",
    "align_of",
    "needs_drop",
    "",
    "",
    "", // `DROP`
    "size_of_val",
    "align_of_val",
    "",
    "",
    "transmute",
    "add_with_overflow",
    "sub_with_overflow",
    "mul_with_overflow",
    "rotate_left",
    "rotate_right",
    "ctpop",
    "ctlz",
    "cttz",
    "bswap",
    "bitreverse",
    "sqrt",
    "fabs",
    "floor",
    "ceil",
    "trunc",
    "round_ties_even",
    "round",
    "atomic_load",
    "atomic_store",
    "atomic_xchg",
    "atomic_xadd",
    "atomic_and",
    "atomic_or",
    "atomic_xor",
    "atomic_max",
    "atomic_min",
    "atomic_umax",
    "atomic_umin",
    "atomic_cxchg",
    "atomic_cxchgweak",
    "atomic_fence",
    "atomic_singlethreadfence",
    "wrapping_add",
    "wrapping_sub",
    "wrapping_mul",
    "unchecked_add",
    "unchecked_sub",
    "unchecked_mul",
    "offset",
    "arith_offset",
    "read_via_copy",
    "type_name",
    "discriminant_value",
    "overflow_checks",
    "ub_checks",
    "variant_count",
    "hide",
];
pub mod intr {
    pub const SIZE: u8 = 1;
    pub const ALIGN: u8 = 2;
    pub const NEEDS_DROP: u8 = 3;
    pub const DROP: u8 = 6;
    pub const SIZE_VAL: u8 = 7;
    pub const ALIGN_VAL: u8 = 8;
    pub const TRANSMUTE: u8 = 11;
    pub const ADD: u8 = 12;
    pub const SUB: u8 = 13;
    pub const MUL: u8 = 14;
    pub const ROL: u8 = 15;
    pub const ROR: u8 = 16;
    pub const CTPOP: u8 = 17;
    pub const ALOAD: u8 = 29;
    pub const ASTORE: u8 = 30;
    pub const AXCHG: u8 = 31;
    pub const AAND: u8 = 33;
    pub const AUMAX: u8 = 38;
    pub const AUMIN: u8 = 39;
    pub const ACAS: u8 = 40;
    pub const ACASW: u8 = 41;
    pub const FENCE: u8 = 42;
    pub const CFENCE: u8 = 43;
    pub const WADD: u8 = 44;
    pub const UMUL: u8 = 49;
    pub const OFFSET: u8 = 50;
    pub const READ: u8 = 52;
    pub const TYPE_NAME: u8 = 53;
    pub const DISCR: u8 = 54;
    pub const OFLOW: u8 = 55;
    pub const UB: u8 = 56;
    pub const VARIANTS: u8 = 57;
    pub const HIDE: u8 = 58;
    /// `intrinsics_::assembly`: what `asm!` is for the reader.
    pub const ASM: u8 = 66;
    /// `Location::caller`
    pub const CALLER: u8 = 245;
    /// `intrinsics_::locate`, which the linker makes
    pub const LOCATE: u8 = 246;
    /// `intrinsics::abort`
    pub const HALT: u8 = 232;
    pub const PANICF: u8 = 253;
    /// `intrinsics_::attempt`, which the linker makes. The number of `NAME`, which no fn has.
    pub const TRY: u8 = 236;
    /// Only in `SIZEOF`: see `G::thin_end`.
    pub const THIN: u8 = 227;
    /// Only for lib/intrins.rs: is a constant being computed (by `SIZEOF`); the number of a variant.
    pub const CONSTS: u8 = 239;
    pub const NUMBER: u8 = 238;
    /// The same: ends with an error, as an intrinsic is not for this type; does each processor of the program have
    /// AVX, or else at least `cmpxchg16b`?
    pub const UNFIT: u8 = 64;
    pub const AVX: u8 = 65;
    /// What the lanes of a vector are.
    pub const LANES: u8 = 233;
    /// `write_box_via_move`: `import` is the fn with its body.
    pub const TWIN: u8 = 237;
    /// `const_eval_select`
    pub const CHOOSE: u8 = 231;
    /// `aggregate_raw_ptr` and `ptr_metadata`: of what is known to be two words nothing has to go through memory.
    pub const PAIR: u8 = 228;
    pub const META: u8 = 229;
    /// `intrinsics_::nowhere`: nothing gets there.
    pub const NOWHERE: u8 = 230;
    // `NonNull` and `Unique` of the real core, structs of one word: the word passes on, is read behind a reference,
    // moves by so many elements, is compared.
    pub const WORD: u8 = 60;
    pub const WORDAT: u8 = 61;
    pub const WORDADD: u8 = 62;
    pub const WORDEQ: u8 = 63;
    // Not known, but looked at: `ord_lint`, those of `core::intrinsics` that only programs with a feature may name.
    pub const OLOAD: u8 = 240;
    pub const OSTORE: u8 = 241;
    pub const OCAS: u8 = 242;
    pub const OUPDATE: u8 = 243;
    pub const OFENCE: u8 = 244;
    pub const OTHER: u8 = 254;
    /// Only in `SIZEOF`, as all that follow: the size of a value is `PER` times the length, plus `FIXED`.
    pub const PER: u8 = 250;
    pub const FIXED: u8 = 251;
    /// Of the tuple of an array and a slice, or structs that end in them: how many elements, else -1.
    pub const ULEN: u8 = 247;
    /// Of the tuple of two objects: where in the vtable of the first that of the second is, or 0.
    pub const UPCAST: u8 = 249;
    /// The length of the name of the type.
    pub const NAME: u8 = 248;
    /// Does the type end in an object?
    pub const ISDYN: u8 = 252;
    /// Size of an element of a slice or `str`.
    pub const UNIT: u8 = 255;
}
