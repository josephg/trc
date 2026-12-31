//! What a token is: one u32, 6 bits of kind and 26 of payload. The lexer of the compiler writes them, macros copy them,
//! and all who read text read these: nobody has a form of his own.
//!
//! Open brackets carry the distance to their partner. No positions are stored.

pub mod cut;

macro_rules! kinds {
    ($($n:ident)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)] #[repr(u32)] enum K_ {$($n),*} pub mod k {
            use super::K_; $(pub const $n: u32 = K_::$n as u32;)*
        }
    }
}
kinds! { EOF IDENT KW INT INTBIG FLOAT CHAR BYTE STR BSTR LIFE
 LP LB LC RP RB RC
 COMMA SEMI COLON PATH DOT DOT2 DOT2EQ ARROW FATARROW HASH AT
 EQ // compound assignments: same order as the binary operators below
 MULEQ DIVEQ REMEQ ADDEQ SUBEQ SHLEQ SHREQ ANDEQ XOREQ OREQ
 STAR SLASH PCT PLUS MINUS SHL SHR AND XOR OR
 EQEQ NE LT GT LE GE ANDAND OROR BANG
 MACID /* identifier directly before a `!`: only macros have that */ ODD // see `odd`

 // invisible brackets around a macro fragment; `NTO` like the others, payload of `NTC`: its kind, see `mac::Fragment`
 NTO NTC
}
/// `ODD` tokens: legal only within macros. `TRAP` starts what `panic!` stands for: TRAP `(` message and arguments `)`.
pub mod odd {
    use super::{k, tok};
    pub const DOLLAR: u32 = tok(k::ODD, 0);
    pub const QUEST: u32 = tok(k::ODD, 1);
    pub const TILDE: u32 = tok(k::ODD, 2);
    pub const TRAP: u32 = tok(k::ODD, 3);
    /// What stands directly behind a string, byte or char literal: only macros and attributes may have that.
    pub const SUFFIX: u32 = tok(k::ODD, 4);
    /// A value that fits everywhere, in the place of a wrong part, see recover.rs.
    pub const ANYTHING: u32 = tok(k::ODD, 5);
    /// What `<-` and `...` are for macros, see `G::glued`.
    pub const LEFT_ARROW: u32 = tok(k::ODD, (1 << 26) - 1);
    pub const DOT3: u32 = tok(k::ODD, (1 << 26) - 2);
    /// `#[coroutine]`, the only attribute that says what an expression is. In no source, only in the text of a body.
    pub const COROUTINE: u32 = tok(k::ODD, (1 << 26) - 3);
    /// Before the brackets of a pattern type, `(u32 is 1..)`. Likewise.
    pub const PATTERN: u32 = tok(k::ODD, (1 << 26) - 4);
    /// The number of such tokens from `t` on, or 0 if it is none.
    pub const fn wrongs(t: u32) -> u32 {
        if t & 63 == k::ODD && t > ANYTHING {
            (t >> 6) - 5
        } else {
            0
        }
    }
}

/// The second halves of `<-` and `...`. These are single tokens for macros, but a type may have `<-1>`: so the lexer
/// gives two tokens, of which the second one says whose half it is. It has the kind of a `-` and a `.` and stays what
/// it is wherever it is copied.
pub mod half {
    use super::{k, tok};
    pub const MINUS: u32 = tok(k::MINUS, 1);
    pub const DOT: u32 = tok(k::DOT, 1);
}

macro_rules! syms { ($cnt:ident: $($n:ident $s:literal)*) => { #[allow(non_camel_case_types, dead_code,
    clippy::upper_case_acronyms)] #[repr(u32)] enum S_ {$($n),*, N_}
  /// Some are only there for their text and number.
  #[allow(dead_code)]
  pub mod s { use super::S_; $(pub const $n: u32 = S_::$n as u32;)* pub const $cnt: u32 = S_::N_ as u32; }
  pub static PRE: &[&str] = &[$($s),*]; } }
