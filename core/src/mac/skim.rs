//! Where a piece of Rust ends: an expression, a type, a pattern, an item. This is the grammar that macro fragments
//! need, and others use it to skip code (`G::skip_expr` and its kin).
//!
//! `Skim` looks at each token outside brackets once and builds nothing. What is in brackets is checked when the
//! expansion is parsed, or by syntax.rs, which looks into them (`DEEP`).
use super::*;

/// How much of the `>>`, `>=` or `>>=` at the cursor is used up: generic arguments end with a `>` each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Used {
    Nothing,
    /// The first `>`.
    One,
    /// Both of the `>>=`.
    Two,
}

/// Finds where a fragment ends. It looks at each token outside brackets once and builds nothing: what is in brackets is
/// checked when the expansion is parsed.
pub(super) struct Skim<'g, const DEEP: bool> {
    pub(super) g: &'g G,
    pub(super) used: Used,
    /// The first `<` of the `<<` at the cursor is used up.
    pub(super) is_in_shl: bool,
    /// Was the last expression a comparison?
    pub(super) is_comparison: bool,
    /// Brackets that `inside` was called for.
    pub(super) groups: u32,
    /// A `let` may follow: this is a condition.
    pub(super) lets: bool,
    /// What is read is cut out by a `cfg`.
    pub(super) cut: bool,
    /// What is not Rust in the blocks so far, if one goes on behind it.
    pub(super) broken: Option<Vec<syntax::Broken>>,
}

/// The expressions from `q` to `e`, which commas separate: the arguments of a macro of the library.
pub fn arguments(g: &G, mut q: u32, e: u32) -> Vec<std::ops::Range<u32>> {
    let mut found = vec![];
    while q < e {
        if g.tok(q) == k::COMMA {
            fail(q, "expected expression, found `,`");
        }
        let to = skim(g).frag(Fragment::Expr, q);
        if to < e && g.tok(to) != k::COMMA {
            fail(to, "expected token: `,`");
        }
        found.push(q..to);
        q = to + 1;
    }
    found
}

pub(super) fn skim(g: &G) -> Skim<'_, false> {
    Skim::new(g)
}

