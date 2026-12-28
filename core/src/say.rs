//! What is wrong where no expression, type, pattern or item begins: programs that are not Rust, or not stable Rust, get
//! here by a few known ways.
use super::*;

/// Is it no part of a path without arguments?
pub(super) fn not_path(t: u32) -> bool {
    t != k::PATH && !matches!(t.kind(), k::IDENT | k::KW)
}
impl Fx<'_> {
    /// `yes` if the program may use the feature, which we do not have, else that it is experimental.
    pub(super) fn gate(&self, feature: &str, what: &str) -> ! {
        if self.g.feature(feature) {
            self.err(format!("unsupported: the feature `{feature}`"))
        }
        self.err(what)
    }
    /// The path `a..b` as rustc says it, with the arguments that are written there.
    pub(super) fn path_text(&self, a: u32, b: u32) -> String {
        if (a..b).any(|q| not_path(self.g.tok(q))) {
            return crate::requires::as_written(self.g, a, b)
                .replace(" ::", "::")
                .replace("::<", "<");
        }
        (a..b)
            .map(|q| {
                if self.g.tok(q) == k::PATH {
                    "::"
                } else {
                    self.g.name(self.g.tok(q).payload())
                }
            })
            .collect()
    }
    /// No expression begins at the cursor.
    #[cold]
    pub(super) fn no_expr(&self) -> ! {
        let next = self.peek(1);
        let bar = |t: u32| t == k::OR || t == k::OROR;
        match self.t() {
            t if t == kw(s::UNDERSCORE) => {
                self.err("in expressions, `_` can only be used on the left-hand side of an assignment")
            }
            t if [s::SUPER, s::CRATE, s::SELFTY].iter().any(|x| t == kw(*x)) => self.err(format!(
                "cannot find a value, unit struct or constant `{}` in this scope",
                self.g.name(t.payload())
            )),
            t if t == kw(s::BECOME) => self.gate("explicit_tail_calls", "`become` expression is experimental"),
            t if t == kw(s::DO) && next.kind() == k::IDENT && self.g.name(next.payload()) == "yeet" => {
                self.gate("yeet_expr", "`do yeet` expression is experimental")
            }
            t if t == kw(s::USE) && (bar(next) || next == kw(s::MOVE)) => {
                self.gate("ergonomic_clones", "ergonomic clones are experimental")
            }
            t if t == kw(s::STATIC) && (bar(next) || next == kw(s::MOVE)) => self.err("closures cannot be static"),
            _ => self.err("expected expression"),
        }
    }
    /// The pattern at `start` of what has `n` fields from `fields` on does not name all, `named` tells which, and the
    /// cursor is at its end.
    #[cold]
    pub(super) fn unnamed_fields(&self, start: u32, fields: FieldId, n: u32, named: &dyn Fn(u32) -> bool) -> ! {
        let g = self.g;
        if self.g.tok(self.p).kind() != k::RC {
            self.miscounted_pattern(fields, n, self.p);
        }
        let hidden = (0..n)
            .filter(|i| !named(*i))
            .all(|i| !self.sees_at(g.real(g.fields[fields.nth(i)].vis & !LEAK), start));
        fail(
            start,
            if hidden {
                "pattern requires `..` due to inaccessible fields".to_string()
            } else {
                let missing = self.names_of(fields, n, named);
                let plural = if missing.len() == 1 { "" } else { "s" };
                format!("pattern does not mention field{plural} {}", missing.join(", "))
            },
        )
    }
    /// Nothing around the `break` or `continue` that `word` is can be left with it.
    #[cold]
    pub(super) fn outside_loop(&self, word: u32) -> String {
        if self.incl {
            return format!("`{}` inside of a closure", self.g.name(word.payload()));
        }
        if word == kw(s::BREAK) {
            "`break` outside of a loop or labeled block".into()
        } else {
            "`continue` outside of a loop".into()
        }
    }
    /// The pattern that ends at the cursor has a variable that is not in all of its alternatives.
    #[cold]
    pub(super) fn not_in_all(&self) -> ! {
        match crate::mistakes::unbound(self.g, self.p) {
            Some((text, at)) => fail(at, text),
            None => self.err("a variable is not bound in all patterns"),
        }
    }
    /// No type begins at the cursor.
    #[cold]
    pub(super) fn no_type(&self) -> ! {
        let t = self.t().kind();
        if self.p > 0
            && self.g.tok(self.p - 1) == k::EQ
            && matches!(t, k::INT | k::INTBIG | k::CHAR | k::BYTE | k::STR | k::MINUS | k::LC)
        {
            fail(self.p.saturating_sub(2), "associated const equality is incomplete");
        }
        if t == k::HASH {
            self.gate("where_clause_attrs", "attributes in `where` clause are unstable");
        }
        if self.t() == k::DOT2 && self.peek(1) == half::DOT {
            self.err("C-variadic type `...` may not be nested inside another type");
        }
        self.err("expected type")
    }
    /// What the path from `q` to the cursor names is no value of a pattern.
    #[cold]
    pub(super) fn unknown_pat(&mut self, q: u32) -> ! {
        self.not_found(
            q,
            match self.t().kind() {
                k::LP => "tuple struct or tuple variant",
                k::LC => "struct, variant or union type",
                _ => "unit struct, unit variant or constant",
            },
        )
    }
    /// The struct or variant whose fields begin at `fields` has none with the name at the cursor.
    #[cold]
    pub(super) fn no_such_field(&self, fields: FieldId, n: u32) -> ! {
        let g = self.g;
        let t = self.t();
        let q =
            self.p + [s::REF, s::MUT].iter().filter(|_| t.kind() == k::KW).count() as u32 * (t.kind() == k::KW) as u32;
        let q = (self.p..=q).find(|q| g.tok(*q).kind() != k::KW).unwrap_or(self.p);
        if g.tok(q).kind() == k::NTO {
            fail(q, "expected identifier, found metavariable");
        }
        let name = g.tok_text(g.tok(q));
        let inside = |from: FieldId, n: u32| from.run(n.max(1)).any(|i| i == fields);
        let owner = g
            .all(&g.variants)
            .map(|i| &g.variants[i])
            .find(|v| inside(v.fields, v.nfields) && v.nfields != 0)
            .map(|v| format!("variant `{}::{}`", g.name(g.adts[v.adt].name), g.name(v.name)))
            .or_else(|| {
                let adt = g
                    .all(&g.adts)
                    .map(|i| &g.adts[i])
                    .find(|a| inside(a.fields, a.nfields) && a.nfields != 0 && !a.is_enum())?;
                Some(format!("{} `{}`", crate::wording::adt_kind(adt), g.name(adt.name)))
            });
        // One without any field.
        let open = crate::around::opener(g, q);
        let is_named = n == 0 && open > 2 && g.tok(open - 1).kind() == k::IDENT;
        let owner = if is_named {
            let name = g.tok_text(g.tok(open - 1));
            if g.tok(open - 2) == k::PATH && g.tok_text(g.tok(open - 3)).starts_with(char::is_uppercase) {
                format!("variant `{}::{name}`", g.tok_text(g.tok(open - 3)))
            } else {
                format!("struct `{name}`")
            }
        } else {
            owner.unwrap_or("struct".into())
        };
        let shown = owner.split('`').nth(1).unwrap_or("").to_string();
        let msg = format!("{owner} does not have a field named `{name}`");
        let error = CompileError::new(q, msg).with_code(26);
        self.with_only_field(&shown, q, (fields, n), error).raise()
    }
    /// The path from `q` to the cursor names something else than a pattern needs.
    #[cold]
    pub(super) fn not_pat(&mut self, q: u32) -> ! {
        let end = self.p;
        if self.t().kind() == k::LP && (q..end).all(|q| !not_path(self.g.tok(q))) {
            if q + 1 == end && self.g.tok(q) == kw(s::SELFTY) && self.self_ty != Ty::NONE {
                self.no_constructor_of_self(q);
            }
            // `S(x)` for a struct with braces.
            let known = self.path_as_type(q, end);
            if known.is_some() {
                let name = self.g.name(self.g.tok(end - 1).payload());
                let msg = format!("cannot find tuple struct or tuple variant `{name}` in this scope");
                let e = CompileError::new(q, msg).with_code(532);
                self.among_types(e, known, q, end).raise();
            }
        }
        fail(
            q,
            format!(
                "`{}` is not a struct, a variant or a constant, which a pattern needs here",
                self.path_text(q, self.p)
            ),
        )
    }
    /// The token at the cursor names no field of `ty` in `S { name: .. }`.
    #[cold]
    pub(super) fn no_field(&self, ty: Ty, fields: FieldId, n: u32) -> ! {
        let t = self.t();
        let name = match t.kind() {
            k::IDENT => self.g.name(t.payload()).to_string(),
            k::INT => t.payload().to_string(),
            k::INTBIG | k::FLOAT => "..".into(),
            _ => self.err("expected field name"),
        };
        let ty = self.sh(ty);
        let (kind, mut owner) = (crate::wording::kind_of(self.g, ty), self.tn(ty));
        if kind != "enum" {
            let error = CompileError::new(self.p, format!("{kind} `{owner}` has no field named `{name}`"));
            self.with_similar_part(&owner, self.p, (fields, n), error).raise();
        }
        let mut open = self.p;
        while self.g.tok(open).kind() != k::LC {
            open -= 1;
        }
        if self.g.tok(open - 1).kind() == k::IDENT {
            owner += "::";
            owner += self.g.name(self.g.tok(open - 1).payload());
        }
        let error = CompileError::new(self.p, format!("variant `{owner}` has no field named `{name}`"));
        self.with_similar_part(&owner, self.p, (fields, n), error).raise()
    }
    /// If nothing says what type `ty` is: tells it at the variable in front of the `.` before `q`, where that is
    /// declared, or else at the end of the value there.
    #[cold]
    pub(super) fn untold(&self, mut ty: Ty, q: u32) {
        ty = self.sh(ty);
        while mods(ty) != 0 {
            ty = self.deref_ty(ty).1;
        }
        if !self.is_var(ty) || matches!(self.lk(ty), Lt::IntVar | Lt::FloatVar) {
            return;
        }
        self.untold_of(q - 2, q - 2)
    }
    /// The same for the variable at `var`, else at `q`.
    #[cold]
    pub(super) fn untold_of(&self, var: u32, q: u32) -> ! {
        fail(self.declared(var).unwrap_or(q), "type annotations needed")
    }
    /// Where the value of the block-like statement at `q` is written, which nobody takes.
    #[cold]
    pub(super) fn value_at(&self, q: u32) -> Option<u32> {
        let g = self.g;
        let body = |mut q: u32| loop {
            let t = g.tok(q);
            match t.kind() {
                k::LC => return Some(q),
                k::LP | k::LB | k::NTO => q += t.payload() + 1,
                k::EOF | k::SEMI => return None,
                _ => q += 1,
            }
        };
        let t = g.tok(q);
        let at = if t.kind() == k::LC {
            let end = q + t.payload();
            if end == q + 1 {
                return Some(q);
            }
            crate::attr::start_of(g, end)
        } else if t == kw(s::UNSAFE) {
            q + 1
        } else if t == kw(s::IF) {
            body(q + 1)?
        } else if t == kw(s::MATCH) {
            let open = body(q + 1)?;
            let end = open + g.tok(open).payload();
            let mut arm = open + 1;
            let several = g.skip_arm(arm, end) < end;
            while arm < end {
                let mut a = arm;
                while a < end && g.tok(a).kind() != k::FATARROW {
                    a = g.behind_tree(a);
                }
                let at = if self.is_blocklike(a + 1) {
                    self.value_at(a + 1)?
                } else {
                    a + 1
                };
                // With numbers alone the arms agree, and all of it is wrong.
                if !several || !matches!(g.tok(at).kind(), k::INT | k::FLOAT) {
                    return Some(at);
                }
                arm = g.skip_arm(arm, end);
            }
            return Some(q);
        } else {
            return None;
        };
        if self.is_blocklike(at) {
            self.value_at(at)
        } else {
            Some(at)
        }
    }
    /// The type of an argument is wrong, at `q`. If the call has another number of arguments than the fn has
    /// parameters, that is told, as rustc does.
    #[cold]
    pub(super) fn miscounted(&mut self, q: u32) {
        let (g, (open, wanted)) = (self.g, self.counted);
        if g.tok(open).kind() != k::LP {
            return;
        }
        let end = open + g.tok(open).payload();
        if q <= open || q >= end {
            return;
        }
        let (mut p, mut n) = (open + 1, 0);
        while p < end {
            let t = g.tok(p);
            match t.kind() {
                // The error is within a block or another call, or commas may stand between angles or the bars of a
                // closure.
                k::LP | k::LB | k::LC | k::NTO => {
                    let close = p + t.payload();
                    if p < q && q < close {
                        return;
                    }
                    p = close;
                }
                k::OR | k::OROR | k::PATH if t != k::PATH || matches!(g.tok(p + 1), k::LT | k::SHL) => return,
                k::COMMA => n += 1,
                _ => {}
            }
            p += 1;
        }
        if end > open + 1 && g.tok(end - 1) != k::COMMA {
            n += 1;
        }
        if wanted >> 31 == 0 && n != wanted {
            self.miscalled(open, wanted);
        }
    }
    /// `&x as *const u8`, where `x` is an integer or a float of which no more is known, or an array of such: the cast
    /// does not tell what it is. When all else is known it must be right as it is.
    #[cold]
    pub(super) fn cast_later(&mut self, e: E, from: Ty, to: Ty) -> Option<E> {
        let ((kf, a), (kt, b)) = (self.der(from), self.der(to));
        if kf > MUTREF {
            return None;
        }
        let open = |x: &Self, t: Ty| {
            let t = x.sh(t);
            (mods(t) == 0 && t.is_local() && matches!(x.lk(t), Lt::IntVar | Lt::FloatVar)).then_some(t)
        };
        let known = |x: &Self, t: Ty| {
            let t = x.sh(t);
            (mods(t) == 0 && !t.is_local() && (is_int(t) || is_float(t))).then_some(t)
        };
        let list = if let Lt::Array(el, n) = self.lk_any(a) {
            Some((el, n))
        } else {
            None
        };
        let slice = if let Lt::Slice(el) = self.lk_any(b) {
            Some(el)
        } else {
            None
        };
        let (is, wants) = match (list, slice) {
            (Some((el, _)), Some(b)) => (open(self, el)?, known(self, b)?),
            (Some((el, _)), None) if kt >= CPTR => (open(self, el)?, known(self, b)?),
            (None, None) => (open(self, a)?, known(self, b)?),
            _ => return None,
        };
        self.room.ptr_casts.push((is, wants, from, to, self.room.p - 1));
        let (Some((_, n)), Some(_)) = (list, slice) else {
            return Some(e.typed(to));
        };
        let p = self.s(e);
        Some(E::new(to, F(p, self.len_val(n))))
    }
    /// All types are known: were those casts right?
    #[cold]
    pub(super) fn settle_casts(&mut self) {
        for (is, wants, from, to, tk) in std::mem::take(&mut self.ptr_casts) {
            if self.norm(is, true) == wants {
                continue;
            }
            self.wrong_cast(from, to, self.start_of_cast(tk));
        }
    }
    /// Does the operand at `q` of a unary operator begin with a name or a string, so that what is wanted of the result
    /// says nothing of it?
    #[inline]
    pub(super) fn untold_operand(&self, mut q: u32) -> bool {
        while self.g.tok(q).kind() == k::LP {
            q += 1;
        }
        matches!(self.g.tok(q).kind(), k::IDENT | k::STR)
    }
    /// The operand of `-` or `!` begins at `tk` and is of type `ty`, a variable: is it not even known to be a number?
    /// What comes later may tell; until then it is a call of the trait's fn.
    #[cold]
    pub(super) fn told_late(&self, ty: Ty, tk: u32) -> bool {
        if matches!(self.lk(ty), Lt::IntVar | Lt::FloatVar) {
            return false;
        }
        if !self.on() {
            fail(tk - 1, "type annotations needed");
        }
        true
    }
    /// Attributes from `p` to `q` are before an expression that has to be there: none may be `#[cfg(..)]`, true or not.
    #[cold]
    pub(super) fn no_cfg(&self, mut p: u32, q: u32) {
        while p < q && self.g.tok(p) == k::HASH && self.g.tok(p + 1).kind() == k::LB {
            if self.g.tok(p + 2).kind() == k::IDENT && self.g.name(self.g.tok(p + 2).payload()) == "cfg" {
                fail(p, "`cfg` is not supported in this position");
            }
            p += 2 + self.g.tok(p + 1).payload();
        }
    }
    /// Is the operand at `tk` a variable that was declared as `x: !`?
    #[cold]
    pub(super) fn of_never(&self, tk: u32) -> bool {
        self.p == tk + 1
            && self
                .declared(tk)
                .is_some_and(|q| (q + 1..q + 4).map(|q| self.g.tok(q)).eq([k::COLON, k::BANG, k::EQ]))
    }
    /// What the `as` at `at` makes a pointer is of type `ty`: a literal, also `-1`, `!0` and `(1)`, is a `usize`.
    #[cold]
    pub(super) fn address(&mut self, at: u32, ty: Ty) {
        let ty = self.sh(ty);
        if !ty.is_local() || mods(ty) != 0 || !matches!(self.lk(ty), Lt::IntVar) {
            return;
        }
        let mut q = at - 1;
        while self.g.tok(q).kind() == k::RP {
            q -= 1;
        }
        if !matches!(self.g.tok(q).kind(), k::INT | k::INTBIG) {
            return;
        }
        let mut open = at - 1 - q;
        while open != 0 && q > 0 {
            q -= 1;
            match self.g.tok(q).kind() {
                k::LP => open -= 1,
                k::MINUS | k::BANG => {}
                _ => return,
            }
        }
        self.unify(ty, t::USIZE);
    }
    /// Where the variable that is at `q`, not a field or a path, is declared by a `let` or as the parameter of a
    /// closure.
    pub(super) fn declared(&self, q: u32) -> Option<u32> {
        let name = self.g.tok(q);
        if name.kind() != k::IDENT || matches!(self.g.tok(q - 1).kind(), k::DOT | k::PATH) {
            return None;
        }
        let first = if q >= crate::X0 {
            q - (q - crate::X0).min(4096)
        } else {
            self.g.fns[self.cur.unwrap()].body()
        };
        let binds = |p: &u32| {
            self.g.tok(*p) == name
                && matches!(self.g.tok(p - 1), t if t == kw(s::LET) || t == kw(s::MUT) || t == kw(s::REF) || t == k::OR)
        };
        (first..q).skip(1).rev().find(binds)
    }
    /// Where a move is told: at the end of what is moved, or if a pattern does it, at the value that the pattern takes
    /// apart.
    #[cold]
    pub(super) fn moves_at(&self) -> u32 {
        let end = self.p.saturating_sub(1);
        if self.d.binds {
            self.scrutinee().unwrap_or(end)
        } else {
            end
        }
    }
    /// The first token of what the `let` or `match` around the cursor, which is in a pattern of it, takes apart. It
    /// goes back out of each bracket.
    fn scrutinee(&self) -> Option<u32> {
        let g = self.g;
        // `inner`: how many brackets are to be skipped. `near`: has it met nothing yet that separates patterns, since
        // the last bracket that it left?
        let (mut inner, mut near, mut left) = (0u32, true, false);
        let mut q = self.p;
        loop {
            q = q.checked_sub(1)?;
            let t = g.tok(q);
            match t.kind() {
                63 | k::EOF => return None,
                k::RP | k::RB | k::RC | k::NTC => inner += 1,
                k::LP | k::LB | k::LC | k::NTO if inner != 0 => inner -= 1,
                k::LP | k::LB | k::LC | k::NTO => (near, left) = (true, true),
                _ if inner != 0 => {}
                k::COMMA | k::SEMI | k::FATARROW | k::EQ | k::OR => near = false,
                k::KW if near && t == kw(s::LET) => return g.skip_eq(q).map(|q| q + 1),
                k::KW if near && left && t == kw(s::MATCH) => return Some(q + 1),
                _ => {}
            }
        }
    }
    /// The token before the one at `q`, without the marks around what a macro was given.
    #[cold]
    pub(super) fn before(&self, q: u32) -> u32 {
        (1..q).rev().find(|q| self.g.tok(*q).kind() != k::NTC).unwrap_or(q)
    }
    /// The first token from `q` on that is not the mark in front of what a macro was given.
    pub(super) fn past_marks(&self, mut q: u32) -> u32 {
        while self.g.tok(q).kind() == k::NTO {
            q += 1;
        }
        q
    }
    /// `name` is bound at the cursor as it was in an alternative before: `ref`, `mut`, both or none in all of them?
    #[cold]
    pub(super) fn same_mode(&self, name: u32) {
        let g = self.g;
        let at = self.p - 1;
        if at >= crate::X0 || g.tok(at) != tok(k::IDENT, name) {
            return;
        }
        let mode = |q: u32| {
            let m = g.tok(q - 1) == kw(s::MUT);
            (m, g.tok(q - 1 - m as u32) == kw(s::REF))
        };
        for q in (at.saturating_sub(200)..at).rev() {
            if g.tok(q).kind() == k::EOF || g.tok(q) == kw(s::MATCH) || g.tok(q) == kw(s::LET) {
                return;
            }
            if g.tok(q) != g.tok(at)
                || matches!(g.tok(q + 1), k::COLON | k::PATH)
                || matches!(g.tok(q + 1).kind(), k::LP | k::LC)
            {
                continue;
            }
            if mode(q) != mode(at) {
                fail(
                    at,
                    format!("variable `{}` is bound inconsistently across alternatives separated by `|`", g.name(name)),
                );
            }
            return;
        }
    }
    /// The constant at `q` is what `global_asm!` has become, which stands only outside of fns.
    #[cold]
    fn no_global_asm(&self, q: u32) {
        let g = self.g;
        let Some(i) =
            (q..g.skip_item(q)).find(|i| g.tok(*i).kind() == k::IDENT && g.name(g.tok(*i).payload()) == "global_asm")
        else {
            return;
        };
        fail(
            q,
            if g.tok(i + 1).payload() == 1 {
                "requires at least a template string argument"
            } else {
                "non-statement macro in statement position: global_asm"
            },
        );
    }
    /// What begins like an item at `q`, in a body, is none.
    #[cold]
    pub(super) fn no_item_here(&self, q: u32) -> ! {
        let next = self.g.tok(q + 1);
        if self.g.tok(q) == kw(s::CONST) {
            self.no_global_asm(q);
        }
        self.err(match self.g.tok(q) {
            t if t == kw(s::UNSAFE) && next.kind() == k::LIFE => {
                "a block label is not supported behind `unsafe`: it belongs in front of it"
            }
            t if t == kw(s::PUB) && matches!(next.kind(), k::RC | k::EOF) => {
                "visibility `pub` is not followed by an item"
            }
            t if t == kw(s::PUB) && next.kind() == k::IDENT => {
                "missing `struct`, `enum`, `fn` or the like behind `pub`"
            }
            _ => "unsupported: an item that a macro makes in a fn",
        })
    }
    /// Neither a field nor a method is behind the `.` before the cursor.
    #[cold]
    pub(super) fn no_member(&self, ty: Ty) -> ! {
        match self.t() {
            t if t == kw(s::MATCH) => self.gate("postfix_match", "postfix match is experimental"),
            t if t == kw(s::USE) => self.gate("ergonomic_clones", "ergonomic clones are experimental"),
            t if t.kind() == k::INTBIG => self.err(format!("`{}` has no field with this number", self.tn(ty))),
            _ => self.err("expected field or method name"),
        }
    }
}

