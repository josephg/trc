//! Macros in bodies and types: the cursor goes to the expansion and back. What `block1` does about statements is there.
use super::*;

/// What a statement has to do with macros.
pub(super) enum MacroStatement {
    None,
    /// It has defined one, and is done.
    Definition,
    /// It is a call that is a statement of its own. The cursor is at its expansion, which ends at `end`, and there is
    /// one more `Frame`.
    Call {
        end: u32,
    },
}

/// The way out of an expansion, or of brackets, that a range is read in.
pub(super) struct WayBack {
    /// The position behind it on the outside.
    after: u32,
    /// Where it ends on the inside.
    pub end: u32,
    is_expansion: bool,
}

impl<'g> Fx<'g> {
    /// Begins anew after an error, when the state is not to be trusted, and with `-Z body-order=alone`. Only the token
    /// space goes on.
    pub fn anew(&mut self) {
        let mut x = Fx::new(self.g);
        std::mem::swap(&mut x.x, &mut self.x);
        std::mem::swap(&mut x.readers, &mut self.readers);
        x.readers.iter_mut().for_each(|r| r.anew());
        *self = x;
    }
    // ------------------------------------------------------------ hygiene A variable bound by a token of a macro's
    // body gets a symbol of its own, one per name and context. All else in here works with symbols, and tokens from the
    // source keep theirs.

    /// The symbol to bind for the identifier `sym` at `q`.
    #[inline(always)]
    pub(super) fn bsym(&mut self, q: u32, sym: u32) -> u32 {
        let sym = if q < crate::load::X0 { sym } else { self.own_sym(q) };
        if let Some(l) = &mut self.lnt {
            l.name(q, sym);
        }
        sym
    }
    #[inline(never)]
    fn own_sym(&mut self, q: u32) -> u32 {
        let (sym, w) = (self.g.tok(q).payload(), self.g.ctx(q));
        let Some(w) = w else { return sym };
        let new = self.scope.len() as u32;
        let id = *self.hy.entry((sym, w)).or_insert(new);
        if id == new {
            self.scope.push(0);
        }
        id
    }
    /// The variable (+ 1) that the identifier `sym` at `q` stands for, or 0.
    #[inline(always)]
    pub(super) fn var_at(&self, q: u32, sym: u32) -> u32 {
        if q < crate::load::X0 {
            self.scope[sym as usize]
        } else {
            self.scope_x(q)
        }
    }
    /// The same if it is in an expansion. If its macro was defined in this fn, it sees
    /// the variables that were in scope there.
    #[inline(never)]
    fn scope_x(&self, q: u32) -> u32 {
        let g = self.g;
        let (sym, mut w) = (g.tok(q).payload(), g.ctx(q));
        let mut at = self.undo.len();
        loop {
            let id = match w {
                // One that only a format string names is new here, and there is no variable of that name.
                None => Some(sym).filter(|sym| (*sym as usize) < g.nsym.peek()),
                Some(w) => self.hy.get(&(sym, w)).copied(),
            };
            if let Some(id) = id {
                let v = match self.undo[at..].iter().find(|u| u.0 == id) {
                    Some(u) => u.1,
                    None => self.scope[id as usize],
                };
                if v != 0 {
                    return v;
                }
            }
            let Some(c) = w else { return 0 };
            let outer = g.ctx(c.0);
            if sym as usize >= g.nsym.peek() && outer.is_none() {
                return 0;
            }
            let Some(number) = self.x.local_of(c) else { return 0 };
            // A constant in what the macro made is compiled for itself: it sees no variables of the fn around it.
            if let Some(m) = self.x.locals.get(number as usize) {
                at = at.min(m.undo as usize);
            }
            w = outer;
        }
    }
    /// The loop that the label at `q` names.
    pub(super) fn label_at(&self, q: u32) -> Option<usize> {
        let g = self.g;
        let sym = g.tok(q).payload();
        if q < crate::load::X0 {
            return self.cx.iter().rposition(|c| c.label == sym);
        }
        let mut w = g.ctx(q);
        let mut n = self.cx.len();
        loop {
            let id = match w {
                None => Some(sym),
                Some(w) => self.hy.get(&(sym, w)).copied(),
            };
            if let Some(i) = id.and_then(|id| self.cx[..n].iter().rposition(|c| c.label == id)) {
                return Some(i);
            }
            let c = w?;
            let number = self.x.local_of(c)?;
            if let Some(m) = self.x.locals.get(number as usize) {
                n = n.min(m.loops as usize);
            }
            w = g.ctx(c.0);
        }
    }
    #[inline(never)]
    pub(super) fn reset_mac(&mut self) {
        self.x.reset();
        if self.hy.len() > 1 << 12 {
            self.hy.clear();
            self.room.scope.truncate(self.g.nsym.peek() + 1);
        }
    }

