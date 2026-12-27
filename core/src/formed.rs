//! Types in structs, enums and impls that ask more of their lifetimes than is known: `&'static T` in a field, `type Of
//! = &'a T` for any `T`. What a type asks is `Fx::implied`. In a field rustc adds what is missing by itself, but not
//! that something lives for ever.
use super::{lifetimes::*, regions::outlived, *};
use crate::lex::Token;
use std::sync::{
    atomic::{AtomicUsize, Ordering::Relaxed},
    Mutex,
};

/// What is known where the types stand.
struct Env {
    known: Vec<Vec<bool>>,
    types: Vec<(Ty, u32)>,
    bounds: Vec<Bound>,
}

/// The items of the crate, for all threads that have no more bodies to check. They are few and quick, but one after the
/// other behind the bodies all threads waited for them.
pub struct Items {
    next: AtomicUsize,
    errs: Mutex<Vec<CompileError>>,
}
impl Items {
    pub const fn new() -> Self {
        Items { next: AtomicUsize::new(0), errs: Mutex::new(vec![]) }
    }
    /// Looks at items until there are none left. `fx` knows the fields that its bodies have asked for.
    pub fn check(&self, g: &G, fx: &mut Fx) {
        let (adts, impls) = (g.own_adts().len(), g.own_timpls().len());
        loop {
            let from = self.next.fetch_add(FEW, Relaxed);
            if from >= adts + impls {
                return;
            }
            for i in from..(from + FEW).min(adts + impls) {
                let l = fx.read(|fx| {
                    fx.reset();
                    if i < adts {
                        fx.formed_adt(g.base.adts.nth(i as u32))
                    } else {
                        fx.formed_impl(g.base.timpls.nth((i - adts) as u32))
                    }
                });
                let l = l.unwrap_or_default();
                if !l.is_empty() {
                    self.errs
                        .lock()
                        .unwrap()
                        .extend(l.into_iter().map(|(tok, msg)| CompileError::new(tok, msg)));
                }
            }
        }
    }
    pub fn errors(&self) -> Vec<CompileError> {
        std::mem::take(&mut *self.errs.lock().unwrap())
    }
}
/// So many items a thread takes at once.
const FEW: usize = 16;

