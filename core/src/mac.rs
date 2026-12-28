//! `macro_rules!`: definitions, matching, transcription, and where macro names are looked up. Design:
//! docs/design/macros.md. An expansion is a run of tokens in the same index space as the source, behind it (`G::x0`):
//! whoever parses just moves its cursor there and back. Next to each such token, `G::side` says where it comes from:
//! the position in the source it was copied from, or `CTX | c` if it was written in the macro's body. `c` is the
//! context: two words in front of the expansion, `tok(c)` the position of the call, `side(c)` the same kind of word for
//! the token in the macro's body, `tok(c + 1) >> 6` = `Macro::at`. With `RAW` the name is written `r#name`.
use crate::follow::Ended;
use crate::load::{PAD, X0};
use crate::marks::Extent;
use crate::shared::One;
use crate::{
    glob::*,
    lex::*,
    util::{Alone, Phase, VArr},
};
use std::cell::Cell;
use std::ops::Deref;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};
use syntax::In;

#[path = "misfit.rs"]
mod misfit;
#[path = "no_rule.rs"]
mod no_rule;
#[path = "rules.rs"]
pub mod rules;
#[path = "syntax.rs"]
pub mod syntax;

pub const CTX: u32 = 1 << 31;
/// In a `side` word, which else has a place below that or a context: the name or lifetime has an `r#`, which a place in
/// the source shows by itself, but a context does not. Only `G::marked_side` tells it.
pub const RAW: u32 = 1 << 30;
/// Room for the text of literals made by macros, behind the source text.
pub const TEXT: usize = 1 << 28;
/// Expansions within expansions, as many as rustc allows.
/// In a captured range: its first (last) token is the second (first) half of a `>>`.
const HALF: u32 = 1 << 31;
/// With `HALF`: the token is a `>>=`, split into `>`, `>` and `=`, and both of the first are used up here.
const BOTH: u32 = 1 << 30;
pub const GLOBAL: u32 = (1 << 26) - 1;
/// In place of that for a `macro`, plus its module: names in its body mean what they do there.
pub const HYGIENIC: u32 = 1 << 25;

/// Kinds of fragments: `sym - FR_BLOCK`.
pub mod fr {
    pub const BLOCK: u32 = 0;
    pub const EXPR: u32 = 1;
    pub const EXPR21: u32 = 2;
    pub const IDENT: u32 = 3;
    pub const ITEM: u32 = 4;
    pub const LIFETIME: u32 = 5;
    pub const LITERAL: u32 = 6;
    pub const META: u32 = 7;
    pub const PAT: u32 = 8;
    pub const PATP: u32 = 9;
    pub const PATH: u32 = 10;
    pub const STMT: u32 = 11;
    pub const TT: u32 = 12;
    pub const TY: u32 = 13;
    pub const VIS: u32 = 14;
}
/// Whether a matched fragment (row) that is passed on can be matched as another kind (column): yes, no, `e`: it is
/// tried and fails, `?`: depends on what is in it. From rustc 1.100, by experiment.
const FITS: [&[u8; 15]; 15] = [
    b"yyynennnnnnyynn",
    b"eyynen?eyyeyynn",
    b"eyynen?eyyeyynn",
    b"nnnnnnnnnnnnnnn",
    b"nnnnynnnnnnyynn",
    b"nnnnnnnnnnnnnnn",
    b"eyynenyeyyeyynn",
    b"nnnnennyeeeeynn",
    b"nnnnenneyyeeynn",
    b"nnnnenneyyeeynn",
    b"nyynenn?yyyyyyn",
    b"ennnennenneyynn",
    b"nnnnnnnnnnnnnnn",
    b"nnnnenn?ee?eyyn",
    b"nnnnynnnnnnyyny",
];

