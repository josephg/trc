//! What a name is where it is read: modules, imports, privacy and what a feature allows. It asks tables only: no types
//! are solved here and no code is made.
use super::*;

impl<'g> Fx<'g> {
    #[inline]
    pub(super) fn cached(&self, owner: impl Into<Owner>, sym: u32, ns: usize, f: impl FnOnce() -> Def) -> Def {
        let key = owner.into().key(sym);
        let c = &self.ncache[(key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - NCB)) as usize];
        let (ck, mut v) = c.get();
        if ck == key {
            if v[ns].is_some() {
                return v[ns];
            }
        } else {
            v = [Def::NONE; 2];
        }
        let r = f();
        if r.is_some() {
            v[ns] = r;
            c.set((key, v));
        }
        r
    }
    #[inline]
    pub(super) fn lookup(&self, m: u32, sym: u32, ns: usize) -> Def {
        self.cached(m, sym, ns, || {
            let r = self.g.lookup(m, sym, ns);
            self.one(m, sym, ns, r);
            r
        })
    }
    #[inline]
    pub(super) fn scoped(&self, m: u32, sym: u32, ns: usize) -> Def {
        let r = self.lookup(m, sym, ns);
        if r.is_some() {
            return r;
        }
        self.around(m, sym, ns)
    }
    /// `scoped` for what is not in the module itself.
    #[inline(never)]
    pub(super) fn around(&self, mut m: u32, sym: u32, ns: usize) -> Def {
        while self.g.modules[m as usize].block {
            m = self.g.modules[m as usize].parent;
            let r = self.lookup(m, sym, ns);
            if r.is_some() {
                return r;
            }
        }
        if ns == 0 && self.g.others.peek() {
            let r = self.g.other_crate(m, sym);
            if r.is_some() {
                return r;
            }
        }
        if self.g.prel.peek() == 0 {
            return Def::NONE;
        }
        // The one of std is globs of globs.
        let p = self.g.prel_in(m);
        if p == NONE {
            Def::NONE
        } else {
            self.cached(p, sym, ns, || self.g.lookup(p, sym, ns))
        }
    }
    /// `r` is what `sym` was found to be in module `m`: fails if globs also give something else.
    pub(super) fn one(&self, m: u32, sym: u32, ns: usize, r: Def) {
        if r.is_some() && self.g.modules[m as usize].globs != 0 && sym < SCOPE && self.g.clash(m, sym, ns) {
            self.g.ambiguous(self.p.max(1) - 1, sym, m).raise();
        }
    }
    /// Associated item or variant `sym` of a nominal type.
    #[inline]
    pub(super) fn assoc(&self, ty: Ty, sym: u32) -> Def {
        self.cached(Owner::of_type(ty), sym, 1, || self.g.names.get(Owner::of_type(ty), sym).val)
    }
    pub(super) fn member(&self, x: Def, sym: u32, ns: usize) -> Def {
        let r = match dk(x) {
            d::MOD => match self.inside_of(di(x) as u32, sym, ns) {
                Ok(r) => r,
                Err(_) => self.private_in(di(x) as u32, sym, ns, self.p - 1),
            },
            d::TYPE => self.assoc(x.ty(), sym),
            _ => Def::NONE,
        };
        if self.of_older(x) {
            self.using(r, self.p - 1);
        }
        r
    }
    /// Is `x` a module or a type of a library? What else a path goes through has only items of its own, or imports,
    /// which were looked at.
    #[inline]
    pub(super) fn of_older(&self, x: Def) -> bool {
        match dk(x) {
            d::MOD => (di(x) as u32) < self.g.staged.peek(),
            d::TYPE => self.g.older_type(x.ty()),
            // A trait, for example: `using` asks whether the item itself is.
            _ => true,
        }
    }
    /// Rejects the use at `tk` of `x` if that is an item of a library that needs a feature.
    #[cold]
    #[inline(never)]
    pub(super) fn using(&self, x: Def, tk: u32) {
        if (dk(x) != d::FN || self.newfn(FnId::of(x)))
            && crate::collect::older(self.g, x)
            && !self.g.in_lib(self.module)
        {
            self.using1(x, tk);
        }
    }
    /// The answer to `ask` about the item `x`, which is asked for once: `cached` with 1 for no and 2 for yes. `what`
    /// is `NEWITEM`, `NEWCONST` or `UNSTABLE`.
    #[inline]
    pub(super) fn asked_once(&self, x: u32, what: u32, ask: impl FnOnce() -> bool) -> bool {
        self.cached(x, what, 0, || Def::of_bits(1 + ask() as u32)) == Def::of_bits(2)
    }
    #[inline]
    pub(super) fn newfn(&self, f: FnId) -> bool {
        self.g.fns[f].inl & crate::collect::NEWFN != 0
    }
    #[inline(never)]
    fn using1(&self, x: Def, tk: u32) {
        if self.asked_once(x.bits(), NEWITEM, || crate::collect::unstable_item(self.g, x, self.p)) {
            crate::collect::stable(self.g, x, tk);
        }
    }
    /// Name `sym` in module `m`; an error if it cannot be seen from here.
    #[inline]
    fn inside_of(&self, m: u32, sym: u32, ns: usize) -> Result<Def, ()> {
        // All of a module around this one can be seen.
        if self.g.sees(m, self.module) {
            return Ok(self.lookup(m, sym, ns));
        }
        // Not in what is cached: core's own fns may be read here before.
        if m == self.g.intrm.peek() && !self.of_lib() {
            self.g.by_accident(m, sym, self.p.max(1) - 1);
        }
        if m == self.g.intrm.peek()
            && !self.of_lib()
            && self.g.gated(m, sym)
            && self.g.lookup_vis(m, sym, ns, self.module).0.is_some()
        {
            fail(
                self.p.max(1) - 1,
                format!("use of unstable library feature `core_intrinsics`: `{}`", self.g.name(sym)),
            );
        }
        // Under a key of its own is what every module can see.
        let mut v = 0;
        let r = self.cached(m | FAR, sym, ns, || {
            let r;
            (r, v) = self.g.lookup_vis(m, sym, ns, self.module);
            self.one(m, sym, ns, r);
            if self.g.open(v) {
                r
            } else {
                Def::NONE
            }
        });
        if self.g.open(v) {
            return Ok(r);
        }
        if self.g.sees(v, self.module) {
            Ok(self.g.lookup_vis(m, sym, ns, self.module).0)
        } else {
            Err(())
        }
    }
    #[cold]
    pub(super) fn private(&self, x: Def, sym: u32, tk: u32) -> ! {
        crate::wording::private_item(self.g, x, sym, tk).raise()
    }
    /// The same for what `sym` is in module `m`.
    #[cold]
    fn private_in(&self, m: u32, sym: u32, ns: usize, tk: u32) -> ! {
        let x = self.g.lookup(m, sym, ns);
        crate::wording::private(self.g, m, sym, x, tk).raise()
    }
    /// May this module use the associated item `x` of a type?
    pub(super) fn usable(&self, x: Def) -> bool {
        self.g.sees(
            match dk(x) {
                d::FN => self.g.fns[FnId::of(x)].vis,
                d::CONST => self.g.consts[ConstId::of(x)].vis.peek(),
                _ => 0,
            } & !LEAK,
            self.module,
        )
    }
    /// Rejects a use of `t` if a type in it cannot be seen from here.
    #[inline]
    pub(super) fn see_ty(&self, t: Ty, tk: u32) {
        if let Some(a) = self.g.hidden(t, self.module) {
            self.hidden_ty(a, tk)
        }
    }
    #[cold]
    fn hidden_ty(&self, a: &Adt, tk: u32) -> ! {
        fail(tk, format!("type `{}` is private", self.g.tyname(a.ty)))
    }
    /// The same for argument `t` of the generic call `c`, which only inference may have given.
    #[cold]
    pub(super) fn see_arg(&self, t: Ty, c: &(CallableBits, u32, u32)) {
        // Bodies of the library may be read again, in the terms of another image, and what the compiler makes is in no
        // module.
        if !self.g.own(self.p) || self.p < 2 || self.cur.is_some_and(|f| self.g.fns[f].derived()) {
            return;
        }
        let Some(a) = self.g.hidden(t, self.module) else { return };
        let i = self.b.gcalls.iter().position(|x| x == c).unwrap() as u32 | GENF;
        let at = self
            .b
            .insts
            .iter()
            .position(|x| matches!(x.op, op::CALL | op::CALLG) && x.a == i)
            .and_then(|i| self.b.at.iter().find(|a| a.i == i as u32));
        self.hidden_ty(a, at.map_or(self.p.saturating_sub(1), |a| a.tok))
    }
    /// The same for the signature of fn `f`, which has types that are visible in fewer places than itself.
    #[cold]
    pub(super) fn see_sig(&self, f: FnId, tk: u32) {
        let f = &self.g.fns[f];
        for t in self.g.list(f.params) {
            self.see_ty(*t, tk);
        }
        self.see_ty(f.ret, tk);
    }
    /// Use of field `f`: is it private, or its type?
    #[inline]
    pub(super) fn see_field(&self, f: &Field, tk: u32) {
        if !self.g.open(f.vis) && f.vis != self.module {
            self.see_field1(f, tk);
        }
    }
    #[cold]
    fn see_field1(&self, f: &Field, tk: u32) {
        if !self.sees_at(self.g.real(f.vis & !LEAK), tk) {
            let g = self.g;
            let name = if f.name < NKW {
                f.name.to_string()
            } else {
                g.name(f.name).to_string()
            };
            let mut adts = g.all(&g.adts).map(|i| &g.adts[i]);
            let fields = |a: &Adt| g.fields.slice(a.f0 as usize, a.nf as usize);
            // `f` may be a copy.
            let is_it = |x: &Field| std::ptr::eq(x, f) || (x.name, x.ty, x.vis) == (f.name, f.ty, f.vis);
            let of = adts.find(|a| fields(a).iter().any(is_it));
            let of = of.map_or("type `_`".into(), |a| format!("{} `{}`", crate::wording::adt_kind(a), g.name(a.name)));
            fail(tk, format!("field `{name}` of {of} is private"));
        }
        self.see_ty(f.ty, tk);
    }
    /// The same for a field that a struct expression or pattern names: `rustc` looks at that after all bodies.
    #[inline]
    pub(super) fn see_named(&self, f: &Field, tk: u32) {
        if !self.g.open(f.vis) && f.vis != self.module {
            if let Err(e) = guard(|| self.see_field1(f, tk)) {
                let e = if e.msg.starts_with("field `") {
                    e.with_code(451)
                } else {
                    e
                };
                self.g.lasts.lock().unwrap().push(e);
            }
        }
    }
    /// The module around `x`, for `super`.
    pub(super) fn up(&self, x: Def) -> Def {
        match self.g.up(x) {
            Def::NONE => fail(self.p - 1, "there are too many leading `super` keywords"),
            r => r,
        }
    }
    /// The last segment of a path in both namespaces. Of a value, the type of that name matters only before a `{`; most
    /// have none, which takes a search of all globs to find out.
    #[inline]
    pub(super) fn both(&self, x: Def, sym: u32) -> P {
        // A private constructor does not matter before a `{`.
        let v = if dk(x) == d::MOD {
            match self.inside_of(di(x) as u32, sym, 1) {
                Ok(r) => {
                    if self.of_older(x) {
                        self.using(r, self.p - 1);
                    }
                    r
                }
                Err(_) => {
                    if self.t().kind() == k::LC {
                        Def::NONE
                    } else {
                        self.private_in(di(x) as u32, sym, 1, self.p - 1)
                    }
                }
            }
        } else {
            self.member(x, sym, 1)
        };
        let ty = match self.t().kind() {
            // `if name == names::A {`, with a type of that name that cannot be seen from here: the brace is that of the
            // block.
            k::LC if v.is_some() && dk(x) == d::MOD => self.inside_of(di(x) as u32, sym, 0).unwrap_or(Def::NONE),
            k::LC => self.member(x, sym, 0),
            _ if v.is_none() => self.member(x, sym, 0),
            _ => Def::NONE,
        };
        P::Def(ty, v)
    }
    /// Like `G::first`. Primitive names get their own keys: they would otherwise miss everywhere, every time.
    #[inline]
    pub(super) fn first(&self, m: u32, sym: u32, ns: usize) -> Def {
        if sym < s::NPRE {
            if sym.wrapping_sub(s::F16) < 2 && ns == 0 {
                return self.odd_float(m, sym);
            }
            self.cached(m, sym | 1 << 30, ns, || self.g.first(m, sym, ns))
        } else {
            match self.scoped(m, sym, ns) {
                Def::NONE if ns == 0 => self.g.outside(m, sym),
                r => r,
            }
        }
    }
}
