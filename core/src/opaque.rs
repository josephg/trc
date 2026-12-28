//! `impl Trait`: as the type of an argument a parameter without a name, behind all others of the fn. In a result it is
//! an opaque type (`AType`): bodies see only its bounds, which `know` adds to those in scope, and treat its values as
//! those of a parameter. The body of the fn itself has a variable for it (`hide`). What it is comes out when all bodies
//! are checked, so bodies in which one occurs are kept, like generic ones, and compiled after that.
use super::*;

/// The name of a parameter that has none.
pub const NONAME: u32 = u32::MAX;
/// `Fx::impls`: where `impl Trait` may stand.
pub const ARG: u8 = 1;
pub const RET: u8 = 2;
/// In the result of a fn of a trait.
pub const TRET: u8 = 3;
/// In `Fx::impls`: there was one.
pub const MET: u8 = 16;
/// In `Fx::impls`: within another one.
const NEST: u8 = 4;
/// In `Fx::impls`: this one has `use<..>`.
const USES: u8 = 32;
/// See `Fx::uncover`.
/// It is not known yet what an opaque type is.
pub const LATER: &str = "cannot resolve opaque type";
/// A body has told what its opaque types are, but has to be read again when that is known of the fns that it calls:
/// `G::put_off`.
pub const AGAIN: &str = "unsupported: fns whose results are opaque types without a size that call each other";
const OWN: &str = "unsupported: the value of an opaque type where the fn that defines it knows what it is";
/// In `Fx::impls`: this one has `?Sized`.
const UNSIZED: u8 = 8;