/// One step of a matcher. Repetitions: `Seq`, what is repeated, then `Again` or `Sep`, `After`.
#[derive(Clone, Copy, Debug)]
enum Op {
    Tok(u32),
    // the same, where some name is raw: with its place, for `G::rawed`
    Name(u32, u32),
    Open(u32),
    Seq { end: u32, id: u32, opt: bool },
    Again { first: u32, id: u32, once: bool },
    Sep(u32),
    After { first: u32, id: u32 },
    Frag(u32, u32),
    End,
}
/// One step of a transcriber. `Run`: tokens copied as they are, brackets with their partners. `Rep` ends before `end`;
/// `sep` is the position of the separator, or 0. `Nt`: an invisible group within the macro's body. `Count`, `Index`,
/// `Len`: variable, depth, where it is. `Concat`: its name.
#[derive(Clone, Copy, Debug)]
enum Out {
    Run(u32, u32),
    Open(u32, u32),
    Close(u32),
    Var(u32, u32),
    Rep { end: u32, sep: u32, vars: (u32, u32) },
    Crate(u32),
    Nt(u32, u32),
    Count(u32, u32, u32),
    Index(u32, u32),
    Len(u32, u32),
    Concat(u32),
}
struct MVar {
    sym: u32,
    /// The expansion that wrote the name, see `G::ctx`.
    ctx: u32,
    kind: u32,
    depth: u32,
    base: u32, // of its levels in `X::lv`
}
struct Rep {
    depth: u32,
    vars: Vec<u32>,
}
struct Arm {
    ops: Vec<Op>,
    out: Vec<Out>,
    rvars: Vec<u32>,
    vars: Vec<MVar>,
    reps: Vec<Rep>,
    nlv: usize,
    /// Fragments that it takes and does not use.
    idle: Vec<u32>,
    /// Where in what it writes there is an `r#name`, once it has written something: before, places in the source may
    /// not be known yet.
    raws: std::sync::OnceLock<Vec<u32>>,
}
impl Arm {
    fn raws(&self, g: &G) -> &[u32] {
        let find = || {
            let runs = self.out.iter().filter_map(|o| match o {
                Out::Run(s, n) => Some(*s..s + n),
                _ => None,
            });
            runs.flatten().filter(|q| g.is_raw(*q)).collect()
        };
        self.raws.get_or_init(find)
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Native {
    No,
    Stringify,
    Concat,
    Line,
    Column,
    File,
    ModulePath,
    Cfg,
    CompileError,
    CfgSelect,
    Include,
    IncludeStr,
    IncludeBytes,
    Env,
    OptionEnv,
    ConcatBytes,
    // `#[rustc_builtin_macro]`: what the compiler has under this name
    Item,
    // programs of their own, see `pm`
    Derive,
    Attribute,
    Bang,
}
impl Native {
    pub fn foreign(self) -> bool {
        matches!(self, Native::Derive | Native::Attribute | Native::Bang)
    }
}
pub struct Macro {
    pub name: u32,
    arms: Vec<Arm>,
    pub native: Native,
    /// Number of expansions that the definition is in: within its fn, or else within the source.
    depth: u32,
    pub exported: bool,
    /// `#[macro_export(local_inner_macros)]`: macros called by name in its rules are those at the root of its crate.
    pub inner: bool,
    /// If defined in a fn: index in `X::locals`, else `GLOBAL`, or for a `macro` `DECL` and its module.
    pub at: AtomicU32,
    /// The different `side` words of the tokens of the body, 0 for all from the source.
    ctxs: Vec<u32>,
    /// Outside of fns: where it comes in the order of the source, see `X::until`. Is there a `macro_rules` in its
    /// rules, and what other macros?
    pub order: AtomicU32,
    rules: bool,
    calls: Vec<u32>,
    /// Does it call what a variable names, `$name!(..)`?
    pub calls_named: bool,
    /// Can it be seen in its rules that they make items?
    pub items: bool,
    /// Its opening bracket; of a foreign one, the symbol of a text: the path of its program and its helper attributes.
    /// The symbol that `$crate` becomes: that of the crate it is in.
    pub open: u32,
    dollar: u32,
}
impl Macro {
    fn new(name: u32, native: Native, depth: u32, at: u32) -> Self {
        Macro {
            name,
            arms: vec![],
            native,
            depth,
            exported: false,
            inner: false,
            at: at.into(),
            ctxs: vec![],
            order: 0.into(),
            rules: false,
            items: false,
            calls: vec![],
            calls_named: false,
            open: 0,
            dollar: 0,
        }
    }
    /// Can it be seen in the rules that expansions define macros? `known`: names of macros that do.
    pub fn makes(&self, known: &[bool]) -> bool {
        self.rules || self.calls.iter().any(|c| known[*c as usize])
    }
    pub fn rules(&self) -> bool {
        self.rules
    }
    pub fn makes_items(&self, known: &[bool]) -> bool {
        self.items || self.calls.iter().any(|c| known[*c as usize])
    }
}
/// How `Out::Var` puts its fragment: within the arguments of another macro (then it stays recognisable), no brackets
/// needed, where a statement may start, always in brackets.
const INARG: u32 = 1;
const SAFE: u32 = 2;
const STMT: u32 = 4;
const WRAP: u32 = 8;
/// In a name in `X::uses`: it is that of a module.
pub const IS_MOD: u32 = 1 << 31;
/// Before a comparison; where rustc never takes one; before a `;`.
const CMP: u32 = 16;
const UNFIT: u32 = 32;
const ENDED: u32 = 64;
/// A pattern: a name alone is not the name of a new variable.
const NAMED: u32 = 128;
/// The trait of `<A as $t>::B`.
const TRAITPOS: u32 = 256;

/// Is `p` in module or block `m`, and in no other module in that? Yes if that is not known, as for a module with a file
/// of its own.
#[cold]
fn within(g: &G, p: u32, m: u32) -> bool {
    // The brackets of a module that has some.
    let open = |k: &Module| if k.block { k.tok } else { k.tok + 1 };
    let holds = |k: &Module| {
        let o = open(k);
        k.tok != 0 && k.tok < X0 && g.tok(o).kind() == k::LC && (o..o + g.tok(o).payload()).contains(&p)
    };
    let mut near = m;
    while g.modules[near as usize].block {
        let k = &g.modules[near as usize];
        if k.tok != 0 && k.tok < X0 && !holds(k) {
            return false;
        }
        near = k.parent;
    }
    let inner = (g.root.peek() as usize + 1..g.modules.len())
        .filter(|i| !g.modules[*i].block && holds(&g.modules[*i]))
        .max_by_key(|i| g.modules[*i].tok);
    let k = &g.modules[near as usize];
    let written = near != g.root.peek() && k.tok != 0 && k.tok < X0 && g.tok(open(k)).kind() == k::LC;
    if written {
        inner == Some(near as usize)
    } else {
        inner.is_none() || near != g.root.peek() && k.tok == 0
    }
}
/// The textual scope of macros while items are collected. `head`: its last entry in `Shared::scopes` (+ 1). `log`: see
/// `Shared::log`.
#[derive(Default)]
pub struct Scope {
    pub head: u32,
    open: Vec<u32>,
    pub log: Vec<(u32, u32)>,
}
impl Scope {
    pub fn at(head: u32) -> Self {
        Scope { head, ..Default::default() }
    }
    /// `head` holds from position `p` on.
    pub fn log(&mut self, p: u32) {
        self.log.push((p, self.head));
    }
    /// Starts a module; with `keep`, what it defines stays in scope after it.
    pub fn enter(&mut self, keep: bool) {
        self.open.push(if keep { NONE } else { self.head });
    }
    /// Ends it before position `p`.
    pub fn leave(&mut self, p: u32) {
        let h = self.open.pop().unwrap();
        if h == self.head {
            return;
        }
        if h != NONE {
            self.head = h;
        }
        self.log(p);
    }
    /// The file of the module just entered starts at `p`. `keep`: like that of `enter`.
    pub fn start(&mut self, p: u32, keep: bool) {
        if keep {
            if let Some(o) = self.open.last_mut() {
                *o = NONE;
            }
        }
        self.log(p);
    }
    /// The call at `p` waits, and what it defines is to be seen behind it: an entry without a name, which `link` leads
    /// to it later.
    pub fn wait(&mut self, g: &G, p: u32) {
        self.head = g.mac.scopes.extend(&[(NONE, 0, self.head)]) + 1;
        self.log(p);
    }
    /// The last macro of `h`.
    pub fn real(g: &G, mut h: u32) -> u32 {
        while h != 0 && g.mac.scopes[h as usize - 1].0 == NONE {
            h = g.mac.scopes[h as usize - 1].2;
        }
        h
    }
    /// Macro `id` is `name` from position `p` on.
    pub fn define(&mut self, g: &G, name: u32, id: u32, p: u32) {
        self.head = g.mac.scopes.extend(&[(name, id, self.head)]) + 1;
        self.log(p);
    }
}
/// `MACSYM | name` in the names table: macros by path. The definition is `d::MACRO` with an index in `Shared::list`.
pub const MACSYM: u32 = 1 << 27;
/// Owner of the names of the macros of `core`.
pub const CORE: u32 = 0;

/// What stands for macros of `core` that say `rustc_builtin_macro`, see `X::builtin`. `~` is `odd::TRAP`, the number
/// behind it says what, see `Fx::trap`.
pub const PRELUDE: &str = r#"
macro_rules! panic { ($($t:tt)*) => { ~0 ($($t)*) } }
macro_rules! unreachable { ($($t:tt)*) => { ~1 ($($t)*) } }
macro_rules! assert { ($c:expr $(,)?) => { if !$c { ~4 ($c) } }; ($c:expr, $($t:tt)+) => { if !$c { ~0 ($($t)+) } } }
macro_rules! format_args { ($($t:tt)*) => { ~[$($t)*] } }
macro_rules! format_args_nl { ($($t:tt)*) => { ~[~ $($t)*] } }
macro_rules! __asm { ($($t:tt)*) => { builtin # asm($($t)*) } }
macro_rules! __naked_asm { ($($t:tt)*) => { builtin # naked_asm($($t)*) } }
macro_rules! __global_asm { ($($t:tt)*) => { const _: () = { #[rustc_global_asm] extern "C" fn global_asm_() { builtin # global_asm($($t)*) } }; } }
macro_rules! pattern_type { ($($t:tt)*) => { ~8 ($($t)*) } }
"#;

/// Features for which it is checked that the crate has them, and the error.
pub const FEATS: &[(&str, u64, &str)] = &[
    ("macro_metavar_expr", METAVAR, "meta-variable expressions are unstable"),
    ("macro_metavar_expr_concat", CONCAT, "the `concat` meta-variable expression is unstable"),
    ("decl_macro", DECL, "`macro` is experimental"),
    ("cfg_eval", CFGEVAL, "`cfg_eval` is an experimental feature"),
    ("coroutines", COROF, "the `coroutine` attribute is an experimental feature"),
    ("gen_blocks", GENB, "gen blocks are experimental"),
    ("yield_expr", YIELDF, "yield syntax is experimental"),
    (
        "thread_local",
        TLS,
        "the `thread_local` attribute is an experimental feature, and does not currently handle destructors",
    ),
    ("linkage", LINKAGE, "the `linkage` attribute is experimental and not portable across platforms"),
    ("extern_types", EXTTY, "extern types are experimental"),
    ("splat", SPLAT, "the `rustc_splat` attribute is an experimental feature"),
    ("cmp_splat", SPLAT, ""),
    ("rustc_attrs", RUSTC, "use of an internal attribute"),
    ("register_tool", TOOL, "cannot find this tool, of which an attribute is used here"),
    ("impl_restriction", IMPLR, "`impl` restrictions are experimental"),
    ("final_associated_functions", FINALF, "`final` on trait functions is experimental"),
    ("const_trait_impl", CONSTT, "const trait impls are experimental"),
    ("derive_const", DERIVEC, "use of unstable library feature `derive_const`"),
    ("staged_api", STAGED, "stability attributes may not be used outside of the standard library"),
    ("allow_internal_unsafe", AIUNSAFE, "the `allow_internal_unsafe` attribute side-steps the `unsafe_code` lint"),
    (
        "allow_internal_unstable",
        AIUNSTABLE,
        "the `allow_internal_unstable` attribute side-steps feature gating and stability checks",
    ),
    ("coverage_attribute", COVERAGE, "the `coverage` attribute is an experimental feature"),
    ("fundamental", FUNDAMENTAL, "the `fundamental` attribute is an experimental feature"),
    ("large_assignments", MOVELIMIT, "the `move_size_limit` attribute is an experimental feature"),
    ("must_not_suspend", SUSPEND, "the `must_not_suspend` attribute is an experimental feature"),
    ("sanitize", SANITIZE, "the `sanitize` attribute is an experimental feature"),
    ("transparent_unions", TUNION, "transparent unions are unstable"),
    ("repr_simd", SIMDR, "SIMD types are experimental and possibly buggy"),
    ("link_llvm_intrinsics", LLVMI, "linking to LLVM intrinsics is experimental"),
    ("abi_unadjusted", UNADJ, "the extern \"unadjusted\" ABI is an implementation detail and perma-unstable"),
    ("lang_items", LANGI, "lang items are subject to change"),
    ("stmt_expr_attributes", EXPRA, "attributes on expressions are experimental"),
    ("fn_static", FNSTATIC, "use of unstable library feature `fn_static`"),
    ("specialization", SPECIAL | SPECALL, "specialization is experimental"),
    ("min_specialization", SPECIAL, "specialization is experimental"),
    ("try_blocks", TRYB, "`try` expression is experimental"),
    ("try_blocks_heterogeneous", TRYH, "`try bikeshed` expression is experimental"),
    ("adt_const_params", ADTC, "types of constants need `adt_const_params`"),
    ("min_adt_const_params", ADTC, ""),
    ("unsized_const_params", ADTC | UCP, ""),
    ("const_param_ty_trait", CPTT, "use of unstable library feature `const_param_ty_trait`"),
    ("const_closures", CONSTCLO, "const closures are experimental"),
    ("offset_of_enum", OFFENUM, "using enums in offset_of is experimental"),
    ("arbitrary_self_types_pointers", SELFPTR, "raw pointers as the type of `self` are experimental"),
    ("unboxed_closures", UNBOXED, "the precise format of `Fn`-family traits' type parameters is subject to change"),
    ("fn_traits", FNTR, "use of unstable library feature `fn_traits`"),
    ("trait_alias", ALIAS, "trait aliases are experimental"),
    ("super_let", SUPERLET, "`super let` is experimental"),
    ("unsized_fn_params", UNSZ, ""),
    (
        "with_negative_coherence",
        NEGCO,
        "to use `strict_coherence` on this trait, the `with_negative_coherence` feature must be enabled",
    ),
    (
        "dropck_eyepatch",
        EYEPATCH,
        "the `may_dangle` attribute has unstable semantics and may be removed in the future",
    ),
    ("marker_trait_attr", MARKER, "the `marker` attribute is an experimental feature"),
    (
        "cfg_target_has_reliable_f16_f128",
        RELY,
        "`cfg(target_has_reliable_f*)` is experimental and subject to change",
    ),
    ("f16", FF16, "the type `f16` is unstable"),
    ("f128", FF128, "the type `f128` is unstable"),
    ("type_alias_impl_trait", TAIT, "`impl Trait` in type aliases is unstable"),
    ("impl_trait_in_assoc_type", ITIAT, "`impl Trait` in associated types is unstable"),
];
/// More of them, which nothing else asks for: `G::gate`.
const GATES: &[(&str, &str)] = &[
    ("associated_type_defaults", "associated type defaults are unstable"),
    ("intrinsics", "the `rustc_intrinsic` attribute is used to declare intrinsics as function items"),
    ("auto_traits", "auto traits are experimental and possibly buggy"),
    ("negative_impls", "negative impls are experimental"),
    ("internal_syntax", "this syntax is internal"),
    ("optimize_attribute", "the `optimize` attribute is an experimental feature"),
    ("cfg_overflow_checks", "`cfg(overflow_checks)` is experimental and subject to change"),
    ("cfg_ub_checks", "`cfg(ub_checks)` is experimental and subject to change"),
    ("cfg_contract_checks", "`cfg(contract_checks)` is experimental and subject to change"),
    ("cfg_target_thread_local", "`cfg(target_thread_local)` is experimental and subject to change"),
    ("cfg_target_has_atomic", "`cfg(target_has_atomic_load_store)` is experimental and subject to change"),
    ("cfg_sanitize", "`cfg(sanitize)` is experimental and subject to change"),
    ("cfg_version", "`cfg(version)` is experimental and subject to change"),
    ("cfg_relocation_model", "`cfg(relocation_model)` is experimental and subject to change"),
    ("cfg_sanitizer_cfi", "`cfg(sanitizer_cfi_*)` is experimental and subject to change"),
    ("fmt_debug", "`cfg(fmt_debug)` is experimental and subject to change"),
    ("cfg_target_has_threads", "`cfg(target_has_threads)` is experimental and subject to change"),
    ("cfg_target_object_format", "`cfg(target_object_format)` is experimental and subject to change"),
    ("closure_track_caller", "`#[track_caller]` on closures is currently unstable"),
    ("doc_cfg", "the `doc(cfg)` and `doc(auto_cfg)` attributes are experimental"),
    ("doc_masked", "the `doc(masked)` attribute is experimental"),
    ("doc_notable_trait", "the `doc(notable_trait)` attribute is experimental"),
    ("freeze_impls", "explicit impls for the `Freeze` trait are not permitted"),
    ("link_enzyme_intrinsics", "linking to Enzyme intrinsics is experimental"),
    (
        "named_fn_trait_parameters",
        "parameters in parenthesized generic argument lists with names, attributes, or c-variadics are experimental",
    ),
    ("used_with_arg", "`#[used(linker)]` and `#[used(compiler)]` are currently unstable"),
];
/// Names in `cfg` with the feature that they need.
pub const CFGS: &[(&str, &str)] = &[
    ("overflow_checks", "cfg_overflow_checks"),
    ("ub_checks", "cfg_ub_checks"),
    ("contract_checks", "cfg_contract_checks"),
    ("target_thread_local", "cfg_target_thread_local"),
    ("target_has_atomic_load_store", "cfg_target_has_atomic"),
    ("sanitize", "cfg_sanitize"),
    ("version", "cfg_version"),
    ("relocation_model", "cfg_relocation_model"),
    ("sanitizer_cfi_generalize_pointers", "cfg_sanitizer_cfi"),
    ("sanitizer_cfi_normalize_integers", "cfg_sanitizer_cfi"),
    ("fmt_debug", "fmt_debug"),
    ("target_has_threads", "cfg_target_has_threads"),
    ("target_object_format", "cfg_target_object_format"),
];
const GATE: u64 = 3 << 62;
// Each feature has a bit of its own, also after a merge.
const _: () = {
    let all = [
        TLS,
        COROF,
        GENB,
        YIELDF,
        METAVAR,
        CONCAT,
        DECL,
        RUSTC,
        TOOL,
        IMPLR,
        FINALF,
        CONSTT,
        DERIVEC,
        STAGED,
        AIUNSAFE,
        AIUNSTABLE,
        COVERAGE,
        FUNDAMENTAL,
        MOVELIMIT,
        SUSPEND,
        SANITIZE,
        TUNION,
        LANGI,
        EXPRA,
        FNSTATIC,
        SPECIAL,
        TRYB,
        TRYH,
        SPECALL,
        ADTC,
        CPTT,
        CONSTCLO,
        OFFENUM,
        SELFPTR,
        UNBOXED,
        FNTR,
        ALIAS,
        BARE,
        NOSTD,
        UNSZ,
        SUPERLET,
        NEGCO,
        MARKER,
        UCP,
        EYEPATCH,
        SIMDR,
        LLVMI,
        UNADJ,
        WITHSTD,
        FF16,
        FF128,
        RELY,
        TAIT,
        ITIAT,
        SPLAT,
        EXTTY,
        CFGEVAL,
        LINKAGE,
        NOMAIN,
    ];
    let (mut i, mut seen) = (0, 0);
    while i < all.len() {
        assert!(seen & all[i] == 0 && all[i].is_power_of_two());
        seen |= all[i];
        i += 1;
    }
};
pub const METAVAR: u64 = 1;
pub const CONCAT: u64 = 2;
pub const DECL: u64 = 4;
pub const RUSTC: u64 = 8;
pub const TOOL: u64 = 16;
pub const IMPLR: u64 = 32;
pub const FINALF: u64 = 64;
pub const CONSTT: u64 = 128;
pub const DERIVEC: u64 = 256;
pub const STAGED: u64 = 1 << 9;
pub const AIUNSAFE: u64 = 1 << 10;
pub const AIUNSTABLE: u64 = 1 << 11;
pub const COVERAGE: u64 = 1 << 12;
pub const FUNDAMENTAL: u64 = 1 << 13;
pub const MOVELIMIT: u64 = 1 << 14;
pub const SUSPEND: u64 = 1 << 15;
pub const SANITIZE: u64 = 1 << 16;
pub const TUNION: u64 = 1 << 17;
pub const LANGI: u64 = 1 << 18;
pub const EXPRA: u64 = 1 << 19;
pub const FNSTATIC: u64 = 1 << 20;
pub const SPECIAL: u64 = 1 << 21;
pub const TRYB: u64 = 1 << 22;
pub const TRYH: u64 = 1 << 23;
pub const SPECALL: u64 = 1 << 24;
pub const ADTC: u64 = 1 << 25;
pub const CPTT: u64 = 1 << 26;
pub const CONSTCLO: u64 = 1 << 27;
pub const OFFENUM: u64 = 1 << 28;
pub const SELFPTR: u64 = 1 << 29; // `default` before something else than a fn

pub const UNBOXED: u64 = 1 << 30;
pub const FNTR: u64 = 1 << 31;
pub const ALIAS: u64 = 1 << 32; // no feature: some module has `#![no_implicit_prelude]`

pub const BARE: u64 = 1 << 33; // `#![no_std]`

pub const NOSTD: u64 = 1 << 34;
pub const UNSZ: u64 = 1 << 35;
pub const SUPERLET: u64 = 1 << 36;
pub const NEGCO: u64 = 1 << 37;
pub const MARKER: u64 = 1 << 38;
pub const UCP: u64 = 1 << 39;
pub const EYEPATCH: u64 = 1 << 40;
pub const SIMDR: u64 = 1 << 41;
pub const LLVMI: u64 = 1 << 42;
pub const UNADJ: u64 = 1 << 43; // `extern crate std`

pub const WITHSTD: u64 = 1 << 44;
pub const FF16: u64 = 1 << 45;
pub const FF128: u64 = 1 << 46;
pub const RELY: u64 = 1 << 47;
pub const TAIT: u64 = 1 << 48;
pub const ITIAT: u64 = 1 << 49;
pub const SPLAT: u64 = 1 << 50;
pub const EXTTY: u64 = 1 << 51;
pub const CFGEVAL: u64 = 1 << 52;
pub const LINKAGE: u64 = 1 << 53;
pub const TLS: u64 = 1 << 55;
pub const COROF: u64 = 1 << 56;
pub const GENB: u64 = 1 << 57;
pub const YIELDF: u64 = 1 << 58; // `#![no_main]`

pub const NOMAIN: u64 = 1 << 54;

/// What all threads know about macros, apart from the tokens.
pub struct Shared {
    /// End of the token space that is taken, and of the part of it that holds items; the rest is private to one worker.
    pub xnext: One<Alone<AtomicUsize>>,
    /// Where `mark` was called last: this crate gets nothing below that. In a project others give back what they have
    /// taken before, at any time.
    pub mark: AtomicUsize,
    /// How much of it this crate has taken.
    pub taken: AtomicUsize,
    /// Pieces, or what is left of them, that evaluators of this crate have had and no `X` writes to: from .. to.
    spare: std::sync::Mutex<Vec<(u32, u32)>>,
    /// Only with `DERUST_STRICT`: the pieces that an `X` may still write to.
    held: std::sync::Mutex<Vec<(u32, u32)>>,
    /// Where expansions lie that nobody writes over any more, from .. to.
    kept: std::sync::Mutex<Vec<(u32, u32)>>,
    pub xitems: AtomicU32,
    /// End of the text of literals made by macros.
    pub text: One<Alone<AtomicUsize>>,
    /// The features of the crate (`FEATS`), and what needs one: position, feature.
    pub feats: std::sync::atomic::AtomicU64,
    /// All of them.
    pub named: std::sync::Mutex<Vec<u32>>,
    pub needs: std::sync::Mutex<Vec<(u32, u64)>>,
    /// Where the crate starts: its first `#![..]`.
    pub top: AtomicU32,
    /// `#![recursion_limit]`
    pub limit: AtomicU32,
    /// Items that a `cfg` cuts out: see syntax.rs.
    pub cut: std::sync::Mutex<Vec<(u32, syntax::Around)>>,
    /// All macros outside of fns. Any thread may add some, their numbers get nowhere.
    /// Those of an image are null until somebody asks for them: see `G::mac_of`.
    pub list: VArr<ToldRef<Macro>>,
    pub defs: VArr<MDef>,
    /// Is there a `macro` that is not built in?
    pub decls: Told<bool>,
    /// Nothing waits any more for names that a `use` in a body brings.
    pub last: std::sync::atomic::AtomicBool,
    /// The items and imports of the source are, those that macros make come later.
    pub entered: std::sync::atomic::AtomicBool,
    /// Items whose names a `macro` wrote: module, name; 0 for all that a glob import finds.
    pub own: Phase<std::collections::HashSet<(u32, u32)>>,
    /// Have the macros of `core` been entered?
    pub core: Told<bool>,
    /// Is there a `#[macro_use] extern crate`? Its macros are under `EXT | MACSYM | name` in the root.
    pub uses: Told<bool>,
    /// Textual scopes: (name, index in `list`, what was in scope before: index + 1). Likewise.
    pub scopes: VArr<(u32, u32, u32)>,
    /// From which token position on which scope (index + 1 in `scopes`) holds, until the next entry or the end of that
    /// expansion. Sorted once all items are collected.
    pub log: Phase<Vec<(u32, u32)>>,
    /// The same of each crate of an image, one after the other: in its text and in expansions.
    pub logs: Phase<Vec<(&'static [(u32, u32)], &'static [(u32, u32)])>>,
    /// Per symbol: does a macro of this name make items? Only used for calls in bodies; empty if there are none. Names
    /// of macros that make items, or may, which a `pub use a as b` of a crate gave them: each with the root of that
    /// crate.

    /// Names that an import gives and that a macro has which may make items.
    pub covers: Phase<Vec<u32>>,
    pub renamed: Phase<Vec<(u32, u32)>>,
    pub items: Phase<Vec<bool>>,
    /// Those of `items` that are there only because nothing known defines them.
    pub guess: Phase<Vec<bool>>,
    /// More of them, out of the files that a macro has `mod x;` for. Are there any?
    pub more: std::sync::Mutex<Vec<u32>>,
    pub grown: std::sync::atomic::AtomicBool,
    /// Calls in bodies that were expanded to find the items they make: position, first token, end. Sorted once all
    /// items are collected.
    pub made: Phase<Vec<(u32, u32, u32)>>,
    /// Calls whose macro was found behind another one that was still to be expanded: position, name, scope,
    /// `Macro::open` of what was found.
    pub passed: std::sync::Mutex<Vec<(u32, u32, u32, u32)>>,
    /// Can this crate be led to macros that are programs of their own, `pm::reached_from`? Then: the names of their
    /// attributes, and of the helpers of their derives; those derives of the library that one of them has the name of,
    /// as bits.
    pub procs: Told<bool>,
    pub attrs: Phase<Vec<String>>,
    pub helpers: Phase<Vec<String>>,
    /// What attribute macros made, from .. to, of items with derives before them, and these: see `helped`.
    pub helped: std::sync::Mutex<Vec<(u32, u32, Vec<&'static Macro>)>>,
    pub shadow: Told<u32>,
    /// Items that wait for macros in or before them, by module and name. What a glob brings under such a name is
    /// not what is meant.
    pub awaited: Phase<std::collections::HashSet<(u32, u32)>>,
    /// Per symbol: 1 if some macro is imported or exported under this name.
    pub paths: VArr<Told<u8>>,
}
impl Shared {
    /// The derives before the attribute macro that has made the code at `q`: their helper attributes mean the same
    /// there.
    #[cold]
    pub fn helped(&self, q: u32) -> Vec<&'static Macro> {
        self.helped
            .lock()
            .unwrap()
            .iter()
            .find(|x| (x.0..x.1).contains(&q))
            .map_or(vec![], |x| x.2.clone())
    }
    /// Text from `text` on, for at most `n` macros and symbols.
    pub fn new(text: usize, n: usize) -> Self {
        Shared {
            spare: Default::default(),
            held: Default::default(),
            kept: Default::default(),
            covers: Phase::new(vec![]),
            renamed: Phase::new(vec![]),
            last: false.into(),
            entered: false.into(),
            xnext: One::new(Alone(AtomicUsize::new(X0 as usize))),
            mark: AtomicUsize::new(0),
            taken: AtomicUsize::new(0),
            xitems: AtomicU32::new(0),
            top: AtomicU32::new(0),
            text: One::new(Alone(AtomicUsize::new(text))),
            limit: AtomicU32::new(128),
            cut: Default::default(),
            feats: 0.into(),
            named: Default::default(),
            decls: Told::new(false),
            own: Default::default(),
            needs: Default::default(),
            list: VArr::new(n),
            defs: VArr::new(n),
            core: Told::new(false),
            uses: Told::new(false),
            scopes: VArr::new(n),
            log: Phase::new(vec![]),
            passed: Default::default(),
            logs: Phase::new(vec![]),
            items: Phase::new(vec![]),
            guess: Phase::new(vec![]),
            more: Default::default(),
            grown: false.into(),
            made: Phase::new(vec![]),
            procs: Told::new(false),
            attrs: Default::default(),
            helpers: Default::default(),
            helped: Default::default(),
            awaited: Default::default(),
            shadow: Told::new(0),
            paths: VArr::new(n),
        }
    }
    /// May a macro called `sym` make items?
    #[inline]
    pub fn makes(&self, sym: u32) -> bool {
        self.items.get(sym as usize) == Some(&true)
            || self.grown.load(Relaxed) && self.more.lock().unwrap().contains(&sym)
    }
    pub fn no_items(&self) -> bool {
        self.items.is_empty() && !self.grown.load(Relaxed)
    }
    pub fn add(&self, m: &'static Macro) -> u32 {
        self.list.add(ToldRef::new(Some(m)))
    }
}
/// A macro as it is in an image.
#[derive(Clone, Copy)]
pub struct MDef {
    pub name: u32,
    pub open: u32,
    pub at: u32,
    pub depth: u32,
    pub exported: bool,
    pub inner: bool,
    pub items: bool,
    /// Is it a `macro`?
    pub path: bool,
    pub native: Native,
}
crate::zeroed_by! { Native = Native::No; }
crate::zeroed! { MDef { name open at depth exported inner items path native } }
impl Macro {
    /// One with `#[rustc_builtin_macro]`, whatever its rules are.
    pub fn builtin(name: u32, depth: u32) -> Self {
        Macro { ctxs: vec![0], ..Macro::new(name, Native::Item, depth, GLOBAL) }
    }
    /// One that is in a program of its own. It may make items wherever it is called.
    pub fn foreign(name: u32, native: Native, open: u32) -> Self {
        Macro {
            ctxs: vec![0],
            open,
            exported: true,
            items: native == Native::Bang,
            ..Macro::new(name, native, 0, GLOBAL)
        }
    }
    pub fn def(&self) -> MDef {
        MDef {
            name: self.name,
            open: self.open,
            at: self.at.load(Relaxed),
            depth: self.depth,
            exported: self.exported,
            inner: self.inner,
            items: self.items,
            path: false,
            native: self.native,
        }
    }
}
/// Where the path that ends with the name at `q` starts.
pub fn call_start(g: &G, mut q: u32) -> u32 {
    while g.tok(q - 1) == k::PATH {
        q -= 1;
        if matches!(g.tok(q - 1).kind(), k::IDENT | k::KW) {
            q -= 1;
        }
    }
    q
}
/// Is one a keyword and the other a name with the same letters? It is a keyword of a later edition than that of the
/// crate one is from.
#[inline]
fn same_word(x: u32, t: u32) -> bool {
    x ^ t == k::IDENT ^ k::KW && (x.kind() == k::KW || t.kind() == k::KW)
}
impl G {
    /// What the token `t` at `q` is for a macro, and how many tokens that is: `<-` and `...` are one, and two in our
    /// text.
    #[inline]
    pub fn glued(&self, q: u32, t: u32) -> Sign {
        match (t, self.tok(q + 1)) {
            (k::LT, half::MINUS) => Sign { is: odd::LEFT_ARROW, tokens: 2 },
            (k::DOT2, half::DOT) => Sign { is: odd::DOT3, tokens: 2 },
            _ => Sign { is: t, tokens: 1 },
        }
    }
    /// Macro `i` outside of fns.
    #[inline]
    pub fn mac_of(&self, i: usize) -> &'static Macro {
        self.mac.list.row(i).get().unwrap_or_else(|| self.old_mac(i))
    }
    #[cold]
    fn old_mac(&self, i: usize) -> &'static Macro {
        let x = self.mac.defs[i];
        let mut m = if x.native == Native::No {
            define(self, x.name, x.open, x.at, x.depth)
        } else {
            Macro { ctxs: vec![0], open: x.open, ..Macro::new(x.name, x.native, x.depth, x.at) }
        };
        (m.exported, m.inner) = (x.exported, x.inner);
        // Another thread may do the same.
        let m: &'static Macro = Box::leak(Box::new(m));
        self.mac.list.row(i).set(m);
        m
    }
}

impl G {
    /// Where among the tokens `l`, which a macro made of the item at `p`, items of the same kind and name begin: of
    /// several a `cfg` leaves out all but one.
    #[cold]
    fn same_items(&self, mut p: u32, l: &[u32]) -> Vec<usize> {
        let kind = |t: u32| {
            matches!(t.kind(), k::KW | k::IDENT) && matches!(t.payload(), s::STRUCT | s::ENUM | s::UNION | s::FN)
        };
        while !kind(self.tok(p)) {
            if self.tok(p).kind() == k::EOF {
                return vec![];
            }
            p += if opens(self.tok(p)) { self.tok(p).payload() } else { 0 } + 1;
        }
        let what = [self.tok(p), self.tok(p + 1)];
        let (mut i, mut begin, mut found) = (0, 0, vec![]);
        while i + 1 < l.len() {
            if l[i..i + 2] == what {
                found.push(begin);
            }
            let t = l[i];
            i += if opens(t) { t.payload() } else { 0 } as usize + 1;
            if t.kind() == k::LC || t.kind() == k::SEMI {
                begin = i;
            }
        }
        found
    }
}

/// What a macro takes as one token: which, and how many of ours that is.
pub struct Sign {
    pub is: u32,
    pub tokens: u32,
}
/// What the lexer reports as an identifier before a `!` is one.
#[inline]
pub fn norm(t: u32) -> u32 {
    if t.kind() == k::MACID {
        t - k::MACID + k::IDENT
    } else {
        t
    }
}
#[inline]
pub fn opens(t: u32) -> bool {
    matches!(t.kind(), k::LP | k::LB | k::LC | k::NTO)
}
#[inline]
pub fn closes(t: u32) -> bool {
    matches!(t.kind(), k::RP | k::RB | k::RC | k::NTC)
}
/// Also `$crate`, which has a symbol of its own per crate.
pub fn dollar(t: u32) -> bool {
    t.kind() == k::KW && t.payload() >= s::NPRE
}
/// Does a path begin with `t`?
pub fn path_start(t: u32) -> bool {
    matches!(t.kind(), k::IDENT | k::LT | k::SHL | k::PATH) || path_kw(t)
}
fn path_kw(t: u32) -> bool {
    t.kind() == k::KW && (matches!(t.payload(), s::SELF | s::SELFTY | s::SUPER | s::CRATE) || t.payload() >= s::NPRE)
}
pub fn literal(t: u32) -> bool {
    matches!(t.kind(), k::INT..=k::BSTR) || t == kw(s::TRUE) || t == kw(s::FALSE)
}
fn begins_expr(t: u32) -> bool {
    match t.kind() {
        k::IDENT
        | k::MACID
        | k::INT..=k::LIFE
        | k::LP
        | k::LB
        | k::LC
        | k::NTO
        | k::BANG
        | k::MINUS
        | k::STAR
        | k::OR
        | k::OROR
        | k::AND
        | k::ANDAND
        | k::DOT2
        | k::DOT2EQ
        | k::LT
        | k::SHL
        | k::PATH
        | k::HASH => true,
        k::KW => {
            path_kw(t)
                || matches!(
                    t.payload(),
                    s::ASYNC
                        | s::DO
                        | s::BOX
                        | s::BREAK
                        | s::CONST
                        | s::CONTINUE
                        | s::FALSE
                        | s::FOR
                        | s::IF
                        | s::LET
                        | s::LOOP
                        | s::MATCH
                        | s::MOVE
                        | s::RETURN
                        | s::TRUE
                        | s::TRY
                        | s::UNSAFE
                        | s::WHILE
                        | s::YIELD
                        | s::STATIC
                )
        }
        _ => false,
    }
}
fn begins_type(t: u32) -> bool {
    match t.kind() {
        k::IDENT
        | k::MACID
        | k::LP
        | k::LB
        | k::BANG
        | k::STAR
        | k::AND
        | k::ANDAND
        | k::LIFE
        | k::LT
        | k::SHL
        | k::PATH => true,
        k::ODD => t == odd::QUEST,
        k::KW => {
            path_kw(t)
                || matches!(
                    t.payload(),
                    s::UNDERSCORE | s::FOR | s::IMPL | s::FN | s::UNSAFE | s::EXTERN | s::TYPEOF | s::DYN
                )
        }
        _ => false,
    }
}
/// Does an expression that starts like this end with its block, where a statement may start?
fn blocklike(t: u32) -> bool {
    matches!(t.kind(), k::LC | k::LIFE)
        || t.kind() == k::KW
            && matches!(t.payload(), s::UNSAFE | s::IF | s::MATCH | s::LOOP | s::WHILE | s::FOR | s::TRY)
}

/// Finds where a fragment ends. It looks at each token outside brackets once and builds nothing: what is in brackets is
/// checked when the expansion is parsed.
struct Skim<'g, const DEEP: bool> {
    g: &'g G,
    half: bool,  // the first `>` of the `>>`, `>=` or `>>=` at the cursor is used up
    eq: bool,    // both of the `>>=` are
    halfo: bool, // same for `<<`
    cmp: bool,   // was the last expression a comparison?
    groups: u32, // that `inside` was called for
    lets: bool,  // a `let` may follow: this is a condition
    cut: bool,   // what is read is cut out by a `cfg`
    /// What is not Rust in the blocks so far, if one goes on behind it.
    broken: Option<Vec<syntax::Broken>>,
}
/// The expressions from `q` to `e`, which commas separate: the arguments of a macro of the library.
pub fn arguments(g: &G, mut q: u32, e: u32) -> Vec<std::ops::Range<u32>> {
    let mut found = vec![];
    while q < e {
        if g.tok(q) == k::COMMA {
            fail(q, "expected expression, found `,`");
        }
        let to = skim(g).frag(fr::EXPR, q);
        if to < e && g.tok(to) != k::COMMA {
            fail(to, "expected token: `,`");
        }
        found.push(q..to);
        q = to + 1;
    }
    found
}
fn skim(g: &G) -> Skim<'_, false> {
    Skim {
        g,
        half: false,
        eq: false,
        halfo: false,
        cmp: false,
        groups: 0,
        lets: false,
        cut: false,
        broken: None,
    }
}
impl<const DEEP: bool> Skim<'_, DEEP> {
    #[inline]
    /// What of the token at the cursor is used up, for a captured range.
    fn used(&self) -> u32 {
        if self.eq {
            HALF | BOTH
        } else if self.half {
            HALF
        } else {
            0
        }
    }
    fn t(&self, q: u32) -> u32 {
        let t = self.g.tok(q);
        if t == k::SHR && self.half {
            k::GT
        } else if t == k::SHL && self.halfo {
            k::LT
        } else if self.half && matches!(t, k::GE | k::SHREQ) {
            if t == k::GE || self.eq {
                k::EQ
            } else {
                k::GE
            }
        } else {
            t
        }
    }
    fn group(&self, q: u32) -> u32 {
        q + self.g.tok(q).payload() + 1
    }
    /// The same; `DEEP`: looks into it.
    #[inline]
    fn within(&mut self, q: u32, what: In) -> u32 {
        if DEEP {
            self.inside(q, what);
        }
        self.group(q)
    }
    /// Behind the token `t` at `q`; a literal has its suffix with it.
    #[inline]
    fn behind(&self, q: u32, t: u32) -> u32 {
        q + self.g.glued(q, t).tokens
            + (matches!(t.kind(), k::CHAR | k::BYTE | k::STR | k::BSTR) && self.g.tok(q + 1) == odd::SUFFIX) as u32
    }
    /// Kind of the fragment whose `NTO` is at `q`.
    fn nt(&self, q: u32) -> u32 {
        self.g.tok(q + self.g.tok(q).payload()).payload()
    }
    fn want(&self, q: u32, t: u32, what: &str) -> u32 {
        if self.t(q) != t {
            fail(q, format!("expected {what}"));
        }
        q + 1
    }
    fn body(&mut self, q: u32) -> u32 {
        if self.t(q).kind() != k::LC && !(self.t(q).kind() == k::NTO && self.nt(q) == fr::BLOCK) {
            if DEEP {
                let end = begins_expr(self.t(q)).then(|| guard(|| self.expr(q, false)).ok()).flatten();
                crate::follow::no_block(self.g, q, end).raise();
            }
            fail(q, "expected `{`");
        }
        self.within(q, In::Block)
    }
    fn is(&self, q: u32, s: u32) -> bool {
        self.t(q) == kw(s)
    }
    /// The `! (..)` behind a path that names a macro.
    fn call(&self, q: u32) -> u32 {
        if self.g.tok(q - 1).kind() == k::MACID && matches!(self.t(q + 1).kind(), k::LP | k::LB | k::LC) {
            self.group(q + 1)
        } else {
            q
        }
    }

    fn expr(&mut self, mut q: u32, ns: bool) -> u32 {
        let mut cmp = false;
        // May a `let` stand here, and in this condition at all?
        let chain = DEEP && std::mem::take(&mut self.lets);
        let mut lets = chain;
        loop {
            let from = q;
            loop {
                match self.t(q).kind() {
                    k::MINUS | k::BANG | k::STAR => q += 1,
                    k::AND | k::ANDAND => {
                        q += 1;
                        if self.is(q, s::MUT) {
                            q += 1;
                        } else if self.t(q).kind() == k::IDENT && (self.is(q + 1, s::MUT) || self.is(q + 1, s::CONST)) {
                            q += 2; // `raw`
                        }
                    }
                    k::HASH if self.t(q + 1).kind() == k::LB => q = self.group(q + 1),
                    _ => break,
                }
            }
            if matches!(self.t(q), k::DOT2 | k::DOT2EQ) {
                q += 1;
                if !begins_expr(self.t(q)) || ns && self.t(q).kind() == k::LC {
                    return q;
                }
                continue;
            }
            if DEEP && self.is(q, s::LET) {
                if !lets || q != from {
                    self.wrong(q, "expression");
                }
                self.lets = true;
            }
            q = self.operand(q, ns);
            loop {
                match self.t(q).kind() {
                    k::DOT => {
                        q += 1;
                        if DEEP && self.t(q).kind() == k::KW {
                            self.after_dot(q);
                        }
                        if !matches!(self.t(q).kind(), k::IDENT | k::INT | k::INTBIG | k::FLOAT)
                            && !self.is(q, s::AWAIT)
                            && !self.is(q, s::YIELD)
                            && !(DEEP && path_kw(self.t(q)))
                        {
                            fail(q, format!("unexpected token: {}", crate::wording::token(self.g, q)));
                        }
                        q += 1 + (self.t(q).kind() == k::FLOAT && self.t(q + 1).kind() == k::INT) as u32;
                        if self.t(q) == k::PATH {
                            q = self.args(q + 1);
                        }
                    }
                    k::LP => q = self.within(q, In::Exprs),
                    k::LB => q = self.within(q, In::Index),
                    k::ODD if self.t(q) == odd::QUEST => q += 1,
                    k::KW if self.is(q, s::AS) => q = self.ty(q + 1, false),
                    _ => break,
                }
            }
            match self.t(q).kind() {
                k::DOT2 | k::DOT2EQ => {
                    q += 1;
                    if !begins_expr(self.t(q)) || ns && self.t(q).kind() == k::LC {
                        return q;
                    }
                }
                t @ k::EQ..=k::OROR => {
                    lets = chain && t == k::ANDAND;
                    if (k::EQEQ..=k::GE).contains(&t) {
                        if cmp {
                            fail(q, "comparison operators cannot be chained");
                        }
                        cmp = true;
                    } else if t < k::STAR || t >= k::ANDAND {
                        cmp = false;
                    }
                    q += 1;
                }
                _ => {
                    self.cmp = cmp;
                    return q;
                }
            }
        }
    }
    /// The end of `if`, `match`, a loop or a block.
    fn at_block(&self, q: u32) -> bool {
        blocklike(self.t(q)) || self.is(q, s::CONST) && self.t(q + 1).kind() == k::LC
    }
    fn block_like(&mut self, mut q: u32) -> u32 {
        let t = self.t(q);
        if t.kind() == k::LIFE {
            q = self.want(q + 1, k::COLON, "`:`");
            if !blocklike(self.t(q)) {
                fail(q, "expected `while`, `for`, `loop` or `{` after a label");
            }
            return self.block_like(q);
        }
        if t.kind() == k::LC {
            return self.within(q, In::Block);
        }
        match t.payload() {
            s::IF => loop {
                let head = q;
                self.lets = true;
                q = self.expr(q + 1, true);
                if DEEP && self.t(q).kind() != k::LC && self.g.tok(q - 1).kind() == k::RC {
                    fail(head, "this `if` expression is missing a block after the condition");
                }
                q = match guard(|| self.body(q)) {
                    Err(e) if e.tok == q && DEEP => crate::follow::of_condition(e, head, q).raise(),
                    Err(e) => e.raise(),
                    Ok(end) => end,
                };
                if !self.is(q, s::ELSE) {
                    return q;
                }
                q += 1;
                if !self.is(q, s::IF) {
                    return self.body(q);
                }
            },
            s::MATCH => {
                let head = q;
                q = self.expr(q + 1, true);
                if self.t(q).kind() == k::LC {
                    self.within(q, In::Arms)
                } else if DEEP {
                    crate::follow::missing(self.g, q, Ended::Value, &["`{`"])
                        .beside(head, Extent::Token, "while parsing this `match` expression")
                        .raise()
                } else {
                    self.body(q)
                }
            }
            s::WHILE => {
                let head = q;
                self.lets = true;
                q = self.expr(q + 1, true);
                match guard(|| self.body(q)) {
                    Err(e) if e.tok == q && DEEP => e
                        .beside(head, Extent::Token, "while parsing the body of this `while` expression")
                        .beside(head + 1, Extent::UpTo(q), "this `while` condition successfully parsed")
                        .raise(),
                    Err(e) => e.raise(),
                    Ok(end) => end,
                }
            }
            s::FOR => {
                if DEEP {
                    self.strange_for(q);
                }
                q = self.pat(q + 1, true);
                q = self.want(q, kw(s::IN), "`in`");
                if DEEP && self.t(q).kind() == k::LC && self.t(self.group(q)).kind() != k::LC {
                    fail(q - 1, "missing expression to iterate on in `for` loop");
                }
                q = self.expr(q, true);
                self.body(q)
            }
            // `unsafe`, `const`
            word if word != s::LOOP || !DEEP || self.t(q + 1).kind() == k::LC => self.body(q + 1),
            _ => guard(|| self.body(q + 1))
                .unwrap_or_else(|e| e.beside(q, Extent::Token, "while parsing this `loop` expression").raise()),
        }
    }
    fn operand(&mut self, mut q: u32, ns: bool) -> u32 {
        let t = self.t(q);
        if DEEP {
            self.strange_operand(q);
        }
        match t.kind() {
            k::INT..=k::BSTR => q + 1,
            k::LP => self.within(q, In::Exprs),
            k::LB => self.within(q, In::Array),
            k::LC | k::LIFE => self.block_like(q),
            k::OR | k::OROR => self.closure(q, ns),
            k::NTO if matches!(self.nt(q), fr::EXPR | fr::EXPR21 | fr::LITERAL | fr::BLOCK | fr::PATH) => self.group(q),
            k::IDENT if t == GENI && self.g.gen_at(q) => self.body(q + 1 + self.is(q + 1, s::MOVE) as u32),
            k::IDENT | k::MACID | k::PATH | k::LT | k::SHL => self.path_expr(q, ns),
            k::KW => match t.payload() {
                s::TRUE | s::FALSE | s::UNDERSCORE => q + 1,
                s::SELF | s::SELFTY | s::SUPER | s::CRATE | s::NPRE.. => self.path_expr(q, ns),
                s::IF | s::MATCH | s::WHILE | s::FOR | s::LOOP | s::UNSAFE => self.block_like(q),
                s::TRY if self.t(q + 1).kind() == k::LC => self.block_like(q),
                s::MOVE => self.closure(q + 1, ns),
                s::STATIC => self.closure(q + 1 + self.is(q + 1, s::MOVE) as u32, ns),
                s::YIELD => {
                    if begins_expr(self.t(q + 1)) && !(ns && self.t(q + 1).kind() == k::LC) {
                        self.expr(q + 1, ns)
                    } else {
                        q + 1
                    }
                }
                s::ASYNC | s::CONST => {
                    q += 1;
                    if t == kw(s::ASYNC) && self.t(q) == GENI {
                        q += 1;
                    }
                    if self.is(q, s::MOVE) {
                        q += 1;
                    }
                    if matches!(self.t(q), k::OR | k::OROR) {
                        self.closure(q, ns)
                    } else {
                        self.body(q)
                    }
                }
                // `do yeet x`: only macros ever see it.
                s::DO if self.t(q + 1).kind() == k::IDENT && self.g.name(self.t(q + 1).payload()) == "yeet" => {
                    if begins_expr(self.t(q + 2)) {
                        self.expr(q + 2, ns)
                    } else {
                        q + 2
                    }
                }
                s::RETURN | s::BREAK => {
                    q += 1;
                    if t == kw(s::BREAK) && self.t(q).kind() == k::LIFE && self.t(q + 1) != k::COLON {
                        q += 1;
                    }
                    if begins_expr(self.t(q)) && !(ns && t == kw(s::BREAK) && self.t(q).kind() == k::LC) {
                        self.expr(q, false)
                    } else {
                        q
                    }
                }
                s::CONTINUE => q + 1 + (self.t(q + 1).kind() == k::LIFE) as u32,
                s::LET => {
                    let chain = std::mem::take(&mut self.lets);
                    q = self.pat(q + 1, true);
                    q = if self.eats_eq(q) {
                        q + 1
                    } else {
                        self.want(q, k::EQ, "`=`")
                    };
                    if DEEP && self.is(q, s::LET) {
                        self.wrong(q, "expression");
                    }
                    self.lets = chain;
                    self.expr(q, ns)
                }
                _ => fail(q, "expected expression"),
            },
            _ => fail(q, "expected expression"),
        }
    }
    fn path_expr(&mut self, q: u32, ns: bool) -> u32 {
        let from = q;
        let q = self.path(q, false);
        let r = self.call(q);
        if DEEP && r != q && matches!(self.t(from), k::LT | k::SHL) {
            fail(from, "macros cannot use qualified paths");
        }
        if r == q && !ns && self.t(q).kind() == k::LC {
            self.within(q, In::Fields)
        } else {
            r
        }
    }
    fn closure(&mut self, mut q: u32, ns: bool) -> u32 {
        if self.t(q) == k::OROR {
            q += 1;
        } else {
            q = self.want(q, k::OR, "`|`");
            let mut first = true;
            while self.t(q) != k::OR {
                if first {
                    first = false;
                } else if self.t(q) == k::OROR {
                    q += 1;
                }
                if DEEP {
                    q = self.attrs(q);
                }
                q = self.pat(q, false);
                let has_type = self.t(q) == k::COLON;
                if has_type {
                    q = self.ty(q + 1, false);
                }
                if DEEP && !matches!(self.t(q), k::OR | k::OROR | k::COMMA) {
                    crate::follow::after_closure_parameter(self.g, q, has_type).raise();
                }
                if !matches!(self.t(q), k::OR | k::OROR) {
                    q = self.want(q, k::COMMA, "`,` or `|`");
                }
            }
            q += 1;
        }
        if self.t(q) == k::ARROW {
            q = self.ty(q + 1, true);
            return self.body(q);
        }
        self.expr(q, ns)
    }
    /// `ty`: generic arguments need no `::`.
    fn path(&mut self, mut q: u32, ty: bool) -> u32 {
        if matches!(self.t(q), k::LT | k::SHL) {
            q = self.lt(q);
            q = self.ty(q, true);
            if self.is(q, s::AS) {
                q = self.path(q + 1, true);
            }
            q = self.gt(q);
            q = self.want(q, k::PATH, "`::`");
        } else if self.t(q) == k::PATH {
            q += 1;
        }
        loop {
            let t = self.t(q);
            if t.kind() == k::NTO && matches!(self.nt(q), fr::PATH | fr::TY) {
                return self.group(q);
            }
            if !matches!(t.kind(), k::IDENT | k::MACID) && !path_kw(t) {
                fail(q, "expected identifier");
            }
            q += 1;
            if ty && matches!(self.t(q), k::LT | k::SHL) {
                q = self.args(q);
            } else if ty && self.t(q).kind() == k::LP {
                q = self.within(q, In::FnTypes);
                if self.t(q) == k::ARROW {
                    q = self.ty(q + 1, false);
                }
            } else if self.t(q) == k::PATH && matches!(self.t(q + 1), k::LT | k::SHL) {
                q = self.args(q + 1);
            } else if self.t(q) == k::PATH && self.t(q + 1).kind() == k::LP {
                q = self.within(q + 1, In::FnTypes);
                if self.t(q) == k::ARROW {
                    q = self.ty(q + 1, false);
                }
            }
            if self.t(q) != k::PATH {
                return q;
            }
            q += 1;
        }
    }
    fn lt(&mut self, q: u32) -> u32 {
        match self.g.tok(q) {
            k::LT => q + 1,
            k::SHL => {
                self.halfo = !self.halfo;
                q + !self.halfo as u32
            }
            _ => fail(q, "expected `<`"),
        }
    }
    fn gt(&mut self, q: u32) -> u32 {
        match self.g.tok(q) {
            k::GT => q + 1,
            k::SHR => {
                self.half = !self.half;
                q + !self.half as u32
            }
            k::GE if !self.half => {
                self.half = true;
                q
            }
            k::SHREQ if !self.eq => {
                self.eq = self.half;
                self.half = true;
                q
            }
            _ => fail(q, "expected `>`"),
        }
    }
    /// Is there a `=`? Then it is used up.
    fn eats_eq(&mut self, q: u32) -> bool {
        let r = self.t(q) == k::EQ;
        if r {
            (self.half, self.eq) = (false, false);
        }
        r
    }
    fn args(&mut self, mut q: u32) -> u32 {
        q = self.lt(q);
        while !matches!(self.t(q), k::GT | k::SHR | k::GE | k::SHREQ) {
            let t = self.t(q);
            q = match t.kind() {
                k::LIFE => {
                    self.life(q);
                    q + 1
                }
                k::INT..=k::BSTR => q + 1,
                k::MINUS => q + 2,
                k::LC => self.within(q, In::Block),
                k::KW if literal(t) => q + 1,
                k::NTO if matches!(self.nt(q), fr::LITERAL | fr::EXPR | fr::EXPR21 | fr::BLOCK) => self.group(q),
                k::IDENT if self.t(q + 1) == k::EQ => {
                    if DEEP {
                        self.const_arg_or_type(q + 2)
                    } else {
                        self.ty(q + 2, false)
                    }
                }
                k::IDENT if self.t(q + 1) == k::COLON => self.bounds(q + 2),
                _ if DEEP => self.deep_arg(q),
                _ => self.ty(q, false),
            };
            // `Box<Trait + Send>` without `dyn`
            if self.t(q) == k::PLUS {
                q = self.bounds(q + 1);
            }
            if self.t(q) == k::COMMA {
                q += 1;
            } else if !matches!(self.t(q), k::GT | k::SHR | k::GE | k::SHREQ) {
                fail(q, "expected `,` or `>`");
            }
        }
        self.gt(q)
    }
    fn bounds(&mut self, mut q: u32) -> u32 {
        loop {
            if DEEP && self.t(q).kind() != k::LIFE {
                q = self.deep_bound(q);
                if self.t(q) != k::PLUS {
                    return q;
                }
                q += 1;
                if !self.bound(q) && !self.modifier(q) {
                    return q;
                }
                continue;
            }
            if self.t(q) == odd::QUEST {
                q += 1;
            }
            q = match self.t(q).kind() {
                k::LIFE => {
                    self.life(q);
                    q + 1
                }
                k::LP => self.group(q),
                _ => {
                    let p = self.binder(q);
                    self.path(p, true)
                }
            };
            if self.t(q) != k::PLUS {
                return q;
            }
            q += 1;
            if !self.bound(q) && !(DEEP && self.modifier(q)) {
                return q;
            }
        }
    }
    /// May a bound start here?
    fn bound(&self, q: u32) -> bool {
        let t = self.t(q);
        matches!(t.kind(), k::LIFE | k::LP | k::IDENT | k::MACID | k::PATH | k::LT | k::SHL)
            || t.kind() == k::NTO && !matches!(self.nt(q), fr::TY | fr::EXPR)
            || t == odd::QUEST
            || path_kw(t)
            || t == kw(s::FOR)
    }
    /// Skips `for<..>`.
    fn binder(&mut self, q: u32) -> u32 {
        if DEEP && self.is(q, s::FOR) {
            self.params(q + 1)
        } else if self.is(q, s::FOR) {
            self.args(q + 1)
        } else {
            q
        }
    }
    /// `plus`: `A + B` is allowed.
    fn ty(&mut self, mut q: u32, plus: bool) -> u32 {
        let t = self.t(q);
        if DEEP {
            self.strange_type(q);
            if t.kind() == k::LIFE {
                return self.bounds(q);
            }
        }
        match t.kind() {
            k::AND | k::ANDAND => {
                q += 1;
                if self.t(q).kind() == k::LIFE {
                    self.life(q);
                    q += 1;
                }
                if self.is(q, s::MUT) {
                    q += 1;
                }
                self.ty(q, false)
            }
            k::STAR => {
                if !self.is(q + 1, s::CONST) && !self.is(q + 1, s::MUT) {
                    fail(q + 1, "expected `mut` or `const` keyword in raw pointer type");
                }
                self.ty(q + 2, false)
            }
            k::LP => self.within(q, In::Types),
            k::LB => self.within(q, In::ArrayType),
            k::BANG => q + 1,
            k::NTO if matches!(self.nt(q), fr::TY | fr::PATH) => self.group(q),
            k::KW if t == kw(s::UNDERSCORE) => q + 1,
            k::KW if t == kw(s::DYN) || t == kw(s::IMPL) => {
                // Modifiers of bounds are a part of the type, though they are not stable.
                let m = self.t(q + 1);
                if !DEEP
                    && (m == kw(s::ASYNC) || m == kw(s::CONST) || m.kind() == k::LB && self.t(q + 2) == kw(s::CONST))
                    && self.g.edition_of(q) != "2015"
                    && !self.g.feature(if m == kw(s::ASYNC) {
                        "async_trait_bounds"
                    } else {
                        "const_trait_impl"
                    })
                {
                    fail(
                        q + 1,
                        format!("`{}` trait bounds are unstable", if m == kw(s::ASYNC) { "async" } else { "const" }),
                    );
                }
                if DEEP {
                    return self.bounds(q + 1);
                }
                let at = q
                    + 1
                    + if m.kind() == k::LB && self.t(q + 2) == kw(s::CONST) {
                        m.payload() + 1
                    } else {
                        matches!(m, x if x == kw(s::ASYNC) || x == kw(s::CONST)) as u32
                    };
                if self.bound(at) {
                    self.bounds(at)
                } else {
                    q + 1
                }
            }
            k::ODD if t == odd::QUEST => self.bounds(q),
            k::KW if matches!(t.payload(), s::FN | s::UNSAFE | s::EXTERN | s::FOR) => {
                q = self.binder(q);
                if self.is(q, s::UNSAFE) {
                    q += 1;
                }
                if self.is(q, s::EXTERN) {
                    q += 1;
                    if self.t(q).kind() == k::STR {
                        q += 1;
                    }
                }
                if !self.is(q, s::FN) {
                    return self.bounds(q);
                }
                if self.t(q + 1).kind() != k::LP {
                    fail(q + 1, "expected `(`");
                }
                q = self.within(q + 1, In::FnTypes);
                if self.t(q) == k::ARROW {
                    self.ty(q + 1, false)
                } else {
                    q
                }
            }
            k::IDENT | k::MACID | k::PATH | k::LT | k::SHL | k::KW => {
                q = self.path(q, true);
                q = self.call(q);
                if !plus || self.t(q) != k::PLUS {
                    q
                } else if self.bound(q + 1) {
                    self.bounds(q + 1)
                } else {
                    q + 1
                }
            }
            _ => fail(q, "expected type"),
        }
    }
    /// `alt`: with alternatives.
    fn pat(&mut self, mut q: u32, alt: bool) -> u32 {
        if alt && self.t(q) == k::OR {
            q += 1;
        }
        loop {
            q = self.pat1(q);
            if !alt || self.t(q) != k::OR {
                return q;
            }
            q += 1;
            if DEEP
                && (matches!(self.t(q).kind(), k::FATARROW | k::EQ | k::COLON | k::COMMA | k::SEMI)
                    || closes(self.t(q))
                    || self.is(q, s::IF))
            {
                fail(q - 1, "a trailing `|` is not allowed in an or-pattern");
            }
        }
    }
    fn pat1(&mut self, mut q: u32) -> u32 {
        let from = q;
        let t = self.t(q);
        if DEEP {
            self.strange_pattern(q);
        }
        match t.kind() {
            k::KW if t == kw(s::UNDERSCORE) => {
                if DEEP && self.t(q + 1) == k::AT {
                    fail(from, "pattern on wrong side of `@`");
                }
                return q + 1;
            }
            k::AND | k::ANDAND => {
                q += 1;
                if self.is(q, s::MUT) {
                    q += 1;
                }
                let e = self.pat1(q);
                if DEEP {
                    self.no_range(q, e);
                }
                return e;
            }
            k::LP | k::LB => return self.within(q, In::Pats),
            k::KW if t == kw(s::REF) || t == kw(s::MUT) => {
                q += 1;
                if t == kw(s::REF) && self.is(q, s::MUT) {
                    q += 1;
                }
                if self.t(q).kind() != k::IDENT && !self.is(q, s::SELF) {
                    fail(q, "expected identifier");
                }
                return if self.t(q + 1) == k::AT {
                    self.pat1(q + 2)
                } else {
                    q + 1
                };
            }
            k::IDENT if self.t(q + 1) == k::AT => return self.pat1(q + 2),
            k::DOT2 | k::DOT2EQ => {
                let three = self.t(q + 1) == half::DOT;
                if DEEP && three && !self.bound_starts(q + 2) {
                    crate::follow::three_dots(q).raise();
                }
                q += 1 + three as u32;
                return if self.bound_starts(q) { self.range_end(q) } else { q };
            }
            k::NTO if matches!(self.nt(q), fr::PAT | fr::PATP) => return self.group(q),
            _ => q = self.range_end(q),
        }
        if matches!(self.t(q).kind(), k::LP | k::LC)
            && !literal(self.g.tok(q - 1))
            && (self.g.tok(q - 1).kind() != k::NTC && !closes(self.g.tok(q - 1))
                || self.t(from).kind() == k::NTO && self.nt(from) == fr::PATH)
        {
            return self.within(
                q,
                if self.t(q).kind() == k::LP {
                    In::Pats
                } else {
                    In::FieldPats
                },
            );
        }
        if matches!(self.t(q), k::DOT2 | k::DOT2EQ) {
            q += 1 + (self.t(q) == k::DOT2 && self.t(q + 1) == half::DOT) as u32;
            if self.bound_starts(q) {
                return self.range_end(q);
            }
        }
        q
    }
    fn bound_starts(&self, q: u32) -> bool {
        let t = self.t(q);
        literal(t)
            || path_kw(t)
            || matches!(t.kind(), k::MINUS | k::IDENT | k::MACID | k::PATH | k::LT | k::SHL | k::NTO)
    }
    fn range_end(&mut self, q: u32) -> u32 {
        let t = self.t(q);
        if literal(t) {
            return q + 1;
        }
        match t.kind() {
            k::MINUS if literal(self.t(q + 1)) || self.t(q + 1).kind() == k::NTO => self.range_end(q + 1),
            k::NTO if matches!(self.nt(q), fr::EXPR | fr::EXPR21 | fr::LITERAL | fr::PATH) => self.group(q),
            k::IDENT | k::MACID | k::PATH | k::LT | k::SHL | k::KW if t.kind() != k::KW || path_kw(t) => {
                let q = self.path(q, false);
                self.call(q)
            }
            // Any other could be meant as a name.
            k::KW if t != kw(s::IN) => fail(q, "expected identifier"),
            _ => fail(q, "expected pattern"),
        }
    }
    fn attrs(&mut self, mut q: u32) -> u32 {
        while self.t(q) == k::HASH && self.t(q + 1).kind() == k::LB {
            if DEEP {
                self.attribute(q + 1);
            }
            q = self.group(q + 1);
        }
        if DEEP && self.t(q) == k::HASH && self.t(q + 1).kind() != k::BANG {
            fail(q + 1, "expected `[`");
        }
        q
    }
    fn vis(&self, q: u32) -> u32 {
        if self.t(q).kind() == k::NTO && self.nt(q) == fr::VIS {
            return self.group(q);
        }
        if !self.is(q, s::PUB) {
            return q;
        }
        if self.t(q + 1).kind() == k::LP
            && (self.is(q + 2, s::IN)
                || (self.is(q + 2, s::CRATE)
                    || dollar(self.t(q + 2))
                    || self.is(q + 2, s::SELF)
                    || self.is(q + 2, s::SUPER))
                    && self.t(q + 3) == k::RP)
        {
            self.group(q + 1)
        } else {
            q + 1
        }
    }
    /// The end of the item at `q`, or `None` if there is none.
    fn item(&mut self, q: u32) -> Option<u32> {
        if self.t(q).kind() == k::NTO && self.nt(q) == fr::ITEM {
            return Some(self.group(q));
        }
        let mut q = self.attrs(q);
        if self.t(q).kind() == k::NTO && self.nt(q) == fr::ITEM {
            return Some(self.group(q));
        }
        q = self.vis(q);
        let t = self.t(q);
        let u = self.t(q + 1);
        match t.kind() {
            k::MACID | k::IDENT | k::KW if (t.kind() != k::KW || path_kw(t)) && !(t == UNI && u.kind() == k::IDENT) => {
                if t.kind() != k::MACID && u != k::PATH {
                    return None;
                }
                q = self.path(q, false);
                if self.g.tok(q - 1).kind() != k::MACID {
                    return None;
                }
                q += 1;
                if self.t(q).kind() == k::IDENT {
                    q += 1;
                }
                if !opens(self.t(q)) {
                    fail(q, "expected one of `(`, `[`, or `{`");
                }
                let b = self.t(q).kind() == k::LC;
                q = self.group(q);
                Some(if b { q } else { self.want(q, k::SEMI, "`;`") })
            }
            k::KW | k::IDENT => {
                match t.payload() {
                    s::STATIC if u == k::OR || u == k::OROR || u == kw(s::MOVE) => return None,
                    s::UNION
                    | s::FN
                    | s::STRUCT
                    | s::ENUM
                    | s::MOD
                    | s::USE
                    | s::STATIC
                    | s::TYPE
                    | s::TRAIT
                    | s::IMPL
                    | s::EXTERN => {}
                    s::MACRO if u.kind() == k::IDENT => {}
                    s::UNSAFE if u.kind() != k::LC => {}
                    s::ASYNC if u == kw(s::FN) || u == kw(s::UNSAFE) || u == GENI && self.g.gen_at(q + 1) => {}
                    s::GEN if self.g.gen_at(q) && u.kind() == k::KW => {}
                    s::CONST if u.kind() != k::LC => {}
                    _ => return None,
                }
                // Braces after a `<` are arguments.
                let mut d = 0;
                // A const, static, type, use or struct ends with `;`, the others (and structs too) with a block.
                let semi = matches!(t.payload(), s::USE | s::STATIC | s::TYPE)
                    || t == kw(s::CONST)
                        && !matches!(u, x if x == kw(s::FN) || x == kw(s::UNSAFE) || x == kw(s::EXTERN)
                            || x == kw(s::TRAIT) || x == kw(s::IMPL) || x == tok(k::IDENT, s::AUTO));
                loop {
                    match self.t(q).kind() {
                        k::SEMI => return Some(q + 1),
                        k::LC if !semi && d <= 0 => return Some(self.group(q)),
                        k::NTO if !semi && d <= 0 && self.nt(q) == fr::BLOCK => return Some(self.group(q)),
                        k::LT => {
                            d += 1;
                            q += 1
                        }
                        k::SHL => {
                            d += 2;
                            q += 1
                        }
                        k::GT => {
                            d -= 1;
                            q += 1
                        }
                        k::GE if d > 0 => {
                            d -= 1;
                            q += 1
                        }
                        k::SHREQ if d > 0 => {
                            d -= 2;
                            q += 1
                        }
                        k::SHR => {
                            d -= 2;
                            q += 1
                        }
                        k::LP | k::LB | k::LC | k::NTO => q = self.group(q),
                        k::EOF | k::RP | k::RB | k::RC => fail(q, "unexpected end of an item"),
                        _ => q += 1,
                    }
                }
            }
            _ => None,
        }
    }
    /// Without the `;` that follows, unless the statement is an item.
    fn stmt(&mut self, q: u32) -> u32 {
        if self.t(q).kind() == k::NTO && self.nt(q) == fr::STMT {
            return self.group(q);
        }
        if self.t(q) == k::SEMI {
            return q + 1;
        } // an empty one
        let q = self.attrs(q);
        let q = q + (self.is(q, s::SUPER) && self.is(q + 1, s::LET)) as u32;
        if self.is(q, s::LET) {
            let mut q = self.pat(q + 1, true);
            if self.t(q) == k::COLON {
                q = self.ty(q + 1, true);
            }
            if self.eats_eq(q) {
                q = self.expr(q + 1, false);
                if self.is(q, s::ELSE) {
                    q = self.body(q + 1);
                }
            }
            return q;
        }
        if !matches!(self.t(q).kind(), k::IDENT | k::MACID) && !path_kw(self.t(q))
            || self.t(q) == UNI && self.t(q + 1).kind() == k::IDENT
            || self.g.tok(q) == tok(k::MACID, s::MACRO_RULES)
        {
            if let Some(q) = self.item(q) {
                return q;
            }
        }
        if self.g.tok(q).kind() == k::MACID && self.t(q + 1) == k::BANG && self.t(q + 2).kind() == k::LC {
            let e = self.group(q + 2);
            if self.t(e) != k::DOT && self.t(e) != odd::QUEST {
                return e;
            }
        }
        if self.at_block(q) {
            let e = self.block_like(q);
            if self.t(e) != k::DOT && self.t(e) != odd::QUEST {
                return e;
            }
        }
        self.expr(q, false)
    }
    fn meta(&mut self, q: u32) -> u32 {
        if self.t(q).kind() == k::NTO && self.nt(q) == fr::META {
            return self.group(q);
        }
        if self.is(q, s::UNSAFE) && self.t(q + 1).kind() == k::LP {
            return self.group(q + 1);
        }
        let a = q;
        let q = self.path(q, false);
        if (a..q).any(|q| matches!(self.g.tok(q), k::LT | k::SHL)) {
            fail(a, "unexpected generic arguments in path");
        }
        match self.t(q).kind() {
            k::LP | k::LB | k::LC => self.group(q),
            k::EQ => self.expr(q + 1, false),
            _ => q,
        }
    }
    /// Is this token one that a fragment of this kind may start with? If so and there is none, that is an error, not a
    /// mismatch.
    fn starts(&self, kind: u32, q: u32) -> bool {
        let t = self.t(q);
        if t.kind() == k::NTO {
            return self.fits(kind, q) != b'n';
        }
        match kind {
            fr::BLOCK => t.kind() == k::LC,
            fr::EXPR => (begins_expr(t) || t == kw(s::UNDERSCORE)) && t != kw(s::LET),
            fr::EXPR21 => begins_expr(t) && t != kw(s::LET) && t != kw(s::CONST),
            fr::IDENT => matches!(t.kind(), k::IDENT | k::MACID) || t.kind() == k::KW && t != kw(s::UNDERSCORE),
            fr::LIFETIME => t.kind() == k::LIFE,
            fr::LITERAL => literal(t) || t == k::MINUS,
            fr::PAT | fr::PATP => {
                literal(t)
                    || matches!(
                        t.kind(),
                        k::IDENT
                            | k::MACID
                            | k::KW
                            | k::LP
                            | k::LB
                            | k::AND
                            | k::ANDAND
                            | k::MINUS
                            | k::DOT2
                            | k::DOT2EQ
                            | k::PATH
                            | k::LT
                            | k::SHL
                    )
                    || t == k::OR && kind == fr::PAT
            }
            fr::PATH | fr::META => matches!(t.kind(), k::IDENT | k::MACID | k::KW | k::PATH),
            fr::TY => begins_type(t),
            fr::VIS => matches!(t.kind(), k::COMMA | k::KW) || begins_type(t),
            _ => t != k::EOF && !closes(t),
        }
    }
    fn fits(&self, kind: u32, q: u32) -> u8 {
        let nt = self.nt(q);
        let r = FITS[nt as usize][kind as usize];
        if r != b'?' {
            return r;
        }
        let (a, e) = (self.g.tok(q + 1), q + self.g.tok(q).payload());
        if kind == fr::LITERAL {
            return if literal(a) && q + 2 == e || a == k::MINUS && literal(self.g.tok(q + 2)) && q + 3 == e {
                b'y'
            } else {
                b'n'
            };
        }
        if (matches!(a.kind(), k::IDENT | k::PATH) || path_kw(a))
            && (kind == fr::PATH || !(q + 1..e).any(|q| matches!(self.g.tok(q), k::LT | k::SHL)))
        {
            b'y'
        } else {
            b'e'
        }
    }
    /// The end of the fragment at `q`, for which `starts` holds.
    fn frag(&mut self, kind: u32, q: u32) -> u32 {
        let t = self.t(q);
        if t.kind() == k::NTO && self.fits(kind, q) == b'e' {
            fail(q, format!("expected {}, found a matched fragment", self.g.frag_name(kind)));
        }
        match kind {
            fr::TT => {
                if opens(t) {
                    self.group(q)
                } else {
                    self.behind(q, t)
                }
            }
            fr::EXPR | fr::EXPR21 => {
                if (k::IDENT..=k::BSTR).contains(&t.kind())
                    && t.kind() != k::KW
                    && matches!(self.t(q + 1).kind(), k::COMMA | k::SEMI | k::RP | k::RB | k::RC | k::FATARROW)
                {
                    q + 1
                } else {
                    self.expr(q, false)
                }
            }
            fr::IDENT | fr::LIFETIME => q + 1,
            fr::BLOCK => self.group(q),
            fr::LITERAL => {
                if t.kind() == k::NTO {
                    return self.group(q);
                }
                let q = q + (t == k::MINUS) as u32;
                if !literal(self.t(q)) {
                    fail(q, "unexpected token: expected a literal");
                }
                self.behind(q, self.t(q))
            }
            fr::PAT => self.pat(q, true),
            fr::PATP => self.pat(q, false),
            fr::PATH => self.path(q, true),
            fr::META => self.meta(q),
            fr::STMT => {
                if t.kind() == k::NTO && self.nt(q) == fr::ITEM {
                    self.group(q)
                } else {
                    self.stmt(q)
                }
            }
            fr::ITEM => self.item(q).unwrap_or_else(|| fail(q, "expected an item keyword")),
            fr::TY => self.ty(q, true),
            _ => self.vis(q),
        }
    }
}

impl G {
    /// An `expr` of a program before 2024 is what `expr_2021` is later.
    pub fn frag_name(&self, kind: u32) -> &'static str {
        let k = if kind == fr::EXPR21 && self.crates.last().is_some_and(|c| c.edition.as_str() < "2024") {
            fr::EXPR
        } else {
            kind
        };
        PRE[(s::FR_BLOCK + k) as usize]
    }
    /// Is the expression `q..e`, a fragment, one that needs no `;` as a statement: a block, an `if` and so on?
    #[cold]
    pub fn is_block(&self, mut q: u32, mut e: u32) -> bool {
        while self.tok(q).kind() == k::NTO && q + self.tok(q).payload() + 1 == e {
            (q, e) = (q + 1, e - 1);
        }
        let mut x = skim(self);
        x.at_block(q) && x.block_like(q) == e
    }
    /// The end of the statement at `q`, without its `;`.
    pub fn stmt_end(&self, q: u32) -> u32 {
        skim(self).stmt(q)
    }
    /// The end of the statement at `q`, which is cut out, with its `;`. Here and in `skip_arm` the block around may end
    /// before `end`.
    pub fn skip_stmt(&self, q: u32, end: u32) -> u32 {
        // `union U {..}` and the like.
        if self.tok(q) == kw(s::PUB)
            || self.tok(q).kind() == k::IDENT
                && (self.tok(q + 1).kind() == k::IDENT
                    || self.tok(q + 1).kind() == k::KW && self.tok(q + 1) != kw(s::AS))
                && !(self.tok(q) == GENI && self.gen_at(q) && !self.gen_fn(q))
        {
            return self.skip_item(q);
        }
        let e = self.stmt_end(q);
        if e >= end || closes(self.tok(e)) {
            return e;
        }
        if self.tok(e) == k::SEMI && self.tok(e - 1) != k::SEMI {
            return e + 1;
        }
        if !matches!(self.tok((q..e).rev().find(|x| self.tok(*x).kind() != k::NTC).unwrap_or(q)) & 63, k::RC | k::SEMI)
        {
            fail(e, "expected `;` or `}`");
        }
        e
    }
    /// The end of the variant at `q`, which is cut out, with its comma.
    pub fn skip_variant(&self, q: u32) -> u32 {
        let mut x = skim(self);
        let mut q = x.vis(q) + 1;
        if opens(x.t(q)) {
            q = x.group(q);
        }
        if x.t(q) == k::EQ {
            q = x.expr(q + 1, false);
        }
        q + (self.tok(q) == k::COMMA) as u32
    }
    /// Without `+`.
    pub fn skip_ty(&self, q: u32) -> u32 {
        skim(self).ty(q, false)
    }
    /// The end of the path of an expression at `q`.
    pub fn skip_path(&self, q: u32) -> u32 {
        skim(self).path(q, false)
    }
    /// The end of `a::b` at `q`, or of another expression without what is behind it.
    pub fn skip_callee(&self, q: u32) -> u32 {
        skim(self).operand(q, false)
    }
    /// The end of the operand at `q`, with what is before it, as `&mut`, and behind it, as `.a(b)?`.
    #[cold]
    pub fn skip_operand(&self, mut q: u32) -> u32 {
        while matches!(self.tok(q).kind(), k::MINUS | k::BANG | k::STAR | k::AND | k::ANDAND) {
            q += 1 + (self.tok(q + 1) == kw(s::MUT)) as u32;
        }
        let mut skim = skim(self);
        q = skim.operand(q, false);
        loop {
            match self.tok(q) {
                k::DOT => {
                    // The two numbers of `a.0.1` are one or three tokens.
                    q += 2;
                    if self.tok(q) == k::PATH {
                        q = skim.args(q + 1);
                    }
                }
                odd::QUEST => q += 1,
                t if matches!(t.kind(), k::LP | k::LB) => q = self.behind_tree(q),
                _ => return q,
            }
        }
    }
    /// The end of the pattern at `q`, without alternatives.
    pub fn skip_pat(&self, q: u32) -> u32 {
        skim(self).pat(q, false)
    }
    pub fn skip_expr(&self, q: u32) -> u32 {
        skim(self).expr(q, false)
    }
    /// The next token, or the one behind the brackets that open at `q`.
    pub fn behind_tree(&self, q: u32) -> u32 {
        q + if opens(self.tok(q)) { self.tok(q).payload() } else { 0 } + 1
    }
    /// The same for a pattern that may have alternatives.
    pub fn skip_alts(&self, q: u32) -> u32 {
        skim(self).pat(q, true)
    }
    /// The end of the match arm at `q`, which is cut out, with its comma.
    pub fn skip_arm(&self, q: u32, end: u32) -> u32 {
        let mut x = skim(self);
        let mut q = x.pat(q, true);
        if x.is(q, s::IF) {
            q = x.expr(q + 1, false);
        }
        q = x.attrs(x.want(q, k::FATARROW, "`=>`"));
        let mut e = q;
        if x.at_block(q) {
            e = x.block_like(q);
        }
        let block = e != q && x.t(e) != k::DOT && x.t(e) != odd::QUEST;
        if !block {
            e = x.expr(q, false);
        }
        if e < end && self.tok(e) == k::COMMA {
            e + 1
        } else if e < end && !block && !closes(self.tok(e)) {
            fail(e, "expected `,` or `}`")
        } else {
            e
        }
    }
}

// ---------------------------------------------------------------- definitions
struct Def_<'g> {
    g: &'g G,
    arm: Arm,
    uses: Vec<u32>,
    /// The bracket that opens what is written.
    open: u32,
}
impl Def_<'_> {
    fn new_arm() -> Arm {
        Arm {
            ops: vec![],
            out: vec![],
            rvars: vec![],
            vars: vec![],
            reps: vec![],
            nlv: 0,
            idle: vec![],
            raws: Default::default(),
        }
    }
    /// `$( .. ) sep op` at `q`, the `$`: (position after it, separator or 0, operator).
    fn rep(&self, q: u32) -> (u32, u32, u32) {
        let g = self.g;
        let op = |t| matches!(t, k::STAR | k::PLUS | odd::QUEST);
        let a = q + 1 + g.tok(q + 1).payload() + 1;
        if op(g.tok(a)) {
            return (a + 1, 0, g.tok(a));
        }
        let b = a + g.glued(a, g.tok(a)).tokens;
        if opens(g.tok(a)) || closes(g.tok(a)) || !op(g.tok(b)) {
            fail(a, "expected one of: `*`, `+`, or `?`");
        }
        if g.tok(b) == odd::QUEST {
            fail(a, "the `?` macro repetition operator does not take a separator");
        }
        (b + 1, a, g.tok(b))
    }
    fn matcher(&mut self, mut q: u32, end: u32, reps: &mut Vec<u32>) {
        let g = self.g;
        while q < end {
            let t = g.tok(q);
            // Documentation comments match nothing.
            if t == k::HASH {
                let b = q + 1 + (g.tok(q + 1) == k::BANG) as u32;
                if b + 3 < end
                    && g.tok(b).kind() == k::LB
                    && g.tok(b + 3).kind() == k::STR
                    && g.lit(g.tok(b + 3).payload())[0] == b'/'
                {
                    if let Some(Op::Frag(
                        fr::EXPR | fr::EXPR21 | fr::STMT | fr::PAT | fr::PATP | fr::PATH | fr::TY | fr::VIS,
                        _,
                    )) = self.arm.ops.last()
                    {
                        fail(q, "a fragment is followed by a documentation comment, which is not allowed");
                    }
                    q = b + 5;
                    continue;
                }
            }
            if t == odd::DOLLAR && g.tok(q + 1).kind() == k::LP {
                let (after, sep, op) = self.rep(q);
                let id = self.arm.reps.len() as u32;
                self.arm.reps.push(Rep { depth: reps.len() as u32, vars: vec![] });
                let at = self.arm.ops.len();
                self.arm.ops.push(Op::End);
                reps.push(id);
                self.matcher(q + 2, q + 1 + g.tok(q + 1).payload(), reps);
                reps.pop();
                let first = at as u32 + 1;
                if sep == 0 && self.nullable(at + 1) {
                    fail(q + 1, "repetition matches empty token tree");
                }
                if sep != 0 {
                    self.arm.ops.push(Op::Sep(g.glued(sep, norm(g.tok(sep))).is));
                    self.arm.ops.push(Op::After { first, id });
                } else {
                    self.arm.ops.push(Op::Again { first, id, once: op == odd::QUEST });
                }
                self.arm.ops[at] = Op::Seq { end: self.arm.ops.len() as u32, id, opt: op != k::PLUS };
                q = after;
            } else if t == odd::DOLLAR && q + 1 < end {
                let n = norm(g.tok(q + 1));
                if !matches!(n.kind(), k::IDENT | k::KW) || q + 1 >= end {
                    fail(q + 1, "expected identifier or `(` after `$`");
                }
                if n == kw(s::CRATE) {
                    self.arm.ops.push(Op::Tok(n));
                    q += 2;
                    continue;
                }
                let f = norm(g.tok(q + 3));
                if q + 3 >= end || g.tok(q + 2) != k::COLON || !matches!(f.kind(), k::IDENT | k::KW) {
                    fail(q, "missing fragment specifier");
                }
                if f.payload().wrapping_sub(s::FR_BLOCK) > fr::VIS || f.kind() != k::IDENT {
                    fail(q + 3, format!("invalid fragment specifier `{}`", g.name(f.payload())));
                }
                if self.arm.vars.iter().any(|v| v.sym == n.payload() && v.ctx == g.ctx(q + 1)) {
                    fail(q + 1, "duplicate matcher binding");
                }
                let mut kind = f.payload() - s::FR_BLOCK;
                // Until 2021 a `pat` had no `|` outside of brackets.
                if kind == fr::PAT
                    && !(crate::load::X0 - PTOKS as u32..crate::load::X0).contains(&q)
                    && g.edition_of(q) < "2021"
                {
                    kind = fr::PATP;
                }
                // Until 2024 an `expr` did not begin with `const` or `_`.
                if kind == fr::EXPR
                    && !(crate::load::X0 - PTOKS as u32..crate::load::X0).contains(&q)
                    && g.edition_of(q) < "2024"
                {
                    kind = fr::EXPR21;
                }
                let v = self.arm.vars.len() as u32;
                self.arm.vars.push(MVar {
                    sym: n.payload(),
                    ctx: g.ctx(q + 1),
                    kind,
                    depth: reps.len() as u32,
                    base: self.arm.nlv as u32,
                });
                self.arm.nlv += reps.len() + 1;
                for r in &*reps {
                    self.arm.reps[*r as usize].vars.push(v);
                }
                self.arm.ops.push(Op::Frag(kind, v));
                q += 4;
            } else if matches!(t.kind(), k::LP | k::LB | k::LC) {
                self.arm.ops.push(Op::Open(t.kind()));
                self.matcher(q + 1, q + t.payload(), reps);
                q += t.payload();
                self.arm.ops.push(Op::Tok(g.tok(q)));
                q += 1;
            } else if t == odd::SUFFIX {
                fail(q, "unsupported: a literal with a suffix in the pattern of a macro");
            } else {
                let Sign { is: t, tokens: n } = g.glued(q, t);
                self.arm
                    .ops
                    .push(if norm(t).kind() == k::IDENT && g.syms.raws.load(Relaxed) != 0 {
                        Op::Name(norm(t), q)
                    } else {
                        Op::Tok(if t.kind() == k::NTO { u32::MAX } else { norm(t) })
                    });
                q += n;
            }
        }
    }
    /// Can everything from step `i` on match nothing?
    fn nullable(&self, mut i: usize) -> bool {
        while i < self.arm.ops.len() {
            match self.arm.ops[i] {
                Op::Frag(fr::VIS, _) => i += 1,
                Op::Seq { end, opt, .. } => {
                    if !opt && !self.nullable_to(i + 1, end as usize) {
                        return false;
                    }
                    i = end as usize;
                }
                _ => return false,
            }
        }
        true
    }
    fn nullable_to(&self, i: usize, end: usize) -> bool {
        (i..end).all(|i| {
            matches!(
                self.arm.ops[i],
                Op::Frag(fr::VIS, _) | Op::Seq { .. } | Op::Again { .. } | Op::Sep(_) | Op::After { .. }
            )
        })
    }
    /// The steps that may come at `i`. Like rustc, forgets that what a repetition without separator repeats may follow
    /// itself.
    fn next(&self, i: u32, l: &mut Vec<u32>) {
        if l.contains(&i) {
            return;
        }
        l.push(i);
        match self.arm.ops[i as usize] {
            Op::Seq { end, opt, .. } => {
                self.next(i + 1, l);
                if opt {
                    self.next(end, l);
                }
            }
            Op::Again { .. } => self.next(i + 1, l),
            Op::Sep(_) => self.next(i + 2, l),
            _ => {}
        }
    }
    /// Checks what follows each fragment: a later Rust may let it be longer.
    fn check_follow(&self, q: u32) {
        let mut wrong: Vec<CompileError> = vec![];
        for (i, op) in self.arm.ops.iter().enumerate() {
            let Op::Frag(kind, v) = *op else { continue };
            if !matches!(kind, fr::EXPR | fr::EXPR21 | fr::STMT | fr::PAT | fr::PATP | fr::PATH | fr::TY | fr::VIS) {
                continue;
            }
            let mut l = vec![];
            self.next(i as u32 + 1, &mut l);
            let is_step = |j: &&u32| {
                matches!(
                    self.arm.ops[**j as usize],
                    Op::Tok(_) | Op::Name(..) | Op::Sep(_) | Op::Open(_) | Op::Frag(..)
                )
            };
            let is_sure = l.iter().filter(is_step).count() == 1;
            for j in l {
                let (t, f) = match self.arm.ops[j as usize] {
                    Op::Tok(t) | Op::Name(t, _) | Op::Sep(t) => (t, NONE),
                    Op::Open(t) => (t, NONE),
                    Op::Frag(f, _) => (0, f),
                    _ => continue,
                };
                if closes(t) {
                    continue;
                }
                let ok = match kind {
                    fr::EXPR | fr::EXPR21 | fr::STMT => matches!(t, k::FATARROW | k::COMMA | k::SEMI),
                    fr::PAT | fr::PATP => {
                        matches!(t, k::FATARROW | k::COMMA | k::EQ)
                            || t == kw(s::IF)
                            || t == kw(s::IN)
                            || t == k::OR && kind == fr::PATP
                    }
                    fr::PATH | fr::TY => {
                        f == fr::BLOCK
                            || matches!(
                                t,
                                k::LC
                                    | k::LB
                                    | k::FATARROW
                                    | k::COMMA
                                    | k::GT
                                    | k::SHR
                                    | k::EQ
                                    | k::COLON
                                    | k::SEMI
                                    | k::OR
                            )
                            || t == kw(s::AS)
                            || t == kw(s::WHERE)
                    }
                    _ => {
                        matches!(f, fr::IDENT | fr::TY | fr::PATH)
                            || f == NONE
                                && (t == k::COMMA
                                    || matches!(t.kind(), k::IDENT | k::KW) && t != kw(s::PRIV)
                                    || begins_type(t))
                    }
                };
                if !ok {
                    let next = if f == NONE { Ok(t) } else { Err((self.next_var(j), f)) };
                    wrong.push(self.wrong_follow(q, (self.arm.vars[v as usize].sym, kind), next, is_sure));
                }
            }
        }
        if let Some(mut first) = wrong.first().cloned() {
            first.more.get_or_insert_default().next = wrong.split_off(1);
            first.raise();
        }
    }
    /// Fragment `(name, kind)` of the matcher at `open` may not have `next` behind it: a token, or another fragment.
    #[cold]
    fn wrong_follow(
        &self,
        open: u32,
        (name, kind): (u32, u32),
        next: Result<u32, (u32, u32)>,
        is_sure: bool,
    ) -> CompileError {
        let g = self.g;
        let close = open + g.tok(open).payload();
        let n = g.frag_name(kind);
        let of_name = |name: u32| {
            (open + 1..close)
                .find(|p| g.tok(*p) == odd::DOLLAR && norm(g.tok(p + 1)) >> 6 == name)
                .unwrap_or(open)
        };
        let (what, at, extent) = match next {
            Err((other, f)) => {
                let at = of_name(other);
                (format!("`${}:{}`", g.name(other), g.frag_name(f)), at, Extent::UpTo(at + 4))
            }
            Ok(t) => {
                let from = of_name(name) + 4;
                let at = (from..close).find(|p| g.glued(*p, norm(g.tok(*p))).is == t).unwrap_or(from);
                (format!("`{}`", g.tok_text(t)), at, Extent::Token)
            }
        };
        let allowed = match kind {
            fr::EXPR | fr::EXPR21 | fr::STMT => "`=>`, `,` or `;`",
            fr::PATP => "`=>`, `,`, `=`, `|`, `if`, `if let` or `in`",
            fr::PAT => "`=>`, `,`, `=`, `if`, `if let` or `in`",
            fr::VIS => "`,`, an ident or a type",
            _ => "`{`, `[`, `=>`, `,`, `>`, `=`, `:`, `;`, `|`, `as` or `where`",
        };
        let verb = if is_sure { "is" } else { "may be" };
        let msg =
            format!("`${}:{n}` {verb} followed by {what}, which is not allowed for `{n}` fragments", g.name(name));
        let mut e = CompileError::new(at, msg)
            .marking(extent)
            .label(format!("not allowed after `{n}` fragments"))
            .note(format!("allowed there are: {allowed}"));
        if kind == fr::PAT && next == Ok(k::OR) && g.edition_of(open) != "2018" && g.edition_of(open) != "2015" {
            let from = of_name(name);
            let how = format!("help: try a `pat_param` fragment specifier instead: `${}:pat_param`", g.name(name));
            e = e.beside(from, Extent::UpTo(from + 4), how);
        }
        e
    }
    fn next_var(&self, j: u32) -> u32 {
        let Op::Frag(_, v) = self.arm.ops[j as usize] else {
            unreachable!()
        };
        self.arm.vars[v as usize].sym
    }

    /// The variable whose name is at `q`. Names from two expansions are two variables, as with `let`.
    fn var(&self, q: u32) -> Option<u32> {
        let t = norm(self.g.tok(q));
        if !matches!(t.kind(), k::IDENT | k::KW) {
            return None;
        }
        let vars = &self.arm.vars;
        let first = vars.iter().position(|v| v.sym == t.payload())?;
        if vars[first + 1..].iter().all(|v| v.sym != t.payload()) {
            return Some(first as u32);
        }
        let ctx = self.g.ctx(q);
        vars.iter().position(|v| v.sym == t.payload() && v.ctx == ctx).map(|x| x as u32)
    }
    /// Is there anything but tokens to copy in `q..end`?
    fn plain(&self, q: u32, end: u32) -> bool {
        (q..end).all(|q| self.g.tok(q) != odd::DOLLAR && self.g.tok(q).kind() != k::NTO)
    }
    fn body(&mut self, mut q: u32, end: u32, inarg: bool, used: &mut Vec<u32>) {
        let g = self.g;
        let mut run = q;
        let q0 = q;
        macro_rules! flush {
            () => {
                if q > run {
                    self.arm.out.push(Out::Run(run, q - run));
                }
            };
        }
        while q < end {
            let t = g.tok(q);
            match t.kind() {
                k::ODD if t == odd::DOLLAR => {
                    let n = g.tok(q + 1);
                    if n.kind() == k::LP && q + 1 < end {
                        flush!();
                        let (after, sep, _) = self.rep(q);
                        let at = self.arm.out.len();
                        self.arm.out.push(Out::Crate(0));
                        let mut l = vec![];
                        self.body(q + 2, q + 1 + n.payload(), inarg, &mut l);
                        l.sort_unstable();
                        l.dedup();
                        l.retain(|v| self.arm.vars[*v as usize].depth != 0);
                        let v0 = self.arm.rvars.len() as u32;
                        self.arm.rvars.extend(&l);
                        self.arm.out[at] = Out::Rep { end: self.arm.out.len() as u32, sep, vars: (v0, l.len() as u32) };
                        used.extend(l);
                        q = after;
                        run = q;
                    } else if let (true, Some(v)) = (q + 1 < end, self.var(q + 1)) {
                        flush!();
                        let mode = if inarg {
                            INARG
                        } else {
                            misfit::mode(g, q, self.arm.vars[v as usize].kind, self.open)
                        };
                        self.arm.out.push(Out::Var(v, mode));
                        used.push(v);
                        q += 2;
                        run = q;
                    } else if n == kw(s::CRATE) && q + 1 < end {
                        flush!();
                        self.arm.out.push(Out::Crate(q + 1));
                        q += 2;
                        run = q;
                    } else if n == odd::DOLLAR && q + 1 < end {
                        flush!();
                        g.needs(q, METAVAR);
                        run = q + 1;
                        q += 2;
                    } else if n.kind() == k::LC && q + 1 < end {
                        flush!();
                        self.metavar(q + 2, q + 1 + n.payload(), used);
                        q += n.payload() + 2;
                        run = q;
                    } else if q + 1 < end && !matches!(n.kind(), k::IDENT | k::MACID | k::KW | k::NTO) && g.own(q) {
                        fail(
                            q + 1,
                            if n.kind() == k::LB {
                                "expected `(` or `{`, found `[`"
                            } else {
                                "expected an identifier behind `$`"
                            },
                        );
                    } else {
                        q += 1;
                    }
                }
                k::NTO => {
                    flush!();
                    q += t.payload() + 1;
                    self.arm.out.push(Out::Nt(q - t.payload() - 1, q));
                    run = q;
                }
                k::LP | k::LB | k::LC => {
                    let e = q + t.payload();
                    if self.plain(q + 1, e) {
                        q = e + 1;
                        continue;
                    }
                    flush!();
                    // The arguments of a macro, or the rules of one being defined.
                    let name = |t: u32| matches!(t.kind(), k::MACID | k::IDENT) || t.kind() == k::KW;
                    let mac = q >= q0 + 2 && g.tok(q - 1) == k::BANG && name(g.tok(q - 2))
                        || q >= q0 + 3
                            && name(g.tok(q - 1))
                            && g.tok(q - 2) == k::BANG
                            && g.tok(q - 3) == tok(k::MACID, s::MACRO_RULES);
                    let at = self.arm.out.len();
                    self.arm.out.push(Out::Open(t.kind(), 0));
                    self.body(q + 1, e, inarg || mac, used);
                    self.arm.out[at] = Out::Open(t.kind(), self.arm.out.len() as u32);
                    self.arm.out.push(Out::Close(g.tok(e)));
                    q = e + 1;
                    run = q;
                }
                _ => q += 1,
            }
        }
        flush!();
    }
    /// `${..}`, with `p..end` in the braces.
    #[cold]
    fn metavar(&mut self, p: u32, end: u32, used: &mut Vec<u32>) {
        let g = self.g;
        if g.tok(p).kind() != k::IDENT || p == end {
            fail(p, "expected identifier");
        }
        let what = g.name(g.tok(p).payload());
        if g.tok(p + 1).kind() != k::LP || p + 1 == end {
            fail(p, "expected `(`");
        }
        let (mut q, e) = (p + 2, p + 1 + g.tok(p + 1).payload());
        if e + 1 != end {
            fail(e + 1, "unexpected trailing tokens");
        }
        g.needs(p, if what.starts_with("concat") { CONCAT } else { METAVAR });
        let depth = |q: &mut u32| {
            if *q == e {
                return 0;
            }
            let t = g.tok(*q);
            if t.kind() == k::INTBIG {
                fail(*q, "only unsuffixes integer literals are supported in meta-variable expressions");
            }
            if t.kind() != k::INT {
                fail(*q, "meta-variable expression depth must be a literal");
            }
            *q += 1;
            t.payload()
        };
        let var = |q: &mut u32| {
            if *q == e || g.tok(*q) != odd::DOLLAR {
                fail(*q, "meta-variables within meta-variable expressions must be referenced using a dollar sign");
            }
            *q += 2;
            self.var(*q - 1)
                .unwrap_or_else(|| fail(*q - 1, "this is not a variable of the macro"))
        };
        let o = match what {
            "count" => {
                let v = var(&mut q);
                let d = if g.tok(q) == k::COMMA {
                    q += 1;
                    if q == e {
                        fail(p, "`count` followed by a comma must have an associated index indicating its depth");
                    }
                    depth(&mut q)
                } else {
                    0
                };
                used.push(v);
                Out::Count(v, d, p)
            }
            "ignore" => {
                used.push(var(&mut q));
                if q != e {
                    fail(q, "unexpected trailing tokens");
                }
                return;
            }
            "index" => Out::Index(depth(&mut q), p),
            "len" => Out::Len(depth(&mut q), p),
            "concat" | "concat_str" => {
                let mut n = 0;
                loop {
                    let t = g.tok(q);
                    if q < e && t == odd::DOLLAR {
                        used.push(var(&mut q));
                    } else if q < e
                        && (matches!(norm(t).kind(), k::IDENT | k::KW) || t.kind() == k::STR)
                        && !g.is_raw(q)
                    {
                        q += 1;
                    } else {
                        fail(q, "expected identifier or string literal");
                    }
                    n += 1;
                    if q == e {
                        break;
                    }
                    if g.tok(q) != k::COMMA {
                        fail(q, "expected comma");
                    }
                    q += 1;
                }
                if n < 2 {
                    fail(p, "`concat` must have at least two elements");
                }
                Out::Concat(p)
            }
            _ => fail(p, "unrecognized metavariable expression"),
        };
        if q != e {
            fail(q, "unexpected trailing tokens");
        }
        self.arm.out.push(o);
    }
    /// Kinds of tokens (bits) that may come after step `i` of the transcriber, or before it. `up[i]`: the repetition
    /// around it.
    fn near(&self, up: &[u32], i: usize, fwd: bool) -> u64 {
        const ANY: u64 = !0;
        let first = |o: &Out| match *o {
            Out::Run(s, n) => 1 << (self.g.tok(if fwd { s } else { s + n - 1 }) & 63),
            Out::Open(k, _) | Out::Close(k) => 1 << (k & 63),
            Out::Var(v, _) => match self.arm.vars[v as usize].kind {
                fr::IDENT => 1 << k::IDENT | 1 << k::KW,
                fr::LIFETIME => 1 << k::LIFE,
                fr::LITERAL if !fwd => 1 << k::INT,
                fr::BLOCK => 1 << if fwd { k::LC } else { k::RC },
                _ => ANY,
            },
            _ => ANY,
        };
        let l = &self.arm.out;
        let r = up[i];
        let edge = if r != NONE {
            let Out::Rep { end, .. } = l[r as usize] else {
                unreachable!()
            };
            if fwd {
                i + 1 == end as usize
            } else {
                i == r as usize + 1
            }
        } else if fwd {
            i + 1 == l.len()
        } else {
            i == 0
        };
        if edge {
            if r == NONE {
                return 1 << k::EOF;
            }
            let Out::Rep { sep, .. } = l[r as usize] else {
                unreachable!()
            };
            return (if sep != 0 { 1 << (self.g.tok(sep) & 63) } else { ANY }) | self.near_rep(up, r as usize, fwd);
        }
        if fwd {
            first(&l[i + 1])
        } else {
            let p = &l[i - 1];
            if let Out::Rep { .. } = p {
                ANY
            } else if up[i - 1] != r {
                ANY
            } else {
                first(p)
            }
        }
    }
    fn near_rep(&self, up: &[u32], r: usize, fwd: bool) -> u64 {
        if !fwd {
            return self.near(up, r, false);
        }
        let Out::Rep { end, .. } = self.arm.out[r] else {
            unreachable!()
        };
        // As if the repetition were the single step before `end`.
        let (end, r2) = (end as usize, up[r]);
        let stop = if r2 == NONE {
            self.arm.out.len()
        } else {
            let Out::Rep { end, .. } = self.arm.out[r2 as usize] else {
                unreachable!()
            };
            end as usize
        };
        if end < stop {
            return match self.arm.out[end] {
                Out::Run(s, _) => 1 << (self.g.tok(s) & 63),
                Out::Open(k, _) | Out::Close(k) => 1 << (k & 63),
                _ => !0,
            };
        }
        if r2 == NONE {
            return 1 << k::EOF;
        }
        let Out::Rep { sep, .. } = self.arm.out[r2 as usize] else {
            unreachable!()
        };
        (if sep != 0 { 1 << (self.g.tok(sep) & 63) } else { !0 }) | self.near_rep(up, r2 as usize, true)
    }
    /// Decides which fragments need brackets to stay in one piece, as far as the tokens around them tell.
    fn modes(&mut self) {
        const fn m(l: &[u32]) -> u64 {
            let mut r = 0;
            let mut i = 0;
            while i < l.len() {
                r |= 1 << l[i];
                i += 1;
            }
            r
        }
        const START: u64 = m(&[k::EOF, k::LC, k::RC, k::SEMI, k::FATARROW]);
        const START_ONLY: u64 = m(&[k::EOF]);
        const ARROW_ONLY: u64 = m(&[k::FATARROW]);
        const BEFORE: u64 = START | m(&[k::LP, k::LB, k::COMMA, k::EQ, k::COLON]);
        const BEHIND: u64 = m(&[k::EOF, k::RP, k::RB, k::RC, k::COMMA, k::SEMI, k::FATARROW]);
        let n = self.arm.out.len();
        for (v, x) in self.arm.vars.iter().enumerate() {
            let named = |o: &Out| match *o {
                Out::Var(w, _) => w == v as u32,
                Out::Run(..) | Out::Open(..) | Out::Close(_) | Out::Rep { .. } | Out::Crate(_) => false,
                _ => true,
            };
            if matches!(x.kind, fr::ITEM | fr::EXPR | fr::EXPR21 | fr::BLOCK | fr::TY)
                && !self.arm.out.iter().any(named)
            {
                self.arm.idle.push(v as u32);
            }
        }
        let mut up = vec![NONE; n];
        for i in 0..n {
            if let Out::Rep { end, .. } = self.arm.out[i] {
                up[i + 1..end as usize].fill(i as u32);
            }
        }
        for i in 0..n {
            let Out::Var(v, mode) = self.arm.out[i] else { continue };
            let (a, b) = (self.near(&up, i, false), self.near(&up, i, true));
            let mut m2 = mode;
            if a & !BEFORE == 0 && b & !BEHIND == 0 {
                m2 |= SAFE;
            }
            if a & START != 0 {
                m2 |= STMT;
            }
            if b != !0 && b & m(&[k::SEMI]) != 0 {
                m2 |= ENDED;
            }
            // Behind a type in a statement a `{` is no struct literal.
            if match self.arm.vars[v as usize].kind {
                fr::TY | fr::PATH => {
                    b != !0
                        && (b & m(&[k::LT, k::SHL, k::PATH]) != 0
                            || b & m(&[k::LC]) != 0 && a & m(&[k::SEMI, k::LC, k::RC]) == 0)
                }
                fr::EXPR | fr::EXPR21 | fr::LITERAL => b & m(&[k::DOT, k::LP, k::LB]) != 0,
                fr::BLOCK => b != !0 && b & m(&[k::DOT, k::LP, k::LB]) != 0,
                fr::PAT | fr::PATP => a & m(&[k::AND, k::ANDAND, k::AT, k::KW]) != 0,
                _ => false,
            } {
                m2 |= WRAP;
            }
            if b != !0 && b & m(&[k::EQEQ, k::NE, k::LT, k::GT, k::LE, k::GE]) != 0 {
                m2 |= CMP;
            }
            if self.arm.vars[v as usize].kind == fr::BLOCK
                && i > 0
                && match self.arm.out[i - 1] {
                    Out::Run(s, n) => {
                        let t = self.g.tok(s + n - 1);
                        t == kw(s::UNSAFE)
                            || t == k::COLON
                                && if n > 1 {
                                    self.g.tok(s + n - 2).kind() == k::LIFE
                                } else {
                                    i > 1
                                        && matches!(self.arm.out[i - 2], Out::Var(l, _)
                                            if self.arm.vars[l as usize].kind == fr::LIFETIME)
                                }
                    }
                    _ => false,
                }
                || self.arm.vars[v as usize].kind == fr::PATH
                    && matches!(a, START_ONLY | ARROW_ONLY)
                    && b == 1 << k::BANG
            // `$m!(..)` is a call, but not where there must be an expression
            {
                m2 |= UNFIT;
            }
            let kind = self.arm.vars[v as usize].kind;
            if matches!(kind, fr::EXPR | fr::EXPR21 | fr::LITERAL | fr::PAT | fr::PATP | fr::BLOCK)
                && self.names_attribute(i)
            {
                m2 |= UNFIT;
            }
            // As the field in `$s.$e`; a `...` ends with that token, too.
            let dots =
                i > 0 && matches!(self.arm.out[i - 1], Out::Run(s, n) if n > 1 && self.g.tok(s + n - 2) == k::DOT2);
            if a == 1 << k::DOT && !dots && matches!(kind, fr::EXPR | fr::EXPR21 | fr::LITERAL) {
                m2 |= UNFIT;
            }
            self.arm.out[i] = Out::Var(v, m2);
        }
    }
    /// Is step `i` where an attribute has its name (which may be a `ty` that is a path): right behind `#[`, or behind
    /// the condition of a `#[cfg_attr(`?
    fn names_attribute(&self, i: usize) -> bool {
        let out = &self.arm.out;
        let ends = |i: usize, t: u32| matches!(out[i], Out::Run(s, n) if self.g.tok(s + n - 1) == t);
        let opens = |i: usize, t: u32| matches!(out[i], Out::Open(k, _) if k == t.kind());
        let hash = |i: usize| ends(i, k::HASH) || ends(i, k::BANG);
        i > 1 && opens(i - 1, k::LB) && hash(i - 2)
            || i > 4
                && ends(i - 1, k::COMMA)
                && opens(i - 2, k::LP)
                && ends(i - 3, tok(k::IDENT, s::CFG_ATTR))
                && opens(i - 4, k::LB)
                && hash(i - 5)
    }
}
/// Reads the rules between `q`, their opening bracket, and its partner.
pub fn define(g: &G, name: u32, q: u32, at: u32, depth: u32) -> Macro {
    let mut m = Macro::new(name, Native::No, depth, at);
    (m.open, m.dollar) = (
        q,
        if q < X0 && q >= X0 - PTOKS as u32 {
            g.crates[0].dollar
        } else {
            g.crate_at(q).dollar
        },
    );
    // `macro name(..) { .. }` is a rule without brackets around it.
    let new = g.tok(q - 2) == kw(s::MACRO);
    let one = new && g.tok(q).kind() == k::LP;
    let (mut p, end) = if one {
        (q, q + g.tok(q).payload() + 1)
    } else {
        (q + 1, q + g.tok(q).payload())
    };
    if p == end {
        fail(q, "macros must contain at least one rule");
    }
    while p < end {
        let mut d = Def_ { g, arm: Def_::new_arm(), uses: vec![], open: 0 };
        if !matches!(g.tok(p).kind(), k::LP | k::LB | k::LC) {
            let kind = [("attr", "macro_attr", "attributes"), ("derive", "macro_derive", "derives")]
                .into_iter()
                .find(|x| g.tok(p).kind() == k::IDENT && g.name(g.tok(p).payload()) == x.0);
            match kind {
                None => fail(p, "expected macro matcher"),
                Some(x) if g.feature(x.1) => {}
                Some(x) => fail(p, format!("`macro_rules!` {} are unstable", x.2)),
            }
            // No attribute finds such a rule, so its use is an error. `attr(..) {..} => {..}`
            p += 1;
            while p < end && g.tok(p) != k::SEMI {
                p += if opens(g.tok(p)) { g.tok(p).payload() } else { 0 } + 1;
            }
            p += 1;
            continue;
        }
        let e = p + g.tok(p).payload();
        d.matcher(p + 1, e, &mut vec![]);
        d.arm.ops.push(Op::End);
        d.check_follow(p);
        if !one && g.tok(e + 1) != k::FATARROW {
            fail(e + 1, "expected `=>`");
        }
        let b = e + 1 + !one as u32;
        if !one && b >= end || !matches!(g.tok(b).kind(), k::LP | k::LB | k::LC) {
            fail(b, "macro rhs must be delimited");
        }
        let e = b + g.tok(b).payload();
        let mut used = std::mem::take(&mut d.uses);
        d.open = b;
        d.body(b + 1, e, false, &mut used);
        d.modes();
        m.arms.push(d.arm);
        p = e + 1;
        if p < end {
            if g.tok(p) != if new { k::COMMA } else { k::SEMI } {
                fail(
                    p,
                    if new {
                        "expected `,` between macro rules"
                    } else {
                        "expected `;` between macro rules"
                    },
                );
            }
            p += 1;
        }
        for q in b + 1..e {
            let t = g.tok(q);
            if g.item_kw(q) {
                m.items = true;
            }
            if t.kind() == k::MACID {
                m.calls_named |= g.tok(q - 1) == crate::lex::odd::DOLLAR;
                if t.payload() == s::MACRO_RULES {
                    m.rules = true;
                } else if !m.calls.contains(&t.payload()) {
                    m.calls.push(t.payload());
                }
            }
        }
        if e >= X0 {
            for q in b + 1..e {
                let w = g.ctx(q);
                if !m.ctxs.contains(&w) {
                    m.ctxs.push(w);
                }
            }
        }
    }
    if m.ctxs.is_empty() {
        m.ctxs.push(0);
    }
    m
}

// ---------------------------------------------------------------- expansion
#[derive(Clone, Copy)]
struct Th {
    ip: u32,
    ev: u32,
}
/// What happened to a matcher, newest first: `prev`, then (variable, start, end), (ENTER | repetition), (ITER |
/// repetition).
#[derive(Clone, Copy)]
struct Ev {
    prev: u32,
    what: u32,
    a: u32,
    b: u32,
}
const ENTER: u32 = 1 << 30;
const ITER: u32 = 1 << 31;

/// A macro that is called.
#[derive(Clone)]
pub enum Found {
    /// Of a crate: these stay.
    Shared(&'static Macro),
    /// One in `X::locals`, which may go while it is expanded.
    Local(Rc<Macro>),
}
impl Deref for Found {
    type Target = Macro;
    #[inline]
    fn deref(&self) -> &Macro {
        match self {
            Found::Shared(m) => m,
            Found::Local(m) => m,
        }
    }
}
/// What `X::find` says of a call: the macro, if there is one, and the positions of its name and its opening bracket.
pub type Call = (Option<Found>, u32, u32);
/// A macro defined in a fn: visible while `Fx::scope` of `G::nsym` leads to it. `undo` and `loops`: what was in scope
/// at its definition.
pub struct LocalMac {
    m: Rc<Macro>,
    prev: u32,
    pub undo: u32,
    pub loops: u32,
}
const BLOCK: usize = 8;
/// Size of `X::known`.
const KNOWN: usize = 256;
/// Where an `X` went on in another piece.
struct Jump {
    /// The start of the expansion that did not fit.
    at: u32,
    /// The pieces before and after it, as `X::base` and `X::end`.
    from: (u32, u32),
    to: (u32, u32),
}
/// Expands macros into a piece of the token space that belongs to it alone.
pub struct X<'g> {
    g: &'g G,
    pub room: XRoom,
}
/// All of an `X` that borrows nothing, as `Room` is of an `Fx`.
#[derive(Default)]
pub struct XRoom {
    /// See `X::of_evaluator`.
    of_evaluator: bool,
    /// The piece, and the next free position in it.
    base: u32,
    end: u32,
    pos: u32,
    start: u32,
    /// The changes to another piece since `reset`, and how many of them were made since the last `again`.
    jumps: Vec<Jump>,
    jumped: usize,
    /// The last expansion that starts with `$p!`, where `$p` is a path, or with a statement, where that is written, and
    /// which of the two: no expression.
    pub unfit: (u32, u32, u32),
    /// What this expansion is of; those in bodies, if there are foreign macros: start, end, and what they are of.
    call: u32,
    notes: Vec<(u32, u32, u64)>,
    cur: Vec<Th>,
    nxt: Vec<Th>,
    bb: Vec<Th>,
    ev: Vec<Ev>,
    order: Vec<u32>,
    /// Matched fragments: per variable and level of repetition, `(first, number)` in the next level, or `(start, end)`
    /// in the last.
    lv: Vec<Vec<(u32, u32)>>,
    /// Repetitions around the transcriber: which one it is at, and how many there are.
    reps: Vec<(u32, u32)>,
    /// Per variable: where the transcriber is, (level, index).
    at: Vec<(u32, u32)>,
    /// Expansions being read, one within the other.
    pub depth: u32,
    /// `G::lines`
    lines: bool,
    marks: bool,
    /// Where the rule that got furthest did not match.
    far: u32,
    /// After an error: which step of a rule was looked at last.
    seen: Option<u32>,
    pub locals: Vec<LocalMac>,
    /// Contexts of expansions of these that say `GLOBAL`: position, index in `locals`.
    home_of: Vec<(u32, u32)>,
    /// Where names are looked up: the module, the last macro of the fn in scope (+ 1), and while items are being
    /// collected the textual scope.
    pub module: u32,
    pub live: u32,
    pub scope: Option<u32>,
    /// While items are collected: exported macros with a higher `Macro::order` come later, so they are not known yet.
    pub until: u32,
    /// Is this the walk that calls foreign macros (order.rs)? Is an expression due where the call is, although there is
    /// a `scope`?
    pub first: bool,
    pub expr: bool,
    /// The textual scope of the fn (`NONE`: not looked up yet), and is it in the source?
    home: Cell<(u32, bool)>,
    /// What the `use`s in bodies name, while the items there are collected: (block, name, macro), (block, `NONE`,
    /// module) for a glob, or (block, `IS_MOD | name`, module).
    pub uses: Vec<(u32, u32, Def)>,
    /// What names mean: (textual scope, name, module).
    known: Box<[Cell<((u32, u32, u32), Option<&'static Macro>)>]>,
}
impl std::ops::Deref for X<'_> {
    type Target = XRoom;
    #[inline(always)]
    fn deref(&self) -> &XRoom {
        &self.room
    }
}
impl std::ops::DerefMut for X<'_> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut XRoom {
        &mut self.room
    }
}
impl Drop for X<'_> {
    /// Gives back what is left of the last piece, if nobody has taken one behind it. A program may stand on hundreds of
    /// crates that make a few tokens each.
    ///  Who has a piece: this `X`, or `Shared::spare`. Tokens in front of `pos` stay: the image, messages and other
    /// threads name them. Nobody names one behind it: it was never written, or `reset` has said that it may be written
    /// again.
    fn drop(&mut self) {
        if self.end != 0 {
            self.note_kept();
            self.g.mac.hands_over((self.base, self.end), None, self.g.watched);
            // In a project whole pieces, also of the library, which makes some while crates are compiled: else those
            // behind them begin within one, and their last tokens are taken for tokens of whoever comes next.
            let to = if crate::project::on() {
                (self.pos as usize).next_multiple_of(1 << crate::shared::PIECE)
            } else {
                self.pos as usize
            };
            // `Release`, and `Acquire` where it is taken: what this thread has written behind `pos` must not come after
            // what the next one writes there.
            let last = self.g.mac.xnext.0.compare_exchange(self.end as usize, to, Release, Relaxed);
            if last.is_err() && self.of_evaluator {
                self.g.mac.spare.lock().unwrap().push((self.pos, self.end));
            }
        }
    }
}
impl Shared {
    /// The expansions that stay, in the order of their places. Those of an `X` that is still in use are missing.
    pub fn kept(&self) -> Vec<(u32, u32)> {
        let mut all = self.kept.lock().unwrap().clone();
        all.sort_unstable();
        all
    }
    /// The end of the token space that is taken. What this crate makes from now on is behind it.
    pub fn mark(&self) -> u32 {
        let end = self.xnext.0.load(Relaxed);
        self.mark.store(end, Relaxed);
        end as u32
    }
    /// Only with `DERUST_STRICT`: a piece, from its first place to its end, is no longer written to, or is from now on.
    /// Two that have the same places overwrite each other's tokens.
    fn hands_over(&self, old: (u32, u32), new: Option<(u32, u32)>, strict: bool) {
        if !strict {
            return;
        }
        let mut held = self.held.lock().unwrap();
        if old.1 != 0 {
            // Known by its end: an `X` that keeps what it made has moved its `base` on.
            let at = held.iter().position(|piece| piece.1 == old.1);
            held.swap_remove(at.expect("a piece of the places for tokens was given back twice"));
        }
        if let Some(new) = new {
            let free = held.iter().all(|piece| piece.1 <= new.0 || new.1 <= piece.0);
            assert!(free, "two have the same places for tokens: {new:?} and one of {held:?}");
            held.push(new);
        }
    }
}
impl<'g> X<'g> {
    /// With what `put_aside` gave, of the same crate.
    pub fn with(g: &'g G, room: XRoom) -> Self {
        X { g, room }
    }
    /// One for an evaluator: these read bodies in any order, so each may begin in a piece that another one has left,
    /// wherever that is.
    pub fn of_evaluator(g: &'g G) -> Self {
        let mut x = X::new(g);
        x.of_evaluator = true;
        x
    }
    /// All of it but the crate. Its piece goes back to that.
    pub fn put_aside(mut self) -> XRoom {
        self.reset();
        if self.end != 0 {
            self.note_kept();
            self.g.mac.hands_over((self.base, self.end), None, self.g.watched);
            self.g.mac.spare.lock().unwrap().push((self.pos, self.end));
            (self.base, self.pos, self.start, self.end) = (0, 0, 0, 0);
        }
        std::mem::take(&mut self.room)
    }
    pub fn new(g: &'g G) -> Self {
        X {
            g,
            room: XRoom {
                of_evaluator: false,
                lines: g.lines,
                base: 0,
                end: 0,
                pos: 0,
                start: 0,
                jumps: vec![],
                jumped: 0,
                unfit: (0, 0, 0),
                call: 0,
                notes: vec![],
                cur: vec![],
                nxt: vec![],
                bb: vec![],
                ev: vec![],
                order: vec![],
                lv: vec![],
                reps: vec![],
                at: vec![],
                depth: 0,
                marks: false,
                far: 0,
                seen: None,
                locals: vec![],
                home_of: vec![],
                module: 0,
                live: 0,
                scope: None,
                until: NONE,
                first: false,
                expr: false,
                home: Cell::new((NONE, false)),
                uses: vec![],
                known: vec![Cell::new(((NONE, 0, 0), None)); KNOWN].into(),
            },
        }
    }
    /// Lints look at the expansions in bodies of the program once all are read.
    #[cold]
    #[inline(never)]
    fn keep(&mut self) {
        // not the last call, which may be in a macro of a library

        if self.module >= self.g.root.peek() {
            self.note_kept();
            self.base = self.pos;
        }
    }
    /// What was made since `base` stays: also what is in the pieces before this one.
    fn note_kept(&self) {
        let before = self.jumps[..self.jumped].iter().map(|jump| (jump.from.0, jump.at));
        let all = before.chain([(self.base, self.pos)]).filter(|x| x.0 < x.1);
        self.g.mac.kept.lock().unwrap().extend(all);
    }
    /// The same body is read again: what is known of it is by the places of tokens, so that its expansions must come to
    /// where they were, in all pieces. When one is full depends on what other threads make.
    #[inline]
    pub fn again(&mut self) {
        self.go_back();
        if !self.jumps.is_empty() {
            self.first_piece();
        }
    }
    #[cold]
    #[inline(never)]
    fn first_piece(&mut self) {
        for x in &self.jumps {
            crate::pm::forget_editions(x.from.0, x.at);
        }
        let first = self.jumps[0].from;
        self.g.mac.hands_over((self.base, self.end), Some(first), self.g.watched);
        (self.base, self.end, self.pos) = (first.0, first.1, first.0);
        self.jumped = 0;
    }
    /// What comes next is written over the expansions since `base`.
    #[inline]
    fn go_back(&mut self) {
        if self.pos != self.base {
            crate::pm::forget_editions(self.base, self.pos);
            self.pos = self.base;
        }
    }
    /// Forgets all expansions.
    #[inline]
    pub fn reset(&mut self) {
        if self.g.lint.keeps() && self.pos != self.base {
            self.keep();
        }
        // Straight behind `again` the same body is read once more, and is to come to the same pieces.
        if self.pos != self.base || self.jumped != 0 {
            self.jumps.clear();
            self.jumped = 0;
        }
        self.go_back();
        self.unfit.0 = 0;
        self.depth = 0;
        self.home.set((NONE, false));
        self.notes.clear();
        if !self.locals.is_empty() {
            self.locals.clear();
            self.home_of.clear();
        }
    }

