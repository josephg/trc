//! Unstable features of the language: which there are, which of them the crate has asked for, and the error for code
//! that needs another one.
//!
//! Files are read in parallel and `#![feature]` may be in another one than its use. So uses are noted (`G::needs`),
//! and looked at once all items are collected (`G::check_features`); from then on the answer is known at once. The
//! library may use what it likes.
use crate::{glob::*, mac::in_prelude};
use std::sync::atomic::{AtomicU64, Ordering::*};

/// What the compiler asks about a crate in many places, so that each has a bit in `Features`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Feature {
    MacroMetavarExpr,
    MacroMetavarExprConcat,
    DeclMacro,
    RustcAttrs,
    RegisterTool,
    ImplRestriction,
    FinalAssociatedFunctions,
    ConstTraitImpl,
    DeriveConst,
    StagedApi,
    AllowInternalUnsafe,
    AllowInternalUnstable,
    CoverageAttribute,
    Fundamental,
    LargeAssignments,
    MustNotSuspend,
    Sanitize,
    TransparentUnions,
    LangItems,
    StmtExprAttributes,
    FnStatic,
    MinSpecialization,
    TryBlocks,
    TryBlocksHeterogeneous,
    /// `default` before something else than a fn.
    Specialization,
    AdtConstParams,
    ConstParamTyTrait,
    ConstClosures,
    OffsetOfEnum,
    ArbitrarySelfTypesPointers,
    UnboxedClosures,
    FnTraits,
    TraitAlias,
    UnsizedFnParams,
    SuperLet,
    WithNegativeCoherence,
    MarkerTraitAttr,
    UnsizedConstParams,
    DropckEyepatch,
    ReprSimd,
    LinkLlvmIntrinsics,
    AbiUnadjusted,
    F16,
    F128,
    CfgTargetHasReliableF16F128,
    TypeAliasImplTrait,
    ImplTraitInAssocType,
    Splat,
    ExternTypes,
    CfgEval,
    Linkage,
    ThreadLocal,
    Coroutines,
    GenBlocks,
    YieldExpr,
    // No features, but what else a crate says of itself as a whole.
    /// Some module has `#![no_implicit_prelude]`.
    NoImplicitPrelude,
    /// `#![no_std]` or `#![no_core]`.
    NoStd,
    /// `extern crate std`.
    ExternStd,
    /// `#![no_main]`.
    NoMain,
}

impl Feature {
    /// What a crate has that names the feature `name`.
    pub fn named(name: &str) -> &'static [Feature] {
        FEATURES.iter().find(|row| row.0 == name).map_or(&[], |row| row.1)
    }
    /// The error for whoever uses it without the feature.
    fn error(self) -> &'static str {
        FEATURES.iter().find(|row| row.1.contains(&self)).map_or("", |row| row.2)
    }
}

/// A set of them.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Features(pub u64);

const _: () = assert!((Feature::NoMain as u32) < u64::BITS);

impl Features {
    pub fn has(self, feature: Feature) -> bool {
        self.0 >> feature as u32 & 1 != 0
    }
}

/// Those of the crate that is being compiled. Several threads read its files.
#[derive(Default)]
pub struct Found(AtomicU64);

impl Found {
    pub fn all(&self) -> Features {
        Features(self.0.load(Relaxed))
    }
    pub fn has(&self, feature: Feature) -> bool {
        self.all().has(feature)
    }
    pub fn add(&self, feature: Feature) {
        self.0.fetch_or(1 << feature as u32, Relaxed);
    }
    pub fn remove(&self, feature: Feature) {
        self.0.fetch_and(!(1 << feature as u32), Relaxed);
    }
}

/// Something at token `at` that needs an unstable feature.
pub struct Use {
    at: u32,
    needs: Needed,
}

