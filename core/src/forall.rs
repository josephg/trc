//! What `for<'a>` rules out when an impl or a type is chosen, and other last ways to tell a type.
//!  The numbers of types know no lifetimes. So `impl Tr<'static> for ()` seems to prove `for<'a> (): Tr<'a>`, and if
//! another impl does too, nothing is chosen. Only then, where there would be an error, the text of both is compared
//! here. rustc calls that the leak check.
use super::*;

/// How deep bounds of impls are followed.
const DEEP: u32 = 4;

impl<'g> Fx<'g> {
    /// The impls that may be meant by `args: tr`, once all their bounds are asked together.
    #[cold]
    /// `call`: where that is asked, if a call does.
    pub(super) fn fitting(&mut self, tr: TraitId, args: Ty, call: Option<Written>) -> Vec<TImpl> {
        let g = self.g;
        let me = self.trself(tr, args);
        let h = self.head(me);
        let mut fit = vec![];
        for h in std::iter::once(h).chain((h != ANY).then_some(ANY)) {
            let mut l = g.impls_for(tr, h, || self.second(tr, args));
            while let Some((_, im)) = l.next(g) {
                if self.tried(|s| s.told_by(&im, args)) {
                    fit.push(im);
                }
            }
        }
        if fit.len() > 1 {
            self.without_leaks(tr, args, call, &mut fit);
        }
        fit
    }
    /// The parameter types `ps` of fn `f`, for a closure that is an argument. In `for<'a> fn(..) -> <U as Tr<'a>>::X`
    /// the last is known early if the result that is expected of the call, in `hints` from `h` on, tells `U`: rustc
    /// keeps such a type as it is written until then. Without a `for` it is a variable by then.
    #[cold]
    pub(super) fn told_by_result(&mut self, f: usize, ps: &mut [Ty], h: usize) {
        let fun = self.g.fns[f];
        if !self.g.names_any_fn(fun.sig, fun.body) {
            return;
        }
        for t in ps {
            let Lt::FnPtr(l, marks) = self.lk_any(*t) else { continue };
            if mods(*t) != 0 {
                continue;
            }
            let open = self.elems(l);
            let told: Vec<Ty> = open.iter().map(|t| self.told_item(*t, h).unwrap_or(*t)).collect();
            if told != open {
                let l = self.tuple(&told);
                *t = self.mkfnptr(l, marks);
            }
        }
    }
    /// The associated type that variable `t` stands for, if that has lifetimes and `hints` tell whose it is.
    fn told_item(&mut self, t: Ty, h: usize) -> Option<Ty> {
        if t == NONE || !self.is_var(t) {
            return None;
        }
        let t = self.sh(t);
        let (it, a) = self.pending.iter().filter(|o| o.tr.as_item().is_some()).find_map(|o| {
            let (a, r) = self.pair(o.args);
            (self.sh(r) == t).then_some((o.tr.expect_item(), a))
        })?;
        if !self.g.with_lifetimes(it) {
            return None;
        }
        let a = self.hint(a, h);
        if a == NONE || self.unsized_(a) {
            return None;
        }
        if self.conc(a) {
            self.g.try_proj(it, a)
        } else {
            self.try_proj(it, a, NONE)
        }
    }
    /// Is only one impl left for a bound with `for<..>`, `raw: tr`, here for `args`? Then its types are those of the
    /// impl.
    #[cold]
    pub(super) fn only_one(&mut self, tr: TraitId, raw: Ty, args: Ty) -> bool {
        if !self
            .g
            .binders
            .lock()
            .unwrap()
            .iter()
            .any(|b| b.0 == Bound { tr: tr.into(), args: raw })
        {
            return false;
        }
        let fit = self.fitting(tr, args, None);
        let [im] = fit[..] else { return false };
        let gv = self.fresh(im.np);
        let head = self.inst(im.args, gv);
        self.solves(head, args)
    }
    /// The one impl for `<A as Tr>::X` with its arguments, if it leaves the type to its own bounds: `impl<T: Tr<X = U>,
    /// U> Tr for W<T> { type X = U; }`.
    #[cold]
    pub(super) fn left_to_bounds(&mut self, it: u32, a: Ty) -> Option<(TImpl, u32, Ty)> {
        let g = self.g;
        if g.opaque(it) || g.atys[it as usize].np != 0 {
            return None;
        }
        let tr = g.trait_of(it);
        let Pick::Impl(i, gv) = self.select(tr, a, 1) else {
            return None;
        };
        if !self.knowable(tr, a) {
            return None;
        }
        let im = g.timpls[i as usize];
        let v = g.iitems[(im.items + g.iitem(mkdef(d::ATYPE, it), tr)) as usize];
        if im.dfl
            || im.par != 0
            || v.is_none()
            || !matches!(g.tys[(v.ty() & BASE) as usize], Tk::Param(_))
            || mods(v.ty()) != 0
        {
            return None;
        }
        let head = self.inst(im.args, gv);
        let x = self.inst(v.ty(), gv);
        (self.unify(head, a) && self.is_var(x)).then_some((im, gv, x))
    }
    /// Two traits have a method that is called on an `x`. Is there an impl of this one, `tr`, once all that it and the
    /// impls below it ask for is taken together? The work is only worth it where there would be an error.
    #[cold]
    pub(super) fn has_impl(&mut self, tr: TraitId, x: Ty) -> bool {
        let n = self.g.traits[tr].np;
        self.tried(|s| {
            let gv = s.fresh_on(x, n);
            let args = s.trref(tr, gv);
            s.fitting_deep(tr, args, 0).is_none_or(|l| !l.is_empty())
        })
    }
    /// `fitting`, asked anew for each bound of an impl, as deep as `DEEP`; none if not only impls count.
    fn fitting_deep(&mut self, tr: TraitId, args: Ty, depth: u32) -> Option<Vec<TImpl>> {
        let g = self.g;
        let me = self.trself(tr, args);
        if depth > DEEP
            || tr <= FN
            || g.is_auto(tr)
            || g.traits[tr].lang != 0
            || self.is_var(me)
            || self.dynamic(me)
            || matches!(self.lk_any(me), Lt::Opq(..))
            || self.env.iter().any(|b| b.tr == tr)
        {
            return None;
        }
        let h = self.head(me);
        let mut fit = vec![];
        for h in std::iter::once(h).chain((h != ANY).then_some(ANY)) {
            let mut l = g.impls_for(tr, h, || self.second(tr, args));
            while let Some((_, im)) = l.next(g) {
                if self.tried(|s| s.told_by(&im, args)) && self.tried(|s| s.told_deep(&im, args, depth)) {
                    fit.push(im);
                }
            }
        }
        Some(fit)
    }
    /// `told_by`, where a bound that only one impl is left for has the types of that before others are asked.
    fn told_deep(&mut self, im: &TImpl, args: Ty, depth: u32) -> bool {
        let Some(gv) = self.told_by_head(im, args) else {
            return false;
        };
        if !self.items_say(im, gv) {
            return false;
        }
        let bounds = self.g.bounds.slice(im.b0 as usize, im.nb as usize);
        for b in bounds.iter().filter(|b| b.tr.is_trait()) {
            let a = self.inst(b.args, gv);
            if self.norm(a, false) & LOCAL == 0 {
                continue;
            }
            let Some(fit) = self.fitting_deep(b.tr.expect_trait(), a, depth + 1) else {
                continue;
            };
            match fit[..] {
                [] => return false,
                [below] => {
                    let gv = self.told_by_head(&below, a);
                    if !gv.is_some_and(|gv| self.items_say(&below, gv)) {
                        return false;
                    }
                }
                _ => {}
            }
        }
        self.items_say(im, gv) && self.may_hold(im, gv)
    }
    /// The answer of `f`, whose work on types is undone.
    pub(super) fn tried(&mut self, f: impl FnOnce(&mut Self) -> bool) -> bool {
        let (note, narrow) = (self.links_to_undo(), std::mem::take(&mut self.narrow));
        let (env, seen) = (self.env.len(), self.seenp.len());
        // Only asked: nothing of it may stay in `pending`, whose types would be gone.
        let spec = (std::mem::replace(&mut self.spec, true), std::mem::replace(&mut self.trying, true));
        let r = f(self);
        (self.spec, self.trying) = spec;
        self.undo_links(&note);
        self.cut_env(env);
        self.seenp.truncate(seen);
        self.narrow = narrow;
        r
    }
    /// Leaves out the impls that do not hold for all lifetimes, if a bound with `for<..>` on `tr` asks for them.
    fn without_leaks(&mut self, tr: TraitId, args: Ty, call: Option<Written>, fit: &mut Vec<TImpl>) {
        let g = self.g;
        let asked: Vec<(Bound, u32)> = g.binders.lock().unwrap().iter().filter(|b| b.0.tr == tr).copied().collect();
        for (b, q) in asked {
            if call.is_some_and(|call| !g.asked_by(q, call)) {
                continue;
            }
            if self.tried(|s| {
                let gv = s.fresh(t::params());
                let a = s.inst(b.args, gv);
                s.unify(a, args)
            }) {
                let Some((at, names)) = g.for_names(q, tr.into()) else {
                    continue;
                };
                fit.retain(|im| !self.leaks(im, at, &names, args, 0));
            }
        }
        fit.retain(|im| !self.asks_too_much(im, args));
    }
    /// Does an impl that `args` fits have a bound with `for<..>` that only holds for some lifetimes?
    fn asks_too_much(&mut self, im: &TImpl, args: Ty) -> bool {
        let g = self.g;
        for b in g.bounds.slice(im.b0 as usize, im.nb as usize) {
            let Some(q) = g.binders.lock().unwrap().iter().find(|x| x.0 == *b).map(|x| x.1) else {
                continue;
            };
            if is_fn_trait(b.tr) {
                if self.one_lifetime(im, args, b, q) {
                    return true;
                }
                continue;
            }
            let Some((at, names)) = g.for_names(q, b.tr) else {
                continue;
            };
            if self.all_leak(im, args, b, at, &names, 0) {
                return true;
            }
        }
        false
    }
    /// `b`, written behind `q`, is the bound `F: Fn(&A)` of `im`, which is for `args`. Is `F` a fn whose parameter
    /// there is of a type `T` of its own, as `Some` is? That is one type, so it has one lifetime, and not any.
    fn one_lifetime(&mut self, im: &TImpl, args: Ty, b: &Bound, q: u32) -> bool {
        let g = self.g;
        let named = |q: &u32| g.tok(*q).kind() == k::LP && g.tok(*q - 1).kind() == k::IDENT;
        // Where the bound ends at the latest.
        let ends = |q: &u32| matches!(g.tok(*q).kind(), k::COMMA | k::GT | k::LC | k::SEMI | k::EOF);
        let Some(open) = (q..).take_while(|q| !ends(q)).find(named) else {
            return false;
        };
        // `Fn(&'a A)` is about `'a`.
        if (open..open + g.tok(open).payload()).any(|q| g.tok(q).kind() == k::LIFE) {
            return false;
        }
        let (_, wanted) = g.pair(b.args);
        // Which fn it is has to be found here: what stands for the parameters is gone after the trial.
        let mut callee = None;
        self.tried(|s| {
            let Some(gv) = s.told_by_head(im, args) else {
                return false;
            };
            let a = s.inst(b.args, gv);
            let of_bound = s.pair(a).0;
            let of_bound = s.sh(of_bound);
            if mods(of_bound) == 0 {
                if let Lt::FnDef(f, _) = s.lk_any(of_bound) {
                    callee = Some(f);
                }
            }
            true
        });
        let Some(f) = callee else {
            return false;
        };
        let f = &g.fns[f as usize];
        let params = g.tylist.slice(f.params as usize, f.nparams as usize);
        let by_ref = |t: Ty| mods(t) != 0 && g.deref(t).0 <= MUTREF;
        params
            .iter()
            .zip(g.tuple_of(wanted))
            .any(|(is, want)| by_ref(*want) && mods(*is) == 0 && matches!(g.tys[*is as usize], Tk::Param(_)))
    }
    /// `b` is a bound of `im`, which is for `args`. Its trait is named at `at`, with some of the lifetimes `names`,
    /// which may be any. Does no impl prove that?
    fn all_leak(&mut self, im: &TImpl, args: Ty, b: &Bound, at: u32, names: &[u32], depth: u32) -> bool {
        let g = self.g;
        let note = self.links_to_undo();
        let spec = (std::mem::replace(&mut self.spec, true), std::mem::replace(&mut self.trying, true));
        let gv = self.fresh(im.np);
        let head = self.inst(im.args, gv);
        let mut leak = self.unify(head, args);
        let a = self.inst(b.args, gv);
        (self.spec, self.trying) = spec;
        if self.env.iter().any(|x| x.tr == b.tr) {
            leak = false;
        }
        if leak {
            let me = self.trself(b.tr.expect_trait(), a);
            let h = self.head(me);
            let mut any = false;
            for h in std::iter::once(h).chain((h != ANY).then_some(ANY)) {
                let mut l = g.impls_for(b.tr.expect_trait(), h, || self.second(b.tr.expect_trait(), a));
                while let Some((_, other)) = l.next(g) {
                    if !self.tried(|s| s.told_by(&other, a)) {
                        continue;
                    }
                    any = true;
                    leak &= self.leaks(&other, at, names, a, depth + 1);
                }
            }
            leak &= any;
        }
        self.undo_links(&note);
        leak
    }
    /// The trait named at `at` is asked for with some of the lifetimes `names`, which may be any. Does `im` only hold
    /// for some, or would a type that is still open name one?
    fn leaks(&mut self, im: &TImpl, at: u32, names: &[u32], args: Ty, depth: u32) -> bool {
        let g = self.g;
        let Some((head, end)) = g.impl_head(im.tok) else {
            return false;
        };
        let Some(same) = g.lifetimes_met(at + 2, head, names) else {
            return true;
        };
        if depth > DEEP || same.is_empty() {
            return false;
        }
        for b in g.bounds.slice(im.b0 as usize, im.nb as usize) {
            if !b.tr.is_trait() {
                continue;
            }
            let name = tok(k::IDENT, g.traits[b.tr.expect_trait()].name);
            let with_one = |q: &u32| {
                g.tok(*q) == name
                    && g.tok(q + 1) == k::LT
                    && (q + 2..g.skip_angles(q + 1))
                        .any(|i| g.tok(i).kind() == k::LIFE && same.contains(&g.tok(i).payload()))
            };
            let Some(q) = (head..end).chain(g.impl_start(im.tok)..head).find(with_one) else {
                continue;
            };
            if self.all_leak(im, args, b, q, &same, depth) {
                return true;
            }
        }
        false
    }
    /// Tells a type that a waiting bound leaves open from the only thing that it can be.
    #[cold]
    pub(super) fn settle_last(&mut self) -> bool {
        for i in 0..self.pending.len() {
            let Ob { tr, args, tk, .. } = self.pending[i];
            if tr.is_trait() {
                if self.by_trait(tr, args) {
                    return true;
                }
                continue;
            }
            if tr.as_operator().is_some() {
                continue;
            }
            let it = tr.expect_item();
            if self.by_same(it, args, tk) {
                return true;
            }
            let x = self.g.atys[it as usize];
            let whole = self.pair(args).0;
            if !self.g.opaque(it) && x.np == 0 && self.by_trait(x.of.expect_trait().into(), whole) {
                return true;
            }
        }
        false
    }
    /// `<A as Tr>::X` is to be some type: another `<B as Tr>::X` that nobody knows, or what the only bound on it says.
    fn by_same(&mut self, it: u32, args: Ty, asked: Written) -> bool {
        let (a, t) = self.pair(args);
        let t = self.norm(t, false);
        let other = match self.lk_any(t) {
            Lt::Opq(i, x) if i == it => Some(x),
            _ if t & LOCAL == 0 && mods(t) == 0 => match self.g.tys[t as usize] {
                Tk::Proj(i, x) if i == it => Some(x),
                _ => None,
            },
            _ => None,
        };
        // Only within `for<'a> fn(..)` such a type stays as it is written; elsewhere it could be the same for other
        // types.
        if let Some(x) =
            other.filter(|_| self.g.with_lifetimes(it) && asked.token().is_some_and(|tok| self.g.near_fn_type(tok)))
        {
            return self.solves(x, a);
        }
        let own: Vec<Ty> = self.env.iter().filter(|b| b.tr == Asks::item(it)).map(|b| b.args).collect();
        if self.g.atys[it as usize].np == 0 {
            return false;
        }
        let mut fit = own
            .into_iter()
            .map(|b| self.pair(b).0)
            .filter(|x| self.same(*x, a) != 0)
            .collect::<Vec<_>>();
        fit.dedup();
        if let [x] = fit[..] {
            self.solves(x, a)
        } else {
            false
        }
    }
    /// What the trait asks of its parameters tells `Self`: `trait Tr<U: Same<Ty = Self>>`.
    fn by_trait(&mut self, tr: Asks, args: Ty) -> bool {
        let (g, tk) = (self.g, self.p);
        let t = &g.traits[tr.expect_trait()];
        if t.np < 2 {
            return false;
        }
        let gv = self.ltl.len() as u32;
        let args = self.sh(args);
        for i in 0..t.np {
            let Lt::Tuple(s, _) = self.lk(args) else { return false };
            let a = self.telem(args, s, i);
            self.ltl.push(a);
        }
        for b in g.bounds.slice((t.b0 + t.ns) as usize, (t.nb - t.ns) as usize) {
            if b.tr.is_trait() {
                continue;
            }
            let a = self.inst(b.args, gv);
            let (a, want) = self.pair(a);
            let a = self.norm(a, false);
            if !self.is_var(want) {
                continue;
            }
            if let Some(x) = self.try_proj(b.tr.expect_item(), a, tk) {
                if self.solves(want, x) {
                    return true;
                }
            }
        }
        false
    }
    /// Makes `a` and `b` the same type. Is more known now?
    fn solves(&mut self, a: Ty, b: Ty) -> bool {
        let open = |s: &Self| s.lt.iter().filter(|x| matches!(x, Lt::Link(_))).count();
        let old = open(self);
        self.same(a, b) == 1 && self.unify(a, b) && open(self) > old
    }
    /// `f`, an opaque type, is to become `dyn`: does it say that it has a size?
    #[cold]
    pub(super) fn opaque_sized(&self, f: Ty) -> bool {
        let g = self.g;
        let it = match self.lk_any(f) {
            Lt::Opq(it, _) => it,
            _ if f & LOCAL == 0 && mods(f) == 0 => match g.tys[f as usize] {
                Tk::Proj(it, _) => it,
                _ => return true,
            },
            _ => return true,
        };
        if !g.opaque(it) {
            return true;
        }
        let x = &g.atys[it as usize];
        g.never_relaxed(x.tok + 1)
            || g.bounds
                .slice(x.b0 as usize, x.nb as usize)
                .iter()
                .any(|b| b.tr.is_trait() && (b.tr == g.lang_tr(La::TSIZED) || g.self_sized(b.tr.expect_trait())))
    }
}