impl<const DEEP: bool> Skim<'_, DEEP> {
    pub(super) fn new(g: &G) -> Skim<'_, DEEP> {
        Skim {
            g,
            used: Used::Nothing,
            is_in_shl: false,
            is_comparison: false,
            groups: 0,
            lets: false,
            cut: false,
            broken: None,
        }
    }
    /// The token at `q`, or what is left of the one at the cursor.
    pub(super) fn t(&self, q: u32) -> u32 {
        match (self.g.tok(q), self.used) {
            (k::SHL, _) if self.is_in_shl => k::LT,
            (k::SHR, Used::One | Used::Two) => k::GT,
            (k::GE, Used::One | Used::Two) | (k::SHREQ, Used::Two) => k::EQ,
            (k::SHREQ, Used::One) => k::GE,
            (t, _) => t,
        }
    }
    pub(super) fn group(&self, q: u32) -> u32 {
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
    pub(super) fn behind(&self, q: u32, t: u32) -> u32 {
        q + self.g.glued(q, t).tokens
            + (matches!(t.kind(), k::CHAR | k::BYTE | k::STR | k::BSTR) && self.g.tok(q + 1) == odd::SUFFIX) as u32
    }
    /// Kind of the fragment whose `NTO` is at `q`.
    pub(super) fn nt(&self, q: u32) -> Fragment {
        self.g.fragment_at(q)
    }
    pub(super) fn want(&self, q: u32, t: u32, what: &str) -> u32 {
        if self.t(q) != t {
            fail(q, format!("expected {what}"));
        }
        q + 1
    }
    pub(super) fn body(&mut self, q: u32) -> u32 {
        if self.t(q).kind() != k::LC && !(self.t(q).kind() == k::NTO && self.nt(q) == Fragment::Block) {
            if DEEP {
                let end = begins_expr(self.t(q)).then(|| guard(|| self.expr(q, false)).ok()).flatten();
                crate::follow::no_block(self.g, q, end).raise();
            }
            fail(q, "expected `{`");
        }
        self.within(q, In::Block)
    }
    pub(super) fn is(&self, q: u32, s: u32) -> bool {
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

    pub(super) fn expr(&mut self, mut q: u32, ns: bool) -> u32 {
        let mut cmp = false;
        // May a `let` stand here, and in this condition at all?
        let chain = DEEP && std::mem::take(&mut self.lets);
        let mut lets = chain;
        loop {
            let from = q;
            q = self.signs(q);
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
            q = self.behind_operand(q);
            while self.is(q, s::AS) {
                q = self.ty(q + 1, false);
                q = self.behind_operand(q);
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
                    self.is_comparison = cmp;
                    return q;
                }
            }
        }
    }
    /// Skips what stands before an operand and belongs to it, as `&mut`.
    pub(super) fn signs(&mut self, mut q: u32) -> u32 {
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
                _ => return q,
            }
        }
    }
    /// Skips what stands behind an operand and belongs to it, as `.a(b)?`.
    pub(super) fn behind_operand(&mut self, mut q: u32) -> u32 {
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
                _ => return q,
            }
        }
    }
    /// The end of `if`, `match`, a loop or a block.
    pub(super) fn at_block(&self, q: u32) -> bool {
        blocklike(self.t(q)) || self.is(q, s::CONST) && self.t(q + 1).kind() == k::LC
    }
    pub(super) fn block_like(&mut self, mut q: u32) -> u32 {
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
    pub(super) fn operand(&mut self, mut q: u32, ns: bool) -> u32 {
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
            k::NTO
                if matches!(
                    self.nt(q),
                    Fragment::Expr | Fragment::Expr2021 | Fragment::Literal | Fragment::Block | Fragment::Path
                ) =>
            {
                self.group(q)
            }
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
                s::BECOME => self.expr(q + 1, ns),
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
    pub(super) fn path(&mut self, mut q: u32, ty: bool) -> u32 {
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
            if t.kind() == k::NTO && matches!(self.nt(q), Fragment::Path | Fragment::Ty) {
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
    pub(super) fn lt(&mut self, q: u32) -> u32 {
        match self.g.tok(q) {
            k::LT => q + 1,
            k::SHL => {
                self.is_in_shl = !self.is_in_shl;
                q + !self.is_in_shl as u32
            }
            _ => fail(q, "expected `<`"),
        }
    }
    pub(super) fn gt(&mut self, q: u32) -> u32 {
        match (self.g.tok(q), self.used) {
            (k::GT, _) => q + 1,
            (k::SHR | k::GE | k::SHREQ, Used::Nothing) => {
                self.used = Used::One;
                q
            }
            (k::SHREQ, Used::One) => {
                self.used = Used::Two;
                q
            }
            (k::SHR, _) => {
                self.used = Used::Nothing;
                q + 1
            }
            _ => fail(q, "expected `>`"),
        }
    }
    /// Is there a `=`? Then it is used up.
    pub(super) fn eats_eq(&mut self, q: u32) -> bool {
        let r = self.t(q) == k::EQ;
        if r {
            self.used = Used::Nothing;
        }
        r
    }
    pub(super) fn args(&mut self, mut q: u32) -> u32 {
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
                k::NTO
                    if matches!(
                        self.nt(q),
                        Fragment::Literal | Fragment::Expr | Fragment::Expr2021 | Fragment::Block
                    ) =>
                {
                    self.group(q)
                }
                k::IDENT if self.t(q + 1) == k::EQ => {
                    if DEEP {
                        self.const_arg_or_type(q + 2)
                    } else {
                        self.ty(q + 2, false)
                    }
                }
                k::IDENT if self.t(q + 1) == k::COLON => match self.t(q + 2) {
                    k::COMMA | k::GT | k::SHR | k::GE | k::SHREQ => q + 2,
                    _ => self.bounds(q + 2),
                },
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
    pub(super) fn bounds(&mut self, mut q: u32) -> u32 {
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
    pub(super) fn bound(&self, q: u32) -> bool {
        let t = self.t(q);
        matches!(t.kind(), k::LIFE | k::LP | k::IDENT | k::MACID | k::PATH | k::LT | k::SHL)
            || t.kind() == k::NTO && !matches!(self.nt(q), Fragment::Ty | Fragment::Expr)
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
    pub(super) fn ty(&mut self, mut q: u32, plus: bool) -> u32 {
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
            k::NTO if matches!(self.nt(q), Fragment::Ty | Fragment::Path) => self.group(q),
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
                    // That there is no bound is no matter of syntax.
                    let is_empty = self.cut && !self.bound(q + 1) && !self.modifier(q + 1);
                    return if is_empty { q + 1 } else { self.bounds(q + 1) };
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
    pub(super) fn pat(&mut self, mut q: u32, alt: bool) -> u32 {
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
            k::NTO if matches!(self.nt(q), Fragment::Pat | Fragment::PatParam) => return self.group(q),
            _ => q = self.range_end(q),
        }
        if matches!(self.t(q).kind(), k::LP | k::LC)
            && !literal(self.g.tok(q - 1))
            && (self.g.tok(q - 1).kind() != k::NTC && !closes(self.g.tok(q - 1))
                || self.t(from).kind() == k::NTO && self.nt(from) == Fragment::Path)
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
    pub(super) fn bound_starts(&self, q: u32) -> bool {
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
            k::NTO
                if matches!(self.nt(q), Fragment::Expr | Fragment::Expr2021 | Fragment::Literal | Fragment::Path) =>
            {
                self.group(q)
            }
            k::IDENT | k::MACID | k::PATH | k::LT | k::SHL | k::KW if t.kind() != k::KW || path_kw(t) => {
                let q = self.path(q, false);
                self.call(q)
            }
            // Any other could be meant as a name.
            k::KW if t != kw(s::IN) => fail(q, "expected identifier"),
            _ => fail(q, "expected pattern"),
        }
    }
    pub(super) fn attrs(&mut self, mut q: u32) -> u32 {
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
    pub(super) fn vis(&self, q: u32) -> u32 {
        if self.t(q).kind() == k::NTO && self.nt(q) == Fragment::Vis {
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
        if self.t(q).kind() == k::NTO && self.nt(q) == Fragment::Item {
            return Some(self.group(q));
        }
        let mut q = self.attrs(q);
        if self.t(q).kind() == k::NTO && self.nt(q) == Fragment::Item {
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
                        k::NTO if !semi && d <= 0 && self.nt(q) == Fragment::Block => return Some(self.group(q)),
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
        if self.t(q).kind() == k::NTO && self.nt(q) == Fragment::Stmt {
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
        if self.t(q).kind() == k::NTO && self.nt(q) == Fragment::Meta {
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
    pub(super) fn starts(&self, kind: Fragment, q: u32) -> bool {
        let t = self.t(q);
        if t.kind() == k::NTO {
            return self.fits(kind, q) != Fits::No;
        }
        match kind {
            Fragment::Block => t.kind() == k::LC,
            Fragment::Expr => (begins_expr(t) || t == kw(s::UNDERSCORE)) && t != kw(s::LET),
            Fragment::Expr2021 => begins_expr(t) && t != kw(s::LET) && t != kw(s::CONST),
            Fragment::Ident => matches!(t.kind(), k::IDENT | k::MACID) || t.kind() == k::KW && t != kw(s::UNDERSCORE),
            Fragment::Lifetime => t.kind() == k::LIFE,
            Fragment::Literal => literal(t) || t == k::MINUS,
            Fragment::Pat | Fragment::PatParam => {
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
                    || t == k::OR && kind == Fragment::Pat
            }
            Fragment::Path | Fragment::Meta => matches!(t.kind(), k::IDENT | k::MACID | k::KW | k::PATH),
            Fragment::Ty => begins_type(t),
            Fragment::Vis => matches!(t.kind(), k::COMMA | k::KW) || begins_type(t),
            _ => t != k::EOF && !closes(t),
        }
    }
    /// Can the matched fragment at `q` be matched as `kind`?
    fn fits(&self, kind: Fragment, q: u32) -> Fits {
        let fits = self.nt(q).fits(kind);
        if fits != Fits::Depends {
            return fits;
        }
        let (a, e) = (self.g.tok(q + 1), q + self.g.tok(q).payload());
        if kind == Fragment::Literal {
            let is_one = literal(a) && q + 2 == e || a == k::MINUS && literal(self.g.tok(q + 2)) && q + 3 == e;
            return if is_one { Fits::Yes } else { Fits::No };
        }
        let has_arguments = || (q + 1..e).any(|q| matches!(self.g.tok(q), k::LT | k::SHL));
        if (matches!(a.kind(), k::IDENT | k::PATH) || path_kw(a)) && (kind == Fragment::Path || !has_arguments()) {
            Fits::Yes
        } else {
            Fits::Fails
        }
    }
    /// The end of the fragment at `q`, for which `starts` holds.
    pub(super) fn frag(&mut self, kind: Fragment, q: u32) -> u32 {
        let t = self.t(q);
        if t.kind() == k::NTO && self.fits(kind, q) == Fits::Fails {
            fail(q, format!("expected {}, found a matched fragment", self.g.frag_name(kind)));
        }
        match kind {
            Fragment::Tt => {
                if opens(t) {
                    self.group(q)
                } else {
                    self.behind(q, t)
                }
            }
            Fragment::Expr | Fragment::Expr2021 => {
                if (k::IDENT..=k::BSTR).contains(&t.kind())
                    && t.kind() != k::KW
                    && matches!(self.t(q + 1).kind(), k::COMMA | k::SEMI | k::RP | k::RB | k::RC | k::FATARROW)
                {
                    q + 1
                } else {
                    self.expr(q, false)
                }
            }
            Fragment::Ident | Fragment::Lifetime => q + 1,
            Fragment::Block => self.group(q),
            Fragment::Literal => {
                if t.kind() == k::NTO {
                    return self.group(q);
                }
                let q = q + (t == k::MINUS) as u32;
                if !literal(self.t(q)) {
                    fail(q, "unexpected token: expected a literal");
                }
                self.behind(q, self.t(q))
            }
            Fragment::Pat => self.pat(q, true),
            Fragment::PatParam => self.pat(q, false),
            Fragment::Path => self.path(q, true),
            Fragment::Meta => self.meta(q),
            Fragment::Stmt => {
                if t.kind() == k::NTO && self.nt(q) == Fragment::Item {
                    self.group(q)
                } else {
                    self.stmt(q)
                }
            }
            Fragment::Item => self.item(q).unwrap_or_else(|| fail(q, "expected an item keyword")),
            Fragment::Ty => self.ty(q, true),
            _ => self.vis(q),
        }
    }
}

impl G {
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
