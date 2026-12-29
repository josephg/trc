//! Macros in bodies and types: the cursor goes to the expansion and back. What `block1` does about statements is there.
use super::*;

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
    pub(super) fn nt_kind(&self) -> Fragment {
        self.g.fragment_at(self.p)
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

}