    /// The macro in `locals` that the context at `c` is of, or `GLOBAL`.
    #[inline]
    pub fn def_of(&self, c: u32) -> u32 {
        let l = self.g.tok(c + 1).payload();
        if l < HYGIENIC {
            l
        } else if self.home_of.is_empty() {
            GLOBAL
        } else {
            self.home_of.iter().rev().find(|x| x.0 == c).map_or(GLOBAL, |x| x.1)
        }
    }
    pub fn pos(&self) -> u32 {
        self.pos
    }
    #[inline]
    fn set(&self, q: u32, t: u32, side: u32) {
        if self.lines {
            self.came(q, 0, 1);
        }
        self.g.toks.set(q as usize, t);
        self.g.side.set(q as usize, side);
    }
    /// The `n` tokens from `q` on are those from `s` on, or if that is 0 come from nowhere.
    #[cold]
    #[inline(never)]
    fn came(&self, q: u32, s: u32, n: u32) {
        for i in 0..n {
            let source = if s == 0 { 0 } else { self.g.source_of(s + i) };
            self.g.sources.set((q - X0 + i) as usize, source);
        }
    }
    /// Writes the `n` tokens from `s` on, which stay as they are; `side` gives the `side` word of the `i`th. There must
    /// be room.
    #[inline(always)]
    fn set_all(&mut self, s: u32, n: u32, side: impl Fn(u32) -> u32) {
        if self.lines {
            self.came(self.pos, s, n);
        }
        for i in 0..n {
            self.g.toks.set((self.pos + i) as usize, self.g.tok(s + i));
            self.g.side.set((self.pos + i) as usize, side(i));
        }
        self.pos += n;
    }
    /// Makes room for `n` more tokens. A piece that is full is left for a larger one, along with the expansion in the
    /// making.
    #[inline]
    fn need(&mut self, n: u32) {
        if self.end - self.pos < n + BLOCK as u32 {
            self.grow(n);
        }
    }
    #[cold]
    #[inline(never)]
    fn grow(&mut self, n: u32) {
        let old = self.pos - self.start;
        let known = self.jumps.get(self.jumped).filter(|x| x.at == self.start).map(|x| x.to);
        let (new, end) = match known {
            Some(piece) if piece.1 - piece.0 >= old + n + BLOCK as u32 => piece,
            _ => {
                self.room.jumps.truncate(self.room.jumped);
                self.new_piece(old, n)
            }
        };
        // `sources` as it is: 0 stands for what `side` says, and that of a context is a place with flags, which
        // `source_of` must not follow.
        for i in 0..old {
            let q = self.start + i;
            let mut w = self.g.marked_side(q);
            let context = w & !CTX & !RAW;
            if w & CTX != 0 && context >= self.start && context < self.pos {
                // The new piece may lie in front of the old one.
                w = w - self.start + new;
            }
            self.set(new + i, self.g.tok(q), w);
            if self.lines {
                self.g
                    .sources
                    .set((new - X0 + i) as usize, self.g.sources.get((q - X0) as usize));
            }
        }
        if self.unfit.0 == self.start {
            self.unfit.0 = new;
        }
        debug_assert!(new >= self.end, "a piece of the space for expansions lies in front of the one before");
        self.g.mac.hands_over((self.base, self.end), Some((new, end)), self.g.watched);
        if self.jumped == self.jumps.len() {
            self.room
                .jumps
                .push(Jump { at: self.room.start, from: (self.room.base, self.room.end), to: (new, end) });
        }
        self.jumped += 1;
        (self.base, self.start, self.pos, self.end) = (new, new, new + old, end);
    }
    /// A piece that has room for `n` tokens behind `old` others: where it begins and ends.
    fn new_piece(&self, old: u32, n: u32) -> (u32, u32) {
        // Within a body, and among items, what is made later lies behind what was made before. So a piece in front of
        // the one that is full is not for this one.
        let fits = |x: &(u32, u32)| {
            x.0 >= self.end
                && x.0 as usize >= self.g.mac.mark.load(Relaxed)
                && (x.1 - x.0) as usize >= (old + n) as usize + BLOCK
        };
        if self.of_evaluator {
            let mut spare = self.g.mac.spare.lock().unwrap();
            if let Some(i) = spare.iter().rposition(fits) {
                return spare.swap_remove(i);
            }
        }
        // Larger ones where much is made: the end of each is lost, up to the size of the next expansion.
        let made = self.g.mac.taken.load(Relaxed);
        let least = 4 * (old as usize + n as usize);
        let size = if self.g.watched {
            // Small ones, for more ends of pieces to show what goes wrong there.
            (least + BLOCK).max(1 << 8)
        } else {
            least.max(1 << 16).max(made / 128)
        };
        let no = self.g.win.no;
        let shared = crate::project::on();
        let size = if shared {
            size.next_multiple_of(1 << crate::shared::PIECE)
        } else {
            size
        };
        let mut new = self.g.mac.xnext.0.fetch_add(size, Acquire);
        while new < self.g.mac.mark.load(Relaxed) {
            // It stays unused, with whoever had it.
            new = self.g.mac.xnext.0.fetch_add(size, Acquire);
        }
        self.g.mac.taken.fetch_add(size, Relaxed);
        if shared && new + size <= XMAX {
            debug_assert!(new % (1 << crate::shared::PIECE) == 0, "a piece of the space for expansions has two owners");
            // Those of the library too: somebody else may have had them, and given them back.
            crate::shared::note_pieces(no, new, size);
        }
        if new + size > XMAX || size > 1 << 27 {
            fail(if old > 0 { self.g.tok(self.start) } else { 0 }, "macro expansions take too much space");
        }
        (new as u32, (new + size) as u32)
    }
    /// The `side` word for the token at `s` of the arguments.
    #[inline]
    fn from(&self, s: u32) -> u32 {
        if s < X0 || self.marks {
            s
        } else {
            self.g.marked_side(s)
        }
    }
    /// Writes a token that belongs to the first context of this expansion.
    #[inline]
    fn own1(&mut self, t: u32) {
        self.need(1);
        self.set(self.pos, t, CTX | self.start);
        self.pos += 1;
    }
    /// Writes a token with a `side` word that does not refer to this expansion.
    #[inline]
    fn push(&mut self, t: u32, side: u32) {
        self.need(1);
        self.set(self.pos, t, side);
        self.pos += 1;
    }
    /// Starts an expansion of the call at `call` with one context per entry of `ctxs`. `open`: where the macro is, or
    /// 0.
    fn begin(&mut self, call: u32, at: u32, open: u32, ctxs: &[u32]) {
        self.start = self.pos;
        self.call = call;
        self.need(2 * ctxs.len() as u32);
        for c in ctxs {
            self.set(self.pos, call, *c);
            self.set(self.pos + 1, tok(63, at), open);
            self.pos += 2;
        }
    }
    /// The first token of the expansion, after `n` contexts, and its end.
    fn done(&mut self, n: usize) -> (u32, u32) {
        self.own1(k::EOF);
        if self.g.mac.procs.peek() {
            self.note();
        }
        (self.start + 2 * n as u32, self.pos - 1)
    }