/// What to say of the token at `q`, with which nothing begins: `else_` unless a macro made it.
#[cold]
pub fn left_over(g: &G, q: u32, else_: &str) -> String {
    let t = g.tok(q);
    if q < crate::X0 || t == k::EOF {
        return else_.to_string();
    }
    let what = if t.kind() == k::NTO {
        format!("`{}` metavariable", g.frag_name(g.tok(q + t.payload()).payload()))
    } else {
        format!("`{}`", g.tok_text(t))
    };
    format!("macro expansion ignores {what} and any tokens following")
}
/// No item begins at `q`.
#[cold]
pub fn no_item(g: &G, q: u32) -> ! {
    let word = |q: u32, w: &str| matches!(g.tok(q).kind(), k::IDENT | k::KW) && g.name(g.tok(q).payload()) == w;
    let is_fn = |q: u32| g.tok(q) == kw(s::FN) || g.tok(q) == kw(s::UNSAFE);
    let gated = |feature: &str, what: &str| {
        if g.feature(feature) {
            format!("unsupported: {what}")
        } else {
            format!("{what} is experimental, see the feature `{feature}`")
        }
    };
    fail(
        q,
        match () {
            _ if word(q, "async") && (is_fn(q + 1) || word(q + 1, "gen")) && g.edition_of(q) == "2015" => {
                "`async fn` is not permitted in Rust 2015".to_string()
            }
            _ if word(q, "reuse") && matches!(g.tok(q + 1).kind(), k::IDENT | k::KW | k::PATH | k::LT) => {
                gated("fn_delegation", "`reuse`, the delegation to another fn,")
            }
            _ if (q..q + 3).all(|q| g.tok(q) == k::MINUS) => gated("frontmatter", "a frontmatter"),
            _ if g.tok(q).kind() == k::IDENT && g.tok(q + 1).kind() == k::EOF => {
                "expected one of `!` or `::`, found `<eof>`".to_string()
            }
            _ => left_over(g, q, "expected item"),
        },
    )
}