/// In `Fx::impls`, with `RET`: in what an alias or an associated type of an impl stands for. `Fx::al` tells which.
pub const ALI: u8 = 64;
impl Fx<'_> {
    /// The parameter that an `impl A + B` at `start` is, whose bounds are only read for their trees.
    fn impl_asked(&mut self, start: u32) -> Ty {
        let me = Ty::param(self.psc.len() as u32);
        self.psc.push((NONAME, me, cgen::NO_CONST));
        self.p = start + 1;
        self.whose_param(me);
        let binds = std::mem::take(&mut self.binds);
        self.bound_list(me, &mut vec![]);
        self.binds = binds;
        me
    }
    /// An `impl A + B` at `start` in the result, whose bounds are only read for their trees.
    fn impl_given(&mut self, start: u32) -> Ty {
        let (end, half) = lifetimes::impl_end(self.g, start);
        let g = self.g;
        let uses = (start..end).find(|q| g.tok(*q) == kw(s::USE)).map(|u| {
            let list = (u + 1..g.skip_angles(u + 1)).map(|q| g.tok(q));
            list.filter(|t| t.kind() == k::LIFE)
                .map(|t| said::Life::called(t.payload()))
                .collect()
        });
        self.p = start + 1;
        // One within another says something of that one.
        let within = std::mem::replace(&mut self.trees.hiding, true);
        let around = if within {
            None
        } else {
            self.trees.demands.replace(vec![])
        };
        let impls = std::mem::replace(&mut self.impls, RET | NEST);
        self.whose_param(if within { lifetimes::WITHIN } else { lifetimes::ITSELF });
        let binds = std::mem::take(&mut self.binds);
        self.bound_list(lifetimes::ITSELF, &mut vec![]);
        (self.binds, self.impls) = (binds, impls);
        if !within {
            self.trees.hiding = false;
            let demands = std::mem::replace(&mut self.trees.demands, around).unwrap_or_default();
            self.trees.hidden.push(said::Hidden { start, demands, uses });
        }
        (self.p, self.half) = (end, half);
        t::UNIT
    }
    /// `impl A + B` at `start`.
    #[cold]
    #[inline(never)]
    pub(super) fn impl_ty(&mut self, start: u32) -> Ty {
        if self.trees.on {
            self.trees.is(said::Of::Hidden);
            if self.trees.alone {
                if self.trees.demands.is_some() {
                    return if self.trees.gives {
                        self.impl_given(start)
                    } else {
                        self.impl_asked(start)
                    };
                }
                (self.p, self.half) = lifetimes::impl_end(self.g, start);
                return t::UNIT;
            }
        }
        let at = self.impls;
        if at == 0 {
            let place = crate::spans::kind_of_place(self.g, start);
            if place == "type aliases" {
                let open = crate::around::opener(self.g, start);
                let is_impl = crate::spans::head_words(self.g, open).contains(&kw(s::IMPL));
                let place = if is_impl { "associated types" } else { place };
                fail(start, format!("`impl Trait` in {place} is unstable"));
            }
            fail(start, format!("`impl Trait` is not allowed in {place}"));
        }
        if at & NEST != 0 {
            fail(start, "nested `impl Trait` is not allowed");
        }
        if at & !MET == TRET {
            return self.opaque_ret(start);
        }
        let ret = at & 3 == RET;
        let n = self.psc.len() as u32;
        if !ret && n >= 64 {
            if n >= t::NPARAM {
                fail(start, "too many generic parameters");
            }
            t::one_more(n);
        }
        let g = self.g;
        let (me, it) = if ret {
            let l: Vec<Ty> = (0..n).map(|i| Ty::param(i)).collect();
            let ali = at & ALI != 0;
            let it = g.atys.add(AType {
                name: if ali { 0 } else { self.chain.1.bits() },
                of: Told::new(if ali { Giver::Alias } else { Giver::Fn(self.chain.0) }.into()),
                tok: start,
                b0: 0,
                nb: 0,
                hid: Told::new(None),
                defines: Maybe::NONE,
                end: Told::new(None),
                gt: 0,
                np: 0,
                w0: 0,
                nw: 0,
                rlx: false,
                sized: false,
                has_size: false,
                stands: if ali { self.stands.into() } else { StandsBits::RESULT },
                alias: Maybe::NONE,
            });
            if ali {
                g.atys.at(it).alias = self.alw.into();
            }
            if ali {
                g.aliased.store(true, std::sync::atomic::Ordering::Relaxed);
            } else {
                self.chain.1 = Some(it).into();
            }
            (g.intern(Tk::Proj(it, g.intern_tuple(&l))), Some(it))
        } else {
            self.psc.push((NONAME, Ty::param(n), cgen::NO_CONST));
            (Ty::param(n), None)
        };
        self.p = start + 1;
        if !matches!(self.t().kind(), k::IDENT | k::KW | k::PATH | k::LP | k::LB | k::ODD | k::LIFE | k::NTO) {
            self.err("at least one trait must be specified");
        }
        let binds = std::mem::take(&mut self.binds);
        self.impls = at | NEST;
        let mut l = vec![];
        self.bound_list(me, &mut l);
        let relaxed = std::mem::replace(&mut self.impls, at) & UNSIZED != 0;
        self.binds = binds;
        // Only behind a pointer; the fn itself knows better what it is.
        if relaxed && self.g.tok(start - 1) == k::ARROW && !g.asks_size(me, &l) {
            fail(start, "the size for values of type `impl ?Sized` cannot be known at compilation time");
        }
        if l.is_empty() && (ret || n > 63 || self.rlx >> n & 1 == 0) && !self.sized_only(start) {
            fail(start, "at least one trait must be specified");
        }
        if let Some(it) = it {
            let x = g.atys.at(it);
            x.has_size = !relaxed || g.asks_size(me, &l);
            (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
            if at & ALI == 0 {
                if let Some(t) = g.fns[self.chain.0].of_trait() {
                    g.atys.at(self.rets(t, start)).defines = Some(it).into();
                }
            }
        } else {
            self.apb.extend(l);
        }
        me
    }
    /// The result of an `async fn` that says it gives `out`: `impl Future<Output = out>`. In a trait an associated
    /// type, and if there is a body, whose result is `own`, that is what such a type stands for.
    #[cold]
    pub(super) fn future_of(&mut self, out: Ty, tk: u32, kind: CloKind, tr: bool, own: Ty) -> Ty {
        let g = self.g;
        let Some(ft) = self.lang_trait(G::flow_tr(kind)) else {
            fail(tk, "unsupported: async without the traits of core");
        };
        let fill = |it: ATyId, me: Ty, out: Ty| {
            let x = g.atys.at(it);
            (x.b0, x.nb) = (
                g.bounds.extend(&[
                    Bound { tr: ft.into(), args: me },
                    Bound { tr: Asks::item(g.traits[ft].t0), args: g.intern_tuple(&[me, out]) },
                ]),
                2,
            );
        };
        let of = tr.then(|| self.ret_ty(tk));
        if let Some((it, me)) = of {
            fill(it, me, out);
            if own == Ty::NONE {
                return me;
            }
        }
        let l: Vec<Ty> = (0..self.psc.len() as u32).map(|i| Ty::param(i)).collect();
        let it = g.atys.add(AType {
            name: self.chain.1.bits(),
            of: Told::new(Giver::Fn(self.chain.0).into()),
            tok: tk,
            b0: 0,
            nb: 0,
            hid: Told::new(None),
            defines: Maybe::NONE,
            end: Told::new(None),
            gt: 0,
            np: 0,
            w0: 0,
            nw: 0,
            rlx: false,
            sized: false,
            has_size: false,
            stands: StandsBits::RESULT,
            alias: Maybe::NONE,
        });
        self.chain.1 = Some(it).into();
        let me = g.intern(Tk::Proj(it, g.intern_tuple(&l)));
        fill(it, me, own);
        if let Some((t, me)) = of {
            g.atys.at(t).defines = Some(it).into();
            return me;
        }
        me
    }
    /// The associated type that the `impl` at `start`, in the result of a fn of trait `t`, stands for.
    pub(super) fn rets(&self, t: TraitId, start: u32) -> ATyId {
        self.ret_at(t, start).unwrap()
    }
    pub(super) fn ret_at(&self, t: TraitId, start: u32) -> Option<ATyId> {
        let g = self.g;
        let t = &g.traits[t];
        t.t0.run(t.nt).find(|i| {
            let x = &g.atys[*i];
            x.name == s::IMPL && x.tok == start
        })
    }
    /// The associated type for what is at `start` in the result of the fn whose signature is read, and it with the
    /// parameters in scope.
    fn ret_ty(&mut self, start: u32) -> (ATyId, Ty) {
        let g = self.g;
        let f = g.fns[self.chain.0];
        let t = f.of_trait().unwrap();
        let it = self.rets(t, start);
        let own: Vec<Ty> = (f.nig as u32..self.psc.len() as u32).map(|i| Ty::param(i)).collect();
        let mut args = self.identity(t);
        if !own.is_empty() {
            let own = g.intern_tuple(&own);
            args = g.intern_tuple(&[args, own]);
        }
        g.atys.at(it).np = own.len() as u32;
        (it, g.intern(Tk::Proj(it, args)))
    }
    /// `impl A + B` at `start`, in the result of a trait's fn: an associated type of the trait, with the parameters of
    /// the fn as its own. `collect` has made it. What an impl says it is comes from the result of its fn, see
    /// `opaque_rets`.
    #[cold]
    fn opaque_ret(&mut self, start: u32) -> Ty {
        let g = self.g;
        let (it, me) = self.ret_ty(start);
        let binds = std::mem::take(&mut self.binds);
        (self.p, self.impls) = (start + 1, TRET | NEST);
        let mut l = vec![];
        self.bound_list(me, &mut l);
        let relaxed = self.impls & UNSIZED != 0;
        (self.impls, self.binds) = (TRET | MET, binds);
        if l.is_empty() && !self.sized_only(start) {
            fail(start, "at least one trait must be specified");
        }
        if relaxed && self.g.tok(start - 1) == k::ARROW && !g.asks_size(me, &l) {
            fail(start, "the size for values of type `impl ?Sized` cannot be known at compilation time");
        }
        let x = g.atys.at(it);
        x.rlx = relaxed && !g.asks_size(me, &l);
        (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
        me
    }
    /// Tells what the associated types are in impl `im` that stand for `impl Trait` in results of the trait's fns, once
    /// all signatures are known.
    pub fn opaque_rets(&mut self, im: &TImpl) {
        let g = self.g;
        let t = g.traits[im.tr];
        if im.neg || !t.t0.run(t.nt).any(|i| g.atys[i].name == s::IMPL) {
            return;
        }
        let slot = |it: ATyId| (im.items + t.nf + t.nc + it.behind(t.t0)) as usize;
        for k in 0..t.nf {
            let tf = g.fns[t.f0.nth(k)];
            let own = tf.np - tf.nig;
            let mut l = g.trargs(im.tr, &im.args).to_vec();
            l.extend((0..own as u32).map(|i| Ty::param(im.np + i)));
            let x = g.iitems[(im.items + k) as usize];
            if x.is_none() {
                let l = g.intern_tuple(&l);
                for it in t.t0.run(t.nt) {
                    let d = g.defined(it);
                    if d != it && g.atys[d].of.peek().get() == Giver::Fn(t.f0.nth(k)) {
                        g.iitems.set(slot(it), ImplItem::of_ty(g.intern(Tk::Proj(d, l))));
                    }
                }
                continue;
            }
            let f = g.fns[FnId::of(x.def())];
            // Said elsewhere, in better words.
            if f.np - f.nig != own {
                self.check_impl_fn(&f);
            }
            self.enter_wf(0, 0, Some(&f), f.sig);
            let mut todo = vec![(tf.ret, self.nz(f.ret))];
            while let Some((p, v)) = todo.pop() {
                if !g.hasj(p) {
                    continue;
                }
                if mods(p) != 0 {
                    if mods(v) != 0 {
                        let (a, b) = (g.deref(p), g.deref(v));
                        if a.0 == b.0 {
                            todo.push((a.1, b.1));
                        }
                    }
                    continue;
                }
                let list = |s: List| g.list(s);
                match (g.tys[p], g.itself(v).unwrap_or(Tk::Prim)) {
                    (Tk::Proj(it, _), _) if g.atys[it].name == s::IMPL && !g.opaque(it) => {
                        g.iitems.set(slot(it), ImplItem::of_ty(v));
                        let y = g.atys[it].clone();
                        // One within the bounds is what a type of that is.
                        for b in g.bounds.slice(y.b0 as usize, y.nb as usize) {
                            if b.tr.is_trait() {
                                continue;
                            }
                            let l2 = g.tuple_of(b.args);
                            if g.hasj(l2[1]) {
                                let a = g.subst(l2[0], &l);
                                let v = self.nz(g.intern(Tk::Proj(b.tr.expect_item(), a)));
                                todo.push((l2[1], v));
                            }
                        }
                    }
                    (Tk::Tuple(a), Tk::Tuple(b)) if a.len() == b.len() => {
                        todo.extend(list(a).iter().copied().zip(list(b).iter().copied()))
                    }
                    (Tk::App(d, a), Tk::App(e, b)) if d == e => {
                        todo.extend(list(a).iter().copied().zip(list(b).iter().copied()))
                    }
                    (Tk::Array(a, _), Tk::Array(b, _))
                    | (Tk::Slice(a), Tk::Slice(b))
                    | (Tk::FnPtr(a, _), Tk::FnPtr(b, _)) => todo.push((a, b)),
                    (Tk::Dyn(d, a, _), Tk::Dyn(e, b, _)) if d == e => todo.push((a, b)),
                    _ => {}
                }
            }
            let mut q = tf.sig + g.tok(tf.sig).payload() + 1;
            while !matches!(g.tok(q).kind(), k::LC | k::SEMI) && g.tok(q) != kw(s::WHERE) {
                if g.tok(q).kind() == k::MACID {
                    q = crate::collect::past_call(g, q);
                    continue;
                }
                if g.tok(q) == kw(s::IMPL) && g.iitems[slot(self.rets(im.tr, q))].is_none() {
                    let first = format!("method `{}` has an incompatible type for trait", g.name(f.name));
                    CompileError::new(f.sig - 1, first)
                        .label("there is no type where the result of the trait's fn has `impl Trait`")
                        .raise();
                }
                q += 1;
            }
        }
    }
    /// `use<'a, T>`: which parameters the hidden type may name. That must be all types and constants, so it tells of
    /// lifetimes only.
    #[cold]
    pub(super) fn use_list(&mut self) {
        let start = self.p;
        if self.impls & NEST == 0 || self.impls & 3 < RET {
            fail(
                start,
                "`use<...>` precise capturing syntax is only allowed in the bounds of an `impl Trait` in a result",
            );
        }
        if self.impls & USES != 0 {
            fail(start, "duplicate `use<...>` precise capturing syntax");
        }
        self.impls |= USES;
        self.p += 1;
        if !self.at_lt(0) {
            self.err("expected `<`");
        }
        self.open_lt();
        let (mut l, mut lts) = (vec![], true);
        let within = self.impls & ALI == 0 && self.g.fns[self.chain.0].of_trait().is_some();
        let mut me = !within;
        while !matches!(self.t(), k::GT | k::SHR | k::GE | k::SHREQ) {
            let t = self.t();
            if t.kind() == k::LIFE {
                if !lts {
                    self.err("lifetime parameter must be listed before non-lifetime parameters");
                }
                self.lf |= 1;
                self.p += 1;
            } else {
                lts = false;
                if t == kw(s::SELFTY) && within {
                    self.p += 1;
                    me = true;
                    if !self.eat(k::COMMA) {
                        break;
                    }
                    continue;
                }
                if t == kw(s::SELFTY) {
                    self.err("`Self` can't be captured in `use<...>` parameters list, since it is an alias");
                }
                let n = self.ident();
                if !self.psc.iter().any(|x| x.0 == n) {
                    fail(self.p - 1, format!("cannot find type or const parameter `{}` in this scope", self.g.name(n)));
                }
                if l.contains(&n) {
                    fail(self.p - 1, format!("cannot capture parameter `{}` twice", self.g.name(n)));
                }
                l.push(n);
            }
            if !self.eat(k::COMMA) {
                break;
            }
        }
        self.close_gt();
        if !me || self.psc.iter().any(|x| x.0 != s::SELFTY && !l.contains(&x.0)) {
            fail(start, "`impl Trait` must mention all type and const parameters in scope in `use<...>`");
        }
    }
    /// `?Sized` was read, of `me`.
    #[cold]
    pub(super) fn relaxed_opaque(&mut self, me: Ty) {
        if me.is_row()
            && mods(me) == 0
            && matches!(self.g.itself(me), Some(Tk::Proj(it, _)) if self.g.opaque(it)
                || self.g.atys[it].name == s::IMPL)
        {
            self.impls |= UNSIZED;
        }
    }
    /// Opaque type `it` for the arguments `a`.
    pub(super) fn opq(&mut self, it: ATyId, a: Ty) -> Ty {
        if self.bare {
            if let Some(h) = self.hid.iter().find(|h| h.0 == it && h.2 == Ty::NONE) {
                if self.itself(a) {
                    return self.own_type(it, h.1);
                }
            }
            if self.defs.contains(&it) {
                let v = self.alias_var(it, a);
                return self.own_type(it, v);
            }
        }
        if !a.is_local() {
            let t = self.intern(Tk::Proj(it, a));
            if self.inbody || self.cmode {
                self.know(t);
            }
            return t;
        }
        self.rigid(it, a)
    }
    /// One with variables, also an associated type that only an instance knows.
    pub(super) fn rigid(&mut self, it: ATyId, a: Ty) -> Ty {
        // One that is the same: there is no end to the variables otherwise, as its bounds are about itself.
        if let Some(t) = self
            .seenp
            .iter()
            .find(|t| matches!(self.lk(**t), Lt::Opq(i, b) if i == it && self.same(a, b) == Answer::Yes))
        {
            return *t;
        }
        let t = self.newlt(Lt::Opq(it, a));
        self.know(t);
        t
    }
    /// From here on the bounds of opaque type `t` are in scope.
    #[cold]
    pub(super) fn know(&mut self, t: Ty) {
        let t = self.sh(t);
        (self.opqs, self.gener) = (true, true);
        if self.seenp.contains(&t) {
            return;
        }
        self.used = true;
        self.seenp.push(t);
        let Lt::Opq(it, a) = self.lk(t) else { unreachable!() };
        let g = self.g;
        let gv = if g.opaque(it) {
            let l = self.elems(a);
            self.ltl.extend_from_slice(&l);
            self.ltl.len() as u32 - l.len() as u32
        } else {
            self.gat_args(it, a)
        };
        let x = &g.atys[it];
        let old = std::mem::replace(&mut self.said, true);
        for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
            let args = self.inst(b.args, gv);
            self.assume(Bound { tr: b.tr, args });
        }
        self.said = old;
    }
    /// `assume` of the supertraits of a bound with variables.
    #[cold]
    pub(super) fn assume_more(&mut self, b: Bound) {
        let g = self.g;
        let t = g.traits[b.tr.expect_trait()];
        let l = if t.np == 1 { vec![b.args] } else { self.elems(b.args) };
        let gv = self.ltl.len() as u32;
        self.ltl.extend(l);
        for s in g.bounds.slice(t.b0 as usize, t.na as usize) {
            let args = self.inst(s.args, gv);
            self.assume(Bound { tr: s.tr, args });
        }
    }
    /// The type of what the body of `f` returns: its result with variables for the opaque types, which must meet their
    /// bounds.
    #[cold]
    pub(super) fn hide(&mut self, f: FnId) -> Ty {
        let g = self.g;
        let f = &g.fns[f];
        let mut last = f.opaques.get();
        while let Some(it) = last {
            let x = &g.atys[it];
            match x.stands.get() {
                Stands::DefinesNone => {}
                Stands::Defines(it) => self.defs.push(it),
                _ => {
                    let v = match self.known.iter().find(|k| k.0 == it && k.1 == Ty::NONE) {
                        Some(k) => k.2,
                        None => self.newvar(false),
                    };
                    self.hid.push((it, v, Ty::NONE));
                }
            }
            last = x.before();
        }
        self.hides = true;
        self.hid.reverse();
        let gv = self.ltl.len() as u32;
        self.ltl.extend((0..f.np as u32).map(|i| Ty::param(i)));
        self.hiding = true;
        let r = self.inst(f.ret, gv);
        let mut l = vec![];
        for i in 0..self.hid.len() {
            if self.hid[i].2 != Ty::NONE {
                continue;
            }
            let x = &g.atys[self.hid[i].0];
            for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
                l.push((b.tr, self.inst(b.args, gv), x.tok));
            }
        }
        self.hiding = false;
        // What its future gives is said last, unless its signature is wrong.
        if let Some(gives) = l.last().filter(|_| f.asyn) {
            self.aout = self.pair(gives.1).1;
        }
        for (tr, a, tk) in l {
            self.oblige(tr, a, Written::at(tk));
        }
        r
    }
    /// Reads the body of `f`, which has opaque types. What a call of `f` gives in there is a value of an opaque type,
    /// of which only the bounds are known. If it is taken for one of the type behind that, the body is read again, with
    /// that type for all of them: its values have another form.
    #[cold]
    pub(super) fn uncover(&mut self, f: FnId) {
        self.bare = false;
        self.known.clear();
        let ali = {
            let (mut last, mut r) = (self.g.fns[f].opaques.get(), false);
            while let Some(it) = last {
                let x = &self.g.atys[it];
                r |= matches!(x.stands.get(), Stands::Defines(_));
                last = x.before();
            }
            r
        };
        let Err(e) = guard(|| self.func_(f.into())) else { return };
        // As rustc: only where types are compared may a fn look behind the type of a call of itself, not where a method
        // or an impl is looked for.
        if self.rewide || !ali && e.msg != OWN {
            std::panic::resume_unwind(Box::new(e));
        }
        self.solve(|s| s.func_(f.into()), true);
    }
    /// `read` reads a body that defines opaque types of aliases, first with variables for them. What these are is known
    /// from the start when it is read again: only then all values have the form that they need, unless nothing came in
    /// with such a type (`again`).
    #[cold]
    pub(super) fn solve(&mut self, mut read: impl FnMut(&mut Self), again: bool) {
        loop {
            let known = std::mem::take(&mut self.known);
            let (n, nc) = (known.len(), CloId::new(self.g.clos.len()));
            self.fresh_start();
            (self.known, self.bare) = (known, true);
            let r = guard(|| read(self));
            if r.is_err() && self.rewide || r.is_ok() && !again {
                if let Err(e) = r {
                    std::panic::resume_unwind(Box::new(e));
                }
                return;
            }
            for i in 0..self.hid.len() {
                let (it, v, a) = self.hid[i];
                let (v, a) = (self.norm(v, r.is_ok()), if a == Ty::NONE { a } else { self.norm(a, true) });
                // Its closures are others when it is read again.
                if !v.is_local()
                    && (a == Ty::NONE || !a.is_local())
                    && !self.g.clo_in(v, nc)
                    && !self.known.iter().any(|k| k.0 == it && k.1 == a)
                {
                    self.known.push((it, a, v));
                }
            }
            if self.known.len() == n {
                if let Err(e) = r {
                    std::panic::resume_unwind(Box::new(e));
                }
                return;
            }
        }
    }
    /// What opaque type `it` of an alias with arguments `a` is in this body, which defines it.
    #[cold]
    pub(super) fn alias_var(&mut self, it: ATyId, a: Ty) -> Ty {
        let g = self.g;
        if !self.coh || self.hiding {
            if let Some(h) = self
                .hid
                .iter()
                .find(|h| h.0 == it && h.2 != Ty::NONE && self.same(h.2, a) == Answer::Yes)
            {
                return h.1;
            }
        }
        // Two of the same might be anything, as far as impls know.
        if self.coh {
            let v = self.newvar(false);
            self.hid.push((it, v, a));
            return v;
        }
        let n = self.norm(a, false);
        let v = match self.known.iter().find(|k| k.0 == it && k.1 == n) {
            Some(k) => k.2,
            None => self.newvar(false),
        };
        self.hid.push((it, v, a));
        let l = self.elems(a);
        let gv = self.ltl.len() as u32;
        self.ltl.extend_from_slice(&l);
        let x = g.atys[it].clone();
        let old = std::mem::replace(&mut self.hiding, true);
        let l: Vec<_> = g
            .bounds
            .slice(x.b0 as usize, x.nb as usize)
            .iter()
            .map(|b| (b.tr, self.inst(b.args, gv)))
            .collect();
        self.hiding = old;
        for (tr, a) in l {
            self.oblige(tr, a, Written::before(self.p));
        }
        v
    }
    /// `t`, the type of an impl, with variables for the opaque types that this body defines.
    #[cold]
    pub(super) fn with_vars(&mut self, t: Ty) -> Ty {
        if t.is_local() || self.defs.is_empty() || self.g.hasp(t) {
            return t;
        }
        let old = std::mem::replace(&mut self.hiding, true);
        let r = self.inst(t, self.ltl.len() as u32);
        self.hiding = old;
        r
    }
    /// Two impls overlap also if an opaque type of an alias may be what the other one is for.
    #[cold]
    pub(super) fn any_alias(&mut self) {
        self.defs = self
            .g
            .all(&self.g.atys)
            .filter(|i| {
                let x = &self.g.atys[*i];
                x.of.peek().is_opaque() && x.stands.is_open()
            })
            .collect();
        (self.hides, self.bare) = (true, true);
    }
    /// The bounds of what `any_alias` found.
    #[cold]
    pub(super) fn alias_bounds(&mut self) -> Vec<(Asks, Ty)> {
        let g = self.g;
        let mut l = vec![];
        for i in 0..self.hid.len() {
            let (it, _, a) = self.hid[i];
            let e = self.elems(a);
            let gv = self.ltl.len() as u32;
            self.ltl.extend_from_slice(&e);
            let x = g.atys[it].clone();
            // They are for this one of several with the same arguments: `alias_var` takes the first.
            self.hid.swap(0, i);
            let old = std::mem::replace(&mut self.hiding, true);
            for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
                let t = self.inst(b.args, gv);
                l.push((b.tr, t));
            }
            self.hiding = old;
            self.hid.swap(0, i);
        }
        l
    }
    /// The type `t` of a const that defines the opaque types in `defs`.
    pub fn hide_const(&mut self, defs: Vec<ATyId>, t: Ty) -> Ty {
        (self.defs, self.hides, self.bare) = (defs, true, true);
        self.nz(t)
    }
    /// `a` and `b` are not the same type: does that need another look, with own opaque types uncovered?
    #[cold]
    pub(super) fn uncover_for(&mut self, a: Ty, b: Ty) {
        if !self.hides || self.bare {
            return;
        }
        for t in [a, b] {
            let t = self.norm(t, false);
            for i in 0..self.hid.len() + self.defs.len() {
                let it = self.hid.get(i).map_or_else(|| self.defs[i - self.hid.len()], |h| h.0);
                if self.names_opaque(t, it) {
                    fail(self.p.saturating_sub(1), OWN);
                }
            }
        }
    }
    /// The associated type `it` of the trait whose fn this is, with arguments `a`: what `it` is in this body, if that
    /// is its `impl` in a result.
    #[cold]
    pub(super) fn own_rpitit(&self, it: ATyId, a: Ty) -> Option<Ty> {
        let d = self.g.defined(it);
        if d == it {
            return None;
        }
        let (of, own) = self.own_split(it, a);
        let alone = self.g.traits[self.g.trait_of(it)].np == 1;
        if own.is_some()
            || !(if alone {
                self.sh(of) == t::PARAM0
            } else {
                self.itself(of)
            })
        {
            return None;
        }
        self.hid
            .iter()
            .find(|h| h.0 == d && h.2 == Ty::NONE)
            .map(|h| self.own_type(d, h.1))
    }
    /// A bound on `a` is not met. Is that since the fn itself is a part of it, whose result has opaque types? What
    /// these are may help.
    #[cold]
    pub(super) fn uncover_fn(&self, a: Ty) {
        if !self.hides || self.bare || self.cur.is_none() || !self.names_fn(a) {
            return;
        }
        fail(self.p.saturating_sub(1), OWN);
    }
    /// Is the item of the fn whose body this is a part of `t`?
    fn names_fn(&self, t: Ty) -> bool {
        let t = self.sh(t);
        if mods(t) != 0 {
            return self.names_fn(self.deref_ty(t).1);
        }
        match self.lk_any(t) {
            Lt::FnDef(f, a) => Some(f) == self.cur || self.names_fn(a),
            Lt::Tuple(s) | Lt::App(_, s) => (0..s.len()).any(|i| self.names_fn(self.telem(s, i))),
            _ => false,
        }
    }
    /// Is opaque type `it` a part of `t`?
    fn names_opaque(&self, t: Ty, it: ATyId) -> bool {
        let t = self.sh(t);
        if mods(t) != 0 {
            return self.names_opaque(self.deref_ty(t).1, it);
        }
        match self.lk_any(t) {
            Lt::Opq(i, a) => self.g.defined(i) == it || self.names_opaque(a, it),
            Lt::Tuple(s) | Lt::App(_, s) => (0..s.len()).any(|i| self.names_opaque(self.telem(s, i), it)),
            Lt::Array(e, _) | Lt::Slice(e) | Lt::FnPtr(e, _) | Lt::FnDef(_, e) | Lt::Dyn(_, e, _) => {
                self.names_opaque(e, it)
            }
            // The `impl` in the result of a trait's fn, before an impl is known.
            _ => !t.is_local() && matches!(self.g.itself(t), Some(Tk::Proj(i, _)) if self.g.defined(i) == it),
        }
    }
    /// Are the arguments `a` the parameters of the fn itself?
    fn itself(&self, a: Ty) -> bool {
        if a.is_local() {
            return self
                .elems(a)
                .iter()
                .enumerate()
                .all(|(i, t)| self.sh(*t) == Ty::param(i as u32));
        }
        self.g.tuple_of(a).iter().enumerate().all(|(i, t)| *t == Ty::param(i as u32))
    }
    /// `unify` where one side may be an opaque type of the fn whose body this is, as after a call of itself.
    #[cold]
    pub(super) fn own_opaque(&mut self, a: Ty, b: Ty) -> Option<bool> {
        let of = |s: &Self, t: Ty| {
            if mods(t) != 0 {
                None
            } else if let Lt::Opq(it, l) = s.lk(t) {
                s.hid.iter().position(|h| h.0 == it && h.2 == Ty::NONE).filter(|_| s.itself(l))
            } else {
                None
            }
        };
        if self.bare && !self.defs.is_empty() {
            for (x, y) in [(a, b), (b, a)] {
                if !x.is_local() && x != Ty::NONE && self.g.hasj(x) {
                    let z = self.nz(x);
                    if self.sh(z) != x {
                        return Some(self.unify(z, y));
                    }
                }
            }
        }
        // Another reading, with the opaque types of aliases uncovered, tells.
        if !self.defs.is_empty() && !self.bare {
            for (x, y) in [(a, b), (b, a)] {
                if mods(x) == 0 {
                    if let Lt::Opq(it, _) = self.lk_any(x) {
                        if self.defs.contains(&it) && !self.is_var(y) {
                            fail(self.p.saturating_sub(1), OWN);
                        }
                    }
                }
            }
        }
        let (i, x) = match (of(self, a), of(self, b)) {
            (Some(i), None) => (i, b),
            (None, Some(i)) => (i, a),
            _ => return None,
        };
        // Only the arguments of a call told that it is one of this fn itself. Its value was made as one of a type that
        // is not known yet.
        let me = if x == a { b } else { a };
        if self.bare && me.is_local() {
            self.link(me, self.hid[i].1);
            return Some(self.unify(a, b));
        }
        // Its values have another form than those of the type it is. If that is not known yet it can be returned as it
        // is: that says nothing new.
        if self.is_var(x) {
            (self.sh(self.hid[i].1) == x).then_some(true)
        } else {
            fail(self.p.saturating_sub(1), OWN)
        }
    }
    /// What nothing in the body tells: that is `()` if the body never returns, or only what it gets from itself.
    #[cold]
    pub(super) fn settle_hid(&mut self) {
        for i in 0..self.hid.len() {
            let v = self.hid[i].1;
            if self.hid[i].2 != Ty::NONE {
                continue;
            }
            if self.is_var(v) && self.is_told_by_cast(v) {
                continue;
            }
            if self.is_var(v) {
                // A part of another type that nothing tells, unless it is that of what never returns.
                let me = self.sh(v);
                if !self.divs.iter().any(|d| self.sh(*d) == me)
                    && (me != v || self.lt.iter().any(|x| matches!(x, Lt::Link(t) if t == me)) || {
                        let r = self.g.fns[self.cur.unwrap()].ret;
                        mods(r) != 0
                            || !matches!(self.g.itself(r), Some(Tk::Proj(it, _)) if self.g.defined(it) == self.hid[i].0)
                    })
                {
                    fail(self.g.atys[self.hid[i].0].tok, "type annotations needed");
                }
                self.unify(v, t::UNIT);
            }
        }
    }
    /// `t`, which is what own opaque type `it` is.
    fn own_type(&self, it: ATyId, t: Ty) -> Ty {
        let t = self.sh(t);
        if self.names_opaque(t, it) {
            fail(self.g.atys[it].tok, "cannot resolve opaque type");
        }
        t
    }
    /// Fills `hidt`.
    #[cold]
    pub(super) fn settled_hid(&mut self) {
        // The same arguments, as it turned out.
        for i in 0..self.hid.len() {
            for j in 0..i {
                let ((it, v, a), (it2, w, b)) = (self.hid[i], self.hid[j]);
                if it == it2
                    && a != Ty::NONE
                    && b != Ty::NONE
                    && self.norm(a, true) == self.norm(b, true)
                    && !self.unify(v, w)
                {
                    self.unlike(self.p, w, v).raise();
                }
            }
        }
        for i in 0..self.hid.len() {
            let (it, v, a) = self.hid[i];
            if a != Ty::NONE && self.is_var(v) && !matches!(self.lk(v), Lt::IntVar | Lt::FloatVar) {
                continue;
            }
            let mut t = self.norm(v, true);
            self.own_type(it, t);
            if self.g.atys[it].has_size {
                let tk = self.g.atys[it].tok;
                if self.lacking(t) {
                    self.no_size(t, tk);
                }
                self.check_value(t, tk);
            }
            if a != Ty::NONE {
                let a = self.norm(a, true);
                if t.is_local() {
                    fail(self.g.atys[it].tok, "type annotations needed");
                }
                t = self.as_alias(it, a, t);
            }
            if a == Ty::NONE || !self.hidt.contains(&(it, t)) {
                self.hidt.push((it, t));
            }
        }
        for &it in &self.defs {
            if !self.hidt.iter().any(|h| h.0 == it) {
                fail(self.def_tok(), "item does not constrain the opaque type that it is to define");
            }
        }
    }
    /// Where the item is whose body this is.
    fn unlike_before(&self) -> ! {
        let mut at = self.def_tok();
        if self.cur.is_some() && self.g.tok(at).kind() == k::LP {
            at = crate::spans::sig_type(self.g, at, u32::MAX);
        }
        fail(at, "concrete type differs from previous defining opaque type use")
    }
    fn def_tok(&self) -> u32 {
        if self.cur.is_none() {
            self.p.saturating_sub(1)
        } else {
            self.g.fns[self.cur.unwrap()].sig
        }
    }
    /// `t`, which is what opaque type `it` with arguments `a` is, with the parameters of its alias.
    fn as_alias(&self, it: ATyId, a: Ty, t: Ty) -> Ty {
        let g = self.g;
        let tk = self.def_tok();
        if a.is_local() {
            fail(tk, "type annotations needed");
        }
        let l = g.tuple_of(a);
        let (mut to, id) =
            (vec![Ty::NONE; t::params() as usize], (0..t::params()).map(|i| Ty::param(i)).collect::<Vec<Ty>>());
        for (i, x) in l.iter().enumerate() {
            let p = x.param_number();
            if p >= to.len() as u32 {
                let kind = if matches!(g.kind(*x), Tk::Val(..)) {
                    "constant"
                } else {
                    "type"
                };
                let msg = format!("expected generic {kind} parameter, found `{}`", g.tyname(*x));
                CompileError::new(tk, msg).with_code(792).raise();
            }
            if to[p as usize] != Ty::NONE {
                fail(tk, "non-defining opaque type use in defining scope");
            }
            to[p as usize] = Ty::param(i as u32);
        }
        if self
            .defs
            .iter()
            .any(|d| *d != it && mods(t) == 0 && matches!(g.itself(t), Some(Tk::Proj(o, _)) if o == *d))
        {
            fail(tk, "opaque type's hidden type cannot be another opaque type from the same scope");
        }
        if !g.hasp(t) {
            return t;
        }
        for p in 0..self.psc.len().min(id.len()) {
            if to[p] != Ty::NONE {
                continue;
            }
            let mut o = id.clone();
            o[p] = t::UNIT;
            if g.subst(t, &o) != t {
                fail(
                    tk,
                    format!(
                        "type parameter `{}` is part of concrete type but not used in parameter list for the \
                        `impl Trait` type alias",
                        g.name(self.psc[p].0)
                    ),
                );
            }
            to[p] = t::UNIT;
        }
        for (i, x) in to.iter_mut().enumerate() {
            if *x == Ty::NONE {
                *x = id[i];
            }
        }
        g.subst(t, &to)
    }
    /// The body that was just checked is the one to be compiled: tells all what its opaque types are.
    pub fn publish(&self) {
        for (i, &(it, t)) in self.hidt.iter().enumerate() {
            let x = &self.g.atys[it];
            // With other arguments in the same body.
            if x.stands != StandsBits::RESULT && self.hidt[..i].iter().any(|h| h.0 == it && h.1 != t) {
                self.unlike_before();
            }
            // The same body, read again, has closures with other numbers.
            if x.stands != StandsBits::RESULT
                && x.hid.get().is_some_and(|before| before != t)
                && x.of.peek().as_fn() != self.cur
            {
                self.unlike_before();
            }
            if let Some(cur) = self.cur.filter(|_| {
                x.stands != StandsBits::RESULT && (x.hid.get().is_none() || x.of.peek().get() == Giver::Alias)
            }) {
                x.of.set(Giver::Fn(cur).into());
            }
            // Before the type itself: who finds that finds this, too.
            if self.g.may_lack_opaque(it) {
                self.g.atys[it].end.set(Some(self.g.size_end(t)));
            }
            self.g.atys[it].hid.set(Some(t));
        }
    }
    /// Only `Sized` and lifetimes, of which nothing is kept?
    fn sized_only(&self, start: u32) -> bool {
        (start + 1..self.p).any(|q| self.g.tok(q) == tok(k::IDENT, s::SIZED))
    }
}
/// Fails if what an opaque type of an alias is does not meet its bounds with nothing but what the alias, or the impl,
/// says of its parameters.
#[cold]
pub fn check(g: &G, fx: &mut Fx) {
    for &(f, name) in g.uses.lock().unwrap().iter() {
        lifetimes(g, &g.fns[f], name);
    }
    for it in g.own_atys() {
        let x = g.atys[it].clone();
        let Some(hidden) = x.hid.get().filter(|_| x.of.peek().is_opaque()) else {
            continue;
        };
        if x.stands == StandsBits::ALIAS && x.alias.is_none() && !g.hasp(hidden) {
            continue;
        }
        let (b0, nb) = match x.stands.get() {
            Stands::Alias => (x.w0, x.nw),
            Stands::Impl(im) => (g.timpls[im].b0, g.timpls[im].nb),
            _ => continue,
        };
        fx.enter_wf(b0, nb, None, x.tok);
        // rustc tells it where the fn gives the value, if a fn does.
        let place = match x.of.peek().as_fn().map(|f| g.fns[f].body()) {
            Some(body) if body != 0 => last_value(g, body),
            _ => x.tok,
        };
        let id: Vec<Ty> = (0..t::params()).map(|i| Ty::param(i)).collect();
        // Of a closure: what the fn that it is in asks for. It is checked there that it meets the bounds.
        let mut l = vec![];
        g.closures_in(hidden, &mut l);
        for (c, a) in &l {
            let Some(f) = g.clos[*c].within.peek().as_fn() else {
                continue;
            };
            let f = g.fns[f];
            let mut asked: Vec<(Asks, Ty)> = g
                .bounds
                .slice(f.b0 as usize, f.nb as usize)
                .iter()
                .map(|b| (b.tr, b.args))
                .collect();
            if let Some(tr) = f.of_trait() {
                asked.push((tr.into(), fx.identity(tr)));
            }
            for (tr, args) in asked {
                let args = fx.nz(g.subst(args, g.tuple_of(*a)));
                fx.demand(tr, args, g.clos[*c].tok);
            }
        }
        if !l.is_empty() {
            fx.finish();
            continue;
        }
        for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
            let old = crate::glob::show(true);
            let a = guard(|| g.subst(b.args, &id));
            crate::glob::show(old);
            let Ok(a) = a else { continue };
            let a = fx.nz(a);
            fx.demand(b.tr, a, place);
        }
        fx.finish();
    }
}
/// Does fn `f` define the opaque type of an alias?
pub fn defines(g: &G, f: FnId) -> bool {
    let mut last = g.fns[f].opaques.get();
    while let Some(it) = last {
        let x = &g.atys[it];
        if matches!(x.stands.get(), Stands::Defines(_)) {
            return true;
        }
        last = x.before();
    }
    false
}
/// Fails if fn `f`, which defines the opaque type of the alias with the name `name`, gives it a lifetime that is not
/// one of its own parameters, or one of these twice. Only what the text shows: what else is the same or `'static` is
/// for the borrow checker to find.
#[cold]
fn lifetimes(g: &G, f: &Func, name: u32) {
    let after = |q: u32| q + 1 + g.tok(q).payload();
    let is_life = |q: u32| g.tok(q).kind() == k::LIFE;
    let mut bound: Vec<u32> = vec![]; // by a `for<..>`
    let mut within = 0; // the end of the last `Fn(..) -> ..`, where `'_` is one of its own
                        // Where what the fn returns begins.
    let mut q = f.sig;
    if g.tok(q) == k::LT {
        q = g.skip_angles(q);
    }
    let ret = after(q);
    // What it returns is told at the end of the body, as there it is defined.
    let place = |q: u32| if q > ret { last_value(g, f.body()) } else { q };
    let mut q = f.sig;
    while q < f.body() {
        let t = g.tok(q);
        // `x: impl Fn(A<'_>)` has a parameter of its own there, and defines nothing.
        if t == kw(s::IMPL) && q < ret {
            q = type_end(g, q + 1, f.body());
            continue;
        }
        if t == kw(s::FOR) && g.tok(q + 1) == k::LT {
            bound.extend(
                (q + 2..g.skip_angles(q + 1))
                    .filter(|q| is_life(*q))
                    .map(|q| g.tok(q).payload()),
            );
        }
        let closure =
            t == kw(s::FN) || t.kind() == k::IDENT && matches!(g.name(t.payload()), "Fn" | "FnMut" | "FnOnce");
        if closure && g.tok(q + 1).kind() == k::LP {
            within = after(q + 1);
            if g.tok(within) == k::ARROW {
                within = type_end(g, within + 1, f.body());
            }
        }
        if t == name && g.tok(q + 1) == k::LT {
            let mut seen: Vec<u32> = vec![];
            for q in (q + 2..g.skip_angles(q + 1)).filter(|q| is_life(*q)) {
                let l = g.tok(q).payload();
                if l == s::STATIC || bound.contains(&l) || l == s::UNDERSCORE && q < within {
                    fail(place(q), format!("expected generic lifetime parameter, found `'{}`", g.name(l)));
                }
                if l != s::UNDERSCORE && seen.contains(&l) {
                    fail(place(q), "non-defining opaque type use in defining scope");
                }
                seen.push(l);
            }
        }
        q += 1;
    }
}
/// Where the last value of the block at `body` begins, or its last statement.
pub fn last_value(g: &G, body: u32) -> u32 {
    let end = body + g.tok(body).payload();
    let (mut q, mut last) = (body + 1, body + 1);
    while q < end {
        let t = g.tok(q);
        if matches!(t.kind(), k::LP | k::LB | k::LC) {
            q += t.payload();
        }
        if t == k::SEMI && q + 1 < end {
            last = q + 1;
        }
        q += 1;
    }
    last
}
/// The end of the type at `q`: the first token before `end` that is in no group and cannot go on with it.
fn type_end(g: &G, mut q: u32, end: u32) -> u32 {
    while q < end {
        match g.tok(q).kind() {
            k::LP | k::LB => q += g.tok(q).payload(),
            k::LT => {
                q = g.skip_angles(q);
                continue;
            }
            k::RP | k::RB | k::LC | k::COMMA | k::PLUS | k::GT => return q,
            k::KW if g.tok(q) == kw(s::WHERE) => return q,
            _ => {}
        }
        q += 1;
    }
    end
}
/// Tells who defines the opaque types of aliases and of associated types: who names the alias in
/// `#[define_opaque(..)]`, or has it in its body; for an associated type the items of the same impl that have it in
/// their signature.
#[cold]
pub fn link(g: &G, fx: &mut Fx) {
    let of_alias = |it: ATyId| g.atys[it].stands == StandsBits::ALIAS;
    let add = |f: FnId, it: ATyId| {
        let mut last = g.fns[f].opaques.get();
        while let Some(i) = last {
            let x = &g.atys[i];
            if x.stands.get() == Stands::Defines(it) {
                return;
            }
            last = x.before();
        }
        let i = g.atys.add(AType {
            name: g.fns[f].opaques.bits(),
            of: Told::new(Giver::Fn(f).into()),
            tok: g.atys[it].tok,
            b0: 0,
            nb: 0,
            hid: Told::new(None),
            defines: Maybe::NONE,
            end: Told::new(None),
            gt: 0,
            np: 0,
            w0: 0,
            nw: 0,
            rlx: false,
            sized: false,
            has_size: false,
            stands: Stands::Defines(it).into(),
            alias: Maybe::NONE,
        });
        g.fns.at(f).opaques = Some(i).into();
        let x = &g.atys[it];
        if x.of.peek().get() == Giver::Alias {
            x.of.set(Giver::Fn(f).into());
        }
    };
    let addk = |c: ConstId, it: ATyId| {
        let mut l = g.kdefs.lock().unwrap();
        if !l.contains(&(c, it)) {
            l.push((c, it));
        }
    };
    let (fns, ks, types) = (g.own_fns(), g.own_consts(), g.own_atys());
    let at = g.definers.lock().unwrap().clone();
    for q in at {
        let end = q - 1 + g.tok(q - 1).payload();
        let (f, c) = match crate::attr::fn_behind(g, q) {
            Some(s) => (fns.clone().find(|f| g.fns[*f].sig == s), None),
            None => (None, crate::attr::const_behind(g, q).and_then(|s| ks.clone().find(|c| g.consts[*c].tok == s))),
        };
        // What waited for a macro was read twice, at two places.
        let m = match (f, c) {
            (Some(f), _) => g.fns[f].module,
            (_, Some(c)) => g.consts[c].module,
            _ => continue,
        };
        fx.reset();
        fx.module = m;
        let mut p = q;
        while p < end {
            let (start, mut cur) = (p, Def::NONE);
            loop {
                let t = g.tok(p);
                if t == k::PATH {
                    p += 1;
                    continue;
                }
                if t.kind() != k::IDENT && t.kind() != k::KW {
                    fail(p, "malformed `define_opaque` attribute input");
                }
                cur = if cur.is_none() {
                    fx.first(m, t.payload(), 0)
                } else if t == kw(s::SUPER) {
                    g.up(cur)
                } else {
                    g.member(cur, t.payload(), 0, m)
                };
                p += 1;
                if g.tok(p) != k::PATH {
                    break;
                }
            }
            if cur.is_none() {
                fail(
                    start,
                    format!(
                        "cannot find type alias or associated type with opaque types `{}` in this scope",
                        g.name(g.tok(p - 1).payload())
                    ),
                );
            }
            let tys = match dk(cur) {
                d::ALIAS => vec![fx.alias_ty(AliasId::of(cur))],
                d::TYPE
                    if di(cur) as u32 >= t::NPRIM
                        && di(cur) < g.tys.len()
                        && matches!(g.itself(cur.ty()), Some(Tk::Struct(_) | Tk::Enum(_))) =>
                {
                    g.all_fields(cur.ty()).iter().map(|x| x.2).collect()
                }
                _ => fail(start, "expected type alias or associated type with opaque types"),
            };
            let mut l = vec![];
            for ty in tys {
                g.opaques_in(ty, 0, &mut |it| of_alias(it), &mut l);
            }
            if l.is_empty() {
                fail(start, "item does not contain any opaque types");
            }
            if let (Some(f), d::ALIAS) = (f, dk(cur)) {
                g.uses.lock().unwrap().push((f, g.tok(p - 1)));
            }
            for it in l {
                if let Some(f) = f {
                    add(f, it);
                } else if let Some(c) = c {
                    addk(c, it);
                }
            }
            if p < end && g.tok(p) != k::COMMA {
                fail(p, "expected `,`");
            }
            p += 1;
        }
    }
    for it in types {
        let x = g.atys[it].clone();
        if !x.of.peek().is_opaque() || !x.stands.is_open() {
            continue;
        }
        if let Some(alias) = x.alias.get() {
            // What the alias asks of its arguments.
            let al = &g.aliases[alias];
            fx.reset();
            fx.used = true;
            fx.pl = al.gt;
            fx.module = al.module;
            fx.generics(al.gt, 0, false);
            let mut l = vec![];
            fx.param_bounds(al.gt, &mut l, false);
            fx.p = al.gt & !GC;
            fx.p = g.skip_angles(fx.p);
            fx.where_bounds(&mut l);
            // What stands for a constant is `Copy`: nothing to ask.
            l.retain(|b| {
                b.tr != COPY && b.tr != CLONE || !fx.psc.iter().any(|x| x.1 == b.args && x.2 != cgen::NO_CONST)
            });
            let y = g.atys.at(it);
            (y.w0, y.nw) = (g.bounds.extend(&l), l.len() as u32);
        }
        if x.stands == StandsBits::ALIAS {
            let len = |q: u32| g.tok(q).payload();
            if let Some(f) = fns
                .clone()
                .filter(|f| {
                    let b = g.fns[*f].body();
                    b != 0 && b < x.tok && x.tok < b + len(b)
                })
                .max_by_key(|f| g.fns[*f].body())
            {
                add(f, it);
                continue;
            }
            for c in ks.clone() {
                let mut q = g.consts[c].tok;
                if q > x.tok || q == 0 {
                    continue;
                }
                while !matches!(g.tok(q).kind(), k::SEMI | k::EOF) {
                    if matches!(g.tok(q).kind(), k::LC | k::LP | k::LB) {
                        if q < x.tok && x.tok < q + len(q) {
                            addk(c, it);
                            break;
                        }
                        q += len(q);
                    }
                    q += 1;
                }
            }
            continue;
        }
        let Stands::Impl(im) = x.stands.get() else { continue };
        let im = g.timpls[im];
        let t = g.traits[im.tr];
        let mut some = im.items == 0;
        for i in 0..t.nf + t.nc {
            let y = g.iitems[(im.items + i) as usize].def();
            if y.is_none() {
                continue;
            }
            if i >= t.nf {
                let (c, mut l) = (ConstId::of(y), vec![]);
                if c >= g.base.consts {
                    g.opaques_in(crate::ceval::type_of(g, c), 0, &mut |o| o == it, &mut l);
                    if !l.is_empty() {
                        addk(c, it);
                        some = true;
                    }
                }
                continue;
            }
            let f = FnId::of(y);
            if f < g.base.fns {
                continue;
            }
            let y = g.fns[f];
            fx.enter_wf(0, 0, Some(&y), y.sig);
            let mut l = vec![];
            for t in g.list(y.params).iter().copied().chain([y.ret]) {
                let t = fx.nz(t);
                let t = fx.norm(t, false);
                if !t.is_local() {
                    g.opaques_in(t, 0, &mut |o| o == it, &mut l);
                }
            }
            if !l.is_empty() {
                add(f, it);
                some = true;
            }
        }
        if !some {
            fail(x.tok, "unconstrained opaque type");
        }
    }
    // Who calls one of the others needs a look at its signature: values of these types are in there.
    let mut dummy = Maybe::NONE;
    for f in fns {
        let x = g.fns[f];
        if x.np != 0
            || x.opaques.is_some()
            || !g.list(x.params).iter().chain([&x.ret]).any(|t| {
                *t != Ty::NONE && !t.is_local() && g.hasj(*t) && {
                    let mut l = vec![];
                    g.opaques_in(*t, 0, &mut |o| g.atys[o].stands != StandsBits::RESULT, &mut l);
                    !l.is_empty()
                }
            })
        {
            continue;
        }
        if dummy.is_none() {
            dummy = Some(g.atys.add(AType {
                name: 0,
                of: Told::new(Giver::Alias.into()),
                tok: 0,
                b0: 0,
                nb: 0,
                hid: Told::new(None),
                defines: Maybe::NONE,
                end: Told::new(None),
                gt: 0,
                np: 0,
                w0: 0,
                nw: 0,
                rlx: false,
                sized: false,
                has_size: false,
                stands: StandsBits::DEFINES_NONE,
                alias: Maybe::NONE,
            }))
            .into();
        }
        g.fns.at(f).opaques = dummy;
    }
}
impl G {
    /// The opaque types in `t`, also in the bounds of these, that `yes` takes.
    fn opaques_in(&self, t: Ty, depth: u32, yes: &mut impl FnMut(ATyId) -> bool, out: &mut Vec<ATyId>) {
        if t == Ty::NONE || t.is_local() || depth > 40 || !self.hasp(t) {
            return;
        }
        let l: Vec<Ty> = match self.kind(t) {
            Tk::Proj(it, a) => {
                if self.opaque(it) && !out.contains(&it) && yes(it) {
                    out.push(it);
                    let x = self.atys[it].clone();
                    for b in self.bounds.slice(x.b0 as usize, x.nb as usize) {
                        self.opaques_in(b.args, depth + 1, yes, out);
                    }
                }
                vec![a]
            }
            Tk::Tuple(a) | Tk::App(_, a) => self.list(a).iter().map(|i| *i).collect(),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::FnDef(_, e) | Tk::Dyn(_, e, _) => {
                vec![e]
            }
            _ => return,
        };
        for x in l {
            self.opaques_in(x, depth + 1, yes, out);
        }
    }
    /// The closures in `t`, each with the arguments of the fn that it is in.
    pub fn closures_in(&self, t: Ty, out: &mut Vec<(CloId, Ty)>) {
        if t == Ty::NONE || !self.hasc(t) {
            return;
        }
        let l: Vec<Ty> = match self.kind(t) {
            Tk::Closure(c, a) => {
                out.push((c, a));
                return;
            }
            Tk::Tuple(a) | Tk::App(_, a) => self.list(a).iter().map(|i| *i).collect(),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => vec![e],
            _ => return,
        };
        for x in l {
            self.closures_in(x, out);
        }
    }
    /// Is a closure in `t` whose number is `from` or later?
    fn clo_in(&self, t: Ty, from: CloId) -> bool {
        if t == Ty::NONE {
            return false;
        }
        let list = |a: List| self.list(a).iter().any(|i| self.clo_in(*i, from));
        match self.kind(t) {
            Tk::Closure(c, a) => c >= from || self.clo_in(a, from),
            Tk::Tuple(a) | Tk::App(_, a) => list(a),
            Tk::Array(e, _)
            | Tk::Slice(e)
            | Tk::Ptr(e)
            | Tk::FnPtr(e, _)
            | Tk::FnDef(_, e)
            | Tk::Dyn(_, e, _)
            | Tk::Proj(_, e) => self.clo_in(e, from),
            _ => false,
        }
    }
    /// The opaque types that const `c` defines.
    #[cold]
    pub fn const_defs(&self, c: ConstId) -> Vec<ATyId> {
        self.kdefs.lock().unwrap().iter().filter(|x| x.0 == c).map(|x| x.1).collect()
    }
    /// Is what opaque type `it` is told by a constant, and stays when a library is written? A number is not evaluated
    /// again, others are. Closures get other numbers then.
    pub fn told_by_const(&self, it: ATyId) -> bool {
        let hidden = self.atys[it].hid.get();
        hidden.is_some_and(|t| !self.clo_in(t, CloId::at(0))) && self.kdefs.lock().unwrap().iter().any(|x| x.1 == it)
    }
    /// Fails for an opaque type of an alias that nothing defines.
    #[cold]
    pub fn undefined(&self) {
        // Constants that a library evaluates again.
        let defined: Vec<ATyId> = self
            .kdefs
            .lock()
            .unwrap()
            .iter()
            .map(|x| x.1)
            .filter(|it| *it >= self.base.atys)
            .collect();
        for it in defined {
            crate::instances::ask_own(self, it);
        }
        for it in self.own_atys() {
            let x = &self.atys[it];
            if x.of.peek().is_opaque() && x.stands.is_open() && x.hid.get().is_none() {
                fail(x.tok, "unconstrained opaque type");
            }
        }
    }
}