    #[cold]
    fn note(&mut self) {
        let of = self.place(self.call);
        if self.scope.is_some() {
            crate::pm::note(self.start, self.pos, of);
        } else {
            self.room.notes.push((self.room.start, self.room.pos, of));
        }
    }
    /// Which token is at `p`, however often and wherever the macros that made it are expanded: a hash.
    #[cold]
    pub fn place(&self, p: u32) -> u64 {
        let mix = |a, b| crate::util::mix(a ^ 0x243f_6a88_85a3_08d3, b ^ 0x9E37_79B9_7F4A_7C15);
        if p >= X0 {
            let i = self.notes.partition_point(|x| x.0 <= p);
            if let Some((s, of)) = if i > 0 && p < self.notes[i - 1].1 {
                Some((self.notes[i - 1].0, self.notes[i - 1].2))
            } else {
                crate::pm::made(p)
            } {
                return mix(of, (p - s) as u64);
            }
        }
        mix(1, p as u64)
    }

    /// The name `s` as an expression of its own, seen from the string at `q`; and its end.
    #[cold]
    pub fn word(&mut self, q: u32, s: &str) -> (u32, u32) {
        let g = self.g;
        let mut q = q;
        while g.tok(q).kind() == k::NTO {
            q += 1;
        }
        let Some(sym) = g.new_name(s) else {
            fail(q, "invalid format string")
        };
        self.begin(q, GLOBAL, 0, &[0]);
        // `{in}` is `r#in`.
        self.push(
            tok(
                if matches!(sym, s::SELF | s::SELFTY | s::CRATE | s::SUPER | s::UNDERSCORE) {
                    k::KW
                } else {
                    k::IDENT
                },
                sym,
            ),
            if q < X0 { q } else { g.sidew(q) },
        );
        self.done(1)
    }

