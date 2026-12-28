//! One item after the other: which it is, and what stands in front of its name.
use super::*;
use crate::{attr, definitions, lex::*, mac::syntax::Around};

/// What stands in front of the name of an item.
pub(super) struct Head {
    /// Where its attributes begin, and where they end.
    pub first: u32,
    pub start: u32,
    /// Behind the keyword, `word`; of a union that is `struct`, of an `unsafe extern "C" fn` it is `unsafe`.
    pub at: u32,
    pub word: u32,
    pub attributes: Attributes,
    pub vis: VisRef,
    pub is: Qualifiers,
    pub is_union: bool,
    pub is_const_fn: bool,
}

/// What stands in front of `impl` and `trait`.
#[derive(Clone, Copy)]
pub(super) struct Qualifiers {
    /// `default impl`
    pub default: bool,
    /// `const impl` or `const trait`
    pub konst: bool,
    /// `unsafe` before these two
    pub unsaf: bool,
    /// `auto trait`
    pub auto: bool,
}

impl Collect<'_> {
    /// Reads items up to `end`. A module is an item that starts at its `{` and one that ends at its `}`: chunks may
    /// begin and end within.
    pub fn items(&mut self, end: u32) {
        while self.p < end {
            if self.t() == k::RC {
                self.end_module();
            } else if self.g.lenient.on {
                self.item_alone();
            } else {
                self.item();
            }
        }
    }
    /// The same in a lenient go: a wrong attribute is taken away and the item is read again, any other error is that of
    /// the item, which is left out.
    #[cold]
    #[inline(never)]
    fn item_alone(&mut self) {
        let (g, at, module) = (self.g, self.p, self.m);
        let (pieces, before, chunk) = (self.done.len(), self.found.lengths(), self.chunk_lengths());
        while let Err(e) = guard(|| self.item()) {
            // What stands before a macro call is no longer at hand then.
            if self.done.len() != pieces || self.chunk_lengths().ended != chunk.ended {
                e.raise();
            }
            (self.p, self.m) = (at, module);
            self.cut_chunk_to(chunk);
            self.bodies.clear();
            self.found.cut_to(before);
            let attribute = g.attribute_around(at, e.tok);
            g.keep(e);
            if let Some((from, to)) = attribute {
                g.put_away(from, to);
                continue;
            }
            g.lose_item(at);
            self.p = g.skip_item(at);
            return;
        }
    }
    fn item(&mut self) {
        self.item_without_bodies();
        if !self.bodies.is_empty() {
            self.items_in_bodies();
        }
    }
    /// The item at `at`, where the cursor is; if it is a module, also what is in it: `item` only begins that.
    pub fn whole_item(&mut self, at: u32) {
        let g = self.g;
        self.item();
        if g.tok(self.p).kind() != k::EOF {
            let start = behind_attributes(g, at);
            while self.p < g.skip_item(start) {
                self.items(g.skip_item(start));
            }
        }
    }
    /// Reads one item, or one that waits becomes a hole.
    fn item_without_bodies(&mut self) {
        let first = self.p;
        let mut attributes = self.attributes();
        let start = self.p;
        if start != first {
            self.g.attributed(start, NONE);
            if attributes.cut_out() {
                self.p = self.cut_out(start, Around::Module);
                return;
            }
        }
        if self.name_waits(&attributes) || attributes.foreign() && self.in_chunk() {
            return self.wait(first, start);
        }
        if attributes.foreign() {
            match self.foreign(first, start, &mut |c, e| c.items(e)) {
                Foreign::Done => return,
                Foreign::Later => return self.wait(first, start),
                Foreign::Rest(derives) => attributes.add(Attribute::Derive(derives)),
                Foreign::CutOut => {
                    self.p = self.cut_out(start, Around::Module);
                    return;
                }
            }
        }
        // After its attributes: what is in a `#[test]` that is not there may name macros that are not there, either.
        if self.must_wait(start) {
            return self.wait(first, start);
        }
        if let Some(h) = self.head(first, start, attributes) {
            self.item_behind(&h);
        }
    }
    /// Reads what is behind `h`.
    fn item_behind(&mut self, h: &Head) {
        match h.word {
            s::EXTERN if self.t() == kw(s::CRATE) => self.extern_crate(h),
            s::MOD => self.module(h),
            s::MACRO => self.macro_item(h),
            s::USE => self.use_item(h),
            s::UNSAFE | s::EXTERN if h.word == s::EXTERN || self.t() == kw(s::EXTERN) => self.extern_item(h),
            s::UNSAFE => {
                self.want(kw(s::FN), "`fn`");
                self.plain_fn(h);
            }
            s::FN => self.plain_fn(h),
            s::STRUCT | s::ENUM => self.adt(h),
            s::IMPL => self.impl_block(h),
            s::TRAIT => self.trait_block(h),
            s::CONST => self.const_item(h),
            s::STATIC => self.static_item(h),
            s::TYPE => self.alias(h),
            _ => {
                self.p = h.start;
                if at_mac(self.g, h.start) {
                    return self.mac(&h.attributes, true, &mut |c, e| c.items(e));
                }
                if self.has_async(h.start) {
                    fail(h.start, "expected `extern` or `fn`, found `async`");
                }
                crate::fx::say::no_item(self.g, h.start)
            }
        }
    }
    /// Skips the item at `q` that a `cfg` cuts out: returns the token behind it. Its syntax is looked at later, when
    /// all is collected: a chunk may have to be read again.
    #[cold]
    pub(super) fn cut_out(&mut self, q: u32, around: Around) -> u32 {
        let end = self.g.skip_item(q);
        if self.g.reads_cut(q) {
            self.found.cuts.push((q, around));
        }
        end
    }
    /// Leaves the item at `start`, whose attributes are at `first`, as a hole.
    fn wait(&mut self, first: u32, start: u32) {
        self.p = self.g.skip_item(start);
        self.leave_hole(first, false);
    }
    /// Must the item with these attributes wait until macros can be called, as one gives its name for the linker?
    pub(super) fn name_waits(&self, attributes: &Attributes) -> bool {
        self.in_chunk() && attributes.has_symbol() && attr::named_by_macro(self.g, attributes)
    }

    /// Reads the attributes in front of an item.
    pub(super) fn attributes(&mut self) -> Attributes {
        if self.t() != k::HASH {
            return Attributes::default();
        }
        let first = self.p;
        let (start, mut attributes) = item_attrs(self.g, first);
        self.p = start;
        if !self.g.mac.attrs.is_empty() && self.names_a_macro(first) {
            attributes.add(Attribute::Foreign);
        }
        attributes
    }
    /// Is one of the attributes from `p` to the cursor named like a macro?
    #[cold]
    #[inline(never)]
    fn names_a_macro(&self, mut p: u32) -> bool {
        while p < self.p {
            if twin(self.g, p + 2) {
                return true;
            }
            p += self.g.tok(p + 1).payload() + 2;
        }
        false
    }
    /// Returns where the item is visible.
    pub(super) fn vis(&mut self) -> VisRef {
        if self.eat(kw(s::PUB)) {
            self.restriction()
        } else {
            VisRef::within(self.module_around())
        }
    }
    /// `(crate)`, `(in a::b)`, .. or nothing.
    fn restriction(&mut self) -> VisRef {
        if self.t().kind() != k::LP {
            return VisRef::EVERYWHERE;
        }
        let (word, is_alone) = (self.g.tok(self.p + 1), self.t().payload() == 2);
        let vis = if (word == kw(s::CRATE) || self.g.is_root(word)) && is_alone {
            VisRef::within_final(self.g.root.peek())
        } else if word == kw(s::SELF) && is_alone {
            VisRef::within(self.module_around())
        } else if word == kw(s::SUPER) && is_alone {
            VisRef::path(self.p + 1)
        } else if word == kw(s::IN) {
            VisRef::path(self.p + 2)
        } else {
            fail(self.p + 1, "incorrect visibility restriction")
        };
        self.skip_group();
        vis
    }

    /// Reads what is in front of the name of an item: visibility, qualifiers, keyword. `None`: it was a call of a
    /// macro, which has been read.
    #[inline]
    fn head(&mut self, first: u32, start: u32, attributes: Attributes) -> Option<Head> {
        let vis = self.vis();
        let g = self.g;
        self.impl_restriction();
        let is = self.qualifiers(start);
        let mut t = self.t();
        // A union is a struct, the fields of which are all in the same place.
        let is_union = t == UNI && g.tok(self.p + 1).kind() == k::IDENT;
        if is_union {
            t = kw(s::STRUCT);
        }
        if t.kind() == k::IDENT && crate::cfg::default_item(g, self.p) {
            fail(self.p, "an item cannot be `default`");
        }
        if self.eat_gen() {
            t = self.t();
        }
        if t.kind() != k::KW {
            if self.p == start && at_mac(g, self.p) {
                self.mac(&attributes, true, &mut |c, e| c.items(e));
                return None;
            }
            crate::fx::say::no_item(g, start);
        }
        if g.tok(start) == kw(s::PUB) && t == kw(s::IMPL) {
            definitions::no_visibility(g, start, definitions::OF_ITEMS);
        }
        if !attributes.derives().is_empty() && t != kw(s::STRUCT) && t != kw(s::ENUM) {
            fail(start, NODERIVE);
        }
        // `const fn` and the like: the same without the `const`.
        let is_const_fn = g.const_fn(self.p);
        if is_const_fn {
            self.p += 1;
            t = self.t();
        }
        if t == kw(s::ASYNC) {
            self.p += 1;
            self.eat_gen();
            t = self.t();
            if !matches!(t.payload(), s::FN | s::UNSAFE | s::EXTERN) {
                fail(self.p, "expected `fn`");
            }
        }
        self.p += 1;
        let word = t.payload();
        if attributes.has_repr() && !matches!(word, s::STRUCT | s::ENUM) {
            fail(first, "attribute `repr` can only be used on structs, enums and unions");
        }
        Some(Head { first, start, at: self.p, word, attributes, vis, is, is_union, is_const_fn })
    }
    /// `impl(crate)` in front of a trait: see `may_impl`.
    fn impl_restriction(&mut self) {
        let g = self.g;
        if self.t() != kw(s::IMPL) || g.tok(self.p + 1).kind() != k::LP || !self.is_restriction() {
            return;
        }
        g.needs(self.p, Feature::ImplRestriction);
        self.p += 1;
        self.restriction();
        let (t, next) = (self.t(), g.tok(self.p + 1));
        if !g.const_trait(self.p)
            && t != kw(s::TRAIT)
            && next != kw(s::TRAIT)
            && !(t == kw(s::UNSAFE) && next == tok(k::IDENT, s::AUTO))
        {
            fail(self.p, "expected `trait`");
        }
    }
    /// Is the `impl` here, with a `(` behind it, one of `impl(crate) trait`, and not that of a tuple?
    #[cold]
    fn is_restriction(&self) -> bool {
        let g = self.g;
        let behind = g.tok(self.p + 2 + g.tok(self.p + 1).payload());
        g.tok(self.p + 2) == kw(s::IN)
            || [s::TRAIT, s::CONST, s::UNSAFE].iter().any(|word| behind == kw(*word))
            || behind == tok(k::IDENT, s::AUTO)
    }
    /// Those in front of `impl` and `trait`, of the item at `start`.
    #[inline]
    fn qualifiers(&mut self, start: u32) -> Qualifiers {
        let g = self.g;
        let next = |c: &Self, n: u32| g.tok(c.p + n);
        // `default impl`, `default unsafe impl`.
        let default = self.t().kind() == k::IDENT
            && crate::cfg::default_item(g, self.p)
            && (next(self, 1) == kw(s::IMPL) || next(self, 1) == kw(s::UNSAFE) && next(self, 2) == kw(s::IMPL));
        if default {
            g.needs(self.p, Feature::Specialization);
            self.p += 1;
        }
        let konst = self.t().kind() == k::KW && g.const_trait(self.p);
        if konst {
            g.needs(self.p, Feature::ConstTraitImpl);
            self.p += 1;
        }
        let unsaf = self.t() == kw(s::UNSAFE)
            && (next(self, 1) == kw(s::TRAIT)
                || next(self, 1) == kw(s::IMPL)
                || next(self, 1) == tok(k::IDENT, s::AUTO) && next(self, 2) == kw(s::TRAIT));
        if unsaf {
            self.p += 1;
        }
        let auto = self.t() == tok(k::IDENT, s::AUTO) && next(self, 1) == kw(s::TRAIT);
        if auto {
            g.gate(start, "auto_traits");
            self.p += 1;
        }
        Qualifiers { default, konst, unsaf, auto }
    }
}

/// Where the item at `q` starts behind its attributes.
pub fn behind_attributes(g: &G, mut q: u32) -> u32 {
    while g.tok(q) == k::HASH {
        q += g.tok(q + 1).payload() + 2;
    }
    q
}