use crate::layouts::{ASKED_IN_VAIN, IN_BODY, OWN_OPAQUE, SIZED};

/// While a body is read: what others have asked in vain comes back when it ends.
pub struct Asked(Vec<ATyId>, Vec<(ATyId, Ty)>, bool);

impl Asked {
    #[inline]
    pub fn none() -> Asked {
        Asked(ASKED_IN_VAIN.take(), OWN_OPAQUE.take(), IN_BODY.replace(true))
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        ASKED_IN_VAIN.set(std::mem::take(&mut self.0));
        OWN_OPAQUE.set(std::mem::take(&mut self.1));
        IN_BODY.set(self.2);
    }
}

impl Fx<'_> {
    /// Body `f` was read. Was a pointer in it taken for thin that leads to an opaque type of `f` itself, and that has
    /// no size? Now this is known, and it has to be read once more.
    #[inline]
    pub(super) fn asked_in_vain(&mut self, f: FnId) -> bool {
        !ASKED_IN_VAIN.with_borrow(|all| all.is_empty()) && self.asked_in_vain1(f)
    }
    #[cold]
    fn asked_in_vain1(&mut self, f: FnId) -> bool {
        let g = self.g;
        let mut is_new = false;
        for it in ASKED_IN_VAIN.take() {
            let Some(found) = self.hidt.iter().find(|x| x.0 == it).map(|x| x.1) else {
                self.publish();
                fail(g.fns[f].sig, AGAIN);
            };
            let is_open = || matches!(g.itself(found), Some(Tk::Param(_))) || g.open_proj(found);
            let lacks_size = mods(found) == 0 && (g.tail(found) != SIZED || is_open());
            let is_told = OWN_OPAQUE.with_borrow(|own| own.contains(&(it, found)));
            if lacks_size && !is_told {
                OWN_OPAQUE.with_borrow_mut(|own| {
                    own.retain(|x| x.0 != it);
                    own.push((it, found));
                });
                is_new = true;
            }
        }
        is_new
    }
}

/// Before the image of a library is saved, for which no body has been read yet: finds `AType::end` of each `impl Trait
/// + ?Sized` in it. What is wrong with a body is told when all are read.
pub fn ends(g: &G) {
    let lacking: Vec<ATyId> = g
        .own_atys()
        .filter(|&it| g.opaque(it) && g.atys[it].tok != 0 && g.may_lack_opaque(it))
        .collect();
    // Of fns that call each other the first may have to wait for the others.
    for _ in 0..2 {
        for &it in &lacking {
            if g.atys[it].end.get().is_none() {
                let _ = guard(|| crate::instances::ask_own(g, it));
            }
        }
    }
}