    // ------------------------------------------------------------ names
    /// Is there a `macro_rules!` of this name in a fn, or in the textual scope `h`?
    pub fn textual(&self, sym: u32, mut h: u32) -> bool {
        let mut l = self.live;
        while l != 0 {
            let x = &self.locals[l as usize - 1];
            if x.m.name == sym {
                return true;
            }
            l = x.prev;
        }
        while h != 0 {
            let x = self.g.mac.scopes[h as usize - 1];
            if x.0 == sym {
                return true;
            }
            h = x.2;
        }
        false
    }
    /// Must the call at `p` wait? Its macro is not known, or one that has not been called there yet.
    pub fn waits(&self, p: u32) -> bool {
        self.held(&self.find(p))
    }
    pub fn held(&self, (m, q, _): &Call) -> bool {
        m.as_deref().is_none_or(|m| {
            !self.first
                && m.native.foreign()
                && !self.g.mac.last.load(Relaxed)
                && !crate::pm::answered(m, self.place(*q))
        })
    }
    /// Is `m`, called at `p`, one of the library, though an import that is not known yet has its name? One in the body
    /// that is being read is known, see `note_use`.
    pub fn hides(&self, m: &Macro, q: u32, p: u32) -> bool {
        let g = self.g;
        let open = m.open;
        if q != p || open != 0 && !in_prelude(open) && g.mine(open) {
            return false;
        }
        let sym = g.tok(q).payload();
        g.mac.covers.contains(&sym) && g.lexical(self.module, MACSYM | sym, 0).is_none() && self.by_use(sym).is_none()
    }
    /// The macro called at `p`.
    pub fn find(&self, p: u32) -> Call {
        let g = self.g;
        let macs = &g.mac;
        let mut q = p;
        while g.tok(q).kind() != k::MACID {
            if g.tok(q) != k::PATH && !matches!(g.tok(q).kind(), k::IDENT | k::KW) {
                fail(q, "expected identifier");
            }
            q += 1;
        }
        let sym = g.tok(q).payload();
        let global = |x: Def| {
            if dk(x) == d::MACRO {
                let m = g.mac_of(di(x));
                if di(x) < g.base.macs as usize || m.order.load(Relaxed) <= self.until {
                    Some(Found::Shared(m))
                } else {
                    None
                }
            } else {
                None
            }
        };
        let core = || global(g.names.get(CORE, MACSYM | sym).ty);
        if !matches!(g.tok(q + 2).kind(), k::LP | k::LB | k::LC) {
            fail(q + 2, "expected one of `(`, `[`, or `{`");
        }
        if macs.decls.peek() && p >= X0 {
            let m = g.near(p, self.module, sym);
            if m != self.module && q == p {
                let m = global(g.lexical(m, MACSYM | sym, 0));
                if m.is_some() {
                    return self.real(m, q);
                }
            }
        }
        let m = if q == p && p >= X0 && {
            let w = g.sidew(p);
            w & CTX != 0 && g.body_of(w).inner
        } {
            let r = g.crate_at(g.body_of(g.sidew(p)).open).root;
            global(g.mac_at(r, sym, r, q).0)
        } else if q == p {
            let mut l = self.live;
            // What another macro made must not hide anything from code outside of it.
            // One that an expansion in this fn defines may be on both lists. The first walk over a crate has read an
            // included file by itself, so that its macros are other ones than those of the crate.
            let twice = |m: &Option<Found>, n: &Macro| {
                if !self.first && m.as_deref().is_some_and(|m| m.open != n.open) {
                    fail(q, format!("`{}` is ambiguous", g.name(sym)));
                }
            };
            let mut found: Option<Found> = None;
            while l != 0 {
                let x = &self.locals[l as usize - 1];
                if x.m.name == sym {
                    twice(&found, &x.m);
                    found = Some(Found::Local(x.m.clone()));
                    if x.m.depth <= self.depth {
                        if q < X0 && self.module >= g.root.peek() {
                            self.apart(sym, q, &x.m);
                        }
                        return (found, q, q + 2);
                    }
                }
                l = x.prev;
            }
            let (mut h, depth) = match self.scope {
                Some(h) => (h, self.depth),
                None => {
                    // The same everywhere in a fn.
                    if self.home.get().0 == NONE {
                        let r = g.root(p, g.mac.xitems.load(Relaxed));
                        self.home.set((self.g.scope_at(r), r < X0));
                    }
                    let (h, src) = self.home.get();
                    (h, if src { self.depth } else { NONE })
                }
            };
            let key = (h, sym, self.module);
            let c = &self.known[(sym ^ h.wrapping_mul(37)) as usize % KNOWN];
            if found.is_none() && c.get().0 == key {
                return self.real(c.get().1.map(Found::Shared), q);
            }
            let (h0, mut passed) = (h, false);
            while h != 0 {
                let x = macs.scopes[h as usize - 1];
                passed |= x.0 == NONE;
                if x.0 == sym {
                    let m = g.mac_of(x.1 as usize);
                    twice(&found, m);
                    found = Some(Found::Shared(m));
                    if m.depth <= depth {
                        if q < X0 && self.module >= g.root.peek() {
                            self.apart(sym, q, m);
                        }
                        break;
                    }
                }
                h = x.2;
            }
            // Only one that a macro has made: that must not hide anything.
            if h == 0 && found.is_some() && self.module >= g.root.peek() {
                let mut m = self.module;
                loop {
                    if let Some(n) = global(g.names.get(m, MACSYM | sym).ty) {
                        twice(&found, &n);
                    }
                    if !g.modules[m as usize].block {
                        break;
                    }
                    m = g.modules[m as usize].parent;
                }
                if let Some(n) = global(self.around(sym)) {
                    twice(&found, &n);
                }
            }
            if found.is_none() && !self.uses.is_empty() {
                found = global(self.by_use(sym));
            }
            if found.is_none() {
                found = global(g.lexical(self.module, MACSYM | sym, 0));
                let near = found.is_some();
                if near && self.module >= g.root.peek() {
                    self.sure(sym, q);
                }
                if g.procmac.peek() {
                    self.own_proc(q);
                }
                if found.is_none() && (macs.uses.peek() || self.module < g.root.peek()) {
                    found = global(g.names.get(g.crate_of(self.module), EXT | MACSYM | sym).ty);
                }
                if found.is_none() {
                    let p = g.prel_in(self.module);
                    if p != 0 && p != NONE {
                        found = global(g.lookup(p, MACSYM | sym, 0));
                    }
                }
                if found.is_none() && (q >= X0 || !g.name(sym).starts_with("__") || crate::inside()) {
                    found = core();
                }
                if !near && g.feat(BARE) && !self.in_bare(q) {
                    found = None;
                }
            }
            // While items are collected, more may become known; and whether one made by a macro may be meant depends on
            // where.
            if let Some(m) = &found {
                self.steady(m, q);
                match m {
                    // One of the body is found again each time.
                    Found::Shared(m) if self.scope.is_none() && m.depth == 0 => c.set((key, Some(*m))),
                    _ => {}
                }
                if passed && self.scope.is_some() {
                    macs.passed.lock().unwrap().push((q, sym, h0, m.open));
                }
            }
            found
        } else {
            let mut a = p + (g.tok(p) == k::PATH) as u32;
            if matches!(g.tok(a), x if x == tok(k::IDENT, s::CORE) || x == tok(k::IDENT, s::STD)
                || x == tok(k::IDENT, s::ALLOC))
            {
                let own = || {
                    let x = g.names.get(0, g.tok(a).payload()).ty;
                    x.is_none() || x == mkdef(d::MOD, g.core.0)
                };
                if a + 2 == q
                    && (a != p && own() || {
                        let x = g.first(self.module, g.tok(a).payload(), 0);
                        x.is_none() && g.tok(a) != tok(k::IDENT, s::ALLOC) || x == mkdef(d::MOD, g.core.0)
                    })
                {
                    let m = core();
                    if m.is_some() {
                        return (m, q, q + 2);
                    }
                }
            }
            let from = g.near(a, self.module, g.tok(a).payload());
            if a < q && a == p && self.module >= g.root.peek() {
                self.apart_first(from, a);
            }
            let mut x = if a == q {
                g.root15(from).map_or(Def::NONE, |r| mkdef(d::MOD, r))
            } else if a != p {
                g.colons(from, a, g.tok(a).payload(), 0)
            } else {
                self.first(from, g.tok(a).payload())
            };
            a += 2;
            while a < q {
                let t = g.tok(a);
                x = if x.is_none() {
                    Def::NONE
                } else if t == kw(s::SUPER) {
                    g.up(x)
                } else {
                    g.member(x, t.payload(), 0, from)
                };
                a += 2;
            }
            if dk(x) == d::MOD {
                let y = g.mac_at(di(x) as u32, sym, from, q).0;
                if di(x) as u32 == g.root.peek() {
                    self.made_export(y, sym, q);
                }
                let m = global(y);
                if let Some(m) = &m {
                    self.steady(m, q);
                }
                m
            } else {
                None
            }
        };
        self.real(m, q)
    }
    /// The start of a path must not come from a glob import if a crate or another module has the name too.
    fn apart_first(&self, m: u32, a: u32) {
        if crate::imports::doubtful_in(self.g, None, m, self.g.tok(a).payload(), 0, a, false) {
            fail(a, format!("`{}` is ambiguous", self.g.name(self.g.tok(a).payload())));
        }
    }
    /// Rejects the use at `q` of macro `m` if it is one of a library that needs a feature.
    #[inline]
    fn steady(&self, m: &Macro, q: u32) {
        if self.module >= self.g.root.peek()
            && (m.native == Native::Item || m.open != 0 && !m.native.foreign() && !self.g.mine(m.open))
        {
            self.steady1(m, q);
        }
    }
    #[cold]
    #[inline(never)]
    fn steady1(&self, m: &Macro, q: u32) {
        let g = self.g;
        let n = g.name(m.name);
        if m.open == 0 {
            if matches!(n, "const_format_args" | "format_args_nl") && !g.feature(n) && crate::collect::by_hand(g, q) {
                fail(q, format!("use of unstable library feature `{n}`"));
            }
            return;
        }
        if in_prelude(m.open) || !crate::collect::by_hand(g, q) {
            return;
        }
        // `macro_rules! name {` or `macro name(..) {`
        let Some(at) = (m.open - 4..m.open).rev().find(|q| {
            g.tok(*q) == kw(s::MACRO)
                || matches!(g.tok(*q).kind(), k::IDENT | k::MACID) && g.name(g.tok(*q).payload()) == "macro_rules"
        }) else {
            return;
        };
        crate::collect::refuse_at(g, crate::collect::item_attr(g, at, "unstable"), q);
    }
    /// Macro `x` is named `sym` by a path from the root: rustc denies that for a `#[macro_export]` that a macro has
    /// made.
    #[cold]
    fn made_export(&self, x: Def, sym: u32, q: u32) {
        let g = self.g;
        if dk(x) != d::MACRO || di(x) < g.base.macs as usize {
            return;
        }
        let m = g.mac_of(di(x));
        if m.exported && m.name == sym && m.open >= X0 {
            crate::fx::denied::found(
                g,
                q,
                crate::lint::l::macro_expanded_macro_exports_accessed_by_absolute_paths,
                "macro-expanded `macro_export` macros from the current crate cannot be referred to by absolute paths",
            );
        }
    }
    /// `m`, a `macro_rules` seen because of where it is in the text, must not hide one that a module has, unless it is
    /// within that module.
    fn apart(&self, sym: u32, q: u32, m: &Macro) {
        let (g, mut at) = (self.g, self.module);
        loop {
            let k = &g.modules[at as usize];
            let mut x = g.names.get(at, MACSYM | sym).ty;
            if x.is_none() && k.globs != 0 {
                x = g.lookup_globs::<false, false>(at, MACSYM | sym, 0, at).0;
            }
            if x.is_some()
                && dk(x) == d::MACRO
                && m.open < X0
                && !std::ptr::eq(g.mac_of(di(x)), m)
                && g.mac_of(di(x)).open != m.open
                && !within(g, m.open, at)
            {
                fail(
                    q,
                    format!(
                        "`{}` is ambiguous: a `macro_rules` and a macro of another module have this name",
                        g.name(sym)
                    ),
                );
            }
            if !k.block {
                return;
            }
            at = k.parent;
        }
    }
    /// The macro that every module has: by `#[macro_use]`, of the prelude, or built in.
    #[cold]
    fn around(&self, sym: u32) -> Def {
        let g = self.g;
        let mut x = g.names.get(g.root.peek(), EXT | MACSYM | sym).ty;
        if x.is_none() {
            let p = g.prel_in(self.module);
            if p != 0 && p != NONE {
                x = g.lookup(p, MACSYM | sym, 0);
            }
        }
        if x.is_none() {
            x = g.names.get(CORE, MACSYM | sym).ty;
        }
        x
    }
    /// Is `m` what the library has under the name `sym`?
    #[cold]
    fn of_library(&self, sym: u32, m: &Macro) -> bool {
        m.name == sym && !m.native.foreign() && (m.open == 0 || self.g.in_lib(self.g.crate_at(m.open).root))
    }
    /// A crate of macros cannot use its own.
    #[cold]
    #[inline(never)]
    fn own_proc(&self, q: u32) {
        let g = self.g;
        let from = if g.tok(q - 1) == k::PATH {
            g.root.peek()
        } else {
            self.module
        };
        let x = g.lexical(from, g.tok(q).payload(), 1);
        if dk(x) == d::FN && crate::collect::fn_attr(g, FnId::of(x), "proc_macro").is_some() {
            fail(q, "can't use a procedural macro from the same crate that defines it");
        }
    }
    /// A macro from a glob import must not hide another one.
    #[cold]
    fn sure(&self, sym: u32, q: u32) {
        let (g, mut m, mut found) = (self.g, self.module, Def::NONE);
        loop {
            let own = g.names.get(m, MACSYM | sym).ty;
            // One that a macro has made, by an import or as it is, counts as little as one from a glob.
            if own.is_some()
                && found.is_none()
                && (dk(own) != d::MACRO
                    || q >= X0
                    || match (0..g.imports.len()).find(|i| g.imports[*i].module == m && g.imports[*i].name == sym) {
                        Some(i) => g.imports[i].tok,
                        None => g.mac_of(di(own)).open,
                    } < X0)
            {
                return;
            }
            if own.is_some() && found.is_none() && g.modules[m as usize].globs != 0 {
                let y = g.lookup_globs::<false, false>(m, MACSYM | sym, 0, m).0;
                if y.is_some() && y != own {
                    fail(q, format!("`{}` is ambiguous", g.name(sym)));
                }
            }
            let x = if own.is_some() {
                own
            } else {
                g.lookup(m, MACSYM | sym, 0)
            };
            if own.is_none() && x.is_some() && g.modules[m as usize].globs != 0 && g.clash_of(m, MACSYM | sym, 0) {
                fail(q, format!("`{}` is ambiguous", g.name(sym)));
            }
            if dk(x) == d::MACRO {
                if found.is_none() {
                    found = x;
                } else if x != found {
                    fail(q, format!("`{}` is ambiguous", g.name(sym)));
                }
            }
            if !g.modules[m as usize].block {
                break;
            }
            m = g.modules[m as usize].parent;
        }
        // The library has some of its macros more than once.
        if found.is_none() {
            return;
        }
        let x = self.around(sym);
        if di(found) < g.base.macs as usize && self.of_library(sym, g.mac_of(di(found))) {
            // Those of core and std differ, so that it matters which one it is.
            if dk(x) == d::MACRO && x != found && q < X0 && g.name(sym) == "panic" {
                let msg = "`panic` is ambiguous";
                crate::fx::denied::found(g, q, crate::lint::l::ambiguous_panic_imports, msg);
            }
            return;
        }
        if dk(x) == d::MACRO && x != found {
            fail(q, format!("`{}` is ambiguous", g.name(sym)));
        }
    }
    /// May the name at `q`, which is not qualified, be a macro of the library, whatever `#![no_implicit_prelude]` says?
    /// Those that are built in are, and in edition 2015 all.
    #[cold]
    fn in_bare(&self, q: u32) -> bool {
        let g = self.g;
        q >= X0
            || !g.bare(self.module)
            || g.root15(self.module).is_some()
            || matches!(
                g.name(g.tok(q).payload()),
                "assert"
                    | "cfg"
                    | "column"
                    | "compile_error"
                    | "concat"
                    | "env"
                    | "file"
                    | "format_args"
                    | "include"
                    | "include_bytes"
                    | "include_str"
                    | "line"
                    | "module_path"
                    | "option_env"
                    | "stringify"
            )
    }
    #[cold]
    fn by_use(&self, sym: u32) -> Def {
        let (g, mut m) = (self.g, self.module);
        loop {
            if let Some(x) = self.uses.iter().find(|x| x.0 == m && x.1 == sym) {
                return x.2;
            }
            for x in self.uses.iter().filter(|x| x.0 == m && x.1 == NONE) {
                let (r, v) = g.lookup_vis(di(x.2) as u32, MACSYM | sym, 0, m);
                if r.is_some() && g.sees(v, m) {
                    return r;
                }
            }
            if !g.modules[m as usize].block {
                return Def::NONE;
            }
            m = g.modules[m as usize].parent;
        }
    }
    /// Notes the macros that the `use` in block `m` names, whose tree starts at `q`, in `x` if that is not 0. What
    /// cannot be found yet is left out.
    pub fn note_use(&mut self, m: u32, mut q: u32, mut x: Def) -> u32 {
        let g = self.g;
        let mut any = x.is_some();
        if g.tok(q) == k::PATH && !any {
            q += 1;
            if g.tok(q).kind() == k::IDENT {
                x = g.colons(m, q, g.tok(q).payload(), 0);
                q += 1;
            }
            any = true;
            if g.tok(q) == k::PATH {
                q += 1;
            }
        }
        loop {
            let t = g.tok(q);
            match t.kind() {
                k::STAR => {
                    if dk(x) == d::MOD {
                        self.uses.push((m, NONE, x));
                    }
                    return q + 1;
                }
                k::LC => {
                    let (open, end) = (q, q + t.payload());
                    q += 1;
                    while q < end {
                        if g.tok(q) == kw(s::SELF) && any {
                            self.note_mod(
                                m,
                                if g.tok(q + 1) == kw(s::AS) {
                                    g.tok(q + 2)
                                } else {
                                    g.tok(open - 2)
                                } >> 6,
                                x,
                            );
                        }
                        let n = if any && x.is_none() {
                            end
                        } else {
                            self.note_use(m, q, x)
                        };
                        q = if n > q { n + 1 } else { end };
                    }
                    return end + 1;
                }
                k::IDENT | k::KW if g.tok(q + 1) == k::PATH => {
                    x = if !any {
                        self.first(m, t.payload())
                    } else if x.is_none() {
                        Def::NONE
                    } else if t == kw(s::SUPER) {
                        g.up(x)
                    } else {
                        g.member(x, t.payload(), 0, m)
                    };
                    any = true;
                    q += 2;
                }
                k::IDENT | k::KW if t.kind() == k::IDENT || !any && g.tok(q + 1) == kw(s::AS) => {
                    let (name, end) = if g.tok(q + 1) == kw(s::AS) {
                        (g.tok(q + 2).payload(), q + 3)
                    } else {
                        (t.payload(), q + 1)
                    };
                    if dk(x) == d::MOD {
                        self.note_mod(m, name, g.member(x, t.payload(), 0, m));
                        let (r, v) = g.lookup_vis(di(x) as u32, MACSYM | t.payload(), 0, m);
                        if r.is_some() && g.sees(v, m) {
                            self.uses.push((m, name, r));
                        }
                    } else if !any && name != t.payload() {
                        // `use dep as other;`, then `other::mac!()`.
                        self.note_mod(m, name, self.first(m, t.payload()));
                        if !g.bare(m) && g.lexical(m, MACSYM | t.payload(), 0).is_none() {
                            let r = g.global_mac(m, t.payload());
                            if r.is_some() {
                                self.uses.push((m, name, r));
                            }
                        }
                    }
                    return end;
                }
                _ => return q + if g.tok(q + 1) == kw(s::AS) { 3 } else { 1 },
            }
        }
    }
    /// A `use` in block `m` names module `x`, by which the path of another one there may begin.
    fn note_mod(&mut self, m: u32, name: u32, x: Def) {
        if dk(x) == d::MOD {
            self.uses.push((m, IS_MOD | name, x));
        }
    }
    /// What `sym` is at the start of a path in module or block `m`. What a `use` in a block names is not among the
    /// names of that block yet while its items are being found.
    fn first(&self, m: u32, sym: u32) -> Def {
        let noted = if self.uses.is_empty() {
            Def::NONE
        } else {
            self.noted_mod(m, sym)
        };
        if noted.is_some() {
            noted
        } else {
            self.g.first(m, sym, 0)
        }
    }
    fn noted_mod(&self, mut m: u32, name: u32) -> Def {
        loop {
            if let Some(x) = self.uses.iter().find(|x| x.0 == m && x.1 == IS_MOD | name) {
                return x.2;
            }
            if !self.g.modules[m as usize].block {
                return Def::NONE;
            }
            m = self.g.modules[m as usize].parent;
        }
    }
    fn real(&self, m: Option<Found>, q: u32) -> Call {
        let m = m.map(|m| match m.native {
            Native::Item if self.g.name(m.name) != "iter" => Found::Shared(self.builtin(q, m.name)),
            _ => m,
        });
        (m, q, q + 2)
    }
    #[cold]
    fn builtin(&self, q: u32, name: u32) -> &'static Macro {
        match self
            .g
            .names
            .get(
                CORE,
                MACSYM
                    | match self.g.name(name) {
                        "const_format_args" => self.g.syms.find("format_args").unwrap(),
                        "asm" => self.g.syms.find("__asm").unwrap(),
                        "naked_asm" => self.g.syms.find("__naked_asm").unwrap(),
                        "global_asm" => self.g.syms.find("__global_asm").unwrap(),
                        _ => name,
                    },
            )
            .ty
        {
            Def::NONE => {
                if self.g.name(name) == "quote" {
                    crate::realstd::want("<quote>");
                }
                self.no_macro(q, self.g.name(name))
            }
            x => self.g.mac_of(di(x)),
        }
    }
    /// The macro called at `p`, by its name at `q`, that is defined in the body of a fn or in a constant: with
    /// `#[macro_export]` it is one of the root as well. The root is that of the crate which wrote the call: a library's
    /// bodies are compiled here, too.
    #[cold]
    #[inline(never)]
    fn tucked(&self, p: u32, q: u32) -> &'static Macro {
        let g = self.g;
        let sym = g.tok(q).payload();
        let ours = p == q || p + 2 == q && g.tok(p) == kw(s::CRATE);
        let is = |i: u32| g.tok(i) == tok(k::MACID, s::MACRO_RULES) && g.tok(i + 2) == tok(k::IDENT, sym);
        let own = g.crate_at(q).root;
        let mut at = g
            .files
            .all()
            .into_iter()
            .filter(|c| ours && g.crate_at(c.base).root == own)
            .flat_map(|c| c.base..c.base + c.n)
            .filter(|i| is(*i) && crate::collect::item_attr(g, *i, "macro_export").is_some());
        let Some(i) = at.next() else { self.missing(q) };
        Box::leak(Box::new(define(g, sym, rules(g, i).1, GLOBAL, 0)))
    }
    pub fn missing(&self, q: u32) -> ! {
        let n = self.g.name(self.g.tok(q).payload());
        if matches!(n, "format" | "vec" | "thread_local" | "offset_of" | "addr_of" | "addr_of_mut" | "pin" | "ready") {
            fail(q, format!("unsupported: macro `{n}!`"));
        }
        if self.g.procmac.peek() {
            self.own_proc(q);
        }
        fail(q, format!("cannot find macro `{n}` in this scope"))
    }
    /// Expands the call at `p`: the first token of the expansion, its end, and the position after the call.
    pub fn call(&mut self, p: u32) -> (u32, u32, u32) {
        let (m, q, open) = self.find(p);
        let m = m.unwrap_or_else(|| Found::Shared(self.tucked(p, q)));
        if self.depth >= self.g.limit() {
            fail(q, format!("recursion limit reached while expanding `{}!`", self.g.name(self.g.tok(q).payload())));
        }
        // Those that made items are read as they are.
        let made = self.g.made_near(p);
        if !made.is_empty() {
            if let Ok(i) = made.binary_search_by_key(&p, |x| x.0) {
                let x = made[i];
                // It was made before the fns were read, so its contexts say `GLOBAL`. That is right for the items in
                // it, whose bodies are read by others.
                let at = m.at.load(Relaxed);
                if at < HYGIENIC {
                    for i in 1..=m.ctxs.len() as u32 {
                        self.home_of.push((x.1 - 2 * i, at));
                    }
                }
                return (x.1, x.2, open + self.g.tok(open).payload() + 1);
            }
        }
        let (a, b) = self.expand(&m, q, open);
        (a, b, open + self.g.tok(open).payload() + 1)
    }
    /// Defines the `macro_rules!` at `p` in a fn; returns what `live` becomes, and the position after it.
    pub fn local(&mut self, p: u32, undo: u32, loops: u32) -> (u32, u32) {
        let (name, open, after) = rules(self.g, p);
        let m = define(self.g, name, open, self.locals.len() as u32, self.depth);
        self.room
            .locals
            .push(LocalMac { m: Rc::new(m), prev: self.room.live, undo, loops });
        (self.locals.len() as u32, after)
    }

    // ------------------------------------------------------------ matching
    /// The macro `name` of the library, called or named at `call`, is one that we do not have.
    #[cold]
    fn no_macro(&self, call: u32, name: &str) -> ! {
        if matches!(
            name,
            "bench"
                | "cfg_accessible"
                | "cfg_eval"
                | "derive"
                | "derive_const"
                | "global_allocator"
                | "test"
                | "test_case"
        ) {
            fail(call, format!("cannot find macro `{name}` in this scope"));
        }
        let feature = match name {
            "log_syntax" | "trace_macros" | "test_binder_constraints" => name,
            "gca" => "gca_min_const_items",
            "view_type" => "view_type_macro",
            _ => "",
        };
        if feature.is_empty() || self.g.feature(feature) {
            fail(call, format!("unsupported: macro `{name}`"));
        }
        let why = match name {
            "log_syntax" => ": `log_syntax!` is not stable enough for use and is subject to change",
            "trace_macros" => ": `trace_macros` is not stable enough for use and is subject to change",
            _ => "",
        };
        fail(call, format!("use of unstable library feature `{feature}`{why}"))
    }
    /// Expands the call of `m` at `call` with the arguments in the brackets at `open`: first token and end.
    fn expand(&mut self, m: &Macro, call: u32, open: u32) -> (u32, u32) {
        // The closure itself, which sees where it is.
        if m.native == Native::Item && self.g.name(m.name) == "iter" {
            return (open + 1, open + self.g.tok(open).payload());
        }
        if m.native == Native::Item {
            self.no_macro(call, self.g.name(m.name));
        }
        if m.native != Native::No {
            return if m.native.foreign() {
                self.bang(m, call, open)
            } else {
                self.native(m.native, call, open)
            };
        }
        let (s, e) = (open + 1, open + self.g.tok(open).payload());
        self.far = call;
        for arm in &m.arms {
            if !self.run::<false>(arm, s, e, call) {
                continue;
            }
            if !arm.idle.is_empty() {
                self.idle(arm);
            }
            self.begin(call, m.at.load(Relaxed), BodyOf { open: m.open, inner: m.inner }.word(), &m.ctxs);
            self.reps.clear();
            self.at.clear();
            self.at.resize(arm.vars.len(), (0, 0));
            self.write(m, arm, 0, arm.out.len());
            return self.done(m.ctxs.len());
        }
        let error = if self.far >= s && self.far < e {
            CompileError::new(self.far, format!("no rules expected {}", no_rule::given(self.g, self.far)))
        } else {
            let text = "unexpected end of macro invocation";
            if s < e {
                CompileError::new(e - 1, text).marking(crate::marks::Extent::Behind)
            } else {
                CompileError::new(call, text)
            }
        };
        let stuck = guard(|| self.stuck(m, s..e, call)).ok().flatten();
        no_rule::explained(self.g, error, m, stuck).raise()
    }
    /// Expands the call of `m`, which has no `ctxs`: then with `marks` all that it writes has the place it is from as
    /// `side` word.
    #[cold]
    fn expand_marked(&mut self, m: &Macro, call: u32, (open, end): (u32, u32), ctxs: &[u32]) -> Option<(u32, u32)> {
        let arm = m.arms.iter().find(|arm| self.run::<false>(arm, open + 1, end, call))?;
        if !arm.idle.is_empty() {
            self.idle(arm);
        }
        self.begin(call, GLOBAL, m.open, ctxs);
        self.at.resize(arm.vars.len(), (0, 0));
        self.write(m, arm, 0, arm.out.len());
        Some(self.done(ctxs.len()))
    }
    /// What `arm` takes and throws away has to be Rust all the same.
    #[cold]
    fn idle(&self, arm: &Arm) {
        for v in arm.idle.iter().map(|v| &arm.vars[*v as usize]) {
            for &(q, _) in &self.lv[(v.base + v.depth) as usize] {
                if self.g.reads_cut(q) {
                    self.g.unused(q, v.kind);
                }
            }
        }
    }
    fn event(&mut self, prev: u32, what: u32, a: u32, b: u32) -> u32 {
        self.ev.push(Ev { prev, what, a, b });
        self.ev.len() as u32 - 1
    }
    /// Matches `s..e` against one rule, like rustc: all ways at once, but only one of them may meet a fragment.
    /// `LOOKS`: after an error, to find in `seen` the step at which it ends.
    fn run<const LOOKS: bool>(&mut self, arm: &Arm, s: u32, e: u32, call: u32) -> bool {
        let g = self.g;
        let mut sk = skim(g);
        let mut q = s;
        self.ev.clear();
        self.cur.clear();
        self.cur.push(Th { ip: 0, ev: NONE });
        loop {
            // While there is only one way, it needs no lists.
            if !LOOKS && self.cur.len() == 1 && !sk.half {
                let mut th = self.cur[0];
                loop {
                    let Sign { is: t, tokens: n } = if q == e {
                        Sign { is: k::EOF, tokens: 0 }
                    } else {
                        g.glued(q, g.rawed(norm(g.tok(q)), q))
                    };
                    match arm.ops[th.ip as usize] {
                        Op::Tok(x) if x == t || x & t.kind() == k::STR && g.same_doc(x, t) || same_word(x, t) => q += n,
                        Op::Open(x) if x == t.kind() => q += 1,
                        Op::Frag(kind, v) if q != e && sk.starts(kind, q) => {
                            let a = q;
                            q = sk.frag(kind, q);
                            th.ev = self.event(th.ev, v, a, q | sk.used());
                            if sk.half {
                                th.ip += 1;
                                break;
                            }
                        }
                        Op::Name(x, p) if g.rawed(x, p) == t || same_word(g.rawed(x, p), t) => q += 1,
                        Op::Tok(_) | Op::Name(..) | Op::Open(_) | Op::Frag(..) => {
                            self.far = self.far.max(q);
                            return false;
                        }
                        Op::Sep(x) if x != t => th.ip += 1,
                        Op::End => {
                            if q == e {
                                self.matched(arm, th.ev);
                            } else {
                                self.far = self.far.max(q);
                            }
                            return q == e;
                        }
                        _ => break,
                    }
                    th.ip += 1;
                }
                self.cur[0] = th;
            }
            let Sign { is: t, tokens: n } = if q == e {
                Sign { is: k::EOF, tokens: 0 }
            } else {
                g.glued(q, g.rawed(norm(sk.t(q)), q))
            };
            let mut ends = 0;
            let mut end = NONE;
            self.nxt.clear();
            self.bb.clear();
            while let Some(mut th) = self.cur.pop() {
                loop {
                    if LOOKS {
                        self.look(arm, th.ip);
                    }
                    match arm.ops[th.ip as usize] {
                        Op::Tok(x) => {
                            if x == t || x & t.kind() == k::STR && g.same_doc(x, t) || same_word(x, t) {
                                self.nxt.push(Th { ip: th.ip + 1, ev: th.ev });
                            }
                            break;
                        }
                        Op::Name(x, p) => {
                            if g.rawed(x, p) == t || same_word(g.rawed(x, p), t) {
                                self.nxt.push(Th { ip: th.ip + 1, ev: th.ev });
                            }
                            break;
                        }
                        Op::Open(x) => {
                            if x == t.kind() {
                                self.nxt.push(Th { ip: th.ip + 1, ev: th.ev });
                            }
                            break;
                        }
                        Op::Frag(kind, _) => {
                            if q != e && sk.starts(kind, q) {
                                self.bb.push(th);
                            }
                            break;
                        }
                        Op::Seq { end, id, opt } => {
                            let ev = self.event(th.ev, ENTER | id, 0, 0);
                            if opt {
                                self.cur.push(Th { ip: end, ev });
                            }
                            th = Th { ip: th.ip + 1, ev: self.event(ev, ITER | id, 0, 0) };
                        }
                        Op::Again { first, id, once } => {
                            self.cur.push(Th { ip: th.ip + 1, ev: th.ev });
                            if once {
                                break;
                            }
                            th = Th { ip: first, ev: self.event(th.ev, ITER | id, 0, 0) };
                        }
                        Op::Sep(x) => {
                            self.cur.push(Th { ip: th.ip + 2, ev: th.ev });
                            if x == t {
                                self.nxt.push(Th { ip: th.ip + 1, ev: th.ev });
                            }
                            break;
                        }
                        Op::After { first, id } => th = Th { ip: first, ev: self.event(th.ev, ITER | id, 0, 0) },
                        Op::End => {
                            if q == e {
                                ends += 1;
                                end = th.ev;
                            }
                            break;
                        }
                    }
                }
            }
            if q == e {
                if ends > 1 {
                    fail(call, "ambiguity: multiple successful parses");
                }
                if ends == 1 {
                    self.matched(arm, end);
                } else {
                    self.far = e;
                }
                return ends == 1;
            }
            match (self.nxt.len(), self.bb.len()) {
                (0, 0) => {
                    self.far = self.far.max(q);
                    return false;
                }
                (_, 0) => {
                    std::mem::swap(&mut self.room.cur, &mut self.room.nxt);
                    if sk.half {
                        (sk.half, sk.eq) = (false, false);
                    }
                    q += n;
                }
                (0, 1) => {
                    let th = self.bb[0];
                    let Op::Frag(kind, v) = arm.ops[th.ip as usize] else {
                        unreachable!()
                    };
                    let a = q | sk.used();
                    if sk.half && matches!(kind, fr::TT) {
                        q += 1;
                        (sk.half, sk.eq) = (false, false);
                    } else {
                        q = sk.frag(kind, q);
                    }
                    let b = q | sk.used();
                    let ev = self.event(th.ev, v, a, b);
                    self.cur.push(Th { ip: th.ip + 1, ev });
                }
                _ => fail(call, "local ambiguity when calling macro: multiple parsing options"),
            }
        }
    }
    /// Like rustc: the last way that is left at each token tells what is expected there, but not that the end is.
    fn look(&mut self, arm: &Arm, step: u32) {
        let is_last = self.cur.is_empty() && !matches!(arm.ops[step as usize], Op::End);
        if self.seen.is_none() || is_last {
            self.seen = Some(step);
        }
    }
    /// The rule that takes most of `given`, and the step of it that does not fit, each by its number.
    #[cold]
    fn stuck(&mut self, m: &Macro, given: std::ops::Range<u32>, call: u32) -> Option<no_rule::Stuck> {
        let mut best = None;
        let mut farthest = None;
        for (rule, arm) in m.arms.iter().enumerate() {
            (self.seen, self.far) = (None, given.start);
            if self.run::<true>(arm, given.start, given.end, call) {
                return None;
            }
            if farthest.is_none_or(|farthest| self.far > farthest) {
                farthest = Some(self.far);
                best = self.seen.map(|step| no_rule::Stuck { rule, step: step as usize });
            }
        }
        best
    }
    fn matched(&mut self, arm: &Arm, mut ev: u32) {
        while self.lv.len() < arm.nlv {
            self.lv.push(vec![]);
        }
        for l in &mut self.lv[..arm.nlv] {
            l.clear();
        }
        self.order.clear();
        while ev != NONE {
            self.order.push(ev);
            ev = self.ev[ev as usize].prev;
        }
        for i in (0..self.order.len()).rev() {
            let Ev { what, a, b, .. } = self.ev[self.order[i] as usize];
            if what & (ENTER | ITER) == 0 {
                let v = &arm.vars[what as usize];
                self.lv[(v.base + v.depth) as usize].push((a, b));
                continue;
            }
            let r = &arm.reps[(what & !(ENTER | ITER)) as usize];
            for v in &r.vars {
                let l = (arm.vars[*v as usize].base + r.depth) as usize;
                if what & ENTER != 0 {
                    let n = self.lv[l + 1].len() as u32;
                    self.lv[l].push((n, 0));
                } else {
                    self.lv[l].last_mut().unwrap().1 += 1;
                }
            }
        }
    }

    // ------------------------------------------------------------ transcription
    /// The `side` word for the token at `q` of the macro's body; see also `expand_marked`.
    fn own(&self, m: &Macro, q: u32) -> u32 {
        if m.ctxs.len() == 1 {
            return CTX | self.start;
        }
        if m.ctxs.is_empty() {
            return q;
        }
        let w = self.g.ctx(q);
        CTX | self.start + 2 * m.ctxs.iter().position(|c| *c == w).unwrap() as u32
    }
    /// The name at `q` has been written with an `r#`.
    #[cold]
    fn mark_raw(&self, q: u32) {
        self.g.side.set(q as usize, self.g.side.get(q as usize) | RAW);
    }
    fn write(&mut self, m: &Macro, arm: &Arm, mut i: usize, end: usize) {
        while i < end {
            match arm.out[i] {
                Out::Run(s, n) => {
                    self.need(n);
                    self.meet(self.g.tok(s));
                    let c = CTX | self.start;
                    if m.ctxs.len() == 1 {
                        self.set_all(s, n, |_| c);
                    } else {
                        for j in 0..n {
                            self.set(self.pos + j, self.g.tok(s + j), self.own(m, s + j));
                        }
                        if self.lines {
                            self.came(self.pos, s, n);
                        }
                        self.pos += n;
                    }
                    if self.g.syms.raws.load(Relaxed) != 0 {
                        for q in arm.raws(self.g).iter().filter(|q| (s..s + n).contains(q)) {
                            self.mark_raw(self.pos - (s + n - q));
                        }
                    }
                }
                Out::Open(k, j) => {
                    let at = self.pos - self.start;
                    self.own1(k);
                    let j = j as usize;
                    self.write(m, arm, i + 1, j);
                    let Out::Close(t) = arm.out[j] else { unreachable!() };
                    self.close(at, t);
                    if self.lines {
                        // Where the brackets are in the macro, what is in them tells.
                        let q = match arm.out[i + 1] {
                            Out::Run(s, _) | Out::Nt(s, _) => s - 1,
                            Out::Crate(q) => q - 2,
                            _ => 0,
                        };
                        if opens(self.g.tok(q)) {
                            self.came(self.start + at, q, 1);
                            self.came(self.pos - 1, q + self.g.tok(q).payload(), 1);
                        }
                    }
                    i = j;
                }
                Out::Close(_) => unreachable!(),
                Out::Crate(q) => {
                    self.need(1);
                    let c = self.own(m, q);
                    self.push(kw(m.dollar), c);
                    if self.lines {
                        self.came(self.pos - 1, q - 1, 1);
                    }
                }
                Out::Nt(s, e) => {
                    self.flat(s, e, Some(m));
                }
                Out::Count(v, d, q) => {
                    let x = &arm.vars[v as usize];
                    let (l, n) = self.at[v as usize];
                    if l == x.depth {
                        fail(q, "`count` can not be placed inside the innermost repetition");
                    }
                    // As deep as it goes through the first ones.
                    let (mut top, mut i) = (l, n);
                    while top + 1 < x.depth {
                        let (s, c) = self.lv[(x.base + top) as usize][i as usize];
                        if c == 0 {
                            break;
                        }
                        i = s;
                        top += 1;
                    }
                    if d > top - l {
                        fail(
                            q,
                            format!(
                                "depth parameter of meta-variable expression `count` must be less than {}",
                                top - l + 1
                            ),
                        );
                    }
                    let (mut s, mut c) = self.lv[(x.base + l) as usize][n as usize];
                    for l in l + 1..x.depth - d {
                        let l = &self.lv[(x.base + l) as usize][s as usize..(s + c) as usize];
                        (s, c) = (l.first().map_or(0, |x| x.0), l.iter().map(|x| x.1).sum());
                    }
                    self.number(m, q, c);
                }
                Out::Index(d, q) | Out::Len(d, q) => {
                    let n = self.reps.len() as u32;
                    let len = matches!(arm.out[i], Out::Len(..));
                    if d >= n {
                        let what = if len { "len" } else { "index" };
                        fail(
                            q,
                            if n == 0 {
                                format!(
                                    "meta-variable expression `{what}` with depth parameter must be called inside \
                                    of a macro repetition"
                                )
                            } else {
                                format!("depth parameter of meta-variable expression `{what}` must be less than {n}")
                            },
                        );
                    }
                    let r = self.reps[(n - 1 - d) as usize];
                    self.number(m, q, if len { r.1 } else { r.0 });
                }
                Out::Concat(q) => self.concat(m, arm, q),
                Out::Var(v, mode) => {
                    let x = &arm.vars[v as usize];
                    let (l, n) = self.at[v as usize];
                    if l != x.depth {
                        fail(
                            self.spot(m, arm, i),
                            format!("variable `{}` is still repeating at this depth", self.g.name(x.sym)),
                        );
                    }
                    let (a, b) = self.lv[(x.base + l) as usize][n as usize];
                    if mode & UNFIT != 0 && mode & INARG == 0 {
                        // At the start it depends on what the call is.
                        if i == 0 && x.kind == fr::PATH {
                            self.unfit = (self.pos, self.spot(m, arm, i), x.kind);
                        } else {
                            let q = self.spot(m, arm, i);
                            let known = if self.g.tok(q) == odd::DOLLAR {
                                misfit::why(self.g, q, x.kind)
                            } else {
                                None
                            };
                            fail(
                                q,
                                known.unwrap_or_else(|| {
                                    format!("cannot use a `{}` macro fragment here", self.g.frag_name(x.kind))
                                }),
                            );
                        }
                    }
                    if mode & TRAITPOS != 0
                        && mode & INARG == 0
                        && !matches!(
                            self.g.tok(a).kind(),
                            k::IDENT | k::KW | k::PATH | k::LT | k::SHL | k::NTO | k::MACID
                        )
                    {
                        fail(self.spot(m, arm, i), "expected identifier, found metavariable");
                    }
                    if mode & CMP != 0 && mode & INARG == 0 && matches!(x.kind, fr::EXPR | fr::EXPR21) {
                        let mut sk = skim(self.g);
                        sk.expr(a, false);
                        if sk.cmp {
                            fail(a, "comparison operators cannot be chained");
                        }
                    }
                    // A statement is no expression, also if it is made of one.
                    if x.kind == fr::STMT && i == 0 && mode & INARG == 0 {
                        self.unfit = (self.pos, self.spot(m, arm, i), x.kind);
                    }
                    self.fragment(a, b, x.kind, mode);
                    // What is a statement ends with it, also without a `;`. An expression that is the last one may be
                    // the value of the block.
                    if x.kind == fr::STMT && mode & INARG == 0 {
                        let next = arm.out.get(i + 1);
                        let more = matches!(next, Some(o) if !matches!(o, Out::Close(_)))
                            && !(a..b)
                                .rev()
                                .find(|q| self.g.tok(*q).kind() != k::NTC)
                                .is_some_and(|q| matches!(self.g.tok(q).kind(), k::RC | k::SEMI));
                        if (more || self.is_let(a))
                            && !matches!(next, Some(Out::Run(q, _)) if self.g.tok(*q) == k::SEMI)
                        {
                            self.own1(k::SEMI);
                        }
                    }
                }
                Out::Rep { end, sep, vars } => {
                    let l = &arm.rvars[vars.0 as usize..(vars.0 + vars.1) as usize];
                    let mut n = NONE;
                    let mut old = Vec::with_capacity(l.len());
                    for &v in l {
                        let (lv, j) = self.at[v as usize];
                        let x = &arm.vars[v as usize];
                        if lv == x.depth {
                            continue;
                        }
                        let (s, c) = self.lv[(x.base + lv) as usize][j as usize];
                        if n != NONE && n != c {
                            fail(
                                self.spot(m, arm, i),
                                format!(
                                    "meta-variable `{}` repeats {c} times, but another repeats {n} times",
                                    self.g.name(x.sym)
                                ),
                            );
                        }
                        n = c;
                        old.push((v, (lv, j), s));
                    }
                    if n == NONE {
                        fail(
                            self.spot(m, arm, i),
                            "attempted to repeat an expression containing no syntax variables \
                            matched as repeating at this depth",
                        );
                    }
                    for j in 0..n {
                        if j != 0 && sep != 0 {
                            let n = self.g.glued(sep, self.g.tok(sep)).tokens;
                            for sep in sep..sep + n {
                                self.need(1);
                                let c = self.own(m, sep);
                                self.meet(self.g.tok(sep));
                                self.push(norm(self.g.tok(sep)), c);
                                if self.g.is_raw(sep) {
                                    self.mark_raw(self.pos - 1);
                                }
                            }
                        }
                        for &(v, (lv, _), s) in &old {
                            self.at[v as usize] = (lv + 1, s + j);
                        }
                        self.reps.push((j, n));
                        self.write(m, arm, i + 1, end as usize);
                        self.reps.pop();
                    }
                    for (v, o, _) in old {
                        self.at[v as usize] = o;
                    }
                    i = end as usize;
                    continue;
                }
            }
            i += 1;
        }
    }
    /// Where the variable or the repetition `i` of a rule of `m` is written.
    #[cold]
    fn spot(&self, m: &Macro, arm: &Arm, i: usize) -> u32 {
        let (g, call) = (self.g, self.g.tok(self.start));
        let Some(k) = m.arms.iter().position(|a| std::ptr::eq(a, arm)) else {
            return call;
        };
        let mut p = m.open + 1;
        let end = |q: u32| q + g.tok(q).payload() + 1;
        for _ in 0..k {
            p = end(end(p) + 1) + 1;
        }
        p = end(p) + 1;
        if m.open == 0 || g.tok(p - 1) != k::FATARROW {
            return call;
        }
        let reps = matches!(arm.out[i], Out::Rep { .. });
        let nth = arm.out[..i]
            .iter()
            .filter(|o| matches!(o, Out::Rep { .. }) == reps && matches!(o, Out::Rep { .. } | Out::Var(..)))
            .count();
        let is = |q: &u32| {
            g.tok(*q) == odd::DOLLAR
                && if reps {
                    g.tok(q + 1).kind() == k::LP
                } else {
                    arm.vars.iter().any(|v| v.sym == norm(g.tok(q + 1)) >> 6)
                }
        };
        (p..end(p)).filter(is).nth(nth).unwrap_or(call)
    }
    fn number(&mut self, m: &Macro, q: u32, n: u32) {
        self.need(1);
        let c = self.own(m, q);
        self.push(tok(k::INT, n), c);
    }
    /// `${concat(..)}` and `${concat_str(..)}`, whose name is at `p`.
    #[cold]
    fn concat(&mut self, m: &Macro, arm: &Arm, p: u32) {
        let g = self.g;
        let (mut q, e) = (p + 2, p + 1 + g.tok(p + 1).payload());
        let mut b: Vec<u8> = vec![];
        while q < e {
            let (mut t, var) = (g.tok(q), g.tok(q) == odd::DOLLAR);
            if var {
                q += 1;
                let v = arm.vars.iter().position(|v| v.sym == norm(g.tok(q)) >> 6).unwrap();
                let x = &arm.vars[v];
                let (l, n) = self.at[v];
                if l != x.depth {
                    fail(q, "`${concat(...)}` variable is still repeating at this depth");
                }
                let (a, z) = self.lv[(x.base + l) as usize][n as usize];
                t = g.tok(a);
                if matches!(t.kind(), k::IDENT | k::KW) && g.is_raw(a) {
                    fail(q, "`${concat(..)}` currently does not support raw identifiers");
                }
                // Invisible brackets around a literal.
                if t.kind() == k::NTO && t.payload() == 2 {
                    t = g.tok(a + 1);
                } else if z != a + 1 {
                    t = k::EOF;
                }
                if !matches!(x.kind, fr::IDENT | fr::LITERAL | fr::TT)
                    || matches!(t.kind(), k::INT | k::INTBIG | k::FLOAT) && x.kind == fr::TT
                {
                    t = k::EOF;
                }
            }
            match t.kind() {
                k::STR => b.extend(str_bytes(g.lit(t.payload()), 0)),
                k::IDENT | k::KW | k::MACID => b.extend(g.name(t.payload()).as_bytes()),
                k::INT if var => b.extend(t.payload().to_string().bytes()),
                k::INTBIG if var => {
                    let l = g.lit(t.payload());
                    let l = &l[..l.iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count()];
                    if int_lit(&g.src, *g.syms.names.row(t.payload() as usize) as usize).is_some_and(|x| x.1 != 0) {
                        fail(q, "integer metavariables of `${concat(..)}` must not be suffixed");
                    }
                    b.extend(l);
                }
                k::FLOAT => fail(q, "floats are not supported as metavariables of `${concat(..)}`"),
                _ => fail(q, "metavariables of `${concat(..)}` must be of type `ident`, `literal` or `tt`"),
            }
            q += 2;
        }
        let t = if g.name(g.tok(p).payload()) == "concat_str" {
            tok(k::STR, g.new_str(&b))
        } else {
            let s = String::from_utf8_lossy(&b).into_owned();
            let Some(sym) = g.new_name(&s) else {
                fail(p, format!("`${{concat(..)}}` is not generating a valid identifier: `{s}`"))
            };
            tok(if sym < NKW { k::KW } else { k::IDENT }, sym)
        };
        self.need(1);
        let c = self.own(m, p);
        self.push(t, c);
    }
    /// Closes the bracket written at `start + at`.
    fn close(&mut self, at: u32, t: u32) {
        self.own1(t);
        let o = self.start + at;
        self.g.toks.set(o as usize, self.g.tok(o) & 63 | (self.pos - 1 - o) << 6);
    }
    /// Token `t` is about to be written: does it make the one before the name of a macro?
    #[inline]
    fn meet(&mut self, t: u32) {
        if t == k::BANG && self.pos > self.start {
            let last = self.g.tok(self.pos - 1);
            if last & 63 == k::IDENT {
                self.g.toks.set(self.pos as usize - 1, last + (k::MACID - k::IDENT));
            }
        }
    }
    fn copy(&mut self, s: u32, e: u32) {
        let n = e - s;
        self.need(n);
        let g = self.g;
        if n == 1 {
            let t = g.tok(s);
            self.meet(t);
            self.set(self.pos, norm(t), self.from(s));
            if self.lines {
                self.came(self.pos, s, 1);
            }
            self.pos += 1;
            return;
        }
        self.meet(if n == 0 { 0 } else { g.tok(s) });
        if s < X0 || self.marks {
            self.set_all(s, n, |i| s + i);
        } else {
            self.set_all(s, n, |i| g.marked_side(s + i));
        }
    }
    fn wrapped(&mut self, s: u32, e: u32, kind: u32) {
        let at = self.pos - self.start;
        self.own1(k::NTO);
        self.copy(s, e);
        self.close(at, tok(k::NTC, kind));
    }
    /// What a fragment that ends within a `>>` has of it.
    fn ends(&mut self, b: u32) {
        let e = b & !(HALF | BOTH);
        let w = self.from(e);
        for _ in 0..1 + (b & BOTH != 0) as u32 {
            self.push(k::GT, w);
        }
    }
    fn fragment(&mut self, a: u32, b: u32, kind: u32, mode: u32) {
        let g = self.g;
        let (s, e) = (a & !(HALF | BOTH), b & !(HALF | BOTH));
        if a & HALF != 0 {
            let w = self.from(s);
            return self.push(
                match g.tok(s) {
                    k::GE => k::EQ,
                    k::SHREQ if a & BOTH == 0 => k::GE,
                    k::SHREQ => k::EQ,
                    _ => k::GT,
                },
                w,
            );
        }
        if b & HALF != 0 {
            // It ends in the middle of a `>>`.
            if mode & INARG != 0 {
                let at = self.pos - self.start;
                self.own1(k::NTO);
                self.copy(s, e);
                self.ends(b);
                self.close(at, tok(k::NTC, kind));
            } else {
                if s >= X0 {
                    self.flat(s, e, None);
                } else {
                    self.copy(s, e);
                }
                self.ends(b);
            }
            return;
        }
        let raw = matches!(kind, fr::TT | fr::IDENT | fr::LIFETIME);
        let whole = |x: u32| s < e && g.tok(s).kind() == x && s + g.tok(s).payload() + 1 == e;
        if mode & INARG != 0 {
            return if raw || whole(k::NTO) {
                self.copy(s, e)
            } else {
                self.wrapped(
                    s,
                    e,
                    if kind == fr::EXPR21 {
                        fr::EXPR
                    } else if kind == fr::PATP {
                        fr::PAT
                    } else {
                        kind
                    },
                )
            };
        }
        if !raw && self.pos > self.start && g.tok(self.pos - 1) == k::DOT {
            fail(s, format!("unexpected token: `{}` metavariable", self.g.frag_name(kind)));
        }
        // `$a;` with a macro call in it is one as a statement, which may make several.
        if mode & (STMT | ENDED) == STMT | ENDED && matches!(kind, fr::EXPR | fr::EXPR21) {
            let (mut a, mut b) = (s, e);
            while a < b && g.tok(a).kind() == k::NTO && a + g.tok(a).payload() + 1 == b {
                a += 1;
                b -= 1;
            }
            if self.is_call(a, b) {
                return if a >= X0 {
                    self.flat(a, b, None)
                } else {
                    self.copy(a, b)
                };
            }
        }
        if s >= X0 && (s..e).any(|q| g.tok(q).kind() == k::NTO) {
            if mode & NAMED != 0 {
                let (mut a, mut b) = (s, e);
                while a < b && g.tok(a).kind() == k::NTO && a + g.tok(a).payload() + 1 == b {
                    a += 1;
                    b -= 1;
                }
                if b == a + 1 && g.tok(a).kind() == k::IDENT {
                    return self.wrapped(a, b, kind);
                }
            }
            if whole(k::NTO) && (mode & WRAP != 0 || self.open_end(e, kind)) {
                return self.copy(s, e);
            }
            if raw || whole(k::NTO) {
                return self.flat(s, e, None);
            }
            let w = self.needs(s, e, kind, mode);
            if !w {
                return self.flat(s, e, None);
            }
            let at = self.pos - self.start;
            self.own1(k::NTO);
            self.flat(s, e, None);
            return self.close(at, tok(k::NTC, kind));
        }
        if mode & NAMED != 0 && e == s + 1 && g.tok(s).kind() == k::IDENT {
            return self.wrapped(s, e, kind);
        }
        if kind == fr::PATH
            && s + 1 < e
            && (s..e - 1).any(|q| g.tok(q).kind() == k::IDENT && matches!(g.tok(q + 1), k::LT | k::SHL))
        {
            return self.turbo(s, e);
        }
        if raw || !self.needs(s, e, kind, mode) {
            self.copy(s, e)
        } else {
            self.wrapped(s, e, kind)
        }
    }
    /// A `path` where it is used: `P<u8>::new` may be a value, so it is written as `P::<u8>::new`, which is the same
    /// everywhere.
    #[cold]
    fn turbo(&mut self, mut s: u32, e: u32) {
        let g = self.g;
        while s < e {
            let next =
                (s..e).find(|q| g.tok(*q).kind() == k::IDENT && *q + 1 < e && matches!(g.tok(*q + 1), k::LT | k::SHL));
            let Some(q) = next else { return self.copy(s, e) };
            let end = g.skip_angles(q + 1).min(e);
            self.copy(s, q + 1);
            self.own1(k::PATH);
            self.copy(q + 1, end);
            s = end;
        }
    }
    /// Is the statement at `q` a `let`?
    fn is_let(&self, mut q: u32) -> bool {
        while self.g.tok(q).kind() == k::NTO {
            q += 1;
        }
        if self.g.tok(q) == k::HASH {
            q = crate::collect::attrs(self.g, q).0;
        }
        self.g.tok(q) == kw(s::LET)
    }
    /// Is `q..e` a macro call and nothing else?
    fn is_call(&self, mut q: u32, e: u32) -> bool {
        let g = self.g;
        while q < e && matches!(g.tok(q).kind(), k::IDENT | k::KW | k::PATH) {
            q += 1;
        }
        q + 2 < e
            && g.tok(q).kind() == k::MACID
            && g.tok(q + 1) == k::BANG
            && matches!(g.tok(q + 2).kind(), k::LP | k::LB | k::LC)
            && q + 3 + g.tok(q + 2).payload() == e
    }
    /// Must this fragment, no longer an argument of a macro, stay in invisible brackets? Would the fragment that ends
    /// at `e` take in what is behind it: `0..`, `return`, `break 'a`, for instance the block in `for i in $e {}`? A
    /// lone `..` also says by its brackets whether it is a pattern.
    #[inline]
    fn open_end(&self, mut e: u32, kind: u32) -> bool {
        if !matches!(kind, fr::EXPR | fr::EXPR21 | fr::PAT | fr::PATP) {
            return false;
        }
        while self.g.tok(e - 1).kind() == k::NTC {
            e -= 1;
        }
        // `x @ $p` can only be a pattern.
        if self.pos > self.start && self.g.tok(self.pos - 1) == k::AT {
            return false;
        }
        let t = self.g.tok(e - 1);
        t == k::DOT2 || t == kw(s::RETURN) || t == kw(s::BREAK) || t.kind() == k::LIFE
    }
    fn needs(&self, s: u32, e: u32, kind: u32, mode: u32) -> bool {
        let g = self.g;
        let t = g.tok(s);
        if self.open_end(e, kind) {
            return true;
        }
        match kind {
            fr::EXPR | fr::EXPR21 | fr::LITERAL => {
                if t.kind() == k::LC && mode & (WRAP | STMT) == WRAP | STMT {
                    return true;
                }
                if e == s + 1 || matches!(t.kind(), k::LP | k::LB | k::NTO) && s + t.payload() + 1 == e {
                    return false;
                }
                if e == s + 2 && t.kind() == k::MINUS {
                    return mode & WRAP != 0;
                }
                // A call of a macro may stand where a pattern is read, and what was matched as an expression is only
                // one if it makes a literal.
                if mode & (SAFE | STMT) == SAFE {
                    return matches!(t.kind(), k::MACID | k::IDENT | k::KW | k::PATH) && self.is_call(s, e);
                }
                if t.kind() == k::NTO {
                    let mut q = s;
                    while g.tok(q).kind() == k::NTO {
                        q += 1;
                    }
                    if blocklike(g.tok(q)) {
                        return true;
                    }
                }
                if mode & STMT != 0 {
                    // `m! {..}` would be a statement by itself, and what it makes statements.
                    let mut q = s;
                    while q < e && matches!(g.tok(q).kind(), k::IDENT | k::KW | k::PATH) {
                        q += 1;
                    }
                    if q + 2 < e && g.tok(q).kind() == k::MACID && g.tok(q + 2).kind() == k::LC {
                        return true;
                    }
                }
                if blocklike(t) && mode & STMT != 0 {
                    return skim(g).block_like(s) != e;
                }
                mode & SAFE == 0
            }
            // Behind `&` and `*`, `dyn A + B` is no type by itself.
            fr::TY if t == kw(s::DYN) => mode & WRAP != 0 || (s..e).any(|q| g.tok(q) == k::PLUS),
            fr::TY | fr::PATH => mode & WRAP != 0,
            fr::BLOCK => mode & (WRAP | STMT) == WRAP | STMT,
            fr::PAT | fr::PATP => {
                mode & WRAP != 0 && {
                    let mut q = s;
                    loop {
                        if q >= e {
                            break false;
                        }
                        let t = g.tok(q);
                        if t == k::OR {
                            break true;
                        }
                        q += if opens(t) { t.payload() } else { 0 } + 1;
                    }
                }
            }
            _ => false,
        }
    }
    /// Copies tokens that are no longer arguments of a macro and have invisible brackets among them: of those, only the
    /// ones that are needed stay. `m`: the tokens are from the body of this macro.
    fn flat(&mut self, s: u32, e: u32, m: Option<&Macro>) {
        let g = self.g;
        let mut q = s;
        while q < e {
            let t = g.tok(q);
            self.need(1);
            let w = match m {
                Some(m) => self.own(m, q),
                None => self.from(q),
            };
            if !opens(t) {
                self.meet(t);
                let keep = t.kind() == k::MACID && g.tok(q + 1) == k::BANG && q + 1 < e;
                self.push(if keep { t } else { norm(t) }, w);
                if self.lines {
                    self.came(self.pos - 1, q, 1);
                }
                q += 1;
                continue;
            }
            let c = q + t.payload();
            if t.kind() == k::NTO {
                let kind = g.tok(c).payload();
                let u = g.tok(c + 1);
                let mode = if match kind {
                    fr::TY | fr::PATH => {
                        matches!(u, k::LT | k::SHL | k::PATH)
                            || u.kind() == k::LC && !(q > s && matches!(g.tok(q - 1).kind(), k::SEMI | k::LC | k::RC))
                    }
                    fr::PAT => q > s && matches!(g.tok(q - 1), k::AND | k::ANDAND | k::AT),
                    _ => matches!(u.kind(), k::DOT | k::LP | k::LB),
                } {
                    WRAP
                } else {
                    0
                };
                if !self.needs(q + 1, c, kind, mode) {
                    self.flat(q + 1, c, m);
                    q = c + 1;
                    continue;
                }
            } else if q >= s + 2 && g.tok(q - 1) == k::BANG && g.tok(q - 2).kind() == k::MACID && m.is_none() {
                self.copy(q, c + 1);
                q = c + 1;
                continue;
            }
            let at = self.pos - self.start;
            self.push(t.kind(), w);
            if self.lines {
                self.came(self.pos - 1, q, 1);
            }
            if t.kind() != k::NTO && q >= s + 2 && g.tok(q - 1) == k::BANG && g.tok(q - 2).kind() == k::MACID {
                for j in q + 1..c {
                    self.need(1);
                    let w = self.own(m.unwrap(), j);
                    self.push(g.tok(j), w);
                    if self.lines {
                        self.came(self.pos - 1, j, 1);
                    }
                }
            } else {
                self.flat(q + 1, c, m);
            }
            self.close(at, g.tok(c));
            // It is from there too: `stringify!` asks for the space behind it.
            if m.is_none() {
                self.set(self.pos - 1, g.tok(c), self.from(c));
            }
            if self.lines {
                self.came(self.pos - 1, c, 1);
            }
            q = c + 1;
        }
    }
}

