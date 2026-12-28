//! `dyn A + Send`: the type, what is known of it, and vtables. See docs/design/dyn.md. The type is `Tk::Dyn(shape,
//! types, _)`. The shape says which trait, which of its associated types are given and which auto traits are there;
//! `types` is a tuple of the trait's arguments behind `Self` and then the associated types.
use super::*;
use crate::plain::{bytes, list};
/// With a shape: it is named in an alias, see `see_shape`.
const IN_ALIAS: u32 = 1 << 31;

/// What a slot of a vtable behind the first three holds.
#[derive(Clone, Copy, PartialEq)]
pub enum Slot {
    /// A fn of the trait, for these arguments of it.
    Fn(FnId, Ty),
    /// The vtable of a supertrait.
    Up(Bound),
    /// What a call does: for these arguments of `FnOnce`, or of `FnMut` and `Fn`.
    Call(TraitId, Ty),
}

impl G {
    /// Does the program have such types?
    #[inline]
    pub fn has_dyn(&self) -> bool {
        self.shapes.len() != 0
    }
    #[inline]
    pub fn is_dyn(&self, t: Ty) -> bool {
        mods(t) == 0 && !t.is_local() && matches!(self.itself(t), Some(Tk::Dyn(..)))
    }
    /// The trait, the associated types given, the auto traits; these two in the order of their numbers.
    pub fn shape(&self, d: u32) -> (Option<TraitId>, &[ATyId], &[TraitId]) {
        let d = d as usize;
        let n = self.shapes[d + 1] as usize;
        let tr = self.shapes[d];
        let autos = self.shapes.slice(d + 3 + n, self.shapes[d + 2 + n] as usize);
        ((tr != NONE).then(|| TraitId::at(tr)), list(bytes(self.shapes.slice(d + 2, n))), list(bytes(autos)))
    }
    pub fn mkshape(&self, tr: Option<TraitId>, items: &[ATyId], autos: &[TraitId]) -> u32 {
        let mut l = vec![tr.map_or(NONE, TraitId::bits), items.len() as u32];
        l.extend(items.iter().map(|i| i.bits()));
        l.push(autos.len() as u32);
        l.extend(autos.iter().map(|a| a.bits()));
        self.shapes.has_room();
        let mut m = self.shapemap.lock().unwrap();
        // Those from an image are not in the map yet.
        if m.is_empty() {
            let mut d = 0;
            while d < self.shapes.len() {
                let (_, i, a) = self.shape(d as u32);
                let n = 3 + i.len() + a.len();
                m.insert(self.shapes.slice(d, n).to_vec(), d as u32);
                d += n;
            }
        }
        if let Some(d) = m.get(&l) {
            return *d;
        }
        let d = self.shapes.extend(&l);
        m.insert(l, d);
        d
    }
    /// The arguments of a trait if `me` is its `Self` and `l` are the others.
    pub fn on_self(&self, me: Ty, l: &[Ty]) -> Ty {
        if l.is_empty() {
            me
        } else {
            self.intern_tuple(&[&[me], l].concat())
        }
    }
    /// The trait of `dyn` type `t`, about `me`.
    pub fn dyn_ref(&self, t: Ty, me: Ty) -> Option<Bound> {
        let Some(Tk::Dyn(d, l, _)) = self.itself(t) else {
            unreachable!()
        };
        let (Some(tr), items, _) = self.shape(d) else {
            return None;
        };
        let l = self.tuple_of(l);
        Some(Bound { tr: tr.into(), args: self.on_self(me, &l[..l.len() - items.len()]) })
    }
    /// All that holds for `dyn` type `t` because it is one: its trait with the supertraits, what its associated types
    /// are, its auto traits.
    pub fn dyn_bounds(&self, t: Ty) -> &'static [Bound] {
        thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        if let Some(l) = self.dynb.row(t).get() {
            return l;
        }
        if DEPTH.get() > 16 {
            fail(0, "unsupported: a supertrait whose arguments depend on an associated type of the object");
        }
        let level = Nest::on(&DEPTH);
        let Some(Tk::Dyn(d, l, _)) = self.itself(t) else {
            unreachable!()
        };
        let (_, items, autos) = self.shape(d);
        let mut out: Vec<Bound> = self.dyn_ref(t, t).into_iter().collect();
        self.supers(&mut out);
        let l = self.tuple_of(l);
        for (i, v) in items.iter().zip(&l[l.len() - items.len()..]) {
            let tr = self.trait_of(*i);
            let l: Vec<Bound> = out
                .iter()
                .filter(|b| b.tr == tr)
                .map(|b| Bound { tr: Asks::item(*i), args: self.intern_tuple(&[b.args, *v]) })
                .collect();
            out.extend(l);
        }
        out.extend(autos.iter().map(|a| Bound { tr: (*a).into(), args: t }));
        drop(level);
        let l: &'static Box<[Bound]> = Box::leak(Box::new(out.into_boxed_slice()));
        self.dynb.row(t).set(l);
        l
    }
    /// Adds the supertraits of all in `out`, and what they say of associated types.
    pub fn supers(&self, out: &mut Vec<Bound>) {
        let mut i = 0;
        while i < out.len() {
            let b = out[i];
            i += 1;
            if !b.tr.is_trait() {
                continue;
            }
            if self.traits[b.tr.expect_trait()].state == BoundsAre::Unread {
                crate::decls::trait_bounds(self, b.tr.expect_trait());
            }
            let x = self.traits[b.tr.expect_trait()];
            let object = || {
                let me = self.trargs(b.tr.expect_trait(), &b.args)[0];
                mods(me) == 0 && matches!(self.itself(me), Some(Tk::Dyn(..)))
            };
            for s in self.bounds.slice(x.b0 as usize, x.ns as usize) {
                // A type told by means of `Self` is written in the type of the object, see `check_shape`.
                if !s.tr.is_trait() && object() && self.names_self(b.tr.expect_trait(), self.pair(s.args).1, false) {
                    continue;
                }
                let b = Bound { tr: s.tr, args: self.subst(s.args, self.trargs(b.tr.expect_trait(), &b.args)) };
                if !out.contains(&b) {
                    out.push(b);
                }
            }
        }
    }
    /// What stands for all types of one trait, where inherent impls are looked up.
    #[cold]
    pub fn dyn_owner(&self, d: u32) -> Ty {
        let d = self.mkshape(self.shape(d).0, &[], &[]);
        self.intern(Tk::Dyn(d, t::UNIT, t::UNMARKED))
    }
    /// `tok`: where the text has a type of shape `d`; with `IN_ALIAS` only what an alias has to say as well is checked.
    pub fn see_shape(&self, d: u32, tok: u32) {
        let mut l = self.dynuse.lock().unwrap();
        if !l.0 {
            l.1.push((d, tok));
        } else if l.2.insert(d) {
            drop(l);
            self.check_shape(d, tok);
        }
    }
    /// The signatures are known.
    pub fn check_odds(&self) {
        for (tk, t, me) in std::mem::take(&mut *self.odds.lock().unwrap()) {
            let mut x = t;
            while x != me {
                x = if mods(x) != 0 {
                    let (k, i) = self.deref(x);
                    if k > MUTREF && !self.feat(crate::mac::SELFPTR) {
                        self.no_recv(tk, t);
                    }
                    i
                } else {
                    match self.tys[x] {
                        Tk::App(d, s) if s.len() != 0 => {
                            if self.adts[d].repr & crate::attr::RECV == 0 {
                                self.no_recv(tk, t);
                            }
                            let i = self.list(s)[0]; // It is what the pointer in it goes to.

                            if i == me && self.is_lang(d, La::PIN) {
                                fail(tk, format!("invalid `self` parameter type: `{}`", self.tyname(t)));
                            }
                            i
                        }
                        Tk::Param(_) => self.no_recv(tk, t),
                        _ => fail(tk, format!("invalid `self` parameter type: `{}`", self.tyname(t))),
                    }
                };
            }
        }
    }
    fn no_recv(&self, tk: u32, t: Ty) -> ! {
        fail(
            tk,
            format!(
                "`{}` cannot be used as the type of `self` without the `arbitrary_self_types` feature",
                self.tyname(t)
            ),
        )
    }
    pub fn check_dyns(&self) {
        let mut l = {
            let mut u = self.dynuse.lock().unwrap();
            if u.1.is_empty() {
                u.0 = true;
            }
            std::mem::take(&mut u.1)
        };
        if !self.has_dyn() {
            return;
        }
        l.sort_by_key(|x| self.order(x.1));
        for &(d, tok) in &l {
            if self.dynuse.lock().unwrap().2.insert(d) {
                self.check_shape(d, tok);
            }
        }
        self.dynuse.lock().unwrap().0 = true;
        let projected = |mut q: u32| {
            while self.tok(q) != kw(s::FOR) {
                q = if self.tok(q) == k::LT {
                    self.skip_angles(q)
                } else {
                    q + 1
                };
            }
            self.tok(q + 1) == k::LT
        };
        for x in self.timpls.slice(self.base.timpls, self.own_timpls().len()) {
            let me = self.trargs(x.tr, &x.args)[0];
            // Not of `<T as Trait>::Name`, as rustc sees it.
            if self.is_dyn(me)
                && !self.is_auto(x.tr)
                && self.dyn_bounds(me).iter().any(|b| b.tr == x.tr)
                && !projected(x.tok)
            {
                fail(
                    x.tok,
                    format!(
                        "the object type `{}` automatically implements the trait `{}`",
                        self.tyname(me),
                        self.name(self.traits[x.tr].name)
                    ),
                );
            }
        }
    }
    #[cold]
    fn check_shape(&self, d: u32, tok: u32) {
        let (alias, d) = (d & IN_ALIAS != 0, d & !IN_ALIAS);
        let (Some(tr), items, _) = self.shape(d) else {
            return;
        };
        let np = self.traits[tr].np;
        let me = if np == 1 {
            t::PARAM0
        } else {
            self.intern_tuple(&(0..np).map(|i| Ty::param(i)).collect::<Vec<_>>())
        };
        let mut l = vec![Bound { tr: tr.into(), args: me }];
        self.supers(&mut l);
        for b in l.iter().filter(|b| !alias && b.tr.is_trait()) {
            if let Some(why) = self.no_dyn(b.tr) {
                let name = self.name(self.traits[tr].name);
                CompileError::new(tok, format!("the trait `{name}` is not dyn compatible"))
                    .note(why)
                    .raise();
            }
        }
        // What a supertrait says of a type counts, unless it names `Self`, which the object hides.
        for b in l.iter().filter(|b| b.tr.is_trait()) {
            let x = &self.traits[b.tr.expect_trait()];
            for i in x.t0.run(x.nt) {
                let a = &self.atys[i];
                if a.name == s::IMPL
                    || items.contains(&i)
                    || self.type_wants_sized(a.tok, x.module)
                    || l.iter()
                        .any(|b| b.tr == Asks::item(i) && !self.names_self(tr, self.pair(b.args).1, false))
                {
                    continue;
                }
                fail(
                    tok,
                    format!(
                        "the value of the associated type `{}` in `{}` must be specified",
                        self.name(a.name),
                        self.name(x.name)
                    ),
                );
            }
        }
    }
    /// Has the associated type declared before `q` a `where Self: Sized`?
    fn type_wants_sized(&self, mut q: u32, m: u32) -> bool {
        let mut wh = false;
        loop {
            let t = self.tok(q);
            if matches!(t.kind(), k::SEMI | k::EOF | k::RC) {
                return false;
            }
            wh |= t == kw(s::WHERE);
            if wh && t == kw(s::SELFTY) && self.tok(q + 1) == k::COLON {
                let mut q = q + 2;
                loop {
                    let t = self.tok(q);
                    if t == tok(k::IDENT, s::SIZED)
                        || t.kind() == k::IDENT && {
                            let x = self.scoped(m, t.payload(), 0);
                            dk(x) == d::TRAIT && self.traits[TraitId::at(di(x) as u32)].sized
                        }
                    {
                        return true;
                    }
                    if t.kind() != k::IDENT && t != k::PLUS && t != k::PATH {
                        break;
                    }
                    q += 1;
                }
            }
            q = if matches!(t.kind(), k::LP | k::LB | k::LC) {
                q + t.payload() + 1
            } else {
                q + 1
            };
        }
    }
    /// Why there are no objects of trait `tr` itself; its supertraits are asked one by one. As
    /// `dyn_compatibility_violations` of rustc.
    pub fn no_dyn(&self, tr: Asks) -> Option<String> {
        let x = self.traits[tr.expect_trait()];
        let n = |s: u32| self.name(s);
        if self.self_sized(tr.expect_trait()) {
            return Some("it requires `Self: Sized`".into());
        }
        if self.bounds.slice(x.b0 as usize, x.nb.max(x.ns) as usize).iter().any(|b| {
            let a = if !b.tr.is_trait() { self.pair(b.args).0 } else { b.args };
            let tr = if !b.tr.is_trait() {
                self.trait_of(b.tr.expect_item())
            } else {
                b.tr.expect_trait()
            };
            self.trargs(tr, &a)[1..].iter().any(|t| self.names_self(tr, *t, false))
        }) {
            return Some("it uses `Self` as a type parameter".into());
        }
        if x.nc != 0 {
            return Some("it has an associated constant".into());
        }
        // `x.tok` is behind the parameters.
        let word = || {
            let mut q = x.tok;
            while self.tok(q) != kw(s::TRAIT) {
                q -= 1;
            }
            q
        };
        if x.tok != 0
            && self.syms.find("rustc_dyn_incompatible_trait").is_some()
            && crate::collect::item_attr(self, word(), "rustc_dyn_incompatible_trait").is_some()
        {
            return Some("it opted out of dyn-compatibility".into());
        }
        for i in x.t0.run(x.nt) {
            let a = &self.atys[i];
            if a.name == s::IMPL || self.type_wants_sized(a.tok, x.module) {
                continue;
            }
            if self.bounds.slice(a.b0 as usize, a.nb as usize).iter().any(|b| {
                b.tr.is_trait()
                    && self.trargs(b.tr.expect_trait(), &b.args)[1..]
                        .iter()
                        .any(|t| self.names_self(tr.expect_trait(), *t, true))
            }) {
                return Some(format!("a bound of the associated type `{}` references the `Self` type", n(a.name)));
            }
            // `a.tok` is behind them.
            if a.tok != 0 && self.tok(a.tok - 1) == k::GT && self.tok(a.tok - 2) != k::LT {
                return Some(format!("the associated type `{}` has generic parameters", n(a.name)));
            }
        }
        for f in x.f0.run(x.nf) {
            let y = &self.fns[f];
            if self.wants_sized(y) || crate::collect::is_final(self, y) {
                continue;
            }
            let name = n(y.name);
            if !y.has_self {
                return Some(format!("the associated function `{name}` has no `self` parameter"));
            }
            let ps = self.list(y.params);
            // Its signature is wrong, which is told: nothing is known of it.
            if ps.is_empty() {
                continue;
            }
            if ps[1..].iter().any(|t| self.names_self(tr.expect_trait(), *t, true)) {
                return Some(format!("method `{name}` references the `Self` type in its parameters"));
            }
            if y.vari {
                return Some(format!("method `{name}` is C-variadic"));
            }
            if self.has_hidden(y.ret) {
                return Some(format!("method `{name}` references an `impl Trait` type in its return type"));
            }
            if self.names_self(tr.expect_trait(), y.ret, true) {
                return Some(format!("method `{name}` references the `Self` type in its return type"));
            }
            if y.np != y.nig {
                return Some(format!("method `{name}` has generic type parameters"));
            }
            if ps[0] != t::PARAM0 && !self.dispatches(ps[0]) {
                return Some(format!("the `self` parameter of method `{name}` cannot be dispatched on"));
            }
            // An auto trait holds for an object only if it is one of its own.
            // What the trait itself says is no matter of the method.
            let all = self.bounds.slice((x.b0 + x.na) as usize, (x.nb - x.na) as usize);
            if self.bounds.slice(y.b0 as usize, y.nb as usize).iter().any(|b| {
                if all.contains(b) {
                    return false;
                }
                if b.tr.is_trait() {
                    return !self.is_auto(b.tr)
                        && self
                            .trargs(b.tr.expect_trait(), &b.args)
                            .iter()
                            .any(|t| self.names_self(tr.expect_trait(), *t, true));
                }
                let (a, v) = self.pair(b.args);
                self.names_self(tr.expect_trait(), v, true)
                    || self
                        .trargs(self.trait_of(b.tr.expect_item()), &a)
                        .iter()
                        .any(|t| self.names_self(tr.expect_trait(), *t, true))
            }) {
                return Some(format!("method `{name}` references the `Self` type in its `where` clause"));
            }
        }
        None
    }
    /// Is `t` a receiver that leads to the vtable: a pointer to `Self`, or something around one?
    fn dispatches(&self, t: Ty) -> bool {
        if mods(t) != 0 {
            return self.deref(t).1 == t::PARAM0;
        }
        match self.tys[t] {
            Tk::App(_, s) if s.len() != 0 => {
                let t = self.list(s)[0];
                t == t::PARAM0 || self.dispatches(t)
            }
            _ => false,
        }
    }
    fn has_hidden(&self, t: Ty) -> bool {
        self.walk(t, &mut |t| matches!(self.itself(t), Some(Tk::Proj(it, _)) if self.atys[it].name == s::IMPL))
    }
    /// Does `t` have `Self` in it, other than as `Self::Type` of `tr` or a supertrait, if that is allowed?
    fn names_self(&self, tr: TraitId, t: Ty, projs: bool) -> bool {
        if mods(t) != 0 {
            return self.names_self(tr, t.base(), projs);
        }
        if t == t::PARAM0 {
            return true;
        }
        if !self.hasp(t) {
            return false;
        }
        if let Some(Tk::Proj(it, a)) = self.itself(t) {
            // Of an opaque type only what it is applied to can be `Self`.
            if let (true, Some(of)) = (projs, self.atys[it].of.peek().as_trait()) {
                let np = self.traits[tr].np;
                let mut l = vec![Bound {
                    tr: tr.into(),
                    args: if np == 1 {
                        t::PARAM0
                    } else {
                        self.intern_tuple(&(0..np).map(|i| Ty::param(i)).collect::<Vec<_>>())
                    },
                }];
                self.supers(&mut l);
                if l.contains(&Bound { tr: of.into(), args: a }) {
                    return false;
                }
            }
            return self.names_self(tr, a, projs);
        }
        self.parts_of(t).iter().any(|t| self.names_self(tr, *t, projs))
    }
    /// Is `f` true for `t` or a type that it is made of?
    pub fn walk(&self, t: Ty, f: &mut impl FnMut(Ty) -> bool) -> bool {
        let t = t.base();
        f(t) || self.parts_of(t).iter().any(|t| self.walk(*t, f))
    }
    /// The numbers of the parameters in `t`, each as often as it is there.
    pub fn params_in(&self, t: Ty, out: &mut Vec<u32>) {
        let t = t.base();
        if t.is_param() {
            out.push(t.param_number());
            return;
        }
        if let Some(Tk::Array(_, n)) = self.itself(t) {
            if let Some(n) = n.ty() {
                self.params_in(n, out);
            }
        }
        for t in self.parts_of(t) {
            self.params_in(t, out);
        }
    }
    /// The type arguments of the applied struct or enum `t`.
    pub fn app_list(&self, t: Ty) -> &[Ty] {
        let Some(Tk::App(_, s)) = self.itself(t) else {
            return &[];
        };
        self.list(s)
    }
    /// The types that `t` is made of.
    pub fn parts_of(&self, t: Ty) -> Vec<Ty> {
        match self.tys[t] {
            Tk::Array(e, _)
            | Tk::Slice(e)
            | Tk::Ptr(e)
            | Tk::FnPtr(e, _)
            | Tk::FnDef(_, e)
            | Tk::Closure(_, e)
            | Tk::Proj(_, e)
            | Tk::Dyn(_, e, _) => vec![e],
            Tk::App(_, s) | Tk::Tuple(s) => self.list(s).to_vec(),
            _ => vec![],
        }
    }
    /// `T: Unsize<U>` for the pair of types `args`.
    #[cold]
    pub fn unsizes(&self, args: Ty) -> bool {
        let (t, u) = self.pair(args);
        if mods(u) != 0 {
            return false;
        }
        if self.is_dyn(u) {
            let up = self.is_dyn(t);
            if !up && self.no_size(t) {
                return false;
            }
            return self.dyn_bounds(u).iter().all(|b| {
                let (a, v) = if !b.tr.is_trait() {
                    let (a, v) = self.pair(b.args);
                    (a, Some(v))
                } else {
                    (b.args, None)
                };
                let of = if !b.tr.is_trait() {
                    self.trait_of(b.tr.expect_item())
                } else {
                    b.tr.expect_trait()
                };
                let a = self.on_self(t, &self.trargs(of, &a)[1..]);
                if up && v.is_none() && !self.is_auto(of) {
                    return self.virt(of, a);
                }
                self.holds(b.tr, v.map_or(a, |v| self.intern_tuple(&[a, v])), 0)
            });
        }
        if mods(t) != 0 {
            return false;
        }
        match (self.tys[t], self.tys[u]) {
            (Tk::Array(x, _), Tk::Slice(y)) => x == y,
            (Tk::App(d, a), Tk::App(x, b)) if d == x && !self.adts[d].is_enum() => {
                // Only the last field may change, by parameters that it alone has.
                self.ends_open(d)
                    && self.ends_alone(d)
                    && (0..a.len()).all(|j| self.in_tail(d, j) || self.list(a)[j as usize] == self.list(b)[j as usize])
                    && self.unsizes(self.intern_tuple(&[self.tail_type(t), self.tail_type(u)]))
            }
            _ => false,
        }
    }
    /// Is the last field of struct `d`, which ends in a type parameter, the only one that this is a part of?
    pub fn ends_alone(&self, d: AdtId) -> bool {
        let a = &self.adts[d];
        !self
            .fields
            .slice(a.f0 as usize, a.nf.saturating_sub(1) as usize)
            .iter()
            .any(|f| self.mentions(f.ty, &|i| self.in_tail(d, i)))
    }
    /// Does parameter `i` of struct `d` tell what that ends in?
    pub fn in_tail(&self, d: AdtId, i: u32) -> bool {
        let x = self.adts[d].tail;
        x == Ty::param(i) || !x.is_param() && self.mentions(x, &|j| i == j)
    }
    /// Does struct `d` end in a parameter, or in an associated type of some?
    pub fn ends_open(&self, d: AdtId) -> bool {
        let x = self.adts[d].tail;
        x.is_param() || matches!(self.itself(x), Some(Tk::Proj(..)))
    }
    /// Is a call of a fn of trait `tr` with these arguments one through a vtable?
    #[inline]
    pub fn virt(&self, tr: TraitId, args: Ty) -> bool {
        self.has_dyn()
            && self.is_dyn(self.trargs(tr, &args)[0])
            && self
                .dyn_bounds(self.trargs(tr, &args)[0])
                .contains(&Bound { tr: tr.into(), args })
    }
    /// The bounds of the associated types of trait `tr` that an object of shape `d` names.
    fn dyn_asks(&self, tr: TraitId, d: u32) -> impl Iterator<Item = &Bound> + '_ {
        let x = self.traits[tr];
        let items = self.shape(d).1;
        x.t0.run(x.nt).filter(move |i| items.contains(i)).flat_map(move |i| {
            let y = self.atys[i].clone();
            self.bounds.slice(y.b0 as usize, y.nb as usize)
        })
    }
    /// Do the associated types of an object, for which `args: tr` holds, satisfy the bounds that the trait has for
    /// them?
    #[cold]
    pub fn dyn_types(&self, tr: TraitId, args: Ty, depth: u32) -> bool {
        let Some(Tk::Dyn(d, _, _)) = self.itself(self.trargs(tr, &args)[0]) else {
            unreachable!()
        };
        self.dyn_asks(tr, d)
            .all(|b| self.holds(b.tr, self.subst(b.args, self.trargs(tr, &args)), depth + 1))
    }
    /// Is fn `f` of a trait, with these arguments of the fn, one of an object?
    #[inline]
    pub fn fn_virt(&self, f: FnId, args: Ty) -> bool {
        self.has_dyn() && self.through(f, args)
    }
    #[cold]
    fn through(&self, f: FnId, args: Ty) -> bool {
        let l = self.tuple_of(args);
        if !self.is_dyn(l[0]) {
            return false;
        }
        let tr = self.fns[f].home.expect_trait();
        // Those have a slot of another kind: `FSPREAD`.
        if is_fn_trait(tr) {
            return false;
        }
        self.virt(tr, self.on_self(l[0], &l[1..self.traits[tr].np as usize]))
            && !crate::collect::is_final(self, &self.fns[f])
    }
    /// Has fn `f` of a trait a slot?
    pub fn has_slot(&self, f: FnId) -> bool {
        let x = &self.fns[f];
        x.has_self && x.np == x.nig && !self.wants_sized(x) && !crate::collect::is_final(self, x)
    }
    /// Has fn `f` of trait `tr` a bound that is wrong for these arguments, so that nobody can call it?
    fn no_slot(&self, f: FnId, tr: Asks, args: Ty) -> bool {
        let x = &self.fns[f];
        self.bounds.slice(x.b0 as usize, x.nb as usize).iter().any(|b| {
            b.tr != tr && b.tr.is_trait() && {
                let a = self.subst(b.args, self.tuple_of(args));
                !self.holds(b.tr, a, 0)
            }
        })
    }
    /// Is a fn of a trait only there for `Self: Sized`?
    fn wants_sized(&self, x: &Func) -> bool {
        x.sized || self.asks_size(t::PARAM0, self.bounds.slice(x.b0 as usize, x.nb as usize))
    }
    /// What the vtable of trait `b` holds behind the first three words. That of the first supertrait is the beginning.
    pub fn slots(&self, b: Bound) -> Vec<Slot> {
        fn go(g: &G, b: Bound, on: &mut Vec<Bound>, out: &mut Vec<Slot>) {
            if on.contains(&b) {
                return;
            }
            on.push(b);
            let x = g.traits[b.tr.expect_trait()];
            let mut first = true;
            for s in g.bounds.slice(x.b0 as usize, x.ns as usize) {
                if !s.tr.is_trait() || g.is_auto(s.tr) {
                    continue;
                }
                let s = Bound { tr: s.tr, args: g.subst(s.args, g.trargs(b.tr.expect_trait(), &b.args)) };
                go(g, s, on, out);
                if !std::mem::take(&mut first) && !out.contains(&Slot::Up(s)) {
                    out.push(Slot::Up(s));
                }
            }
            if is_fn_trait(b.tr) {
                out.push(Slot::Call(b.tr.expect_trait(), b.args));
                return;
            }
            for f in x.f0.run(x.nf) {
                if g.has_slot(f) {
                    out.push(Slot::Fn(f, b.args));
                }
            }
        }
        let mut out = vec![];
        go(self, b, &mut vec![], &mut out);
        out
    }
    /// Does the vtable of `b` begin with that of `want`?
    fn begins(&self, mut b: Bound, want: Bound) -> bool {
        loop {
            if b == want {
                return true;
            }
            let x = self.traits[b.tr.expect_trait()];
            let Some(s) = self
                .bounds
                .slice(x.b0 as usize, x.ns as usize)
                .iter()
                .find(|s| s.tr.is_trait() && !self.is_auto(s.tr))
            else {
                return false;
            };
            b = Bound { tr: s.tr, args: self.subst(s.args, self.trargs(b.tr.expect_trait(), &b.args)) };
        }
    }
    /// The slot of the vtable of `dyn` type `from` that leads to that of `to`, for a supertrait. 0: it begins with it.
    pub fn up_slot(&self, from: Ty, to: Ty) -> u32 {
        let Some(want) = self.dyn_ref(to, from) else { return 0 };
        let b = self.dyn_ref(from, from).unwrap();
        if self.begins(b, want) {
            return 0;
        }
        self.slots(b)
            .iter()
            .position(|s| matches!(s, Slot::Up(b) if self.begins(*b, want)))
            .unwrap() as u32
            + 3
    }
    /// The slot of fn `f` in the vtable of the object that is `Self` in `args`, those of the trait of `f`.
    pub fn slot_of(&self, f: FnId, args: Ty) -> u32 {
        let me = self.tuple_of(args)[0];
        let b = self.dyn_ref(me, me).unwrap();
        let tr = self.fns[f].home.expect_trait();
        let (all, args) = (self.tuple_of(args), self.on_self(me, &self.tuple_of(args)[1..self.traits[tr].np as usize]));
        // The one place that says how a receiver travels: a pointer (also in a transparent struct) as its first word,
        // which is the thin pointer to the value; another struct around one by address, where the first word is that
        // pointer too. It changes if small structs ever travel in registers.
        let me = match self.first_param(&self.fns[f]) {
            t::PARAM0 => t::PARAM0,
            t => self.inner(self.subst(t, all)),
        };
        let held = if mods(me) == 0 && me != t::PARAM0 {
            CodeRef::IN_STRUCT
        } else {
            0
        };
        match self.slots(b).iter().position(|s| *s == Slot::Fn(f, args)) {
            Some(i) => held | (i as u32 + 3),
            None => fail(
                self.fns[f].sig,
                format!("the method `{}` cannot be invoked on a trait object", self.name(self.fns[f].name)),
            ),
        }
    }
    /// How `dyn` type `t` can be called: as `callable`.
    #[cold]
    pub fn dyn_call(&self, t: Ty) -> Option<(CallBy, Ty, Ty)> {
        let l = self.dyn_bounds(t);
        for tr in [FN, FNMUT, FNONCE] {
            let Some(b) = l.iter().find(|b| b.tr == tr) else {
                continue;
            };
            let r = l.iter().find_map(|x| {
                if x.tr == Asks::item(OUTPUT) {
                    let (a, r) = self.pair(x.args);
                    (a == b.args).then_some(r)
                } else {
                    None
                }
            })?;
            return Some((fn_rank(tr), self.pair(b.args).1, r));
        }
        None
    }
    /// The slot for calls of `dyn` type `t`, by reference; those of `dyn FnOnce`, which only a box can hold, drop it
    /// too.
    pub fn call_slot(&self, t: Ty) -> u32 {
        let l = self.slots(self.dyn_ref(t, t).unwrap());
        let at = |w| l.iter().position(|s| matches!(s, Slot::Call(tr, _) if *tr == w));
        at(FN).or_else(|| at(FNMUT)).or_else(|| at(FNONCE)).unwrap() as u32 + 3
    }
    /// The code to call a value of type `t` by its address, and if `once` to drop it.
    fn shared(&self, t: Ty, tr: TraitId, args: Ty, depth: u32) -> CodeRef {
        let once = tr == FNONCE;
        if self.callable(t).is_none() {
            let args = self.intern_tuple(&[t, self.pair(args).1, fn_rank(tr).tag()]);
            return self.instance_code(if once { FONCE.into() } else { FSHIM.into() }, args, depth);
        }
        let direct = mods(t) == 0
            && matches!(self.itself(t), Some(Tk::Closure(c, _))
                if { let c = &self.clos[c]; c.caps.peek().len() != 0
                    && (!once || c.kind.peek() == CloKind::FnOnce || !self.needs_drop(t) && !c.is_lending()) });
        if direct {
            return self.code_of(t, depth);
        }
        self.instance_code(if once { FONCE.into() } else { FSHIM.into() }, self.intern_tuple(&[t]), depth)
    }
    /// The last field of struct `t`, and its type.
    pub fn last_field(&self, t: Ty) -> (u32, Ty) {
        let l = self.all_fields(t);
        let x = l.last().unwrap();
        (x.1, x.2)
    }
    /// The type that object `o` is a vtable of, unless `o` is from a library.
    #[cold]
    pub fn vtable_of(&self, o: u32) -> Option<Ty> {
        self.vtabs
            .lock()
            .unwrap()
            .iter()
            .find(|x| *x.1 == o)
            .map(|x| x.0.of)
            .or_else(|| self.old_vtable(o))
    }
    #[cold]
    fn old_vtable(&self, o: u32) -> Option<Ty> {
        if o < self.base.objs {
            self.keys_of(crate::pre::VTABLE).find(|x| x[4] == o).map(|x| Ty::of_bits(x[1]))
        } else {
            None
        }
    }
    /// Is object `o` a vtable for `dyn` type `d`? What libraries have is believed.
    #[cold]
    pub fn is_vtable(&self, o: u32, d: Ty) -> bool {
        if o < self.base.objs {
            return true;
        }
        let Some(key) = self.vtabs.lock().unwrap().iter().find(|x| *x.1 == o).map(|x| *x.0) else {
            return false;
        };
        let Some(b) = self.dyn_ref(d, d) else { return true };
        key.asks.is_some_and(|tr| {
            self.begins(
                Bound { tr, args: key.args },
                Bound {
                    tr: b.tr,
                    args: self.on_self(key.of, &self.trargs(b.tr.expect_trait(), &b.args)[1..]),
                },
            )
        })
    }
    /// What `FNADDR` with a kind that is not 0 is the address of: 1: the vtable of a type for an object, 2: its name.
    pub fn data_of(&self, kind: u32, t: Ty, depth: u32) -> u32 {
        if kind == 1 {
            let (t, o) = self.pair(t);
            self.vtable(t, o, depth)
        } else {
            self.name_obj(t).0
        }
    }
    /// What `t: Unsize<u>` is about: of structs, their last fields.
    #[cold]
    pub fn unsized_end(&self, mut t: Ty, mut u: Ty) -> (Ty, Ty) {
        while mods(t) | mods(u) == 0 {
            let (Tk::App(d, ..), Tk::App(x, ..)) = (self.tys[t], self.tys[u]) else {
                break;
            };
            if d != x {
                break;
            }
            (t, u) = (self.tail_type(t), self.tail_type(u));
        }
        (t, u)
    }
    /// The object with the vtable of `t` for the `dyn` type `o`.
    pub fn vtable(&self, t: Ty, o: Ty, depth: u32) -> u32 {
        let (t, o) = self.unsized_end(t, o);
        if !self.is_dyn(o) {
            return self.vtable_for(t, None, depth);
        }
        let Some(b) = self.dyn_ref(o, o) else {
            return self.vtable_for(t, None, depth);
        };
        self.vtable_for(t, Some(b), depth)
    }
    /// `b` has the `dyn` type as `Self`, so that all types with the same slots share them.
    fn vtable_for(&self, t: Ty, b: Option<Bound>, depth: u32) -> u32 {
        let own = |b: &Bound| {
            let l = self.trargs(b.tr.expect_trait(), &b.args);
            self.on_self(t, &l[1..])
        };
        let key = VtableKey {
            of: t,
            asks: b.map(|b| b.tr),
            args: b.map_or(Ty::NONE, |b| own(&b)),
            other_overflow: crate::pre::other().overflow,
        };
        if let Some(o) = self.vtabs.lock().unwrap().get(&key) {
            return *o;
        }
        if !key.other_overflow {
            let asks = key.asks.map_or(NONE, Asks::bits);
            if let Some(o) = self.made([crate::pre::VTABLE, key.of.bits(), asks, key.args.bits()]) {
                return o;
            }
        }
        self.for_vtable(|| self.new_vtable(t, b, key, depth))
    }
    fn new_vtable(&self, t: Ty, b: Option<Bound>, key: VtableKey, depth: u32) -> u32 {
        let own = |b: &Bound| {
            let l = self.trargs(b.tr.expect_trait(), &b.args);
            self.on_self(t, &l[1..])
        };
        let y = self.layout(t);
        let pw = self.pw as usize;
        let l = b.map_or(vec![], |b| self.slots(b));
        let mut bytes = vec![0; (3 + l.len()) * pw];
        bytes[pw..2 * pw].copy_from_slice(&(y.size as u64).to_le_bytes()[..pw]);
        bytes[2 * pw..3 * pw].copy_from_slice(&(y.align() as u64).to_le_bytes()[..pw]);
        let mut relocs = vec![];
        if self.needs_drop(t) {
            relocs.push((
                0,
                self.fn_obj(if self.is_box(t) {
                    self.box_drop(t, depth + 1)
                } else {
                    CodeRef::of_instance(if self.coro(t).is_some() {
                        self.instance(FCORO.into(), self.intern_tuple(&[t]), depth + 1)
                    } else {
                        self.instance(FDROP.into(), t, depth + 1)
                    })
                }),
                0,
            ));
        }
        for (i, s) in l.iter().enumerate() {
            let o = match *s {
                Slot::Fn(f, args) => {
                    let tr = self.fns[f].home.expect_trait();
                    let a = own(&Bound { tr: tr.into(), args });
                    let l = if self.traits[tr].np == 1 {
                        self.intern_tuple(&[a])
                    } else {
                        a
                    };
                    if self.no_slot(f, tr.into(), l) {
                        continue;
                    }
                    self.fn_obj(self.resolve(f.into(), l, depth + 1))
                }
                Slot::Up(b) => self.vtable_for(t, Some(b), depth + 1),
                Slot::Call(tr, args) => self.fn_obj(self.shared(t, tr, args, depth + 1)),
            };
            relocs.push((((3 + i) * pw) as u32, o, 0));
        }
        let o = self.new_obj(Obj {
            unset: vec![],
            bytes,
            relocs,
            align: self.pw,
            cst: false,
            own: None,
            var: false,
            val: false,
        });
        *self.vtabs.lock().unwrap().entry(key).or_insert(o)
    }
    /// The names in `Fn(A, B) -> C`: `args` has a tuple with the parameters, and `result` the type behind the arrow.
    fn parameters_and_result(&self, args: &[Ty], result: &[Ty]) -> Option<(Vec<String>, String)> {
        let [of] = *args else { return None };
        if of != t::UNIT && (mods(of) != 0 || !matches!(self.itself(of), Some(Tk::Tuple(..)))) {
            return None;
        }
        let of = self.tuple_of(of).iter().map(|t| self.tyname(*t)).collect();
        let result = result.first().filter(|t| **t != t::UNIT);
        Some((of, result.map_or(String::new(), |t| format!(" -> {}", self.tyname(*t)))))
    }
    /// The name of `dyn` type `t`.
    pub fn dyn_name(&self, t: Ty) -> String {
        let Some(Tk::Dyn(d, l, _)) = self.itself(t) else {
            unreachable!()
        };
        let (tr, items, autos) = self.shape(d);
        let l = self.tuple_of(l);
        let mut p = vec![];
        if let Some(tr) = tr {
            let (a, v) = l.split_at(l.len() - items.len());
            let mut x: Vec<String> = a.iter().map(|t| self.tyname(*t)).collect();
            x.extend(
                items
                    .iter()
                    .zip(v)
                    .map(|(i, t)| format!("{} = {}", self.name(self.atys[*i].name), self.tyname(*t))),
            );
            let n = self.trimmed_path(mkdef(d::TRAIT, tr.bits()));
            let is_fn = matches!(tr, FN | FNMUT | FNONCE);
            p.push(if let Some((of, result)) = is_fn.then(|| self.parameters_and_result(a, v)).flatten() {
                format!("{n}({}){result}", of.join(", "))
            } else if x.is_empty() {
                n
            } else {
                format!("{n}<{}>", x.join(", "))
            });
        }
        p.extend(autos.iter().map(|a| self.trimmed_path(mkdef(d::TRAIT, a.bits()))));
        format!("dyn {}", p.join(" + "))
    }
}

