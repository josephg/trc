//! Types as they are written, aliases, and the signatures of fns.
use super::*;

impl<'g> Fx<'g> {
    // ------------------------------------------------------------ types
    pub(crate) fn alias_ty(&mut self, a: AliasId) -> Ty {
        let al = &self.g.aliases[a];
        if al.state.peek() == AliasIs::NotWellFormed {
            let at = self.p - 1;
            al.state.set(AliasIs::Unread);
            let e = guard(|| self.alias_ty(a));
            fail(at, e.err().map_or("a type that is not well-formed".into(), |e| e.msg));
        }
        if al.state.peek() == AliasIs::Read {
            if al.bad.peek() != t::UNIT {
                self.no_size_in_alias(al.bad.peek());
            }
            if al.module != self.module {
                self.see_ty(al.ty.peek(), self.p - 1);
            }
            return al.ty.peek();
        }
        if self.puts_off == PutsOff::ConstantsAndAliases {
            self.deferred = true;
            return t::UNIT;
        }
        if al.state.peek() == AliasIs::Reading {
            let g = self.g;
            let name = (0..al.tok).rev().find(|q| g.tok(*q) == kw(s::TYPE)).map_or(0, |q| q + 1);
            let name = g.name(g.tok(name).payload());
            fail(al.tok, format!("cycle detected when expanding type alias `{name}`"));
        }
        al.state.set(AliasIs::Reading);
        // It may be inside of a `>>`.
        let half = (std::mem::take(&mut self.half), std::mem::take(&mut self.halfo), self.eqp);
        let save = (
            self.p,
            self.module,
            self.self_ty,
            self.holes,
            self.inbody,
            (self.own, self.trown, self.kb, self.pl, self.wh),
            std::mem::take(&mut self.psc),
        );
        (self.module, self.holes, self.inbody) = (al.module, false, false);
        // What is not there for its trait is an error only where the alias is used.
        let (missed, bad) = (std::mem::replace(&mut self.missed, 1), std::mem::take(&mut self.bad));
        let dyns = std::mem::take(&mut self.aldyn);
        let ty = if self.puts_off.constants() {
            guard(|| self.read_alias(a)).unwrap_or_else(|e| {
                al.state.set(AliasIs::Unread);
                self.deferred = true;
                e.raise()
            })
        } else {
            self.read_alias(a)
        };
        let dyns = std::mem::replace(&mut self.aldyn, dyns);
        if !dyns.is_empty() {
            al.dy.set(true);
            self.g.aldyns.lock().unwrap().extend(dyns.iter().map(|d| (a, *d)));
        }
        self.missed = missed;
        al.bad.set(std::mem::replace(&mut self.bad, bad));
        (
            self.p,
            self.module,
            self.self_ty,
            self.holes,
            self.inbody,
            (self.own, self.trown, self.kb, self.pl, self.wh),
            self.psc,
        ) = save;
        (self.half, self.halfo, self.eqp) = half;
        if self.puts_off.constants() && self.deferred {
            // As if nobody had asked: whoever needs it reads it again.
            al.state.set(AliasIs::Unread);
            return t::UNIT;
        }
        al.ty.set(ty);
        al.state.set(AliasIs::Read);
        if al.bad.peek() != t::UNIT {
            self.no_size_in_alias(al.bad.peek());
        }
        self.see_ty(ty, self.p - 1);
        ty
    }
    fn read_alias(&mut self, a: AliasId) -> Ty {
        let al = &self.g.aliases[a];
        (self.p, self.module, self.self_ty) = (al.tok, al.module, Ty::NONE);
        self.unscope();
        let old = (self.impls, self.stands, self.alw);
        (self.impls, self.stands) = (
            if crate::inside() || self.has_feat(crate::mac::TAIT) {
                opaque::RET | opaque::ALI
            } else {
                0
            },
            Stands::Alias,
        );
        self.alw = (al.gt != 0).then_some(a);
        let t = self.read_alias1(al);
        (self.impls, self.stands, self.alw) = old;
        t
    }
    /// The bounds on the parameters of an alias, whose list ends at `q`, name what there is, but do no more.
    #[cold]
    fn alias_params(&mut self, al: &Alias, q: u32) {
        let mut l = vec![];
        // `?Sized` is said of these, not of the parameters of whoever names the alias.
        let around = (self.rlx, self.szd, self.sized, self.relaxes);
        self.param_bounds(al.gt, &mut l, true);
        self.p = q;
        self.where_bounds(&mut l);
        (self.rlx, self.szd, self.sized, self.relaxes) = around;
        (self.p, self.half, self.halfo) = (al.tok, false, false);
    }
    /// The same for one that has only lifetimes.
    #[cold]
    fn alias_where(&mut self, al: &Alias) {
        let g = self.g;
        let mut head = (0..al.tok).rev().take_while(|q| g.tok(*q) != kw(s::TYPE));
        if let Some(q) = head.find(|q| g.tok(*q) == kw(s::WHERE)) {
            self.p = q;
            self.where_bounds(&mut vec![]);
            (self.p, self.half, self.halfo) = (al.tok, false, false);
        }
    }
    fn read_alias1(&mut self, al: &Alias) -> Ty {
        if al.gt == 0 {
            // `type A<'a> where &'a u8: Tr = ..`
            if self.g.mine(al.tok) && self.g.tok(al.tok - 3) != kw(s::TYPE) {
                self.alias_where(&al);
            }
            let ty = self.ty_unsized();
            if self.t() != k::SEMI {
                fail(self.p, "expected `;`");
            }
            return ty;
        }
        self.used = true;
        self.pl = al.gt;
        let q = self.g.skip_angles(al.gt & !GC);
        self.wh = if self.g.tok(q) == kw(s::WHERE) { q } else { 0 };
        self.generics(al.gt, 0, false);
        if self.g.mine(al.tok)
            && ((al.gt & !GC)..al.tok).any(|q| self.g.tok(q) == k::COLON || self.g.tok(q) == kw(s::WHERE))
        {
            self.alias_params(&al, q);
        }
        let ty = self.ty_unsized();
        if self.t() != k::SEMI {
            fail(self.p, "expected `;`");
        }
        // Each parameter must occur, unless the type is not known.
        let used = if self.g.lenient.on && ty == self.g.wrong_type() {
            al.np
        } else {
            0
        };
        for i in used..al.np {
            let l: Vec<Ty> = (0..al.np).map(|j| Ty::param(if j == i { al.np } else { j })).collect();
            if self.psc[i as usize].2 == cgen::NO_CONST && self.g.subst(ty, &l) == ty {
                let mut at = al.gt & !GC;
                self.g.generics(al.gt, |sym, q| {
                    if sym == self.psc[i as usize].0 {
                        at = q;
                    }
                });
                let name = self.g.name(self.psc[i as usize].0);
                CompileError::new(at, format!("type parameter `{name}` is never used"))
                    .with_code(91)
                    .help(format!("consider removing `{name}` or referring to it in the body of the type alias"))
                    .help(format!(
                        "if you intended `{name}` to be a const parameter, use `const {name}: /* Type */` instead"
                    ))
                    .raise();
            }
        }
        ty
    }
    /// Alias `a` with arguments `l`. `open`: they may be left out, and are inferred then.
    pub(super) fn applied_alias(&mut self, a: AliasId, l: Vec<Ty>, tk: u32, open: bool) -> Ty {
        self.d.rel = true;
        let t = self.applied_alias1(a, l, tk, open);
        // The bounds of an alias are not checked, but those of the type it stands for are.
        if self.inbody && self.g.adtb.peek() {
            self.wf(t, tk);
        }
        t
    }
    /// Alias `a`, used at `tk`, names `dyn` types.
    #[cold]
    #[inline(never)]
    fn alias_dyns(&mut self, a: AliasId, tk: u32) {
        let l: Vec<u32> = self.g.aldyns.lock().unwrap().iter().filter(|x| x.0 == a).map(|x| x.1).collect();
        if self.stands == Stands::Alias {
            self.aldyn.extend(l);
        } else {
            for d in l {
                self.g.see_shape(d, tk);
            }
        }
    }
    fn applied_alias1(&mut self, a: AliasId, mut l: Vec<Ty>, tk: u32, open: bool) -> Ty {
        let ty = self.alias_ty(a);
        if self.g.aliases[a].dy.peek() {
            self.alias_dyns(a, tk);
        }
        if ty.is_local() || self.g.life_slots(ty) != 0 {
            self.forever = true;
        }
        let np = {
            let x = &self.g.aliases[a];
            if x.lt != 0 {
                self.lf |= 1;
            }
            x.np
        };
        if np == 0 && l.is_empty() {
            let ty = if !ty.is_local() && self.g.hasj(ty) && self.g.ready.peek() >= 2 {
                self.nz(ty)
            } else {
                ty
            };
            if self.inbody && self.g.adtb.peek() {
                self.wf(ty, tk);
            }
            return ty;
        }
        if a < self.g.base.aliases && !self.inbody && self.g.asks(ty) {
            self.g.wfs.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if l.len() < np as usize && !(open && l.is_empty()) {
            let x = &self.g.aliases[a];
            self.defaults(x.gt, x.module, None, &mut l);
        }
        if l.len() != np as usize && !(open && l.is_empty()) {
            let x = &self.g.aliases[a];
            let takes = crate::wording::takes(self.g, x.gt);
            let name = self.g.tok_text(self.g.tok(x.tok));
            crate::wording::wrong_count(tk, "type alias", &name, "generic", takes, l.len() as u32).raise();
        }
        if self.deferred {
            return t::UNIT;
        }
        let (gt, m) = {
            let x = &self.g.aliases[a];
            (x.gt, x.module)
        };
        self.fit(gt, m, &mut l, tk);
        let gv = if l.is_empty() {
            self.fresh(np)
        } else if l.iter().all(|x| !x.is_local()) && (self.inbody || self.wh == 0 || !self.g.hasj(ty)) {
            let t = self.g.subst(ty, &l);
            return if self.inbody {
                let t = self.nz(t);
                if self.g.adtb.peek() {
                    self.wf(t, tk);
                }
                t
            } else {
                t
            };
        } else {
            let s = self.ltl.len() as u32;
            self.ltl.extend(l);
            s
        };
        self.inst(ty, gv)
    }
    /// Resolves every alias, also those that nothing uses: they may be wrong.
    /// One that is only not well-formed is an error where it is used, as for rustc: `state` 3.
    pub fn resolve_aliases(&mut self) {
        let g = self.g;
        for a in g.own_aliases() {
            if g.aliases[a].state.peek() == AliasIs::Read {
                continue;
            }
            crate::ceval::ran();
            let read = |fx: &mut Self| {
                fx.reset();
                (fx.missed, fx.bad) = (1, t::UNIT);
                (fx.p, fx.module) = (g.aliases[a].tok, g.aliases[a].module);
                fx.alias_ty(a)
            };
            if g.lenient.on {
                if self.reading(read).is_none() {
                    g.lose_alias(a);
                }
                continue;
            }
            let Err(e) = guard(|| read(self)) else { continue };
            if g.old.making
                || g.aliases[a].state.peek() != AliasIs::Reading
                || !(crate::ceval::ran()
                    || e.msg.starts_with("constant evaluation overflows")
                    || e.msg.starts_with("attempt to ")
                    || e.msg.starts_with("the size for values of")
                    || e.msg.contains("is not dyn compatible"))
            {
                std::panic::resume_unwind(Box::new(e));
            }
            // That error is not told here, but the alias has to end all the same.
            let end = g.skip_ty(g.aliases[a].tok);
            if g.tok(end) != k::SEMI && g.tok(end) != kw(s::WHERE) {
                fail(end, "expected `;`");
            }
            g.aliases[a].state.set(AliasIs::NotWellFormed);
        }
        (self.missed, self.bad) = (0, t::UNIT);
    }
    /// A type of which there can be values.
    #[inline]
    pub fn ty(&mut self) -> Ty {
        let q = self.p;
        let t = self.ty_unsized();
        self.with_size(t, q)
    }
    /// `t`, which was read at `q`, if it has a size.
    #[inline]
    pub(super) fn with_size(&mut self, t: Ty, q: u32) -> Ty {
        if t >= t::STR && mods(t) == 0 && self.lacking(t) && !self.granted(self.lang_tr(La::TSIZED), t) {
            self.no_size_here(t, q)
        }
        if t >= t::STR && mods(t) == 0 && !t.is_local() && self.g.tail_unknown(t) && self.g.endless_tail(t) {
            let at = self.g.adt(t).map_or(q, |a| crate::attr::head_of(self.g, a.tok - 1));
            fail(at, format!("cycle detected when computing layout of `{}`", self.tn(t)));
        }
        t
    }
    /// In a signature: does a `where` there or of the impl say `args: tr`, though it is wrong?
    #[cold]
    pub fn granted(&mut self, tr: TraitId, args: Ty) -> bool {
        if self.inbody || args.is_local() || self.granting {
            return self.granting;
        }
        let g = self.g;
        let said = |l: &[Bound]| l.iter().any(|b| b.tr == tr && b.args == args);
        if said(g.bounds.slice(self.kb.0 as usize, self.kb.1 as usize)) {
            return true;
        }
        let w = if self.wh != 0 { g.find_where(self.wh) } else { 0 };
        if w == 0 {
            return false;
        }
        let mut l = vec![];
        let (p, sized, impls) = (std::mem::replace(&mut self.p, w), self.sized, std::mem::take(&mut self.impls));
        self.granting = true;
        self.where_bounds(&mut l);
        (self.granting, self.p, self.sized, self.impls) = (false, p, sized, impls);
        said(&l)
    }
    #[cold]
    pub fn no_size(&self, mut t: Ty, tk: u32) -> ! {
        // Of a struct whose last field has no size that is the culprit.
        let whole_type = t;
        while !t.is_local() && mods(t) == 0 && matches!(self.g.itself(t), Some(Tk::App(..) | Tk::Struct(_))) {
            match self.g.tail_type(t) {
                t::UNIT => break,
                end => t = end,
            }
        }
        let of_value = if self.inbody {
            crate::spans::value_behind_pointer(self.g, tk)
        } else {
            None
        };
        let tk = of_value.unwrap_or(tk);
        let text = format!("the size for values of type `{}` cannot be known at compilation time", self.tn(t));
        let error = CompileError::new(tk, text);
        if whole_type == t {
            error.raise();
        }
        let (whole, part) = crate::typenames::telling(|| (self.tn(whole_type), self.tn(t)));
        let last_field = self
            .adt_of(whole_type)
            .and_then(|a| crate::fail::unless_wrong(|| crate::sizeless::last_field(self.g, &self.g.adts[a])).flatten());
        let why = Remark {
            level: "note",
            text: format!("required because it appears within the type `{whole}`"),
            places: last_field.into_iter().collect(),
            ..Remark::default()
        };
        error
            .help(format!("within `{whole}`, the trait `Sized` is not implemented for `{part}`"))
            .remark(why)
            .raise()
    }
    /// The same for a part of a type that is read: in an alias it is an error only where that is used.
    #[cold]
    pub fn no_size_here(&mut self, t: Ty, tk: u32) {
        if self.missed != 0 && !self.inbody {
            self.bad = t;
        } else {
            self.no_size(t, tk)
        }
    }
    #[cold]
    fn no_size_in_alias(&mut self, t: Ty) {
        self.no_size_here(t, self.p - 1)
    }
    pub(super) fn slice(&mut self, e: Ty) -> Ty {
        if !e.is_local() {
            self.intern(Tk::Slice(e))
        } else {
            self.mkslice(e)
        }
    }
    /// Any type, also a slice or `str`.
    #[inline]
    pub fn ty_unsized(&mut self) -> Ty {
        if self.trees.on {
            self.ty_said()
        } else if self.marking {
            self.ty_marked()
        } else {
            self.ty_unsized1()
        }
    }
    /// Within a type that binds lifetimes: which slots the type at the cursor has.
    #[cold]
    #[inline(never)]
    pub(super) fn ty_marked(&mut self) -> Ty {
        let (at, t) = (self.slot_here(), self.t());
        let own = !matches!(t.kind(), k::LT | k::SHL | k::IDENT | k::PATH)
            && !(t.kind() == k::KW && matches!(t.payload(), s::SELFTY | s::CRATE | s::SELF | s::SUPER | s::IMPL))
            && !crate::mac::dollar(t);
        self.nominal_ty = false;
        let r = self.ty_unsized1();
        // Texts elsewhere, such as that of a default, are read without it.
        self.marking = true;
        let plain = own || std::mem::take(&mut self.nominal_ty);
        self.slot_type(at, r, plain);
        r
    }
    /// The object that a pointer leads to.
    fn dyn_behind(&mut self) -> Ty {
        if self.trees.on {
            return self.a_node(Self::dyn_behind1);
        }
        self.dyn_behind1()
    }
    fn dyn_behind1(&mut self) -> Ty {
        if !self.marking {
            return self.dyn_ty(true);
        }
        let at = self.slot_here();
        let r = self.dyn_ty(true);
        self.marking = true;
        self.slot_type(at, r, true);
        r
    }
    pub(super) fn ty_unsized1(&mut self) -> Ty {
        if crate::par::here() < self.low {
            self.deep();
        }
        let t = self.t();
        let start = self.p;
        match t.kind() {
            k::AND | k::ANDAND => {
                self.p += 1;
                if self.marking && t == k::ANDAND {
                    self.slot_ref(false);
                }
                let named = self.t().kind() == k::LIFE;
                if self.trees.on {
                    if t == k::ANDAND {
                        self.trees.life(said::Life::LeftOut);
                    }
                    if !named {
                        self.trees.life(said::Life::LeftOut);
                    }
                }
                if named {
                    self.life();
                } else {
                    self.lf |= 2;
                }
                if self.marking {
                    self.slot_ref(named);
                }
                let m = if self.eat(kw(s::MUT)) { MUTREF } else { REF };
                let inner = if self.t() == kw(s::DYN) {
                    self.dyn_behind()
                } else {
                    self.ty_unsized()
                };
                let r = self.ptr_to(inner, m);
                if t == k::ANDAND {
                    self.ptr_to(r, REF)
                } else {
                    r
                }
            }
            k::KW if t == kw(s::UNDERSCORE) => {
                if !self.holes {
                    self.err(format!(
                        "the placeholder `_` is not allowed within types on item signatures for {}",
                        crate::mistakes::item_with(self.g, self.p)
                    ));
                }
                self.p += 1;
                if self.trees.on {
                    self.trees.is(said::Of::Hole);
                }
                self.newvar(false)
            }
            k::STAR => {
                self.p += 1;
                let m = if self.eat(kw(s::MUT)) {
                    MPTR
                } else {
                    self.want(kw(s::CONST), "`const` or `mut`");
                    CPTR
                };
                let i = if self.t() == kw(s::DYN) {
                    self.dyn_behind()
                } else {
                    self.ty_unsized()
                };
                self.ptr_to(i, m)
            }
            k::LB => {
                self.p += 1;
                let e = self.ty();
                if self.eat(k::RB) {
                    return self.slice(e);
                }
                self.want(k::SEMI, "`;`");
                self.marking = false;
                // Types in the length say nothing of the array: `[u8; size_of::<&u8>()]`.
                let saying = self.trees.hush();
                let n = self.const_usize();
                self.trees.go_on(saying);
                self.want(k::RB, "`]`");
                if !e.is_local() && !Self::ln_open(n) {
                    self.intern(Tk::Array(e, n))
                } else {
                    self.mkarr(e, n)
                }
            }
            k::LP => {
                let end = self.p + t.payload();
                self.p += 1;
                if self.p == end {
                    self.p += 1;
                    return t::UNIT;
                }
                let mut l = vec![];
                let mut comma = false;
                let q = self.p;
                while self.p < end {
                    l.push(self.ty_unsized());
                    comma = self.eat(k::COMMA); // only the last may have no size

                    if l.len() > 1 {
                        if let Some(t) = l[..l.len() - 1].iter().find(|t| self.unsized_(**t)) {
                            self.no_size(*t, q);
                        }
                    }
                    if !comma && self.p != end {
                        self.err("expected `,` or `)`");
                    }
                }
                self.p += 1;
                if l.len() == 1 && !comma {
                    if self.trees.on {
                        self.trees.same();
                    }
                    l[0]
                } else {
                    self.tuple(&l)
                }
            }
            k::BANG => {
                self.p += 1;
                t::NEVER
            }
            k::LT | k::SHL => {
                self.open_lt();
                let at = std::mem::take(&mut self.impls);
                let q = self.p;
                // The reader needs those in `<&'a M as Tr>::Item`, too.
                let marking = self.marking;
                self.marking &= self.slo.rec.is_some();
                let me = self.ty_unsized();
                let own = self.just_self(q);
                let r = if self.eat(kw(s::AS)) {
                    let n = self.binds.len();
                    let b = self.trait_ref(me);
                    if self.binds.len() != n {
                        self.err("associated item constraints are not allowed here");
                    }
                    self.impls = at;
                    self.close_gt();
                    self.want(k::PATH, "`::`");
                    let n = self.ident();
                    self.slo.own_args = marking;
                    self.item_ty(b, n, self.p - 1)
                } else {
                    self.impls = at;
                    self.close_gt();
                    self.want(k::PATH, "`::`");
                    let n = self.ident();
                    self.slo.own_args = marking;
                    self.assoc_ty(me, n, own, self.p - 1)
                };
                if self.t() == k::PATH {
                    self.err("ambiguous associated type");
                }
                r
            }
            k::KW if t == kw(s::DYN) => self.dyn_ty(false),
            k::KW if matches!(t.payload(), s::FN | s::FOR | s::UNSAFE | s::EXTERN) => {
                let was = std::mem::take(&mut self.marking);
                self.for_lifetimes();
                self.marking = was;
                if t == kw(s::FOR)
                    && !matches!(self.t(), x if x == kw(s::FN) || x == kw(s::UNSAFE) || x == kw(s::EXTERN))
                {
                    return self.bare_dyn(start);
                }
                if self.trees.on {
                    self.trees.is(said::Of::Pointer);
                }
                let u = self.eat(kw(s::UNSAFE));
                let mut c = self.eat(kw(s::EXTERN));
                let mut no = 0;
                if c {
                    no = self.g.abi_no(self.p);
                    (self.p, c) = self.g.abi(self.p);
                }
                self.want(kw(s::FN), "`fn`");
                if self.t().kind() != k::LP {
                    self.err("expected `(`");
                }
                if c && G::custom(no) {
                    if !u {
                        self.err("functions with the \"custom\" ABI must be unsafe");
                    }
                    crate::cabi::custom_sig(self.g, self.p);
                }
                if self.inbody {
                    self.g.lifes.lock().unwrap().push(self.p);
                }
                let im = std::mem::replace(&mut self.impls, 0);
                let end = self.p + self.t().payload();
                self.binder(false);
                if t == kw(s::FOR) {
                    self.bind_names(start + 1);
                }
                self.slot_args();
                let mut l = self.ty_list(true);
                self.slot_out();
                let v = {
                    let e = end - (self.g.tok(end - 1) == k::COMMA) as u32;
                    self.g.tok(e - 1) == half::DOT && self.g.tok(e - 2) == k::DOT2
                };
                if v && !c {
                    fail(end - 1, "C-variadic functions must have a compatible calling convention, like `C`");
                }
                let ret = self.p + 1;
                // `str` there is one of the marks behind the result.
                l.push(if self.eat(k::ARROW) {
                    self.lf |= 1;
                    let r = self.ty_unsized();
                    if r == t::CABI {
                        self.no_size(r, ret);
                    }
                    r
                } else {
                    t::UNIT
                });
                let n = l.len() + c as usize + 2 * u as usize + 4 * v as usize + if c { no } else { 0 };
                l.resize(n, t::CABI);
                self.impls = im;
                let m = self.binder_end();
                let l = self.tuple(&l);
                self.mkfnptr(l, m)
            }
            k::IDENT | k::KW | k::PATH if t != k::PATH || !self.at_mac_path() => {
                self.p += 1;
                let sym = t.payload();
                if t == k::PATH {
                } else if self.t() != k::PATH {
                    if !self.psc.is_empty() {
                        if let Some(x) = self.room.psc.iter().rev().find(|x| x.0 == sym).filter(|x| {
                            x.2 == cgen::NO_CONST
                                || !matches!(dk(self.first(self.room.module, sym, 0)), d::TYPE | d::ALIAS)
                        }) {
                            if x.2 != cgen::NO_CONST {
                                if self.room.argat != start || !matches!(self.t(), k::COMMA | k::GT | k::SHR) {
                                    fail(
                                        start,
                                        format!(
                                            "cannot find type `{}` in this scope: it is a const parameter",
                                            self.g.name(sym)
                                        ),
                                    );
                                }
                                self.room.cargs = true;
                            }
                            let r = x.1;
                            if self.trees.on && self.trees.params {
                                self.trees.is(said::Of::Param(r.param_number()));
                            } else if self.trees.on && sym == s::SELFTY {
                                self.trees.is(said::Of::This);
                            }
                            return r;
                        }
                    }
                    if sym == s::SELFTY && self.self_ty != Ty::NONE {
                        if self.trees.on {
                            self.trees.is(said::Of::This);
                        }
                        return self.self_ty;
                    }
                    if sym != s::SELFTY && !self.at_lt(0) {
                        let m = if start >= self.sited {
                            self.g.near(start, if self.home == NONE { self.module } else { self.home }, sym)
                        } else {
                            self.module
                        };
                        let cur = self.first(m, sym, 0);
                        if dk(cur) == d::TYPE && !self.marking && !self.trees.on {
                            return if di(cur) < t::NPRIM as usize {
                                cur.ty()
                            } else {
                                self.apply(start, cur.ty(), &[])
                            };
                        }
                    }
                } else {
                    let me = if sym == s::SELFTY && self.self_ty != Ty::NONE {
                        Some(self.self_ty)
                    } else {
                        self.psc.iter().rev().find(|x| x.0 == sym && x.2 == cgen::NO_CONST).map(|x| x.1)
                    };
                    if let Some(me) = me {
                        self.slo.own_args = std::mem::take(&mut self.marking);
                        self.p += 1;
                        let n = self.ident();
                        let r = self.assoc_ty(me, n, sym == s::SELFTY, self.p - 1);
                        if self.t() == k::PATH {
                            self.err("ambiguous associated type");
                        }
                        return r;
                    }
                }
                if sym == s::DYN && self.ident_dyn(start) {
                    self.p = start;
                    let near = matches!(self.g.tok(start - 1).kind(), k::AND | k::ANDAND | k::LIFE)
                        || self.g.tok(start - 1) == kw(s::MUT);
                    let r = self.dyn_ty(near);
                    self.nominal_ty = true;
                    return r;
                }
                let cur = self.tpath(t);
                if self.t() == k::BANG && self.g.tok(self.p - 1).kind() == k::MACID {
                    self.p = start;
                    let r = self.mac_ty_said(); // what it stands for was read as a type of its own

                    self.nominal_ty = true;
                    return r;
                }
                if dk(cur) == d::TRAIT {
                    return self.bare_dyn(start);
                }
                if self.trees.on && !(self.at_lt(0) && self.peek(1).kind() == k::LIFE) {
                    match dk(cur) {
                        d::TYPE => {
                            if let Some(a) = self.adt_of(cur.ty()) {
                                self.said_left_out(self.g.adts[a].lt);
                            }
                        }
                        d::ALIAS => self.said_left_out(self.g.aliases[AliasId::of(cur)].lt),
                        _ => {}
                    }
                }
                if self.marking && dk(cur) == d::TYPE && !(self.at_lt(0) && self.peek(1).kind() == k::LIFE) {
                    if let Some(a) = self.adt_of(cur.ty()) {
                        let lt = self.g.adts[a].lt;
                        self.slots_left_out(lt);
                    }
                }
                if self.marking && dk(cur) == d::ALIAS && !(self.at_lt(0) && self.peek(1).kind() == k::LIFE) {
                    let lt = self.g.aliases[AliasId::of(cur)].lt;
                    self.slots_left_out(lt);
                }
                let l = if self.at_lt(0) {
                    let n = self.binds.len();
                    self.argof = cur;
                    let l = self.targ_list();
                    if self.binds.len() != n {
                        self.no_constraints(start);
                    }
                    if l.is_empty()
                        && dk(cur) == d::TYPE
                        && di(cur) < t::NPRIM as usize
                        && self.g.tok(self.p - 2) != k::LT
                    {
                        fail(
                            start + 2,
                            format!("type arguments are not allowed on builtin type `{}`", self.g.tyname(cur.ty())),
                        );
                    }
                    l
                } else {
                    vec![]
                };
                let marking = std::mem::take(&mut self.marking);
                self.nominal_ty = dk(cur) == d::TYPE;
                match dk(cur) {
                    d::TYPE => {
                        if di(cur) < t::NPRIM as usize && l.is_empty() {
                            cur.ty()
                        } else {
                            // The defaults that it reads say nothing here.
                            let saying = self.trees.hush();
                            let r = self.apply(start, cur.ty(), &l);
                            self.trees.go_on(saying);
                            // The type of a const parameter may have been read on the way.
                            self.nominal_ty = true;
                            r
                        }
                    }
                    d::ALIAS => {
                        let types = if marking { l.clone() } else { vec![] };
                        let saying = self.trees.hush();
                        let args = if saying.on { self.tuple(&l) } else { t::UNIT };
                        let r = self.applied_alias(AliasId::of(cur), l, start, false);
                        self.trees.go_on(saying);
                        if saying.on {
                            self.trees.is(said::Of::Alias { it: AliasId::of(cur), args });
                        }
                        self.nominal_ty = false;
                        if marking {
                            (self.slo.alias, self.slo.alias_types) = (Some(AliasId::of(cur)), types);
                        }
                        r
                    }
                    d::MOD if self.p == start + 1 && dk(prim(self.g.tok(start).payload())) == d::TYPE => {
                        prim(self.g.tok(start).payload()).ty()
                    }
                    _ if self.argat == start && matches!(self.t(), k::COMMA | k::GT | k::SHR) => {
                        self.p = start;
                        let (of, i) = self.argin;
                        self.carg(of, i)
                    }
                    _ if t == kw(s::IMPL) => self.impl_ty(start),
                    _ => self.not_found(start, "type"),
                }
            }
            k::ODD if odd::wrongs(t) != 0 => {
                self.p += odd::wrongs(t);
                self.g.wrong_type()
            }
            _ => self.mac_ty_said(),
        }
    }

    /// The path at `q` is not one of a trait and says what an associated type is.
    #[cold]
    pub(crate) fn no_constraints(&self, q: u32) -> ! {
        let end = (q..self.p)
            .find(|i| self.g.tok(*i).kind() == k::IDENT && self.g.tok(*i + 1) == k::EQ)
            .unwrap_or(q);
        fail(end, "associated item constraints are not allowed here")
    }
    /// Rest of a path to a type or trait whose first token `t` was consumed.
    pub(super) fn tpath(&mut self, t: u32) -> Def {
        if self.p > self.sited {
            self.p -= 1;
            return self.at_site(|s| {
                s.p += 1;
                s.tpath1(t)
            });
        }
        self.tpath1(t)
    }
    #[inline(never)]
    fn tpath1(&mut self, t: u32) -> Def {
        let sym = t.payload();
        let mut cur = if t == k::PATH {
            let n = self.ident();
            self.g.colons(self.module, self.p - 1, n, 0)
        } else if sym == s::SELFTY {
            if self.self_ty == Ty::NONE || mods(self.self_ty) != 0 {
                if crate::spans::in_head_of_impl(self.g, self.p - 1) {
                    fail(self.p - 1, "`Self` is not valid in the self type of an impl block");
                }
                CompileError::new(self.p - 1, "cannot find type `Self` in this scope")
                    .with_code(411)
                    .raise();
            }
            self.self_ty.def()
        } else {
            self.first(self.module, sym, 0)
        };
        if self.g.modules[self.module as usize].globs != 0 && t.kind() == k::IDENT {
            self.using(cur, self.p - 1);
        }
        let mut sup = t == kw(s::SUPER) || t == kw(s::SELF);
        while self.t() == k::PATH {
            if self.at_lt(1) || self.peek(1).kind() == k::LP {
                self.p += 1;
                break;
            }
            let t = self.peek(1);
            self.p += 2;
            if sup && t == kw(s::SUPER) {
                cur = self.up(cur);
                continue;
            }
            sup = false;
            if cur.is_none() {
                break;
            }
            cur = self.member(cur, t.payload(), 0);
        }
        cur
    }

    // ------------------------------------------------------------ functions
    /// Parses a signature. Parameter types are appended to `out`; `params` is relative to it until
    /// the caller publishes the list, so that workers touch the shared table once per batch.
    /// Is the parameter at the cursor but a type?
    #[cold]
    #[inline(never)]
    pub(super) fn unnamed(&self) -> bool {
        if self.g.crate_at(self.p).edition != "2015" && !(self.p > crate::X0 && self.g.edition_of(self.p - 1) == "2015")
        {
            return false;
        }
        let behind = match self.t().kind() {
            k::LP | k::LB => crate::lint::close(self.g, self.p) + 1,
            _ => self.p + 1,
        };
        // `(a, b): T` or `S { .. }: T`.
        if self.g.tok(behind) == k::COLON && behind > self.p + 1
            || self.t().kind() == k::IDENT && self.g.tok(behind).kind() == k::LC
        {
            self.err("patterns aren't allowed in methods without bodies");
        }
        // `&x: T`, `&&x: T` and `mut x: T` have a name. Any other pattern is read as a type.
        let q = self.p + (matches!(self.t().kind(), k::AND | k::ANDAND) || self.t() == kw(s::MUT)) as u32;
        let name = self.g.tok(q).kind() == k::IDENT
            || matches!(self.g.tok(q), t if t == kw(s::UNDERSCORE) || t == kw(s::SELF));
        !(name && self.g.tok(q + 1) == k::COLON)
    }
    /// A parameter at the cursor of a fn without a body, one of a trait if `tr`, is no name.
    #[cold]
    fn pattern_without_body(&self, tr: bool) {
        if !tr {
            CompileError::new(self.p, "patterns aren't allowed in foreign function declarations")
                .marking(crate::marks::Extent::Pattern)
                .raise();
        }
        // For `mut x` that is a lint for rustc, `patterns_in_fns_without_body`, which denies it.
        self.err("patterns aren't allowed in functions without bodies");
    }
    pub fn signature(&mut self, f: FnId, out: &mut Vec<Ty>) {
        let g = self.g;
        let fun = g.fns.at(f);
        if matches!(fun.code.get(), FnCode::Start(_) | FnCode::Lost) {
            fun.params = List::EMPTY;
            return;
        }
        (self.p, self.module, self.self_ty) = (fun.sig, fun.module, fun.self_ty);
        let tr = fun.of_trait().is_some();
        if fun.igt | fun.gt != 0 || tr {
            let (a, b) = self.generics(fun.igt, fun.gt, tr);
            (fun.nig, fun.np) = (a as u16, b as u16);
        }
        if fun.igt | fun.gt != 0 || !fun.home.is_own() || fun.nb != 0 {
            self.scope_item(fun.home);
            (self.kb, self.pl, self.wh) = ((fun.b0, fun.nb as u32), fun.gt, fun.sig);
        } else {
            self.wh = fun.sig;
        }
        let end = self.p + self.t().payload();
        self.p += 1;
        let base = out.len();
        (self.rlx, self.szd, self.lf, self.forever) = (0, 0, 0, false);
        let mut n = 0;
        self.impls = if !fun.has_body() && fun.home.is_own() {
            0
        } else {
            opaque::ARG
        };
        while self.p < end {
            if self.t() == k::HASH {
                self.param_attrs(end);
                continue;
            }
            if n == 255 {
                self.err("too many parameters");
            }
            if n == 0 && fun.self_ty != Ty::NONE {
                let q = self.p;
                let mut m = 0;
                if self.eat(k::AND) {
                    m = REF;
                    if self.t().kind() == k::LIFE {
                        self.life();
                    }
                    if self.eat(kw(s::MUT)) {
                        m = MUTREF;
                    }
                } else if self.eat(kw(s::MUT)) && !fun.has_body() && self.t() == kw(s::SELF) {
                    fail(self.p - 1, "patterns aren't allowed in functions without bodies");
                }
                if self.eat(kw(s::SELF)) {
                    if m == 0
                        && fun.has_body()
                        && self.t() != k::COLON
                        && self.unsized_(fun.self_ty)
                        && !self.has_feat(crate::mac::UNSZ)
                        && !self.granted(self.lang_tr(La::TSIZED), fun.self_ty)
                    {
                        self.no_size(fun.self_ty, q);
                    }
                    fun.has_self = true;
                    let t = if m == 0 && self.eat(k::COLON) {
                        self.self_type(fun)
                    } else if m == 0 {
                        fun.self_ty
                    } else {
                        g.ptr_to(fun.self_ty, m)
                    };
                    out.push(t);
                    n = 1;
                    if !self.eat(k::COMMA) && self.p != end && self.t() != k::PATH {
                        self.err("expected `,` or `)`");
                    }
                    continue;
                }
                self.p = q;
            }
            let dots = |s: &Self| s.t() == k::DOT2 && s.peek(1) == half::DOT;
            if dots(self) {
                self.variadic(fun, end);
                continue;
            }
            // `fn f(u8);` in a trait, before 2018.
            let anon = (!fun.has_body() || tr) && self.peek(1) != k::COLON && self.t().kind() != k::NTO && {
                let a = tr && self.unnamed();
                if !a && !fun.has_body() {
                    self.pattern_without_body(tr);
                }
                a
            };
            if !anon {
                self.skip_to(k::COLON);
                self.p += 1;
                if dots(self) {
                    self.variadic(fun, end);
                    continue;
                }
            }
            // Without a body nothing is passed.
            let t = if !fun.has_body() || self.has_feat(crate::mac::UNSZ) && !fun.asyn {
                self.ty_unsized()
            } else {
                self.ty()
            };
            out.push(t);
            n += 1;
            if !self.eat(k::COMMA) && self.p != end {
                self.err("expected `,` or `)`");
            }
        }
        self.impls = 0;
        if g.feat(crate::mac::UNBOXED)
            && g.rust_call(fun)
            && !(n == 1 + fun.has_self as u32 && {
                let t = out[out.len() - 1];
                t == t::UNIT
                    || t.is_local()
                    || mods(t) == 0 && matches!(g.itself(t), Some(Tk::Tuple(..) | Tk::Param(_) | Tk::Proj(..)))
            })
        {
            fail(fun.sig, "functions with the \"rust-call\" ABI must take a single non-self tuple argument");
        }
        if !self.apb.is_empty() || self.psc.len() > fun.np as usize {
            (fun.np, fun.anon) = (self.psc.len() as u16, true);
        }
        if g.feat(crate::mac::SPLAT) {
            let i = g.splat(fun, true);
            if i != NONE
                && !{
                    let t = out[base + i as usize];
                    t == t::UNIT
                        || t.is_local()
                        || mods(t) == 0 && matches!(g.itself(t), Some(Tk::Tuple(..) | Tk::Param(_) | Tk::Proj(..)))
                }
            {
                fail(fun.sig, "cannot use `rustc_splat` attribute; the splatted argument type must be a tuple or unit");
            }
        }
        self.p += 1;
        (self.impls, self.chain) = (if !fun.has_body() { 0 } else { opaque::RET }, (f, Maybe::NONE));
        // What is left out in the result needs a look at the parameters, but mostly `&self` says what it is.
        self.lf &= 1;
        let mut own = t::UNIT;
        fun.ret = if self.eat(k::ARROW) {
            let at = self.p;
            if tr {
                self.impls = opaque::TRET;
            }
            let t = if !fun.has_body() { self.ty_unsized() } else { self.ty() };
            // The body defines an opaque type as that of any fn does.
            if tr && fun.has_body() && self.impls & opaque::MET != 0 {
                (self.p, self.impls) = (at, opaque::RET);
                own = self.ty();
            } else {
                own = t;
            }
            t
        } else {
            t::UNIT
        };
        if fun.asyn {
            fun.ret =
                self.future_of(fun.ret, fun.sig, g.flow_of(fun), tr, if !fun.has_body() { Ty::NONE } else { own });
        }
        (self.impls, fun.opaques) = (0, self.chain.1);
        if fun.opaques.is_some() && fun.cabi {
            fail(fun.sig, "unsupported: `impl Trait` in the signature of an extern fn");
        }
        let hid = |t: &Ty| !t.is_local() && g.nature(t.base()).has_any(Nature::HIDDEN);
        if hid(&fun.ret) || out[base..].iter().any(hid) {
            self.leak(fun, &out[base..]);
        }
        if fun.has_body() && self.t().kind() != k::LC && self.t() != kw(s::WHERE) {
            if self.t() == k::LT {
                self.no_constraint_of_self();
            }
            if self.t().kind() == k::IDENT && g.name(self.t().payload()).starts_with("contract_") {
                self.gate("contracts_internals", "contract internal machinery is for internal use only");
            }
            if self.t() == k::COLON {
                self.err("return types are denoted using `->`");
            }
            let found = crate::wording::token(g, self.p);
            let arrow = if g.tok(self.p - 1).kind() == k::RP {
                "`->`, `where`, or `{`"
            } else {
                "`where` or `{`"
            };
            self.err(format!("expected one of {arrow}, found {found}"));
        }
        if fun.code == FnCodeBits::NONE && self.t() != k::SEMI && self.t() != kw(s::WHERE) {
            self.err("expected one of `;`, `where`, or `{`");
        }
        if self.lf == 2 && fun.has_self && g.tok(fun.sig + 1) == k::AND {
            self.lf = 0;
        }
        let own = self.rlx;
        self.rlx |= self.rlx_around(fun);
        if fun.gt != 0 || fun.anon || self.rlx != 0 || self.t() == kw(s::WHERE) {
            self.fn_bounds(f, &out[base..]);
        }
        self.rlx = own;
        fun.forever = self.forever;
        fun.still = self.lf == 0
            && fun.np == 0
            && fun.opaques.is_none()
            && !self.forever
            && out[base..]
                .iter()
                .chain([&fun.ret])
                .all(|t| t.is_prim() || g.life_slots(*t) == 0);
        if self.lf != 0
            || fun.anon
            || matches!(g.tok(fun.sig - 1), k::GT | k::SHR)
                && (fun.gt == 0 || g.tok((fun.gt & !GC) + 1).kind() == k::LIFE)
        {
            g.note_life(LifeIn::Fn, f.row());
        }
    }
    /// `Self<N = u8>`, at the `<`.
    #[cold]
    fn no_constraint_of_self(&self) {
        if self.g.tok(self.p + 1).kind() == k::IDENT && self.g.tok(self.p + 2) == k::EQ {
            fail(self.p + 1, "associated item constraints are not allowed here");
        }
    }
    /// `...` at the cursor, which must be the last parameter.
    #[cold]
    pub(super) fn variadic(&mut self, fun: &mut Func, end: u32) {
        if fun.has_body() && fun.cabi {
            self.varargs(fun);
        } else if !fun.cabi {
            self.err(
                "only foreign, `unsafe extern \"C\"`, or `unsafe extern \"C-unwind\"` functions may have a \
                C-variadic arg",
            );
        }
        let q = self.p;
        self.p += 2;
        self.eat(k::COMMA);
        if self.p != end {
            fail(q, "`...` must be the last argument of a C-variadic function");
        }
        fun.vari = true;
    }
    /// A definition with `...`, at the cursor: may it be one?
    #[cold]
    fn varargs(&mut self, fun: &Func) {
        if self.g.tok(self.p - 1) != k::COLON {
            self.err("missing pattern for `...` argument");
        }
        if fun.asyn {
            self.err("functions cannot be both `async` and C-variadic");
        }
        if !fun.unsaf {
            self.err("functions with a C variable argument list must be unsafe");
        }
        if fun.konst && !self.g.writes("const_c_variadic") {
            self.err("c-variadic const function definitions are unstable");
        }
        let abi = ABIS[self.g.fn_marks(fun) >> 3];
        if !matches!(abi, "C" | "C-unwind") && !self.g.nakeds.lock().unwrap().contains(&fun.body()) {
            self.err(format!("`...` is not supported for `extern \"{abi}\"` functions"));
        }
        if self.g.lang[La::VALIST as usize].peek() == 0 {
            self.err("unsupported: C-variadic functions without the core of Rust");
        }
    }
    /// Gives what `...` stands for in a body its name: the parameter is at the cursor.
    #[cold]
    #[inline(never)]
    pub(super) fn rest_param(&mut self) {
        let g = self.g;
        while self.t() == k::HASH {
            self.param_attrs(u32::MAX);
        }
        let ty = g.adts[self.lang_adt(La::VALIST)].ty;
        let ty = self.apply(self.p, ty, &[]);
        let d = self.memlocal(ty);
        // What the prologue leaves there, see `cabi::c_params`.
        if g.target.arch == crate::target::Arch::X64 {
            let a = self.mkarr(t::I64, Len::of(24));
            let a = self.memlocal(a);
            self.b.params.push(ri(a.p) as u32 | REST);
            for (to, from) in [(8, 0), (0, 8)] {
                let v = self.load(t::I64, a.p, from);
                self.store(t::I64, d.p, to, v);
            }
            let v = self.addr(a.p, 16);
            self.store(t::USIZE, d.p, 16, v);
        } else {
            let l = self.newlocal(t::USIZE, 0);
            self.b.params.push(l | REST);
            self.store(t::USIZE, d.p, 0, mk(LOC, l));
        }
        let v = L(d.p, 0);
        self.declare(ty, v, true);
        let q = if self.t() == kw(s::MUT) { self.p + 1 } else { self.p };
        let nt = g.tok(q);
        if nt.kind() == k::IDENT && g.tok(q + 1) == k::COLON && self.binds(nt.payload()) {
            if q == self.p {
                self.bound_alone(q, nt.payload(), ty);
            }
            let n = self.bsym(q, nt.payload());
            self.bound_at = q;
            self.push_var(n, ty, v);
        } else {
            self.bind_base = self.undo.len();
            let q = self.p;
            let (b0, k0) = (self.pends(), self.pn.len());
            self.pat1(E::new(ty, v), 0, 0);
            self.irrefutable(ty, k0, q, exh::PARAM);
            self.matched(b0);
        }
    }
    /// The type after `self:`.
    #[cold]
    pub(super) fn self_type(&mut self, fun: &Func) -> Ty {
        let q = self.p;
        let t = if !fun.has_body() { self.ty_unsized() } else { self.ty() };
        if t == fun.self_ty || mods(t) != 0 && self.der(t).1 == fun.self_ty && self.der(t).0 <= MUTREF {
            return t;
        }
        // That each step has a `Deref` is checked once impls are known.
        self.g.mark(fun.name, ODD);
        self.g.odds.lock().unwrap().push((q, t, fun.self_ty));
        t
    }
    /// Notes that a fn is visible in more places than a type in its signature.
    #[cold]
    pub(super) fn leak(&self, fun: &mut Func, l: &[Ty]) {
        let g = self.g;
        let v = match fun.of_trait() {
            Some(t) => {
                let t = &g.traits[t];
                g.names.get(t.module, t.name).tvis
            }
            _ if !fun.home.is_own() => return,
            _ if fun.self_ty != Ty::NONE => fun.vis,
            _ => g.names.get(fun.module, fun.name).vvis,
        };
        // As a module this would be one far behind the table.
        assert!(v & LEAK == 0);
        if l.iter().chain([&fun.ret]).any(|t| g.hidden(*t, v).is_some()) {
            fun.vis |= LEAK;
        }
    }
}
