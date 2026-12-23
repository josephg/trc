//! Macros in bodies and types: the cursor goes to the expansion and back. What `block1` does about statements is there.
use super::*;

impl<'g> Fx<'g> {
    /// A new one that goes on with the token space of this one, whose state is not to be trusted after an error.
    pub fn anew(self) -> Self { let mut x = Fx::new(self.g); x.x = self.x; x }
    // ------------------------------------------------------------ hygiene
    // A variable bound by a token of a macro's body gets a symbol of its own, one per name and context. All else in here works
    // with symbols, and tokens from the source keep theirs.

    /// The symbol to bind for the identifier `sym` at `q`.
    #[inline(always)]
    pub(super) fn bsym(&mut self, q: u32, sym: u32) -> u32 { if q < crate::load::X0 { sym } else { self.own_sym(q) } }
    #[inline(never)]
    fn own_sym(&mut self, q: u32) -> u32 {
        let (sym, w) = (self.g.tok(q) >> 6, self.g.ctx(q));
        if w == 0 { return sym; }
        let new = self.scope.len() as u32;
        let id = *self.hy.entry((sym, w)).or_insert(new);
        if id == new { self.scope.push(0); }
        id
    }
    /// The variable (+ 1) that the identifier `sym` at `q` stands for, or 0.
    #[inline(always)]
    pub(super) fn var_at(&self, q: u32, sym: u32) -> u32 { if q < crate::load::X0 { self.scope[sym as usize] } else { self.scope_x(q) } }
    /// The same if it is in an expansion. If its macro was defined in this fn, it sees
    /// the variables that were in scope there.
    #[inline(never)]
    fn scope_x(&self, q: u32) -> u32 {
        let g = self.g;
        let (sym, mut w) = (g.tok(q) >> 6, g.ctx(q));
        let mut at = self.undo.len();
        loop {
            let id = if w == 0 { Some(sym) } else { self.hy.get(&(sym, w)).copied() };
            if let Some(id) = id { let v = match self.undo[at..].iter().find(|u| u.0 == id) { Some(u) => u.1, None => self.scope[id as usize] }; if v != 0 { return v; } }
            if w == 0 || sym as usize >= *g.nsym && g.sidew(w & !CTX) & CTX == 0 { return 0; }
            let l = self.x.def_of(w & !CTX);
            if l == GLOBAL { return 0; }
            at = at.min(self.x.locals[l as usize].undo as usize);
            w = g.sidew(w & !CTX);
            if w & CTX == 0 { w = 0; }
        }
    }
    /// The loop that the label at `q` names.
    pub(super) fn label_at(&self, q: u32) -> Option<usize> {
        let g = self.g;
        let sym = g.tok(q) >> 6;
        if q < crate::load::X0 { return self.cx.iter().rposition(|c| c.label == sym); }
        let mut w = g.ctx(q);
        let mut n = self.cx.len();
        loop {
            let id = if w == 0 { Some(sym) } else { self.hy.get(&(sym, w)).copied() };
            if let Some(i) = id.and_then(|id| self.cx[..n].iter().rposition(|c| c.label == id)) { return Some(i); }
            if w == 0 { return None; }
            let l = self.x.def_of(w & !CTX);
            if l == GLOBAL { return None; }
            n = n.min(self.x.locals[l as usize].loops as usize);
            w = g.sidew(w & !CTX);
            if w & CTX == 0 { w = 0; }
        }
    }
    #[inline(never)]
    pub(super) fn reset_mac(&mut self) {
        self.x.reset();
        if self.hy.len() > 1 << 12 { self.hy.clear(); self.scope.truncate(*self.g.nsym + 1); }
    }