/// Does the list of an argument end at `t`?
fn ends(t: u32) -> bool {
    matches!(t.kind(), k::COMMA | k::GT | k::SHR | k::GE | k::SHREQ | k::RP | k::RB | k::RC | k::LC | k::SEMI | k::EOF)
}

impl G {
    /// Is the bound at `q` one of the fn that is called at `call`, or of something else than a fn? What such a bound
    /// leads to is asked for later, and then not for all lifetimes.
    fn asked_by(&self, mut q: u32, call: Written) -> bool {
        while !matches!(self.tok(q).kind(), k::SEMI | k::LC | k::RC | k::EOF) && self.tok(q) != kw(s::FN) {
            q -= 1;
        }
        self.tok(q) != kw(s::FN)
            || call.token().is_some_and(|tk| {
                (crate::lint::begins(self, tk)..=tk)
                    .any(|i| self.tok(i).payload() == self.tok(q + 1).payload() && self.tok(i).kind() == k::IDENT)
            })
    }
    /// Has impl `im`, which fits `args`, a bound with `for<..>` that no impl proves for all lifetimes?
    #[cold]
    pub fn leaks(&self, im: &TImpl, args: Ty, depth: u32) -> bool {
        let Some(l) = self.fit(im, args, depth) else {
            return true;
        };
        self.bounds.slice(im.b0 as usize, im.nb as usize).iter().any(|b| {
            let Some(q) = self.binders.lock().unwrap().iter().find(|x| x.0 == *b).map(|x| x.1) else {
                return false;
            };
            let Some((at, names)) = self.for_names(q, b.tr) else {
                return false;
            };
            let a = self.subst(b.args, &l);
            let h = self.head(self.trargs(b.tr.expect_trait(), &a)[0]);
            let mut fit = vec![];
            for h in [h, ANY] {
                let mut l = self.impls_for(b.tr.expect_trait(), h, || Some(self.second(b.tr.expect_trait(), a)));
                while let Some((_, other)) = l.next(self) {
                    if self.fit(&other, a, depth + 1).is_some() {
                        fit.push(other);
                    }
                }
            }
            !fit.is_empty()
                && fit.iter().all(|other| {
                    self.impl_head(other.tok)
                        .is_some_and(|(head, _)| self.lifetimes_met(at + 2, head, &names).is_none())
                })
        })
    }
    /// Of a bound with `for<..>` that begins at `q`: where trait `tr` is named, if it has arguments, and all lifetimes
    /// that are bound.
    fn for_names(&self, mut q: u32, tr: Asks) -> Option<(u32, Vec<u32>)> {
        // Not a trait but an associated type: `-> U` of `for<'a> Fn(&'a T) -> U`.
        if !tr.is_trait() {
            return None;
        }
        let name = tok(k::IDENT, self.traits[tr.expect_trait()].name);
        let mut names = vec![];
        for _ in 0..1000 {
            let t = self.tok(q);
            if t == name {
                return (self.tok(q + 1) == k::LT).then_some((q, names));
            }
            if t == kw(s::FOR) && self.tok(q + 1) == k::LT {
                let end = self.skip_angles(q + 1);
                names.extend(
                    (q + 2..end)
                        .map(|i| self.tok(i))
                        .filter(|t| t.kind() == k::LIFE)
                        .map(|t| t.payload()),
                );
                q = end;
                continue;
            }
            if matches!(t.kind(), k::SEMI | k::EOF) {
                return None;
            }
            q += 1;
        }
        None
    }
    /// `impl` of the impl for the type at `tok`.
    fn impl_start(&self, tok: u32) -> u32 {
        let mut q = tok;
        while q > 0 && self.tok(q) != kw(s::IMPL) {
            q -= 1;
        }
        q
    }
    /// Where the arguments of its trait begin, and where its head ends.
    fn impl_head(&self, tok: u32) -> Option<(u32, u32)> {
        let mut q = self.impl_start(tok) + 1;
        if self.tok(q) == k::LT {
            q = self.skip_angles(q);
        }
        while !matches!(self.tok(q).kind(), k::LT | k::LC | k::SEMI | k::EOF) && self.tok(q) != kw(s::FOR) {
            q += 1;
        }
        if self.tok(q) != k::LT {
            return None;
        }
        let end = (q..).find(|i| matches!(self.tok(*i).kind(), k::LC | k::SEMI | k::EOF))?;
        Some((q + 1, end))
    }
    /// Compares the arguments of a trait at `a`, where the lifetimes `names` may be any, with those of an impl at `b`.
    /// Which lifetimes of the impl are among them? `None` if the impl is for `'static` there, or if a type that is only
    /// named at `a` would have one of them in it.
    fn lifetimes_met(&self, mut a: u32, mut b: u32, names: &[u32]) -> Option<Vec<u32>> {
        let (mut met, mut inside) = (vec![], vec![]);
        loop {
            let (x, y) = (self.tok(a), self.tok(b));
            if matches!(x.kind(), k::EOF | k::SEMI) || matches!(y.kind(), k::EOF | k::SEMI) {
                break;
            }
            if x.kind() == k::LIFE {
                if y.kind() == k::LIFE {
                    if names.contains(&x.payload()) {
                        if y.payload() == s::STATIC {
                            return None;
                        }
                        met.push(y.payload());
                    }
                    b += 1;
                }
                a += 1;
            } else if x.kind() == k::IDENT && ends(self.tok(a + 1)) {
                let end = self.argument_end(b);
                inside.push(b..end);
                (a, b) = (a + 1, end);
            } else if x == y {
                if matches!(x.kind(), k::GT | k::SHR)
                    && self.tok(a + 1).kind() != k::COMMA
                    && !matches!(self.tok(a + 1).kind(), k::GT | k::SHR)
                {
                    break;
                }
                (a, b) = (a + 1, b + 1);
            } else {
                break;
            }
        }
        let named = inside
            .into_iter()
            .flatten()
            .any(|q| self.tok(q).kind() == k::LIFE && met.contains(&self.tok(q).payload()));
        (!named).then_some(met)
    }
    /// The end of the generic argument at `q`.
    fn argument_end(&self, mut q: u32) -> u32 {
        while !ends(self.tok(q)) {
            match self.tok(q).kind() {
                k::LT => q = self.skip_angles(q),
                k::LP | k::LB => q += self.tok(q).payload() + 1,
                _ => q += 1,
            }
        }
        q
    }
    /// Is the type of a fn pointer written in the statement around `q`, before that?
    fn near_fn_type(&self, mut q: u32) -> bool {
        while !matches!(self.tok(q).kind(), k::SEMI | k::LC | k::RC | k::EOF) {
            if self.tok(q) == kw(s::FN) && self.tok(q + 1).kind() == k::LP {
                return true;
            }
            q -= 1;
        }
        false
    }
    /// Is a `for<'a> fn(..)` written from `q` on, before `end`?
    fn names_any_fn(&self, q: u32, end: u32) -> bool {
        (q..end)
            .filter(|q| self.tok(*q) == kw(s::FOR) && self.tok(q + 1) == k::LT)
            .any(|q| {
                let mut q = self.skip_angles(q + 1);
                while self.tok(q) == kw(s::UNSAFE) || self.tok(q) == kw(s::EXTERN) || self.tok(q).kind() == k::STR {
                    q += 1;
                }
                self.tok(q) == kw(s::FN)
            })
    }
    /// Has associated type `it` or its trait parameters for lifetimes?
    fn with_lifetimes(&self, it: u32) -> bool {
        let x = &self.atys[it as usize];
        if self.opaque(it) {
            return false;
        }
        // `tok` of both is behind the parameters.
        let first = |end: u32, word: u32| {
            let mut q = end;
            while q > 0 && self.tok(q) != kw(word) {
                q -= 1;
            }
            self.tok(q + 2) == k::LT && self.tok(q + 3).kind() == k::LIFE && q + 3 < end
        };
        first(x.tok, s::TYPE) || first(self.traits[x.of.expect_trait()].tok, s::TRAIT)
    }
    /// Is there no `?Sized` among the bounds that begin at `q`?
    fn never_relaxed(&self, mut q: u32) -> bool {
        loop {
            if self.relaxing(q) {
                return false;
            }
            while !ends(self.tok(q)) && self.tok(q) != k::PLUS {
                match self.tok(q).kind() {
                    k::LT => q = self.skip_angles(q),
                    k::LP | k::LB => q += self.tok(q).payload() + 1,
                    _ => q += 1,
                }
            }
            if self.tok(q) != k::PLUS {
                return true;
            }
            q += 1;
        }
    }
}