    // ------------------------------------------------------------ calls
    /// Expands the call at the cursor.
    pub(super) fn expand(&mut self) -> Expansion {
        if !self.early.is_empty() {
            if let Some(i) = self.early.iter().rposition(|x| x.0 == self.p) {
                return self.early.swap_remove(i).1;
            }
        }
        self.x.module = self.module;
        self.x.live = self.scope[self.g.nsym.peek()];
        self.x.call(self.p)
    }
    /// The expansion of the call at `q`. When the call is read it is not expanded again.
    #[cold]
    #[inline(never)]
    pub(super) fn mac_ahead(&mut self, q: u32) -> Expansion {
        let p = std::mem::replace(&mut self.p, q);
        let r = self.expand();
        self.p = p;
        self.early.push((q, r));
        r
    }
    /// The call at `q`, matched as an expression, is a pattern if it makes a literal.
    #[cold]
    pub(super) fn mac_literal(&mut self, q: u32) {
        let g = self.g;
        let mut made = self.mac_ahead(q);
        let first = loop {
            let first = g.within_fragments(made.tokens()).start;
            if g.tok(self.call_at(first)).kind() != k::MACID {
                break first;
            }
            made = self.mac_ahead(first);
        };
        if matches!(g.tok(first).kind(), k::IDENT | k::LP | k::LB | k::PATH) || g.tok(first) == kw(s::UNDERSCORE) {
            fail(q, "arbitrary expressions aren't allowed in patterns");
        }
    }
    /// A `..` in the invisible brackets at `q` must be what is read: a pattern, or with `set` an expression that
    /// something is assigned to.
    #[cold]
    pub(super) fn rest_kind(&self, q: u32, set: bool) {
        match self.g.fragment_at(q) {
            Fragment::Expr | Fragment::Expr2021 if !set => {
                fail(q + 1, "arbitrary expressions aren't allowed in patterns")
            }
            Fragment::Pat | Fragment::PatParam if set => fail(q + 1, "expected expression, found `pat` metavariable"),
            _ => {}
        }
    }
    /// The position after the call at `q` if that makes the `..` of a pattern.
    #[cold]
    #[inline(never)]
    pub(super) fn mac_rest(&mut self, q: u32, set: bool) -> Option<u32> {
        let g = self.g;
        let made = self.mac_ahead(q);
        let mut tokens = made.tokens();
        while g.is_fragment(&tokens) {
            let open = tokens.start;
            tokens = open + 1..tokens.end - 1;
            if g.tok(tokens.start) == k::DOT2 && tokens.len() == 1 {
                self.rest_kind(open, set);
            }
        }
        let first = tokens.start;
        let is_rest = g.tok(first) == k::DOT2 && tokens.len() == 1
            || g.tok(self.call_at(first)).kind() == k::MACID && self.mac_rest(first, set) == Some(tokens.end);
        is_rest.then_some(made.after)
    }
    /// Does the call of a macro at the cursor, whose name is at `q`, make a pattern that something is assigned to? Then
    /// where the `=` is.
    #[cold]
    #[inline(never)]
    fn mac_apart(&mut self, q: u32) -> Option<u32> {
        let eq = q + 3 + self.g.tok(q + 2).payload();
        // `*m!(..) = x` writes to where that points.
        if self.g.tok(eq) != k::EQ || self.g.tok(self.p - 1) == k::STAR {
            return None;
        }
        let mut made = self.mac_ahead(self.p);
        loop {
            let Expansion { first, end, .. } = made;
            if self.apart_in(first, end) || self.unit_at(first, end) {
                return Some(eq);
            }
            if self.g.tok(self.call_at(first)).kind() != k::MACID {
                return None;
            }
            made = self.mac_ahead(first);
            if made.after != end {
                return None;
            }
        }
    }
    /// Is only a `;` left up to `end` in what the call at `call` made, written in a macro of another crate, or where
    /// the lint for that is allowed?
    #[cold]
    fn far_semi(&self, call: u32, end: u32) -> bool {
        use crate::lint::l;
        let g = self.g;
        const LINT: &str = "semicolon_in_expressions_from_macros";
        if self.t() != k::SEMI || self.p + 1 != end {
            return false;
        }
        if g.own(g.written(self.p)) {
            return g.orders.lint_off(LINT) || g.syms.find(LINT).is_some_and(|n| g.allows(n));
        }
        if g.lint.wants(l::semicolon_in_expressions_from_non_local_macros) && g.mine(call) {
            g.lint.note(
                g,
                call,
                l::semicolon_in_expressions_from_non_local_macros,
                "trailing semicolon in macro used in expression position".into(),
            );
        }
        true
    }
    /// Is what stands from `q` to `after` one of a list: an argument, or in an array or a tuple?
    fn is_element(&self, q: u32, after: u32) -> bool {
        let last = |t: u32| matches!(t.kind(), k::RP | k::RB);
        let t = self.g.tok(after);
        if t != k::COMMA && !last(t) {
            return false;
        }
        match self.g.tok(q - 1).kind() {
            k::COMMA | k::LB => true,
            k::LP => {
                t == k::COMMA
                    || matches!(self.g.tok(q - 2).kind(), k::IDENT | k::GT | k::RP | k::RB)
                    || self.g.tok(q - 2) == kw(s::SELFTY)
            }
            _ => false,
        }
    }
    /// Reads the expansion of the call at the cursor with `f`.
    pub(super) fn within<R>(&mut self, what: &str, f: impl FnOnce(&mut Self) -> R) -> R {
        let q = self.p;
        let Expansion { first: s, end: e, after } = self.expand();
        if s == e {
            fail(q, format!("expected {what}, found the end of a macro expansion"));
        }
        if let Some(unfit) = self.x.unfit.filter(|unfit| unfit.first == s && what == "expression") {
            let error = if unfit.kind == Fragment::Stmt {
                "expected expression, found `stmt` metavariable"
            } else {
                "cannot use a `path` macro fragment here"
            };
            fail(unfit.variable, error);
        }
        self.x.depth += 1;
        let ns = std::mem::replace(&mut self.nostruct, false);
        self.p = s;
        // `&raw const m!(*p)`: what the macro makes is the operand.
        if self.rawp == q
            && !matches!(self.g.tok(after).kind(), k::DOT | k::LB | k::LP)
            && self.g.tok(after) != odd::QUEST
        {
            self.rawp = self.raw_from(s);
        }
        if self.gone == q {
            self.gone = s;
        }
        if self.elem1 == q {
            self.elem1 = s;
        }
        // An attribute may come of this, or of another call in it.
        if matches!(self.g.tok(s).kind(), k::NTO | k::MACID | k::HASH)
            || self.g.tok(s + 1) == k::PATH
            || self.listed != 0
        {
            let on = {
                self.p = q;
                self.listed == self.unwrapped() || self.is_element(q, after)
            };
            self.p = s;
            if on {
                self.listed = s;
            }
        }
        let r = f(self);
        // `;` behind an expression is an error only in this crate: `semicolon_in_expressions_from_macros`.
        if self.p != e && !(what == "expression" && self.far_semi(q, e)) {
            self.err(format!("the expansion of a macro has more than one {what}"));
        }
        self.nostruct = ns;
        self.x.depth -= 1;
        self.p = after;
        r
    }
    /// Reads what is in the invisible brackets at the cursor.
    pub(super) fn inside<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let e = self.p + self.t().payload();
        let ns = std::mem::replace(&mut self.nostruct, false);
        self.p += 1;
        let r = f(self);
        if self.p != e {
            self.err("unexpected token in a macro fragment");
        }
        self.nostruct = ns;
        self.p += 1;
        r
    }
    /// The path that is a fragment at `q`.
    #[cold]
    pub(super) fn path_in(&mut self, q: u32) -> P {
        self.p = q;
        if self.t().kind() != k::NTO || self.nt_kind() != Fragment::Path {
            self.no_expr();
        }
        let end = q + self.t().payload();
        self.p += 1;
        let r = self.path();
        if self.p != end {
            self.err("unexpected token in a macro fragment");
        }
        self.p += 1;
        r
    }
    pub(super) fn nt_kind(&self) -> Fragment {
        self.g.fragment_at(self.p)
    }
    /// An operand that starts with a token only macros have.
    #[inline(never)]
    pub(super) fn mac_expr(&mut self, want: Ty, dst: Dst) -> E {
        let t = self.t();
        if t.kind() == k::NTO {
            let end = self.p + t.payload();
            if self.g.tok(end + 1) == k::EQ && self.takes_apart(self.p) {
                return self.destructure(self.p, end + 1);
            }
            if self.nt_kind() == Fragment::Path && (self.nostruct || self.g.tok(end + 1).kind() != k::LC) {
                return self.path_expr(want, dst);
            }
            if matches!(self.nt_kind(), Fragment::Expr | Fragment::Expr2021 | Fragment::Literal | Fragment::Block) {
                return self.inside(|s| s.expr(want, dst));
            }
            self.err("expected expression, found a matched fragment");
        }
        if t == odd::TRAP {
            return self.trap();
        }
        if t.kind() != k::MACID && !(t == k::PATH && self.at_mac_path()) {
            self.no_expr();
        }
        self.mac_path(want, dst)
    }
    /// The same for a path to a macro at the cursor.
    #[inline]
    pub(super) fn mac_path(&mut self, want: Ty, dst: Dst) -> E {
        let q = self.mac_at();
        if let Some(eq) = self.mac_apart(q) {
            return self.destructure(self.p, eq);
        }
        if let Some(e) = self.borrowed(q + 2) {
            return e;
        }
        self.within("expression", |s| s.expr(want, dst))
    }
    #[inline(never)]
    pub(super) fn mac_ty(&mut self) -> Ty {
        let t = self.t();
        if t.kind() == k::NTO {
            if matches!(self.nt_kind(), Fragment::Ty | Fragment::Path) {
                return self.inside(|s| s.ty_unsized());
            }
            self.err("expected type, found a matched fragment");
        }
        if t == odd::TRAP && self.g.tok(self.p + 1).payload() == 8 {
            return self.pattern_type();
        }
        if t.kind() != k::MACID && !self.at_mac_path() {
            self.no_type();
        }
        self.no_include("type");
        self.within("type", |s| s.ty_unsized())
    }
    /// `~8 (type is pattern)`, see `mac::PRELUDE`: the type with the allowed values, as `Is<type, from, to>` of core.
    #[cold]
    fn pattern_type(&mut self) -> Ty {
        let g = self.g;
        let a = g.lang_adt(La::PATTERN);
        if a.row() == 0 {
            self.err("unsupported: pattern types");
        }
        self.p += 2;
        let (start, end) = (self.p, self.p + self.t().payload());
        self.p += 1;
        let ty = self.ty();
        // `is !null` looks like a macro.
        if !matches!(self.t().kind(), k::IDENT | k::MACID) || g.name(self.t().payload()) != "is" {
            self.err("expected `is`");
        }
        self.p += 1;
        if self.puts_off.constants() && self.t() != k::BANG {
            self.deferred = true;
            self.p = end + 1;
            return t::UNIT;
        }
        let mut l = vec![];
        self.ranges(ty, &mut l);
        if self.p != end {
            self.err("expected `)`");
        }
        self.p = end + 1;
        let m = if !ty.is_local() && mods(ty) == 0 && (is_int(ty) || ty == t::CHAR) {
            u128::MAX >> (128 - 8 * g.layout(ty).size)
        } else {
            u128::MAX
        };
        // As on a circle: what goes on where another one ends is one with it.
        while l.len() > 1 {
            let Some((i, j)) = (0..l.len())
                .flat_map(|i| (0..l.len()).map(move |j| (i, j)))
                .find(|&(i, j)| i != j && l[i].1.wrapping_add(1) & m == l[j].0)
            else {
                fail(start, "unsupported: a pattern type with several gaps")
            };
            l[i].1 = l[j].1;
            l.remove(j);
        }
        let l = [ty, g.val128(t::U128, l[0].0), g.val128(t::U128, l[0].1)];
        self.apply(start, g.adts[a].ty, &l)
    }
    /// The parts of the pattern of a pattern type, both ends inclusive.
    fn ranges(&mut self, ty: Ty, l: &mut Vec<(u128, u128)>) {
        if self.t().kind() == k::NTO {
            return self.inside(|s| s.ranges(ty, l));
        }
        loop {
            if self.eat(k::BANG) {
                if self.t().kind() != k::IDENT && self.t().kind() != k::KW || self.g.name(self.t().payload()) != "null"
                {
                    self.err("expected `null`");
                }
                self.p += 1;
                l.push((1, u128::MAX));
            } else {
                if ty.is_local() || !(is_int(ty) || ty == t::CHAR) {
                    self.err("the type of a pattern type must be an integer or `char`");
                }
                let bits = 8 * self.g.layout(ty).size;
                let m = u128::MAX >> (128 - bits);
                let min = if self.g.layout(ty).kind & 4 != 0 || ty == t::I128 {
                    1u128 << (bits - 1)
                } else {
                    0
                };
                let max = if ty == t::CHAR {
                    0x10ffff
                } else {
                    min.wrapping_sub(1) & m
                };
                let open = |s: &Self| matches!(s.t(), k::DOT2 | k::DOT2EQ);
                let lo = if open(self) {
                    min
                } else {
                    self.const_num(ty, true).1 as u128 & m
                };
                let t = self.t();
                if !open(self) {
                    l.push((lo, lo));
                } else {
                    self.p += 1;
                    let last = matches!(self.t().kind(), k::RP | k::OR | k::NTC);
                    if last && t == k::DOT2EQ {
                        self.err("inclusive range with no end");
                    }
                    let hi = if last {
                        max
                    } else {
                        self.const_num(ty, true).1 as u128 & m
                    };
                    l.push((
                        lo,
                        if !last && t == k::DOT2 {
                            hi.wrapping_sub(1) & m
                        } else {
                            hi
                        },
                    ));
                }
            }
            if !self.eat(k::OR) {
                return;
            }
        }
    }
    /// `include!` only makes items and expressions.
    fn no_include(&self, what: &str) {
        if self.t() == tok(k::MACID, s::INCLUDE)
            && self
                .x
                .find(self.p)
                .found
                .is_some_and(|m| m.native == crate::mac::Native::Include)
        {
            self.err(&format!("non-{what} macro in {what} position: include"));
        }
    }
    /// Is the call at the cursor the start of a range? That can only be if it was matched as an expression, whose
    /// brackets are gone.
    fn bounds(&self) -> bool {
        let q = self.mac_at() + 2;
        matches!(self.g.tok(q + self.g.tok(q).payload() + 1), k::DOT2 | k::DOT2EQ)
    }
    #[inline(never)]
    pub(super) fn mac_pat(&mut self, e: E, mode: u32, fl: u32) {
        if self.t().kind() == k::NTO {
            if matches!(self.nt_kind(), Fragment::Pat | Fragment::PatParam) {
                return self.inside(|s| s.pattern(e, mode, fl));
            }
            return self.inside(|s| s.pat1(e, mode, fl));
        }
        if self.p >= crate::X0 && self.bounds() {
            let (e, _) = self.strip(e, mode);
            return self.range_or_lit(e, fl);
        }
        self.no_include("pattern");
        self.within("pattern", |s| s.pattern(e, mode, fl))
    }
    /// Defines the `macro_rules!` at the cursor. It goes out of scope with the variables: `scope` of `G::nsym` is the
    /// last macro.
    #[inline(never)]
    pub(super) fn local_mac(&mut self) {
        let slot = self.g.nsym.peek();
        self.x.live = self.scope[slot];
        let (l, after) = self.x.local(self.p, self.undo.len() as u32 + 1, self.cx.len() as u32);
        self.room.undo.push((slot as u32, self.room.scope[slot]));
        self.scope[slot] = l;
        self.p = after;
    }
    /// The same for those that foreign derives or attributes have made of the item at `start`, whose attributes begin
    /// at `first`: `proc-macro-hack` calls one behind it.
    #[cold]
    #[inline(never)]
    pub(super) fn derived_macs(&mut self, first: u32, start: u32) {
        let g = self.g;
        let (before, after) = (g.scope_at(first - 1), g.scope_at(start));
        let new = after.entries(g).take_while(|(scope, _)| *scope != before);
        let made = new.filter_map(|(_, entry)| {
            let m = g.mac_of(entry.defines()?.1);
            // `macro_rules! name {`
            (!m.native.foreign() && m.open >= crate::X0).then_some(m.open - 3)
        });
        let l: Vec<u32> = made.collect();
        for p in l.into_iter().rev() {
            self.p = p;
            self.local_mac();
        }
    }
    /// Is the path at the cursor one to a macro?
    pub(super) fn at_mac_path(&self) -> bool {
        self.g.tok(self.mac_at()).kind() == k::MACID
    }
    /// Where the last name of a path of names at the cursor is.
    pub(super) fn mac_at(&self) -> u32 {
        self.call_at(self.p)
    }
    /// The same for `p`.
    pub(super) fn call_at(&self, p: u32) -> u32 {
        let mut q = p + (self.g.tok(p) == k::PATH) as u32;
        while matches!(self.g.tok(q).kind(), k::IDENT | k::KW) && self.g.tok(q + 1) == k::PATH {
            q += 2;
        }
        q
    }
    /// Does what there is to do about macros at a statement. `end`, `up`, `want`, `dst`: as in `block1`.
    #[inline(never)]
    pub(super) fn mac_stmt(&mut self, end: u32, up: u32, want: Ty, dst: Dst) -> MacroStatement {
        let t = self.t();
        if t.kind() != k::MACID
            && !((t == k::PATH || matches!(t.kind(), k::IDENT | k::KW) && self.peek(1) == k::PATH)
                && self.at_mac_path())
        {
            return MacroStatement::None;
        }
        if t == tok(k::MACID, s::MACRO_RULES) {
            self.local_mac();
            return MacroStatement::Definition;
        }
        let outer = if up == 0 { None } else { self.up.last().copied() };
        let Some((after, semi)) = self.stmt_call(end, outer) else {
            self.gone = self.p;
            return MacroStatement::None;
        };
        let made = self.expand();
        // What follows may be macros that this call defines: they are not known before it is read.
        let last = !semi
            && outer.is_none_or(|f| f.last)
            && (after == end
                || matches!(self.g.tok(after).kind(), k::MACID | k::HASH)
                    && !self.defines(made.first, made.end)
                    && self.vanishes(after, end, 0));
        self.x.depth += 1;
        self.up.push(Frame { after, end, want, dst, last, semi });
        self.p = made.first;
        MacroStatement::Call { end: made.end }
    }
    /// May `a..b` define a macro: by itself, or by a call outside brackets?
    #[cold]
    fn defines(&self, mut a: u32, b: u32) -> bool {
        while a < b {
            let t = self.g.tok(a);
            if t.kind() == k::MACID {
                return true;
            }
            a = self.g.behind_tree(a);
        }
        false
    }
    /// Are there only macro calls from `q` to `end` that make nothing? The statement before them is the last one then.
    #[cold]
    fn vanishes(&mut self, mut q: u32, end: u32, depth: u32) -> bool {
        let g = self.g;
        while q < end {
            if g.tok(q) == k::HASH {
                let (r, f) = crate::collect::stmt_attrs(g, q);
                if f.cut_out() {
                    q = g.skip_stmt(r, end);
                    continue;
                }
                q = r;
            }
            if g.tok(q).kind() != k::MACID
                || g.tok(q) == tok(k::MACID, s::MACRO_RULES)
                || g.tok(q + 2).kind() != k::LC
                || depth > 100
            {
                return false;
            }
            let after = q + g.tok(q + 2).payload() + 3;
            let p = std::mem::replace(&mut self.p, q);
            self.x.depth += 1;
            let made = self.expand();
            self.p = p;
            let r = self.vanishes(made.first, made.end, depth + 1);
            self.x.depth -= 1;
            if !r {
                return false;
            }
            q = after;
        }
        true
    }
    /// Leaves `n` expansions; the outermost of them is returned.
    #[inline(never)]
    pub(super) fn leave_mac(&mut self, n: u32) -> Frame {
        self.x.depth -= n;
        let i = self.up.len() - n as usize;
        let f = self.up[i];
        self.up.truncate(i);
        f
    }
    /// Is the macro call at the cursor a statement of its own? If so: the position after it and the `;`, and whether
    /// there is a `;`.
    fn stmt_call(&self, end: u32, outer: Option<Frame>) -> Option<(u32, bool)> {
        let g = self.g;
        let mut q = self.p;
        while g.tok(q).kind() != k::MACID {
            q += 1;
        }
        q += 2;
        let brace = g.tok(q).kind() == k::LC;
        if !matches!(g.tok(q).kind(), k::LP | k::LB | k::LC) {
            return None;
        }
        q += g.tok(q).payload() + 1;
        if q < end && g.tok(q) == k::SEMI {
            return Some((q + 1, true));
        }
        if let (true, Some(f)) = (q == end, outer) {
            return Some((q, f.semi));
        }
        if brace && g.tok(q) != k::DOT && g.tok(q) != odd::QUEST {
            return Some((q, false));
        }
        None
    }

    /// An expression ended an expansion within a block. True if it was a statement: its value is dropped.
    #[inline(never)]
    pub(super) fn stmt_value<const DR: bool>(&mut self, e: E, up: u32) -> bool {
        let f = *self.up.last().unwrap();
        if f.last {
            return false;
        }
        if !f.semi {
            let ty = self.sh(e.ty());
            if ty != t::UNIT && ty != t::NEVER {
                if self.is_end(up) {
                    return false;
                }
                let m = format!("expected `()`, found `{}`", self.tn(ty));
                self.mismatched(m);
            }
        }
        self.discard::<DR>(e);
        true
    }

    /// Is there nothing behind the innermost expansion up to the end of the block, `up` expansions out, but macros that
    /// make nothing? Then its value is that of the block.
    #[cold]
    fn is_end(&mut self, up: u32) -> bool {
        let p = self.p;
        let r = (self.up.len() - up as usize..self.up.len()).rev().all(|i| {
            let f = self.up[i];
            f.last || !f.semi && self.empty(f.after, f.end)
        });
        self.p = p;
        r
    }
    /// Do the statements from `p` to `end` make nothing?
    fn empty(&mut self, mut p: u32, end: u32) -> bool {
        while p < end {
            if self.g.tok(p) == k::HASH {
                let (q, r) = crate::collect::stmt_attrs(self.g, p);
                p = if r.cut_out() { self.g.skip_stmt(q, end) } else { q };
                continue;
            }
            self.p = p;
            if self.t().kind() != k::MACID && !self.at_mac_path() || self.t() == tok(k::MACID, s::MACRO_RULES) {
                return false;
            }
            let Some((after, false)) = self.stmt_call(end, None) else {
                return false;
            };
            let made = self.expand();
            self.x.depth += 1;
            let r = self.empty(made.first, made.end);
            self.x.depth -= 1;
            if !r {
                return false;
            }
            p = after;
        }
        true
    }

    /// A range is no value here but part of a `for` or an index. If a macro or a fragment at the cursor stands for one,
    /// goes to where it is written; returns the way back for `range_out`.
    #[inline(never)]
    pub(super) fn range_in(&mut self) -> Vec<WayBack> {
        let g = self.g;
        let p = self.p;
        let (mut way, mut seen) = (Vec::<WayBack>::new(), vec![]);
        loop {
            let t = self.t();
            let end = way.last().map(|last| last.end);
            // Is what ends before `q` all that there is?
            let is_whole = |q: u32| match end {
                Some(end) => q == end,
                None => matches!(g.tok(q).kind(), k::LC | k::RP | k::RB),
            };
            if t.kind() == k::NTO || t.kind() == k::LP && end.is_some() {
                let after = g.behind_tree(self.p);
                if is_whole(after) {
                    way.push(WayBack { after, end: after - 1, is_expansion: false });
                    self.p += 1;
                    continue;
                }
            }
            let mut name = self.p;
            while matches!(g.tok(name).kind(), k::IDENT | k::KW) && g.tok(name + 1) == k::PATH {
                name += 2;
            }
            let is_call = g.tok(name).kind() == k::MACID && is_bracket(g.tok(name + 2));
            if is_call && is_whole(g.behind_tree(name + 2)) {
                let made = self.expand();
                seen.push((self.p, made));
                self.x.depth += 1;
                self.p = made.first;
                way.push(WayBack { after: made.after, end: made.end, is_expansion: true });
                continue;
            }
            let mut q = self.p;
            while end.is_some_and(|end| q < end) {
                if matches!(g.tok(q).kind(), k::DOT2 | k::DOT2EQ) {
                    return way;
                }
                q = g.behind_tree(q);
            }
            break;
        }
        // It is read from the start again: with the same expansions.
        self.early.extend(seen);
        self.x.depth -= way.iter().filter(|back| back.is_expansion).count() as u32;
        self.p = p;
        vec![]
    }
    #[inline]
    pub(super) fn range_out(&mut self, way: Vec<WayBack>) {
        for WayBack { after, end, is_expansion } in way.into_iter().rev() {
            if self.p != end && !self.far_semi(after - 1, end) {
                self.err("the expansion of a macro has more than one expression");
            }
            self.p = after;
            if is_expansion {
                self.x.depth -= 1;
            }
        }
    }
}
