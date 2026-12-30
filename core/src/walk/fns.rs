//! Fns, constants and statics, also those of traits and impls.
use super::{cursor::Generics, items::Head, *};
use crate::{attr, lex::*};

/// Which fns may be without a body?
#[derive(Clone, Copy, PartialEq)]
pub(super) enum BodyIs {
    Needed,
    /// Of a fn in a trait, and of an intrinsic.
    Optional,
}

/// What stands in front of the parameters of a fn.
pub(super) struct FnHead {
    /// Where its name is, and that.
    pub at: u32,
    pub name: u32,
    pub generics: Generics,
    inl: u8,
}

/// What the attributes of a fn mean for `FoundFn::marks`.
pub(super) fn marks_of(attributes: &Attributes) -> FnMarks {
    let mut marks = FnMarks::default();
    marks.add_if(attributes.has(Attribute::TrackCaller), FnMark::TrackCaller);
    marks.add_if(attributes.has(Attribute::Comptime), FnMark::Const);
    marks.add_if(attributes.has(Attribute::TargetFeature), FnMark::TargetFeature);
    marks
}
/// And for `Func::inl`.
fn inline_bits(attributes: &Attributes) -> u8 {
    attributes.iter().fold(0, |bits, a| {
        bits | match a {
            Attribute::Inline(Inline::Hint) => crate::inline::HINT_,
            Attribute::Inline(Inline::Always) => crate::inline::HINT_ | crate::inline::ALWAYS,
            Attribute::Inline(Inline::Never) => crate::inline::NEVER,
            Attribute::Looked => crate::inline::LOOK,
            _ => 0,
        }
    })
}

