//! E0271: an associated type is another one than a bound says. What was known where that was found goes with the error:
//! which associated type it is, what it should be, and where the impl says what it is.
use crate::fail::{unless_wrong, Applicability, CompileError, Edit, Labelled, Remark};
use crate::glob::*;
use crate::lex::{k, kw, s, Token};
use crate::marks::Extent;

#[derive(Clone)]
pub struct OtherType {
    pub item: ATyId,
    pub wanted: String,
    /// The type behind `type Item =`, in an impl of this program.
    pub written: Option<u32>,
}

impl OtherType {
    /// The associated type `item` of the concrete types `args` should be `wanted`.
    #[cold]
    pub fn of_concrete(g: &G, item: ATyId, args: Ty, wanted: &str) -> OtherType {
        let written = unless_wrong(|| given_by_impl(g, item, args)).flatten();
        OtherType { item, wanted: wanted.into(), written }
    }
    /// Without a place in an impl: a bound says it, or a library.
    #[cold]
    pub fn unplaced(item: ATyId, wanted: &str) -> OtherType {
        OtherType { item, wanted: wanted.into(), written: None }
    }
    /// `note: expected this to be ..`
    pub fn note(&self) -> Option<Remark> {
        let tok = self.written?;
        Some(Remark {
            level: "note",
            text: format!("expected this to be `{}`", self.wanted),
            places: vec![Labelled { tok, extent: Extent::Type, label: String::new() }],
            ..Remark::default()
        })
    }
}

impl CompileError {
    /// `resolving`: `<A as Trait>::Item == Wanted`
    #[cold]
    pub fn with_other_type(mut self, other: OtherType, resolving: &str) -> CompileError {
        let more = self.more.get_or_insert_default();
        if other.written.is_some() {
            more.label = format!("type mismatch resolving `{resolving}`");
        }
        // No value is of another type.
        more.wanted = None;
        more.other_type = Some(other);
        self
    }
}

/// Where the impl for `args` says what `item` is. Not if a `default` one may be replaced: rustc says nothing then.
fn given_by_impl(g: &G, item: ATyId, args: Ty) -> Option<u32> {
    let im = &g.timpls[g.select(g.trait_of(item), args, 0)?.im];
    if !g.own(im.tok) || im.dfl {
        return None;
    }
    let mut q = im.tok;
    while g.tok(q).kind() != k::LC {
        q = g.behind_tree(q);
        if g.tok(q) == k::EOF {
            return None;
        }
    }
    let end = g.behind_tree(q) - 1;
    q += 1;
    while q < end {
        if g.tok(q) == kw(s::TYPE) && g.tok(q + 1).payload() == g.atys[item].name {
            let equals = (q..end).find(|q| g.tok(*q) == k::EQ)?;
            return Some(equals + 1);
        }
        q = g.behind_tree(q);
    }
    None
}

/// An associated type, by its name, that should be the same as another type.
pub struct Constrained<'a> {
    pub item: ATyId,
    /// Of which type parameter it is.
    pub param: &'a str,
    pub name: &'a str,
    pub to: &'a str,
}

impl Constrained<'_> {
    /// The change to the bound of the parameter in the head of the fn around `at`, or of the impl around that.
    #[cold]
    pub fn help(&self, g: &G, at: u32) -> Option<Remark> {
        let fn_name = crate::around::name_of(g, crate::around::fn_around(g, at)?)?;
        let named = |text: &str| crate::wording::with_names(g, text, at);
        let param = g.syms.find(&named(self.param))?;
        let symbol = g.traits[g.trait_of(self.item)].name;
        let bounds_at = |head: u32| {
            let mut bounds = crate::requires::bounds_of(g, head, symbol);
            bounds.retain(|bound| crate::requires::bounded_name(g, *bound) == Some(param));
            bounds
        };
        let mut bounds = bounds_at(fn_name);
        if bounds.is_empty() {
            let open = crate::around::opener(g, fn_name);
            let count = crate::spans::head_words(g, open).iter().position(|word| *word == kw(s::IMPL))?;
            bounds = bounds_at(open - 1 - count as u32);
        }
        let [bound] = bounds[..] else {
            return None;
        };
        let last = g.skip_ty(bound) - 1;
        let (of, to) = (named(self.name), named(self.to));
        let item = format!("{} = {to}", g.name(g.atys[self.item].name));
        let edit = if g.tok(last) == k::GT {
            Edit::before(last, format!(", {item}"))
        } else {
            Edit::behind(last, format!("<{item}>"))
        };
        Some(Remark {
            level: "help",
            text: format!("consider constraining the associated type `{of}` to `{to}`"),
            ways: vec![vec![edit]],
            applicability: Applicability::MaybeIncorrect,
            ..Remark::default()
        })
    }
}
