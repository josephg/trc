//! Unstable features of the language: which there are, which of them the crate has asked for, and the error for code
//! that needs another one.
//!  Files are read in parallel and `#![feature]` may be in another one than its use. So uses are noted (`G::needs`),
//! and looked at once all items are collected (`G::check_features`); from then on the answer is known at once. The
//! library may use what it likes.
use crate::{glob::*, load::X0, mac::*};
use std::sync::atomic::Ordering::*;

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
/// `default` before something else than a fn.
pub const SPECALL: u64 = 1 << 24;
pub const ADTC: u64 = 1 << 25;
pub const CPTT: u64 = 1 << 26;
pub const CONSTCLO: u64 = 1 << 27;
pub const OFFENUM: u64 = 1 << 28;
pub const SELFPTR: u64 = 1 << 29;
pub const UNBOXED: u64 = 1 << 30;
pub const FNTR: u64 = 1 << 31;
pub const ALIAS: u64 = 1 << 32;
/// No feature: some module has `#![no_implicit_prelude]`.
pub const BARE: u64 = 1 << 33;
/// No feature: `#![no_std]`.
pub const NOSTD: u64 = 1 << 34;
pub const UNSZ: u64 = 1 << 35;
pub const SUPERLET: u64 = 1 << 36;
pub const NEGCO: u64 = 1 << 37;
pub const MARKER: u64 = 1 << 38;
pub const UCP: u64 = 1 << 39;
pub const EYEPATCH: u64 = 1 << 40;
pub const SIMDR: u64 = 1 << 41;
pub const LLVMI: u64 = 1 << 42;
pub const UNADJ: u64 = 1 << 43;
/// No feature: `extern crate std`.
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
pub const YIELDF: u64 = 1 << 58;
/// No feature: `#![no_main]`.
pub const NOMAIN: u64 = 1 << 54;

impl G {
    /// Notes that what is at `q` needs an unstable feature. Once all items are collected, it is known if the crate has
    /// that.
    #[cold]
    pub fn needs(&self, q: u32, f: u64) {
        if self.core.peek().1 == u32::MAX || crate::inside() || !self.own(q) {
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
}