    // ------------------------------------------------------------ calls
    /// Expands the call at the cursor: start and end of the expansion, position after the call.
    pub(super) fn expand(&mut self) -> (u32, u32, u32) {
        if !self.early.is_empty() { if let Some(i) = self.early.iter().rposition(|x| x.0 == self.p) { return self.early.swap_remove(i).1; } }
        self.x.module = self.module;
        self.x.live = self.scope[*self.g.nsym];
        self.x.call(self.p)
    }
    /// Reads the expansion of the call at the cursor with `f`.
    fn within<R>(&mut self, what: &str, f: impl FnOnce(&mut Self) -> R) -> R {
        let q = self.p;
        let (s, e, after) = self.expand();
        if s == e { fail(q, format!("expected {what}, found the end of a macro expansion")); }
        self.x.depth += 1;
        let ns = std::mem::replace(&mut self.nostruct, false);
        self.p = s;
        let r = f(self);
        if self.p != e { self.err(format!("the expansion of a macro has more than one {what}")); }
        self.nostruct = ns;
        self.x.depth -= 1;
        self.p = after;
        r
    }
    /// Reads what is in the invisible brackets at the cursor.
    pub(super) fn inside<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let e = self.p + (self.t() >> 6);
        let ns = std::mem::replace(&mut self.nostruct, false);
        self.p += 1;
        let r = f(self);
        if self.p != e { self.err("unexpected token in a macro fragment"); }
        self.nostruct = ns;
        self.p += 1;
        r
    }
    /// The path that is a fragment at `q`.
    #[cold]
    pub(super) fn path_in(&mut self, q: u32) -> P {
        self.p = q;
        if self.t() & 63 != k::NTO || self.nt_kind() != fr::PATH { self.err("expected expression"); }
        let end = q + (self.t() >> 6);
        self.p += 1;
        let r = self.path();
        if self.p != end { self.err("unexpected token in a macro fragment"); }
        self.p += 1;
        r
    }
    pub(super) fn nt_kind(&self) -> u32 { self.g.tok(self.p + (self.t() >> 6)) >> 6 }
    /// An operand that starts with a token only macros have.
    #[inline(never)]
    pub(super) fn mac_expr(&mut self, want: Ty, dst: Dst) -> E {
        let t = self.t();
        if t & 63 == k::NTO {
            let end = self.p + (t >> 6);
            if self.g.tok(end + 1) == k::EQ && self.takes_apart(self.p) { return self.destructure(self.p, end + 1); }
            if self.nt_kind() == fr::PATH && (self.nostruct || self.g.tok(end + 1) & 63 != k::LC) { return self.path_expr(want, dst); }
            if matches!(self.nt_kind(), fr::EXPR | fr::EXPR21 | fr::LITERAL | fr::BLOCK) { return self.inside(|s| s.expr(want, dst)); } self.err("expected expression, found a matched fragment");
        }
        if t == odd::TRAP { return self.trap(); }
        if t & 63 != k::MACID && !(t == k::PATH && self.at_mac_path()) { self.err("expected expression"); }
        self.mac_path(want, dst)
    }
    /// The same for a path to a macro at the cursor.
    #[inline]
    pub(super) fn mac_path(&mut self, want: Ty, dst: Dst) -> E { let q = self.mac_at(); if let Some(e) = self.borrowed(q + 2) { return e; } self.within("expression", |s| s.expr(want, dst)) }
    #[inline(never)]
    pub(super) fn mac_ty(&mut self) -> Ty {
        let t = self.t();
        if t & 63 == k::NTO { if matches!(self.nt_kind(), fr::TY | fr::PATH) { return self.inside(|s| s.ty_unsized()); } self.err("expected type, found a matched fragment"); }
        if t & 63 != k::MACID && !self.at_mac_path() { self.err("expected type"); }
        self.no_include("type");
        self.within("type", |s| s.ty_unsized())
    }
    /// `include!` only makes items and expressions.
    fn no_include(&self, what: &str) { if self.t() == tok(k::MACID, s::INCLUDE) && unsafe { (*self.x.find(self.p).0).native } == crate::mac::Native::Include { self.err(&format!("non-{what} macro in {what} position: include")); } }
    #[inline(never)]
    pub(super) fn mac_pat(&mut self, e: E, mode: u32, fl: u32) {
        if self.t() & 63 == k::NTO { if matches!(self.nt_kind(), fr::PAT | fr::PATP) { return self.inside(|s| s.pattern(e, mode, fl)); } return self.inside(|s| s.pat1(e, mode, fl)); }
        self.no_include("pattern");
        self.within("pattern", |s| s.pattern(e, mode, fl))
    }
    /// Defines the `macro_rules!` at the cursor. It goes out of scope with the variables: `scope` of `G::nsym` is the last macro.
    #[inline(never)]
    pub(super) fn local_mac(&mut self) {
        let slot = *self.g.nsym;
        self.x.live = self.scope[slot];
        let (l, after) = self.x.local(self.p, self.undo.len() as u32 + 1, self.cx.len() as u32);
        self.undo.push((slot as u32, self.scope[slot]));
        self.scope[slot] = l;
        self.p = after;
    }
    /// Is the path at the cursor one to a macro?
    pub(super) fn at_mac_path(&self) -> bool { self.g.tok(self.mac_at()) & 63 == k::MACID }
    /// Where the last name of a path of names at the cursor is.
    fn mac_at(&self) -> u32 { let mut q = self.p + (self.t() == k::PATH) as u32; while matches!(self.g.tok(q) & 63, k::IDENT | k::KW) && self.g.tok(q + 1) == k::PATH { q += 2; } q }
    /// What to do about macros at a statement: nothing (0), it was a definition and is done (1), or it is a call that is a statement of its
    /// own. Then the cursor goes to the expansion, whose end is returned, and there is one more `Frame`. `end`, `up`, `want`, `dst`: as in `block1`.
    #[inline(never)]
    pub(super) fn mac_stmt(&mut self, end: u32, up: u32, want: Ty, dst: Dst) -> u32 {
        let t = self.t();
        if t & 63 != k::MACID && !((t == k::PATH || matches!(t & 63, k::IDENT | k::KW) && self.peek(1) == k::PATH) && self.at_mac_path()) { return 0; }
        if t == tok(k::MACID, s::MACRO_RULES) { self.local_mac(); return 1; }
        let outer = if up == 0 { None } else { self.up.last().copied() };
        let Some((after, semi)) = self.stmt_call(end, outer) else { return 0 };
        let last = !semi && after == end && outer.is_none_or(|f| f.last);
        let (a, b, _) = self.expand();
        self.x.depth += 1;
        self.up.push(Frame { after, end, want, dst, last, semi });
        self.p = a;
        b
    }
    /// Leaves `n` expansions; the outermost of them is returned.
    #[inline(never)]
    pub(super) fn leave_mac(&mut self, n: u32) -> Frame { self.x.depth -= n; let i = self.up.len() - n as usize; let f = self.up[i]; self.up.truncate(i); f }
    /// Is the macro call at the cursor a statement of its own? If so: the position after it and the `;`, and whether there is a `;`.
    fn stmt_call(&self, end: u32, outer: Option<Frame>) -> Option<(u32, bool)> {
        let g = self.g;
        let mut q = self.p;
        while g.tok(q) & 63 != k::MACID { q += 1; }
        q += 2;
        let brace = g.tok(q) & 63 == k::LC;
        if !matches!(g.tok(q) & 63, k::LP | k::LB | k::LC) { return None; }
        q += (g.tok(q) >> 6) + 1;
        if q < end && g.tok(q) == k::SEMI { return Some((q + 1, true)); }
        if let (true, Some(f)) = (q == end, outer) { return Some((q, f.semi)); }
        if brace && g.tok(q) != k::DOT && g.tok(q) != odd::QUEST { return Some((q, false)); }
        None
    }

    /// An expression ended an expansion within a block. True if it was a statement: its value is dropped.
    #[inline(never)]
    pub(super) fn stmt_value<const DR: bool>(&mut self, e: E) -> bool {
        let f = *self.up.last().unwrap();
        if f.last { return false; }
        if !f.semi { let ty = self.sh(e.ty()); if ty != t::UNIT && ty != t::NEVER { let m = format!("expected `()`, found `{}`", self.tn(ty)); self.err(m); } }
        self.discard::<DR>(e);
        true
    }

    /// A range is no value here but part of a `for` or an index. If a macro or a fragment at the cursor stands for one, goes to where it is
    /// written; returns the way back for `range_out`: (position after, end, is it an expansion).
    #[inline(never)]
    pub(super) fn range_in(&mut self) -> Vec<(u32, u32, bool)> {
        let g = self.g;
        let (p, mut l) = (self.p, vec![]);
        loop {
            let t = self.t();
            let q = self.p + (t >> 6) + 1;
            let end = l.last().map_or(0, |x: &(u32, u32, bool)| x.1);
            let whole = |q: u32| if end != 0 { q == end } else { matches!(g.tok(q) & 63, k::LC | k::RP | k::RB) };
            if t & 63 == k::NTO && whole(q) || t & 63 == k::LP && end != 0 && whole(q) { l.push((q, q - 1, false)); self.p += 1; continue; }
            let mut q = self.p;
            while matches!(g.tok(q) & 63, k::IDENT | k::KW) && g.tok(q + 1) == k::PATH { q += 2; }
            if g.tok(q) & 63 == k::MACID && matches!(g.tok(q + 2) & 63, k::LP | k::LB | k::LC) && whole(q + (g.tok(q + 2) >> 6) + 3) {
                let (a, b, after) = self.expand();
                self.x.depth += 1;
                self.p = a; l.push((after, b, true)); continue;
            }
            let mut q = self.p;
            while q < end { let t = g.tok(q); match t & 63 { k::LP | k::LB | k::LC | k::NTO => q += t >> 6, k::DOT2 | k::DOT2EQ => return l, _ => {} } q += 1; }
            break;
        }
        self.x.depth -= l.iter().filter(|x| x.2).count() as u32;
        self.p = p;
        vec![]
    }
    #[inline]
    pub(super) fn range_out(&mut self, l: Vec<(u32, u32, bool)>) {
        for (after, end, mac) in l.into_iter().rev() { if self.p != end { self.err("the expansion of a macro has more than one expression"); } self.p = after; self.x.depth -= mac as u32; }
    }

    // ------------------------------------------------------------ panics
    /// `TRAP (message, arguments)`: evaluates the arguments and stops. Nothing is printed.
    fn trap(&mut self) -> E {
        self.p += 1;
        if self.t() & 63 != k::LP { self.err("expected `(`"); }
        let end = self.p + (self.t() >> 6);
        self.p += 1;
        if self.p < end {
            let tk = self.p;
            let mut text = vec![];
            // Until 2018, one argument alone is a value of any type, not a format string.
            let old = self.g.edition_of(tk) < "2021";
            if old && !self.texts(tk) {
                let e = self.expr(NONE, ND);
                let e = self.rv(e);
                if self.cmode && self.sh(e.ty()) != t::STR | REF << 24 { fail(tk, "argument to `panic!()` in a const context must have type `&str`"); }
                if self.t() == k::COMMA { self.p += 1; }
                if self.p != end { fail(tk, "format argument must be a string literal"); }
            } else {
            self.x.module = self.module; self.x.live = self.scope[*self.g.nsym];
            self.p = self.x.piece(tk, false, &mut text);
            let alone = old && (self.p == end || self.t() == k::COMMA && self.p + 1 == end);
            let mut args = vec![]; // (name, type)
            while self.p < end {
                self.want(k::COMMA, "`,`");
                if self.p == end { break; }
                let name = if self.t() & 63 == k::IDENT && self.peek(1) == k::EQ { self.p += 2; Some(self.g.name(self.g.tok(self.p - 2) >> 6)) } else { if args.iter().any(|a: &(Option<&str>, Ty)| a.0.is_some()) { self.err("positional arguments cannot follow named arguments"); } None };
                // Like `&argument`.
                let e = self.expr(NONE, ND);
                let ty = e.ty();
                if self.sh(ty) != t::NEVER { self.addr_of(e); }
                args.push((name, ty));
            }
            if !alone { self.message(tk, &text, &args); }
            }
        }
        if self.p != end { self.err("expected `)`"); }
        self.p += 1;
        if !self.dead { self.raw(op::TRAP, 0, 0, 0, 0); self.dead = true; }
        self.div = true;
        Self::never()
    }
    /// Is what starts at `q` a string literal, or a macro that gives one?
    #[cold]
    fn texts(&self, mut q: u32) -> bool {
        while self.g.tok(q) & 63 == k::NTO { q += 1; }
        let t = self.g.tok(q);
        t & 63 == k::STR && !matches!(self.g.tok(q + 1) & 63, k::DOT | k::LB) || t & 63 == k::MACID && matches!(self.g.name(t >> 6), "concat" | "stringify" | "include_str" | "env" | "file" | "module_path")
    }
    /// Checks a format string against its arguments, as far as they have types that can be printed at all here.
    fn message(&mut self, tk: u32, text: &[u8], args: &[(Option<&str>, Ty)]) {
        let g = self.g;
        let s = String::from_utf8_lossy(text).into_owned();
        let c: Vec<char> = s.chars().collect();
        let mut used = vec![false; args.len()];
        let (mut i, mut next) = (0, 0);
        while i < c.len() {
            if c[i] == '}' { if c.get(i + 1) != Some(&'}') { fail(tk, "invalid format string: unmatched `}` found"); } i += 2; continue; }
            if c[i] != '{' { i += 1; continue; }
            if c.get(i + 1) == Some(&'{') { i += 2; continue; }
            let Some(n) = c[i..].iter().position(|c| *c == '}') else { fail(tk, "invalid format string: expected `}` but string was terminated") };
            let inner: String = c[i + 1..i + n].iter().collect();
            i += n + 1;
            let (arg, spec) = inner.split_once(':').unwrap_or((&inner, ""));
            let arg = arg.trim();
            let debug = spec.trim_end().ends_with('?');
            if spec.contains('$') || spec.contains('*') { fail(tk, "unsupported: width or precision from an argument"); }
            let kind = spec.trim_end().chars().last().filter(|c| c.is_ascii_alphabetic());
            let a = if arg.is_empty() { next += 1; Some(next - 1) } else if let Ok(x) = arg.parse::<usize>() { Some(x) } else { match args.iter().position(|a| a.0 == Some(arg)) {
                Some(x) => Some(x),
                None => {
                    if !arg.chars().all(|c| c.is_alphanumeric() || c == '_') { fail(tk, "invalid format string"); }
                    // A variable in the string has the context of the string.
                    let mut found = None;
                    for sym in 0..*g.nsym as u32 { if g.name(sym) == arg { found = Some(sym); break; } }
                    let v = found.map_or(0, |sym| self.scope_named(sym, tk));
                    if v == 0 { if found.is_some_and(|sym| matches!(dk(self.lookup(self.module, sym, 1)), d::CONST)) { continue; } fail(tk, format!("cannot find value `{arg}` in this scope")); }
                    let ty = self.vars[v as usize - 1].ty();
                    self.printable(ty, debug, kind, tk);
                    continue;
                }
            } };
            let a = a.unwrap();
            if a >= args.len() { fail(tk, format!("invalid reference to argument {a} of a format string: there are {}", args.len())); }
            used[a] = true;
            self.printable(args[a].1, debug, kind, tk);
        }
        if used.contains(&false) { fail(tk, "argument never used by the format string"); }
    }
    fn scope_named(&self, sym: u32, q: u32) -> u32 { if self.g.ctx(q) == 0 { if sym as usize >= *self.g.nsym { 0 } else { self.scope[sym as usize] } } else { self.hy.get(&(sym, self.g.ctx(q))).map_or(0, |id| self.scope[*id as usize]) } }
    fn printable(&mut self, ty: Ty, debug: bool, kind: Option<char>, tk: u32) {
        let mut t = self.sh(ty);
        while mods(t) != 0 {
            let (k, i) = self.deref_ty(t);
            if k > MUTREF { if debug || kind == Some('p') { return; } fail(tk, format!("`{}` doesn't implement `Display`", self.tn(ty))); }
            if kind == Some('p') { return; }
            t = i;
        }
        if t == t::NEVER || t & LOCAL != 0 && matches!(self.lk(t), Lt::IntVar | Lt::FloatVar | Lt::Var) { return; }
        let (int, fl) = (is_int(t), is_float(t));
        let ok = match kind { Some('x' | 'X' | 'o' | 'b' | 'e' | 'E') if !debug => int || fl && matches!(kind, Some('e' | 'E')), Some('p') => false, _ => int || fl || t == t::BOOL || t == t::CHAR || t == t::STR || debug && t == t::UNIT };
        if ok { return; }
        if debug {
            match self.lk(t) {
                Lt::Array(e, _) | Lt::Slice(e) => return self.printable(e, true, None, tk),
                Lt::Tuple(s, n) => { for i in 0..n { let e = self.telem(t, s, i); self.printable(e, true, None, tk); } return; }
                Lt::FnPtr(_) => return,
                _ => {}
            }
        }
        // Only the message is not all there.
        if debug && self.g.in_core(self.module) { let tr = self.lang(La::DEBUG); return self.oblige(tr, t, tk); }
        fail(tk, format!("`{}` doesn't implement `{}`", self.tn(ty), if debug { "Debug" } else { "Display" }));
    }
}