impl Fx<'_> {
    /// Until 2018, a trait at `start` where a type is due is one without the `dyn`.
    #[cold]
    #[inline(never)]
    pub(super) fn bare_dyn(&mut self, start: u32) -> Ty {
        let g = self.g;
        if g.edition_of_type(start) >= "2021" {
            fail(start, "expected a type, found a trait");
        }
        if start < crate::X0 && g.mine(start) {
            g.lint.note(
                g,
                start,
                crate::lint::l::bare_trait_objects,
                "trait objects without an explicit `dyn` are deprecated".into(),
            );
        }
        self.p = start;
        let near = start > 0
            && matches!(g.tok(start - 1), x if x == k::AND || x == k::ANDAND || x.kind() == k::LIFE || x == kw(s::MUT)
                || x == kw(s::CONST));
        let r = self.dyn_ty(near);
        // What its text says of lifetimes counts, as behind a `dyn`.
        self.nominal_ty = true;
        r
    }
    /// `Any::downcast_ref` before 2021, where the trait `tr` at `start` has no item `t`: that is one of `dyn Any`.
    #[cold]
    pub(super) fn bare_owner(&mut self, tr: TraitId, t: u32, start: u32) -> Option<Ty> {
        let g = self.g;
        if t.kind() != k::IDENT
            || g.traits[tr].np as usize != self.tq.len() + 1
            || g.names.get(Owner::of_trait(tr), t.payload()).val.is_some()
            || g.edition_of(start) >= "2021"
        {
            return None;
        }
        let l = std::mem::take(&mut self.tq);
        let l = self.tuple(&l);
        Some(self.mkdyn(g.mkshape(Some(tr), &[], &[]), l, t::UNMARKED))
    }
    /// `dyn A + B`. `near`: right behind `&` or `*`, where rustc does not take a `+`.
    #[cold]
    #[inline(never)]
    /// Is the token at `q` a `dyn` of the edition 2015 that a macro put before a bound? By itself it was a name.
    pub(super) fn ident_dyn(&self, q: u32) -> bool {
        self.g.tok(q) == tok(k::IDENT, s::DYN) && matches!(self.g.tok(q + 1).kind(), k::IDENT | k::LIFE | k::LP)
    }
    pub(super) fn dyn_ty(&mut self, near: bool) -> Ty {
        let g = self.g;
        if self.trees.on {
            self.trees.is(said::Of::Object);
        }
        let start = self.p;
        if self.t() == kw(s::DYN) || self.ident_dyn(self.p) {
            self.p += 1;
        }
        let (binds, sized, relaxes) = (std::mem::take(&mut self.binds), self.sized, std::mem::take(&mut self.relaxes));
        let mut l = vec![];
        self.binder(true);
        // `!` stands for `Self`, which has no name here.
        self.bound_list(t::NEVER, &mut l);
        if let Some(b) = l.iter().find(|b| b.tr.is_trait() && !g.is_auto(b.tr)) {
            self.object_lives(b.tr.expect_trait());
        }
        let mark = self.binder_end();
        if l.iter().any(|b| b.tr.is_trait() && g.traits[b.tr.expect_trait()].is_alias()) {
            self.expand_aliases(&mut l, start);
        }
        if std::mem::replace(&mut self.relaxes, relaxes) {
            fail(start, "`?Trait` is not permitted in trait object types");
        }
        (self.binds, self.sized) = (binds, sized);
        if near {
            let mut q = start;
            while q < self.p {
                match g.tok(q).kind() {
                    k::LP | k::LB | k::NTO => q += g.tok(q).payload(),
                    k::LT | k::SHL => {
                        q = g.skip_angles(q);
                        continue;
                    }
                    _ => {
                        if g.tok(q) == k::PLUS {
                            fail(start, "ambiguous `+` in a type");
                        }
                    }
                }
                q += 1;
            }
        }
        let mut autos: Vec<TraitId> = l.iter().filter_map(|b| b.tr.as_trait()).filter(|tr| g.is_auto(*tr)).collect();
        autos.sort_unstable();
        autos.dedup();
        let mut own = l.iter().filter(|b| b.tr.is_trait() && !g.is_auto(b.tr));
        let me = own.next().copied();
        if own.next().is_some() {
            fail(start, "only auto traits can be used as additional traits in a trait object");
        }
        if l.iter().any(|b| b.tr == self.lang_tr(La::TSIZED)) {
            fail(
                start,
                if l.len() > 1 && me.is_some() {
                    "only auto traits can be used as additional traits in a trait object"
                } else {
                    "the trait `Sized` is not dyn compatible"
                },
            );
        }
        if me.is_none() && autos.is_empty() {
            fail(start, "at least one trait is required for an object type");
        }
        let mut items: Vec<(ATyId, Ty)> = l
            .iter()
            .filter(|b| !b.tr.is_trait())
            .map(|b| (b.tr.expect_item(), self.pair(b.args).1))
            .collect();
        items.sort_unstable_by_key(|x| x.0);
        if let Some(w) = items.windows(2).find(|w| w[0].0 == w[1].0) {
            fail(
                start,
                format!("the value of the associated type `{}` is already specified", g.name(g.atys[w[0].0].name)),
            );
        }
        let mut l = if let Some(b) = me.filter(|b| g.traits[b.tr.expect_trait()].np != 1) {
            self.elems(b.args).split_off(1)
        } else {
            vec![]
        };
        // It is also a type that may be given, as `Infallible`.
        let lacks = |b: Bound| {
            (0..l.len()).any(|i| {
                l[i] == t::NEVER
                    && self
                        .default_at(g.traits[b.tr.expect_trait()].gt & !GC, i as u32)
                        .is_some_and(|q| g.tok(q) == kw(s::SELFTY))
            })
        };
        if l.contains(&t::NEVER) && me.is_some_and(lacks) {
            fail(start, "a type parameter whose default is `Self` must be given in a trait object");
        }
        l.extend(items.iter().map(|x| x.1));
        let d = g.mkshape(me.map(|b| b.tr.expect_trait()), &items.iter().map(|x| x.0).collect::<Vec<_>>(), &autos);
        if self.stands == Stands::Alias && g.own(start) {
            self.aldyn.push(d);
            g.see_shape(d | IN_ALIAS, start);
        } else {
            g.see_shape(d, start);
        }
        let l = self.tuple(&l);
        self.mkdyn(d, l, mark)
    }
    pub(super) fn mkdyn(&mut self, d: u32, l: Ty, m: Ty) -> Ty {
        let l = self.norm(l, false);
        if !l.is_local() {
            self.intern(Tk::Dyn(d, l, m))
        } else {
            self.newlt(Lt::Dyn(d, l, m))
        }
    }
    /// The trait of `dyn` type `t`, about `me`, and behind it what is asked of its associated types and its auto
    /// traits.
    pub(super) fn dyn_parts(&mut self, t: Ty, me: Ty) -> Vec<Bound> {
        let g = self.g;
        let Lt::Dyn(d, l, _) = self.lk(t) else { unreachable!() };
        let (tr, items, autos) = g.shape(d);
        let l = self.elems(l);
        let mut out = vec![];
        if let Some(tr) = tr {
            let n = l.len() - items.len();
            let b = Bound {
                tr: tr.into(),
                args: if n == 0 {
                    me
                } else {
                    self.tuple(&[&[me], &l[..n]].concat())
                },
            };
            out.push(b);
            for (i, v) in items.iter().zip(&l[n..]) {
                let a = self.sup_args(b, g.trait_of(*i).into()).unwrap();
                let args = self.tuple(&[a, *v]);
                out.push(Bound { tr: Asks::item(*i), args });
            }
        }
        out.extend(autos.iter().map(|a| Bound { tr: (*a).into(), args: me }));
        out
    }
    /// The arguments of `tr`, which is the trait of `b` or a supertrait of it.
    fn sup_args(&mut self, b: Bound, tr: Asks) -> Option<Ty> {
        if b.tr == tr {
            return Some(b.args);
        }
        let g = self.g;
        if !b.tr.is_trait() {
            return None;
        }
        if g.traits[b.tr.expect_trait()].state == BoundsAre::Unread {
            crate::decls::trait_bounds(g, b.tr.expect_trait());
        }
        let x = g.traits[b.tr.expect_trait()];
        let l = if x.np == 1 { vec![b.args] } else { self.elems(b.args) };
        let gv = self.ltl.len() as u32;
        self.ltl.extend(l);
        g.bounds.slice(x.b0 as usize, x.ns as usize).iter().find_map(|s| {
            if !s.tr.is_trait() {
                None
            } else {
                let args = self.inst(s.args, gv);
                self.sup_args(Bound { tr: s.tr, args }, tr)
            }
        })
    }
    /// The arguments of all supertraits `tr` of `b`, and its own.
    fn all_sup(&mut self, b: Bound, tr: Asks, out: &mut Vec<Ty>) {
        let g = self.g;
        if b.tr == tr {
            if !out.iter().any(|x| self.same(*x, b.args) == Answer::Yes) {
                out.push(b.args);
            }
            return;
        }
        if !b.tr.is_trait() {
            return;
        }
        if g.traits[b.tr.expect_trait()].state == BoundsAre::Unread {
            crate::decls::trait_bounds(g, b.tr.expect_trait());
        }
        let x = g.traits[b.tr.expect_trait()];
        let l = if x.np == 1 { vec![b.args] } else { self.elems(b.args) };
        let gv = self.ltl.len() as u32;
        self.ltl.extend(l);
        for s in g.bounds.slice(x.b0 as usize, x.ns as usize) {
            if s.tr.is_trait() {
                let args = self.inst(s.args, gv);
                self.all_sup(Bound { tr: s.tr, args }, tr, out);
            }
        }
    }
    /// What the trait asks of the associated types of an object, for which `args: tr` holds.
    #[cold]
    pub(super) fn dyn_types(&mut self, tr: TraitId, args: Ty, tk: u32) {
        let g = self.g;
        let me = self.trself(tr, args);
        let me = self.sh(me);
        if !self.dynamic(me) {
            return;
        }
        let Lt::Dyn(d, _, _) = self.lk(me) else { unreachable!() };
        if self.proofs.contains(&(tr.into(), args)) {
            fail(tk, format!("overflow evaluating the requirement `{}`", g.brname(tr.into(), self.norm(args, false))));
        }
        self.proofs.push((tr.into(), args));
        let l = if g.traits[tr].np == 1 {
            vec![args]
        } else {
            self.elems(args)
        };
        let gv = self.ltl.len() as u32;
        self.ltl.extend(l);
        for b in g.dyn_asks(tr, d) {
            let a = self.inst(b.args, gv);
            self.oblige(b.tr, a, Written::at(tk));
        }
        self.proofs.pop();
    }
    /// Does the trait of `dyn` type `x` have a method `name` that takes `self` this way?
    #[cold]
    pub(super) fn of_object(&mut self, x: Ty, name: u32, rm: u32) -> bool {
        let g = self.g;
        let Lt::Dyn(d, _, _) = self.lk(x) else { unreachable!() };
        let Some(tr) = g.shape(d).0 else { return false };
        let mut l = vec![Bound { tr: tr.into(), args: self.identity(tr) }];
        g.supers(&mut l);
        l.iter().any(|b| {
            b.tr.is_trait() && {
                let t = g.traits[b.tr.expect_trait()];
                (t.f0.run(t.nf)).any(|f| {
                    let y = &g.fns[f];
                    y.name == name && y.has_self && g.by(y) == rm && !g.odd_self(y)
                })
            }
        })
    }
    /// Is `tr` the trait of `dyn` type `x` or one above it? What is known of the type by other bounds or impls has no
    /// precedence.
    #[cold]
    pub(super) fn of_its_trait(&mut self, tr: TraitId, x: Ty) -> bool {
        let g = self.g;
        let Lt::Dyn(d, _, _) = self.lk(x) else { unreachable!() };
        let Some(own) = g.shape(d).0 else { return false };
        if own == tr {
            return true;
        }
        let mut l = vec![Bound { tr: own.into(), args: self.identity(own) }];
        g.supers(&mut l);
        l.iter().any(|b| b.tr == tr)
    }
    /// From here on it is known what holds for `dyn` type `t`.
    #[cold]
    #[inline(never)]
    pub(super) fn know_dyn(&mut self, t: Ty) {
        let t = self.sh(t);
        if self.seenp.contains(&t) {
            return;
        }
        self.used = true;
        self.seenp.push(t);
        for b in self.dyn_parts(t, t) {
            self.assume(b);
        }
    }
    /// Is it `dyn` something?
    #[inline]
    pub(super) fn dynamic(&self, t: Ty) -> bool {
        self.g.has_dyn() && {
            let t = self.sh(t);
            mods(t) == 0 && matches!(self.lk(t), Lt::Dyn(..))
        }
    }
    /// Asks for `b`, so that the value before the cursor, a `from`, can become a `to`. If it does not hold the whole
    /// value is marked, and what it was to become is said.
    #[cold]
    fn oblige_for_cast(&mut self, b: Bound, from: Ty, to: Ty) {
        let last = self.p.saturating_sub(1);
        let Err(mut error) = guard(|| self.oblige(b.tr, b.args, Written::at(last))) else {
            return;
        };
        if !error.has_code("E0277") && !error.has_code("E0271") {
            // That a closure is of another kind is told of the closure.
            error.raise();
        }
        let more = error.more.get_or_insert_default();
        more.begins = Some(crate::spans::value_before(self.g, self.p));
        more.cast = Some(crate::typenames::telling(|| (self.tn(from), self.tn(to))));
        error.raise()
    }
    /// The pointer `e` to `f` as one of type `w`, to `dyn` type `o`.
    #[cold]
    #[inline(never)]
    pub(super) fn to_dyn(&mut self, e: E, w: Ty, o: Ty, f: Ty) -> Option<E> {
        let g = self.g;
        let tk = self.p.saturating_sub(1);
        if let Lt::Dyn(d2, l2, _) = if mods(f) == 0 { self.lk(f) } else { Lt::Var } {
            let Lt::Dyn(d1, l1, _) = self.lk(o) else { unreachable!() };
            if d1 == d2 {
                return self.unify(l1, l2).then(|| e.typed(w));
            }
            let ((t1, ..), (_, _, a2)) = (g.shape(d1), g.shape(d2));
            self.know_dyn(f);
            let parts = self.dyn_parts(o, f);
            let me = self.dyn_parts(f, f)[0];
            let up = if let Some(t1) = t1 {
                let mut l = vec![];
                if me.tr.is_trait() {
                    self.all_sup(me, t1.into(), &mut l);
                }
                let mine = parts[0].args;
                let i = if l.len() == 1 {
                    0
                } else {
                    let n: Vec<usize> = (0..l.len()).filter(|i| self.same(l[*i], mine) != Answer::No).collect();
                    let [i] = n[..] else { return None };
                    i
                };
                if !self.unify(l[i], mine) {
                    return None;
                }
                me.tr != t1 || self.same(me.args, mine) != Answer::Yes
            } else {
                false
            };
            for b in &parts {
                if g.is_auto(b.tr)
                    && !b.tr.as_trait().is_some_and(|tr| a2.contains(&tr))
                    && self.sup_args(me, b.tr).is_none()
                {
                    return None;
                }
                self.oblige(b.tr, b.args, Written::at(tk));
            }
            if !up {
                return Some(e.typed(w));
            }
            let F(p, m) = self.unpack(e).v() else { unreachable!() };
            // Equal supertraits are found only once the types are known.
            let ty = self.tuple(&[f, o]);
            let k = self.raw(op::SIZEOF, Mode::NONE, ty, intr::UPCAST as u32, 0);
            let (r, end) = (self.newlocal(t::USIZE, 0), self.label());
            self.set(r, m);
            let z = self.imm(0);
            let c = self.bin(op::NE, t::USIZE, k, z);
            self.br(false, c, end);
            let k = self.raw(op::SIZEOF, Mode::NONE, ty, intr::UPCAST as u32, 0);
            let at = self.e2(op::WADD, t::USIZE, m, k);
            let v = self.load(t::USIZE, at, 0);
            self.set(r, v);
            self.bind(end);
            return Some(E::new(w, F(p, mk(LOC, r))));
        }
        if self.unsized_(f) {
            // Nothing else can be made of a `str` or a slice.
            if mods(f) == 0 && (f == t::STR || matches!(self.lk(f), Lt::Slice(_))) {
                let at = crate::attr::start_of(g, self.p);
                for b in self.dyn_parts(o, f) {
                    self.oblige(b.tr, b.args, Written::at(at));
                }
                self.no_size(f, at);
            }
            return None;
        }
        if self.may_open(f) && !self.env_asks_size(f) || !self.opaque_sized(f) {
            self.no_size(f, crate::attr::start_of(g, self.p));
        }
        for b in self.dyn_parts(o, f) {
            if self.telling {
                self.oblige_for_cast(b, e.ty(), w);
            } else {
                self.oblige(b.tr, b.args, Written::at(tk));
            }
        }
        let p = self.s(e);
        let l = self.tuple(&[f, o]);
        let v = self.raw(op::FNADDR, Mode::NONE, t::USIZE, 1, l.bits());
        Some(E::new(w, F(p, v)))
    }
    /// What `a: Unsize` says of its types where not all are known: an array becomes a slice of the same elements, and
    /// only the end of a struct changes. Is it settled?
    #[cold]
    #[inline(never)]
    pub(super) fn known_unsize(&mut self, a: Ty) -> bool {
        let (f, w) = self.pair(a);
        let (f, w) = (self.sh(f), self.sh(w));
        if mods(f) | mods(w) != 0 || self.is_var(f) || self.is_var(w) {
            return false;
        }
        match (self.lk(f), self.lk(w)) {
            (Lt::Array(x, _), Lt::Slice(y)) => self.unify(x, y),
            (Lt::App(d, s), Lt::App(e, z)) if d == e => {
                let i = self.g.adts[d].tail.param_number();
                if i >= s.len() || self.g.adts[d].is_enum() {
                    return false;
                }
                for j in 0..s.len() {
                    if j != i {
                        let (x, y) = (self.telem(s, j), self.telem(z, j));
                        if !self.unify(x, y) {
                            return false;
                        }
                    }
                }
                let l = [self.telem(s, i), self.telem(z, i)];
                let l = self.tuple(&l);
                self.known_unsize(l)
            }
            _ => false,
        }
    }
    /// Is there a bound `f: Unsize<o>`?
    #[inline]
    pub(super) fn by_unsize(&self, f: Ty, o: Ty) -> bool {
        let tr = self.g.lang_tr(La::UNSIZE);
        self.env.iter().any(|b| b.tr == tr && self.g.tuple_of(b.args) == [f, o])
    }
    /// The pointer `e` to `f` as one of type `w`, to `o`: by a bound, so that only an instance knows the metadata.
    #[cold]
    #[inline(never)]
    pub(super) fn to_param(&mut self, e: E, w: Ty, o: Ty, f: Ty) -> Option<E> {
        if self.may_open(f) && !self.env_asks_size(f) {
            self.err("unsupported: a coercion by a bound from a type that may have no size");
        }
        // Such instances have a second body.
        if !self.is_open_ptr(w) {
            return Some(e.typed(w));
        }
        let p = self.s(e);
        let l = self.tuple(&[f, o]);
        let k = self.raw(op::SIZEOF, Mode::NONE, l, intr::ULEN as u32, 0);
        let (r, end) = (self.newlocal(t::USIZE, 0), self.label());
        self.set(r, k);
        let z = self.imm(-1);
        let c = self.bin(op::EQ, t::USIZE, k, z);
        self.br(false, c, end);
        let v = self.raw(op::FNADDR, Mode::NONE, t::USIZE, 1, l.bits());
        self.set(r, v);
        self.bind(end);
        Some(self.pack(E::new(w, F(p, mk(LOC, r)))))
    }
    /// The raw pointer `e` as another one, neither of which is thin: coerced if possible, else both must have the same
    /// metadata. `check_ptr_ptr_cast` in rustc.
    #[cold]
    #[inline(never)]
    pub(super) fn cast_wide(&mut self, e: E, from: Ty, to: Ty) -> E {
        if let Some(r) = self.coerce_refs(e, to, from) {
            return r;
        }
        let (a, b) = (self.der(from).1, self.der(to).1);
        // Where only the target is an object, rustc settles for making one, whether that can be done or not. But
        // `*const` is not coerced to `*mut`.
        let (mut x, mut y) = (self.sh(a), self.sh(b));
        while self.der(from).0 == MPTR || self.der(to).0 == CPTR {
            if self.dynamic(y) && !self.dynamic(x) && !self.is_var(x) {
                fail(
                    self.p - 1,
                    format!(
                        "the trait bound `{}: {}` is not satisfied",
                        self.tn(x),
                        self.tn(y).trim_start_matches("dyn ")
                    ),
                );
            }
            if self.adt_of(x).is_none() || self.adt_of(x) != self.adt_of(y) {
                break;
            }
            let (Some(p), Some(q)) = (self.last_ty(x), self.last_ty(y)) else {
                break;
            };
            (x, y) = (p, q);
        }
        // By a bound that never holds it may count as thin.
        if self.same_metadata(a, b) || {
            let end = self.end_ty(b);
            let end = self.norm(end, false);
            self.env_asks_size(end)
        } {
            e.typed(to)
        } else {
            self.bad_cast(from, to)
        }
    }
    /// Do pointers to `a` and to `b`, which are not thin, have the same metadata as far as is known here?
    pub(super) fn same_metadata(&mut self, a: Ty, b: Ty) -> bool {
        let g = self.g;
        let (a, b) = (self.end_ty(a), self.end_ty(b));
        if self.is_var(a) || self.is_var(b) {
            return true;
        }
        let len = |s: &Self, t: Ty| t == t::STR || mods(t) == 0 && matches!(s.lk(t), Lt::Slice(_));
        if self.dynamic(a) && self.dynamic(b) {
            let (Lt::Dyn(d1, l1, _), Lt::Dyn(d2, l2, _)) = (self.lk(a), self.lk(b)) else {
                unreachable!()
            };
            let ((t1, i1, a1), (t2, i2, a2)) = (g.shape(d1), g.shape(d2));
            t1 == t2
                && (t1.is_none()
                    || i1 == i2 && self.unify(l1, l2) && {
                        let me = self.dyn_parts(a, a)[0];
                        a2.iter().all(|x| a1.contains(x) || self.sup_args(me, (*x).into()).is_some())
                    })
        } else {
            len(self, a) && len(self, b)
                || !self.dynamic(a) && !self.dynamic(b) && !len(self, a) && !len(self, b) && self.unify(a, b)
        }
    }
    /// What a value of type `t` ends in: of a struct, the last field of the last field and so on.
    pub(super) fn end_ty(&mut self, t: Ty) -> Ty {
        let mut t = self.sh(t);
        while let Some(x) = self.last_ty(t) {
            t = x;
        }
        t
    }
    /// Of a struct that may end in a type without a size, the last field's type.
    pub(super) fn last_ty(&mut self, t: Ty) -> Option<Ty> {
        let (d, args) = match if mods(t) != 0 { return None } else { self.lk(t) } {
            Lt::App(d, args) => (d, args),
            _ => (self.adt_of(t)?, Elems::NONE),
        };
        let x = self.g.adts[d].tail;
        if x == t::UNIT {
            return None;
        }
        let gv = self.ltl.len() as u32;
        for i in 0..args.len() {
            let a = self.telem(args, i);
            self.ltl.push(a);
        }
        let x = self.inst(x, gv);
        Some(self.sh(x))
    }
    /// A method called `name`, inherent if `own` and else of a trait, whose `self` is a value of type `c`, or a
    /// reference to one, and is written as something else than `Self`, `&Self` or `&mut Self`; and its `Self`.
    #[cold]
    #[inline(never)]
    pub(super) fn odd_method(&mut self, c: Ty, adj: u32, name: u32, nt: u32, own: bool) -> Option<(FnId, Ty)> {
        let g = self.g;
        let want = if adj == 0 { c } else { self.ptr_to(c, adj) };
        // What `Self` may be: whatever `c` is around.
        let mut l = vec![c];
        while let Some(t) = self.within_ptr(*l.last().unwrap()) {
            l.push(t);
        }
        for &x in &l {
            if self.is_var(x) {
                continue;
            }
            if self.dynamic(x) {
                self.know_dyn(x);
            }
            let mut hit = None;
            if own {
                let o = if mods(x) != 0 {
                    Ty::NONE
                } else if let Some(a) = self.adt_of(x) {
                    g.adts[a].ty
                } else if self.on() {
                    self.own_prim(x, name)
                } else {
                    Ty::NONE
                };
                if o == Ty::NONE {
                    continue;
                }
                let mut f = self.assoc(o, name);
                if dk(f) == d::CANDS {
                    f = self.pick(f, x, nt);
                }
                if dk(f) == d::FN && self.usable(f) {
                    hit = Some(FnId::of(f));
                }
            } else {
                for env in [true, false] {
                    let mut l = self.named(name, x);
                    while let (None, Some((tr, m))) = (hit, l.next(g)) {
                        if dk(m) != d::FN {
                            continue;
                        }
                        let f = &g.fns[FnId::of(m)];
                        if f.has_self
                            && g.odd_self(f)
                            && self.takes(f, want, x)
                            && self.applies(tr, x, env)
                            && !self.passed_over(FnId::of(m), name, x)
                        {
                            hit = Some(FnId::of(m));
                        }
                    }
                }
            }
            if let Some(f) = hit {
                let y = &g.fns[f];
                if y.has_self && g.odd_self(y) && (!own || self.takes(y, want, x)) {
                    return Some((f, x));
                }
            }
        }
        None
    }
    /// What a pointer, or a struct around one, points to.
    fn within_ptr(&self, t: Ty) -> Option<Ty> {
        let t = self.sh(t);
        if mods(t) != 0 {
            return Some(self.sh(self.der(t).1));
        }
        match self.lk(t) {
            Lt::App(_, s) if s.len() != 0 => Some(self.sh(self.telem(s, 0))),
            _ => None,
        }
    }
    /// Is `want` the type of `self` of method `f`, if `Self` is `x`?
    fn takes(&mut self, f: &Func, want: Ty, x: Ty) -> bool {
        let (mut p, mut w) = (self.g.first_param(f), want);
        loop {
            w = self.sh(w);
            if p == f.self_ty {
                return self.same(w, x) == Answer::Yes;
            }
            if mods(p) != 0 {
                if mods(w) == 0 || self.g.deref(p).0 != self.der(w).0 {
                    return false;
                }
                (p, w) = (self.g.deref(p).1, self.der(w).1);
                continue;
            }
            match (self.g.tys[p], if mods(w) == 0 { self.lk(w) } else { Lt::Var }) {
                (Tk::App(d, s), Lt::App(e, ..)) if d == e => (p, w) = (self.g.list(s)[0], self.within_ptr(w).unwrap()),
                _ => return false,
            }
        }
    }
    /// The call of method `f` of type `x`, found by `odd_method`, with `e` as `self`.
    #[cold]
    pub(super) fn odd_call(&mut self, f: FnId, x: Ty, e: E, nt: u32) -> E {
        let fun = &self.g.fns[f];
        if fun.vis != 0 {
            self.see_sig(f, nt);
        }
        let gv = if fun.of_trait().is_some() {
            self.fresh_on(x, fun.np as u32)
        } else if fun.np != 0 {
            self.callee_args(fun, x).0
        } else {
            self.no_targs(nt);
            0
        };
        if fun.np != 0 {
            self.bind_targs(nt, fun, gv);
        }
        let pt = self.g.first_param(fun);
        let pt = if fun.np != 0 { self.inst(pt, gv) } else { pt };
        let e = self.coerce(e, pt);
        let base = self.args.len();
        if self.cls(pt) == Cls::Agg {
            let d = self.memlocal(pt);
            self.put(d, e);
            self.push_mem(d.p, pt);
        } else {
            let e = self.rv(e);
            self.push_arg(e);
        }
        self.call(f, base, 1, ND, gv, Ty::NONE)
    }
    /// Is `t` a struct with an impl of `CoerceUnsized`?
    #[inline]
    pub(super) fn convertible(&self, t: Ty) -> bool {
        let t = self.sh(t);
        mods(t) == 0
            && !t.is_prim()
            && matches!(self.lk(t), Lt::App(d, ..) if self.g.adts[d].repr & crate::attr::COERCE != 0)
    }
    /// Are both the same struct, one with an impl of `CoerceUnsized`, and does `f` have to change to become `w`?
    #[inline]
    pub(super) fn coerces(&mut self, w: Ty, f: Ty) -> bool {
        let (Lt::App(d, ..), Lt::App(x, ..)) = (self.lk(w), self.lk(f)) else {
            return false;
        };
        d == x && self.g.adts[d].repr & crate::attr::COERCE != 0 && self.differs(w, f)
    }
    /// Is there a pointer in `f` that gets other metadata where it is to become `w`?
    #[cold]
    #[inline(never)]
    pub(super) fn differs(&mut self, w: Ty, f: Ty) -> bool {
        let (w, f) = (self.sh(w), self.sh(f));
        if mods(w) != 0 && mods(f) != 0 {
            let (w, f) = (self.der(w).1, self.der(f).1);
            let (w, f) = (self.sh(w), self.sh(f));
            if self.by_unsize(f, w) {
                return true;
            }
            if self.dynamic(w) && self.is_var(f) && !self.diverges(f) {
                self.guess_dyn(f);
                return false;
            }
            if self.dynamic(w) {
                return self.diverges(f)
                    || w != f
                        && !self.is_var(f)
                        && !matches!((self.lk_any(w), self.lk_any(f)), (Lt::Dyn(x, _, _), Lt::Dyn(y, _, _)) if x == y);
            }
            return mods(w) == 0
                && mods(f) == 0
                && (matches!((self.lk(w), self.lk(f)), (Lt::Slice(_), Lt::Array(..)))
                    || matches!((self.lk(w), self.lk(f)), (Lt::App(x, ..), Lt::App(y, ..)) if x == y
                        && self.g.adts[x].tail != t::UNIT)
                        && self.shrinks(w, f));
        }
        if mods(w) | mods(f) != 0 {
            return false;
        }
        let (Lt::App(d, ..), Lt::App(x, ..)) = (self.lk(w), self.lk(f)) else {
            return false;
        };
        if d != x || self.g.adts[d].repr & crate::attr::COERCE == 0 {
            return false;
        }
        self.pairs(d, w, f).iter().any(|&(_, w, f)| self.differs(w, f))
    }
    /// The fields of struct `d` with their types in `w` and in `f`.
    fn pairs(&mut self, d: AdtId, w: Ty, f: Ty) -> Vec<(u32, Ty, Ty)> {
        let g = self.g;
        let a = &g.adts[d];
        let (gw, gf) = (self.app_args(w), self.app_args(f));
        (a.fields..a.fields + a.nfields)
            .map(|i| {
                let t = g.fields[i as usize].ty;
                let w = self.inst(t, gw);
                (i, w, self.inst(t, gf))
            })
            .collect()
    }
    /// The struct `e` as one of type `w`: its fields, of which one is coerced. See `coerces`.
    #[cold]
    #[inline(never)]
    pub(super) fn coerce_struct(&mut self, e: E, w: Ty, f: Ty) -> E {
        let Lt::App(d, ..) = self.lk(f) else { unreachable!() };
        // Moved as a whole; what the copy holds is dropped by the new owner.
        let (from, to) = (self.memlocal(f), self.memlocal(w));
        self.put(from, e);
        let mut one = false;
        for (i, tw, tf) in self.pairs(d, w, f) {
            let (_, p, o) = self.fplace1(f, from.p, from.off, i);
            let x = E::new(tf, L(p, o));
            let x = if self.differs(tw, tf) {
                if one {
                    self.unlike(self.p, w, f).raise();
                }
                one = true;
                self.coerce(x, tw)
            } else if self.adt_of(tf).is_some_and(|a| self.g.is_lang(a, La::PHANTOM)) {
                continue;
            } else {
                self.must(tw, tf);
                x
            };
            let (_, p, o) = self.fplace1(w, to.p, to.off, i);
            self.put(Dst { p, off: o }, x);
        }
        E::new(w, M(to.p, to.off))
    }
    /// The body of fn `f` of a trait with `Self` as an object, for those who need its address: calls the fn through the
    /// vtable.
    #[cold]
    pub(super) fn pass_on(&mut self, f: FnId, ptys: &[Ty], pls: Vec<V>) {
        self.uns = true;
        let base = self.args.len();
        self.pass_args(ptys, &pls);
        let gv = self.ltl.len() as u32;
        self.room.ltl.extend((0..self.g.fns[f].np as u32).map(|i| Ty::param(i)));
        let d = self.rdst;
        let e = self.call_end(f, base, d, gv, Ty::NONE);
        if !self.dead {
            self.ret_(e);
        }
        self.pls = pls;
        self.finish()
    }
    fn pass_args(&mut self, ptys: &[Ty], pls: &[V]) {
        for (t, v) in ptys.iter().zip(pls) {
            if self.cls(*t) == Cls::Agg {
                let L(p, _) = *v else { unreachable!() };
                self.push_mem(p, *t);
            } else {
                let e = self.rv(E::new(*t, *v));
                self.push_arg(e);
            }
        }
    }
    /// The body of `FSHIM` or, if `once`, of `FONCE` for the callable type `t`.
    #[cold]
    pub fn shim(&mut self, once: bool, l: &[Ty]) {
        self.retry(|s| s.shim_body(once, l))
    }
    fn shim_body(&mut self, once: bool, x: &[Ty]) {
        let t = x[0];
        let g = self.g;
        self.reset();
        if g.dr.peek() {
            self.drops_on();
        }
        self.fast = crate::load::X0;
        (self.inbody, self.uns, self.gener, self.openp, self.p) = (true, true, false, 0, 0);
        // By an impl of the program: `FKIND` says which of the traits is meant. What is in a box has it.
        let own = if let [_, a, k] = *x {
            Some((CallBy::of_tag(k).unwrap(), a))
        } else {
            None
        };
        let (ps, ret) = match own {
            Some((_, a)) => (a, g.proj(OUTPUT, g.intern_tuple(&[t, a]))),
            None => {
                let Some((_, ps, ret)) = g.callable(t) else {
                    fail(0, format!("`{}` cannot be called", g.tyname(t)))
                };
                (ps, ret)
            }
        };
        let l = [&[t::USIZE], g.tuple_of(ps)].concat();
        (self.ret, self.b.ret, self.b.cabi) = (ret, ret, false);
        let pls = self.params(&l, ret, false);
        let base = self.args.len();
        let Var(me) = pls[0] else { unreachable!() };
        let me = mk(LOC, me);
        if g.lines && g.callable(t).is_some() {
            self.shim_line(
                t,
                own.map_or_else(|| g.callable(t).map(|c| c.0).filter(|_| !once).unwrap_or(CallBy::FnOnce), |x| x.0),
            );
        }
        // Through references as far as they go; the last step finds the object, if it is one.
        let (mut at, mut u) = (E::new(t, L(me, 0)), t);
        // A box whose call drops what is in it is left with memory to free.
        let lends = once && own.is_none() && g.lends(t);
        let eaten = g.is_box(t) && (lends || g.eaten(t)) && own.is_none_or(|x| x.0 == CallBy::FnOnce);
        loop {
            if mods(u) != 0 && own.is_none() {
                at = self.deref(at);
                u = g.deref(u).1;
            } else if g.is_box(u) {
                at = self.unbox(at, u);
                u = g.boxed(u);
                if eaten && !lends {
                    break;
                }
            } else {
                break;
            }
        }
        if let Some((by, a)) = own {
            let k = match by {
                CallBy::FnOnce => 0,
                CallBy::FnMut => MUTREF,
                CallBy::Fn => REF,
            };
            if k == 0 {
                let v = self.pre0::<false>(at);
                self.push_val(v);
            } else {
                let v = self.addr_of(at);
                let y = self.ptr_to(u, k);
                self.push_arg(E::new(y, v));
            }
            let args: Vec<E> = l[1..].iter().zip(&pls[1..]).map(|(t, v)| E::new(*t, *v)).collect();
            let v = self.tuple_from(a, &args);
            self.push_val(v);
            let d = self.rdst;
            let e = self.call_tr(by.trait_id(), 0, &[u, a], base, d, Ty::NONE);
            if eaten {
                self.drop_eaten(t, u, me);
            }
            if !self.dead {
                self.ret_(e);
            }
            self.pls = pls;
            return self.finish();
        }
        if g.is_c(u) {
            // Its arguments and result are as C has them.
            let ptr = matches!(g.itself(u), Some(Tk::FnPtr(..)));
            if ptr {
                let e = self.rv(at);
                self.push_arg(e);
            }
            self.pass_args(&l[1..], &pls[1..]);
            self.fat_args(&l[1..], base + ptr as usize, false);
            let a = self.b.gargs.len() as u32;
            let target = match g.tys[u] {
                Tk::FnDef(f, _) if g.fns[f].np == 0 => f.bits(),
                Tk::FnDef(f, l) => {
                    let l = g.tuple_of(l);
                    self.b.gargs.extend(l);
                    self.b.gcalls.push((f.into(), a, l.len() as u32));
                    GENF | (self.b.gcalls.len() as u32 - 1)
                }
                _ => {
                    self.b.gargs.push(u);
                    self.b.gcalls.push((FPTR.into(), a, 1));
                    GENF | (self.b.gcalls.len() as u32 - 1)
                }
            };
            let fat = (mods(ret) != 0 && self.is_fat(ret)) as u32 * 2;
            let d = self.rdst;
            let e = self.emit_call(target, ret, base, d, if ptr { 1 } else { CCALL | 1 } | fat);
            if eaten {
                self.drop_eaten(t, u, me);
            }
            if !self.dead {
                self.ret_(e);
            }
            self.pls = pls;
            return self.finish();
        }
        let mut held = NOREF;
        let f = match at.v() {
            F(p, m) => {
                let t0 = self.pos();
                self.args.push((p, t0));
                self.args.push((m, t0));
                FCALLM
            }
            _ => {
                let S(p) = self.addr_of(at) else { unreachable!() };
                held = p;
                let t0 = self.pos();
                self.args.push((p, t0));
                FCALL
            }
        };
        self.pass_args(&l[1..], &pls[1..]);
        self.room.b.gcalls.push((f.into(), self.room.b.gargs.len() as u32, 1));
        self.b.gargs.push(u);
        let d = self.rdst;
        if once && !eaten {
            self.owe_callee(t, me);
        }
        let e = self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), ret, base, d, 1);
        if g.loud && g.asks_for_caller(u) {
            let by = if once { CallBy::FnOnce } else { CallBy::Fn };
            self.tell_method(self.last_call, t, by);
        }
        if lends {
            self.keep(held, u, d, ret);
        }
        if eaten {
            self.drop_eaten(t, u, me);
        } else if once {
            self.drop_callee(t, me);
        }
        if !self.dead {
            self.ret_(e);
        }
        self.pls = pls;
        self.finish()
    }
    /// Frees the memory of the box at `me`, of type `t`, whose content of type `u` is gone. No `DF_ONCE`: what is left
    /// was not consumed.
    fn drop_eaten(&mut self, t: Ty, u: Ty, me: Ref) {
        let g = self.g;
        let i = g.intern_app(g.lang_adt(La::MANUALLY), &[u]);
        let Some(Tk::App(_, s)) = g.itself(t) else {
            unreachable!()
        };
        let mut l = g.list(s).to_vec();
        l[0] = i;
        let b = g.intern_app(g.lang_adt(La::BOX), &l);
        self.drop_at(b, me, 0, NONE, Mode::NONE);
    }
    /// A value of tuple type `ty` from its elements.
    fn tuple_from(&mut self, ty: Ty, l: &[E]) -> E {
        if self.cls(ty) == Cls::Unit {
            return E::new(ty, V::Unit);
        }
        let d = self.memlocal(ty);
        for (i, e) in l.iter().enumerate() {
            let off = d.off + self.g.field_off(ty, i as u32) as u32;
            self.put(Dst { p: d.p, off }, *e);
        }
        E::new(ty, L(d.p, d.off))
    }
    /// The body of `FSPREAD` for the arguments `x`.
    #[cold]
    pub fn spread(&mut self, x: &[Ty]) {
        self.retry(|s| s.spread_body(x))
    }
    fn spread_body(&mut self, x: &[Ty]) {
        let g = self.g;
        let (t, a, once) = (x[0], x[1], x[2] == CallBy::FnOnce.tag());
        self.reset();
        self.fast = crate::load::X0;
        (self.inbody, self.uns, self.gener, self.openp, self.p) = (true, true, false, 0, 0);
        let Some((_, _, ret)) = g.callable(t) else {
            fail(0, format!("`{}` cannot be called", g.tyname(t)))
        };
        if g.lines {
            self.shim_line(t, CallBy::of_tag(x[2]).unwrap_or(CallBy::FnOnce));
        }
        // What `const_eval_select` calls tells of the caller of that.
        let f = &g.fns[g.tracked(t)];
        self.b.track = g.loud && f.track;
        // Not where the body was that this thread read before.
        if self.b.track {
            self.st = g.fn_start(f);
        }
        let me = if once {
            t
        } else {
            g.ptr_to(t, if x[2] == CallBy::FnMut.tag() { MUTREF } else { REF })
        };
        (self.ret, self.b.ret, self.b.cabi) = (ret, ret, false);
        self.unsz = once && g.no_size(t);
        let pls = self.params(&[me, a], ret, false);
        let base = self.args.len();
        let e = E::new(me, pls[0]);
        let at = if once { e } else { self.deref(e) };
        let f = match at.v() {
            F(p, m) if g.no_size(t) => {
                let t0 = self.pos();
                self.args.push((p, t0));
                self.args.push((m, t0));
                FCALLM
            }
            _ => {
                let ((p, o), _) = self.base(at);
                let p = self.addr(p, o);
                let t0 = self.pos();
                self.args.push((p, t0));
                FCALL
            }
        };
        for (i, y) in g.tuple_of(a).iter().enumerate() {
            let L(p, o) = pls[1] else { continue };
            let o = o + g.field_off(a, i as u32) as u32;
            match self.cls(*y) {
                Cls::Unit => {}
                Cls::Agg => {
                    let q = self.addr(p, o);
                    self.push_mem(q, *y);
                }
                _ => {
                    let e = self.rv(E::new(*y, L(p, o)));
                    self.push_arg(e);
                }
            }
        }
        // By value: see `Cg::call_val`.
        self.room
            .b
            .gcalls
            .push((f.into(), self.room.b.gargs.len() as u32, 1 + once as u32));
        self.b.gargs.push(t);
        if once {
            self.b.gargs.push(t::UNIT);
        }
        let d = self.rdst;
        if once {
            if let L(p, _) | M(p, _) = at.v() {
                self.owe_callee(t, p);
            }
        }
        let e = self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), ret, base, d, 1);
        if self.b.track {
            let i = self.last_call;
            self.tell_at(i, pn::CALL);
        }
        if once {
            if let L(p, _) | M(p, _) = at.v() {
                self.drop_callee(t, p);
            }
        }
        if !self.dead {
            self.ret_(e);
        }
        self.pls = pls;
        self.finish()
    }

    // ---- values with metadata
    /// Calls `FSIZE`, `FALIGN` or `FDROPM` for type `ty`.
    pub(super) fn meta_call(&mut self, f: FnId, ty: Ty, args: &[Ref], ret: Ty) -> E {
        let base = self.args.len();
        for a in args {
            self.push_arg(E::new(t::USIZE, S(*a)));
        }
        self.room.b.gcalls.push((f.into(), self.room.b.gargs.len() as u32, 1));
        self.b.gargs.push(ty);
        self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), ret, base, ND, 0)
    }
    /// `v`, up to a multiple of `al`.
    fn round(&mut self, v: Ref, al: Ref) -> Ref {
        let one = self.imm(1);
        let r = self.e2(op::WSUB, t::USIZE, al, one);
        let v = self.e2(op::WADD, t::USIZE, v, r);
        let r = self.e1(op::NOT, t::USIZE, r, 0);
        self.e2(op::AND, t::USIZE, v, r)
    }
    /// Does type `ty` end in an object? `None`: that depends on the instance.
    fn ends_dyn(&mut self, ty: Ty) -> Option<bool> {
        let t = self.sh(ty);
        if self.dynamic(t) {
            return Some(true);
        }
        let e = if t.is_local() {
            let e = self.end_var(t);
            if e == t::UNIT && self.unsized_(t) {
                return Some(false);
            }
            e
        } else {
            t
        };
        if mods(e) != 0 || e.is_local() || self.g.tail(e) == OPEN_TAIL || self.is_param(e) || self.g.open_proj(e) {
            None
        } else {
            Some(self.g.tail(e) == DYN_TAIL)
        }
    }
    /// `one` if `ty` ends in an object, or `other`, whichever the instance says.
    fn by_kind(&mut self, ty: Ty, one: impl FnOnce(&mut Self) -> Ref, other: impl FnOnce(&mut Self) -> Ref) -> Ref {
        match self.ends_dyn(ty) {
            Some(true) => one(self),
            Some(false) => other(self),
            None => {
                let c = self.raw(op::SIZEOF, Mode::NONE, ty, intr::ISDYN as u32, 0);
                let (r, no, end) = (self.newlocal(t::USIZE, 0), self.label(), self.label());
                self.br(false, c, no);
                let v = one(self);
                self.set(r, v);
                self.jmp(end);
                self.bind(no);
                let v = other(self);
                self.set(r, v);
                self.bind(end);
                mk(LOC, r)
            }
        }
    }
    /// The size of a value of type `ty`, whatever that is, with metadata `m`.
    #[cold]
    pub(super) fn size_with(&mut self, ty: Ty, m: Ref) -> Ref {
        let pw = self.g.pw;
        self.by_kind(
            ty,
            |s| {
                if s.dynamic(ty) {
                    s.load(t::USIZE, m, pw)
                } else {
                    let e = s.meta_call(FSIZE, ty, &[m], t::USIZE);
                    s.s(e)
                }
            },
            |s| {
                let [u, x, al] =
                    [intr::PER, intr::FIXED, intr::ALIGN].map(|w| s.raw(op::SIZEOF, Mode::NONE, ty, w as u32, 0));
                let v = s.e2(op::WMUL, t::USIZE, m, u);
                let v = s.e2(op::WADD, t::USIZE, v, x);
                s.round(v, al)
            },
        )
    }
    /// The same for the alignment.
    #[cold]
    pub(super) fn align_with(&mut self, ty: Ty, m: Ref) -> Ref {
        let pw = self.g.pw;
        self.by_kind(
            ty,
            |s| {
                if s.dynamic(ty) {
                    s.load(t::USIZE, m, 2 * pw)
                } else {
                    let e = s.meta_call(FALIGN, ty, &[m], t::USIZE);
                    s.s(e)
                }
            },
            |s| s.raw(op::SIZEOF, Mode::NONE, ty, intr::ALIGN as u32, 0),
        )
    }
    /// Where a last field of type `ty` with metadata `m` is that would be at `p` if it were aligned to no more than is
    /// known of it. `pack`: log2 of what the struct is packed to.
    pub(super) fn end_at(&mut self, ty: Ty, pack: u8, p: Ref, m: Ref) -> Ref {
        if pack == 0 || self.ends_dyn(ty) == Some(false) {
            return p;
        }
        let al = self.align_with(ty, m);
        let al = self.at_most(al, pack);
        let r = self.round(p, al);
        self.note_end(r);
        r
    }
    fn at_most(&mut self, al: Ref, pack: u8) -> Ref {
        if pack == u8::MAX {
            al
        } else {
            self.choose(al, 1 << pack, op::LE)
        }
    }
    /// `a`, if it is so to `b`, or `b`.
    fn choose(&mut self, a: Ref, b: i64, how: u8) -> Ref {
        let b = self.imm(b);
        let (r, end) = (self.newlocal(t::USIZE, 0), self.label());
        self.set(r, a);
        let c = self.bin(how, t::USIZE, a, b);
        self.br(true, c, end);
        self.set(r, b);
        self.bind(end);
        mk(LOC, r)
    }
    /// Drops the value of type `ty` at `p` with metadata `m`.
    #[cold]
    pub(super) fn drop_with(&mut self, ty: Ty, p: Ref, m: Ref) {
        if self.nd(ty) {
            self.meta_call(FDROPM, ty, &[p, m], t::UNIT);
        }
    }
    /// The body of `f`, one of these three, for the type `t`.
    #[cold]
    pub fn with_meta(&mut self, f: FnId, t: Ty) {
        self.retry(|s| s.meta_body(f, t))
    }
    fn meta_body(&mut self, f: FnId, t: Ty) {
        let g = self.g;
        self.reset();
        if self.g.dr.peek() {
            self.drops_on();
        }
        self.fast = crate::load::X0;
        (self.inbody, self.uns, self.gener, self.openp, self.p) = (true, true, false, 0, 0);
        self.ret = if f == FDROPM { t::UNIT } else { t::USIZE };
        self.b.ret = self.ret;
        self.b.cabi = false;
        let mut param = || {
            let l = self.newlocal(t::USIZE, 0);
            self.b.params.push(l);
            mk(LOC, l)
        };
        let p = if f == FDROPM { param() } else { NOREF };
        let m = param();
        let v = match f {
            FDROPM => {
                self.drop_body(t, p, m);
                Unit
            }
            _ if g.tail(t) != DYN_TAIL => S(if f == FSIZE {
                self.size_with(t, m)
            } else {
                self.align_with(t, m)
            }),
            _ => S(self.dyn_size(f.into(), t, m)),
        };
        if !self.dead {
            let r = self.ret;
            self.ret_(E::new(r, v));
        }
        self.finish();
    }
    /// The last field of the struct `t` and its type.
    fn dyn_size(&mut self, f: FnId, t: Ty, m: Ref) -> Ref {
        let g = self.g;
        let va = self.load(t::USIZE, m, 2 * g.pw);
        let r = self.dyn_layout(t, va, m, f == FSIZE);
        if f == FALIGN {
            r.0
        } else {
            r.1
        }
    }
    /// The alignment and size of a value of type `t`, the object at the end of which is aligned to `va`.
    fn dyn_layout(&mut self, t: Ty, va: Ref, m: Ref, size: bool) -> (Ref, Ref) {
        let g = self.g;
        if g.is_dyn(t) {
            return (va, if size { self.load(t::USIZE, m, g.pw) } else { NOREF });
        }
        let (i, n) = self.g.last_field(t);
        let (al, sz) = self.dyn_layout(n, va, m, size);
        let end = self.at_most(al, g.packed_to(t));
        let al = self.choose(end, g.layout(t).align() as i64, op::GE);
        if !size {
            return (al, NOREF);
        }
        let o = self.imm(g.field_off(t, i) as i64);
        let x = self.round(o, end);
        let x = self.e2(op::WADD, t::USIZE, x, sz);
        (al, self.round(x, al))
    }
    fn drop_body(&mut self, t: Ty, p: Ref, m: Ref) {
        let g = self.g;
        let whole = |s: &mut Self, t: Ty, p: Ref| {
            if s.nd(t) {
                s.b.ncalls += 1;
                s.b.ndrops += 1;
                s.u(p);
                let r = s.raw(op::DROP, Mode::NONE, t, p, NONE);
                s.last_call = r;
                s.last_side = s.pos();
            }
        };
        // A slice of a type that needs none may be longer than one can count to.
        if !g.is_dyn(t) && !g.needs_drop(t) {
            return;
        }
        if !g.no_size(t) {
            return whole(self, t, p);
        }
        if g.is_dyn(t) {
            let (f, end) = (self.load(t::USIZE, m, 0), self.label());
            let z = self.imm(0);
            let c = self.bin(op::NE, t::USIZE, f, z);
            self.br(false, c, end);
            let l = self.tuple(&[t::USIZE, t::UNIT]);
            let ty = self.mkfnptr(l, t::UNMARKED);
            let base = self.args.len();
            self.push_arg(E::new(ty, S(f)));
            self.push_arg(E::new(t::USIZE, S(p)));
            self.room.b.gcalls.push((FPTR.into(), self.room.b.gargs.len() as u32, 1));
            self.b.gargs.push(ty);
            self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), t::UNIT, base, ND, 1);
            return self.bind(end);
        }
        if let Some(Tk::Slice(e)) = g.itself(t) {
            let (i, end) = (self.newlocal(t::USIZE, 0), self.label());
            let z = self.imm(0);
            self.set(i, z);
            let c = self.bin(op::NE, t::USIZE, m, z);
            self.br(false, c, end);
            let top = self.enter_loop(NONE, t::UNIT, ND, true);
            self.u(p);
            self.u(mk(LOC, i));
            let q = self.raw(op::ELEM, Mode::NONE, e, p, mk(LOC, i));
            // One that panics does not keep the others.
            if self.unw && self.nd(e) {
                let n = self.e2(op::WSUB, t::USIZE, m, mk(LOC, i));
                self.d.more = vec![
                    Node { ty: e, p: n, off: 0, x: N_TO, b: NONE, up: 0 },
                    Node { ty: e, p: q, off: 0, x: N_REST, b: NONE, up: 0 },
                ];
            }
            whole(self, e, q);
            self.d.more.clear();
            let one = self.imm(1);
            let v = self.e2(op::WADD, t::USIZE, mk(LOC, i), one);
            self.set(i, v);
            let c = self.bin(op::LT, t::USIZE, mk(LOC, i), m);
            self.br(true, c, top);
            self.exit_loop();
            return self.bind(end);
        }
        if !g.needs_drop(t) {
            return;
        }
        if let Some((a, im)) = g.adt(t).and_then(|a| Some((a, a.drop.get()?))) {
            let f = FnId::of(g.iitems[g.timpls[im].items as usize].def());
            let base = self.args.len();
            let s = self.ptr_to(t, MUTREF);
            self.push_arg(E::new(s, F(p, m)));
            let to = if g.fns[f].np == 0 {
                f.bits()
            } else {
                let Some(s) = g.select(DROP, t, 0) else {
                    fail(a.tok, "`Drop` is not implemented for all types of this kind")
                };
                let l = g.tuple_of(s.iargs);
                self.room
                    .b
                    .gcalls
                    .push((f.into(), self.room.b.gargs.len() as u32, l.len() as u32));
                self.b.gargs.extend_from_slice(l);
                GENF | (self.b.gcalls.len() as u32 - 1)
            };
            // Then the fields are due all the same, but for the last one, whose size is not known here.
            if self.unw {
                let i = g.last_field(t).0;
                for x in g.drop_fields(t).iter().rev().filter(|x| x.1 != i) {
                    let o = self.imm(g.field_off(t, x.1) as i64);
                    let q = self.e2(op::WADD, t::USIZE, p, o);
                    self.owe(x.2, q);
                }
            }
            self.emit_call(to, t::UNIT, base, ND, 0);
            self.forget(0);
        }
        if g.adt(t)
            .is_some_and(|_| matches!(g.itself(t), Some(Tk::App(a, ..)) if g.is_lang(a, La::MANUALLY)))
        {
            return;
        }
        let last = self.g.last_field(t);
        for (_, i, ty) in g.drop_fields(t) {
            let o = self.imm(g.field_off(t, i) as i64);
            let q = self.e2(op::WADD, t::USIZE, p, o);
            if i == last.0 {
                let q = self.end_at(ty, g.packed_to(t), q, m);
                self.drop_with(ty, q, m);
            } else {
                whole(self, ty, q);
            }
        }
    }
}