// ---------------------------------------------------------------- macros that are not `macro_rules!`
impl X<'_> {
    fn native(&mut self, n: Native, call: u32, open: u32) -> (u32, u32) {
        let g = self.g;
        let (s, e) = (open + 1, open + g.tok(open).payload());
        let string = |b: &[u8]| tok(k::STR, g.new_str(b));
        let number = |n: usize| tok(k::INTBIG, g.new_text(format!("{n}u32").as_bytes()));
        let none = || {
            if s != e {
                fail(s, "this macro takes no arguments");
            }
        };
        let t = match n {
            Native::Stringify => string(g.text(s, e).as_bytes()),
            Native::Concat => {
                self.depth += 1;
                let mut b = vec![];
                for x in arguments(g, s, e) {
                    if self.piece(x.start, true, &mut b) != x.end {
                        fail(x.start, "expected a literal");
                    }
                }
                self.depth -= 1;
                string(&b)
            }
            Native::ConcatBytes => {
                if g.own(call) && !g.feature("concat_bytes") {
                    fail(call, "use of unstable library feature `concat_bytes`");
                }
                let (mut b, mut q) = (vec![], s);
                while q < e {
                    q = self.bytes(q, false, &mut b);
                    if q < e && g.tok(q) != k::COMMA {
                        fail(q, "expected `,`");
                    }
                    q += 1;
                }
                tok(k::BSTR, g.new_bytes(&b))
            }
            Native::Line => {
                none();
                self.g.note_lined(call);
                number(g.place(g.callpos(call)).0)
            }
            Native::Column => {
                none();
                self.g.note_lined(call);
                number(g.place(g.callpos(call)).1)
            }
            Native::File => {
                none();
                let q = g.srcpos(call);
                string(g.shown_path(g.cut(q).map_or(&g.path, |c| &c.file.path), q).as_bytes())
            }
            Native::ModulePath => {
                none();
                string(g.module_path(self.module).as_bytes())
            }
            Native::Cfg => {
                let mut q = s;
                let r = g.cfg(&mut q);
                if q < e && g.tok(q) == k::COMMA {
                    q += 1;
                }
                if q != e {
                    fail(q, "expected `)`");
                }
                kw(if r { s::TRUE } else { s::FALSE })
            }
            Native::CompileError => {
                let mut b = vec![];
                let q = self.piece(s, false, &mut b);
                if q < e && (q + 1 != e || g.tok(q) != k::COMMA) {
                    fail(q, "compile_error! takes 1 argument");
                }
                fail(call, String::from_utf8_lossy(&b).into_owned())
            }
            Native::CfgSelect => return self.select(call, s, e),
            Native::Include => {
                let p = self.one_str(call, s, e);
                let p = g.beside(call, &p);
                return self.include(call, &p);
            }
            Native::IncludeStr | Native::IncludeBytes => {
                let p = self.one_str(call, s, e);
                let p = g.beside(call, &p);
                let c = g
                    .asset(call, &format!("{}{p}", crate::load::TEXT), NONE)
                    .unwrap_or_else(|e| fail(call, format!("couldn't read `{p}`: {e}")));
                let b = &g.src[c.s..c.e];
                if matches!(n, Native::IncludeStr) {
                    if std::str::from_utf8(b).is_err() {
                        fail(call, format!("`{p}` wasn't a utf-8 file"));
                    }
                    string(b)
                } else {
                    tok(k::BSTR, g.new_bytes(b))
                }
            }
            Native::Env | Native::OptionEnv => {
                let opt = matches!(n, Native::OptionEnv);
                if !opt && !(1..3).contains(&arguments(g, s, e).len()) {
                    fail(call, "`env!()` takes 1 or 2 arguments");
                }
                let mut b = vec![];
                let mut q = self.piece(s, false, &mut b);
                let v = String::from_utf8_lossy(&b).into_owned();
                let mut say = vec![];
                if !opt && q + 1 < e && g.tok(q) == k::COMMA {
                    q = self.piece(q + 1, false, &mut say);
                }
                if q < e && (q + 1 != e || g.tok(q) != k::COMMA) {
                    fail(
                        q,
                        if opt {
                            "option_env! takes 1 argument"
                        } else {
                            "`env!()` takes 1 or 2 arguments"
                        },
                    );
                }
                let c = g
                    .asset(call, &format!("{}{v}", crate::load::ENV), NONE)
                    .unwrap_or_else(|e| fail(call, e));
                let set = !c.file.path.starts_with(crate::load::UNSET);
                let t = string(&g.src[c.s..c.e]);
                if opt {
                    self.begin(call, GLOBAL, 0, &[0]);
                    let name = |n: &str| tok(k::IDENT, g.sym_of(n, false));
                    let mut l = vec![kw(g.crates[0].dollar), k::PATH, name("option"), k::PATH, name("Option"), k::PATH];
                    // `None::<&'static str>`
                    if set {
                        l.push(name("Some"));
                    } else {
                        l.extend([
                            name("None"),
                            k::PATH,
                            k::LT,
                            k::AND,
                            tok(k::LIFE, s::STATIC),
                            tok(k::IDENT, s::TSTR),
                            k::GT,
                        ]);
                    }
                    for t in l {
                        self.own1(t);
                    }
                    if set {
                        let at = self.pos - self.start;
                        self.own1(k::LP);
                        self.own1(t);
                        self.close(at, k::RP);
                    }
                    return self.done(1);
                }
                if !set {
                    fail(
                        call,
                        if say.is_empty() {
                            format!("environment variable `{v}` not defined at compile time")
                        } else {
                            String::from_utf8_lossy(&say).into()
                        },
                    );
                }
                t
            }
            _ => unreachable!(),
        };
        self.begin(call, GLOBAL, 0, &[0]);
        self.own1(t);
        self.done(1)
    }
    #[cold]
    fn bang(&mut self, m: &Macro, call: u32, open: u32) -> (u32, u32) {
        if m.native != Native::Bang {
            fail(
                call,
                format!(
                    "expected macro, found {} `{}`",
                    if m.native == Native::Derive {
                        "derive macro"
                    } else {
                        "attribute macro"
                    },
                    self.g.name(m.name)
                ),
            );
        }
        let l: Vec<u32> = (open + 1..open + self.g.tok(open).payload()).collect();
        self.foreign(m, call, &[], &l, None)
    }
    /// What the program of `m` makes of the tokens at `a` (arguments of an attribute) and `b`: the first token of the
    /// expansion and its end. `front`: an item, and attributes of it that are to be before what the macro makes of it.
    pub fn foreign(&mut self, m: &Macro, call: u32, a: &[u32], b: &[u32], front: Option<(u32, &[u32])>) -> (u32, u32) {
        if self.depth >= self.g.limit() {
            fail(call, format!("recursion limit reached while expanding `{}`", self.g.name(m.name)));
        }
        let r = crate::pm::call(self.g, m, call, a, b, self.place(call), self.first);
        self.begin(call, GLOBAL, 0, &[0]);
        let (front, before) = front.map_or((&[][..], vec![]), |(p, l)| (l, self.g.same_items(p, &r.t)));
        self.need((r.t.len() + front.len() * before.len()) as u32);
        for (i, (t, s)) in r.t.iter().zip(&r.s).enumerate() {
            if before.contains(&i) {
                for (j, q) in front.iter().enumerate() {
                    let mut t = self.g.tok(*q);
                    // In a `cfg_attr` there is more between the brackets.
                    if opens(t) {
                        t = t.kind() | (front.iter().position(|x| *x == q + t.payload()).unwrap() - j << 6) as u32;
                    }
                    self.set(
                        self.pos,
                        t,
                        crate::pm::side(self.g, call, self.start, front, &[], crate::pm::SITES + j as u32),
                    );
                    self.pos += 1;
                }
            }
            self.set(self.pos, *t, crate::pm::side(self.g, call, self.start, a, b, *s));
            self.pos += 1;
        }
        crate::pm::note_edition(self.g, m, self.start, self.pos, call);
        self.done(1)
    }
    /// The comments that document something among the tokens at `first..end`: the token behind, and where the six
    /// tokens of an attribute that says the same are.
    pub fn docs(&mut self, first: u32, end: u32) -> Vec<(u32, u32)> {
        let g = self.g;
        // In expansions they are attributes already.
        let Some(c) = g.cut(first).filter(|_| first < X0) else {
            return vec![];
        };
        let mut s = if first == c.base {
            c.s
        } else {
            g.offset(first - 1) + g.raw_len(first - 1)
        };
        let e = g.offset(end - 1);
        let mark = |t: &[u8]| {
            t.starts_with(b"///") && t.get(3) != Some(&b'/')
                || t.starts_with(b"/**") && !matches!(t.get(3), Some(b'*' | b'/'))
        };
        if !g.src[s..e].windows(4).any(mark) {
            return vec![];
        }
        let mut l = vec![];
        self.begin(first, GLOBAL, 0, &[0]);
        for q in first..end {
            let e = g.offset(q);
            while s < e {
                let t = &g.src[s..e];
                if !t.starts_with(b"//") && !t.starts_with(b"/*") {
                    s += 1;
                    continue;
                }
                let mut n = 0;
                if t[1] == b'/' {
                    n = t.iter().position(|c| *c == b'\n').unwrap_or(t.len());
                    if n > 0 && t[n - 1] == b'\r' {
                        n -= 1;
                    }
                } else {
                    let mut d = 0;
                    loop {
                        if t[n..].starts_with(b"/*") {
                            d += 1;
                            n += 2;
                        } else if t[n..].starts_with(b"*/") {
                            d -= 1;
                            n += 2;
                            if d == 0 {
                                break;
                            }
                        } else {
                            n += 1;
                        }
                        if n >= t.len() {
                            break;
                        }
                    }
                }
                if mark(t) {
                    let v = tok(k::STR, g.syms.intern(key_of(&g.src, s, n) | 1 << 63, s as u32));
                    l.push((q, self.pos - self.start));
                    for t in [k::HASH, tok(k::LB, 4), tok(k::IDENT, s::DOC), k::EQ, v, k::RB] {
                        self.push(t, q);
                    }
                }
                s += n;
            }
            s = e + g.raw_len(q);
        }
        let at = self.done(1).0 - 2;
        l.iter().map(|x| (x.0, at + x.1)).collect()
    }
    /// The macro that the path at `p`, whose last name is at `q`, means for a derive or an attribute.
    #[cold]
    pub fn named(&self, p: u32, q: u32) -> Option<&'static Macro> {
        let (g, m) = (self.g, self.module);
        let sym = g.tok(q).payload();
        let mut r = Def::NONE;
        if p == q {
            if !self.uses.is_empty() {
                r = self.by_use(sym);
            }
            if r.is_none() {
                r = g.lexical(m, MACSYM | sym, 0);
            }
            if r.is_none() && g.mac.uses.peek() {
                r = g.names.get(g.crate_of(m), EXT | MACSYM | sym).ty;
            }
        } else {
            let mut a = p + (g.tok(p) == k::PATH) as u32;
            let mut x = if a != p {
                g.colons(m, a, g.tok(a).payload(), 0)
            } else {
                self.first(m, g.tok(a).payload())
            };
            a += 2;
            while a < q {
                let t = g.tok(a);
                x = if x.is_none() {
                    Def::NONE
                } else if t == kw(s::SUPER) {
                    g.up(x)
                } else {
                    g.member(x, t.payload(), 0, m)
                };
                a += 2;
            }
            if dk(x) == d::MOD {
                r = g.mac_at(di(x) as u32, sym, m, q).0;
            }
        }
        if dk(r) == d::MACRO {
            Some(g.mac_of(di(r)))
        } else {
            None
        }
    }
    /// `named` has not found the name at `q`: may an import here give it later, or is it certain that there is none?
    #[cold]
    pub fn may_import(&self, q: u32) -> bool {
        let (g, mut m) = (self.g, self.module);
        if g.mac.last.load(Relaxed) {
            return false;
        }
        // Before the first ones are entered nobody knows.
        if g.imports.len() == 0 {
            return true;
        }
        loop {
            if (0..g.imports.len()).any(|i| g.imports[i].module == m && g.imports[i].name == g.tok(q).payload()) {
                return true;
            }
            if !g.modules[m as usize].block {
                return false;
            }
            m = g.modules[m as usize].parent;
        }
    }
    /// What an argument of `concat_bytes!` at `q` adds to `out`; `inner`: an element of an array in there. Returns the
    /// token behind.
    #[cold]
    fn bytes(&mut self, q: u32, inner: bool, out: &mut Vec<u8>) -> u32 {
        let g = self.g;
        let t = g.tok(q);
        let close = q + t.payload();
        let whole = |end: u32, e: u32| {
            if end != e {
                fail(end, "expected a byte literal")
            }
        };
        match t.kind() {
            k::NTO => {
                whole(self.bytes(q + 1, inner, out), close);
                return close + 1;
            }
            k::MACID | k::IDENT | k::PATH if at_mac(g, q) => {
                let (s, e, after) = self.call(q);
                self.depth += 1;
                whole(self.bytes(s, inner, out), e);
                self.depth -= 1;
                return after;
            }
            k::BYTE => out.push(t.payload() as u8),
            k::BSTR if !inner => out.extend(str_bytes(g.lit(t.payload()), 0)),
            k::BSTR | k::LB if inner => fail(q, "cannot concatenate doubly nested array"),
            k::LB => {
                self.byte_array(q + 1, close, out);
                return close + 1;
            }
            k::INT | k::INTBIG if !inner => fail(q, "cannot concatenate numeric literals"),
            k::INT | k::INTBIG => {
                let (v, suffix) = if t.kind() == k::INT {
                    (t.payload() as u128, 0)
                } else {
                    int_lit(g.lit(t.payload()), 0).unwrap_or_else(|| fail(q, "invalid integer literal"))
                };
                if suffix != 0 && suffix != s::U8 {
                    fail(q, "numeric literal is not a `u8`");
                }
                if v > 255 {
                    fail(q, "numeric literal is out of bounds");
                }
                out.push(v as u8);
            }
            k::STR => fail(q, "cannot concatenate string literals"),
            k::FLOAT => fail(q, "cannot concatenate float literals"),
            k::CHAR => fail(q, "cannot concatenate character literals"),
            k::KW if t == kw(s::TRUE) || t == kw(s::FALSE) => fail(q, "cannot concatenate boolean literals"),
            _ => fail(q, "expected a byte literal"),
        }
        q + 1
    }
    /// The same for what is between brackets, `q..end`: elements, or one and how often.
    #[cold]
    fn byte_array(&mut self, mut q: u32, end: u32, out: &mut Vec<u8>) {
        let g = self.g;
        let mut semi = q;
        while semi < end && g.tok(semi) != k::SEMI {
            semi += if opens(g.tok(semi)) { g.tok(semi).payload() } else { 0 } + 1;
        }
        if semi < end {
            let mut n = semi + 1;
            while g.tok(n).kind() == k::NTO {
                n += 1;
            }
            let times = match g.tok(n).kind() {
                k::INT => g.tok(n).payload() as usize,
                k::INTBIG => int_lit(g.lit(g.tok(n).payload()), 0).map_or(0, |x| x.0 as usize),
                _ => fail(semi + 1, "repeat count is not a positive number"),
            };
            let mut b = vec![];
            if self.bytes(q, true, &mut b) != semi {
                fail(q, "expected a byte literal");
            }
            out.extend(b.repeat(times));
            return;
        }
        while q < end {
            q = self.bytes(q, true, out);
            if q < end && g.tok(q) != k::COMMA {
                fail(q, "expected `,`");
            }
            q += 1;
        }
    }
    /// The only argument, a string.
    fn one_str(&mut self, call: u32, s: u32, e: u32) -> String {
        if s == e {
            fail(call, format!("{}! takes 1 argument", self.g.name(self.g.tok(call).payload())));
        }
        let mut b = vec![];
        let q = self.piece(s, false, &mut b);
        if q < e && (q + 1 != e || self.g.tok(q) != k::COMMA) {
            fail(q, format!("{}! takes 1 argument", self.g.name(self.g.tok(call).payload())));
        }
        String::from_utf8_lossy(&b).into()
    }
    /// The items or the expression in the file `p`.
    fn include(&mut self, call: u32, p: &str) -> (u32, u32) {
        let g = self.g;
        let items = self.scope.is_some() && !self.expr;
        let c = g
            .asset(call, p, if items { self.module } else { NONE })
            .unwrap_or_else(|e| fail(call, format!("couldn't read `{p}`: {e}")));
        let (s, mut e) = (c.base, c.base + c.n);
        if !items {
            if s == e || !begins_expr(g.tok(s)) {
                fail(s, "expected expression");
            }
            let x = skim(g).frag(fr::EXPR, s);
            // A lint; what follows counts for nothing.
            if x != e && !g.writes("incomplete_include") {
                fail(call, "include macro expected single expression in source");
            }
            e = x;
        }
        self.begin(call, GLOBAL, 0, &[0]);
        self.flat(s, e, None);
        self.done(1)
    }
    /// `cfg_select!`: what the first branch that holds has in its braces, or its expression.
    fn select(&mut self, call: u32, s: u32, e: u32) -> (u32, u32) {
        let g = self.g;
        let (mut q, mut hit) = (s, None);
        while q < e {
            let on = if g.tok(q) == kw(s::UNDERSCORE) {
                q += 1;
                true
            } else {
                g.cfg(&mut q)
            };
            if q >= e || g.tok(q) != k::FATARROW {
                fail(q, "expected `=>`");
            }
            q += 1;
            if q >= e {
                fail(q, "expected expression, found the end of the macro call");
            }
            let (a, b);
            if g.tok(q).kind() == k::LC {
                a = q + 1;
                b = q + g.tok(q).payload();
                q = b + 1;
                if q < e && g.tok(q) == k::COMMA {
                    q += 1;
                }
            } else {
                a = q;
                b = skim(g).frag(fr::EXPR, q);
                q = b;
                if q < e {
                    if g.tok(q) == k::COMMA {
                        q += 1;
                    } else if !blocklike(g.tok(a)) {
                        fail(q, "expected `,`");
                    }
                }
            }
            if on && hit.is_none() {
                hit = Some((a, b));
            } else if g.tok(a - 1).kind() == k::LC {
                g.cut_group(a - 1);
            }
        }
        let Some((a, b)) = hit else {
            fail(call, "none of the predicates in this `cfg_select` evaluated to true")
        };
        self.begin(call, GLOBAL, 0, &[0]);
        self.flat(a, b, None);
        self.done(1)
    }
    /// The literal at `q`, or what a macro called there expands to, as text; returns the position after it. `any`: not
    /// only strings.
    pub fn piece(&mut self, q: u32, any: bool, out: &mut Vec<u8>) -> u32 {
        let g = self.g;
        let t = g.tok(q);
        if t.kind() == k::NTO {
            let e = q + t.payload();
            if self.piece(q + 1, any, out) != e {
                fail(q, "expected a literal");
            }
            return e + 1;
        }
        if t.kind() == k::MACID || matches!(t.kind(), k::IDENT | k::PATH | k::KW) && at_mac(g, q) {
            let (s, e, after) = self.call(q);
            self.depth += 1;
            if self.piece(s, any, out) != e {
                fail(q, "expected a literal");
            }
            self.depth -= 1;
            return after;
        }
        if t.kind() == k::STR {
            out.extend(str_bytes(g.lit(t.payload()), 0));
            return q + 1;
        }
        if !any {
            fail(q, "argument must be a string literal");
        }
        let neg = t == k::MINUS;
        if neg {
            out.push(b'-');
        }
        let q = q + neg as u32;
        let t = g.tok(q);
        match t.kind() {
            k::INT => out.extend(t.payload().to_string().as_bytes()),
            k::INTBIG => {
                let Some((v, _)) = int_lit(g.lit(t.payload()), 0) else {
                    fail(q, "invalid integer literal")
                };
                out.extend(v.to_string().as_bytes());
            }
            k::FLOAT => {
                let Some((v, _)) = float_lit(g.lit(t.payload()), 0) else {
                    fail(q, "invalid suffix for float literal")
                };
                out.extend(v.as_bytes());
            }
            k::CHAR if !neg => out.extend(char::from_u32(t.payload()).unwrap_or('?').to_string().as_bytes()),
            k::KW if !neg && (t == kw(s::TRUE) || t == kw(s::FALSE)) => out.extend(g.name(t.payload()).as_bytes()),
            _ => fail(q, "expected a literal"),
        }
        q + 1
    }
}

