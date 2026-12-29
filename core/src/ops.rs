//! What core defines and the language uses: operators on types they are not built in for, `for` over iterators, `?`,
//! ranges as values, and derived impls. All of it is reached only from where the builtin forms would report an error.
//! Design: docs/design/core.md.
use super::*;

impl<'g> Fx<'g> {
    #[inline]
    pub(super) fn on(&self) -> bool {
        self.g.has_our_core()
    }
    /// May this text call fns of traits in constants? What a library has was checked there, with its features.
    pub(super) fn ctraits(&self) -> bool {
        !self.g.own(self.p) || self.g.feat(Feature::ConstTraitImpl)
    }
    pub(super) fn lang(&self, l: La) -> u32 {
        self.g.lang[l as usize].peek()
    }
    /// The struct or enum that is `l`, where the core is known to have it.
    pub(super) fn lang_adt(&self, l: La) -> AdtId {
        self.g.lang_adt(l)
    }
    /// The trait that is `l`, if the core has it.
    pub(super) fn lang_trait(&self, l: La) -> Option<TraitId> {
        self.g.lang_trait(l)
    }
    /// The same where it does not matter: `COPY` if there is none.
    pub(super) fn lang_tr(&self, l: La) -> TraitId {
        self.g.lang_tr(l)
    }
    /// Is this a type with builtin operators, or not known yet?
    #[inline]
    pub(super) fn prim(&self, t: Ty) -> bool {
        t.is_prim() && t != t::STR && t != t::UNIT || {
            let t = self.sh(t);
            mods(t) == 0
                && (t.is_prim() && t != t::STR && t != t::UNIT
                    || t.is_local()
                        && matches!(self.lt.at(t.local_number() as usize), Lt::Var | Lt::IntVar | Lt::FloatVar))
                || mods(t) == 0 && matches!(self.lk(t), Lt::FnPtr(_, _))
                || mods(t) != 0 && self.der(t).0 > MUTREF
        }
    }
    /// Calls fn `k` of trait `tr` with the arguments queued from `base` on; `tys`: `Self` and the first parameters of
    /// the trait.
    pub(super) fn call_tr(&mut self, tr: TraitId, k: u32, tys: &[Ty], base: usize, dst: Dst, want: Ty) -> E {
        let f = self.g.traits[tr].f0.nth(k);
        let gv = self.ltl.len() as u32;
        self.ltl.extend(tys);
        self.fresh_more(self.g.fns[f].np as u32 - tys.len() as u32);
        if tys.len() == 1 && self.g.traits[tr].np == 1 && tr != self.lang_tr(La::DEREF) {
            if let Some(f) = self.direct(f, tys[0]) {
                return self.call_end(f, base, dst, 0, want);
            }
        }
        self.call_end(f, base, dst, gv, want)
    }
    /// Queues a value.
    pub(super) fn push_val(&mut self, e: E) {
        let e = self.rv(e);
        if self.cls(e.ty()) == Cls::Agg {
            match e.v() {
                M(..) | L(..) => {
                    let e = self.temp(e);
                    if let L(p, _) = e.v() {
                        self.push_mem(p, e.ty());
                    }
                }
                _ => {
                    let d = self.memlocal(e.ty());
                    self.put(d, e);
                    self.push_mem(d.p, e.ty());
                }
            }
        } else {
            self.push_arg(e);
        }
    }
    fn push_ref(&mut self, e: E) {
        let v = self.addr_of(e);
        if self.incl {
            self.note_ref(v, REF, e.ty());
        }
        let ty = self.ptr_to(self.sh(e.ty()), REF);
        self.push_arg(E::new(ty, v));
    }
    /// Does `t` implement the lang trait by an impl or a bound on it?
    pub(super) fn has_lang(&mut self, l: La, t: Ty) -> bool {
        let Some(tr) = self.lang_trait(l).filter(|_| mods(t) == 0) else {
            return false;
        };
        if t == t::STR && l as u32 == La::INDEX as u32 {
            return true;
        }
        if let Some(a) = self.adt_of(t) {
            return self.g.first_impl(tr, self.g.adts[a].ty.bits()).is_some();
        }
        if matches!(self.lk_any(t), Lt::Opq(..)) {
            self.know(t);
        }
        if let (true, Lt::Dyn(d, ..)) = (self.dynamic(t), self.lk_any(t)) {
            self.know_dyn(t);
            // All objects have one head.
            let (g, mut l) = (self.g, self.g.impls_for(tr, self.head(t), || None));
            while let Some((_, im)) = l.next(g) {
                if matches!(g.kind(g.trargs(tr, &im.args)[0]), Tk::Dyn(e, ..) if e == d) {
                    return true;
                }
            }
            return self
                .env
                .iter()
                .any(|b| b.tr == tr && self.same(self.trself(tr, b.args), t) == Answer::Yes);
        }
        self.env
            .iter()
            .any(|b| b.tr == tr && self.same(self.trself(tr, b.args), t) == Answer::Yes)
            || {
                let h = self.head(t);
                h != ANY && !self.is_var(t) && self.g.impls_for(tr, h, || None).next(self.g).is_some()
            }
    }
    /// `*e` for a type with `Deref`.
    #[cold]
    #[inline(never)]
    pub(super) fn over_deref(&mut self, e: E) -> Option<E> {
        if !self.on() {
            return None;
        }
        let t = self.sh(e.ty());
        if self.adt_of(t).is_some_and(|a| self.g.is_lang(a, La::BOX)) {
            return Some(self.unbox(e, t));
        }
        if !self.has_lang(La::DEREF, t) {
            return None;
        }
        // `deref` may lead to ever new types.
        self.derefs = if self.derefs.0 == self.p {
            (self.p, self.derefs.1 + 1)
        } else {
            (self.p, 0)
        };
        if self.derefs.1 > self.g.limit() {
            self.err("reached the recursion limit while auto-dereferencing");
        }
        let base = self.args.len();
        self.push_ref(e);
        let r = self.call_tr(self.lang_tr(La::DEREF), 0, &[t], base, ND, Ty::NONE);
        let u = self.ufld.0;
        if u != 0
            && (self.p > u || self.t().kind() == k::LB)
            && (u..self.p).all(|q| matches!(self.g.tok(q).kind(), k::DOT | k::IDENT | k::INT | k::FLOAT | k::RP))
            && self.adt_of(t).is_some_and(|a| self.g.is_lang(a, La::MANUALLY))
        {
            let n = self.b.gcalls.len() as u32;
            self.ufld.1.push(n - 1);
        }
        let e = self.deref(r);
        Some(e)
    }
    /// Has the box `t` the allocator that has no size?
    fn plain_box(&self, t: Ty) -> bool {
        let Lt::App(_, a) = self.lk(t) else { unreachable!() };
        let a = self.telem(a, 1);
        let a = self.sh(a);
        self.adt_of(a).is_some_and(|a| self.g.is_lang(a, La::GLOBAL))
    }
    /// The place in the box `e`, of type `t`. It can be moved out of.
    #[cold]
    pub(super) fn unbox(&mut self, e: E, t: Ty) -> E {
        let (p, off) = self.place(e);
        // The pointer is its first field, though not always at the beginning. As a reference, for the sake of closures.
        let Lt::App(d, a) = self.lk(t) else { unreachable!() };
        let i = self.telem(a, 0);
        let (q, qo) = if self.plain_box(t) {
            (p, off)
        } else {
            let r = self.fplace1(t, p, off, self.g.adts[d].fields);
            (r.1, r.2)
        };
        let x = self.ptr_to(i, MUTREF);
        let e = self.pointer_in(E::new(x, L(q, qo)), q);
        if self.incl {
            self.note_unboxed(e.v(), t);
        }
        // Every box needs drop: one without a path is behind a reference or an index. Without `dr` (core by itself)
        // there are no paths to tell.
        if !self.dr || self.path_at(E::new(t, L(p, off))) != NONE {
            if let S(q) | F(q, _) = e.v() {
                self.d.boxes.push(q);
            }
        }
        let r = self.deref(e);
        if self.dr {
            match r.v() {
                L(q, o) => self.note_field((p, off), t, drops::CONTENT, r.ty(), (q, o)),
                F(q, _) => self.d.held = ((p, off), t, q),
                _ => {}
            }
        }
        r
    }
    /// Coerces the reference `e` to `w`, another reference: to what `e` leads to by `*`, any number of times, builtin
    /// or not.
    #[cold]
    #[inline(never)]
    pub(super) fn coerce_ref(&mut self, e: E, w: Ty) -> Option<E> {
        let (kd, to) = self.deref_ty(w);
        let (n, x) = (self.pos(), self.b.extra.len());
        let (mut e, mut steps, mut shared) = (self.deref(e), 0, false);
        loop {
            let t = self.sh(e.ty());
            steps += 1;
            if steps > self.g.limit() {
                let m = format!("reached the recursion limit while auto-dereferencing `{}`", self.tn(t));
                self.err(m);
            }
            if mods(t) != 0 && self.der(t).0 == REF {
                shared = true;
            }
            let next = if mods(t) == 0 {
                self.over_deref(e)
            } else if self.der(t).0 <= MUTREF {
                Some(self.deref(e))
            } else {
                None
            };
            // What was tried in vain leaves no calls.
            let Some(y) = next else {
                self.b.cut(n);
                self.again_due();
                self.b.extra.truncate(x);
                self.last_call = self.last_call.min(n);
                self.last_side = self.last_side.min(n);
                return None;
            };
            e = y;
            self.learn(e.ty());
            if self.same(e.ty(), to) != Answer::No && self.unify(e.ty(), to) {
                break;
            }
        }
        if kd == MUTREF {
            if shared {
                self.err("cannot borrow data in a `&` reference as mutable");
            }
            e = self.own(e);
        }
        let v = self.addr_of(e);
        // What is in a box is reached by a `&mut`; this says how it is used.
        if self.incl {
            self.note_ref(v, kd, e.ty());
        }
        Some(E::new(w, v))
    }
    /// A place found through `Index::index` or `Deref::deref`, the call of which is instruction `i`, is about to be
    /// changed: that takes the other fn. Returns what the place was found in.
    /// `behind`: the change is behind a pointer in that place. That takes the other fn if there is one.
    #[cold]
    #[inline(never)]
    pub(super) fn mutably(&mut self, i: usize, behind: bool) -> Ref {
        let x = self.b.insts[i];
        if x.a & GENF == 0 {
            return NOREF;
        }
        if self.ufld.1.contains(&(x.a & !GENF)) {
            self.err("not automatically applying `DerefMut` on `ManuallyDrop` union field");
        }
        let c = self.b.gcalls[(x.a & !GENF) as usize];
        for (a, b) in [(La::INDEX, La::INDEX_MUT), (La::DEREF, La::DEREF_MUT)] {
            let (a, b) = (self.lang_trait(a), self.g.lang_tr(b));
            if a.is_none_or(|a| c.0 != self.g.traits[a].f0) {
                continue;
            }
            let at = c.1 as usize;
            let args = if self.g.traits[b].np == 1 {
                self.b.gargs[at]
            } else {
                let (t, i) = (self.b.gargs[at], self.b.gargs[at + 1]);
                self.tuple(&[t, i])
            };
            if !behind {
                self.oblige(b.into(), args, Written::at(if self.st != 0 { self.st } else { self.p - 1 }));
            } else if !self.may_implement(b, args) {
                return NOREF;
            }
            self.b.gcalls[(x.a & !GENF) as usize].0 = self.g.traits[b].f0.into();
            let r = self.b.extra[x.b as usize + 2];
            if self.incl {
                self.note_changed(r);
            }
            return r;
        }
        NOREF
    }

