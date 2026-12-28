//! Bounds and lifetimes as they are written, `where`, and what a body may assume by them. Whether something holds is
//! for prove.rs.
use super::*;

impl<'g> Fx<'g> {
    /// `G::asks_size` of the bounds in scope, which may have types of this body.
    #[cold]
    pub(super) fn env_asks_size(&self, t: Ty) -> bool {
        let g = self.g;
        self.env.iter().any(|b| {
            b.tr.is_trait()
                && g.ends_in(self.trself(b.tr.expect_trait(), b.args), t)
                && (b.tr == g.lang_tr(La::TSIZED) || g.self_sized(b.tr.expect_trait()))
        })
    }
    /// Reads `Trait<..>`, applied to `me`.
    pub fn trait_ref(&mut self, me: Ty) -> Bound {
        self.trait_ref0(me, false)
    }
    /// The same as the trait and its arguments.
    pub fn trait_of_ref(&mut self, me: Ty) -> (TraitId, Ty) {
        let b = self.trait_ref(me);
        (b.tr.expect_trait(), b.args)
    }
    /// The path from `start` to the cursor names `def`, which is no trait.
    #[cold]
    fn no_trait(&self, start: u32, def: Def) -> ! {
        let g = self.g;
        let name = g.name(g.tok(self.p - 1).payload());
        if def.is_none() {
            // There is a macro of that name.
            let is_derive = crate::similar_macros::DERIVES.contains(&&name[..]);
            CompileError::new(start, format!("cannot find trait `{name}` in this scope"))
                .with_code(if is_derive { 404 } else { 405 })
                .raise();
        }
        if !matches!(dk(def), d::MOD | d::TYPE | d::VARIANT | d::ALIAS | d::ATYPE) {
            CompileError::new(start, format!("cannot find trait `{name}` in this scope"))
                .with_code(404)
                .raise();
        }
        if dk(def) == d::MOD && self.t() == k::LT {
            CompileError::new(self.p + 1, format!("type arguments are not allowed on module `{name}`"))
                .beside(self.p - 1, crate::marks::Extent::Token, format!("not allowed on module `{name}`"))
                .raise();
        }
        let kind = crate::wording::kind_of_def(g, def);
        let path = self.path_text(start, self.p);
        let path = path.trim_start_matches("::");
        if path == "Self" {
            fail(start, "expected trait, found self type `Self`");
        }
        let label = if dk(def) == d::ALIAS {
            "type aliases cannot be used as traits"
        } else {
            "not a trait"
        };
        CompileError::new(start, format!("expected trait, found {kind} `{path}`"))
            .label(label)
            .raise()
    }
    /// `value`: in the path of a value, where `Fn<(A,)>` needs no feature.
    pub(super) fn trait_ref0(&mut self, me: Ty, value: bool) -> Bound {
        let start = self.p;
        let t = self.t();
        if !matches!(t.kind(), k::IDENT | k::KW | k::PATH) {
            self.err("expected trait");
        }
        self.p += 1;
        if t.kind() == k::IDENT && self.t() != k::PATH && self.psc.iter().any(|x| x.0 == t.payload()) {
            fail(start, format!("expected trait, found type parameter `{}`", self.g.name(t.payload())));
        }
        let cur = self.tpath(t);
        if dk(cur) != d::TRAIT {
            self.no_trait(start, cur);
        }
        let tr = TraitId::at(di(cur) as u32);
        if self.puts_off.constants() && self.g.traits[tr].state != BoundsAre::Read {
            self.trait_first(tr);
        }
        let old = self.binds.len();
        let fns = is_fn_trait(tr)
            || matches!(self.t().kind(), k::LP | k::LT) && self.async_fns(tr)
            || self.t().kind() == k::LP && self.has_feat(crate::mac::UNBOXED);
        if self.trees.on && !(self.at_lt(0) && self.peek(1).kind() == k::LIFE) {
            self.said_left_out(self.g.traits[tr].lt);
        }
        if self.marking && !(self.at_lt(0) && self.peek(1).kind() == k::LIFE) {
            self.slots_left_out(self.g.traits[tr].lt);
        }
        let mut calls = false;
        let l = if self.at_lt(0) {
            if fns && !value && !self.g.in_core(self.module) {
                self.g.needs(start, crate::mac::UNBOXED);
            }
            self.argof = cur;
            self.targ_list()
        } else if fns && self.t().kind() == k::LP {
            self.no_lifetimes_here(tr, start);
            let im = std::mem::replace(&mut self.impls, 0);
            let mk = self.marking;
            if mk {
                self.slot_args();
            }
            let a = self.ty_list(false);
            if mk {
                self.slot_out();
            }
            let r = if self.eat(k::ARROW) {
                self.lf |= 1;
                self.ty_unsized()
            } else {
                t::UNIT
            };
            if mk {
                self.slot_done();
            }
            self.impls = im;
            self.used = true;
            self.binds.push((s::OUTPUT, r, t::UNIT, 0));
            calls = true;
            vec![self.plist(&a)]
        } else {
            vec![]
        };
        self.trees.calls = calls;
        let mk = std::mem::take(&mut self.marking);
        let saying = self.trees.hush();
        let b = self.applied(start, tr, me, l);
        self.trees.go_on(saying);
        self.marking = mk;
        if self.binds.len() != old && old != 0 {
            fail(start, "unsupported: nested associated type constraints");
        }
        b
    }
    /// The header of an impl that is read early names trait `tr`: its bounds are read now. If they are just being read,
    /// the header has to wait.
    #[cold]
    fn trait_first(&mut self, tr: TraitId) {
        crate::decls::read_trait(self.g, tr);
        self.deferred |= self.g.traits[tr].state != BoundsAre::Read;
    }
    /// Trait `tr` is written as `Tr(A) -> B`, where its lifetimes cannot be given.
    fn no_lifetimes_here(&self, tr: TraitId, tk: u32) {
        let t = &self.g.traits[tr];
        if t.lt != 0 && !self.g.in_core(t.module) {
            let takes = crate::wording::lifetimes(self.g, t.lt);
            crate::wording::wrong_count(tk, "trait", "", "lifetime", (takes, takes), 0).raise();
        }
    }
    /// Is the lifetime at the cursor written `'r#name`? The lexer does not say.
    #[cold]
    pub(super) fn raw_life(&self) -> bool {
        let q = self.g.srcpos(self.p);
        self.g.src[self.g.offset(q)..].starts_with(b"'r#")
    }
    /// Skips `for<'a>`: lifetimes are not checked.
    /// Reads a lifetime.
    #[inline(never)]
    pub(super) fn life(&mut self) {
        if self.trees.on {
            self.said_life();
        }
        self.lf |= 1;
        self.forever |= self.t().payload() == s::STATIC;
        self.g.life(self.p);
        if self.inbody && self.t().payload() >= crate::lex::NKW {
            self.g.lifes.lock().unwrap().push(self.p);
        }
        self.p += 1;
    }
    pub(super) fn for_lifetimes(&mut self) -> bool {
        let r = self.t() == kw(s::FOR) && self.at_lt(1);
        if r {
            let q = self.p + 1;
            self.lifetimes(q + 1);
            if self.marking {
                self.bind_names(q);
            }
        }
        r
    }
    /// The list of `for<..>` from `q` on, which ends behind the cursor then.
    #[cold]
    pub(super) fn lifetimes(&mut self, q: u32) {
        self.p = self.g.skip_angles(q - 1);
        let mut i = q;
        while i < self.p - 1 {
            let t = self.g.tok(i);
            if t.kind() == k::HASH {
                i = self.g.generic_attrs(i);
                continue;
            }
            if (i == q || !matches!(self.g.tok(i - 1), k::PLUS | k::COLON))
                && (t.kind() == k::IDENT || t == kw(s::CONST))
            {
                fail(i, "only lifetime parameters can be used in this context");
            }
            i += 1;
        }
        if let Some(q) = (q..self.p - 1)
            .find(|i| {
                if (i - q) & 1 == 0 {
                    self.g.tok(*i).kind() != k::LIFE
                } else {
                    self.g.tok(*i) != k::COMMA
                }
            })
            .filter(|q| self.g.tok(*q).kind() == k::LIFE || matches!(self.g.tok(*q), k::PLUS | k::COLON))
        {
            if self.g.tok(q) == k::COLON && self.g.tok(q + 1).kind() == k::LIFE {
                fail(q + 1, "bounds cannot be used in this context");
            }
            if self.g.tok(q) == k::COLON {
                return self.g.life_bounds(q + 1);
            }
            fail(q, "expected one of `,`, `:`, or `>`");
        }
    }
    /// `(T, U)`, as a list.
    pub(super) fn ty_list(&mut self, vari: bool) -> Vec<Ty> {
        let end = self.p + self.t().payload();
        self.p += 1;
        let mut l = vec![];
        while self.p < end {
            if self.t() == k::HASH {
                self.elem();
                continue;
            }
            if self.marking {
                self.slot_arg(l.len() as u32);
            }
            // Names of parameters mean nothing.
            if self.peek(1) == k::COLON && (self.t().kind() == k::IDENT || self.t() == kw(s::UNDERSCORE)) {
                if !vari {
                    self.g.gate(self.p, "named_fn_trait_parameters");
                }
                self.p += 2;
            }
            if vari && self.t() == k::DOT2 && self.peek(1) == half::DOT {
                let q = self.p;
                self.p += 2;
                self.eat(k::COMMA);
                if self.p != end {
                    fail(q, "`...` must be the last argument of a C-variadic function");
                }
                break;
            }
            l.push(self.ty_unsized());
            if !self.eat(k::COMMA) && self.p != end {
                self.err("expected `,` or `)`");
            }
        }
        self.p = end + 1;
        l
    }
    /// Is the token `n` ahead a `<`, or the first or second half of a `<<`?
    #[inline]
    pub(crate) fn at_lt(&self, n: u32) -> bool {
        matches!(self.peek(n), k::LT | k::SHL)
    }
    /// Consumes one `<` at which the cursor is.
    pub(super) fn open_lt(&mut self) {
        self.eqp = NONE;
        if self.t() == k::SHL {
            self.halfo = !self.halfo;
            if self.halfo {
                return;
            }
        }
        self.p += 1;
    }
    pub(super) fn applied(&mut self, tk: u32, tr: TraitId, me: Ty, mut l: Vec<Ty>) -> Bound {
        let np = {
            let x = &self.g.traits[tr];
            if x.lt != 0 {
                self.lf |= 1;
            }
            x.np
        };
        if (l.len() as u32) + 1 < np {
            let t = self.g.traits[tr];
            self.defaults(t.gt, t.module, Some(me), &mut l);
        }
        if l.len() as u32 + 1 != np {
            let t = &self.g.traits[tr];
            let takes = crate::wording::takes(self.g, t.gt);
            crate::wording::wrong_count(tk, "trait", self.g.name(t.name), "generic", takes, l.len() as u32).raise();
        }
        if np == 1 {
            return Bound { tr: tr.into(), args: me };
        }
        let (gt, m) = {
            let x = &self.g.traits[tr];
            (x.gt, x.module)
        };
        self.fit(gt, m, &mut l, tk);
        l.insert(0, me);
        Bound { tr: tr.into(), args: self.tuple(&l) }
    }
    /// `T: Sized` was read, which outdoes `T: ?Sized`.
    pub(super) fn says_sized(&mut self, me: Ty) {
        let i = me.param_number();
        if i < 64 {
            self.szd |= 1 << i;
        }
    }
    /// The rest of `?Sized`.
    #[cold]
    pub(super) fn relax(&mut self, me: Ty) {
        let q = self.p;
        while matches!(self.t().kind(), k::IDENT | k::PATH) || self.t().kind() == k::KW && self.t() != kw(s::WHERE) {
            self.p += 1;
        }
        if self.p == q {
            self.no_ident();
        }
        self.relaxes = true;
        let i = me.param_number();
        if i < t::NPARAM {
            self.rlx |= 1u64.checked_shl(i).unwrap_or(0);
        } else if self.impls != 0 {
            self.relaxed_opaque(me);
        }
        if self.g.tok(self.p - 1) != tok(k::IDENT, s::SIZED) {
            // That there is no such trait comes first.
            if self.g.tok(q) == kw(s::FOR) {
                CompileError::new(q + 1, "`for<...>` binder should be placed before trait bound modifiers")
                    .marking(crate::marks::Extent::UpTo(self.g.skip_angles(q + 1)))
                    .beside(q - 1, crate::marks::Extent::Token, "place the `for<...>` binder before any modifiers")
                    .raise();
            }
            if self.g.tok(q).kind() != k::KW {
                self.p = q;
                self.trait_ref(me);
            }
            fail(q, "bound modifier `?` can only be applied to `Sized`");
        }
    }
    /// Reads `A + B<C>`.
    pub(super) fn bound_list(&mut self, me: Ty, out: &mut Vec<Bound>) {
        let whose = self.trees.whose.take();
        loop {
            // `Sized` holds for everything a bound can be about; what is not sized is rejected where it matters.
            let (from, mut hr, n) = (self.p, self.for_lifetimes(), out.len());
            let cst = self.const_mark();
            match self.t().kind() {
                k::LIFE => {
                    if hr {
                        self.err("`for<...>` may only modify trait bounds, not lifetime bounds");
                    }
                    self.life();
                    if let Some(whose) = &whose {
                        self.demand_lasts(whose);
                    } else if self.trees.on {
                        self.trees.lasts();
                    }
                    if self.marking {
                        self.slot_bound();
                    }
                }
                k::ODD if self.t() == odd::QUEST => {
                    self.p += 1;
                    self.relax(me);
                }
                k::ODD => self.p += odd::wrongs(self.t()),
                k::IDENT if self.t().payload() == s::SIZED && self.g.lexical(self.module, s::SIZED, 0).is_none() => {
                    self.sized |= me == t::PARAM0;
                    self.says_sized(me);
                    if me == t::NEVER || !me.is_param() {
                        if let Some(tr) = self.lang_trait(La::TSIZED) {
                            out.push(Bound { tr: tr.into(), args: me });
                        }
                    }
                    self.p += 1
                }
                k::LP => {
                    let end = self.p + self.t().payload();
                    self.p += 1;
                    if self.t() == kw(s::USE) {
                        self.err("precise capturing lists may not be parenthesized");
                    }
                    let (mut q, mut d) = (self.p, 0);
                    while q < end {
                        match self.g.tok(q).kind() {
                            k::LT => d += 1,
                            k::GT => d -= 1,
                            k::SHL => d += 2,
                            k::SHR => d -= 2,
                            k::PLUS if d == 0 => fail(q, "expected `)`, found `+`"),
                            k::LP | k::LB => q += self.g.tok(q).payload(),
                            _ => {}
                        }
                        q += 1;
                    }
                    self.trees.whose = whose.clone();
                    self.bound_list(me, out);
                    if self.p != end || matches!(self.g.tok(end - 1).kind(), k::LP | k::PLUS | k::LIFE) {
                        self.err("expected a bound and `)`");
                    }
                    self.p += 1;
                }
                k::KW if self.t() == kw(s::USE) && self.trees.alone => self.p = self.g.skip_angles(self.p + 1),
                k::KW if self.t() == kw(s::USE) => self.use_list(),
                k::IDENT | k::KW | k::NTO | k::PATH if self.t() != kw(s::WHERE) => {
                    let tk = self.p;
                    let part = self.t().kind() == k::NTO;
                    if part {
                        self.p += 1;
                    }
                    let (b, mut is) = match &whose {
                        Some(whose) => {
                            let (b, is) = self.demand_trait(whose, from);
                            (b, Some(is))
                        }
                        None => {
                            let nodes = self.trees.nodes.len();
                            let b = self.trait_ref(me);
                            if self.trees.on {
                                self.room.trees.bound_by_object(self.g, from, nodes);
                            }
                            (b, None)
                        }
                    };
                    if cst {
                        self.g.cmarks.lock().unwrap().push((tk, self.g.tok(tk - 1) == kw(s::CONST), b));
                    }
                    if cst && !self.g.traits[b.tr.expect_trait()].konst {
                        fail(
                            tk,
                            format!(
                                "`const` can only be applied to `const` traits, which `{}` is not",
                                self.g.name(self.g.traits[b.tr.expect_trait()].name)
                            ),
                        );
                    }
                    // `Fn(&T)` has a `for<'a>` that is not written.
                    if is_fn_trait(b.tr) {
                        hr |= (tk..self.p).any(|q| matches!(self.g.tok(q).kind(), k::AND | k::ANDAND | k::LIFE));
                    }
                    let sized = self.g.traits[b.tr.expect_trait()].is(La::TSIZED);
                    if part {
                        self.want(tok(k::NTC, fr::PATH), "the end of a macro fragment");
                    }
                    if sized {
                        self.sized |= me == t::PARAM0;
                        self.says_sized(me);
                        if me == t::NEVER || !me.is_param() {
                            out.push(b);
                        }
                    } else if matches!(self.g.traits[b.tr.expect_trait()].lang.get(), Some(La::PSIZED | La::MSIZED)) {
                        let i = me.param_number();
                        if i < t::NPARAM {
                            self.rlx |= 1u64.checked_shl(i).unwrap_or(0);
                        } else {
                            self.relaxes = true;
                            if self.impls != 0 {
                                self.relaxed_opaque(me);
                            }
                        }
                    } else {
                        out.push(b);
                    }
                    for (i, (sym, ty, own, at)) in std::mem::take(&mut self.binds).into_iter().enumerate() {
                        let Some((it, a)) = self.sup_type(b, sym) else {
                            fail(
                                tk,
                                format!(
                                    "associated type `{}` not found for `{}`",
                                    self.g.name(sym),
                                    self.g.name(self.g.traits[b.tr.expect_trait()].name)
                                ),
                            )
                        };
                        let a = self.bind_own(it, a, own, tk);
                        if at != 0 {
                            let n = out.len();
                            if let Some(is) = &is {
                                let of = self.proj(it, a, at);
                                self.whose_item(is, i, it, a, of);
                            }
                            self.item_bounds(it, a, at, out);
                            if me == t::PARAM0 {
                                self.implied.extend_from_slice(&out[n..]);
                            }
                            continue;
                        }
                        if !ty.is_local() && self.g.hasj(ty) {
                            self.g.own_answer(it, a, ty, tk);
                        }
                        let args = self.tuple(&[a, ty]);
                        out.push(Bound { tr: Asks::item(it), args });
                        if let Some(is) = &mut is {
                            is.items.push((it, ty));
                        }
                    }
                    if let (Some(is), Some(l)) = (is, &mut self.trees.demands) {
                        l.push(said::Demand::Is(is));
                    }
                }
                _ => return,
            }
            if hr {
                self.g.binders.lock().unwrap().extend(out[n..].iter().map(|b| (*b, from)));
            }
            if self.t() == k::ADDEQ {
                self.eqp = self.p;
                return;
            }
            if !self.eat(k::PLUS) {
                return;
            }
        }
    }
    /// Bounds in the parameter list at `<` (or 0), whose parameters are in scope.
    pub fn param_bounds(&mut self, q: u32, out: &mut Vec<Bound>, dflt: bool) {
        if q == 0 {
            return;
        }
        self.p = (q & !GC) + 1;
        loop {
            if self.t() == k::HASH {
                self.p = self.g.generic_attrs(self.p);
                continue;
            }
            let t = self.t();
            self.p += 1;
            // The type that stands for a constant is in the way of no `derive`.
            if t == kw(s::CONST) {
                let n = self.t().payload();
                let Some(me) = self.psc.iter().rev().find(|x| x.0 == n).map(|x| x.1) else {
                    self.err("expected identifier")
                };
                out.extend([Bound { tr: COPY.into(), args: me }, Bound { tr: CLONE.into(), args: me }]);
                self.demand_of_constant(me);
                self.p += 2;
                let of = self.ty();
                if self.eat(k::EQ) {
                    if matches!(self.t().kind(), k::LC | k::NTO) {
                        let q = self.p;
                        self.p += self.t().payload();
                        if self.g.tok(q).kind() == k::LC && self.p > q + 1 {
                            self.const_default(q, of);
                        }
                    } else {
                        self.literal_default(of);
                    }
                    self.p += 1;
                    self.list_goes_on();
                }
                if self.eat(k::COMMA) {
                    continue;
                }
                break;
            }
            if t.kind() != k::LIFE && t.kind() != k::IDENT {
                break;
            }
            if self.eat(k::COLON) {
                if t.kind() == k::LIFE {
                    let from = self.p - 2;
                    while self.t().kind() == k::LIFE || self.t() == k::PLUS {
                        self.lf |= 1;
                        self.forever |= self.t() == tok(k::LIFE, s::STATIC);
                        self.p += 1;
                    }
                    self.demands_of_life(from);
                } else {
                    let me = self.psc.iter().rev().find(|x| x.0 == t.payload()).unwrap().1;
                    self.whose_param(me);
                    self.bound_list(me, out);
                }
            }
            if self.at_eq() {
                if !dflt && (self.g.tok((q & !GC) - 2) == kw(s::TYPE) || !self.g.writes("invalid_type_param_default")) {
                    self.err("defaults for generic parameters are not allowed here");
                }
                if dflt && t.kind() == k::IDENT {
                    self.default_(t.payload());
                }
                self.p = self.g.skip_default(self.p + 1);
            }
            if !self.eat(k::COMMA) {
                if !matches!(self.t(), k::GT | k::SHR | k::GE | k::SHREQ) {
                    self.err(if matches!(self.t().kind(), k::LT | k::LP) {
                        "this trait takes no generic arguments, or not in this form"
                    } else {
                        "expected `,` or `>`"
                    });
                }
                break;
            }
        }
        self.half = false;
    }
    /// Behind a default.
    fn list_goes_on(&self) {
        if !matches!(self.t().kind(), k::GT | k::SHR | k::GE | k::SHREQ) && self.t() != k::COMMA {
            self.err("expected `,` or `>`");
        }
    }
    /// The default at `=` of type parameter `n` names only those before it.
    #[cold]
    fn default_(&mut self, n: u32) {
        let (q, i) = (self.p, self.psc.iter().rposition(|x| x.0 == n).unwrap());
        let l = self.psc.split_off(i);
        if self.half {
            return self.psc.extend(l);
        }
        self.p += 1;
        self.ty_unsized();
        if !self.half {
            self.list_goes_on();
        }
        self.psc.extend(l);
        (self.p, self.half, self.halfo) = (q, false, false);
    }
    /// Supertraits and `where` of a trait, from the token after its parameters.
    pub fn super_bounds(&mut self, q: u32, out: &mut Vec<Bound>) {
        self.p = q;
        let alias = matches!(self.t(), k::EQ | k::GE | k::SHREQ);
        if alias {
            self.p += 1;
            self.bound_list(t::PARAM0, out);
        } else if self.eat(k::COLON) {
            self.bound_list(t::PARAM0, out);
        }
        self.where_bounds(out);
        if self.t().kind() != if alias { k::SEMI } else { k::LC } {
            self.err(if alias { "expected `;`" } else { "expected `{`" });
        }
    }
    /// Those of an impl, in the order of rustc: what `where` says of `R::Target` is asked only if `R: Deref` holds.
    pub fn impl_bounds(&mut self, gt: u32, out: &mut Vec<Bound>) {
        let q = self.p;
        self.param_bounds(gt, out, false);
        self.p = q;
        self.where_bounds(out);
    }
    /// Reads `where ..` if the cursor is at one.
    pub fn where_bounds(&mut self, out: &mut Vec<Bound>) {
        if !self.eat(kw(s::WHERE)) {
            return;
        }
        if self.t() == k::LT
            && (self.peek(1) == k::GT
                || matches!(self.peek(1).kind(), k::LIFE | k::IDENT)
                    && matches!(self.peek(2), k::GT | k::COMMA | k::COLON | k::EQ))
        {
            self.err("generic parameters on `where` clauses are reserved for future use");
        }
        while !matches!(self.t().kind(), k::LC | k::SEMI | k::EQ) {
            if self.t().kind() == k::LIFE {
                if self.peek(1) != k::COLON {
                    fail(self.p + 1, "expected `:`");
                }
                let from = self.p;
                while matches!(self.t().kind(), k::LIFE | k::COLON | k::PLUS) {
                    self.lf |= 1;
                    self.forever |= self.t() == tok(k::LIFE, s::STATIC);
                    self.p += 1;
                }
                self.demands_of_life(from);
            } else {
                let (q, hr, n) = (self.p, self.for_lifetimes(), out.len());
                let me = self.whose_bounds(q);
                self.want(k::COLON, "`:`");
                if matches!(self.t().kind(), k::COMMA | k::LC | k::SEMI)
                    && self.own_adt.is_some_and(|a| self.g.names_adt(me, a))
                {
                    fail(q, format!("overflow evaluating whether `{}` is well-formed", self.tn(me)));
                }
                self.bound_list(me, out);
                if !me.is_local() && !self.g.hasp(me) {
                    self.closed_bounds(q, &out[n..]);
                }
                if hr {
                    self.g.binders.lock().unwrap().extend(out[n..].iter().map(|b| (*b, q)));
                }
            }
            if !self.eat(k::COMMA) {
                if !matches!(self.t().kind(), k::LC | k::SEMI) && !self.at_eq() {
                    self.err("expected `,` or `{`");
                }
                break;
            }
        }
    }
    /// Notes bounds on types without parameters, written from `q` on, that must hold: those that name a lifetime are
    /// taken for granted.
    #[cold]
    pub(super) fn closed_bounds(&self, q: u32, l: &[Bound]) {
        let g = self.g;
        // It is read again if something in it is not known yet.
        let life = |q: u32| g.tok(q).kind() == k::LIFE && g.tok(q).payload() != s::STATIC;
        // `Self` may name one in the header.
        let head = |mut q: u32| loop {
            if q == 0
                || matches!(g.tok(q), t if t == kw(s::IMPL) || t == kw(s::STRUCT) || t == kw(s::ENUM) || t == kw(s::FN)
                    || t == kw(s::TRAIT))
            {
                return false;
            }
            if life(q) {
                return true;
            }
            q -= 1;
        };
        if self.deferred
            || (q..self.p).any(|q| life(q) || g.tok(q) == kw(s::SELFTY) && head(q))
            || self.of_lib()
            || g.feature("trivial_bounds")
        {
            return;
        }
        g.flats
            .lock()
            .unwrap()
            .extend(l.iter().filter(|b| !b.args.is_local() && !g.hasp(b.args)).map(|b| (q, *b)));
    }
    /// Adds a bound to those in scope, with the supertraits it implies.
    pub fn assume(&mut self, b: Bound) {
        if let Some(b) = self.assume_only(b) {
            self.assume_implied(b);
        }
    }
    /// The bound itself, if it is new, without what follows from it.
    pub(super) fn assume_only(&mut self, b: Bound) -> Option<Bound> {
        if b.tr.is_trait() && !b.args.is_local() && self.g.hasj(b.args) {
            self.assume_first(b);
        }
        let b = Bound { tr: b.tr, args: self.nz(b.args) };
        if self.env.contains(&b) {
            return None;
        }
        self.used = true;
        if self.said || !self.saids.is_empty() {
            let n = self.env.len() as u32;
            while self.saids.last().is_some_and(|x| *x >= n) {
                self.saids.pop();
            }
            if self.said {
                self.saids.push(n);
            }
        }
        self.env.push(b);
        // What an associated type is may say more about the bounds before, as in `trait A: B<Self::T>` with `X: A<T =
        // u8>`.
        if !b.tr.is_trait() {
            for i in 0..self.env.len() - 1 {
                let a = self.env[i].args;
                if !a.is_local() && self.g.names_type(a, b.tr.expect_item()) {
                    self.env[i].args = self.nz(a);
                }
            }
            return None;
        }
        Some(b)
    }
    fn assume_implied(&mut self, b: Bound) {
        let g = self.g;
        let t = g.traits[b.tr.expect_trait()];
        let old = std::mem::replace(&mut self.implying, true);
        if b.args.is_local() {
            self.assume_more(b);
        } else {
            for s in g.bounds.slice(t.b0 as usize, t.na as usize) {
                let a = g.subst(s.args, g.trargs(b.tr.expect_trait(), &b.args));
                self.assume(Bound { tr: s.tr, args: a });
            }
        }
        self.implying = old;
    }
    /// `A: B<A>` with `trait B<A: K, C = <A as K>::K>: K`: what makes it a type is what follows from it.
    #[cold]
    fn assume_first(&mut self, b: Bound) {
        let old = std::mem::replace(&mut self.missed, 1);
        self.nz(b.args);
        if std::mem::replace(&mut self.missed, old) == 1 {
            return;
        }
        let g = self.g;
        let t = g.traits[b.tr.expect_trait()];
        for s in g.bounds.slice(t.b0 as usize, t.na as usize) {
            let a = g.subst(s.args, g.trargs(b.tr.expect_trait(), &b.args));
            if !g.hasj(a) {
                self.assume(Bound { tr: s.tr, args: a });
            }
        }
    }
    /// Those about associated types come after the ones that say what these are.
    pub fn assume_all(&mut self, l: &[Bound]) {
        self.gather(None, l);
    }
    pub(super) fn assume_anew(&mut self, l: &[Bound]) {
        let g = self.g;
        let plain = || l.iter().filter(|b| !g.hasj(b.args));
        if plain().any(|b| !b.tr.is_trait() || l.len() > 1 && g.names_types(b.tr, 0)) {
            // What an associated type is comes first: supertraits may name it. Then all bounds, before what follows
            // from them: that of `T: Foo<Iter = J>` may need `J: It`.
            for b in plain().filter(|b| !b.tr.is_trait()) {
                self.assume(*b);
            }
            let new: Vec<Bound> = plain()
                .filter(|b| b.tr.is_trait())
                .filter_map(|b| self.assume_only(*b))
                .collect();
            for b in new {
                self.assume_implied(b);
            }
        } else {
            // All before what follows from them: with `V: Has<Key<K>>, K: Tr` what `Has` asks of `Key<K>` needs the
            // second.
            let from = self.env.len();
            for b in plain() {
                self.assume_only(*b);
            }
            for i in from..self.env.len() {
                let b = self.env[i];
                if b.tr.is_trait() {
                    self.assume_implied(b);
                }
            }
        }
        let mut left: Vec<Bound> = l.iter().copied().filter(|b| g.hasj(b.args)).collect();
        let mut again = true;
        while !left.is_empty() {
            let n = left.len();
            left.retain(|b| {
                self.missed = 1;
                let a = self.nz(b.args);
                let ok = self.missed == 1;
                self.missed = 0;
                if ok {
                    self.assume(Bound { tr: b.tr, args: a });
                }
                !ok
            });
            if left.len() == n {
                let b = left[0];
                if !std::mem::take(&mut again) || !b.tr.is_trait() {
                    self.assume(b);
                    break;
                }
                self.assume_first(b);
            }
        }
    }
    /// Finds associated type `sym` of parameter `ty` through bounds that may not have been read yet.
    pub(super) fn scan(&mut self, ty: Ty, sym: u32, l: &mut Vec<(ATyId, Ty)>) {
        let (g, only) = (self.g, std::mem::take(&mut self.dfl.1));
        if let Some(own) = self.trown.filter(|_| ty == t::PARAM0) {
            let args = self.identity(own);
            let e = g.names.get(Owner::of_trait(own), sym).ty;
            if e.is_some() {
                l.push((ATyId::of(e), args));
            } else if g.traits[own].state == BoundsAre::Read {
                l.extend(self.sup_type(Bound { tr: own.into(), args }, sym));
            }
        }
        for b in g.bounds.slice(self.kb.0 as usize, self.kb.1 as usize) {
            if b.tr.is_trait() && g.trargs(b.tr.expect_trait(), &b.args)[0] == ty {
                l.extend(self.sup_type(*b, sym));
            }
        }
        let save = (self.p, self.half, self.halfo, std::mem::take(&mut self.binds));
        self.scand += 1;
        if self.scand > 32 {
            self.err("cycle in the bounds of a type parameter");
        }
        if self.supq != 0 && ty == t::PARAM0 {
            self.scan_bounds(self.supq, ty, sym, l, 0..0);
        }
        let list = |q: u32| (q & !GC, if q != 0 { g.skip_angles(q & !GC) } else { 0 });
        let own = list(self.gat);
        for (mut q, end) in
            [list(self.pl), (self.wh, u32::MAX), own, (if own.1 != 0 { g.find_where(own.1) } else { 0 }, u32::MAX)]
        {
            if q == 0 {
                continue;
            }
            if g.tok(q).kind() == k::LP {
                q = g.find_where(q + g.tok(q).payload() + 1);
                if q == 0 {
                    continue;
                }
            }
            // Each clause: subject, `:`, bounds; up to a comma outside brackets.
            let (mut d, mut first) = (0, true);
            while q < end {
                q += first as u32;
                let mut t = g.tok(q);
                // `for<'a> T: Tr<'a>`.
                let from = q;
                if first && t == kw(s::FOR) && g.tok(q + 1) == k::LT {
                    q = g.skip_angles(q + 1);
                    t = g.tok(q);
                }
                if first
                    && matches!(t.kind(), k::IDENT | k::KW)
                    && g.tok(q + 1) == k::COLON
                    && (only == 0 || only == t.payload())
                    && self.psc.iter().rev().find(|x| x.0 == t.payload()).map(|x| x.1) == Some(ty)
                {
                    self.scan_bounds(q + 2, ty, sym, l, from..q);
                }
                first = false;
                match t.kind() {
                    k::LT => d += 1,
                    k::GT | k::GE => d -= 1,
                    k::SHR | k::SHREQ => d -= 2,
                    k::SHL => d += 2,
                    k::LP | k::LB => q += t.payload(),
                    k::LC if end != u32::MAX => q += t.payload(),
                    k::COMMA if d == 0 => {
                        first = true;
                        continue;
                    }
                    k::LC | k::SEMI | k::EOF => break,
                    _ => {}
                }
                if d < 0 {
                    break;
                }
                q += 1;
            }
        }
        self.scand -= 1;
        (self.p, self.half, self.halfo, self.binds) = save;
    }
    /// The bound at `start`, on trait `tr`, has the lifetimes of the `for<..>` at `hr`: if they are among its
    /// arguments, `T::sym` does not say for which.
    #[cold]
    pub(super) fn any_life(&mut self, hr: std::ops::Range<u32>, start: u32, sym: u32, tr: TraitId) {
        let g = self.g;
        // Only the arguments of the trait count, not what is said of its types, which comes behind them: `Tr<F<'b> =
        // T>`.
        let said = |t: u32| t == k::EQ || t == k::COLON;
        let binds = |p: u32| {
            g.tok(p).kind() == k::IDENT
                && matches!(g.tok(p - 1), k::LT | k::COMMA)
                && (said(g.tok(p + 1)) || g.tok(p + 1) == k::LT && said(g.tok(g.skip_angles(p + 1))))
        };
        let end = (start + 1..self.p).find(|p| binds(*p)).unwrap_or(self.p);
        self.anylf |= g.names.get(Owner::of_trait(tr), sym).ty.is_some()
            && hr
                .into_iter()
                .any(|q| g.tok(q).kind() == k::LIFE && (start..end).any(|p| g.tok(p) == g.tok(q)));
    }
    /// `of`: the `for<..>` before the type that has these bounds.
    fn scan_bounds(&mut self, q: u32, me: Ty, sym: u32, l: &mut Vec<(ATyId, Ty)>, of: std::ops::Range<u32>) {
        (self.p, self.half, self.halfo) = (q, false, false);
        loop {
            if self.t() == odd::QUEST {
                self.p += 1;
            }
            let hr = self.p;
            let hr = if self.for_lifetimes() { hr..self.p } else { of.clone() };
            self.const_mark();
            let (t, start) = (self.t(), self.p);
            match t.kind() {
                k::LIFE => self.p += 1,
                // `?Sized`; `(Bound)`.
                k::ODD if t == odd::QUEST => {
                    self.p += 1;
                    self.for_lifetimes();
                    while matches!(self.t().kind(), k::IDENT | k::PATH | k::KW) && self.t() != kw(s::WHERE) {
                        self.p += 1;
                    }
                    if self.at_lt(0) {
                        self.p = self.g.skip_angles(self.p);
                    }
                }
                k::LP => {
                    let after = self.p + t.payload() + 1;
                    let p = self.p + 1;
                    self.scan_bounds(p, me, sym, l, hr);
                    (self.p, self.half, self.halfo) = (after, false, false);
                }
                k::IDENT | k::KW | k::PATH if t != kw(s::WHERE) => {
                    self.p += 1;
                    let cur = self.tpath(t);
                    // Read its arguments only if it is the one: they may name other associated types.
                    if dk(cur) == d::TRAIT
                        && self
                            .sup_type(Bound { tr: TraitId::at(di(cur) as u32).into(), args: Ty::NONE }, sym)
                            .is_some()
                    {
                        self.p = start;
                        let b = self.trait_ref(me);
                        self.binds.clear();
                        l.extend(self.sup_type(b, sym));
                        if !hr.is_empty() {
                            self.any_life(hr, start, sym, b.tr.expect_trait());
                        }
                    } else if self.at_lt(0) {
                        self.p = self.g.skip_angles(self.p);
                    } else if self.t().kind() == k::LP {
                        self.group_skip();
                        if self.eat(k::ARROW) {
                            self.p = self.g.skip_ty(self.p);
                        }
                    }
                }
                _ => return,
            }
            if !self.eat(k::PLUS) {
                return;
            }
        }
    }
    /// `Self: Tr` in trait `tr` itself. Its supertraits may name associated types of its parameters.
    pub fn assume_self(&mut self, tr: TraitId) {
        let g = self.g;
        let t = &g.traits[tr];
        let l = g.bounds.slice(t.b0 as usize, t.nb as usize);
        let me = Bound { tr: tr.into(), args: self.identity(tr) };
        let (sup, rest) = l.split_at(t.ns as usize);
        // Also through others: `trait A<B: Body>: E<B>` with `trait E<B: Body>: D<B::Data>`.
        if !sup.iter().any(|b| g.hasj(b.args) || !rest.is_empty() && g.supers_name(b.tr, 0)) {
            return self.assume(me);
        }
        for b in rest {
            if !g.hasj(b.args) {
                self.assume(*b);
            }
        }
        if !rest.iter().any(|b| g.hasj(b.args)) || self.env.contains(&me) {
            return self.assume(me);
        }
        // And others about its own: `trait A: B<<(Self::T,) as C>::D> where (Self::T,): C`. What needs a supertrait
        // comes later.
        self.env.push(me);
        self.used = true;
        for b in rest {
            if g.hasj(b.args) {
                let old = std::mem::replace(&mut self.missed, 1);
                let args = self.nz(b.args);
                if std::mem::replace(&mut self.missed, old) == 1 {
                    self.assume(Bound { tr: b.tr, args });
                }
            }
        }
        for b in &l[..t.na as usize] {
            self.assume(*b);
        }
    }
    /// The bounds a fn may rely on.
    pub(super) fn assume_fn(&mut self, f: &Func) {
        let g = self.g;
        self.scope_item(f.home);
        self.gather(f.of_trait(), g.bounds.slice(f.b0 as usize, f.nb as usize));
    }
    /// Appends the fn's own bounds to those of its impl.
    #[inline(never)]
    pub(super) fn fn_bounds(&mut self, f: FnId, sig: &[Ty]) {
        let g = self.g;
        let fun = g.fns.at(f);
        let mut l = g.bounds.slice(fun.b0 as usize, fun.nb as usize).to_vec();
        self.sized = false;
        self.where_bounds(&mut l);
        // `where Self: Copy` asks for a size too.
        fun.sized = self.sized || fun.of_trait().is_some() && g.asks_size(t::PARAM0, &l[fun.nb as usize..]);
        // `<I: Iterator<Item = impl A>>`: one more parameter, as for an argument.
        if fun.gt != 0 && (fun.has_body() || !fun.home.is_own()) {
            self.impls = opaque::ARG;
        }
        self.param_bounds(fun.gt, &mut l, false);
        self.impls = 0;
        if self.psc.len() > fun.np as usize {
            (fun.np, fun.anon) = (self.psc.len() as u16, true);
        }
        l.append(&mut self.apb);
        self.rlx &= !self.szd;
        let (value, unsz) = (fun.has_body(), self.has_feat(crate::mac::UNSZ));
        let mut at = 0;
        let looked = crate::glob::guard(|| {
            for t in sig {
                self.sized_args(*t, &l, fun.sig, value && !unsz);
                at += 1;
            }
            self.sized_args(fun.ret, &l, fun.sig, value);
        });
        if let Err(mut e) = looked {
            e.tok = crate::spans::sig_type(g, fun.sig, at);
            e.raise();
        }
        if l.len() == fun.nb as usize {
            return;
        }
        self.room.sigf.push((f, self.room.sigb.len() as u32, l.len() as u32));
        self.sigb.extend(l);
    }
}