/// What an item says that has no `;` behind the token that it tells, see `G::no_semi`.
pub const NO_SEMI: &str = "no `;`";

/// Name, opening bracket and position after the `macro_rules!` at `p`.
pub fn rules(g: &G, p: u32) -> (u32, u32, u32) {
    let n = g.tok(p + 2);
    if !matches!(n.kind(), k::IDENT) {
        fail(p + 2, "expected identifier");
    }
    if !matches!(g.tok(p + 3).kind(), k::LP | k::LB | k::LC) {
        fail(p + 3, "expected one of `(`, `[`, or `{`");
    }
    let e = p + 3 + g.tok(p + 3).payload() + 1;
    if g.tok(p + 3).kind() == k::LC {
        return (n.payload(), p + 3, e);
    }
    if g.tok(e) != k::SEMI {
        fail(e, "expected `;`");
    }
    (n.payload(), p + 3, e + 1)
}
/// The same for `macro` at `p`.
pub fn decl(g: &G, p: u32) -> (u32, u32, u32) {
    let (n, t) = (g.tok(p + 1), g.tok(p + 2));
    if n.kind() != k::IDENT {
        fail(p + 1, "expected identifier");
    }
    let e = p + 2 + t.payload() + 1;
    match t.kind() {
        k::LC => (n.payload(), p + 2, e),
        k::LP if g.tok(e).kind() == k::LC => (n.payload(), p + 2, e + g.tok(e).payload() + 1),
        k::LP => fail(e, "expected `{`"),
        _ => fail(p + 2, "expected one of `(` or `{`"),
    }
}

/// Lexes the macros of `core` behind the source: `src` is the source, `end` the end of the space for its text, `out`
/// where the tokens go. Returns the number of tokens.
pub fn lex_prelude(src: crate::atoms::Text, end: usize, out: &mut [u32], syms: &Syms) -> usize {
    src.put(end, PRELUDE.as_bytes());
    let all = &src[..end + PRELUDE.len() + 128];
    let n = lex(all, end, end + PRELUDE.len(), out, syms, None, None).unwrap_or_else(|e| panic!("prelude: {}", e.1));
    assert!(n < PTOKS);
    for t in &mut out[..n] {
        if *t == odd::TILDE {
            *t = odd::TRAP;
        }
    }
    n
}
/// Room for the tokens of `PRELUDE`.
pub const PTOKS: usize = 512;
/// Is `q` a token of `PRELUDE`? They lie behind those of all crates, but belong to core.
#[inline]
pub fn in_prelude(q: u32) -> bool {
    (X0 - PTOKS as u32..X0).contains(&q)
}

