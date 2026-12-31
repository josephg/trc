//! Traits and impls, and the items in them.
use super::{
    fns::{marks_of, BodyIs},
    items::Head,
    *,
};
use crate::{definitions, lex::*, mac::syntax::Around};

/// An associated type of trait `tr`, at `tok`: one that an `impl Trait` in the result of a fn stands for.
fn unnamed_type(tr: TraitId, tok: u32) -> AType {
    AType {
        said: 0,
        name: s::IMPL,
        of: Told::new(Giver::Trait(tr).into()),
        tok,
        b0: BoundId::default(),
        nb: 0,
        hid: Told::new(None),
        defines: Maybe::NONE,
        end: Told::new(None),
        gt: 0,
        np: 0,
        w0: BoundId::default(),
        nw: 0,
        rlx: false,
        sized: false,
        has_size: false,
        stands: StandsBits::RESULT,
        alias: Maybe::NONE,
    }
}

impl Collect<'_> {
    /// Reads the `{..}` at the cursor, of the item that starts at `first`, with `f`, which is given its end and says if
    /// it could read all. If there are macros in it that are not known yet, the whole item becomes a hole: false.
    pub(super) fn block(&mut self, first: u32, f: impl FnOnce(&mut Self, u32) -> bool) -> bool {
        if self.t().kind() != k::LC {
            let suffix = (self.p.saturating_sub(2)..self.p + 3).find(|q| self.g.tok(*q) == odd::SUFFIX);
            crate::fail::syntax(suffix.unwrap_or(self.p), "expected `{`");
        }
        let end = self.p + self.t().payload();
        let (bodies, before) = (self.bodies.len(), self.found.lengths());
        let mut is_cut_out = false;
        let mut is_known = !self.block_waits();
        if is_known {
            self.p += 1;
            if self.t() == k::HASH {
                let (start, inside) = inner(self.g, self.p);
                self.p = start;
                is_cut_out = inside.cut_out();
            }
            // What the macros in it made may call others.
            is_known = !is_cut_out && f(self, end) && !self.bodies_wait(bodies);
        }
        self.p = end + 1;
        if !is_known {
            self.found.cut_to(before);
            self.bodies.truncate(bodies);
            // Without what a `#![cfg]` cuts out there is nothing to come back to.
            if !is_cut_out {
                self.leave_hole(first, false);
            }
        }
        is_known
    }

    /// An impl, with the cursor behind the keyword.
    pub(super) fn impl_block(&mut self, h: &Head) {
        let g = self.g;
        let lt = self.lifetimes();
        // `impl <T as Tr>::X {`: a type.
        let is_type = self.t() == k::LT
            && g.tok(self.p + 1).kind() == k::IDENT
            && !matches!(g.tok(self.p + 2), k::GT | k::COMMA | k::COLON | k::EQ);
        let gt = if is_type { 0 } else { self.skip_generics().list };
        let neg = self.t() == k::BANG
            && !matches!(g.tok(self.p + 1), x if x.kind() == k::LC || x == kw(s::FOR))
            && self.eat(k::BANG);
        if neg {
            g.gate(self.p - 1, "negative_impls");
        }
        let ty_tok = self.p;
        let for_tok = self.impl_for();
        self.blocks_in_types(h.start);
        let wrong = match (for_tok.is_some(), neg) {
            (_, true) if h.is.default => "negative impls cannot be default impls",
            (false, false) if h.is.default => "inherent impls cannot be default",
            (false, true) => "inherent impls cannot be negative",
            (false, false) if h.is.unsaf => "inherent impls cannot be unsafe",
            _ => "",
        };
        if !wrong.is_empty() {
            fail(ty_tok, wrong);
        }
        let (items, fns) = (self.found.assoc.len(), self.found.fns.len());
        let is = ImplIs { of_trait: for_tok.is_some(), konst: h.is.konst };
        if !self.block(h.first, |c, end| c.impl_items(end, is)) {
            return;
        }
        self.all_const(h, fns);
        let n = (self.found.assoc.len() - items) as u32;
        let id = TImplId::at(self.found.trait_impls);
        if is.of_trait {
            self.found.trait_impls += 1;
        } else {
            self.found.inherent += n;
        }
        self.found.impls.push(Impl {
            said: 0,
            module: self.m.in_row(),
            gt,
            lt,
            ty_tok,
            for_tok: for_tok.unwrap_or(0),
            items: items as u32,
            n,
            id,
            neg,
            part: h.is.default,
            uns: h.is.unsaf,
            konst: h.is.konst,
            written: Maybe::NONE,
        });
    }
    /// The fns from number `from` on are in a `const impl` or a `const trait`, if `h` is one.
    fn all_const(&mut self, h: &Head, from: usize) {
        if h.is.konst {
            self.found.fns[from..].iter_mut().for_each(|f| f.marks.add(FnMark::Const));
        }
    }
    /// Moves to the `{` of an impl. Where its `for` is.
    fn impl_for(&mut self) -> Option<u32> {
        let g = self.g;
        let mut at = None;
        while !self.at_body() {
            if self.t() == k::EOF {
                crate::fail::syntax(self.p, "expected `{`");
            }
            if matches!(self.t().kind(), k::LC | k::LP | k::LB) {
                self.skip_group();
                continue;
            }
            // That of `for<'a>` is another one.
            if self.t() == kw(s::FOR)
                && at.is_none()
                && !(g.tok(self.p + 1) == k::LT && (g.tok(self.p + 2).kind() == k::LIFE || g.tok(self.p + 2) == k::GT))
            {
                at = Some(self.p);
            }
            if self.t() == k::BANG {
                self.skip_call();
            } else {
                self.p += 1;
            }
        }
        at
    }
    /// False: the impl must wait for a macro.
    fn impl_items(&mut self, end: u32, of: ImplIs) -> bool {
        while self.p < end {
            let first = self.p;
            let attributes = self.attributes();
            let start = self.p;
            if attributes.cut_out() {
                self.p = self.cut_out(self.p, Around::Impl);
                continue;
            }
            if !attributes.derives().is_empty() {
                fail(self.p, NODERIVE);
            }
            if self.name_waits(&attributes) {
                return false;
            }
            if attributes.foreign() {
                if !self.foreign_in(first, &mut |c, e| c.impl_items(e, of)) {
                    return false;
                }
                continue;
            }
            if of.of_trait && self.t() == kw(s::PUB) {
                definitions::no_visibility(self.g, self.p, definitions::OF_TRAIT);
            }
            let vis = self.vis();
            let is_default = self.t().kind() == k::IDENT && crate::cfg::default_item(self.g, self.p);
            // In an impl without a trait it says nothing.
            if is_default {
                self.p += 1;
            }
            let is_const = self.fn_qualifiers(of);
            if self.at_call() {
                if self.g.tok(start) == kw(s::PUB) {
                    fail(start, "can't qualify macro invocation with `pub`");
                }
                if !self.mac_in(&attributes, &mut |c, e| c.impl_items(e, of)) {
                    return false;
                }
                continue;
            }
            let Some((name, item)) = self.impl_item(&attributes, is_const) else {
                continue;
            };
            if is_default {
                self.specializes(start, item);
            }
            if dk(item) == d::FN {
                self.symbol(&attributes, FnId::of(item).into(), false);
            }
            self.found.assoc.push(FoundAssoc { name, item, vis });
        }
        true
    }
    /// Skips `const` and `async` in front of a fn of an impl: was there a `const`?
    fn fn_qualifiers(&mut self, of: ImplIs) -> bool {
        let is_const = self.g.const_fn(self.p);
        if is_const {
            if of.of_trait {
                self.g.note_wrong(CompileError::new(self.p, CONST_IN_IMPL));
            }
            if of.konst {
                fail(self.p, "redundant `const` fn marker in const impl");
            }
            self.p += 1;
        }
        if self.t() == kw(s::ASYNC) && self.g.item_at(self.p) {
            if of.konst {
                fail(self.p, "async functions are not allowed in `const` impls");
            }
            self.p += 1;
        }
        self.eat_gen();
        is_const
    }
    /// At the call of a macro in an impl or a trait?
    fn at_call(&self) -> bool {
        let is_item = |t: u32| {
            [s::FN, s::TYPE, s::CONST, s::UNSAFE, s::EXTERN]
                .iter()
                .any(|word| t == kw(*word))
        };
        !is_item(self.t()) && at_mac(self.g, self.p)
    }
    /// An item of an impl, from its keyword on: its name, and what it is. `None`: it is not there, see `func`.
    fn impl_item(&mut self, attributes: &Attributes, is_const: bool) -> Option<(u32, Def)> {
        if self.eat(kw(s::TYPE)) {
            let name = self.ident();
            let after = self.p;
            if self.t() == k::LT {
                self.p = self.g.skip_angles(after);
            }
            self.want_eq(after);
            self.skip_to_semi();
            self.blocks_in_types(after);
            return Some((name, mkdef(d::ATYPE, self.g.type_at.extend(&[after]))));
        }
        if self.eat(kw(s::CONST)) {
            let c = self.assoc_const();
            return Some((self.found.consts[c.row()].name, c.def()));
        }
        let f = if self.eat(kw(s::FN)) {
            self.func(attributes, BodyIs::Needed)
        } else {
            self.qualified_fn(attributes, BodyIs::Needed)
        }?;
        let found = &mut self.found.fns[f.row()];
        found.marks.add_if(is_const, FnMark::Const);
        found.marks.add_all(marks_of(attributes));
        Some((found.name, f.def()))
    }
    /// `item`, which begins at `start`, is a `default` one.
    fn specializes(&mut self, start: u32, item: Def) {
        let g = self.g;
        let (feature, tok) = match dk(item) {
            d::FN => (Feature::MinSpecialization, self.found.fns[di(item)].sig),
            d::CONST => (Feature::Specialization, self.found.consts[di(item)].tok),
            _ => (Feature::Specialization, g.type_at[di(item)]),
        };
        g.needs(start, feature);
        g.dflts.lock().unwrap().push(tok);
    }

    /// A trait, with the cursor at its name.
    pub(super) fn trait_block(&mut self, h: &Head) {
        let (g, at) = (self.g, h.at);
        let mut a = self.trait_head(h);
        let id = TraitId::new(self.found.traits.len());
        if matches!(self.t(), k::EQ | k::GE | k::SHREQ) {
            g.needs(at, Feature::TraitAlias);
            if h.is.unsaf {
                fail(at, "trait aliases cannot be `unsafe`");
            }
            a.spec = 3;
            self.skip_to_semi();
            self.blocks_in_types(h.start);
            self.found.traits.push(a);
            return self.define(a.name, id.def(), Def::NONE, h.vis, at);
        }
        while !self.at_body() {
            if self.t() == k::EOF {
                crate::fail::syntax(self.p, "expected `{`");
            }
            if self.t().kind() == k::LC {
                self.skip_group();
                continue;
            }
            self.p += 1;
        }
        self.blocks_in_types(h.start);
        let mut lang = LangBits::NONE;
        if !self.block(h.first, |c, end| c.trait_items(end, id, &mut lang)) {
            return;
        }
        if a.lang.is_none() {
            a.lang = lang;
        }
        self.all_const(h, a.f0.row());
        a.nf = self.found.fns.len() as u32 - a.f0.bits();
        a.nc = self.found.consts.len() as u32 - a.c0.bits();
        a.nt = self.found.atys.len() as u32 - a.t0.bits();
        if a.nf + a.nc + a.nt != 0 {
            self.may_have_items(h, &a);
        }
        self.found.traits.push(a);
        self.define(a.name, id.def(), Def::NONE, h.vis, at);
    }
    /// A trait as far as it is known without its bounds and items.
    fn trait_head(&mut self, h: &Head) -> Trait {
        let at = h.at;
        let says = |a: Attribute| h.attributes.has(a) as u8;
        let name = self.ident();
        let lt = self.lifetimes();
        let generics = self.skip_generics();
        if h.is.auto && h.is.konst {
            fail(at, "auto traits cannot be const");
        }
        if h.is.auto && (generics.n != 0 || lt != 0) {
            fail(at, "auto traits cannot have generic parameters");
        }
        if h.is.auto && self.t().kind() != k::LC {
            fail(self.p, "auto traits cannot have super traits or lifetime bounds");
        }
        Trait {
            said: 0,
            lang: h.attributes.lang(),
            name,
            module: self.m.in_row(),
            gt: generics.list,
            lt,
            tok: self.p,
            np: 1 + self.g.lifes_of(lt).len() as u32 + generics.n,
            nl: self.g.lifes_of(lt).len() as u32,
            f0: FnId::new(self.found.fns.len()),
            nf: 0,
            c0: ConstId::new(self.found.consts.len()),
            nc: 0,
            t0: ATyId::new(self.found.atys.len()),
            nt: 0,
            b0: BoundId::default(),
            ns: 0,
            na: 0,
            nb: 0,
            state: BoundsAre::Unread,
            sized: false,
            auto: h.is.auto || h.attributes.lang().is(La::FNPTR),
            uns: h.is.unsaf,
            konst: h.is.konst,
            spec: says(Attribute::SpecializationMarker)
                | says(Attribute::SpecializationTrait) << 1
                | says(Attribute::Marker) << 2
                | says(Attribute::Coinductive) << 3,
        }
    }
    /// Trait `a` has items: rejects those that must not.
    fn may_have_items(&self, h: &Head, a: &Trait) {
        if h.is.auto {
            let f = self.found.fns.get(a.f0.row()).map(|f| f.sig - 1);
            let c = self.found.consts.get(a.c0.row()).map(|c| c.tok);
            let t = self.found.atys.get(a.t0.row()).map(|t| t.tok);
            let first = [f, c, t].into_iter().flatten().min().unwrap();
            fail(first, "auto traits cannot have associated items");
        }
        if a.is_mark() || a.may_overlap() {
            let open = (h.at..).find(|q| self.g.tok(*q).kind() == k::LC).unwrap();
            fail(attrs(self.g, open + 1).0, "marker traits cannot have associated items");
        }
    }
    /// The items of trait `id`. Some traits are known by an attribute of one of their fns: `known_by`. False: the trait
    /// must wait for a macro.
    fn trait_items(&mut self, end: u32, id: TraitId, known_by: &mut LangBits) -> bool {
        while self.p < end {
            let first = self.p;
            let attributes = self.attributes();
            if attributes.cut_out() {
                self.p = self.cut_out(self.p, Around::Trait);
                continue;
            }
            let lang = attributes.lang();
            if lang.is_some() && !attributes.has(Attribute::Looked) {
                *known_by = lang;
            }
            if !attributes.derives().is_empty() {
                fail(self.p, NODERIVE);
            }
            if attributes.foreign() {
                if !self.foreign_in(first, &mut |c, e| c.trait_items(e, id, known_by)) {
                    return false;
                }
                continue;
            }
            self.eat_final();
            if self.t() == kw(s::PUB) {
                definitions::no_visibility(self.g, self.p, definitions::OF_TRAIT);
                self.vis();
            }
            if self.g.const_fn(self.p) {
                self.g.note_wrong(CompileError::new(self.p, CONST_IN_TRAIT));
                self.p += 1;
            }
            if self.t() == kw(s::ASYNC) && self.g.item_at(self.p) {
                self.p += 1;
            }
            self.eat_gen();
            if self.at_call() {
                if !self.mac_in(&attributes, &mut |c, e| c.trait_items(e, id, known_by)) {
                    return false;
                }
                continue;
            }
            let (name, def) = self.trait_item(&attributes, id);
            self.found.titems.push(TItem { def, tr: id, name, n: 0 });
        }
        true
    }
    /// Skips the `final` in front of a fn of a trait.
    fn eat_final(&mut self) {
        let next = self.g.tok(self.p + 1);
        if self.t() != kw(s::FINAL) || ![s::FN, s::UNSAFE, s::EXTERN].iter().any(|word| next == kw(*word)) {
            return;
        }
        self.g.needs(self.p, Feature::FinalAssociatedFunctions);
        self.p += 1;
        let ends = |q: &u32| matches!(self.g.tok(*q).kind(), k::LC | k::SEMI | k::EOF);
        let end = (self.p..).find(ends).unwrap();
        if self.g.tok(end).kind() != k::LC {
            fail(self.p, "`final` is only allowed on associated functions with a body");
        }
    }
    /// An item of trait `id`, from its keyword on: its name, and what it is.
    fn trait_item(&mut self, attributes: &Attributes, id: TraitId) -> (u32, Def) {
        if self.eat(kw(s::TYPE)) {
            return self.trait_type(id);
        }
        if self.eat(kw(s::CONST)) {
            let c = self.assoc_const();
            let found = &mut self.found.consts[c.row()];
            found.of_trait = Some(id).into();
            return (found.name, c.def());
        }
        let f = self.qualified_fn(attributes, BodyIs::Optional);
        let f = f.expect("only a fn that needs a body is cut out by one");
        let found = &mut self.found.fns[f.row()];
        found.of_trait = Some(id).into();
        found.marks.add_all(marks_of(attributes));
        let (name, sig, marks) = (found.name, found.sig, found.marks);
        if marks.has(FnMark::Async) {
            self.found.atys.push(unnamed_type(id, sig));
        }
        let behind = sig + self.g.tok(sig).payload() + 1;
        if self.g.tok(behind) == k::ARROW {
            self.types_in_result(behind, id);
        }
        (name, f.def())
    }
    /// `type name: ..;` of trait `id`, with the cursor at the name.
    fn trait_type(&mut self, id: TraitId) -> (u32, Def) {
        let name = self.ident();
        let end = self.p;
        let generics = self.skip_generics();
        let it = ATyId::new(self.found.atys.len());
        // Behind the name, where its own lifetimes are.
        let own = if self.g.tok(end) == k::LT { self.g.lifes_of(end).len() as u32 } else { 0 };
        let (gt, np) = (generics.list, own + generics.n);
        self.found.atys.push(AType { name, gt, np, ..unnamed_type(id, self.p) });
        let is_glued = matches!(self.t(), k::GE | k::SHREQ) && self.g.ends_in_eq(end, self.p);
        if !is_glued && !matches!(self.t(), k::COLON | k::SEMI | k::EQ) && self.t() != kw(s::WHERE) {
            crate::fail::syntax(self.p, "expected `:` or `;`");
        }
        self.skip_to_semi();
        (name, it.def())
    }
    /// Each `impl` in the result at `q` of a fn of trait `id` stands for an associated type without a name,
    /// and so does the future of an `async fn`, by the place of its parameters.
    fn types_in_result(&mut self, mut q: u32, id: TraitId) {
        loop {
            let t = self.g.tok(q);
            if matches!(t.kind(), k::LC | k::SEMI | k::EOF) || t == kw(s::WHERE) {
                return;
            }
            if t.kind() == k::MACID {
                q = past_call(self.g, q);
                continue;
            }
            if t == kw(s::IMPL) {
                self.found.atys.push(unnamed_type(id, q));
            }
            q += 1;
        }
    }
}

/// What the items of an impl have to know of it.
#[derive(Clone, Copy)]
struct ImplIs {
    of_trait: bool,
    /// `const impl`
    konst: bool,
}
const CONST_IN_TRAIT: &str = "functions in traits cannot be declared const";
const CONST_IN_IMPL: &str = "functions in trait impls cannot be declared const";
