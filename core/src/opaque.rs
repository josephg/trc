//! `impl Trait`: as the type of an argument a parameter without a name, behind all others of the fn. In a result it is an opaque type (`AType`): bodies see
//! only its bounds, which `know` adds to those in scope, and treat its values as those of a parameter. The body of the fn itself has a variable for it (`hide`).
//! What it is comes out when all bodies are checked, so bodies in which one occurs are kept, like generic ones, and compiled after that.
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
const OWN: &str = "unsupported: the value of an opaque type where the fn that defines it knows what it is";
/// In `Fx::impls`: this one has `?Sized`.
const UNSIZED: u8 = 8;

impl Fx<'_> {
    /// `impl A + B` at `start`.
    #[cold]
    #[inline(never)]
    pub(super) fn impl_ty(&mut self, start: u32) -> Ty {
        let at = self.impls;
        if at == 0 { fail(start, "`impl Trait` is not allowed here"); }
        if at & NEST != 0 { fail(start, "nested `impl Trait` is not allowed"); }
        if at & !MET == TRET { return self.opaque_ret(start); }
        let ret = at == RET;
        let n = self.psc.len() as u32;
        if !ret && n >= t::NPARAM { fail(start, "too many generic parameters"); }
        let g = self.g;
        let (me, it) = if ret {
            let l: Vec<Ty> = (0..n).map(|i| t::PARAM0 + i).collect();
            let it = g.atys.extend(&[AType { name: self.chain.1, tr: OPAQUE | self.chain.0, tok: start, b0: 0, nb: 0, hid: 0, gt: 0, np: 0, w0: 0, nw: 0, rlx: false, sized: false }]);
            self.chain.1 = it + 1;
            (g.intern(Tk::Proj(it, g.intern_tuple(&l))), it)
        } else { self.psc.push((NONAME, t::PARAM0 + n, 0)); (t::PARAM0 + n, 0) };
        self.p = start + 1;
        if !matches!(self.t() & 63, k::IDENT | k::KW | k::PATH | k::LP | k::LB | k::ODD | k::LIFE | k::NTO) { self.err("at least one trait must be specified"); }
        let binds = std::mem::take(&mut self.binds);
        self.impls = at | NEST;
        let mut l = vec![];
        self.bound_list(me, &mut l);
        let relaxed = std::mem::replace(&mut self.impls, at) & UNSIZED != 0;
        self.binds = binds;
        // Only behind a pointer; the fn itself knows better what it is.
        if relaxed && self.g.tok(start - 1) == k::ARROW && !g.asks_size(me, &l) { fail(start, "the size for values of type `impl ?Sized` cannot be known"); }
        if l.is_empty() && (ret || self.rlx >> n & 1 == 0) && !self.sized_only(start) { fail(start, "at least one trait must be specified"); }
        if ret {
            let x = g.atys.at(it as usize); (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
            if let Some(t) = g.fns[self.chain.0 as usize].of_trait() { g.atys.at(self.rets(t, start) as usize).hid = it + 1; }
        } else { self.apb.extend(l); }
        me
    }
    /// The result of an `async fn` that says it gives `out`: `impl Future<Output = out>`. In a trait an associated type, and if there is a body, whose result is `own`, that is what such a type stands for.
    #[cold]
    pub(super) fn future_of(&mut self, out: Ty, tk: u32, tr: bool, own: Ty) -> Ty {
        let g = self.g;
        let ft = self.lang(La::FUTURE);
        if ft == 0 { fail(tk, "unsupported: async without the traits of core"); }
        let fill = |it: u32, me: Ty, out: Ty| { let x = g.atys.at(it as usize); (x.b0, x.nb) = (g.bounds.extend(&[Bound { tr: ft, args: me }, Bound { tr: BIND | g.traits[ft as usize].t0, args: g.intern_tuple(&[me, out]) }]), 2); };
        let of = tr.then(|| self.ret_ty(tk));
        if let Some((it, me)) = of { fill(it, me, out); if own == NONE { return me; } }
        let l: Vec<Ty> = (0..self.psc.len() as u32).map(|i| t::PARAM0 + i).collect();
        let it = g.atys.extend(&[AType { name: self.chain.1, tr: OPAQUE | self.chain.0, tok: tk, b0: 0, nb: 0, hid: 0, gt: 0, np: 0, w0: 0, nw: 0, rlx: false, sized: false }]);
        self.chain.1 = it + 1;
        let me = g.intern(Tk::Proj(it, g.intern_tuple(&l)));
        fill(it, me, own);
        if let Some((t, me)) = of { g.atys.at(t as usize).hid = it + 1; return me; }
        me
    }
    /// The associated type that the `impl` at `start`, in the result of a fn of trait `t`, stands for.
    fn rets(&self, t: u32, start: u32) -> u32 { let g = self.g; let t = &g.traits[t as usize]; (t.t0..t.t0 + t.nt).find(|i| { let x = &g.atys[*i as usize]; x.name == s::IMPL && x.tok == start }).unwrap() }
    /// The associated type for what is at `start` in the result of the fn whose signature is read, and it with the parameters in scope.
    fn ret_ty(&mut self, start: u32) -> (u32, Ty) {
        let g = self.g;
        let f = g.fns[self.chain.0 as usize];
        let t = f.of_trait().unwrap();
        let it = self.rets(t, start);
        let own: Vec<Ty> = (f.nig as u32..self.psc.len() as u32).map(|i| t::PARAM0 + i).collect();
        let mut args = self.identity(t);
        if !own.is_empty() { let own = g.intern_tuple(&own); args = g.intern_tuple(&[args, own]); }
        g.atys.at(it as usize).np = own.len() as u32;
        (it, g.intern(Tk::Proj(it, args)))
    }
    /// `impl A + B` at `start`, in the result of a trait's fn: an associated type of the trait, with the parameters of the fn as its own. `collect` has made
    /// it. What an impl says it is comes from the result of its fn, see `opaque_rets`.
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
        if l.is_empty() && !self.sized_only(start) { fail(start, "at least one trait must be specified"); }
        if relaxed && self.g.tok(start - 1) == k::ARROW && !g.asks_size(me, &l) { fail(start, "the size for values of type `impl ?Sized` cannot be known"); }
        let x = g.atys.at(it as usize); (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
        me
    }
    /// Tells what the associated types are in impl `im` that stand for `impl Trait` in results of the trait's fns, once all signatures are known.
    pub fn opaque_rets(&mut self, im: &TImpl) {
        let g = self.g;
        let t = g.traits[im.tr as usize];
        if im.neg || !(t.t0..t.t0 + t.nt).any(|i| g.atys[i as usize].name == s::IMPL) { return; }
        let slot = |it: u32| (im.items + t.nf + t.nc + it - t.t0) as usize;
        for k in 0..t.nf {
            let tf = g.fns[(t.f0 + k) as usize];
            let own = tf.np - tf.nig;
            let mut l = g.trargs(im.tr, &im.args).to_vec();
            l.extend((0..own as u32).map(|i| t::PARAM0 + im.np + i));
            let x = g.iitems[(im.items + k) as usize];
            if x == 0 {
                let l = g.intern_tuple(&l);
                for it in t.t0..t.t0 + t.nt { let d = g.defined(it); if d != it && g.atys[d as usize].tr == OPAQUE | (t.f0 + k) { g.iitems.set(slot(it), g.intern(Tk::Proj(d, l)) + 1); } }
                continue;
            }
            let f = g.fns[di(x)];
            // Said elsewhere, in better words.
            if f.np - f.nig != own { self.check_impl_fn(&f); }
            self.enter_wf(0, 0, Some(&f), f.sig);
            let mut todo = vec![(tf.ret, self.nz(f.ret))];
            while let Some((p, v)) = todo.pop() {
                if !g.hasj(p) { continue; }
                if mods(p) != 0 { if mods(v) != 0 { let (a, b) = (g.deref(p), g.deref(v)); if a.0 == b.0 { todo.push((a.1, b.1)); } } continue; }
                let list = |s: u32, n: u32| g.tylist.slice(s as usize, n as usize);
                match (g.tys[p as usize], if mods(v) == 0 { g.tys[v as usize] } else { Tk::Prim }) {
                    (Tk::Proj(it, _), _) if g.atys[it as usize].name == s::IMPL && !g.opaque(it) => {
                        g.iitems.set(slot(it), v + 1);
                        let y = g.atys[it as usize];
                        // One within the bounds is what a type of that is.
                        for b in g.bounds.slice(y.b0 as usize, y.nb as usize) {
                            if b.tr & BIND == 0 { continue; }
                            let l2 = g.tuple_of(b.args);
                            if g.hasj(l2[1]) { let a = g.subst(l2[0], &l); let v = self.nz(g.intern(Tk::Proj(b.tr & !BIND, a))); todo.push((l2[1], v)); }
                        }
                    }
                    (Tk::Tuple(a, n), Tk::Tuple(b, m)) if n == m => todo.extend(list(a, n).iter().copied().zip(list(b, n).iter().copied())),
                    (Tk::App(d, a, n), Tk::App(e, b, _)) if d == e => todo.extend(list(a, n).iter().copied().zip(list(b, n).iter().copied())),
                    (Tk::Array(a, _), Tk::Array(b, _)) | (Tk::Slice(a), Tk::Slice(b)) => todo.push((a, b)),
                    _ => {}
                }
            }
            let mut q = tf.sig + (g.tok(tf.sig) >> 6) + 1;
            while !matches!(g.tok(q) & 63, k::LC | k::SEMI) && g.tok(q) != kw(s::WHERE) { if g.tok(q) == kw(s::IMPL) && g.iitems[slot(self.rets(im.tr, q))] == 0 { fail(f.sig - 1, format!("method `{}` has an incompatible type for its trait: there is no type where the result of the trait's fn has `impl Trait`", g.name(f.name))); } q += 1; }
        }
    }
    /// `use<'a, T>`: which parameters the hidden type may name. That must be all types and constants, so it tells of lifetimes only.
    #[cold]
    pub(super) fn use_list(&mut self) {
        let start = self.p;
        if self.impls & NEST == 0 || self.impls & 3 < RET { fail(start, "`use<...>` precise capturing syntax is only allowed in the bounds of an `impl Trait` in a result"); }
        if self.impls & USES != 0 { fail(start, "duplicate `use<...>` precise capturing syntax"); }
        self.impls |= USES;
        self.p += 1;
        self.open_lt();
        let (mut l, mut lts) = (vec![], true);
        let within = self.g.fns[self.chain.0 as usize].of_trait().is_some();
        let mut me = !within;
        while !matches!(self.t(), k::GT | k::SHR | k::GE | k::SHREQ) {
            let t = self.t();
            if t & 63 == k::LIFE { if !lts { self.err("lifetime parameter must be listed before non-lifetime parameters"); } self.p += 1; } else {
                lts = false;
                if t == kw(s::SELFTY) && within { self.p += 1; me = true; if !self.eat(k::COMMA) { break; } continue; }
                if t == kw(s::SELFTY) { self.err("`Self` can't be captured in `use<...>` parameters list, since it is an alias"); }
                let n = self.ident();
                if !self.psc.iter().any(|x| x.0 == n) { fail(self.p - 1, format!("cannot find type or const parameter `{}` in this scope", self.g.name(n))); }
                if l.contains(&n) { fail(self.p - 1, format!("cannot capture parameter `{}` twice", self.g.name(n))); }
                l.push(n);
            }
            if !self.eat(k::COMMA) { break; }
        }
        self.close_gt();
        if !me || self.psc.iter().any(|x| x.0 != s::SELFTY && !l.contains(&x.0)) { fail(start, "`impl Trait` must mention all type and const parameters in scope in `use<...>`"); }
    }
    /// `?Sized` was read, of `me`.
    #[cold]
    pub(super) fn relaxed_opaque(&mut self, me: Ty) { if me < LOCAL && mods(me) == 0 && matches!(self.g.tys[me as usize], Tk::Proj(it, _) if self.g.opaque(it)) { self.impls |= UNSIZED; } }
    /// Opaque type `it` for the arguments `a`.
    pub(super) fn opq(&mut self, it: u32, a: Ty) -> Ty {
        if self.bare { if let Some(h) = self.hid.iter().find(|h| h.0 == it) { if self.itself(a) { return self.own_type(it, h.1); } } }
        if a & LOCAL == 0 { let t = self.intern(Tk::Proj(it, a)); if self.inbody { self.know(t); } return t; }
        self.rigid(it, a)
    }
    /// One with variables, also an associated type that only an instance knows.
    pub(super) fn rigid(&mut self, it: u32, a: Ty) -> Ty {
        // One that is the same: there is no end to the variables otherwise, as its bounds are about itself.
        if let Some(t) = self.seenp.iter().find(|t| matches!(self.lk(**t), Lt::Opq(i, b) if i == it && self.same(a, b) == 2)) { return *t; }
        let t = self.newlt(Lt::Opq(it, a));
        self.know(t);
        t
    }
    /// From here on the bounds of opaque type `t` are in scope.
    #[cold]
    pub(super) fn know(&mut self, t: Ty) {
        let t = self.sh(t);
        if self.cmode && matches!(self.lk(t), Lt::Opq(it, _) if self.g.opaque(it)) { self.err("unsupported: a value of an opaque type in a constant"); }
        (self.opqs, self.gener) = (true, true);
        if self.seenp.contains(&t) { return; }
        self.used = true;
        self.seenp.push(t);
        let Lt::Opq(it, a) = self.lk(t) else { unreachable!() };
        let g = self.g;
        let gv = if g.opaque(it) { let l = self.elems(a); self.ltl.extend_from_slice(&l); self.ltl.len() as u32 - l.len() as u32 } else { self.gat_args(it, a) };
        let x = &g.atys[it as usize];
        let old = std::mem::replace(&mut self.said, true);
        for b in g.bounds.slice(x.b0 as usize, x.nb as usize) { let args = self.inst(b.args, gv); self.assume(Bound { tr: b.tr, args }); }
        self.said = old;
    }
    /// `assume` of the supertraits of a bound with variables.
    #[cold]
    pub(super) fn assume_more(&mut self, b: Bound) {
        let g = self.g;
        let t = g.traits[b.tr as usize];
        let l = if t.np == 1 { vec![b.args] } else { self.elems(b.args) };
        let gv = self.ltl.len() as u32;
        self.ltl.extend(l);
        for s in g.bounds.slice(t.b0 as usize, t.na as usize) { let args = self.inst(s.args, gv); self.assume(Bound { tr: s.tr, args }); }
    }
    /// The type of what the body of `f` returns: its result with variables for the opaque types, which must meet their bounds.
    #[cold]
    pub(super) fn hide(&mut self, f: usize) -> Ty {
        let g = self.g;
        let f = &g.fns[f];
        let mut i = f.opaques;
        while i != 0 { let v = self.newvar(false); self.hid.push((i - 1, v)); i = g.atys[i as usize - 1].name; }
        self.hid.reverse();
        let gv = self.ltl.len() as u32;
        self.ltl.extend((0..f.np as u32).map(|i| t::PARAM0 + i));
        self.hiding = true;
        let r = self.inst(f.ret, gv);
        let mut l = vec![];
        for i in 0..self.hid.len() { let x = &g.atys[self.hid[i].0 as usize]; for b in g.bounds.slice(x.b0 as usize, x.nb as usize) { l.push((b.tr, self.inst(b.args, gv), x.tok)); } }
        self.hiding = false;
        if f.asyn { self.aout = self.pair(l.last().unwrap().1).1; }
        for (tr, a, tk) in l { self.oblige(tr, a, tk); }
        r
    }
    /// Reads the body of `f`, which has opaque types. What a call of `f` gives in there is a value of an opaque type, of which only the bounds are known.
    /// If it is taken for one of the type behind that, the body is read again, with that type for all of them: its values have another form.
    #[cold]
    pub(super) fn uncover(&mut self, f: usize) {
        self.bare = false;
        let Err(e) = guard(|| self.func_(f)) else { return };
        if e.msg != OWN { std::panic::resume_unwind(Box::new(e)); }
        self.fresh_start();
        self.bare = true;
        self.func_(f);
    }
    /// `a` and `b` are not the same type: does that need another look, with own opaque types uncovered?
    #[cold]
    pub(super) fn uncover_for(&mut self, a: Ty, b: Ty) {
        if self.hid.is_empty() || self.bare { return; }
        for t in [a, b] { let t = self.norm(t, false); for i in 0..self.hid.len() { if self.names_opaque(t, self.hid[i].0) { fail(self.p.saturating_sub(1), OWN); } } }
    }
    /// Is opaque type `it` a part of `t`?
    fn names_opaque(&self, t: Ty, it: u32) -> bool {
        let t = self.sh(t);
        if mods(t) != 0 { return self.names_opaque(self.deref_ty(t).1, it); }
        match self.lk_any(t) {
            Lt::Opq(i, a) => i == it || self.names_opaque(a, it),
            Lt::Tuple(s, n) | Lt::App(_, s, n) => (0..n).any(|i| self.names_opaque(self.telem(t, s, i), it)),
            Lt::Array(e, _) | Lt::Slice(e) | Lt::FnPtr(e) | Lt::FnDef(_, e) | Lt::Dyn(_, e) => self.names_opaque(e, it),
            _ => false,
        }
    }
    /// Are the arguments `a` the parameters of the fn itself?
    fn itself(&self, a: Ty) -> bool { a & LOCAL == 0 && self.g.tuple_of(a).iter().enumerate().all(|(i, t)| *t == t::PARAM0 + i as u32) }
    /// `unify` where one side may be an opaque type of the fn whose body this is, as after a call of itself.
    #[cold]
    pub(super) fn own_opaque(&mut self, a: Ty, b: Ty) -> Option<bool> {
        let of = |s: &Self, t: Ty| if mods(t) != 0 { None } else if let Lt::Opq(it, l) = s.lk(t) { s.hid.iter().position(|h| h.0 == it).filter(|_| s.itself(l)) } else { None };
        let (i, x) = match (of(self, a), of(self, b)) { (Some(i), None) => (i, b), (None, Some(i)) => (i, a), _ => return None };
        // Its values have another form than those of the type it is. If that is not known yet it can be returned as it is: that says nothing new.
        if self.is_var(x) { (self.sh(self.hid[i].1) == x).then_some(true) } else { fail(self.p.saturating_sub(1), OWN) }
    }
    /// What nothing in the body tells: that is `()` if the body never returns, or only what it gets from itself.
    #[cold]
    pub(super) fn settle_hid(&mut self) {
        for i in 0..self.hid.len() {
            let v = self.hid[i].1;
            if self.is_var(v) {
                // A part of another type that nothing tells, unless it is that of what never returns.
                let me = self.sh(v);
                if !self.divs.iter().any(|d| self.sh(*d) == me) && (me != v || self.lt.iter().any(|x| matches!(x, Lt::Link(t) if *t == me)) || { let r = self.g.fns[self.cur as usize].ret; mods(r) != 0 || !matches!(self.g.tys[r as usize], Tk::Proj(it, _) if self.g.defined(it) == self.hid[i].0) }) { fail(self.g.atys[self.hid[i].0 as usize].tok, "type annotations needed"); }
                self.unify(v, t::UNIT);
            }
        }
    }
    /// `t`, which is what own opaque type `it` is.
    fn own_type(&self, it: u32, t: Ty) -> Ty {
        let t = self.sh(t);
        if self.names_opaque(t, it) { fail(self.g.atys[it as usize].tok, "cannot resolve opaque type: it would hold itself"); }
        t
    }
    /// Fills `hidt`.
    #[cold]
    pub(super) fn settled_hid(&mut self) {
        for i in 0..self.hid.len() {
            let (it, v) = self.hid[i];
            let t = self.norm(v, true);
            self.own_type(it, t);
            self.hidt.push((it, t));
        }
    }
    /// The body that was just checked is the one to be compiled: tells all what its opaque types are.
    pub fn publish(&self) { for &(it, t) in &self.hidt { self.g.atys.at(it as usize).hid = t + 1; } }
    /// Only `Sized` and lifetimes, of which nothing is kept?
    fn sized_only(&self, start: u32) -> bool { (start + 1..self.p).any(|q| self.g.tok(q) == tok(k::IDENT, s::SIZED)) }
}
