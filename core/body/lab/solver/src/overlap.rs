//! May two impls fit the same types? Asked as rustc asks it: with the rules of the new solver, for all of time, so that
//! an impl which another crate may still add counts as one that is there.
use crate::{
    env::*,
    lives::Side,
    solve::*,
    table::*,
    term::{flag::*, *},
    world::*,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Overlap {
    /// no type fits both
    Apart,
    May,
    /// not shown apart within the depth allowed, which counts as `May`
    TooDeep,
}

/// `here`: the crate that asks. `negative`: whether it has `feature(with_negative_coherence)`, as core and alloc do.
pub fn overlap(
    w: &World,
    here: u32,
    sees: Option<&[bool]>,
    negative: bool,
    i: ImplId,
    j: ImplId,
    trace: bool,
) -> Overlap {
    let make = |mode| {
        let mut a = Asker::new(w, Rules::New, mode);
        a.here = Some(here);
        a.sees = sees;
        a.strict = true;
        a.limit = 128;
        a.whole = true;
        a.trace = trace;
        a.fuel = 100_000;
        a
    };
    if negative && (promised(make(Mode::Overlap), i, j) || promised(make(Mode::Overlap), j, i)) {
        return Overlap::Apart;
    }
    let mut a = make(Mode::Overlap);
    let Some((goals, _)) = meet(&mut a, i, j) else {
        return Overlap::Apart;
    };
    // Each alone and not deep: a no near the surface must be found before a goal that never ends has used up the
    // search.
    for g in &goals {
        a.limit = 8;
        a.trace = false;
        let v = a.probe(g.clone());
        if trace {
            let t = a.resolve(g.goal);
            println!("alone: {v:?} {}", a.ts.show(t, &|d| w.name(d).to_string()))
        }
        if v == V::No {
            return Overlap::Apart;
        }
    }
    a.limit = 128;
    a.trace = trace;
    a.forget();
    match a.attempt(goals).0 {
        V::No => Overlap::Apart,
        V::Deep => Overlap::TooDeep,
        _ => Overlap::May,
    }
}
/// Makes the two headers equal: what must then hold, and the arguments of both. `None`: they cannot be equal.
fn meet(a: &mut Asker, i: ImplId, j: ImplId) -> Option<(Vec<Pend>, [Vec<T>; 2])> {
    let w = a.w;
    let mut goals = vec![];
    let mut heads = vec![];
    let mut all = vec![];
    for x in [i, j] {
        let im = &w.impls[x as usize];
        let args = a.fresh(&im.kinds);
        let h = a.inst(im.head, &args);
        heads.push(a.norm(h, &Asker::pend(h, Envs::EMPTY), &mut goals));
        for &c in &im.clauses {
            if !matches!(a.ts.k(c.e), K::Outlives | K::TypeOutlives) {
                let c = a.inst(c, &args);
                goals.push(Asker::pend(c, Envs::EMPTY))
            }
        }
        all.push(args)
    }
    if !a.unify_kids(heads[0], heads[1]) {
        return None;
    }
    let second = all.pop().unwrap();
    Some((goals, [all.pop().unwrap(), second]))
}
/// Whether something that the second impl needs is known not to hold because of an impl that says so, given all that
/// the first one needs.
fn promised(mut a: Asker, i: ImplId, j: ImplId) -> bool {
    let w = a.w;
    let Some((_, args)) = meet(&mut a, i, j) else {
        return false;
    };
    // what is still open becomes some type that nothing is known of
    let mut free = vec![];
    for &t in args.iter().flatten() {
        let t = a.resolve(t);
        a.free(t, &mut free)
    }
    for (n, v) in free.into_iter().enumerate() {
        let p = a.ts.mk(K::Param(1000 + n as u32), &[]);
        a.plug(v, p)
    }
    let with = |a: &mut Asker, x: ImplId, args: &[T]| -> Vec<T> {
        let mut out = vec![];
        for &c in &w.impls[x as usize].clauses {
            let c = a.inst(c, args);
            let c = a.resolve(c);
            let k = if let K::For(_) = a.ts.k(c) {
                a.ts.k(a.ts.kid(c, 0))
            } else {
                a.ts.k(c)
            };
            match k {
                K::Trait(_) => {
                    for t in a.supertraits(c) {
                        if !out.contains(&t) {
                            out.push(t)
                        }
                    }
                }
                K::Eq => out.push(c),
                _ => {}
            }
        }
        out
    };
    let env: Vec<Sch> = with(&mut a, i, &args[0])
        .into_iter()
        .filter(|t| !t.is_local())
        .map(|e| Sch { e, x: e })
        .collect();
    let env = w.envs.add(&w.g, env);
    let needs = with(&mut a, j, &args[1]);
    a.mode = Mode::Check;
    a.limit = 128;
    // the first impl may promise that a type holds no lifetime but 'static
    let mut lasting = vec![];
    for c in &w.impls[i as usize].clauses {
        if a.ts.k(c.x) == K::TypeOutlives && a.ts.k(a.ts.kid(c.x, 1)) == K::Static {
            let t = a.inst(Sch { e: a.ts.kid(c.e, 0), x: a.ts.kid(c.x, 0) }, &args[0]);
            lasting.push(a.resolve(t))
        }
    }
    needs.into_iter().any(|g| {
        let K::Trait(d) = a.ts.k(g) else { return false };
        let k = a.ts.kids(g).to_vec();
        let not = a.ts.mk(K::NotTrait(d), &k);
        !not.is_local()
            && a.probe(Asker::pend(not, env)) == V::Yes
            && a.rules_of(not, env)
                .iter()
                .all(|r| matches!(r.0, Side::Type(t) if lasting.contains(&t)))
    }) // one that asks more of lifetimes says nothing of a type that is not known
}
impl<'w> Asker<'w> {
    /// Whether all impls that could ever be written for this are known here. `false`: a crate that uses this one may
    /// add one, or a crate that this one uses.
    pub fn knowable(&self, g: T) -> bool {
        let (Some(here), K::Trait(d)) = (self.here, self.ts.k(g)) else {
            return true;
        };
        let args = self.ts.kids(g);
        if args.iter().any(|&t| self.first_own(t, None).is_some()) {
            return false;
        }
        if self.w.defs[d.0 as usize].krate == here || self.w.traits.get(&d).is_some_and(|t| t.fundamental) {
            return true;
        }
        args.iter().find_map(|&t| self.first_own(t, Some(here))) == Some(true)
    }
    /// The orphan rule on one argument, for the crate `here` or, with `None`, for some crate to come: `Some(true)` if
    /// it comes to a type of that crate first, `Some(false)` if to a type not yet known.
    fn first_own(&self, t: T, here: Option<u32>) -> Option<bool> {
        let t = self.shallow(t);
        let w = self.w;
        let own = |d: D| (Some(w.defs[d.0 as usize].krate) == here).then_some(true);
        match self.ts.k(t) {
            K::Var(_) | K::IntVar(_) | K::FloatVar(_) => Some(here.is_none()),
            K::Param(_) => Some(here.is_none()),
            K::Proj(_) | K::Opaque(_) | K::Free(_) => {
                if self.ts.has(t, VAR) {
                    Some(here.is_none())
                } else {
                    None
                }
            }
            K::Ref(_) => self.first_own(self.ts.kid(t, 1), here),
            K::Adt(d) => own(d).or_else(|| {
                if w.adts.get(&d).is_some_and(|a| a.fundamental) {
                    let k = self.ts.kids(t);
                    let n = if w.name(d).starts_with("alloc::boxed::") {
                        1
                    } else {
                        k.len()
                    };
                    k[..n].iter().find_map(|&c| self.first_own(c, here))
                } else {
                    None
                }
            }),
            K::Foreign(d) | K::Closure(d) | K::CoClosure(d) | K::Coroutine(d) | K::Witness(d) => own(d),
            K::Dyn => self.ts.kids(t)[1..].iter().find_map(|&q| {
                if let K::DynTrait(d, _) = self.ts.k(q) {
                    own(d)
                } else {
                    None
                }
            }),
            _ => None,
        }
    }
}