#[derive(Clone, Copy)]
enum Needed {
    Feature(Feature),
    Gate(&'static Gate),
}

/// The names of features, what a crate has that names them, and the error for one that does not.
const FEATURES: &[(&str, &[Feature], &str)] = &[
    ("macro_metavar_expr", &[Feature::MacroMetavarExpr], "meta-variable expressions are unstable"),
    (
        "macro_metavar_expr_concat",
        &[Feature::MacroMetavarExprConcat],
        "the `concat` meta-variable expression is unstable",
    ),
    ("decl_macro", &[Feature::DeclMacro], "`macro` is experimental"),
    ("cfg_eval", &[Feature::CfgEval], "`cfg_eval` is an experimental feature"),
    ("coroutines", &[Feature::Coroutines], "the `coroutine` attribute is an experimental feature"),
    ("gen_blocks", &[Feature::GenBlocks], "gen blocks are experimental"),
    ("yield_expr", &[Feature::YieldExpr], "yield syntax is experimental"),
    (
        "thread_local",
        &[Feature::ThreadLocal],
        "the `thread_local` attribute is an experimental feature, and does not currently handle destructors",
    ),
    ("linkage", &[Feature::Linkage], "the `linkage` attribute is experimental and not portable across platforms"),
    ("extern_types", &[Feature::ExternTypes], "extern types are experimental"),
    ("splat", &[Feature::Splat], "the `rustc_splat` attribute is an experimental feature"),
    ("cmp_splat", &[Feature::Splat], ""),
    ("rustc_attrs", &[Feature::RustcAttrs], "use of an internal attribute"),
    ("register_tool", &[Feature::RegisterTool], "cannot find this tool, of which an attribute is used here"),
    ("impl_restriction", &[Feature::ImplRestriction], "`impl` restrictions are experimental"),
    (
        "final_associated_functions",
        &[Feature::FinalAssociatedFunctions],
        "`final` on trait functions is experimental",
    ),
    ("const_trait_impl", &[Feature::ConstTraitImpl], "const trait impls are experimental"),
    ("derive_const", &[Feature::DeriveConst], "use of unstable library feature `derive_const`"),
    ("staged_api", &[Feature::StagedApi], "stability attributes may not be used outside of the standard library"),
    (
        "allow_internal_unsafe",
        &[Feature::AllowInternalUnsafe],
        "the `allow_internal_unsafe` attribute side-steps the `unsafe_code` lint",
    ),
    (
        "allow_internal_unstable",
        &[Feature::AllowInternalUnstable],
        "the `allow_internal_unstable` attribute side-steps feature gating and stability checks",
    ),
    ("coverage_attribute", &[Feature::CoverageAttribute], "the `coverage` attribute is an experimental feature"),
    ("fundamental", &[Feature::Fundamental], "the `fundamental` attribute is an experimental feature"),
    (
        "large_assignments",
        &[Feature::LargeAssignments],
        "the `move_size_limit` attribute is an experimental feature",
    ),
    ("must_not_suspend", &[Feature::MustNotSuspend], "the `must_not_suspend` attribute is an experimental feature"),
    ("sanitize", &[Feature::Sanitize], "the `sanitize` attribute is an experimental feature"),
    ("transparent_unions", &[Feature::TransparentUnions], "transparent unions are unstable"),
    ("repr_simd", &[Feature::ReprSimd], "SIMD types are experimental and possibly buggy"),
    ("link_llvm_intrinsics", &[Feature::LinkLlvmIntrinsics], "linking to LLVM intrinsics is experimental"),
    (
        "abi_unadjusted",
        &[Feature::AbiUnadjusted],
        "the extern \"unadjusted\" ABI is an implementation detail and perma-unstable",
    ),
    ("lang_items", &[Feature::LangItems], "lang items are subject to change"),
    ("stmt_expr_attributes", &[Feature::StmtExprAttributes], "attributes on expressions are experimental"),
    ("fn_static", &[Feature::FnStatic], "use of unstable library feature `fn_static`"),
    ("specialization", &[Feature::MinSpecialization, Feature::Specialization], "specialization is experimental"),
    ("min_specialization", &[Feature::MinSpecialization], "specialization is experimental"),
    ("try_blocks", &[Feature::TryBlocks], "`try` expression is experimental"),
    ("try_blocks_heterogeneous", &[Feature::TryBlocksHeterogeneous], "`try bikeshed` expression is experimental"),
    ("adt_const_params", &[Feature::AdtConstParams], "types of constants need `adt_const_params`"),
    ("min_adt_const_params", &[Feature::AdtConstParams], ""),
    ("unsized_const_params", &[Feature::AdtConstParams, Feature::UnsizedConstParams], ""),
    (
        "const_param_ty_trait",
        &[Feature::ConstParamTyTrait],
        "use of unstable library feature `const_param_ty_trait`",
    ),
    ("const_closures", &[Feature::ConstClosures], "const closures are experimental"),
    ("offset_of_enum", &[Feature::OffsetOfEnum], "using enums in offset_of is experimental"),
    (
        "arbitrary_self_types_pointers",
        &[Feature::ArbitrarySelfTypesPointers],
        "raw pointers as the type of `self` are experimental",
    ),
    (
        "unboxed_closures",
        &[Feature::UnboxedClosures],
        "the precise format of `Fn`-family traits' type parameters is subject to change",
    ),
    ("fn_traits", &[Feature::FnTraits], "use of unstable library feature `fn_traits`"),
    ("trait_alias", &[Feature::TraitAlias], "trait aliases are experimental"),
    ("super_let", &[Feature::SuperLet], "`super let` is experimental"),
    ("unsized_fn_params", &[Feature::UnsizedFnParams], ""),
    (
        "with_negative_coherence",
        &[Feature::WithNegativeCoherence],
        "to use `strict_coherence` on this trait, the `with_negative_coherence` feature must be enabled",
    ),
    (
        "dropck_eyepatch",
        &[Feature::DropckEyepatch],
        "the `may_dangle` attribute has unstable semantics and may be removed in the future",
    ),
    ("marker_trait_attr", &[Feature::MarkerTraitAttr], "the `marker` attribute is an experimental feature"),
    (
        "cfg_target_has_reliable_f16_f128",
        &[Feature::CfgTargetHasReliableF16F128],
        "`cfg(target_has_reliable_f*)` is experimental and subject to change",
    ),
    ("f16", &[Feature::F16], "the type `f16` is unstable"),
    ("f128", &[Feature::F128], "the type `f128` is unstable"),
    ("type_alias_impl_trait", &[Feature::TypeAliasImplTrait], "`impl Trait` in type aliases is unstable"),
    ("impl_trait_in_assoc_type", &[Feature::ImplTraitInAssocType], "`impl Trait` in associated types is unstable"),
];

/// A feature that only `G::gate` asks for: its name and the error.
type Gate = (&'static str, &'static str);
const GATES: &[Gate] = &[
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

impl G {
    /// Notes that what is at `q` needs an unstable feature. Once all items are collected, it is known if the crate has
    /// that.
    #[cold]
    pub fn needs(&self, q: u32, feature: Feature) {
        self.uses(Use { at: q, needs: Needed::Feature(feature) });
    }
    /// The same for a feature of `GATES`.
    #[cold]
    #[inline(never)]
    pub fn gate(&self, q: u32, name: &str) {
        let gate = GATES.iter().find(|gate| gate.0 == name).unwrap();
        self.uses(Use { at: q, needs: Needed::Gate(gate) });
    }
    #[cold]
    fn uses(&self, found: Use) {
        let q = found.at;
        if self.core.peek().1 == u32::MAX || crate::inside() || !self.own(q) {
            return;
        }
        // The macros of a library may use what they like.
        let written = self.written(q);
        if !self.mine(written) || in_prelude(written) {
            return;
        }
        if self.mac.xitems.load(Relaxed) == 0 {
            self.mac.needs.lock().unwrap().push(found);
        } else {
            self.check_use(&found);
        }
    }
    fn check_use(&self, found: &Use) {
        let (has, error) = match found.needs {
            Needed::Feature(feature) => (self.feat(feature), feature.error()),
            Needed::Gate((name, error)) => (self.feature(name), *error),
        };
        if !has {
            self.fault(CompileError::new(found.at, error));
        }
    }
    /// Does the crate have this feature?
    pub fn feat(&self, feature: Feature) -> bool {
        self.mac.feats.has(feature)
    }
    /// All items are collected: now it is known.
    pub fn check_features(&self) {
        let mut uses = std::mem::take(&mut *self.mac.needs.lock().unwrap());
        uses.sort_by_key(|found| self.order(self.srcpos(found.at)));
        for found in &uses {
            self.check_use(found);
        }
    }
}