syms! { NPRE:
AS "as" ASYNC "async" AWAIT "await" BREAK "break" CONTINUE "continue" CRATE "crate" DYN "dyn"
ELSE "else" FALSE "false" FOR "for" IF "if"
IN "in" LET "let" LOOP "loop" MATCH "match" MOVE "move" MUT "mut" PUB "pub" REF "ref" RETURN "return"
SELFTY "Self" SELF "self"
SUPER "super" TRUE "true" UNSAFE "unsafe" WHERE "where" WHILE "while" ABSTRACT "abstract"
OVERRIDE "override" PRIV "priv" TRY "try"
TYPEOF "typeof" UNSIZED "unsized" VIRTUAL "virtual" YIELD "yield"
UNDERSCORE "_" BECOME "become" BOX "box" DO "do" FINAL "final"
// What items begin with; see `itemlike`. The last one is no keyword.
CONST "const" ENUM "enum" EXTERN "extern" FN "fn" IMPL "impl" MOD "mod" STATIC "static" STRUCT "struct"
TRAIT "trait" TYPE "type" USE "use" MACRO "macro"
UNION "union"
BOOL "bool" TCHAR "char" I128 "i128" I8 "i8" I16 "i16" I32 "i32" I64 "i64" ISIZE "isize" U8 "u8"
U16 "u16" U32 "u32" U64 "u64" USIZE "usize" U128 "u128" TSTR "str" F32 "f32" F64 "f64" F16 "f16" F128 "f128"
MAIN "main" LEN "len" WADD "wrapping_add" WSUB "wrapping_sub" WMUL "wrapping_mul" WNEG "wrapping_neg"
CORE "core" MEM "mem" SIZE_OF "size_of" MIN "MIN" MAX "MAX"
SIZED "Sized" FCLONE "clone" DERIVE "derive" DERIVE_CONST "derive_const" CLONE "Clone" COPY "Copy"
ALLOW "allow" WARN "warn" DENY "deny" EXPECT "expect" INLINE "inline"
COLD "cold" MUST_USE "must_use" REPR "repr" DOC "doc" BUILTIN "builtin"
FNONCE "FnOnce" FNMUT "FnMut" TFN "Fn" OUTPUT "Output" TDROP "Drop" FDROP "drop"
MACRO_RULES "macro_rules" MACRO_USE "macro_use" MACRO_EXPORT "macro_export"
// Kinds of macro fragments, in the order of `mac::Fragment`
FR_BLOCK "block" FR_EXPR "expr" FR_EXPR21 "expr_2021" FR_IDENT "ident" FR_ITEM "item"
FR_LIFETIME "lifetime" FR_LITERAL "literal" FR_META "meta"
FR_PAT "pat" FR_PATP "pat_param" FR_PATH "path" FR_STMT "stmt" FR_TT "tt" FR_TY "ty" FR_VIS "vis"
// Macros that are not `macro_rules!` underneath, in the order of `mac::Native`
STRINGIFY "stringify" CONCAT "concat" LINE "line" COLUMN "column" FILE "file" MODULE_PATH "module_path"
CFG "cfg" COMPILE_ERROR "compile_error" CFG_SELECT "cfg_select"
INCLUDE "include" INCLUDE_STR "include_str" INCLUDE_BYTES "include_bytes" ENV "env"
OPTION_ENV "option_env" CONCAT_BYTES "concat_bytes"
CFG_ATTR "cfg_attr" ALL "all" ANY "any" NOT "not" LANG "lang" AUTO "auto" STD "std" ALLOC "alloc"
POINTEE_SIZED "PointeeSized" META_SIZED "MetaSized" GEN "gen" COROUTINE "coroutine" ITEM "Item" }
/// `union`, which only the name after it makes the begin of an item.
pub const UNI: u32 = tok(k::IDENT, s::UNION);
/// `gen`, a keyword of 2024 that nothing else needs: see `G::gen_at`.
pub const GENI: u32 = tok(k::IDENT, s::GEN);
/// What items begin with, as bits.
pub const ITEMS: u64 = 1 << s::UNION
    | 1 << s::CONST
    | 1 << s::ENUM
    | 1 << s::EXTERN
    | 1 << s::FN
    | 1 << s::IMPL
    | 1 << s::MACRO
    | 1 << s::MOD
    | 1 << s::STATIC
    | 1 << s::STRUCT
    | 1 << s::TRAIT
    | 1 << s::TYPE
    | 1 << s::USE;
/// Is keyword `t`, or `union`, one of `words`, given as bits? The `$crate` of a macro is a keyword too, but with a
/// number above all these.
#[inline]
pub fn is_among(t: u32, words: u64) -> bool {
    t.payload() < 64 && words >> t.payload() & 1 != 0
}
/// Is `t` among the last 15 keywords, as all in `ITEMS` are, or `union`? For many tokens at once, so in one step:
/// identifiers and keywords differ in the lowest bit after the subtraction.
#[inline]
pub const fn itemlike(t: u32) -> bool {
    t.wrapping_sub(k::IDENT | (s::UNION - 15) << 6) & !(15 << 6 | 1) == 0
}
const _: () =
    assert!(ITEMS >> (s::UNION - 15) << (s::UNION - 15) == ITEMS && ITEMS >> s::UNION == 1 && k::KW == k::IDENT + 1);
pub const NKW: u32 = s::UNION; // `_` counts as a keyword
/// Not in `k`, as it is no token: the kind of the second word of each pair in front of an expansion, see `X::begin`.
pub const CONTEXT: u32 = 63;

#[inline]
pub const fn tok(kind: u32, payload: u32) -> u32 {
    kind | payload << 6
}
/// The two parts of a token. Written for the number that a token still is, until it has a type of its own: so all
/// places that take one apart can be found.
pub trait Token: Copy {
    /// One of `k`.
    fn kind(self) -> u32;
    /// The name of an identifier or a keyword, the distance from an open bracket to its partner, a number.
    fn payload(self) -> u32;
}
impl Token for u32 {
    #[inline(always)]
    fn kind(self) -> u32 {
        self & 63
    }
    #[inline(always)]
    fn payload(self) -> u32 {
        self >> 6
    }
}
#[inline]
pub const fn kw(sym: u32) -> u32 {
    tok(k::KW, sym)
}