// The word where `G::around` was last.
thread_local! { static NEAR: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
impl G {
    /// The macro `sym` that module `m` has without a `use`: by `#[macro_use] extern crate`, of the prelude or built in.
    fn global_mac(&self, m: u32, sym: u32) -> Def {
        if self.mac.uses.peek() {
            let x = self.names.get(self.root.peek(), EXT | MACSYM | sym).ty;
            if x.is_some() {
                return x;
            }
        }
        let p = self.prel_in(m);
        let x = if p != 0 && p != NONE {
            self.lookup(p, MACSYM | sym, 0)
        } else {
            Def::NONE
        };
        if x.is_some() {
            x
        } else {
            self.names.get(CORE, MACSYM | sym).ty
        }
    }
    /// The macro `sym` of module `x`, named in module `m` at `q`.
    fn mac_at(&self, x: u32, sym: u32, m: u32, q: u32) -> (Def, u32) {
        let (r, v) = self.lookup_vis(x, MACSYM | sym, 0, m);
        // A `use` may still mean the fn or type of that name.
        if !self.sees(v, m)
            && [0, 1].iter().any(|n| {
                let (d, v) = self.lookup_vis(x, sym, *n, m);
                d.is_some() && self.sees(v, m)
            })
        {
            return (Def::NONE, v);
        }
        // An item that waits for its derives may have the name, too.
        if !self.sees(v, m) && self.mac.procs.peek() && !self.mac.last.load(Relaxed) {
            return (Def::NONE, v);
        }
        if !self.sees(v, m) {
            fail(q, format!("macro import `{}` is private", self.name(sym)));
        }
        (r, v)
    }
    /// The module in which to look up `sym` at `q`, for code in module `m`: if a `macro` wrote it, that of the `macro`,
    /// unless there is no such name in it but one around the call that a `macro` wrote, too. Items have no other
    /// hygiene.
    #[inline]
    pub fn near(&self, q: u32, m: u32, sym: u32) -> u32 {
        if q < X0 || !self.mac.decls.peek() {
            m
        } else {
            self.near1(q, m, sym)
        }
    }
    #[cold]
    fn near1(&self, q: u32, m: u32, sym: u32) -> u32 {
        if let Some(w) = self.scribe(q) {
            let h = self.names.get(0, crate::glob::BLOCK | w & !CTX).ty;
            if h.is_some() {
                let h = di(h) as u32;
                if [(sym, 0), (sym, 1), (MACSYM | sym, 0)]
                    .into_iter()
                    .any(|(sym, ns)| self.lookup(h, sym, ns).is_some())
                {
                    return h;
                }
            }
        }
        let s = self.site(q, m);
        if s == m
            || matches!(sym, s::CRATE | s::SELF | s::SUPER)
            || self.first(s, sym, 0).is_some()
            || self.scoped(s, sym, 1).is_some()
            || self.scoped(s, MACSYM | sym, 0).is_some()
        {
            return s;
        }
        // Code of a library: that has looked at it.
        if m < self.root.peek() {
            return m;
        }
        let mut x = m;
        loop {
            if self.mac.own.contains(&(x, sym)) || self.mac.own.contains(&(x, 0)) {
                return m;
            }
            if !self.modules[x as usize].block {
                return s;
            }
            x = self.modules[x as usize].parent;
        }
    }
    /// The module of the `macro` that wrote the token at `q`, or `m`. What a `macro_rules!` writes counts as written
    /// where it is called.
    #[cold]
    pub fn site(&self, q: u32, m: u32) -> u32 {
        self.scribe(q).map_or(m, |w| self.tok((w & !CTX) + 1).payload() - HYGIENIC)
    }
    /// The context of the token at `q` or of the innermost call around it that a `macro` wrote.
    #[cold]
    pub fn scribe(&self, mut q: u32) -> Option<u32> {
        loop {
            let w = self.ctx(q);
            if w == 0 {
                return None;
            }
            let at = self.tok((w & !CTX) + 1).payload();
            if at >= HYGIENIC && at != GLOBAL {
                return Some(w);
            }
            q = self.tok(w & !CTX);
        }
    }
    /// Is `x` in a rule the raw string that the text of the comment `t` stands for?
    #[cold]
    fn same_doc(&self, x: u32, t: u32) -> bool {
        if x.kind() != k::STR || t.kind() != k::STR {
            return false;
        }
        let (a, b) = (self.lit(x.payload()), self.lit(t.payload()));
        b[0] == b'/' && matches!(a[0], b'r' | b'/') && str_bytes(a, 0) == str_bytes(b, 0)
    }
    /// The token `t` at `q`, as it is compared with that of a pattern: `r#a` is another than `a`.
    #[inline]
    fn rawed(&self, t: u32, q: u32) -> u32 {
        if t.kind() == k::IDENT && self.is_raw(q) {
            t | 1 << 31
        } else {
            t
        }
    }
    /// Is the name or lifetime at `q` written with an `r#`?
    pub fn is_raw(&self, q: u32) -> bool {
        let t = norm(self.tok(q));
        let start: &[u8] = match t.kind() {
            k::IDENT => b"r#",
            k::LIFE => b"'r#",
            _ => return false,
        };
        self.syms.raws.load(Relaxed) & crate::lex::raw_bit(t.payload()) != 0 && self.has_raw_sign(q, t, start)
    }
    #[cold]
    fn has_raw_sign(&self, q: u32, t: u32, start: &[u8]) -> bool {
        if q < X0 {
            // A token that is made has the place of another one.
            return norm(self.tok(q)) == t && self.src[self.offset(q)..].starts_with(start);
        }
        let w = self.marked_side(q);
        w & RAW != 0 || w & CTX == 0 && self.has_raw_sign(w, t, start)
    }
    /// The `side` word of a token in an expansion.
    #[inline]
    pub fn sidew(&self, q: u32) -> u32 {
        self.marked_side(q) & !RAW
    }
    /// The same with `RAW`, for whoever copies the token.
    #[inline]
    pub fn marked_side(&self, q: u32) -> u32 {
        self.side.get(q as usize)
    }
    /// Is the token at `q` the second half of a `<-` or `...`?
    pub fn is_second_half(&self, q: u32) -> bool {
        matches!(self.tok(q), half::MINUS | half::DOT)
    }
    /// The context of the token at `q`: 0 if it was written outside of macros.
    #[inline]
    pub fn ctx(&self, q: u32) -> u32 {
        if q < X0 {
            return 0;
        }
        let w = self.sidew(q);
        if w & CTX == 0 {
            0
        } else {
            w
        }
    }
    /// Goes back from expansion to call until the position is less than `lim`.
    pub fn root(&self, mut q: u32, lim: u32) -> u32 {
        while q >= lim.max(X0) {
            let w = self.sidew(q);
            q = if w & CTX == 0 { w } else { self.tok(w & !CTX) };
        }
        q
    }
    /// The position in the source that the token at `q` comes from, or of the outermost call if it was written in a
    /// macro.
    pub fn srcpos(&self, q: u32) -> u32 {
        if q == NONE {
            q
        } else {
            self.root(q, 0)
        }
    }
    /// Texts have numbers for the parameters of types: gives them their names.
    #[cold]
    fn name_params(&self, e: &mut CompileError) {
        let at = e.tok;
        let named = |text: &mut String| *text = crate::wording::with_names(self, text, at);
        named(&mut e.msg);
        if let Some(more) = &mut e.more {
            named(&mut more.label);
            more.wanted.iter_mut().for_each(named);
            more.beside.iter_mut().for_each(|place| named(&mut place.label));
            for remark in &mut more.remarks {
                named(&mut remark.text);
                remark.places.iter_mut().for_each(|place| named(&mut place.label));
            }
        }
    }
    /// There is no `;` behind `q`: that is missed at the end of the first line behind which an item or nothing more
    /// comes.
    #[cold]
    fn no_semi(&self, mut q: u32) -> u32 {
        let ends = |q: u32| {
            let t = self.tok(q);
            matches!(t.kind(), k::EOF | k::RC | k::HASH)
                || t.kind() == k::KW
                    && matches!(
                        t.payload(),
                        s::CONST
                            | s::FN
                            | s::LET
                            | s::STATIC
                            | s::STRUCT
                            | s::ENUM
                            | s::TYPE
                            | s::TRAIT
                            | s::IMPL
                            | s::USE
                            | s::MOD
                            | s::PUB
                            | s::EXTERN
                    )
        };
        let line = |q: u32| self.place(self.srcpos(q)).0;
        while !(ends(q) && (self.tok(q) == k::EOF || line(q) != line(q - 1))) {
            q += if opens(self.tok(q)) { self.tok(q).payload() } else { 0 } + 1;
        }
        q
    }
    /// Moves the error to the source: `tok` to the outermost call, `at` to where a macro of this crate has the token,
    /// if one does.
    #[cold]
    pub fn blame(&self, e: &mut CompileError) {
        if std::mem::replace(&mut e.placed, true) {
            return;
        }
        self.name_params(e);
        if e.msg == NO_SEMI {
            *e = CompileError::new(self.no_semi(e.tok), "expected `;`");
        }
        if e.at.is_none() && e.tok < X0 && e.msg.starts_with("malformed `") {
            let name = e.tok;
            *e =
                crate::fail::guard(|| crate::malformed::explained(self, e.clone(), name)).unwrap_or_else(|_| e.clone());
        }
        if e.at.is_none() && e.tok != NONE {
            let begins = e.more.as_ref().and_then(|more| more.begins);
            e.tok = begins.unwrap_or_else(|| crate::spans::begin(self, &e.msg, e.tok));
        }
        let q = e.tok;
        e.tok = self.srcpos(q);
        if e.at.is_some() || q == NONE {
            return;
        }
        e.spot = e.tok;
        let mut q = q;
        // The text is wrong: who reads on in it to guess what was meant may run into an error of its own.
        let known = crate::fail::guard(|| crate::mistakes::known_mistake(self, &e.msg, q)).unwrap_or(None);
        if let Some((_, at)) = known {
            q = at;
            e.tok = self.srcpos(at);
            e.spot = e.tok;
            crate::mistakes::mark_parentheses(self, e, at);
        }
        // An error that says all itself has no more words for the place either.
        let is_said = e.more.as_ref().is_some_and(|more| more.is_unlabelled);
        let found = match known {
            Some((msg, _)) => msg,
            None if is_said => e.msg.clone(),
            None => crate::wording::with_found(self, &e.msg, q),
        };
        let written = std::mem::replace(&mut e.msg, found);
        // What is missing at the end of a line, or of the file, is behind what is there.
        if q < X0 && q > 1 && q >= self.base.tok + 2 && self.mine(q - 2) {
            let more = matches!(self.tok(q).kind(), k::COMMA | k::COLON | k::EQ | k::FATARROW | k::DOT | k::RP | k::RB);
            let ends = self.tok(q).kind() == k::EOF
                || !more
                    && (written == "expected `;`"
                        || written == "expected `,`"
                        || written.starts_with("expected `;` or"))
                    && self.place(q - 1).0 != self.place(q).0;
            if ends && !is_said {
                e.tok = q - 1;
                e.spot = q - 1;
                e.at = self.cut(q - 1).map(|c| (c.file, self.offset(q - 1)));
            }
            return;
        }
        if q < X0 {
            return;
        }
        if self.tok(q).kind() == k::IDENT && self.tok(e.tok).kind() == k::STR {
            // `x` of `{x}` in a text.
            let name = self.name(self.tok(q).payload());
            if let Some(place) = crate::placeholders::name_in_text(self, e.tok, name) {
                e.at = self.cut(e.tok).map(|c| (c.file, place.start));
                e.spot = 0;
                e.more.get_or_insert_default().in_text.push(place);
                return;
            }
        }
        let q = self.of_macro(q, &e.msg);
        if let Ok(p) = guard(|| self.text_of(q)) {
            if p != e.tok {
                e.spot = p;
                e.at = self.cut(p).map(|c| (c.file, self.offset(p)));
            }
        }
    }
    /// The token to blame instead of the one at `q` in an expansion, where a macro and its arguments wrote what is
    /// wrong together: one of the macro.
    #[cold]
    fn of_macro(&self, q: u32, msg: &str) -> u32 {
        let given = |q: u32| self.sidew(q) & CTX == 0;
        if msg.starts_with("unexpected end of an item") {
            let mut p = q - 1;
            while p > X0 && q - p < 32 && (given(p) || matches!(self.tok(p).kind(), k::NTO | k::NTC)) {
                p -= 1;
            }
            return if given(p) { q } else { p };
        }
        // `mod $i;` and `struct $i;` as a whole.
        if (msg.starts_with("cannot declare a file module") || msg.ends_with("is defined multiple times"))
            && given(q)
            && self.tok(q - 1).kind() == k::KW
            && !given(q - 1)
        {
            return q - 1;
        }
        // `$e` as a whole.
        if self.tok(q).kind() == k::NTO && msg.starts_with("non-exhaustive patterns") {
            return q + 1;
        }
        // `$s::V`, a value.
        if msg.starts_with("mismatched types") && given(q) && self.tok(q + 1) == k::PATH && !given(q + 1) {
            return q + 1;
        }
        q
    }
    /// Where character `n` of the value of the string literal `q` is in the source.
    #[cold]
    pub fn within_string(&self, q: u32, n: usize) -> Option<(&'static crate::load::File, usize)> {
        let cut = self.cut(q)?;
        let start = self.offset(q);
        let text = std::str::from_utf8(&self.src[start..cut.e]).ok()?;
        let quote = text.find('"')?;
        let raw = text.starts_with('r');
        if !raw && quote != 0 || raw && text[1..quote].contains(|c| c != '#') {
            return None;
        }
        let mut chars = text[quote + 1..].char_indices().peekable();
        let mut left = n;
        while let Some((at, c)) = chars.next() {
            if !raw && c == '\\' && chars.peek().is_some_and(|x| x.1 == '\n' || x.1 == '\r') {
                while chars.next_if(|x| x.1.is_ascii_whitespace()).is_some() {}
                continue;
            }
            if left == 0 {
                return Some((cut.file, start + quote + 1 + at));
            }
            left -= 1;
            if raw || c != '\\' {
                continue;
            }
            match chars.next()?.1 {
                'x' => {
                    chars.nth(1)?;
                }
                'u' => while chars.next()?.1 != '}' {},
                _ => {}
            }
        }
        None
    }
    /// The same as `srcpos`; the name of a macro stands for its whole path.
    #[inline(never)]
    pub fn callpos(&self, q: u32) -> u32 {
        let mut q = self.srcpos(q);
        if q != NONE && q > 2 && self.tok(q).kind() == k::MACID {
            while self.tok(q - 1).kind() == k::PATH {
                q -= 1;
                if matches!(self.tok(q - 1).kind(), k::IDENT | k::KW) {
                    q -= 1;
                }
            }
        }
        q
    }
    /// The last `fn` at or before `q`, or 0. If a fn that is written has its name or its parameters there it is its
    /// own; who has a `Func` asks `fn_word`.
    pub fn word_before(&self, mut q: u32) -> u32 {
        while q != 0 && self.tok(q) != kw(s::FN) {
            q -= 1;
        }
        q
    }
    /// The `fn` of `f`. The compiler's own have none, and those that are derived: these have the place of their type,
    /// and what is written before that belongs to others.
    pub fn fn_word(&self, f: &Func) -> Option<u32> {
        if f.derived() {
            return None;
        }
        Some(self.word_before(f.sig)).filter(|word| *word != 0)
    }
    /// Where `f` begins, at its first qualifier, or 0 if it has no text.
    #[cold]
    pub fn fn_start(&self, f: &Func) -> u32 {
        let Some(mut q) = self.fn_word(f) else {
            return 0;
        };
        loop {
            let t = self.tok(q - 1);
            if t.kind() == k::KW && matches!(t.payload(), s::UNSAFE | s::CONST | s::ASYNC | s::EXTERN | s::PUB)
                || t.kind() == k::STR
                || t.kind() == k::IDENT && matches!(self.name(t.payload()), "safe" | "default" | "gen")
            {
                q -= 1;
            } else if t.kind() == k::RP {
                let mut p = q - 1;
                while self.tok(p).kind() != k::LP {
                    p -= 1;
                }
                if self.tok(p - 1) != kw(s::PUB) {
                    return q;
                }
                q = p - 1;
            } else {
                return q;
            }
        }
    }
    /// The edition of the crate where the token at `q` was written.
    pub fn edition_of(&self, q: u32) -> &str {
        if let Some(y) = crate::pm::edition(self, q) {
            return y;
        }
        let q = self.written(q);
        if q >= X0 - PTOKS as u32 {
            return self.edition(q);
        }
        let y = &self.crate_at(q).edition;
        // The runtime module is as it is, whatever the program says.
        if &y[..] >= "2024" && self.cut(q).is_some_and(|c| c.file.rank.load(Relaxed) == crate::load::RUNTIME) {
            return "2021";
        }
        y
    }
    /// The edition by which the path at `q` is read as a type. rustc takes the one of the first token, which for a
    /// `$x:path` is the `$x` of the macro: `Option<&$x>` in a macro of 2018 may be given a trait without a `dyn`.
    #[cold]
    pub fn edition_of_type(&self, q: u32) -> &str {
        match self.path_variable(q) {
            Some(rules) => self.edition_of(rules),
            None => self.edition_of(q),
        }
    }
    /// The rules of the macro that put its variable of kind `path` at `q`.
    fn path_variable(&self, q: u32) -> Option<u32> {
        if q < X0 || self.sidew(q) & CTX != 0 {
            return None;
        }
        let head = self.head_of(q)?;
        let open = self.body_of(head).open;
        if open == 0 || q <= head + 2 {
            return None;
        }
        // The variable is where the rule goes on behind the token in front; a bracket is not found by itself.
        let mut dollar = self.in_body(q - 1, head)? + 1;
        while opens(self.tok(dollar)) {
            dollar += 1;
        }
        if self.tok(dollar) != odd::DOLLAR {
            return None;
        }
        let name = self.tok(dollar + 1);
        let is_path = |p: u32| {
            self.tok(p) == odd::DOLLAR
                && self.tok(p + 1) == name
                && self.tok(p + 2) == k::COLON
                && self.name(self.tok(p + 3).payload()) == "path"
        };
        (open..dollar).any(is_path).then_some(open)
    }
    /// The token that a macro copied to `q`: in its own text or in its arguments.
    pub fn written(&self, mut q: u32) -> u32 {
        while q >= X0 {
            q = self.writer(q);
        }
        q
    }
    /// Where this crate has the token at `q`: in the innermost macro of its own that wrote it, else in the call.
    pub fn text_of(&self, q: u32) -> u32 {
        self.text_in(q, |open| self.own(open))
    }
    /// The same, but a macro of a library counts too.
    pub fn text_of_any(&self, q: u32) -> u32 {
        self.text_in(q, |_| true)
    }
    /// The same for the macros whose text begins at a token for which `counts` holds.
    fn text_in(&self, q: u32, counts: impl Fn(u32) -> bool) -> u32 {
        let mut p = q;
        while p >= X0 && p != NONE {
            let w = self.sidew(p);
            if w & CTX == 0 {
                p = w;
                continue;
            }
            let c = w & !CTX;
            let Some(head) = self.head_of(p) else {
                return self.srcpos(q);
            };
            // Whoever passes on an argument leaves the word that it has.
            let passed = c > head || self.tok(c) != self.tok(head) || self.body_of(c) != self.body_of(head);
            let open = self.body_of(head).open;
            let of_source = (open >= X0 || open < X0 - PTOKS as u32) && counts(open);
            p = match () {
                _ if open == 0 && passed => self.in_args(p, head),
                _ if open != 0 && (passed || of_source) => self.in_body(p, head),
                _ => None,
            }
            .unwrap_or(self.tok(head));
        }
        p
    }
    /// Where the token at `q` was written if a macro wrote it, or 0. Only with `lines`.
    pub fn source_of(&self, q: u32) -> u32 {
        if q < X0 {
            return q;
        }
        debug_assert!(((q - X0) as usize) < XMAX, "no position: {q:#x}");
        match self.sources.get((q - X0) as usize) {
            0 => {
                let w = self.sidew(q);
                if w & CTX == 0 {
                    self.source_of(w)
                } else {
                    0
                }
            }
            s => s,
        }
    }
    /// Where the token at `q` is for debuggers, as rustc's `walk_chain_collapsed` has it: at the outermost call of a
    /// macro that is of another crate than the call, or that the compiler has itself; without such a one where it is
    /// written, be that in a macro.
    #[cold]
    pub fn seen_at(&self, q: u32) -> u32 {
        let (mut p, mut own) = (q, NONE);
        while p >= X0 && p != NONE {
            let w = self.sidew(p);
            if w & CTX == 0 {
                p = w;
                continue;
            }
            let (call, open) = (self.tok(w & !CTX), self.body_of(w).open);
            let local = open != 0
                && !(X0 - PTOKS as u32..X0).contains(&open)
                && self.crate_at(open).root == self.crate_at(call).root;
            if !local {
                own = NONE;
            } else if own == NONE {
                own = match self.source_of(p) {
                    0 => self.written(p),
                    s => s,
                };
            }
            p = call;
        }
        if own != NONE {
            own
        } else {
            p
        }
    }
    /// The last of the contexts in front of the expansion that the token at `q` is in.
    pub fn head_of(&self, q: u32) -> Option<u32> {
        (X0..q).rev().find(|h| self.tok(*h).kind() == 63).map(|h| h - 1)
    }
    /// The next `=` behind `q` that is not in brackets.
    #[cold]
    pub fn skip_eq(&self, mut q: u32) -> Option<u32> {
        loop {
            match self.tok(q).kind() {
                k::EQ => return Some(q),
                k::SEMI | k::EOF | k::RP | k::RB | k::RC => return None,
                _ => {}
            }
            q += if opens(self.tok(q)) { self.tok(q).payload() } else { 0 } + 1;
        }
    }
    /// The brackets with the arguments of the call at `q`.
    fn args_of(&self, mut q: u32) -> (u32, u32) {
        while !opens(self.tok(q)) {
            q += 1;
        }
        (q, q + self.tok(q).payload())
    }
    /// The token at `q` among the arguments of a macro that the compiler has itself: the first that looks like it.
    fn in_args(&self, q: u32, head: u32) -> Option<u32> {
        let (open, end) = self.args_of(self.tok(head));
        (open + 1..end).find(|p| self.tok(*p) == self.tok(q) && *p >= X0 && self.sidew(*p) == self.sidew(q))
    }
    /// From where the macro whose expansion has the token at `q` took it: from its rules or its arguments. An expansion
    /// does not note that, so it is made once more. `head`: the last of its contexts.
    fn in_body(&self, q: u32, head: u32) -> Option<u32> {
        let (call, open) = (self.tok(head), self.body_of(head).open);
        let again = || {
            let mut m = define(self, self.tok(call).payload(), open, GLOBAL, 0);
            let ctxs = std::mem::take(&mut m.ctxs);
            let mut x = X::of_evaluator(self);
            x.marks = true;
            let made = x.expand_marked(&m, call, self.args_of(call), &ctxs);
            let r = made.and_then(|(first, end)| self.made_from(first + (q - head - 2), first, end, q));
            // Nobody asks for it again: with many warnings there are thousands of these, all in one place.
            x.put_aside();
            r
        };
        crate::glob::guard(again).ok().flatten()
    }
    /// From where the token at `p` of the expansion `first..end` with marks is, which has to be the one at `q`.
    fn made_from(&self, mut p: u32, first: u32, end: u32, q: u32) -> Option<u32> {
        if p >= end || self.tok(p) != self.tok(q) {
            return None;
        }
        // Brackets have no mark.
        while p >= first && self.sidew(p) & CTX != 0 {
            p -= 1;
        }
        (p >= first).then(|| self.sidew(p))
    }
    /// Where the token at `q` is written if that is in the source or an argument of a macro, and not in a macro.
    pub fn given(&self, mut q: u32) -> Option<u32> {
        while q >= X0 {
            let w = self.sidew(q);
            if w & CTX != 0 {
                return None;
            }
            q = w;
        }
        Some(q)
    }
    /// The same for one step: from where the last macro has the token at `q`.
    pub fn writer(&self, q: u32) -> u32 {
        let w = self.sidew(q);
        if w & CTX == 0 {
            w
        } else {
            match self.body_of(w).open {
                0 => self.tok(w & !CTX),
                o => o,
            }
        }
    }
    /// Byte offset of the token at `q` in the source.
    pub fn offset(&self, q: u32) -> usize {
        // The stretch of source that was looked at last: its word; whose, its first token, and where those in it are.
        thread_local! {
            static LAST: std::cell::RefCell<(usize, u32, Vec<u32>)> = const { std::cell::RefCell::new((0, 0, vec![])) };
        }
        let Some(c) = self.cut(q) else { return 0 };
        match self.put(q) {
            0 => {}
            p => return p,
        }
        if let Some(v) = c.offs.get() {
            return v.get((q - c.base) as usize).map_or(c.e, |p| *p as usize);
        }
        let (n, s, m, e) = NEAR.with(|near| self.around(c, q - c.base, near));
        LAST.with_borrow_mut(|(of, first, l)| {
            if *of != self.id || q < *first || q - *first >= l.len() as u32 {
                (*of, *first) = (self.id, c.base + n);
                l.clear();
                self.positions(c, s, e, l);
                // A documentation comment in the arguments of a macro is an attribute there, which only shows from
                // their start.
                if l.len() as u32 != m - n {
                    l.clear();
                    return c
                        .offs
                        .get_or_init(|| {
                            let mut l = vec![];
                            self.positions(c, c.s, c.e, &mut l);
                            l
                        })
                        .get((q - c.base) as usize)
                        .map_or(c.e, |p| *p as usize);
                }
            }
            l.get((q - *first) as usize).map_or(c.e, |p| *p as usize)
        })
    }
    /// The value of the call at `call` depends on where it is.
    fn note_lined(&self, call: u32) {
        if self.win.no != 0 {
            self.lined.lock().unwrap().push(self.srcpos(call));
        }
    }
    /// Is `offset` right for all tokens? For those of the library in the image only with `DERUST_PLACES`: they are the
    /// same for every program, and there are thousands of times as many.
    #[cfg(debug_assertions)]
    pub fn check_places(&self) {
        let all = std::env::var_os("DERUST_PLACES").is_some();
        for c in self.files.all() {
            if c.base < self.base.tok && !all {
                continue;
            }
            let mut l = vec![];
            self.positions(c, c.s, c.e, &mut l);
            // `line` begins at the start of the line each time, which takes a minute if there is 1 MB of numbers on ten
            // of them. So it is asked now and then, and in between each goes on from the one before.
            let mut right: Vec<(usize, usize)> = vec![];
            for (i, p) in l.iter().map(|p| *p as usize).enumerate() {
                let next = match right.last() {
                    Some((line, col)) if i % 1000 != 0 && p + 1 < c.file.e => {
                        let text = &self.src[l[i - 1] as usize..p];
                        let chars = |t: &[u8]| t.iter().filter(|b| **b as i8 >= -64).count();
                        match text.iter().rposition(|b| *b == b'\n') {
                            Some(at) => {
                                (line + text.iter().filter(|b| **b == b'\n').count(), 1 + chars(&text[at + 1..]))
                            }
                            None => (*line, col + chars(text)),
                        }
                    }
                    _ => self.line(c.file, p),
                };
                right.push(next);
            }
            for i in (0..c.n).step_by(7).chain(0..c.n) {
                let place = self.place(c.base + i);
                assert_eq!(place, right[i as usize], "line of token {i} of {}", c.file.path);
            }
            for i in 0..c.n {
                assert_eq!(
                    self.offset(c.base + i),
                    l[i as usize] as usize,
                    "place of token {i} of {}: {:?}",
                    c.file.path,
                    self.around(c, i, &Default::default())
                );
            }
        }
    }
    /// A small stretch of `c` with its token number `k`: how many are before it and its end, and its bounds, see
    /// `lex1`. `near`: the word that was the right one last time.
    fn around(&self, c: &crate::load::Cut, k: u32, near: &std::cell::Cell<usize>) -> (u32, usize, u32, usize) {
        let (lo, hi) = (c.s >> 6, (c.e.max(c.s + 1) - 1) >> 6);
        if c.n >> 26 != 0 {
            return (0, c.s, c.n, c.e);
        }
        // The block of word `i`, whose place within it is that of the block at `c.s`.
        let at = |i: usize| {
            let m = self.syms.blocks[i].load(Relaxed);
            let b = (i << 6) + (c.s & 63);
            (m, m << 6 >> 6, b + (m >> 26) as usize)
        };
        // Can a token not start there? What comes may belong to the name before it: `r"`, or a letter that is not
        // ASCII.
        let bad = |p: usize| crate::lex::word(self.src[p - 1]) && matches!(self.src[p], b'"' | b'\'' | b'#' | 128..);
        // Those count too, but are no place to begin: only the text tells, so it is asked at the end and not at each
        // step.
        let n = |i: usize| self.syms.blocks[i].load(Relaxed) << 6 >> 6;
        let is = |i: &usize| self.syms.blocks[*i].load(Relaxed) != 0;
        let (mut a, mut b) = (lo, hi + 1);
        // From one place to the next it is mostly not far, in either direction.
        let (m, mut step, mut up) = (near.get(), 0, false);
        if m > lo && m < b && is(&m) {
            (step, up) = (1, n(m) <= k);
            if up {
                a = m;
            } else {
                b = m;
            }
        }
        while b - a > 1 {
            let m = if step == 0 {
                (a + b) / 2
            } else if up {
                (a + step).min(b - 1)
            } else {
                b.saturating_sub(step).max(a + 1)
            };
            step *= 2;
            let found = (a + 1..=m).rev().find(is);
            let Some(i) = found.filter(|i| n(*i) > k) else {
                a = m;
                if !up {
                    step = 0;
                }
                continue;
            };
            b = i;
            if up {
                step = 0;
            }
        }
        near.set(a);
        let end = (b..=hi)
            .filter(is)
            .map(at)
            .find(|x| !bad(x.2))
            .map_or((c.n, c.e), |x| (x.1, x.2));
        (lo + 1..=a)
            .rev()
            .filter(is)
            .map(at)
            .find(|x| !bad(x.2))
            .map_or((0, c.s, end.0, end.1), |x| (x.1, x.2, end.0, end.1))
    }
    /// Where all tokens of `c` begin, which need not be known to anybody else yet.
    pub fn offsets_in(&self, c: &'static crate::load::Cut) -> &'static [u32] {
        c.offs.get_or_init(|| {
            let mut pos = vec![];
            self.positions(c, c.s, c.e, &mut pos);
            pos
        })
    }
    /// Finds those of all tokens of the file that `q` is in: for whoever asks for many.
    #[cold]
    pub fn offsets(&self, q: u32) {
        if let Some(c) = self.cut(q) {
            c.offs.get_or_init(|| {
                let mut pos = vec![];
                self.positions(c, c.s, c.e, &mut pos);
                pos
            });
        }
    }
    /// Byte offsets of the tokens that start in `s..e` of the file of `c`, where one starts at `s`. May start within
    /// brackets.
    fn positions(&self, c: &crate::load::Cut, mut s: usize, e: usize, pos: &mut Vec<u32>) {
        // As its own edition has it.
        let strict = Some(self.crate_at(c.base).edition.as_str() >= "2021");
        let mut buf = vec![0; e - s + 130];
        while let Err(LexErr(at, m)) = lex(
            &self.src[..c.file.e + PAD],
            s,
            e,
            &mut buf,
            &self.syms,
            Some(pos),
            Some(&mut Loose { strict, ..Default::default() }),
        ) {
            if m != UNMATCHED {
                break;
            }
            pos.push(at as u32);
            s = at + 1;
        }
    }
    /// Line and column of the token at `q`.
    pub fn place(&self, q: u32) -> (usize, usize) {
        let q = self.newest(q);
        if let Some(x) = self.old_spot(q) {
            return x;
        }
        let Some(c) = self.cut(q) else { return (0, 1) };
        self.place_in(c, q)
    }
    /// The same for one that is in `c`.
    pub fn place_in(&self, c: &'static crate::load::Cut, q: u32) -> (usize, usize) {
        // A token, where it is, its line, where that begins, and its column. Of whom, and the last two asked for: the
        // next is mostly close behind one of them.
        type At = (u32, usize, (u32, usize), usize);
        thread_local! {
            static LAST: std::cell::Cell<(usize, [At; 2])> = const {
                std::cell::Cell::new((0, [(0, 0, (0, 0), 0); 2]))
            };
        }
        let (of, last) = LAST.get();
        let same = of == self.id;
        let p = match self.put(q) {
            0 => self.offset(q),
            p => p,
        };
        let near = last.iter().find(|x| same && x.0 >= c.base && p.wrapping_sub(x.1) < 64);
        let l = match near {
            Some(x) => match crate::lex::newlines(&self.src, x.1) & !(!0 << (p - x.1)) {
                0 => x.2,
                m => (x.2 .0 + m.count_ones(), x.1 + 64 - m.leading_zeros() as usize),
            },
            None => self.line_in(c, p),
        };
        let col = match near {
            Some(x) if x.2 == l => x.3 + self.chars(x.1, p),
            _ => 1 + self.chars(l.1, p),
        };
        let new = (q, p, l, col);
        // Those of another one must not stay: from now on they would count as ours.
        LAST.set((
            self.id,
            if !same {
                [new; 2]
            } else if p < last[0].1 {
                [last[0], new]
            } else {
                [new, last[0]]
            },
        ));
        (l.0 as usize, col)
    }
    /// Where the lexer has put the token at `q`, if it was told to keep that, or 0.
    #[inline]
    fn put(&self, q: u32) -> usize {
        self.syms.places.1.get(q as usize).map_or(0, |at| at.load(Relaxed) as usize)
    }
    /// How many characters are in this part of the text.
    fn chars(&self, a: usize, b: usize) -> usize {
        let t = &self.src[a..b];
        let (words, rest) = t.as_chunks::<8>();
        let high = words.iter().fold(0, |a, w| a | u64::from_ne_bytes(*w)) & 0x8080_8080_8080_8080 != 0
            || rest.iter().any(|c| *c > 127);
        if high {
            t.iter().filter(|c| **c as i8 >= -64).count()
        } else {
            t.len()
        }
    }
    /// The text of a literal, and what follows it.
    pub fn lit(&self, sym: u32) -> &[u8] {
        let o = *self.syms.names.row(sym as usize) as usize;
        &self.src[o..]
    }
    /// A symbol for the text of a new literal.
    pub fn new_text(&self, b: &[u8]) -> u32 {
        let o = self.mac.text.0.fetch_add(b.len() + 1, Relaxed);
        if o + b.len() + 128 > self.src.len() {
            fail(0, "macros make too much text");
        }
        self.put_text(o, b);
        self.syms
            .fresh(o as u32)
            .unwrap_or_else(|| fail(0, "macros make too many literals"))
    }
    /// The symbol of a name, which may be a new one. From `nsym` on `Fx::scope` has no place for it, nor needs one: it
    /// always comes with a context.
    pub fn new_name(&self, s: &str) -> Option<u32> {
        let nfc = crate::unicode::nfc(s);
        let s = nfc.as_deref().unwrap_or(s);
        if s == "_"
            || !crate::unicode::first(s.as_bytes()).is_some_and(|c| crate::unicode::starts(c.0))
            || crate::unicode::more(s.as_bytes()) != s.len()
        {
            return None;
        }
        let o = self.mac.text.0.fetch_add(s.len() + 1, Relaxed);
        if o + s.len() + 128 > self.src.len() {
            fail(0, "macros make too much text");
        }
        self.put_text(o, s.as_bytes());
        let sym = self
            .syms
            .intern(key_of(format!("{s}\0\0\0\0\0\0\0\0").as_bytes(), 0, s.len()), o as u32);
        Some(sym)
    }
    /// Notes that what is at `q` needs an unstable feature. Once all items are collected, it is known if the crate has
    /// that.
    #[cold]
    pub fn needs(&self, q: u32, f: u64) {
        if self.core.1 == u32::MAX || crate::inside() || !self.own(q) {
            return;
        }
        // The macros of a library may use what they like.
        let w = self.written(q);
        if !self.mine(w) || w < X0 && w >= X0 - PTOKS as u32 {
            return;
        }
        if self.mac.xitems.load(Relaxed) == 0 {
            self.mac.needs.lock().unwrap().push((q, f));
        } else {
            self.has(q, f);
        }
    }
    /// The same for a feature of `GATES`, which has no bit.
    #[cold]
    #[inline(never)]
    pub fn gate(&self, q: u32, n: &str) {
        self.needs(q, GATE | GATES.iter().position(|x| x.0 == n).unwrap() as u64);
    }
    fn has(&self, q: u32, f: u64) {
        if f & GATE == GATE {
            let (n, m) = GATES[(f & !GATE) as usize];
            if !self.feature(n) {
                self.fault(CompileError::new(q, m));
            }
            return;
        }
        if self.mac.feats.load(Relaxed) & f == 0 {
            self.fault(CompileError::new(q, FEATS.iter().find(|x| x.1 & f != 0).unwrap().2));
        }
    }
    /// Is token `q` of this crate, not of a library?
    pub fn own(&self, q: u32) -> bool {
        self.mine(q) && crate::image::away() == 0
    }
    /// Is it in the text of this crate, or made while this one is compiled, if only for a body of a library?
    /// The textual scope of macros at `r`, once all items are collected.
    pub fn scope_at(&self, r: u32) -> u32 {
        let last = |l: &[(u32, u32)]| {
            let i = l.partition_point(|x| x.0 <= r);
            if i == 0 {
                None
            } else {
                Some(l[i - 1].1)
            }
        };
        if self.mine(r) {
            last(&self.mac.log)
        } else if let Some(l) = self.left_by(r) {
            last(if r < X0 { l.macro_scopes() } else { l.log.1 })
        } else {
            self.mac.logs.iter().rev().find_map(|l| last(if r < X0 { l.0 } else { l.1 }))
        }
        .unwrap_or(0)
    }
    pub fn mine(&self, q: u32) -> bool {
        // What the library has in its image is of window 0, too.
        if self.in_project() && crate::shared::crate_of_piece(q) != self.win.no {
            return false;
        }
        self.win.no != 0 || q >= if q >= X0 { self.base.xtok } else { self.base.tok }
    }
    /// The recursion limit of the crate whose code this thread compiles.
    pub fn limit(&self) -> u32 {
        let own = self.mac.limit.load(Relaxed);
        match crate::image::away() {
            0 => own,
            m => self.crates.iter().find(|c| c.root == m).map_or(own, |c| c.limit),
        }
    }
    /// How deep requirements and constants may be nested.
    pub fn deep(&self) -> u32 {
        self.limits().clamp(128, 2000)
    }
    /// For what may be of this crate or of that: the larger one.
    pub fn limits(&self) -> u32 {
        self.limit().max(self.mac.limit.load(Relaxed))
    }
    /// For chains of instances, which may begin in a library that raises its limit: the largest one of all crates.
    #[cold]
    pub fn limits_all(&self) -> u32 {
        self.crates.iter().map(|c| c.limit).fold(self.mac.limit.load(Relaxed), u32::max)
    }
    /// Does the crate have feature `f`?
    pub fn feat(&self, f: u64) -> bool {
        self.mac.feats.load(Relaxed) & f != 0
    }
    /// Now it is known.
    pub fn check_features(&self) {
        let mut l = std::mem::take(&mut *self.mac.needs.lock().unwrap());
        l.sort_by_key(|x| self.order(self.srcpos(x.0)));
        for (q, f) in l {
            self.has(q, f);
        }
    }
    /// The same for a string with this value.
    fn new_str(&self, b: &[u8]) -> u32 {
        let mut v = vec![b'"'];
        for c in b {
            if *c == b'\r' {
                v.extend(b"\\r");
                continue;
            }
            if matches!(c, b'"' | b'\\') {
                v.push(b'\\');
            }
            v.push(*c);
        }
        v.push(b'"');
        self.new_text(&v)
    }
    /// The same for a byte string.
    fn new_bytes(&self, b: &[u8]) -> u32 {
        // Files of megabytes come here: no branches. Each byte as it is written, and in the last place how long that
        // is.
        const WRITTEN: [[u8; 5]; 256] = {
            let (mut l, mut c, hex) = ([[0; 5]; 256], 0, b"0123456789abcdef");
            while c < 256 {
                let b = c as u8;
                l[c] = match b {
                    b'"' | b'\\' => [b'\\', b, 0, 0, 2],
                    b'\r' => [b'\\', b'r', 0, 0, 2],
                    128.. => [b'\\', b'x', hex[c >> 4], hex[c & 15], 4],
                    _ => [b, 0, 0, 0, 1],
                };
                c += 1;
            }
            l
        };
        let mut v = vec![0; b.len() * 4 + 3];
        v[..2].copy_from_slice(b"b\"");
        let mut n = 2;
        for &c in b {
            let w = &WRITTEN[c as usize];
            v[n..n + 4].copy_from_slice(&w[..4]);
            n += w[4] as usize;
        }
        v.truncate(n);
        v.push(b'"');
        self.new_text(&v)
    }
    /// `module_path!()`: a name that is a keyword is written `r#type`.
    pub fn module_path(&self, m: u32) -> String {
        let m = self.real(m);
        let x = &self.modules[m as usize];
        if x.parent != 0 {
            return format!("{}::{}", self.module_path(x.parent), self.raw(x.name));
        }
        self.crates
            .iter()
            .find(|c| c.root == m)
            .map_or(String::new(), |c| c.name.clone())
    }
    /// Name `n` as it has to be written.
    pub fn raw(&self, n: u32) -> String {
        if n < NKW {
            format!("r#{}", self.name(n))
        } else {
            self.name(n).into()
        }
    }
    pub fn tok_text(&self, t: u32) -> String {
        match t.kind() {
            k::IDENT | k::MACID if t.payload() < NKW => self.raw(t.payload()),
            k::KW if t.payload() >= s::NPRE => "$crate".into(),
            k::IDENT | k::MACID | k::KW => self.name(t.payload()).into(),
            k::LIFE => format!("'{}", self.name(t.payload())),
            k::INT => t.payload().to_string(),
            k::INTBIG | k::FLOAT => {
                let l = self.lit(t.payload());
                String::from_utf8_lossy(&l[..num_end(l)]).into()
            }
            k::STR | k::BSTR => lit_text(self.lit(t.payload())),
            k::CHAR => format!("{:?}", char::from_u32(t.payload()).unwrap_or('?')),
            k::BYTE => format!("b'{}'", std::ascii::escape_default(t.payload() as u8)),
            k::ODD => match t {
                odd::DOLLAR => "$",
                odd::QUEST => "?",
                odd::LEFT_ARROW => "<-",
                odd::DOT3 => "...",
                _ => "~",
            }
            .into(),
            x => PTEXT.get(x.wrapping_sub(k::LP) as usize).copied().unwrap_or("..").into(),
        }
    }
    /// What `stringify!` makes of the tokens `s..e`.
    fn text(&self, s: u32, e: u32) -> String {
        let mut o = String::new();
        self.write_text(s, e, &mut o);
        o
    }
    /// Is the token at `q` followed by a space where it was written? In macros all are.
    pub fn spaced(&self, q: u32) -> bool {
        if self.is_second_half(q + 1) {
            return false;
        }
        let r = if q < X0 { q } else { self.sidew(q) };
        if r & CTX != 0 {
            return true;
        }
        let at = self.offset(r);
        // The tokens of a documentation comment are all where that is.
        if self.src[at] == b'/' && !matches!(self.tok(r), k::SLASH | k::DIVEQ) {
            return true;
        }
        self.src[at + self.raw_len(r)].is_ascii_whitespace()
    }
    /// Is there a sign directly behind the token at `q` where it was written?
    pub fn was_before_sign(&self, q: u32) -> bool {
        if self.spaced(q) {
            return false;
        }
        let r = if q < X0 { q } else { self.sidew(q) };
        if r & CTX != 0 {
            return false;
        }
        let rest = &self.src[self.offset(r) + self.raw_len(r)..];
        b"+-*/%^!&|=<>@.,;:#$~?".contains(&rest[0]) && !rest.starts_with(b"//") && !rest.starts_with(b"/*")
    }
    /// Length of a token in the source.
    pub fn raw_len(&self, q: u32) -> usize {
        self.len_at(self.tok(q), &self.src[self.offset(q)..])
    }
    /// The same, where another token may have been put in the place of the one that the source has.
    #[cold]
    pub fn text_len(&self, q: u32) -> usize {
        let text = &self.src[self.offset(q)..];
        let t = self.tok(q).kind();
        if matches!(t, k::STR | k::BSTR) {
            return crate::lex::lit_end(text);
        }
        let quoted = matches!(t, k::CHAR | k::BYTE);
        match text[0] {
            b'0'..=b'9' => crate::lex::num_end(text),
            b'r' if text.starts_with(b"r#") => 2 + crate::unicode::more(&text[2..]),
            b'\'' if !quoted => 1 + crate::unicode::more(&text[1..]),
            b'_' | b'a'..=b'z' | b'A'..=b'Z' | 128.. if !quoted => crate::unicode::more(text),
            _ => self.raw_len(q),
        }
    }
    /// The same for `t`, which is what `l` starts with.
    pub fn len_at(&self, t: u32, l: &[u8]) -> usize {
        let quoted = |c: u8, mut e: usize| {
            while l[e] != c {
                e += 1 + (l[e] == b'\\') as usize;
            }
            e + 1
        };
        match t.kind() {
            k::IDENT if l.starts_with(b"r#") => 2 + self.name(t.payload()).len(),
            k::LIFE if l.starts_with(b"'r#") => 3 + crate::unicode::more(&l[3..]),
            k::INT => l.iter().position(|c| !c.is_ascii_digit()).unwrap(),
            k::ODD if t == odd::SUFFIX => crate::unicode::more(l),
            k::CHAR => quoted(b'\'', 1),
            k::BYTE => quoted(b'\'', 2),
            _ => self.tok_text(t).len(),
        }
    }
    /// The text of the literal `t`, or what follows it, for a macro. `src`: what starts with it, if that is known; the
    /// number that `INT` is may be written in several ways.
    pub fn lit_at(&self, t: u32, src: Option<&[u8]>) -> String {
        if let (k::INT | k::CHAR | k::BYTE | k::ODD, Some(l)) = (t.kind(), src) {
            return String::from_utf8_lossy(&l[..self.len_at(t, l)]).into();
        }
        // A comment.
        if t.kind() == k::STR && self.lit(t.payload())[0] == b'/' {
            return format!(
                "\"{}\"",
                String::from_utf8_lossy(&str_bytes(self.lit(t.payload()), 0))
                    .chars()
                    .flat_map(|c| c.escape_debug())
                    .collect::<String>()
            );
        }
        self.tok_text(t)
    }
    /// The same for the one at `q`.
    pub fn lit_str(&self, q: u32) -> String {
        let (t, r) = (self.tok(q), if q < X0 { q } else { self.sidew(q) });
        self.lit_at(
            t,
            if r & CTX == 0 && self.tok(r) == t {
                Some(&self.src[self.offset(r)..])
            } else {
                None
            },
        )
    }
    /// Puts a text where macros put theirs, with nothing close behind it.
    pub fn new_room(&self, t: &str) -> usize {
        let o = self.mac.text.0.fetch_add(t.len() + 64, Relaxed);
        if o + t.len() + 128 > self.src.len() {
            fail(0, "macros make too much text");
        }
        self.put_text(o, t.as_bytes());
        o
    }
    pub fn write_text(&self, s: u32, e: u32, o: &mut String) {
        let mut q = s;
        while q < e {
            let t = self.tok(q);
            let last = q + if opens(t) { t.payload() } else { 0 };
            let mut joint = false;
            if t.kind() == k::NTO {
                self.write_text(q + 1, last, o);
            } else if opens(t) {
                let sp = t.kind() == k::LC && last > q + 1 && self.spaced(q);
                o.push_str(PTEXT[t.kind() as usize - k::LP as usize]);
                if sp {
                    o.push(' ');
                }
                self.write_text(q + 1, last, o);
                if sp {
                    o.push(' ');
                }
                o.push_str(PTEXT[self.tok(last).kind() as usize - k::LP as usize]);
                joint = !self.spaced(last);
            } else {
                let r = if q < X0 { q } else { self.sidew(q) };
                // `'r#async`: what is a keyword has the `r#` in its symbol, whose text ends in front of the `#`.
                let from_text = r & CTX == 0
                    && t.kind() == k::LIFE
                    && (r >= X0 || self.tok(r) == t)
                    && self.src[self.offset(r)..].starts_with(b"'r#");
                if self.is_raw(q) && !from_text {
                    let (sign, name) = if t.kind() == k::LIFE {
                        ("'r#", self.name(t.payload()))
                    } else {
                        ("r#", self.name(t.payload()))
                    };
                    o.push_str(sign);
                    o.push_str(name);
                } else if r & CTX == 0
                    && (r >= X0 || self.tok(r) == t)
                    && (from_text || matches!(t.kind(), k::INT | k::CHAR | k::BYTE) || t == odd::SUFFIX)
                {
                    let a = self.offset(r);
                    o.push_str(&String::from_utf8_lossy(&self.src[a..a + self.raw_len(r)]));
                } else {
                    o.push_str(&self.tok_text(t));
                }
                // What stands behind it may be from elsewhere: `$a == $b`.
                joint = !self.spaced(q)
                    && (q < X0
                        || q + 1 == e
                        || self.sidew(q).wrapping_add(1) == self.sidew(q + 1)
                        || self.is_second_half(q + 1));
                // Two parts of one `>>=`.
                if t == k::GT && q >= X0 && q + 1 < e && r & CTX == 0 && self.sidew(q + 1) == r {
                    joint = true;
                }
            }
            q = last + 1;
            if q >= e {
                break;
            }
            let u = self.tok(q);
            let word = |t: u32| matches!(t.kind(), k::IDENT..=k::LIFE | k::MACID);
            let punct = |t: u32| !word(t) && !opens(t);
            if joint {
                if word(t) && word(u) {
                    o.push(' ');
                }
                continue;
            }
            let tight = t == k::DOT && !punct(u)
                || t == odd::DOLLAR && matches!(u.kind(), k::IDENT | k::MACID | k::KW)
                || !punct(t) && matches!(u, k::COMMA | k::SEMI | k::DOT)
                || u.kind() == k::LP
                    && (matches!(t.kind(), k::IDENT | k::MACID)
                        || t == kw(s::FN)
                        || t == kw(s::SELFTY)
                        || t == kw(s::PUB))
                || t == k::HASH && u.kind() == k::LB
                || u == k::BANG && matches!(t.kind(), k::IDENT | k::MACID);
            if !tight {
                o.push(' ');
            }
        }
    }
}
/// Text of punctuation, from `LP` on.
pub const PTEXT: [&str; 47] = [
    "(", "[", "{", ")", "]", "}", ",", ";", ":", "::", ".", "..", "..=", "->", "=>", "#", "@", "=", "*=", "/=", "%=",
    "+=", "-=", "<<=", ">>=", "&=", "^=", "|=", "*", "/", "%", "+", "-", "<<", ">>", "&", "^", "|", "==", "!=", "<",
    ">", "<=", ">=", "&&", "||", "!",
];

// ---------------------------------------------------------------- items
/// Enters the macros of `core`: `n` tokens at `p`.
pub fn prelude(g: &G, p: u32, n: u32) {
    let add = |name: u32, m: Macro| {
        g.mac.paths.row(name as usize).set(1);
        g.names
            .set(CORE, MACSYM | name, 0, mkdef(d::MACRO, g.mac.add(Box::leak(Box::new(m)))));
    };
    for (i, native) in [
        Native::Stringify,
        Native::Concat,
        Native::Line,
        Native::Column,
        Native::File,
        Native::ModulePath,
        Native::Cfg,
        Native::CompileError,
        Native::CfgSelect,
        Native::Include,
        Native::IncludeStr,
        Native::IncludeBytes,
        Native::Env,
        Native::OptionEnv,
        Native::ConcatBytes,
    ]
    .into_iter()
    .enumerate()
    {
        let name = s::STRINGIFY + i as u32;
        add(name, Macro { exported: true, ctxs: vec![0], ..Macro::new(name, native, 0, GLOBAL) });
    }
    g.mac.core.put(true);
    let mut q = p;
    while q < p + n {
        let (name, open, after) = rules(g, q);
        add(name, define(g, name, open, GLOBAL, 0));
        q = after;
    }
}
/// Is there a macro at `p`, or a path to one?
#[cold]
#[inline(never)]
pub fn at_mac(g: &G, p: u32) -> bool {
    let mut q = p;
    if g.tok(q).kind() == k::MACID {
        return true;
    }
    if g.tok(q) == k::PATH {
        q += 1;
    }
    while matches!(g.tok(q).kind(), k::IDENT | k::KW) && g.tok(q + 1) == k::PATH {
        q += 2;
    }
    q != p && g.tok(q).kind() == k::MACID
}
pub use crate::attr::{BUILTIN, EXPORTED, LOCAL_INNER, SEMI, USED};
/// The macro that has written an expansion: where its body opens, 0 for what no text has, and `Macro::inner`.
#[derive(Clone, Copy, PartialEq)]
pub struct BodyOf {
    pub open: u32,
    pub inner: bool,
}
impl BodyOf {
    const INNER: u32 = 1 << 30;
    /// As it is next to a context, where tokens have their `side` word.
    fn word(self) -> u32 {
        self.open | if self.inner { Self::INNER } else { 0 }
    }
}
impl G {
    /// Of the context `c`, with or without `CTX`.
    pub fn body_of(&self, c: u32) -> BodyOf {
        let word = self.marked_side((c & !CTX) + 1);
        BodyOf { open: word & !BodyOf::INNER, inner: word & BodyOf::INNER != 0 }
    }
}

/// Resolves imports of macros; is there progress? Those of the prelude, as in `use format_args as f`, stand behind all
/// others.
pub fn macro_imports(g: &G) -> bool {
    imports_of(g, false) || imports_of(g, true)
}
fn imports_of(g: &G, prel: bool) -> bool {
    let mut any = false;
    let macs = &g.mac;
    for i in 0..g.imports.len() {
        let im = &g.imports[i];
        let (sym, tk) = (im.sym, im.tok);
        if im.flags & GLOB != 0
            || im.name == s::UNDERSCORE
            || im.up != 0 && macs.paths.row(sym as usize).get() == 0
            || prel && im.up != 0
        {
            continue;
        }
        let (mut v, mut new) = (0, false);
        let x = if im.up == 0 {
            let mut x;
            (x, v) = g.lookup_vis(im.module, MACSYM | sym, 0, im.module);
            new = x.is_some();
            if x.is_none() {
                let mut h = macs
                    .log
                    .iter()
                    .filter(|l| l.0 <= tk && (l.0 >= X0) == (tk >= X0) && g.mine(l.0))
                    .max_by_key(|l| l.0)
                    .map_or(0, |l| l.1);
                while h != 0 {
                    let y = macs.scopes[h as usize - 1];
                    if y.0 == sym {
                        x = mkdef(d::MACRO, y.1);
                        break;
                    }
                    h = y.2;
                }
            }
            // One that a block sees, and one that every module has.
            if x.is_none()
                && prel
                && g.root15(im.module).is_none()
                && (macs.uses.peek() || macs.paths.row(sym as usize).get() != 0)
                && !g.in_core(im.module)
                && !g.bare(im.module)
            {
                x = g.lexical(im.module, MACSYM | sym, 0);
                if x.is_none() {
                    x = g.global_mac(im.module, sym);
                } else if !g.modules[im.module as usize].block {
                    x = Def::NONE;
                }
                if x.is_some() {
                    (v, new) = (0, true);
                }
            }
            x
        } else {
            let cur = crate::imports::path(g, im.module, im.up, false);
            if dk(cur) == d::MOD {
                let mut x;
                (x, v) = g.mac_at(di(cur) as u32, sym, im.module, tk);
                if x.is_none()
                    && g.core.0 != 0
                    && di(cur) as u32 == g.core.0
                    && !(crate::inside() && g.core.0 == g.root.peek())
                {
                    x = g.names.get(CORE, MACSYM | sym).ty;
                }
                x
            } else {
                Def::NONE
            }
        };
        if x.is_none() {
            continue;
        }
        let old = g.names.get(im.module, MACSYM | im.name).ty;
        // At the root an exported macro has its name already.
        if old == x {
            if im.name == sym && im.module == g.root.peek() && im.up != 0 {
                let m = g.mac_of(di(x));
                if m.exported && m.name == sym && m.at.load(Relaxed) == GLOBAL && g.own(m.open) {
                    fail(tk.max(m.open), format!("the name `{}` is defined multiple times", g.name(im.name)));
                }
            }
            continue;
        }
        if old.is_some() {
            let q = g.mac_of(di(old)).open;
            fail(
                if g.own(q) { tk.max(q) } else { tk },
                format!("the name `{}` is defined multiple times", g.name(im.name)),
            );
        }
        // `macro_rules!` without `#[macro_export]` is `pub(crate)`.
        let own = if im.up != 0 || new {
            v
        } else if g.mac_of(di(x)).exported {
            0
        } else {
            g.root.peek()
        };
        let vis = if g.is_visible(own, im.vis) { im.vis } else { own };
        g.names.get_mut().reserve(1);
        g.names.at(im.module, MACSYM | im.name).define(0, x, vis);
        macs.paths.row(im.name as usize).set(1);
        any = true;
    }
    any
}
