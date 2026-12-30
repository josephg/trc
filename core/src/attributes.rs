//! What the attributes in front of an item, a variant or a statement say of it: a list that itemattrs.rs and attr.rs
//! make when they read them. Whoever wants to know something of it later asks this list and not the text.
use crate::glob::*;

/// An attribute as it is written: from its name on, to the `]`, `)` or `,` behind it.
#[derive(Clone, Copy, PartialEq)]
pub struct AttrText {
    pub at: u32,
    pub end: u32,
}
/// An attribute that is looked at once all signatures are known, by `attrform::later`.
#[derive(Clone, Copy, PartialEq)]
pub enum Late {
    PanicHandler,
    ThreadLocal,
    /// `#[linkage = "extern_weak"]`
    Linkage,
    MustImplementOneOf,
    /// `#[lang = "start"]`
    Start,
    NoCore,
    /// `#[rustc_main]`
    Main,
}
/// Traits of the library that an item derives, as a set of the bits of `derive_bit`.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Derives(u32);
impl Derives {
    pub fn has(self, bit: u32) -> bool {
        self.0 >> bit & 1 != 0
    }
    pub fn add(&mut self, bit: u32) {
        self.0 |= 1 << bit;
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    /// `Adt::derive`: `Copy` and `Clone`.
    pub fn copy_and_clone(self) -> u8 {
        (self.0 & (1 << COPY.bits() | 1 << CLONE.bits())) as u8
    }
    /// `Adt::der`: the others, as in `DERIVES`.
    pub fn others(self) -> u8 {
        (self.0 >> 8) as u8
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Inline {
    Hint,
    Always,
    /// Also for `#[cold]` and `#[rustc_no_mir_inline]`.
    Never,
}
/// Has to do with what the linker calls the item.
#[derive(Clone, Copy, PartialEq)]
pub enum Symbol {
    NoMangle,
    /// `#[export_name = ".."]`
    Export(AttrText),
    /// `#[link_name = ".."]`
    Link(AttrText),
    /// `#[rustc_std_internal_symbol]`, in the library only.
    OfStd,
    PanicHandler,
    /// `#[alloc_error_handler]`
    OomHandler,
    /// Ours, see `Collect::global_asm`.
    GlobalAsm,
}
/// Something that an attribute says of the item behind it. Those that only have to be right are not here.
#[derive(Clone, Copy, PartialEq)]
pub enum Attribute {
    /// It is not there: a `cfg` does not hold, or it is a test and there are none.
    CutOut,
    /// Only a macro of another crate can explain an attribute or a derive.
    Foreign,
    Derive(Derives),
    Repr(AttrText),
    Lang(La),
    /// Fns of core that lints or the inliner want to know, see `inline::LOOK`.
    Looked,
    Symbol(Symbol),
    /// `#[link(..)]`
    Library(AttrText),
    /// `#[path = ".."]`: the literal.
    Path(u32),
    Inline(Inline),
    TrackCaller,
    /// `#[rustc_comptime]`: a fn that only constants may call.
    Comptime,
    TargetFeature,
    /// `#[rustc_intrinsic]`
    Intrinsic,
    /// `#[rustc_splat]`
    Splat,
    GlobalAllocator,
    ThreadLocal,
    /// `#[linkage = "extern_weak"]`
    ExternWeak,
    /// Of a static: the section that it is in, a literal. The loader may call the fns in it before `main`.
    Section(u32),
    NonExhaustive,
    /// `#[default]` of a variant.
    DefaultVariant,
    /// `#[fundamental]`
    Fundamental,
    /// `#[marker]`: impls of the trait may overlap.
    Marker,
    /// `#[rustc_coinductive]`
    Coinductive,
    /// Impls may specialize on the trait. A marker has no items, impls of the other are held to it by themselves.
    SpecializationMarker,
    SpecializationTrait,
    /// `#![no_implicit_prelude]`, or `#![no_core]`.
    NoPrelude,
    MacroUse(AttrText),
    /// `#[macro_escape]`, an old name of `macro_use`. An `extern crate` with it gives no macros.
    MacroEscape,
    MacroExport {
        local_inner: bool,
    },
    /// `#[rustc_builtin_macro]`, with a name in parentheses?
    BuiltinMacro {
        is_named: bool,
    },
    /// A `macro` with the hygiene of a `macro_rules!`.
    SemiOpaque,
}
/// The attributes in front of something, in the order in which they are written.
#[derive(Default)]
pub struct Attributes {
    list: Vec<Attribute>,
    /// They are in front of a variant, where some mean something else.
    pub of_variant: bool,
}
impl Attributes {
    pub fn of_variant() -> Self {
        Attributes { of_variant: true, ..Default::default() }
    }
    pub fn add(&mut self, a: Attribute) {
        self.list.push(a);
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = Attribute> + '_ {
        self.list.iter().copied()
    }
    pub fn has(&self, a: Attribute) -> bool {
        self.list.contains(&a)
    }
    /// Is what they are in front of not there?
    pub fn cut_out(&self) -> bool {
        self.has(Attribute::CutOut)
    }
    /// Is there one that only a macro of another crate can explain?
    pub fn foreign(&self) -> bool {
        self.has(Attribute::Foreign)
    }
    /// Those of the library that it derives.
    pub fn derives(&self) -> Derives {
        self.iter().fold(Derives::default(), |all, a| match a {
            Attribute::Derive(l) => Derives(all.0 | l.0),
            _ => all,
        })
    }
    pub fn has_repr(&self) -> bool {
        self.reprs().next().is_some()
    }
    pub fn reprs(&self) -> impl Iterator<Item = AttrText> + '_ {
        self.iter().filter_map(|a| match a {
            Attribute::Repr(w) => Some(w),
            _ => None,
        })
    }
    pub fn lang(&self) -> LangBits {
        let lang = self.iter().rev().find_map(|a| match a {
            Attribute::Lang(lang) => Some(lang),
            _ => None,
        });
        LangBits::of(lang)
    }
    /// What matters for its name for the linker.
    pub fn symbols(&self) -> impl Iterator<Item = Symbol> + '_ {
        self.iter().filter_map(|a| match a {
            Attribute::Symbol(s) => Some(s),
            _ => None,
        })
    }
    pub fn has_symbol(&self) -> bool {
        self.symbols().next().is_some()
    }
    pub fn libraries(&self) -> impl Iterator<Item = AttrText> + '_ {
        self.iter().filter_map(|a| match a {
            Attribute::Library(w) => Some(w),
            _ => None,
        })
    }
    /// The first `#[path = ".."]`.
    pub fn path(&self) -> Option<u32> {
        self.iter().find_map(|a| match a {
            Attribute::Path(lit) => Some(lit),
            _ => None,
        })
    }
    pub fn section(&self) -> Option<u32> {
        self.iter().rev().find_map(|a| match a {
            Attribute::Section(lit) => Some(lit),
            _ => None,
        })
    }
    /// `#[macro_use]`: do the macros in the module, or of the crate, reach beyond it?
    pub fn uses_macros(&self) -> bool {
        self.iter()
            .any(|a| matches!(a, Attribute::MacroUse(_) | Attribute::MacroEscape))
    }
    pub fn builtin_macro(&self) -> bool {
        self.iter().any(|a| matches!(a, Attribute::BuiltinMacro { .. }))
    }
    pub fn exports_macro(&self) -> bool {
        self.iter().any(|a| matches!(a, Attribute::MacroExport { .. }))
    }
}
