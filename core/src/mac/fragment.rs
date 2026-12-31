//! Writes the fragments that variables stand for. A fragment that goes to another macro has invisible brackets around
//! it, as it is still one there. In code it has them only where it would fall apart without: `Place` says what is known
//! of the tokens around, and the rest is decided here, from what the fragment is.
use super::*;

/// A fragment as it lies in the arguments: from its first token to the one behind it.
type Tokens = Range<u32>;

impl X<'_> {
    /// Writes what a variable of this kind stands for.
    pub(super) fn fragment(&mut self, Captured { start, end }: Captured, kind: Fragment, placing: Placing) {
        let tokens = start.at()..end.at();
        if start.used() != Used::Nothing {
            return self.rest_of_token(start);
        }
        match placing {
            Placing::InCall if end.used() != Used::Nothing => self.in_brackets(kind, |x| {
                x.copy(tokens);
                x.first_of_token(end);
            }),
            Placing::Code(_) if end.used() != Used::Nothing => {
                self.unwrapped(tokens);
                self.first_of_token(end);
            }
            Placing::InCall if kind.is_plain() || self.g.is_fragment(&tokens) => self.copy(tokens),
            Placing::InCall => {
                // What it was matched as makes no difference any more.
                let kind = match kind {
                    Fragment::Expr2021 => Fragment::Expr,
                    Fragment::PatParam => Fragment::Pat,
                    _ => kind,
                };
                self.in_brackets(kind, |x| x.copy(tokens));
            }
            Placing::Code(place) => self.in_code(tokens, kind, place),
        }
    }
    /// What is left of a `>>`, `>=` or `>>=` from here on.
    fn rest_of_token(&mut self, from: Edge) {
        let rest = match (self.g.tok(from.at()), from.used()) {
            (k::GE, _) => k::EQ,
            (k::SHREQ, Used::Two) => k::EQ,
            (k::SHREQ, _) => k::GE,
            _ => k::GT,
        };
        self.push(rest, self.from(from.at()));
    }
    /// What is before this place of the token that a fragment ends in.
    fn first_of_token(&mut self, to: Edge) {
        let side = self.from(to.at());
        self.push(k::GT, side);
        if to.used() == Used::Two {
            self.push(k::GT, side);
        }
    }
    /// Writes invisible brackets, and with `inside` what is in them.
    fn in_brackets(&mut self, kind: Fragment, inside: impl FnOnce(&mut Self)) {
        let at = self.space.pos - self.space.start;
        self.own1(k::NTO);
        inside(self);
        self.close(at, kind.close());
    }
    /// Writes a fragment that is no argument of a macro any more.
    fn in_code(&mut self, tokens: Tokens, kind: Fragment, place: Place) {
        let g = self.g;
        if !kind.is_plain() && self.space.pos > self.space.start && g.tok(self.space.pos - 1) == k::DOT {
            crate::fail::syntax(tokens.start, format!("unexpected token: `{}` metavariable", g.frag_name(kind)));
        }
        // `$a;` with a macro call in it is one as a statement, which may make several.
        if place.may_begin && place.may_end && kind.is_expr() {
            let inside = g.within_fragments(tokens.clone());
            if g.is_macro_call(inside.clone()) {
                return self.unwrapped(inside);
            }
        }
        let has_fragments = tokens.start >= X0 && tokens.clone().any(|q| g.tok(q).kind() == k::NTO);
        if place.is_pattern {
            let inside = g.within_fragments(tokens.clone());
            if inside.len() == 1 && g.tok(inside.start).kind() == k::IDENT {
                return self.in_brackets(kind, |x| x.copy(inside));
            }
        }
        if has_fragments {
            let is_whole = g.is_fragment(&tokens);
            if is_whole && (place.needs_brackets || self.is_open_ended(tokens.end, kind)) {
                self.copy(tokens);
            } else if kind.is_plain() || is_whole || !self.needs_brackets(tokens.clone(), kind, place) {
                self.flat(tokens.start, tokens.end, None);
            } else {
                self.in_brackets(kind, |x| x.flat(tokens.start, tokens.end, None));
            }
            return;
        }
        let begins_arguments = |q: u32| g.tok(q).kind() == k::IDENT && matches!(g.tok(q + 1), k::LT | k::SHL);
        if kind == Fragment::Path && (tokens.start + 1..tokens.end).any(|q| begins_arguments(q - 1)) {
            self.turbo(tokens);
        } else if kind.is_plain() || !self.needs_brackets(tokens.clone(), kind, place) {
            self.copy(tokens);
        } else {
            self.in_brackets(kind, |x| x.copy(tokens));
        }
    }
    /// A `path` where it is used: `P<u8>::new` may be a value, so it is written as `P::<u8>::new`, which is the same
    /// everywhere.
    #[cold]
    fn turbo(&mut self, tokens: Tokens) {
        let g = self.g;
        let Range { start: mut from, end } = tokens;
        while from < end {
            let next = (from..end)
                .find(|q| g.tok(*q).kind() == k::IDENT && *q + 1 < end && matches!(g.tok(*q + 1), k::LT | k::SHL));
            let Some(name) = next else { return self.copy(from..end) };
            let behind = g.skip_angles(name + 1).min(end);
            self.copy(from..name + 1);
            self.own1(k::PATH);
            self.copy(name + 1..behind);
            from = behind;
        }
    }
    /// Would the fragment that ends at `end` take in what is behind it: `0..`, `return`, `break 'a`, for instance the
    /// block in `for i in $e {}`? Then it stays in invisible brackets. A lone `..` also says by its brackets whether it
    /// is a pattern.
    #[inline]
    fn is_open_ended(&self, mut end: u32, kind: Fragment) -> bool {
        if !kind.is_expr() && !kind.is_pat() {
            return false;
        }
        while self.g.tok(end - 1).kind() == k::NTC {
            end -= 1;
        }
        // `x @ $p` can only be a pattern.
        if self.space.pos > self.space.start && self.g.tok(self.space.pos - 1) == k::AT {
            return false;
        }
        let last = self.g.tok(end - 1);
        last == k::DOT2 || last == kw(s::RETURN) || last == kw(s::BREAK) || last.kind() == k::LIFE
    }
    /// Must a fragment that is no argument of a macro any more have brackets to stay in one piece?
    fn needs_brackets(&self, tokens: Tokens, kind: Fragment, place: Place) -> bool {
        let g = self.g;
        if self.is_open_ended(tokens.end, kind) {
            return true;
        }
        match kind {
            Fragment::Expr | Fragment::Expr2021 | Fragment::Literal => g.is_loose(tokens, place),
            // Behind `&` and `*`, `dyn A + B` is no type by itself.
            Fragment::Ty if g.tok(tokens.start) == kw(s::DYN) => {
                place.needs_brackets || tokens.clone().any(|q| g.tok(q) == k::PLUS)
            }
            Fragment::Ty | Fragment::Path => place.needs_brackets,
            Fragment::Block => place.needs_brackets && place.may_begin,
            Fragment::Pat | Fragment::PatParam => place.needs_brackets && g.has_alternatives(tokens),
            _ => false,
        }
    }
    /// Copies tokens that are no longer arguments of a macro.
    pub(super) fn unwrapped(&mut self, tokens: Tokens) {
        if tokens.start >= X0 {
            self.flat(tokens.start, tokens.end, None);
        } else {
            self.copy(tokens);
        }
    }
    /// Copies tokens that are no longer arguments of a macro and have invisible brackets among them: of those, only the
    /// ones that are needed stay. `m`: the tokens are from the body of this macro.
    pub(super) fn flat(&mut self, s: u32, e: u32, m: Option<&Macro>) {
        let g = self.g;
        let mut q = s;
        while q < e {
            let t = g.tok(q);
            self.need(1);
            let side = match m {
                Some(m) => self.own(m, q),
                None => self.from(q),
            };
            if !opens(t) {
                self.meet(t);
                let is_called = t.kind() == k::MACID && g.tok(q + 1) == k::BANG && q + 1 < e;
                self.push(if is_called { t } else { norm(t) }, side);
                self.came_from(q);
                q += 1;
                continue;
            }
            let close = q + t.payload();
            let is_call =
                t.kind() != k::NTO && q >= s + 2 && g.tok(q - 1) == k::BANG && g.tok(q - 2).kind() == k::MACID;
            if t.kind() == k::NTO && !self.stays_wrapped(s, q) {
                self.flat(q + 1, close, m);
                q = close + 1;
                continue;
            }
            // What is given to a macro stays as it is.
            if is_call && m.is_none() {
                self.copy(q..close + 1);
                q = close + 1;
                continue;
            }
            let at = self.space.pos - self.space.start;
            self.push(t.kind(), side);
            self.came_from(q);
            match m.filter(|_| is_call) {
                Some(m) => {
                    for j in q + 1..close {
                        self.need(1);
                        let side = self.own(m, j);
                        self.push(g.tok(j), side);
                        self.came_from(j);
                    }
                }
                None => self.flat(q + 1, close, m),
            }
            self.close(at, g.tok(close));
            // It is from there too: `stringify!` asks for the space behind it.
            if m.is_none() {
                self.set(self.space.pos - 1, g.tok(close), self.from(close));
            }
            self.came_from(close);
            q = close + 1;
        }
    }
    /// The last token is the one at `q`.
    #[inline]
    fn came_from(&self, q: u32) {
        if self.lines {
            self.came(self.space.pos - 1, q, 1);
        }
    }
    /// Does the fragment whose `NTO` is at `q`, among tokens that begin at `start`, keep its brackets in code?
    fn stays_wrapped(&self, start: u32, q: u32) -> bool {
        let g = self.g;
        let kind = g.fragment_at(q);
        let close = q + g.tok(q).payload();
        let behind = g.tok(close + 1);
        let before = (q > start).then(|| g.tok(q - 1));
        let needs_brackets = match kind {
            Fragment::Ty | Fragment::Path => {
                let begins = before.is_some_and(|t| matches!(t.kind(), k::SEMI | k::LC | k::RC));
                matches!(behind, k::LT | k::SHL | k::PATH) || behind.kind() == k::LC && !begins
            }
            Fragment::Pat => matches!(before, Some(k::AND | k::ANDAND | k::AT)),
            _ => matches!(behind.kind(), k::DOT | k::LP | k::LB),
        };
        self.needs_brackets(q + 1..close, kind, Place { needs_brackets, ..Place::default() })
    }
}

