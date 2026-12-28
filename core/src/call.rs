//! Calls: which arguments go where, and what the caller has to do before and after.
use super::*;

impl<'g> Fx<'g> {
    /// The same for a parameter with its type, in a list that ends at `end`.
    #[cold]
    #[inline(never)]
    pub(super) fn param_attrs(&mut self, end: u32) {
        let (q, r) = crate::collect::attrs(self.g, self.p);
        if matches!(self.g.tok(q).kind(), k::RP | k::COMMA) {
            fail(q, "expected something after this attribute");
        }
        if self.g.own(self.p) {
            crate::attr::of_param(self.g, self.p);
        }
        self.p = if r & crate::collect::OFF == 0 {
            q
        } else {
            self.g.skip_field(q, end)
        };
    }

    // ---- calls
    /// Evaluates one argument for a parameter of type `pt`, queueing its registers.
    /// `h`: where in `hints` those for this call begin.
    pub(super) fn arg(&mut self, pt: Ty, h: usize) {
        // Taken whatever the type: what stayed would be read as that of a later call, perhaps in another body.
        let callee = self.tl.callee.take();
        if self.is_var(pt) {
            let w = self.hint(pt, h);
            let w = if w == Ty::NONE && self.has_clo() { pt } else { w };
            let e = self.expr(w, ND);
            // A number whose type is open is of the expected one.
            if w.is_prim() && e.ty().is_local() {
                let t = self.sh(e.ty());
                if t.is_local()
                    && mods(t) == 0
                    && matches!((self.lk_any(t), self.kind(w) != 0), (Lt::IntVar, true) | (Lt::Var, _))
                {
                    self.hinted += 1;
                    self.unify(t, w);
                }
            }
            if let Some((f, gv)) = callee {
                let of = self.asked_by_callee(f);
                self.told_before_coercion(of, gv, pt, e.ty());
            }
            let e = self.coerce(e, pt);
            let e = self.rv(e);
            if self.sh(e.ty()) == t::NEVER {
                return;
            }
            if self.cls(e.ty()) == Cls::Agg {
                let d = self.memlocal(e.ty());
                self.put(d, e);
                self.push_mem(d.p, e.ty());
            } else {
                self.push_arg(e);
            }
            return;
        }
        if self.unsz && self.sizeless(pt) {
            let e = self.expr(Ty::NONE, ND);
            let e = self.coerce(e, pt);
            return self.push_unsized(e, pt);
        }
        let c = self.cls(pt);
        if c == Cls::Agg {
            let d = self.memlocal(pt);
            let e = self.expr(pt, d);
            let e = self.coerce(e, pt);
            self.put(d, e);
            self.push_mem(d.p, pt);
        } else {
            let e = self.expr(pt, ND);
            if self.hints.len() != h && mods(pt) != 0 {
                self.leads_to(pt, e.ty(), h);
            }
            let e = self.coerce(e, pt);
            let e = self.rv(e);
            self.push_arg(e);
        }
    }
    /// The bounds that a call of fn `f` asks for itself: where they begin and how many. Those of a tuple struct are
    /// asked of its constructor.
    fn asked_by_callee(&self, f: FnId) -> (u32, u32) {
        let f = &self.g.fns[f];
        match self.adt_of(f.self_ty) {
            Some(a) if f.derived() && f.nb == 0 => {
                let a = &self.g.adts[a];
                (a.b0, a.nb)
            }
            _ => (f.b0, f.nb as u32),
        }
    }
    /// A value of type `from` goes where `to` is expected, a variable. What it turns into there may be known from the
    /// bounds `of`, whose types are at `gv`: with `I: Src<B>` and an `I` that has one impl of it, `B` is what that
    /// says, maybe a `&T` that a `&mut T` is made. If it stays open, a `&mut` moves.
    #[inline]
    pub(super) fn told_before_coercion(&mut self, of: (u32, u32), gv: u32, to: Ty, from: Ty) {
        if of.1 != 0 {
            self.told_before_coercion1(of, gv, to, from);
        }
    }
    #[cold]
    #[inline(never)]
    fn told_before_coercion1(&mut self, (b0, nb): (u32, u32), gv: u32, to: Ty, from: Ty) {
        let (g, v, from) = (self.g, self.sh(to), self.sh(from));
        // Nothing else is ever made something of another type.
        let turns = match self.lk_any(from) {
            _ if mods(from) != 0 => true,
            Lt::FnDef(..) => true,
            Lt::App(a, ..) => self.g.is_lang(a, La::BOX),
            _ => false,
        };
        if !turns || !self.is_var(v) {
            return;
        }
        for b in g.bounds.slice(b0 as usize, nb as usize) {
            if !b.tr.is_trait() || is_fn_trait(b.tr) || g.traits[b.tr.expect_trait()].np < 2 {
                continue;
            }
            let a = self.inst(b.args, gv);
            let me = self.trself(b.tr.expect_trait(), a);
            if self.is_var(me) || !self.occurs(v, a) {
                continue;
            }
            self.fuel = FUEL;
            if matches!(self.select(b.tr.expect_trait(), a, 0), Pick::Impl(..) | Pick::Env(_)) {
                self.oblige(b.tr, a, Written::before(self.p));
                if !self.is_var(v) {
                    // Both are `&mut`: it is lent on, as where the type was known from the start.
                    let known = self.sh(v);
                    let is_mut = |t: Ty| mods(t) != 0 && self.der(t).0 == MUTREF;
                    if is_mut(known) && is_mut(from) && self.tl.pend.is_some() {
                        self.tl_deref(from);
                        self.tl_relent(true, Ty::NONE);
                    }
                    return;
                }
            }
        }
    }
    /// `take(&mut s)` where a `u8` is expected and `s` is a `&mut u8` or `Box<u8>`: the parameter `&mut T` is a `&mut
    /// u8`, and the argument leads to one.
    #[cold]
    pub(super) fn leads_to(&mut self, pt: Ty, of: Ty, h: usize) {
        let t = self.der(self.sh(pt)).1;
        let w = if self.is_var(t) { self.hint(t, h) } else { Ty::NONE };
        let of = self.sh(of);
        if w == Ty::NONE || mods(of) == 0 {
            return;
        }
        let (w, mut x) = (self.sh(w), self.sh(self.der(of).1));
        if x == w || self.is_var(x) {
            return;
        }
        loop {
            x = match self.lk_any(x) {
                _ if mods(x) != 0 => {
                    if self.der(x).0 > MUTREF {
                        return;
                    }
                    self.der(x).1
                }
                Lt::App(a, s) if self.g.is_lang(a, La::BOX) => self.telem(s, 0),
                _ => return,
            };
            x = self.sh(x);
            if x == w {
                self.hinted += 1;
                self.unify(t, w);
                return;
            }
        }
    }
    /// The argument for a parameter `&Q` of fn `f`, where `Q` is not known yet. Of a reference to a reference, or to
    /// what has a `Deref`, the bounds tell how often it is followed: `map.get(&key)` with a `key: &K`, if `K:
    /// Borrow<Q>` holds for one type only. Were they asked?
    #[cold]
    #[inline(never)]
    fn arg_ref(&mut self, f: FnId, gv: u32, pt: Ty, h: usize) -> bool {
        let e = self.expr(pt, ND);
        if self.hints.len() != h {
            self.leads_to(pt, e.ty(), h);
        }
        let t = self.sh(e.ty());
        let to = if mods(t) != 0 && self.der(t).0 <= MUTREF {
            let i = self.der(t).1;
            self.sh(i)
        } else {
            t::NEVER
        };
        let asks = !self.is_var(to)
            && to != t::NEVER
            && (mods(to) != 0 && self.der(to).0 <= MUTREF
                || mods(to) == 0
                    && (self.adt_of(to).is_some() && self.has_lang(La::DEREF, to)
                        || matches!(self.lk_any(to), Lt::Array(..))));
        if asks {
            self.oblige_call(f, gv);
            self.rewatch();
            self.poll(false);
        }
        let e = self.coerce(e, pt);
        let e = self.rv(e);
        // Thin or fat by instance: such a pointer is in memory.
        if self.cls(e.ty()) == Cls::Agg {
            let d = self.memlocal(e.ty());
            self.put(d, e);
            self.push_mem(d.p, e.ty());
        } else {
            self.push_arg(e);
        }
        asks
    }
    /// An error about the number of arguments is at what is called: before the `(` that is still open here.
    #[cold]
    pub(crate) fn call_err(&self, m: impl Into<String>) -> ! {
        fail(self.before(self.call_open()), m)
    }
    /// The bracket around the cursor.
    fn call_open(&self) -> u32 {
        let mut q = self.p - 1;
        while !matches!(self.g.tok(q).kind(), k::LP | k::LB | k::LC) || q + self.g.tok(q).payload() < self.p {
            q -= 1;
        }
        q
    }
    /// The call around the cursor has another number of arguments than the `n` that its fn has, without `self` of a
    /// method.
    #[cold]
    pub(crate) fn arity(&mut self, n: u32) -> ! {
        self.miscalled(self.call_open(), n)
    }
    #[cold]
    pub(crate) fn miscalled(&mut self, open: u32, n: u32) -> ! {
        let (mut given, mut q, close) = (0, open + 1, open + self.g.tok(open).payload());
        while q < close {
            given += 1;
            // The commas between the bars of a closure do not count.
            if self.g.tok(q) == kw(s::MOVE) {
                q += 1;
            }
            if self.g.tok(q) == k::OR {
                q = (q + 1..close).find(|q| self.g.tok(*q) == k::OR).unwrap_or(q);
            }
            q = self.comma(q, close) + 1;
        }
        let name = self.callee_from(self.before(open));
        let what = if self.g.tok(self.before(name)) == k::DOT {
            "method"
        } else {
            self.kind_called(name, open)
        };
        let count = |n: u32| {
            if n == 1 {
                "1 argument".to_string()
            } else {
                format!("{n} arguments")
            }
        };
        let msg = format!(
            "this {what} takes {} but {} {} supplied",
            count(n),
            count(given),
            if given == 1 { "was" } else { "were" }
        );
        let of_value = self.g.tok(open - 1).kind() != k::IDENT || self.g.tok(name - 1) != k::DOT && self.is_local(name);
        let e = CompileError::new(name, msg).with_code(if of_value { 57 } else { 61 });
        self.with_arguments(e, open).raise()
    }
    /// The last name of what is called before the cursor, and where its path begins.
    #[cold]
    pub(crate) fn called(&self) -> (u32, u32) {
        let g = self.g;
        let close = (self.p - 1..self.p + 2).find(|q| g.tok(*q).kind() == k::RP).unwrap_or(self.p);
        let end = self.before(crate::attr::open_of(g, close));
        let start = self.callee_from(end);
        let mut last = end;
        while last > start && g.tok(last).kind() != k::IDENT
            || g.tok(last + 1) != k::PATH && last != end && last > start
        {
            last -= 1;
        }
        (g.tok(last).payload(), start)
    }
    /// Is the name at `q` that of a variable?
    #[cold]
    pub(super) fn is_local(&self, q: u32) -> bool {
        self.g.tok(q + 1) != k::PATH
            && self.g.tok(q).kind() == k::IDENT
            && self.scope.get(self.g.tok(q).payload() as usize).is_some_and(|v| *v != 0)
    }
    /// What the path from `start` to the `(` at `open` names: "struct", "enum variant" or "function".
    #[cold]
    fn kind_called(&self, start: u32, open: u32) -> &'static str {
        let g = self.g;
        if g.tok(open - 1).kind() != k::IDENT {
            return "function";
        }
        let name = g.tok(open - 1).payload();
        if start + 1 != open {
            let variant = g
                .all(&g.variants)
                .any(|i| g.variants[i].name == name && g.variants[i].kind == Form::Tuple);
            return if variant && g.name(name).starts_with(char::is_uppercase) {
                "enum variant"
            } else {
                "function"
            };
        }
        match dk(self.scoped(self.module, name, 1)) {
            d::CTOR => "struct",
            d::VARIANT => "enum variant",
            _ => "function",
        }
    }
    /// Where the path begins that ends at `q`.
    fn callee_from(&self, mut q: u32) -> u32 {
        loop {
            if matches!(self.g.tok(q), k::GT | k::SHR) {
                let mut deep = 0i32;
                let mut p = q;
                loop {
                    match self.g.tok(p).kind() {
                        k::GT => deep += 1,
                        k::SHR => deep += 2,
                        k::LT => deep -= 1,
                        k::SHL => deep -= 2,
                        k::SEMI | k::EOF | k::LC | k::RC => return q,
                        _ => {}
                    }
                    if deep <= 0 {
                        break;
                    }
                    p -= 1;
                }
                q = p;
            }
            if self.g.tok(self.before(q)) != k::PATH || self.g.tok(q - 1) == k::EOF {
                return q;
            }
            let end = self.before(self.before(q));
            if !matches!(self.g.tok(end).kind(), k::IDENT | k::KW | k::GT | k::SHR) {
                return q;
            }
            q = end;
        }
    }
    /// If `fun` has a `#[rustc_splat]`, its arguments from `skip` on. Which parameter is next.
    #[cold]
    #[inline(never)]
    fn splat_args(&mut self, fun: &Func, skip: u32, gv: u32, h: usize) -> u32 {
        let n = self.g.splat(fun, false);
        if n == NONE {
            return skip;
        }
        let lp = self.p - 1;
        for i in skip..fun.params.len() {
            if i == n {
                self.splat(fun, i, gv, h, lp + self.g.tok(lp).payload());
                continue;
            }
            if self.t() == k::HASH {
                self.elem();
            }
            if self.t() == k::RP {
                self.arity(fun.params_behind(skip));
            }
            let pt = self.g.list(fun.params)[i as usize];
            let pt = if fun.np != 0 { self.inst(pt, gv) } else { pt };
            self.arg(pt, h);
            if !self.eat(k::COMMA) && self.t() != k::RP {
                self.err("expected `,` or `)`");
            }
        }
        fun.params.len()
    }
    /// Those arguments that are for parameter `i` of `fun`, `#[rustc_splat]`: a tuple of all that the others leave.
    #[cold]
    #[inline(never)]
    pub(super) fn splat(&mut self, fun: &Func, i: u32, gv: u32, h: usize, close: u32) {
        let pt = self.g.list(fun.params)[i as usize];
        let pt = if fun.np != 0 { self.inst(pt, gv) } else { pt };
        let is = self.sh(pt);
        if mods(is) != 0
            || is.is_prim() && is != t::UNIT
            || !is.is_local()
                && matches!(self.g.itself(is), Some(Tk::App(..) | Tk::Struct(_) | Tk::Enum(_) | Tk::Array(..)))
        {
            fail(
                fun.sig,
                format!(
                    "cannot use `rustc_splat` attribute; the splatted argument type must be a tuple or unit, not a {}",
                    self.tn(is)
                ),
            );
        }
        let (mut at, mut q) = (vec![], self.p);
        while q < close {
            q = self.comma(q, close);
            at.push(q);
            if q < close {
                q += 1;
            }
        }
        let rest = (fun.params.len() - 1 - i) as usize;
        if at.len() < rest {
            self.call_err(format!("this function takes at least {} arguments", fun.params.len() - 1));
        }
        let end = if rest == 0 {
            close
        } else if at.len() == rest {
            self.p
        } else {
            at[at.len() - rest - 1]
        };
        let w = if self.is_var(pt) { self.hint(pt, h) } else { pt };
        let e = self.paren_to(end, true, w, ND);
        self.p = end;
        if rest != 0 && at.len() > rest {
            self.p += 1;
        }
        let e = self.coerce(e, pt);
        let e = self.rv(e);
        if self.cls(e.ty()) == Cls::Agg {
            let d = self.memlocal(e.ty());
            self.put(d, e);
            self.push_mem(d.p, e.ty());
        } else {
            self.push_arg(e);
        }
    }
    /// May a value of type `t` have no size?
    pub(super) fn sizeless(&mut self, t: Ty) -> bool {
        self.unsized_(t) || self.may_open(t) && self.lacks_size(t)
    }
    /// Queues an argument of a type that may have no size: the place is passed, not a copy.
    #[cold]
    #[inline(never)]
    pub(super) fn push_unsized(&mut self, e: E, pt: Ty) {
        if self.incl {
            self.err("unsupported: a value without a size in a closure");
        }
        match e.v() {
            L(p, o) => {
                self.moved(p, o, pt);
                let p = self.addr(p, o);
                self.push_mem(p, pt);
            }
            F(p, _) => {
                let (at, t, q) = self.d.held;
                if q == p && self.dr {
                    self.note_field(at, t, drops::CONTENT, pt, (p, 0));
                }
                self.moved(p, 0, pt);
                let (v, t) = (self.addr_of(e), self.ptr_to(pt, MUTREF));
                if self.wide {
                    self.b.open.get_mut().push(pt);
                }
                self.push_arg(E::new(t, v));
            }
            _ => self.err("unsupported: a value without a size that is not in a place"),
        }
    }
    /// What the type `want`, expected of the result `ret` of a call of fn `f`, says about its arguments: rustc's
    /// `expected_inputs_for_expected_output`. An argument is coerced to the type expected of it if that has a size, and
    /// then its parameter has this type. So type arguments that occur in one are known before the arguments are read.
    /// If not, it is only a hint for the argument itself, see `hint`.
    pub(super) fn expect(&mut self, f: FnId, gv: u32, ret: Ty, want: Ty, skip: u32) {
        let (r, w) = (self.sh(ret), self.sh(want));
        if !r.is_local() || r == w || w == t::NEVER || self.is_var(w) || self.unsized_(w) {
            return;
        }
        // Perhaps only the type of the left operand.
        if self.is_var(r) {
            if w.is_prim() {
                self.hints.push((r, w));
            } else {
                self.expect_var(f, gv, r, w, skip);
            }
            return;
        }
        self.expect_in(f, gv, r, w, skip);
    }
    #[inline(never)]
    fn expect_in(&mut self, f: FnId, gv: u32, r: Ty, w: Ty, skip: u32) {
        for (r, w) in self.vars_in(r, w) {
            self.expect_var(f, gv, r, w, skip);
        }
    }
    /// The same for the call of a value with parameters `ps`.
    #[inline(never)]
    pub(crate) fn expect_val(&mut self, ps: &[Ty], ret: Ty, want: Ty) {
        let (r, w) = (self.sh(ret), self.sh(want));
        if !r.is_local() || w == t::NEVER || self.unsized_(w) {
            return;
        }
        for (r, w) in self.vars_in(r, w) {
            let item = matches!(self.lk_any(w), Lt::FnDef(..));
            if !self.unsized_(w) && ps.iter().any(|p| if self.sh(*p) == r { !item } else { self.occurs(r, *p) }) {
                self.hinted += 1;
                self.unify(r, w);
            } else {
                self.hints.push((r, w));
            }
        }
    }
    /// The type variables in `r`, and what is in their places in `w`; nothing if the two do not fit.
    fn vars_in(&mut self, r: Ty, w: Ty) -> Vec<(Ty, Ty)> {
        let (mut l, mut found) = (vec![(r, w)], vec![]);
        while let Some((r, w)) = l.pop() {
            let (r, w) = (self.sh(r), self.sh(w));
            if r == w || self.is_var(w) {
                continue;
            }
            if self.is_var(r) {
                match found.iter().find(|x: &&(Ty, Ty)| x.0 == r) {
                    None => found.push((r, w)),
                    Some(x) if x.1 == w => {}
                    _ => return vec![],
                }
                continue;
            }
            if mods(r) != 0 || mods(w) != 0 {
                if mods(r) == 0 || mods(w) == 0 {
                    return vec![];
                }
                let ((a, r), (b, w)) = (self.der(r), self.der(w));
                if a != b {
                    return vec![];
                }
                l.push((r, w));
                continue;
            }
            let (a, b, n) = match (self.lk_any(r), self.lk_any(w)) {
                (Lt::App(d, a), Lt::App(e, b)) if d == e => (a, b, a.len()),
                (Lt::Tuple(a), Lt::Tuple(b)) if a.len() == b.len() => (a, b, a.len()),
                (Lt::Array(x, _), Lt::Array(y, _))
                | (Lt::Slice(x), Lt::Slice(y))
                | (Lt::FnPtr(x, _), Lt::FnPtr(y, _)) => {
                    l.push((x, y));
                    continue;
                }
                (Lt::Dyn(d, x, _), Lt::Dyn(e, y, _)) if d == e => {
                    l.push((x, y));
                    continue;
                }
                (Lt::Opq(d, x), Lt::Opq(e, y)) if d == e => {
                    l.push((x, y));
                    continue;
                }
                (Lt::IntVar | Lt::FloatVar, _) | (_, Lt::IntVar | Lt::FloatVar) => continue,
                _ => return vec![],
            };
            for i in 0..n {
                l.push((self.telem(a, i), self.telem(b, i)));
            }
        }
        found
    }
    fn expect_var(&mut self, f: FnId, gv: u32, r: Ty, w: Ty, skip: u32) {
        let fun = &self.g.fns[f];
        let mut hint = false;
        for i in skip..fun.params.len() {
            let t = self.g.list(fun.params)[i as usize];
            let whole = t.is_param();
            if whole {
                if self.sh(self.ltl[(gv + t.param_number()) as usize]) != r {
                    continue;
                }
            } else if !self.g.hasp(t) || {
                let t = self.inst(t, gv);
                !self.occurs(r, t)
            } {
                continue;
            }
            // The type of a fn item or closure is known from the place where it is expected, nothing is coerced to it.
            if whole && (self.unsized_(w) || matches!(self.lk_any(w), Lt::FnDef(..))) {
                hint = true;
                continue;
            }
            // rustc complains here; but `want` may come from the left side of a comparison, of which it says nothing.
            if self.unsized_(w)
                && !(0..fun.np as u32)
                    .any(|i| self.sh(self.ltl[(gv + i) as usize]) == r && i < 64 && self.relaxed_of(f) >> i & 1 != 0)
            {
                return;
            }
            self.hinted += 1;
            self.unify(r, w);
            return;
        }
        // Only what a closure gives may tell it: that counts for a cast to `_` there.
        if hint || fun.nb != 0 {
            self.hints.push((r, w));
        }
    }
    /// What is expected of an argument for a parameter of open type `pt`: found behind `h` in `hints`.
    #[inline]
    pub(super) fn hint(&self, pt: Ty, h: usize) -> Ty {
        if self.hints.len() == h {
            return Ty::NONE;
        }
        let t = self.sh(pt);
        self.hints[h..].iter().find(|x| self.sh(x.0) == t).map_or(Ty::NONE, |x| x.1)
    }
    /// Queues an argument passed by address, or a value of open type living at `p`.
    pub(super) fn push_mem(&mut self, p: Ref, ty: Ty) {
        if self.dr {
            self.part(ty, p, 0);
        }
        let t = if self.regs(ty) { ARGT | self.sh(ty).bits() } else { NONE };
        self.args.push((p, t));
    }
    pub(super) fn push_arg(&mut self, mut e: E) {
        if let L(p, o) | M(p, o) = e.v() {
            if self.is_open_ptr(e.ty()) {
                let p = self.addr(p, o);
                return self.push_mem(p, e.ty());
            }
        }
        // Operands on a wasm stack have a type, which a constant alone does not tell.
        if self.g.pw == 4 {
            if let S(a) = e.v() {
                if matches!(rk(a), IMM | BIG) {
                    let a = self.raw(op::CAST, Mode::NONE, e.ty(), a, e.ty().bits());
                    e.set_v(S(a));
                }
            }
        }
        let t0 = self.pos();
        match e.v() {
            S(a) => self.args.push((a, t0)),
            F(a, b) => {
                self.args.push((a, t0));
                self.args.push((b, t0));
            }
            _ => {}
        }
    }
    /// Parses `(args)` and emits the call. `base` marks where this call's queued arguments start.
    /// `gv`: the callee's type arguments in `ltl`, if it is generic.
    pub(super) fn call(&mut self, f: FnId, base: usize, skip: u32, dst: Dst, gv: u32, want: Ty) -> E {
        if !self.tl_on {
            return self.call0(f, base, skip, dst, gv, want);
        }
        let e = self.call0(f, base, skip, dst, gv, want);
        self.tl_ends(e.ty());
        e
    }
    fn call0(&mut self, f: FnId, base: usize, skip: u32, dst: Dst, gv: u32, want: Ty) -> E {
        let g = self.g;
        if f < g.base.fns {
            self.leads(f);
        }
        let fun = &g.fns[f];
        let st = self.st;
        let ret = if fun.np != 0 || fun.opaques.is_some() {
            self.inst(fun.ret, gv)
        } else {
            fun.ret
        };
        if self.telling {
            self.results.push((self.p + self.t().payload(), ret));
            self.note_origins(f, gv);
            self.note_taken(f, skip, gv);
        }
        let ns = std::mem::replace(&mut self.nostruct, false);
        self.counted = (self.p, fun.params_behind(skip) | (fun.vari as u32) << 31);
        let gt = |t: u32| matches!(t, k::GT | k::SHR);
        let said = if self.tl_on
            && (gt(g.tok(self.p - 1))
                || g.tok(self.p - 2) == k::PATH && (gt(g.tok(self.p - 3)) || g.tok(self.p - 3) == kw(s::SELFTY)))
        {
            self.tl_said()
        } else {
            0
        };
        self.p += 1;
        // The receiver is an argument that was read already.
        let given = self.tl.given.len();
        if self.tl_on {
            for _ in 0..skip {
                self.tl.given.push(self.tl.here());
            }
            self.tl.flush();
        }
        let at = if skip != 0 && self.tl_on && self.tl.val != NONE {
            self.tl.val_tk
        } else {
            st
        };
        let h = self.hints.len();
        let want = if skip == 0 {
            want
        } else {
            std::mem::replace(&mut self.mwant, Ty::NONE)
        };
        if want != Ty::NONE && fun.np != 0 && skip < fun.params.len() {
            self.expect(f, gv, ret, want, skip);
        }
        // What the trait asks may tell the types of parameters, which arguments are then coerced to.
        let mut obliged = skip < fun.params.len()
            && !fun.home.is_own()
            && fun
                .of_trait()
                .is_some_and(|t| (1..g.traits[t].np).any(|i| self.is_var(self.ltl[(gv + i) as usize])))
            && !(fun.nb != 0 && self.has_clo());
        let own = self.pending.len();
        if obliged {
            self.oblige_call(f, gv);
        }
        // They may wait for another variable than the one that an argument gives.
        let mut early = obliged && self.pending.len() > own;
        let from = if g.feat(crate::mac::SPLAT) {
            self.counted.0 = 0;
            self.splat_args(fun, skip, gv, h)
        } else {
            skip
        };
        for i in from..fun.params.len() {
            if self.t() == k::HASH {
                self.elem();
            }
            if fun.nb != 0 && (self.has_clo() || self.holds_clo()) {
                self.clo_args(f, i, gv, h);
                obliged = true;
                break;
            }
            if self.t() == k::RP {
                self.arity(fun.params_behind(skip));
            }
            let mut pt = self.g.list(fun.params)[i as usize];
            if fun.np != 0 {
                pt = self.inst(pt, gv);
            }
            // An argument that has an expected type is made that, whatever the bounds say.
            if early && self.hint(pt, h) == Ty::NONE {
                self.rewatch();
                self.poll(false);
            }
            if fun.nb != 0 && !obliged && pt.is_local() && mods(pt) != 0 && self.is_var(self.der(pt).1) {
                obliged = self.arg_ref(f, gv, pt, h);
                early |= obliged;
            } else {
                if fun.nb != 0 || fun.derived() {
                    self.tl.callee = Some((f, gv));
                }
                self.arg(pt, h);
            }
            if self.tl_on {
                self.tl.arg();
            }
            if !self.eat(k::COMMA) && self.t() != k::RP {
                self.err("expected `,` or `)`");
            }
        }
        if self.t() == k::HASH {
            self.elem();
        }
        let rest = if fun.vari { self.c_rest() } else { vec![] };
        if !self.eat(k::RP) {
            self.arity(fun.params_behind(skip));
        }
        // Where such a fn is declared nobody asks for it.
        if fun.cabi && !fun.has_body() && self.unsized_(ret) {
            self.no_size(ret, st);
        }
        self.nostruct = ns;
        self.hints.truncate(h);
        if early {
            self.rewatch();
        }
        if fun.vari {
            self.tl.given.truncate(given);
            // Goes with the call like type arguments.
            let mut ret = ret;
            if fun.np != 0 || fun.nb != 0 {
                if !obliged {
                    self.oblige_call(f, gv);
                }
                if !self.pending.is_empty() {
                    self.poll(false);
                }
                self.learn(ret);
                ret = self.sh(ret);
            }
            let a = self.b.gargs.len() as u32;
            for i in 0..fun.np as u32 {
                let v = self.ltl[(gv + i) as usize];
                self.b.gargs.push(v);
            }
            self.b.gargs.extend(&rest);
            self.b.gcalls.push((f.into(), a, fun.np as u32 + rest.len() as u32));
            if fun.unsaf && !self.uns {
                self.unsafe_call(f, fun, gv);
            }
            if self.kctx && !fun.konst && !self.past() {
                self.non_const(fun);
            }
            self.c_open(fun);
            let fat = self.c_fats(fun, base, ret, gv);
            return self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), ret, base, dst, CCALL | 1 | fat);
        }
        self.st = st;
        if self.tl_on {
            self.tl_called(Some(f), gv, given, at, ret, said);
        }
        self.call_fin(f, fun, ret, obliged, base, dst, gv, want)
    }
    /// The arguments behind the parameters of a variadic fn; their types.
    #[cold]
    #[inline(never)]
    pub(crate) fn c_rest(&mut self) -> Vec<Ty> {
        let mut l = vec![];
        while self.t() != k::RP {
            if self.t() == k::HASH {
                self.elem();
                if self.t() == k::RP {
                    break;
                }
            }
            let at = self.p;
            let e = self.expr(Ty::NONE, ND);
            let mut e = self.rv(e);
            let t = self.sh(e.ty());
            if t == t::NEVER {
                e = E::new(t::I32, S(self.imm(0)));
            }
            let to = |a: &str, b: &str| fail(at, format!("can't pass `{a}` to a variadic function: cast to `{b}`"));
            let n = self.tn(t);
            match n.as_str() {
                "f32" => to(&n, "c_double"),
                "bool" | "i8" | "i16" => to(&n, "c_int"),
                "u8" | "u16" => to(&n, "c_uint"),
                _ => {}
            }
            if self.is_var(t) && !matches!(self.lk(t), Lt::IntVar | Lt::FloatVar) {
                fail(at, "type annotations needed");
            }
            // What has no size is not passed.
            if self.cls(t) == Cls::Unit {
                if !self.eat(k::COMMA) && self.t() != k::RP {
                    self.err("expected `,` or `)`");
                }
                continue;
            }
            if let Lt::FnDef(..) = self.lk_any(t) {
                fail(at, "can't pass a function item to a variadic function");
            }
            if t != t::NEVER
                && !self.is_param(t)
                && (self.is_open(t) && !matches!(self.lk(t), Lt::IntVar | Lt::FloatVar)
                    || self.cls(t) != Cls::Scalar
                        && !(self.conc(t) && {
                            let k = self.g.layout(self.g.c_inner(t)).kind;
                            k != 0 && k & FL == 0
                                || self.cls(t) == Cls::Agg && self.g.target.arch != crate::target::Arch::Wasm32
                        }))
            {
                fail(at, format!("unsupported: `{}` as a variadic argument", n));
            }
            l.push(e.ty());
            if self.cls(e.ty()) == Cls::Agg {
                let d = self.memlocal(e.ty());
                self.put(d, e);
                self.push_mem(d.p, e.ty());
            } else {
                self.push_arg(e);
            }
            if !self.eat(k::COMMA) && self.t() != k::RP {
                self.err("expected `,` or `)`");
            }
        }
        // On wasm they are passed in memory.
        if self.g.target.arch == crate::target::Arch::Wasm32 {
            let t = self.mkarr(t::I64, Len::of(l.len().max(1) as u32));
            let d = self.memlocal(t);
            self.args.push((d.p, NONE));
        }
        l
    }
    /// Calls `f` with the arguments queued from `base` on.
    pub(super) fn call_end(&mut self, f: FnId, base: usize, dst: Dst, gv: u32, want: Ty) -> E {
        let g = self.g;
        let fun = &g.fns[f];
        let ret = if fun.np != 0 || fun.opaques.is_some() {
            self.inst(fun.ret, gv)
        } else {
            fun.ret
        };
        self.call_fin(f, fun, ret, false, base, dst, gv, want)
    }
    #[inline(always)]
    fn call_fin(
        &mut self,
        f: FnId,
        fun: &Func,
        mut ret: Ty,
        obliged: bool,
        base: usize,
        dst: Dst,
        gv: u32,
        want: Ty,
    ) -> E {
        if self.kctx && (!fun.konst || !fun.home.is_own() || self.g.feat(crate::mac::CONSTT)) && !self.of_lib() {
            self.const_call(fun, gv);
        }
        if self.kctx
            && fun.konst
            && fun.home.is_own()
            && fun.inl & crate::collect::NEWFN != 0
            && f < self.g.base.fns
            && !self.of_lib()
        {
            self.const_stable(f);
        }
        if self.kctx && fun.konst && f >= self.g.base.fns && self.g.feat(crate::mac::STAGED) && !self.of_lib() {
            self.const_exposed(f);
        }
        // The expected type is only a hint, so it comes last, for results nothing else determines.
        if fun.np != 0 {
            let mut obliged = obliged;
            // No fn returns the `dyn D` that a `&dyn D` around the call asks for.
            if want != Ty::NONE && self.is_var(ret) && !self.is_var(want) && !self.unsized_(want) {
                // The bounds come before it: `T: A<u8>` of the fn around, though an impl of `A<u16>` for every type
                // would fit.
                if self.tells(fun) {
                    if !obliged {
                        self.oblige_call(f, gv);
                        obliged = true;
                    }
                    self.rewatch();
                    self.poll(false);
                }
                if self.is_var(ret) {
                    self.hinted += 1;
                    self.unify(ret, want);
                }
            }
            if !fun.home.is_own() || fun.nb != 0 {
                if !obliged {
                    self.oblige_call(f, gv);
                }
                if !self.pending.is_empty() {
                    self.poll(false);
                    self.learn(ret);
                }
            } else if ret.is_local() && !self.pending.is_empty() {
                self.learn(ret);
            }
            ret = self.sh(ret);
        } else if fun.nb != 0 {
            self.oblige_call(f, gv);
        }
        if fun.unsaf && !self.uns {
            self.unsafe_call(f, fun, gv);
        }
        if let Some(l) = &mut self.lnt {
            l.call(self.g, f, self.p - 1);
            self.advise_call(f.into(), fun, gv);
        }
        if fun.inl & crate::inline::LOOK != 0 {
            self.looked(fun, base, gv);
        }
        if (f) < NBF.into()
            || fun.home.as_trait() == Some(DROP)
                && !(if self.g.in_core(self.module) {
                    self.trown == Some(DROP)
                } else {
                    self.of_lib()
                })
            || fun.home.as_trait() == Some(CLONE) && self.g.traits[CLONE].f0 == f
        {
            if fun.home.as_trait() == Some(DROP) {
                self.explicit_drop();
            }
            return self.clone_(base, ret, dst);
        }
        if fun.intr != 0 {
            if let Some(e) = self.intrinsic(fun, ret, base, gv) {
                return if fun.intr == intr::TRANSMUTE && (self.ub || self.cmode) {
                    self.enum_ok(e, ND, gv)
                } else {
                    e
                };
            }
            if !fun.has_body() && !self.has_simd(fun) {
                return self.no_body(fun, ret, base);
            }
        }
        let target = if fun.np == 0 {
            f.bits()
        } else {
            let a = self.b.gargs.len() as u32;
            for i in 0..fun.np as u32 {
                let v = self.ltl[(gv + i) as usize];
                self.b.gargs.push(v);
            }
            self.b.gcalls.push((f.into(), a, fun.np as u32));
            GENF | (self.b.gcalls.len() as u32 - 1)
        };
        let how = if fun.cabi {
            self.g.no_custom(fun, self.p - 1);
            CCALL | self.c_open(fun) as u32 | self.c_fats(fun, base, ret, gv)
        } else if fun.intr == intr::OTHER && self.g.in_vectors(fun) {
            SIMDC | self.level()
        } else {
            0
        };
        // Which fn of a trait it is may only be known later.
        let track = self.g.loud && (fun.track || fun.home.as_trait().is_some());
        let e = self.emit_call(target, ret, base, dst, how);
        if track {
            let i = self.last_call;
            self.tell_at(i, if fun.track { pn::CALL } else { pn::MAY });
        }
        // A program can declare one without its two types.
        if fun.intr == intr::TRANSMUTE && fun.np > 1 && (self.ub || self.cmode) {
            return self.enum_ok(e, dst, gv);
        }
        e
    }
    /// Gets a call of the C fn `fun` ready, for which a pointer of two words is a struct. Returns 2 if the result is
    /// one.
    #[inline(never)]
    pub(crate) fn is_win(&self, t: Ty) -> bool {
        if let Lt::FnPtr(l, _) = self.lk_any(t) {
            self.g.win_abi(marks(&self.elems(l)).1 as usize)
        } else {
            false
        }
    }
    /// An error if the program gets to this fn: there is a vector in what goes to or from C for which it does not have
    /// the feature.
    pub(crate) fn c_vectors(&self, l: &[Ty], ret: Ty, tok: u32, call: bool) {
        let g = self.g;
        let near =
            |t: &Ty| mods(*t) == 0 && !t.is_prim() && !t.is_local() && matches!(g.itself(*t), Some(Tk::Struct(_)));
        if g.target.arch != crate::target::Arch::X64
            || !(near(&ret) || l.iter().any(near))
            || self.cur.is_none()
            || g.fns[self.cur.unwrap()].np != 0
            || g.in_lib(self.module)
        {
            return;
        }
        let Some((t, n)) = crate::cabi::lacking(g, l, ret, self.cur.unwrap()) else {
            return;
        };
        let msg = format!(
            "this function {} requires the `{n}` target feature, which is not enabled{}: `{}` is passed \
            in a vector register",
            if call { "call" } else { "definition" },
            if call { " in the caller" } else { "" },
            g.tyname(t)
        );
        let mut e = CompileError::new(tok, msg);
        g.blame(&mut e);
        g.unsure.lock().unwrap().push((CodeRef::of_fn(self.cur.unwrap()), e));
    }
    fn c_fats(&mut self, fun: &Func, base: usize, ret: Ty, gv: u32) -> u32 {
        let l = self.g.list(fun.params);
        if !fun.win && (!ret.is_prim() || l.iter().any(|t| !t.is_prim())) {
            self.c_vectors(l, ret, self.p - 1, true);
        }
        if l.iter().any(|t| *t >= t::STR) {
            let l: Vec<Ty> = l
                .iter()
                .map(|t| {
                    let t = if fun.np != 0 { self.inst(*t, gv) } else { *t };
                    self.sh(t)
                })
                .collect();
            // What a method of a trait object is called with is looked at where that is known.
            let me = fun.has_self && fun.of_trait().is_some() && mods(l[0]) != 0 && {
                let i = self.der(l[0]).1;
                matches!(self.lk_any(i), Lt::Dyn(..))
            };
            self.fat_args(&l, base, me);
        }
        (mods(self.sh(ret)) != 0 && self.is_fat(ret)) as u32 * 2
    }
    /// The arguments queued from `base` on are for parameters of the types `l` of a C fn: pairs go to memory. `me`: but
    /// the first.
    pub(crate) fn fat_args(&mut self, l: &[Ty], base: usize, me: bool) {
        if !l.iter().skip(me as usize).any(|t| self.cls(*t) == Cls::Fat) {
            return;
        }
        if self.due() != 0 {
            self.take_args(base);
        }
        let old = self.args.split_off(base);
        let mut it = old.into_iter();
        for (i, t) in l.iter().enumerate() {
            match self.cls(*t) {
                Cls::Unit => {}
                Cls::Fat if i != 0 || !me => {
                    let (a, b) = (it.next().unwrap(), it.next().unwrap());
                    self.hz(a.0, a.1);
                    self.hz(b.0, b.1);
                    let d = self.memlocal(*t);
                    self.store(t::USIZE, d.p, d.off, a.0);
                    self.store(t::USIZE, d.p, d.off + self.g.pw, b.0);
                    self.args.push((d.p, NONE));
                }
                Cls::Fat => self.args.extend(it.by_ref().take(2)),
                _ => self.args.extend(it.next()),
            }
        }
        self.args.extend(it);
    }
    /// Emits a call with the arguments queued from `base` on. `any`: in the form that leaves register classes open.
    #[inline(always)]
    /// `how`: 1 if the types have to go along, 2 if a fat result is in memory, `CCALL`, `CHOICE`.
    pub(super) fn emit_call(&mut self, target: u32, ret: Ty, base: usize, dst: Dst, how: u32) -> E {
        if self.due() != 0 {
            self.take_args(base);
        }
        let c = if how & 2 != 0 { Cls::Agg } else { self.cls(ret) };
        let gret = c == Cls::Agg && self.regs(ret);
        let typed = how & 1 != 0 || gret || self.args[base..].iter().any(|a| a.1 >= ARGT && a.1 != NONE);
        let (mut sret, mut res) = (NOREF, Done);
        if gret {
            let d = self.memlocal(ret);
            sret = d.p;
            res = M(d.p, 0);
            self.u(sret);
        } else if how & 2 != 0 {
            let d = self.memlocal(ret);
            sret = d.p;
            res = L(d.p, 0);
            self.u(sret);
        } else if c == Cls::Agg {
            if dst.p != NOREF {
                sret = self.addr(dst.p, dst.off);
            } else {
                let d = self.memlocal(ret);
                sret = d.p;
                res = M(d.p, 0);
            }
            self.u(sret);
        }
        let x = self.b.extra.len() as u32;
        let n = self.args.len() - base;
        self.b
            .extra
            .extend([n as u32 | how & (CCALL | CHOICE | SIMDC | 15 << LEVEL) | if gret { GRET } else { 0 }, sret]);
        for i in 0..n {
            let (a, t0) = self.args[base + i];
            if t0 < ARGT {
                self.hz(a, t0);
            }
            if i < 8 && rk(a) == TMP && !typed {
                let e = &mut self.b.insts[ri(a)];
                if e.uses == 0 && e.goes() == Goes::Open {
                    e.set_goes(Goes::Arg(i as u32));
                }
            }
            self.u(a);
            self.b.extra.push(a);
        }
        if typed {
            for i in 0..n {
                let t = self.args[base + i].1;
                self.b.extra.push(if t < ARGT || t == NONE { NONE } else { t & !ARGT });
            }
        }
        self.args.truncate(base);
        self.b.max_args = self.b.max_args.max((if typed { 2 * n } else { n }) as u32);
        if self.g.lines {
            let i = self.pos();
            let q = match std::mem::take(&mut self.ln) {
                0 => self.st,
                q => q,
            };
            let q = self.parens(q);
            self.line(q, i);
        }
        let r = self.raw(if typed { op::CALLG } else { op::CALL }, Mode::NONE, ret, target, x);
        self.b.ncalls += 1;
        self.last_call = r;
        self.last_side = self.pos();
        // Nothing comes back, so what follows is no panic, only a trap: else each such call would lead to all that
        // panics need.
        if ret == t::NEVER {
            self.raw(op::TRAP, Mode::NONE, t::UNIT, 0, 1);
            (self.dead, self.div) = (true, true);
            return Self::never();
        }
        let v = match c {
            Cls::Unit => Unit,
            Cls::Scalar => S(r),
            Cls::Fat => F(r, self.raw(op::RET2, Mode::NONE, t::USIZE, r, 0)),
            Cls::Agg => res,
        };
        E::new(ret, v)
    }
    #[cold]
    pub(super) fn flat(&self, t: Ty) -> bool {
        let t = self.norm(t, false);
        !t.is_local() && !self.g.hasp(t) && !self.g.hasc(t) && self.g.flat(t)
    }
    /// Calls `clone`, or copies the bits where that is all it does.
    #[inline(never)]
    pub(super) fn clone_(&mut self, base: usize, ty: Ty, dst: Dst) -> E {
        if self.g.hc.peek() && !self.flat(ty) {
            self.b.gcalls.push((FCLONE.into(), self.b.gargs.len() as u32, 1));
            self.b.gargs.push(ty);
            return self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), ty, base, dst, 0);
        }
        let (p, t0) = self.args[base];
        self.args.truncate(base);
        self.hz(p, t0);
        let e = self.pre0::<false>(E::new(ty, L(p, 0)));
        if let M(..) = e.v() {
            let d = self.memlocal(ty);
            self.put(d, e);
            if self.incl {
                self.peek_at(None);
            }
            return E::new(ty, M(d.p, 0));
        }
        if self.incl {
            self.peek_at(None);
        }
        e
    }
    /// Is this behind something that never ends, so that rustc does not look either? What is in `if false` it does look
    /// at.
    pub(crate) fn past(&self) -> bool {
        self.dead && self.div
    }
    /// Is this body one of the library, or of another crate, which has been checked? Where the library does in
    /// constants what others may not, it says `rustc_do_not_const_check`.
    pub(super) fn of_lib(&self) -> bool {
        self.module < self.g.root.peek() || self.g.in_core(self.module) || crate::inside()
    }
    /// May a constant call `fun`? One of a trait if the impl is `const`, which may show only when it runs. It may call
    /// anything behind a `return`.
    #[cold]
    pub(super) fn const_call(&mut self, fun: &Func, gv: u32) {
        let g = self.g;
        if self.past() {
            return;
        }
        if matches!(fun.intr, intr::TYPE_NAME | intr::VARIANTS) {
            return;
        } // `rustc_comptime`
        if !fun.konst {
            if fun.home.is_impl() && g.in_core(fun.module) && self.ctraits() {
                return;
            }
            self.non_const(fun);
        }
        if g.feat(crate::mac::CONSTT) {
            self.ccall(fun, gv);
        }
        let Some(tr) = fun.of_trait() else { return };
        if !self.ctraits() && g.in_core(fun.module) {
            self.non_const(fun);
        }
        let np = g.traits[tr].np;
        let l = self.ltl[gv as usize..(gv + np) as usize].to_vec();
        let args = if np == 1 { l[0] } else { self.tuple(&l) };
        if self.plain_impl(tr, args) {
            self.non_const(fun);
        }
    }
    /// Rejects a call in a constant of the library's fn `f` if that is `const` only with a feature.
    #[cold]
    #[inline(never)]
    fn const_stable(&self, f: FnId) {
        if self.past()
            || !self.asked_once(f.bits(), NEWCONST, || crate::collect::const_unstable(self.g, f, self.p))
            || !crate::collect::by_hand(self.g, self.p - 1)
        {
            return;
        }
        fail(self.p - 1, format!("`{}` is not yet stable as a const fn", self.g.name(self.g.fns[f].name)));
    }
    /// In a crate that has `staged_api`: rejects a call of fn `f`, which is `const` only with a feature, in one that
    /// says of itself that it is so without. That this crate has the feature does not help those who call that one.
    #[cold]
    #[inline(never)]
    fn const_exposed(&self, f: FnId) {
        let Some(caller) = self.cur.filter(|_| !self.past()) else {
            return;
        };
        if let Some(feature) = crate::collect::exposes(self.g, caller, f) {
            fail(
                self.p - 1,
                format!(
                    "const function that might be (indirectly) exposed to stable cannot use `#[feature({feature})]`"
                ),
            );
        }
    }
    /// Is the impl of `tr` for `args` not `const`?
    fn plain_impl(&mut self, tr: TraitId, args: Ty) -> bool {
        let (old, n) = (
            std::mem::replace(&mut self.spec, true),
            (self.ltl.len(), self.lt.len(), self.env.len(), self.seenp.len()),
        );
        self.fuel = FUEL;
        let p = self.select(tr, args, 0);
        self.spec = old;
        self.ltl.truncate(n.0);
        self.cut_lt(n.1);
        self.cut_env(n.2);
        self.seenp.truncate(n.3);
        matches!(p, Pick::Impl(i, _) if !self.g.timpls[i].konst)
    }
    /// The comparison of an `a` with a `b` in a constant of a crate with const traits: do the impls allow that?
    #[cold]
    pub(crate) fn const_cmp(&mut self, tr: TraitId, a: Ty, b: Ty) {
        let g = self.g;
        let std = g.names.get(0, s::STD).ty;
        if self.past() || !g.own(self.p) || self.of_lib() || dk(std) == d::MOD && di(std) as u32 == g.core.0 {
            return;
        }
        let args = self.tuple(&[a, b]);
        if !self.cholds(self.cur.is_none(), tr.into(), args, 0) {
            let (t, n) = (self.tn(a), g.name(g.traits[tr].name));
            fail(self.sign_at(tr, self.p - 1), format!("the trait bound `{t}: const {n}` is not satisfied"));
        }
    }
    #[cold]
    fn non_const(&self, f: &Func) -> ! {
        let g = self.g;
        let (kind, of) = match f.of_trait() {
            _ if f.home.is_impl() => ("method", format!("<{} as {}>::", self.tn(f.self_ty), self.trait_of(f))),
            Some(t) => ("associated function", format!("{}::", g.name(g.traits[t].name))),
            None if f.self_ty == Ty::NONE => ("function", String::new()),
            None => (if f.has_self { "method" } else { "associated function" }, format!("{}::", self.tn(f.self_ty))),
        };
        let place = self.const_context();
        let start = crate::attr::start_of(g, self.p);
        fail(start, format!("cannot call non-const {kind} `{of}{}` in {place}", g.name(f.name)))
    }
    #[cold]
    pub(super) fn trait_of(&self, f: &Func) -> &str {
        self.g.name(self.g.traits[self.g.timpls[f.home.expect_impl()].tr].name)
    }
    /// "constants", "statics" or "constant functions"
    #[cold]
    pub(crate) fn const_context(&self) -> &'static str {
        crate::wording::const_context(self.g, self.p - 1, self.cur.is_some())
    }
    #[cold]
    pub(super) fn risky(&self, what: &str, tk: u32) {
        if self.uns || self.lnt.as_ref().is_some_and(|l| l.need()) || tk >= self.risk.0.get() {
            return;
        }
        if self.lnt.as_ref().is_some_and(|l| l.open) {
            self.g.lint.note(
                self.g,
                tk,
                crate::lint::l::unsafe_op_in_unsafe_fn,
                format!("{what} is unsafe and requires unsafe block"),
            );
            return;
        }
        self.risk.0.set(tk);
        self.risk
            .1
            .set(format!("{what} is unsafe and requires unsafe function or block"));
    }
    /// Is what has just been called a variable?
    fn calls_variable(&self) -> bool {
        let callee = self.g.tok(crate::attr::start_of(self.g, self.p));
        callee.kind() == k::IDENT && self.scope[callee.payload() as usize] != 0
    }
    #[cold]
    fn unsafe_call(&mut self, f: FnId, fun: &Func, gv: u32) {
        if self.lnt.is_some() && self.calls_variable() {
            // Its arguments are a matter of where it was named.
            let ret = self.inst(fun.ret, gv);
            self.note_risk(self.p - 1, fallen::Kind::Call, ret);
        } else if self.lnt.is_some() {
            for i in gv..gv + fun.np as u32 {
                self.note_risk(self.p - 1, fallen::Kind::Call, self.ltl[i as usize]);
            }
        }
        // `std::env::set_var` became unsafe with an edition.
        if !fun.feat
            && f < self.g.base.fns
            && self.g.edition_of(self.p - 1) < "2024"
            && crate::collect::fn_attr(self.g, f, "rustc_deprecated_safe_2024").is_some()
        {
            if let Some(l) = &self.lnt {
                if !l.need() {
                    self.safe_before(fun);
                }
            }
            return;
        }
        if !fun.feat {
            self.risky(&format!("call to unsafe function `{}`", self.g.name(fun.name)), self.p - 1);
        } else if !self.g.has_features(f, self.cur) {
            self.risky(&format!("call to function `{}` with `#[target_feature]`", self.g.name(fun.name)), self.p - 1);
        }
    }
    #[cold]
    fn explicit_drop(&self) -> ! {
        fail(self.p - 1, "explicit use of destructor method")
    }
}