    // ------------------------------------------------------------ ranges

    // ------------------------------------------------------------ `for`, `?`
    /// The type of what a `try` block with a value of type `t` ends in, and the call that wraps that.
    /// `?` on a value of type `ty` cannot leave what gives a `result`: the fn or, if `block`, a `try` block.
    #[cold]
    pub(super) fn wrong_try(&self, tk: u32, ty: Ty, result: Ty, block: bool) -> ! {
        let kinds = ["Result", "Option", "ControlFlow"];
        let kind = |ty: Ty| {
            let adt = self.adt_of(self.sh(ty)).filter(|a| *a < self.g.base.adts)?;
            kinds.iter().find(|kind| **kind == self.g.name(self.g.adts[adt].name))
        };
        let context = if block { "a `try` block" } else { self.where_it_is() };
        let text = match (kind(result), kind(ty)) {
            (Some(all @ &"Result"), Some(own @ &"Option")) | (Some(all @ &"Option"), Some(own @ &"Result")) => {
                format!(
                    "the `?` operator can only be used on `{all}`s, not `{own}`s, in {context} that returns `{all}`"
                )
            }
            (Some(&"ControlFlow"), Some(&"ControlFlow")) => format!(
                "the `?` operator in {context} that returns `ControlFlow<B, _>` can only be used on other \
                `ControlFlow<B, _>`s (with the same Break type)"
            ),
            (Some(all), _) => {
                format!("the `?` operator can only be used on `{all}`s in {context} that returns `{all}`")
            }
            _ => format!(
                "the `?` operator can only be used in {context} that returns `Result` or `Option` (or another type \
                that implements `FromResidual`)"
            ),
        };
        let e = CompileError::new(tk, text).with_code(277);
        let (kind_of_value, kind_of_result) = (kind(ty).copied(), kind(result).copied());
        self.with_labels(e, question_mark::Wrong { value: ty, result, kind_of_value, kind_of_result, context })
            .raise()
    }
    fn is_async(&self) -> bool {
        self.coro.out != Ty::NONE
    }
    /// Is what is read the value of a constant, and no closure or `async` block in it?
    fn in_constant(&self) -> bool {
        self.cur.is_none() && !self.incl && !self.is_async()
    }
    /// What body this is, as rustc calls it.
    #[cold]
    fn where_it_is(&self) -> &'static str {
        if self.is_async() {
            return if self.cur.is_some_and(|f| self.g.fns[f].asyn) && self.vbase == 0 {
                "an async function"
            } else {
                "an async block"
            };
        }
        if self.incl {
            return "a closure";
        }
        if self.in_constant() {
            return "a constant";
        }
        if self.self_ty != Ty::NONE {
            "a method"
        } else {
            "a function"
        }
    }

    // ------------------------------------------------------------ derives
}