impl G {
    /// Are `tokens` one fragment in its invisible brackets?
    pub fn is_fragment(&self, tokens: &Range<u32>) -> bool {
        !tokens.is_empty() && self.tok(tokens.start).kind() == k::NTO && self.behind_tree(tokens.start) == tokens.end
    }
    /// `tokens` without the invisible brackets around all of them.
    pub fn within_fragments(&self, mut tokens: Range<u32>) -> Range<u32> {
        while self.is_fragment(&tokens) {
            tokens = tokens.start + 1..tokens.end - 1;
        }
        tokens
    }
    /// Are `tokens` a macro call and nothing else?
    fn is_macro_call(&self, tokens: Tokens) -> bool {
        let q = self.behind_names(&tokens);
        q + 2 < tokens.end
            && self.tok(q).kind() == k::MACID
            && self.tok(q + 1) == k::BANG
            && is_bracket(self.tok(q + 2))
            && self.behind_tree(q + 2) == tokens.end
    }
    /// The first of `tokens` that is no part of a path of names, or the end. The name of a macro is none here.
    fn behind_names(&self, tokens: &Tokens) -> u32 {
        tokens
            .clone()
            .find(|q| !matches!(self.tok(*q).kind(), k::IDENT | k::KW | k::PATH))
            .unwrap_or(tokens.end)
    }
    /// Must an expression have brackets?
    fn is_loose(&self, tokens: Tokens, place: Place) -> bool {
        let Range { start, end } = tokens;
        let t = self.tok(start);
        if t.kind() == k::LC && place.needs_brackets && place.may_begin {
            return true;
        }
        let is_tree = matches!(t.kind(), k::LP | k::LB | k::NTO) && self.behind_tree(start) == end;
        if end == start + 1 || is_tree {
            return false;
        }
        if end == start + 2 && t.kind() == k::MINUS {
            return place.needs_brackets;
        }
        // A call of a macro may stand where a pattern is read, and what was matched as an expression is only one if it
        // makes a literal.
        if place.is_safe && !place.may_begin {
            return matches!(t.kind(), k::MACID | k::IDENT | k::KW | k::PATH) && self.is_macro_call(tokens);
        }
        if t.kind() == k::NTO {
            let first = (start..).find(|q| self.tok(*q).kind() != k::NTO);
            if first.is_some_and(|q| blocklike(self.tok(q))) {
                return true;
            }
        }
        if place.may_begin {
            // `m! {..}` would be a statement by itself, and what it makes statements.
            let q = self.behind_names(&tokens);
            if q + 2 < end && self.tok(q).kind() == k::MACID && self.tok(q + 2).kind() == k::LC {
                return true;
            }
            if blocklike(t) {
                return skim(self).block_like(start) != end;
            }
        }
        !place.is_safe
    }
    /// Has a pattern a `|` outside of brackets?
    fn has_alternatives(&self, tokens: Tokens) -> bool {
        let mut q = tokens.start;
        while q < tokens.end {
            if self.tok(q) == k::OR {
                return true;
            }
            q = self.behind_tree(q);
        }
        false
    }
    /// Is the statement at `q` a `let`?
    pub(super) fn is_let(&self, mut q: u32) -> bool {
        while self.tok(q).kind() == k::NTO {
            q += 1;
        }
        if self.tok(q) == k::HASH {
            q = crate::collect::attrs(self, q).0;
        }
        self.tok(q) == kw(s::LET)
    }
}
