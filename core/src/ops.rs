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
    /// Enums without fields that derive the comparison: registers are compared.
    fn cmp_tag(&self, o: Op, t: Ty) -> bool {
        !t.is_local()
            && mods(t) == 0
            && !t.is_prim()
            && self
                .adt_of(t)
                .is_some_and(|a| self.g.adts[a].der >> if matches!(o, op::EQ | op::NE) { 0 } else { 2 } & 1 != 0)
            && self.is_cenum(t)
    }
    /// The value of `e`, which is only looked at: nothing is moved.
    fn glance(&mut self, e: E) -> E {
        if !matches!(e.v(), Var(_) | L(..)) {
            return self.rv(e);
        }
        let e = if self.incl { self.leaf(e) } else { e };
        let e = self.pre0::<false>(e);
        if self.incl {
            if let S(r) = e.v() {
                self.peek_at(Some(r));
            }
        }
        e
    }
    /// Compares two places or values, whatever they are.
    pub(super) fn cmp_places(&mut self, o: Op, mut l: E, mut r: E) -> E {
        loop {
            let (a, b) = (self.sh(l.ty()), self.sh(r.ty()));
            if mods(a) == 0 || mods(b) == 0 || self.der(a).0 > MUTREF || self.der(b).0 > MUTREF {
                break;
            }
            if self.kctx && !self.of_lib() && self.g.own(self.p) && !self.g.feature("const_cmp") {
                self.err("`PartialEq` is not yet stable as a const trait");
            }
            if self.by_ref_only(a) {
                return self.cmp_call(o, l, r);
            }
            l = self.deref(l);
            r = self.deref(r);
        }
        if r.ty().is_local() {
            if !self.found_types.is_empty() {
                self.told_op(LateAt::Right(self.binat), r.ty());
            }
            if self.compares_late(o, l.ty(), r.ty()) {
                let (l, r) = (self.rv(l), self.rv(r));
                return self.open_op(o, l, r);
            }
        }
        let (a, b) = (self.sh(l.ty()), self.sh(r.ty()));
        if mods(a) != 0 && self.der(a).0 > MUTREF && self.cls(a) != Cls::Scalar {
            self.must(a, b);
            return self.fat_cmp(o, l, r);
        }
        if self.prim(a) && self.prim(b) || a == b && self.cmp_tag(o, a) {
            self.must(a, b);
            if !a.is_prim() && !a.is_local() {
                (l, r) = (self.glance(l), self.glance(r));
            }
            if self.wide(a) {
                return E::new(t::BOOL, S(self.wcmp(o, l, r)));
            }
            if self.sh(a) == t::F16 {
                let (x, y) = (self.s(l), self.s(r));
                return E::new(t::BOOL, S(self.half_op(o, x, y)));
            }
            let (x, y) = (self.s(l), self.s(r));
            return E::new(t::BOOL, S(self.bin(o, self.sh(a), x, y)));
        }
        if matches!(o, op::EQ | op::NE) && !self.kctx {
            if let (Some(p), Some(_)) = (self.word_of(a), self.word_of(b)) {
                self.must(a, b);
                let (S(x), S(y)) = (self.addr_of(l), self.addr_of(r)) else {
                    unreachable!()
                };
                let (x, y) = (self.load(p, x, 0), self.load(p, y, 0));
                return E::new(t::BOOL, S(self.bin(o, p, x, y)));
            }
        }
        // `[T; N]`, until core has impls for it.
        if mods(a) == 0 && mods(b) == 0 {
            if let (Lt::Array(x, n), Lt::Array(y, m)) = (self.lk(a), self.lk(b)) {
                if self.same_len(n, m) {
                    let (S(p), S(q)) = (self.addr_of(l), self.addr_of(r)) else {
                        unreachable!()
                    };
                    if self.incl {
                        self.note_all(p, 0, a);
                        self.note_all(q, 0, b);
                    }
                    let n = self.len_val(n);
                    let (x, y) = (self.mkslice(x), self.mkslice(y));
                    return self.cmp_places(o, E::new(x, F(p, n)), E::new(y, F(q, n)));
                }
            }
        }
        self.cmp_call(o, l, r)
    }
    /// Is `a` a reference to a type that cannot be compared itself? Then the impl is for the reference: `impl PartialEq
    /// for &Node`.
    fn by_ref_only(&mut self, a: Ty) -> bool {
        let to = self.sh(self.der(a).1);
        mods(to) == 0 && self.adt_of(to).is_some() && !self.has_lang(La::EQ, to)
    }
    /// Calls the method of `PartialEq` or `PartialOrd` for these two.
    fn cmp_call(&mut self, o: Op, l: E, r: E) -> E {
        let (a, b) = (self.sh(l.ty()), self.sh(r.ty()));
        let base = self.args.len();
        self.push_ref(l);
        self.push_ref(r);
        let (tr, k) = match o {
            op::EQ => (La::EQ, 0),
            op::NE => (La::EQ, 1),
            op::LT => (La::PARTIAL_ORD, 1),
            op::LE => (La::PARTIAL_ORD, 2),
            op::GT => (La::PARTIAL_ORD, 3),
            _ => (La::PARTIAL_ORD, 4),
        };
        let tr = self.lang_tr(tr);
        if self.kctx {
            self.const_cmp(tr, a, b);
        }
        self.call_tr(tr, k, &[a, b], base, ND, Ty::NONE)
    }
    /// Raw pointers with something besides the address: that counts where the address is the same.
    #[cold]
    pub(super) fn fat_cmp(&mut self, o: Op, l: E, r: E) -> E {
        let r = self.rv(r);
        let (F(a, m), F(b, n)) = (self.unpack(l).v(), self.unpack(r).v()) else {
            unreachable!()
        };
        let u = t::USIZE;
        let x = match o {
            op::EQ | op::NE => {
                let x = self.bin(o, u, a, b);
                let y = self.bin(o, u, m, n);
                self.bin(if o == op::EQ { op::AND } else { op::OR }, t::BOOL, x, y)
            }
            _ => {
                let less = if o == op::LE {
                    op::LT
                } else if o == op::GE {
                    op::GT
                } else {
                    o
                };
                let (x, e, y) = (self.bin(less, u, a, b), self.bin(op::EQ, u, a, b), self.bin(o, u, m, n));
                let z = self.bin(op::AND, t::BOOL, e, y);
                self.bin(op::OR, t::BOOL, x, z)
            }
        };
        E::new(t::BOOL, S(x))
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
    /// The body of a derived fn, straight as IR; the parameters are in place.
    pub(super) fn derived(&mut self, f: FnId, ptys: &[Ty], pls: &[V]) {
        let g = self.g;
        let fun = g.fns[f];
        let ty = fun.self_ty;
        let ai = self.adt_of(ty).unwrap();
        let ad = g.adts[ai];
        self.p = fun.sig + 1;
        let tr = g.timpls[fun.home.expect_impl()].tr;
        if g.loud {
            self.st = crate::attr::derive_at(g, fun.sig, g.traits[tr].name);
        }
        let l = LANGS
            .iter()
            .enumerate()
            .position(|(i, _)| self.g.lang[i].peek() == tr.bits() && i >= La::EQ as usize)
            .unwrap() as u32;
        let one = |s: &mut Self, i: usize| {
            let e = s.deref(E::new(ptys[i], pls[i]));
            s.base(e)
        };
        let is = |x: La| l == x as u32;
        if is(La::DEFAULT) {
            let d = self.rdst;
            if ad.is_enum() {
                let v = ad.variants.run(ad.nvariants).find(|v| g.variants[*v].dflt).unwrap();
                if self.is_cenum(ty) {
                    let c = self.imm(g.disc(v));
                    return self.ret_(E::new(ty, S(c)));
                }
                self.tag(v.def(), d, ty);
                return self.ret_(E::new(ty, Done));
            }
            if self.cls(ty) != Cls::Agg {
                return self.ret_(E::new(ty, Unit));
            }
            for i in ad.fields.run(ad.nfields) {
                let (ft, p, o) = self.fplace(ty, d.p, d.off, i);
                let base = self.args.len();
                let agg = self.cls(ft) == Cls::Agg;
                let e = self.call_tr(tr, 0, &[ft], base, if agg { Dst { p, off: o } } else { ND }, Ty::NONE);
                self.put(Dst { p, off: o }, e);
            }
            return self.ret_(E::new(ty, Done));
        }
        if is(La::HASH) {
            let (a, am) = one(self, 0);
            let st = self.rv(E::new(ptys[1], pls[1]));
            let h = g.deref(ptys[1]).1;
            let hash = |s: &mut Self, t: Ty, v: V| {
                let base = s.args.len();
                s.push_arg(E::new(s.ptr_to(t, REF), v));
                s.push_arg(st);
                s.call_tr(tr, 0, &[t, h], base, ND, Ty::NONE);
            };
            self.variants(&ad, ty, a, &[], &mut |s, fi| {
                if let (None, Some(w)) = (fi, s.wide_disc(ty)) {
                    let e = s.temp(E::new(w, M(a.0, a.1)));
                    let L(p, _) = e.v() else { unreachable!() };
                    hash(s, w, S(p));
                    return;
                }
                let Some(fi) = fi else {
                    let (x, tt) = s.disc_at(ty, a.0, a.1);
                    let to = ad.int_type().unwrap_or(t::ISIZE);
                    let c = s.e1(op::CAST, to, x, tt.bits());
                    let e = s.temp(E::new(to, S(c)));
                    let L(p, _) = e.v() else { unreachable!() };
                    hash(s, to, S(p));
                    return;
                };
                let (ft, v) = s.part_at(ty, a.0, a.1, fi, am);
                let v = s.addr_of(E::new(ft, v));
                hash(s, s.sh(ft), v);
            });
            return self.ret_(Self::unit());
        }
        if is(La::DEBUG) {
            let (a, am) = one(self, 0);
            return self.debug(&ad, ty, a, am, E::new(ptys[1], pls[1]));
        }
        let ((a, am), (b, bm)) = (one(self, 0), one(self, 1));
        if is(La::EQ) {
            let no = self.label();
            // Numbers come first. If all are, the order does not show.
            let l = g.fields.slice(ad.f0, ad.nf as usize);
            let first = if l.len() > 1 && !l.iter().all(|f| f.ty.is_prim()) {
                crate::fields::numbers(g, &ad)
            } else {
                vec![]
            };
            self.variants(&ad, ty, a, &first, &mut |s, fi| {
                let Some(fi) = fi else {
                    let ((x, tt), (y, _)) = (s.disc_at(ty, a.0, a.1), s.disc_at(ty, b.0, b.1));
                    let c = s.bin(op::EQ, tt, x, y);
                    s.br(false, c, no);
                    return;
                };
                let (ft, v) = s.part_at(ty, a.0, a.1, fi, am);
                let (_, w) = s.part_at(ty, b.0, b.1, fi, bm);
                let c = s.cmp_places(op::EQ, E::new(ft, v), E::new(ft, w));
                let c = s.s(c);
                s.br(false, c, no);
            });
            for (l, v) in [(0, 1), (no, 0)] {
                if l != 0 {
                    self.bind(l);
                }
                if !self.dead {
                    let v = S(self.imm(v));
                    self.ret_(E::new(t::BOOL, v));
                }
            }
            return;
        }
        // `Some(Ordering)` or `Ordering`.
        let part = is(La::PARTIAL_ORD);
        let ot = self.g.adts[self.lang_adt(La::ORDERING)].ty;
        let sm = self.g.variants[self.g.adts[self.lang_adt(La::OPTION)].variants.nth(1)].fields;
        let give = |s: &mut Self, v: Ref| {
            if part {
                let (d, rt) = (s.rdst, s.ret);
                let vi = s.g.adts[s.lang_adt(La::OPTION)].variants.nth(1);
                s.tag(vi.def(), d, rt);
                let (_, p, o) = s.fplace(rt, d.p, d.off, sm);
                s.put(Dst { p, off: o }, E::new(ot, S(v)));
                s.ret_(E::new(rt, Done));
            } else {
                s.ret_(E::new(ot, S(v)))
            }
        };
        self.variants(&ad, ty, a, &[], &mut |s, fi| {
            let Some(fi) = fi else {
                let wide = s.wide_disc(ty);
                let cmp = |s: &mut Self, o: Op| {
                    if let Some(w) = wide {
                        return s.wcmp(o, E::new(w, M(a.0, a.1)), E::new(w, M(b.0, b.1)));
                    }
                    let ((x, tt), (y, _)) = (s.disc_at(ty, a.0, a.1), s.disc_at(ty, b.0, b.1));
                    s.bin(o, tt, x, y)
                };
                let same = s.label();
                let more = s.label();
                let c = cmp(s, op::EQ);
                s.br(true, c, same);
                let c = cmp(s, op::GT);
                s.br(true, c, more);
                let v = s.imm(-1);
                give(s, v);
                s.bind(more);
                let v = s.imm(1);
                give(s, v);
                s.bind(same);
                return;
            };
            let (ft, v) = s.part_at(ty, a.0, a.1, fi, am);
            let (_, w) = s.part_at(ty, b.0, b.1, fi, bm);
            let base = s.args.len();
            s.push_ref(E::new(ft, v));
            s.push_ref(E::new(ft, w));
            let next = s.label();
            if part {
                let e = s.call_tr(tr, 0, &[ft, ft], base, s.rdst, Ty::NONE);
                s.must(s.ret, e.ty());
                let (d, rt) = (s.rdst, s.ret);
                let other = s.label();
                let opt = s.g.adts[s.lang_adt(La::OPTION)];
                let c = s.has(rt, d.p, d.off, opt.variants.nth(1));
                s.br(false, c, other);
                let (_, p, o) = s.fplace(rt, d.p, d.off, sm);
                let x = s.load(ot, p, o);
                let z = s.imm(0);
                let c = s.bin(op::EQ, ot, x, z);
                s.br(true, c, next);
                s.bind(other);
                s.ret_(E::new(rt, Done));
            } else {
                let e = s.call_tr(tr, 0, &[ft], base, ND, Ty::NONE);
                let x = s.s(e);
                let l = s.newlocal(ot, 0);
                s.set(l, x);
                let z = s.imm(0);
                let c = s.bin(op::EQ, ot, mk(LOC, l), z);
                s.br(true, c, next);
                s.ret_(E::new(ot, S(mk(LOC, l))));
            }
            s.bind(next);
        });
        let z = self.imm(0);
        if !self.dead {
            give(self, z);
        }
    }
    /// The place of a field for what is derived: of a copy, if the type is packed.
    pub(super) fn part_at(&mut self, ty: Ty, p: Ref, off: u32, fi: FieldId, m: Ref) -> (Ty, V) {
        let (ft, q, o) = self.fplace(ty, p, off, fi);
        if !self.pk || self.g.adts[self.adt_of(ty).unwrap()].repr & crate::attr::PACKED == 0 {
            return (ft, self.part_v(ty, ft, q, o, m));
        }
        let d = self.memlocal(ft);
        self.put(d, E::new(ft, L(q, o)));
        (ft, L(d.p, d.off))
    }
    /// Calls `each` for the fields of a struct; for an enum first for its tag (`None`), then for the fields of the
    /// variant it is. `first`: which fields come before the others of their variant, or nothing.
    fn variants(
        &mut self,
        ad: &Adt,
        ty: Ty,
        a: (Ref, u32),
        first: &[bool],
        each: &mut dyn FnMut(&mut Self, Option<FieldId>),
    ) {
        let list = |from: FieldId, n: u32| {
            let l = from.run(n);
            let on = |i: &FieldId| first.is_empty() || first[i.behind(ad.f0) as usize];
            l.clone().filter(on).chain(l.filter(move |i| !on(i)))
        };
        if !ad.is_enum() {
            for i in list(ad.fields, ad.nfields) {
                each(self, Some(i));
            }
            return;
        }
        if ad.nvariants > 1 {
            each(self, None);
        }
        let out = self.label();
        for v in 0..ad.nvariants {
            let x = &self.g.variants[ad.variants.nth(v)];
            if x.nfields == 0 {
                continue;
            }
            let next = self.label();
            if ad.nvariants > 1 {
                let c = self.has(ty, a.0, a.1, ad.variants.nth(v));
                self.br(false, c, next);
            }
            for i in list(x.fields, x.nfields) {
                each(self, Some(i));
            }
            if !self.dead {
                self.jmp(out);
            }
            self.bind(next);
        }
        self.bind(out);
    }
}
