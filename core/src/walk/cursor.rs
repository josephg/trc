//! The cursor of a walk: moving over tokens, and the errors for what is not there.
use super::Collect;
use crate::{glob::*, lex::*};

/// The list of generic parameters of an item.
#[derive(Clone, Copy, Default)]
pub(super) struct Generics {
    /// As rows have it: where the `<` is, with `GC`, or 0 without parameters that are types or constants.
    pub list: u32,
    /// How many of these there are.
    pub n: u32,
}

impl Collect<'_> {
    #[inline]
    pub(super) fn t(&self) -> u32 {
        self.g.tok(self.p)
    }
    #[inline]
    pub(super) fn eat(&mut self, t: u32) -> bool {
        let r = self.t() == t;
        self.p += r as u32;
        r
    }
    /// Moves over the `gen` of a fn.
    #[inline]
    pub(super) fn eat_gen(&mut self) -> bool {
        let r = self.t() == GENI && self.g.gen_fn(self.p);
        if r {
            self.g.needs(self.p, Feature::GenBlocks);
            self.p += 1;
        }
        r
    }
    pub(super) fn ident(&mut self) -> u32 {
        let t = self.t();
        if t.kind() != k::IDENT {
            crate::fail::syntax(self.p, "expected identifier");
        }
        self.p += 1;
        t.payload()
    }
    pub(super) fn want(&mut self, t: u32, what: &str) {
        if !self.eat(t) {
            self.no_item();
            if t == kw(s::FN) {
                self.no_fn();
            }
            crate::fail::syntax(self.p, format!("expected {what}"));
        }
    }
    /// Rejects attributes at the end of a block of items.
    pub(super) fn no_item(&self) {
        if self.t().kind() == k::RC && self.g.tok(self.p - 1) == k::RB {
            crate::fail::syntax(self.p - 1, "expected item after attributes");
        }
    }
    /// Is there an `async` behind the visibility at `q`?
    #[cold]
    pub(super) fn has_async(&self, q: u32) -> bool {
        (q..q + 9)
            .map(|q| self.g.tok(q))
            .take_while(|t| !matches!(t.kind(), k::LC | k::SEMI | k::EOF) && *t != kw(s::FN))
            .any(|t| t == kw(s::ASYNC))
    }
    /// Behind what may stand before a `fn` there is none.
    #[cold]
    pub(super) fn no_fn(&self) -> ! {
        let g = self.g;
        let (t, next) = (self.t(), g.tok(self.p + 1));
        if self.has_async(self.p) {
            crate::fail::syntax(self.p, "expected `extern` or `fn`, found `async`");
        }
        if t.kind() != k::IDENT {
            crate::fx::say::left_over(g, self.p, "expected `fn`").raise();
        }
        if g.name(t.payload()) == "async" && (next == kw(s::FN) || next == kw(s::UNSAFE)) {
            fail(self.p, "`async fn` is not permitted in Rust 2015");
        }
        if next.kind() == k::LP || next == k::LT {
            fail(self.p, "missing `fn` for function definition");
        }
        crate::fail::syntax(self.p + 1, "expected one of `!` or `::`")
    }
    /// The fn with the parameters at `sig` has no body, or one that something follows as if it were a generic argument.
    #[cold]
    pub(super) fn no_body(&self, sig: u32) -> ! {
        let mut q = sig;
        while q < self.p {
            let t = self.g.tok(q);
            if matches!(t.kind(), k::LC | k::LP | k::LB) {
                q += t.payload();
            }
            q += 1;
            if t.kind() == k::LC && self.g.tok(q) == k::COMMA {
                crate::fx::say::left_over(self.g, q, "expected item, found `,`").raise();
            }
        }
        let start = crate::attr::head_of(self.g, sig - 1);
        let of_impl = crate::spans::item_around(self.g, start) == Some(s::IMPL);
        let msg = if of_impl {
            "associated function in `impl` without body"
        } else {
            "free function without a body"
        };
        fail(start, msg)
    }
    /// Over a `where` in front of the `=` of a type.
    pub(super) fn to_eq(&mut self) {
        if self.t() == kw(s::WHERE) {
            while !matches!(self.t().kind(), k::EQ | k::GE | k::SHREQ | k::SEMI | k::EOF | k::RC) {
                match self.t().kind() {
                    k::LP | k::LB | k::LC => self.p += self.t().payload() + 1,
                    // The `=` of `Iterator<Item = u8>` is not the one.
                    k::LT | k::SHL => self.p = self.g.skip_angles(self.p),
                    _ => self.p += 1,
                }
            }
        }
    }
    /// The `=` of a `type` whose name ends at `name`. In `type A<T>= ..` the lexer has read `>=`.
    pub(super) fn want_eq(&mut self, name: u32) {
        self.to_eq();
        if matches!(self.t(), k::GE | k::SHREQ) && self.g.ends_in_eq(name, self.p) {
            self.p += 1;
        } else {
            self.want(k::EQ, "`=`");
        }
    }
    /// Skips `! (..)`, or the type `!`.
    #[cold]
    pub(super) fn skip_call(&mut self) {
        if self.g.tok(self.p - 1).kind() == k::MACID {
            self.p += 1;
            self.skip_group();
        } else {
            self.p += 1;
        }
    }
    pub(super) fn skip_group(&mut self) {
        self.p += self.t().payload() + 1;
    }
    /// Where the list of parameters here is, if there are lifetimes in it, or 0, as rows have it.
    #[inline]
    pub(super) fn lifetimes(&self) -> u32 {
        if self.t() == k::LT && matches!(self.g.tok(self.p + 1).kind(), k::LIFE | k::HASH) {
            self.p
        } else {
            0
        }
    }
    /// Skips `<...>`, if it is there.
    pub(super) fn skip_generics(&mut self) -> Generics {
        if self.t() != k::LT {
            return Generics::default();
        }
        let (g, start, mut flag) = (self.g, self.p, 0);
        let (n, end) = g.generics(start, |_, q| {
            if g.tok(q - 1) == kw(s::CONST) {
                flag = GC;
            }
        });
        self.p = end;
        Generics { list: if n == 0 { 0 } else { start | flag }, n }
    }
    /// At the `{` of a body, not of a generic argument?
    pub(super) fn at_body(&self) -> bool {
        self.t().kind() == k::LC
            && !matches!(self.g.tok(self.p + self.t().payload() + 1).kind(), k::COMMA | k::GT | k::SHR | k::RB)
    }
    pub(super) fn skip_where(&mut self) {
        if self.t() == kw(s::WHERE) {
            while !self.at_body() && self.t().kind() != k::SEMI {
                if self.t() == k::EOF {
                    crate::fail::syntax(self.p, "expected `{`");
                }
                if self.t().kind() == k::LC {
                    self.skip_group();
                    continue;
                }
                if matches!(self.t().kind(), k::LP | k::LB) {
                    self.p += self.t().payload();
                }
                self.p += 1;
            }
        }
    }
    pub(super) fn skip_to_semi(&mut self) {
        let q = self.p;
        loop {
            match self.t().kind() {
                k::SEMI => break,
                k::LP | k::LB | k::LC => self.skip_group(),
                // Behind that is what others read.
                k::EOF | k::RC => fail(q, crate::blame::NO_SEMI),
                _ => self.p += 1,
            }
        }
        self.p += 1;
    }
}