impl Fx<'_> {
    fn formed_adt(&mut self, id: AdtId) -> Vec<(u32, String)> {
        let g = self.g;
        let a = &g.adts[id];
        if a.nf == 0 || a.tok == 0 {
            return vec![];
        }
        let Some(f) = self.known_fields(id) else { return vec![] };
        let bounds = g.bounds.slice(a.b0 as usize, a.nb as usize).to_vec();
        let env = Env {
            known: outlived(&Sig { n: f.n, outlives: f.said.clone(), ..Default::default() }),
            types: f.said_types.clone(),
            bounds,
        };
        let types = g.fields.slice(a.f0 as usize, a.nf as usize);
        let mut l = vec![];
        for ((t, p), at) in types.iter().zip(&f.l).zip(&f.at) {
            l.extend(self.unformed(&env, t.ty, p, true).map(|m| (*at, m)));
        }
        l
    }
    fn formed_impl(&mut self, im: TImplId) -> Vec<(u32, String)> {
        let g = self.g;
        let t = &g.timpls[im];
        // One whose header has an error has no items: those that it seems to have are of others.
        if t.neg || t.tok == 0 || g.traits[t.tr].nt == 0 {
            return vec![];
        }
        let Some(i) = self.impl_of_trait(im) else {
            return vec![];
        };
        self.read(|fx| fx.read_items(i, im)).unwrap_or_default()
    }
    /// Impl `i` of `G::impl_at`, which is `im` of `G::timpls`: its associated types.
    fn read_items(&mut self, i: usize, im: TImplId) -> Vec<(u32, String)> {
        let g = self.g;
        let (x, t) = (g.impl_at(i), &g.timpls[im]);
        if x.for_tok == 0 {
            return vec![];
        }
        self.reset();
        self.enter_impl(x, Some(t.tr), t.args);
        self.kb = (t.b0, t.nb);
        self.module = x.module;
        if x.gt != 0 {
            self.generics(x.gt, 0, false);
        }
        self.start_record(&[x.lt], Some(i));
        self.p = x.for_tok + 1;
        let me = self.ty_unsized();
        self.self_ty = me;
        let p = self.recorded();
        self.slo.rec.as_mut().unwrap().me = Some(p.clone());
        let (mut outlives, mut types) = (vec![], vec![]);
        self.implied(me, &p.l, &p.tys, &mut outlives, &mut types);
        let ask = self.read_ask(x.ty_tok, me);
        for (t, p) in ask.iter().flat_map(|a| a.types.iter().zip(&a.args)) {
            self.implied(*t, &p.l, &p.tys, &mut outlives, &mut types);
        }
        self.read_bounds(
            &[(x.lt.max(x.gt & !GC), None), (g.find_where(x.for_tok), None)],
            &mut outlives,
            &mut types,
            None,
        );
        let tr = &g.traits[t.tr];
        // What the defaults of the trait's parameters ask holds too.
        let open = |i: &u32| {
            let said = ask.as_ref().and_then(|a| a.args.get(*i as usize - 1));
            said.is_none_or(|p| p.l.contains(&UNKNOWN))
        };
        for i in (1..tr.np as u32).filter(open) {
            // `trait Of<'n, _B = &'n Self>`: all in the type lives as long as the lifetime that is given. Others are
            // not known here.
            types.push((NONE, UNKNOWN));
            for n in self.lent_self(tr.lt, tr.gt & !GC, i) {
                let Some(y) = ask.as_ref().and_then(|a| a.lifes.get(n)).filter(|_| mods(me) == 0) else {
                    continue;
                };
                let l: Vec<u32> = std::iter::once(*y).chain(p.l.iter().copied()).collect();
                self.implied(me | REF << 24, &l, &p.tys, &mut outlives, &mut types);
            }
        }
        let mut l = vec![];
        for a in g.atys.slice(tr.t0, tr.nt as usize) {
            let Some(mut q) = self.item_type(i, a.name) else {
                continue;
            };
            let (mut outlives, mut types) = (outlives.clone(), types.clone());
            let own = if g.tok(q) == k::LT { own_lifes(g, q) } else { vec![] };
            // Its own parameters.
            let around = self.psc.len();
            let own_params = if g.tok(q) == k::LT { q } else { 0 };
            if g.tok(q) == k::LT {
                g.generics(q, |name, _| {
                    let t = t::PARAM0 + self.psc.len() as u32;
                    self.psc.push((name, t, 0));
                });
                self.bind_names(q);
                self.read_bounds(&[(q, None)], &mut outlives, &mut types, None);
                q = g.skip_angles(q);
            }
            if g.tok(q) != k::EQ {
                self.psc.truncate(around);
                continue;
            }
            self.p = q + 1;
            // What is read between two items leaves it off.
            self.marking = true;
            let gat = std::mem::replace(&mut self.gat, own_params);
            let ty = self.ty_unsized();
            self.gat = gat;
            let p = self.recorded();
            if self.t() == kw(s::WHERE) {
                let w = self.p;
                self.read_bounds(&[(w, None)], &mut outlives, &mut types, None);
            }
            self.psc.truncate(around);
            let bounds = self.said_of_item(a, &own, ask.as_ref().map_or(&[], |x| &x.lifes));
            let n = self.slo.binders[0].n + 1;
            // What the trait asks of the parameters of the item, as `S: Sub` with `trait Sub: 'static`.
            let mut args = g.trargs(t.tr, &t.args).to_vec();
            args.extend((0..a.np).map(|i| t::PARAM0 + around as u32 + i));
            let of_own = g.bounds.slice(a.w0 as usize, a.nw as usize).iter();
            let mut known = g.bounds.slice(t.b0 as usize, t.nb as usize).to_vec();
            known.extend(of_own.map(|b| Bound { tr: b.tr, args: g.subst(b.args, &args) }));
            let env = Env {
                known: outlived(&Sig { n, outlives, ..Default::default() }),
                types,
                bounds: known,
            };
            l.extend(
                self.unformed(&env, ty, &p, false)
                    .or_else(|| self.too_short(&env, ty, &p, &bounds))
                    .map(|m| (q + 1, m)),
            );
        }
        l
    }
    /// The default of parameter `i`, of which `Self` is the first, is `&'n Self`, or has that in a tuple: which of the
    /// trait's lifetimes, in the list at `lt`, these are.
    fn lent_self(&self, lt: u32, gt: u32, i: u32) -> Vec<usize> {
        let g = self.g;
        let Some(q) = self.default_at(gt, i - 1).filter(|_| lt != 0) else {
            return vec![];
        };
        let names = own_lifes(g, lt);
        let parts = if g.tok(q).kind() == k::LP {
            q + 1..q + g.tok(q).payload()
        } else {
            q..q + 1
        };
        parts
            .filter(|q| g.tok(*q) == k::AND && g.tok(q + 1).kind() == k::LIFE && g.tok(q + 2) == kw(s::SELFTY))
            .filter_map(|q| names.iter().position(|n| *n == g.tok(q + 1).payload()))
            .collect()
    }
    /// How long the trait says that its type `a` lives: `type Of<'x>: 'x`. `own`: the names of its lifetimes in the
    /// impl, `given`: the lifetimes of the trait there.
    fn said_of_item(&mut self, a: &AType, own: &[u32], given: &[u32]) -> Vec<u32> {
        let g = self.g;
        // `tok` is behind the list of its own.
        let name = (0..a.tok).rev().find(|q| g.tok(*q) == kw(s::TYPE)).map_or(a.tok, |q| q + 1);
        let list = if g.tok(name + 1) == k::LT {
            own_lifes(g, name + 1)
        } else {
            vec![]
        };
        let of_trait = match g.traits[a.of.expect_trait()].lt {
            0 => vec![],
            lt => own_lifes(g, lt),
        };
        let mut p = a.tok;
        let (mut l, mut deep) = (vec![], 0);
        while !matches!(g.tok(p).kind(), k::SEMI | k::EOF) && g.tok(p) != k::EQ && g.tok(p) != kw(s::WHERE) {
            match g.tok(p) {
                k::LT => deep += 1,
                k::SHL => deep += 2,
                k::GT => deep -= 1,
                k::SHR => deep -= 2,
                t if t.kind() == k::LIFE && deep == 0 && matches!(g.tok(p - 1), k::COLON | k::PLUS) => {
                    let name = t.payload();
                    if name == s::STATIC {
                        l.push(STATIC);
                    }
                    if let Some(n) = list.iter().position(|x| *x == name).and_then(|i| own.get(i)) {
                        if let Some((0, i)) = self.bound_by(*n) {
                            l.push(i + 1);
                        }
                    }
                    if let Some(x) = of_trait.iter().position(|x| *x == name).and_then(|i| given.get(i)) {
                        l.push(*x);
                    }
                }
                t if matches!(t.kind(), k::LP | k::LB) => p += t.payload(),
                _ => {}
            }
            p += 1;
        }
        l.retain(|x| *x < BOUND);
        l
    }
    /// Does something in `t` live shorter than one of `to`?
    fn too_short(&mut self, env: &Env, t: Ty, p: &Pat, to: &[u32]) -> Option<String> {
        let known =
            |a: u32, b: u32| a == b || env.known.get(a as usize).and_then(|l| l.get(b as usize)).is_none_or(|x| *x);
        for b in to {
            let mut past = 0;
            for (i, x) in p.l.iter().enumerate() {
                match slot(*x) {
                    // `type Error: 'static` of a trait holds, whatever the trait is given.
                    Slot::Proj(j) => {
                        let t = p.tys[j as usize];
                        if let Tk::Proj(it, _) = self.g.tys[(t & BASE) as usize] {
                            if self.item_lives_for_ever(it) {
                                past = i + 1 + self.g.opened(t).n as usize;
                            }
                        }
                    }
                    Slot::Region(x) if i >= past && x != STATIC && x < BOUND && !known(x, *b) => {
                        return Some(format!("the type `{}` does not fulfill the required lifetime", self.tn(t)))
                    }
                    Slot::Param(i) if !self.param_lives(env, t::PARAM0 + i, *b, &known) => {
                        return Some(format!(
                            "the parameter type `{}` may not live long enough",
                            self.tn(t::PARAM0 + i)
                        ))
                    }
                    _ => {}
                }
            }
        }
        None
    }
    /// What the type `t` asks that is not known. `field`: only what has to live for ever.
    fn unformed(&mut self, env: &Env, t: Ty, p: &Pat, field: bool) -> Option<String> {
        let (mut outlives, mut types) = (vec![], vec![]);
        self.implied(t, &p.l, &p.tys, &mut outlives, &mut types);
        let known = |a: u32, b: u32| env.known.get(a as usize).and_then(|l| l.get(b as usize)).is_none_or(|x| *x);
        for (a, b) in outlives {
            if b & PERHAPS != 0 || field && b != STATIC || known(a, b) {
                continue;
            }
            return Some(if mods(t) != 0 {
                format!("in type `{}`, reference has a longer lifetime than the data it references", self.tn(t))
            } else {
                "lifetime bound not satisfied".into()
            });
        }
        for (u, b) in types {
            if u == NONE
                || b >= BOUND
                || field && b != STATIC
                || !matches!(self.g.tys[(u & BASE) as usize], Tk::Param(_))
                || self.param_lives(env, u, b, &known)
            {
                continue;
            }
            return Some(format!("the parameter type `{}` may not live long enough", self.tn(u)));
        }
        None
    }
    fn param_lives(&mut self, env: &Env, t: Ty, b: u32, known: &impl Fn(u32, u32) -> bool) -> bool {
        env.types
            .iter()
            .any(|(u, x)| (*u == t || *u == NONE) && (*x >= BOUND || known(*x, b)))
            || env.bounds.iter().any(|x| {
                x.tr.is_trait()
                    && self.g.trargs(x.tr.expect_trait(), &x.args)[0] == t
                    && self.trait_lives(x.tr.expect_trait(), 0) != 0
            })
    }
}