impl Collect<'_> {
    /// One that is not `extern`, with the cursor at its name.
    pub(super) fn plain_fn(&mut self, h: &Head) {
        let mut marks = FnMarks::default();
        marks.add_if(h.word == s::UNSAFE, FnMark::Unsafe);
        if h.attributes.has(Attribute::Intrinsic) {
            marks.add(FnMark::Intrinsic);
            self.fn_item(h, BodyIs::Optional, marks);
        } else {
            self.fn_item(h, BodyIs::Needed, marks);
        }
    }
    /// A fn, with the cursor at its name, of which `marks` are known already.
    pub(super) fn fn_item(&mut self, h: &Head, body: BodyIs, mut marks: FnMarks) {
        let at = self.p;
        let Some(f) = self.func(&h.attributes, body) else {
            return;
        };
        marks.add_all(marks_of(&h.attributes));
        marks.add_if(h.is_const_fn, FnMark::Const);
        self.found.fns[f.row()].marks.add_all(marks);
        self.symbol(&h.attributes, f.into(), false);
        self.define(self.found.fns[f.row()].name, Def::NONE, f.def(), h.vis, at);
    }
    /// `unsafe extern "C" fn ..` of a trait or an impl, see `func`.
    pub(super) fn qualified_fn(&mut self, attributes: &Attributes, body: BodyIs) -> Option<FnId> {
        self.no_item();
        let mut marks = FnMarks::default();
        marks.add_if(self.eat(kw(s::UNSAFE)), FnMark::Unsafe);
        if self.eat(kw(s::EXTERN)) {
            let is_win = self.g.is_win(self.p);
            let (behind, is_c) = self.g.abi(self.p);
            self.p = behind;
            marks.add_if(is_c, FnMark::C);
            marks.add_if(is_c && is_win, FnMark::Win);
        }
        self.want(kw(s::FN), "`fn`");
        let f = self.func(attributes, body)?;
        self.found.fns[f.row()].marks.add_all(marks);
        Some(f)
    }
    /// A fn from its name on. `None`: it is not there, `fn f() { #![cfg(off)] .. }`.
    pub(super) fn func(&mut self, attributes: &Attributes, body: BodyIs) -> Option<FnId> {
        let head = self.fn_head(attributes);
        let sig = self.parameters();
        loop {
            match self.t().kind() {
                k::LC if self.at_body() => break,
                k::LC | k::LB | k::LP => self.skip_group(),
                k::BANG => self.skip_call(),
                k::SEMI if body == BodyIs::Optional => break,
                k::SEMI | k::EOF | k::RC => self.no_body(sig),
                _ => self.p += 1,
            }
        }
        self.blocks_in_types(head.at);
        if self.t() == k::SEMI {
            self.p += 1;
            return Some(self.add_fn(head, sig, None));
        }
        let open = self.p;
        self.skip_group();
        if body == BodyIs::Needed && hollow(self.g, open) {
            return None;
        }
        self.body(open, Some(FnId::new(self.found.fns.len())));
        Some(self.add_fn(head, sig, Some(open)))
    }
    /// The name of a fn and its generic parameters.
    pub(super) fn fn_head(&mut self, attributes: &Attributes) -> FnHead {
        let g = self.g;
        let mut inl = inline_bits(attributes);
        let at = self.p;
        let name = self.ident();
        let generics = self.skip_generics();
        let panics_when_zero =
            |q: u32| g.tok(q).kind() == k::IDENT && g.name(g.tok(q).payload()) == "rustc_panics_when_zero";
        if generics.n != 0 && crate::inside() && (at..self.p).any(panics_when_zero) {
            inl |= crate::inline::LOOK;
        }
        FnHead { at, name, generics, inl }
    }
    /// Skips the parameters of a fn: where their `(` is.
    pub(super) fn parameters(&mut self) -> u32 {
        if self.t().kind() != k::LP {
            fail(self.p, "expected `(`");
        }
        let sig = self.p;
        self.skip_group();
        sig
    }
    /// `sig`: where its parameters are. `body`: its `{`.
    pub(super) fn add_fn(&mut self, f: FnHead, sig: u32, body: Option<u32>) -> FnId {
        let mut marks = FnMarks::default();
        marks.add_if(self.g.is_async(f.at), FnMark::Async);
        self.found.fns.push(FoundFn {
            name: f.name,
            module: self.m,
            sig,
            body,
            gt: f.generics.list,
            of_trait: Maybe::NONE,
            marks,
            inl: f.inl,
            abi: 0,
        });
        FnId::new(self.found.fns.len() - 1)
    }

    /// `const NAME: ..;`, with the cursor behind the keyword.
    pub(super) fn const_item(&mut self, h: &Head) {
        attr::no_symbol(self.g, &h.attributes, self.p - 1);
        let c = self.konst(FoundConstKind::Const);
        let name = self.found.consts[c.row()].name;
        if name != s::UNDERSCORE {
            self.define(name, Def::NONE, c.def(), h.vis, h.at);
        }
    }
    /// A static, with the cursor behind the keyword.
    pub(super) fn static_item(&mut self, h: &Head) {
        let is_mut = self.eat(kw(s::MUT));
        let at = self.p;
        let is_thread_local = h.attributes.has(Attribute::ThreadLocal);
        let c = self.konst(FoundConstKind::Static { is_mut, is_thread_local });
        self.symbol(&h.attributes, c.into(), false);
        self.special(&h.attributes, c);
        self.define(self.found.consts[c.row()].name, Def::NONE, c.def(), h.vis, at);
    }
    /// A constant of a trait or an impl.
    pub(super) fn assoc_const(&mut self) -> ConstId {
        if self.t() == kw(s::UNDERSCORE) {
            fail(self.p, "`const` items in this context need a name");
        }
        self.konst(FoundConstKind::Const)
    }
    /// A constant or static, with the cursor behind the keywords.
    pub(super) fn konst(&mut self, kind: FoundConstKind) -> ConstId {
        if self.t().kind() == k::LC {
            fail(
                self.p - 1,
                if self.g.feature("const_block_items") {
                    "unsupported: const block items"
                } else {
                    "const block items are experimental"
                },
            );
        }
        let name = if kind == FoundConstKind::Const && self.eat(kw(s::UNDERSCORE)) {
            s::UNDERSCORE
        } else {
            self.ident()
        };
        if self.t() == k::LT {
            fail(self.p, "a `const` item with generic parameters is experimental, and not supported");
        }
        let tok = self.p;
        self.found
            .consts
            .push(FoundConst { name, module: self.m, tok, of_trait: Maybe::NONE, kind });
        self.skip_to_semi();
        self.body(tok, None);
        ConstId::new(self.found.consts.len() - 1)
    }
}
