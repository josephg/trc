//! What the compiler knows about types without any impl: sizes, copies, auto traits, callables, coroutines, unsizing.
use crate::{
    solve::*,
    table::*,
    term::{flag::*, *},
    world::*,
};

impl<'w> Asker<'w> {
    fn all(&mut self, d: D, ts: &[T]) -> Vec<T> {
        ts.iter().map(|&t| self.ts.mk(K::Trait(d), &[t])).collect()
    }
    fn nothing(trivial: bool) -> C {
        C { by: Cand::Built, how: How::Goals(vec![], vec![]), trivial }
    }
    fn needs(goals: Vec<T>) -> C {
        C { by: Cand::Built, trivial: goals.is_empty(), how: How::Goals(vec![], goals) }
    }
    fn stalled(&self, me: T) -> bool {
        matches!(self.ts.k(me), K::Coroutine(d) if self.own.contains(&d))
    }
    /// Built-in candidates, and whether more must be known first.
    pub fn builtin(&mut self, tr: &Trait, d: D, g: T, me: T, p: &Pend) -> (Vec<C>, bool) {
        let k = self.ts.k(me);
        let kids = self.ts.node(me).kids.clone();
        let _ = p;
        let one = |c: C| (vec![c], false);
        let none = (vec![], false);
        let w = self.w;
        if tr.alias {
            let goals = tr.supers.iter().map(|&s| self.inst(s, &self.ts.node(g).kids.clone())).collect();
            return one(C { trivial: false, ..Self::needs(goals) });
        }
        match tr.lang {
            Lang::Sized | Lang::MetaSized => match k {
                K::Prim(prim::STR) | K::Slice | K::Dyn => {
                    if tr.lang == Lang::MetaSized {
                        one(Self::nothing(true))
                    } else {
                        none
                    }
                }
                K::Foreign(_) | K::Param(_) | K::Proj(_) | K::Opaque(_) | K::Free(_) | K::Err => none,
                K::Tuple => match kids.last() {
                    Some(&t) => {
                        let g = self.all(d, &[t]);
                        one(Self::needs(g))
                    }
                    None => one(Self::nothing(true)),
                },
                K::Pat(_) => {
                    let g = self.all(d, &kids);
                    one(Self::needs(g))
                }
                K::Adt(a) => {
                    self.note(Read::Fields(a));
                    match w.adts.get(&a).and_then(|a| a.sized[(tr.lang == Lang::MetaSized) as usize]) {
                        Some(s) => {
                            let t = self.inst(s, &kids);
                            let g = self.all(d, &[t]);
                            one(Self::needs(g))
                        }
                        None => one(Self::nothing(true)),
                    }
                }
                _ => one(Self::nothing(true)),
            },
            Lang::Copy | Lang::Clone => match k {
                K::FnDef(_) | K::FnPtr(..) => one(Self::nothing(true)),
                K::Tuple | K::Pat(_) => {
                    let g = self.all(d, &kids);
                    one(Self::needs(g))
                }
                K::Closure(_) => {
                    let u = self.shallow(*kids.last().unwrap());
                    if matches!(self.ts.k(u), K::Var(_)) {
                        (vec![], true)
                    } else {
                        let g = self.all(d, &[u]);
                        one(Self::needs(g))
                    }
                }
                K::CoClosure(_) => {
                    let u = self.shallow(kids[kids.len() - 2]);
                    if matches!(self.ts.k(u), K::Var(_)) {
                        (vec![], true)
                    } else {
                        let g = self.all(d, &[u]);
                        one(Self::needs(g))
                    }
                }
                K::Coroutine(_) if self.stalled(me) => (vec![], true),
                _ => none,
            },
            Lang::Discriminant | Lang::Pointee | Lang::Destruct => one(Self::nothing(true)),
            Lang::Tuple => {
                if k == K::Tuple {
                    one(Self::nothing(true))
                } else {
                    none
                }
            }
            Lang::FnPtr => {
                if matches!(k, K::FnPtr(..)) {
                    one(Self::nothing(true))
                } else {
                    none
                }
            }
            Lang::NoDrop => match k {
                K::Ref(_) => one(Self::nothing(true)),
                K::Adt(a) if w.adts.get(&a).is_some_and(|a| a.manual) => one(Self::nothing(true)),
                K::Tuple => {
                    let g = self.all(d, &kids);
                    one(Self::needs(g))
                }
                K::Array => {
                    let g = self.all(d, &kids[..1]);
                    one(Self::needs(g))
                }
                _ => {
                    let c = self.w.traits.iter().find(|t| t.1.lang == Lang::Copy).map(|t| *t.0).unwrap();
                    let g = self.all(c, &[me]);
                    one(Self::needs(g))
                }
            },
            Lang::Transmute | Lang::Field | Lang::TryAsDyn => {
                self.gap("transmute, field or as-dyn trait");
                (vec![], true)
            }
            Lang::Fn(want) => match k {
                K::FnDef(_) | K::FnPtr(..) => {
                    let Some((input, out)) = self.callable(me) else {
                        return none;
                    };
                    let s = self.sized(out);
                    one(C {
                        by: Cand::Built,
                        how: How::Goals(vec![(self.ts.kid(g, 1), input)], vec![s]),
                        trivial: false,
                    })
                }
                K::Closure(_) => {
                    let kind = self.shallow(kids[kids.len() - 3]);
                    let have = match self.ts.k(kind) {
                        K::Prim(prim::I8) => 0,
                        K::Prim(prim::I16) => 1,
                        K::Prim(prim::I32) => 2,
                        _ => 3,
                    };
                    if have == 3 && want < 2 {
                        return (vec![], true);
                    }
                    if have < 3 && have > want {
                        return none;
                    }
                    let Some((input, out)) = self.callable(me) else {
                        return (vec![], true);
                    };
                    let s = if self.rules == Rules::New {
                        vec![self.sized(out)]
                    } else {
                        vec![]
                    };
                    one(C {
                        by: Cand::Built,
                        how: How::Goals(vec![(self.ts.kid(g, 1), input)], s),
                        trivial: false,
                    })
                }
                K::CoClosure(_) => {
                    self.gap("async closure");
                    (vec![], true)
                }
                _ => none,
            },
            Lang::AsyncFn(want) => match k {
                K::FnDef(_) | K::FnPtr(..) | K::Closure(_) => {
                    if let K::Closure(_) = k {
                        let kind = self.shallow(kids[kids.len() - 3]);
                        let have = match self.ts.k(kind) {
                            K::Prim(prim::I8) => 0,
                            K::Prim(prim::I16) => 1,
                            K::Prim(prim::I32) => 2,
                            _ => want,
                        };
                        if have > want {
                            return none;
                        }
                    }
                    let Some((input, out)) = self.callable(me) else {
                        return none;
                    };
                    let f = self.w.traits.iter().find(|t| t.1.lang == Lang::Future).map(|t| *t.0).unwrap();
                    let s = self.sized(out);
                    let fu = self.ts.mk(K::Trait(f), &[out]);
                    one(C {
                        by: Cand::Built,
                        how: How::Goals(vec![(self.ts.kid(g, 1), input)], vec![s, fu]),
                        trivial: false,
                    })
                }
                K::CoClosure(_) => {
                    self.gap("async closure");
                    (vec![], true)
                }
                _ => none,
            },
            Lang::AsyncFnKindHelper => {
                self.gap("async closure");
                (vec![], true)
            }
            Lang::Future | Lang::Iterator | Lang::AsyncIterator | Lang::Coroutine | Lang::FusedIterator => {
                let K::Coroutine(c) = k else { return none };
                let kind = w.cors.get(&c).map_or("", |c| &c.kind);
                let ok = match tr.lang {
                    Lang::Future => kind.contains("(Async,"),
                    Lang::Iterator | Lang::FusedIterator => kind.contains("(Gen,"),
                    Lang::AsyncIterator => kind.contains("(AsyncGen,"),
                    _ => kind.starts_with("Coroutine"),
                };
                if !ok {
                    return none;
                }
                if tr.lang == Lang::Coroutine {
                    let r = kids[kids.len() - 4];
                    return one(C {
                        by: Cand::Built,
                        how: How::Goals(vec![(self.ts.kid(g, 1), r)], vec![]),
                        trivial: false,
                    });
                }
                one(Self::nothing(false))
            }
            Lang::Unsize => {
                let to = self.shallow(self.ts.kid(g, 1));
                self.unsize(d, me, to)
            }
            Lang::Unpin if matches!(k, K::Coroutine(_)) => {
                let K::Coroutine(c) = k else { unreachable!() };
                if w.cors.get(&c).is_some_and(|c| c.movable) {
                    one(Self::nothing(false))
                } else {
                    none
                }
            }
            _ if tr.auto => self.auto(d, me, k, &kids),
            _ => none,
        }
    }
    pub fn sized(&mut self, t: T) -> T {
        let d = self.w.envs.sized.expect("the trait Sized");
        self.ts.mk(K::Trait(d), &[t])
    }
    fn auto(&mut self, d: D, me: T, k: K, kids: &[T]) -> (Vec<C>, bool) {
        let w = self.w;
        let mut out: Vec<T> = vec![];
        match k {
            K::Dyn | K::Param(_) | K::Proj(_) | K::Free(_) | K::Foreign(_) => return (vec![], false),
            K::IntVar(_) | K::FloatVar(_) => return (vec![], true),
            K::Coroutine(_) if self.stalled(me) => return (vec![], true),
            K::Opaque(o) => {
                if self.own.contains(&o) {
                    return (vec![], true);
                }
                self.note(Read::Hidden(o));
                let Some(h) = w.opaques.get(&o).and_then(|o| o.hidden) else {
                    self.gap("hidden type unknown");
                    return (vec![], true);
                };
                out.push(self.inst(h, kids))
            }
            K::Witness(c) => {
                let Some(c) = w.cors.get(&c) else { return (vec![], true) };
                for &h in &c.hidden {
                    out.push(self.inst(h, kids))
                }
            }
            _ => {
                // an impl whose head may be this one takes the rule away, whatever its conditions
                if let Some(h) = head(&self.ts, me) {
                    self.note(Read::Bucket(d, h));
                    if w.index.by.get(&(d, h)).is_some_and(|b| b.len() > 0) {
                        return (vec![], false);
                    }
                }
                self.note(Read::Blanket(d));
                if w.index.blanket.get(&d).is_some_and(|b| b.len() > 0) {
                    return (vec![], false);
                }
                match k {
                    K::Prim(prim::STR) => {
                        let u = w.prims[prim::U8 as usize];
                        out.push(self.ts.mk(K::Slice, &[u]))
                    }
                    K::Prim(_) | K::FnDef(_) | K::FnPtr(..) => {}
                    K::Ptr(_) | K::Slice | K::Pat(_) | K::Array | K::Binder(_) => out.push(kids[0]),
                    K::Ref(_) => out.push(kids[1]),
                    K::Tuple => out.extend(kids),
                    K::Closure(_) => out.push(*kids.last().unwrap()),
                    K::CoClosure(_) => out.push(kids[kids.len() - 2]),
                    K::Coroutine(c) => {
                        out.push(*kids.last().unwrap());
                        let e: Vec<T> = kids[..kids.len() - 5].to_vec();
                        out.push(self.ts.mk(K::Witness(c), &e))
                    }
                    K::Adt(a) => {
                        self.note(Read::Fields(a));
                        let Some(a) = w.adts.get(&a) else {
                            self.gap("unknown type");
                            return (vec![], true);
                        };
                        if a.unsafe_fields {
                            return (vec![], false);
                        }
                        if a.phantom {
                            out.extend(kids.iter().filter(|&&t| {
                                !matches!(self.ts.k(t), K::Erased | K::Static | K::Named(_) | K::LVar(_) | K::Place(_))
                            }))
                        } else {
                            for &f in &a.fields {
                                let t = self.inst(f, kids);
                                if !out.contains(&t) {
                                    out.push(t)
                                }
                            }
                        }
                    }
                    _ => {
                        self.gap("auto trait of an odd type");
                        return (vec![], true);
                    }
                }
            }
        }
        // a type bound under the binder of a witness is judged with holes for its lifetimes
        let out: Vec<T> = out
            .into_iter()
            .map(|t| {
                if self.ts.node(t).outer > 0 {
                    let e = self.w.erased;
                    self.ts.map(t, 0, &mut |ts, t, dep| {
                        let n = ts.node(t);
                        if n.outer as u16 <= dep {
                            return Some(t);
                        }
                        if let K::Bound(b, _) = n.k {
                            if b >= dep {
                                return Some(e);
                            }
                        }
                        None
                    })
                } else {
                    t
                }
            })
            .collect();
        let g = self.all(d, &out);
        (vec![C { trivial: false, ..Self::needs(g) }], false)
    }
    /// What a function, function pointer or closure takes, as a tuple, and what it gives back; holes for its own
    /// lifetimes.
    pub fn callable(&mut self, me: T) -> Option<(T, T)> {
        let kids = self.ts.node(me).kids.clone();
        let sig = match self.ts.k(me) {
            K::FnDef(d) => {
                let f = self.w.fns.get(&d);
                if f.is_none() {
                    self.gap("unknown function")
                }
                let f = f?;
                if !f.callable {
                    return None;
                }
                self.inst(f.sig, &kids)
            }
            K::FnPtr(..) => me,
            K::Closure(_) => self.shallow(kids[kids.len() - 2]),
            _ => return None,
        };
        let K::FnPtr(h, n) = self.ts.k(sig) else { return None };
        if !matches!(self.ts.k(me), K::Closure(_)) {
            let t = self.w.g.texts.lock().unwrap().1[h as usize].clone();
            if !t.starts_with("1,0,") {
                return None;
            }
        }
        let holes: Vec<T> = (0..n)
            .map(|_| if self.explicit { self.life() } else { self.w.erased })
            .collect();
        let k = self.ts.node(sig).kids.clone();
        let k: Vec<T> = k.iter().map(|&t| self.ts.open(t, &holes)).collect();
        let (out, input) = k.split_last().unwrap();
        Some((
            if matches!(self.ts.k(me), K::Closure(_)) {
                input[0]
            } else {
                self.ts.mk(K::Tuple, input)
            },
            *out,
        ))
    }
    pub fn builtin_value(&mut self, l: LangTy, me: T, a: T, g: T, p: &Pend, c: &C) -> Pr {
        let kids = self.ts.node(me).kids.clone();
        let k = self.ts.k(me);
        let w = self.w;
        let prim = |i: u8| w.prims[i as usize];
        match l {
            LangTy::FnOnceOutput => {
                let Some((input, out)) = self.callable(me) else {
                    return Pr::Ambig;
                };
                let mut goals = vec![];
                let i = self.norm(input, p, &mut goals);
                if !self.unify(i, self.ts.kid(g, 1)) {
                    return Pr::No;
                }
                if let How::Goals(_, gs) = &c.how {
                    for &goal in gs {
                        goals.push(Pend { goal, depth: p.depth + 1, raw: true, ..p.clone() })
                    }
                }
                Pr::Is(out, goals)
            }
            LangTy::FutureOutput | LangTy::Return => Pr::Is(kids[kids.len() - 2], vec![]),
            LangTy::Yield => Pr::Is(kids[kids.len() - 3], vec![]),
            LangTy::Discriminant => match k {
                K::Param(_) | K::Proj(_) | K::Opaque(_) | K::Free(_) => Pr::Rigid,
                K::Adt(d) => Pr::Is(w.adts.get(&d).and_then(|a| a.discr).unwrap_or(prim(prim::U8)), vec![]),
                K::Coroutine(_) => Pr::Is(prim(12), vec![]),
                _ => Pr::Is(prim(prim::U8), vec![]),
            },
            LangTy::Metadata => {
                let _ = a;
                let mut t = me;
                let mut goals = vec![];
                loop {
                    t = self.shallow(t);
                    let kids = self.ts.node(t).kids.clone();
                    match self.ts.k(t) {
                        K::Adt(d) => match w.adts.get(&d).and_then(|a| a.last) {
                            Some(l) => {
                                let l = self.inst(l, &kids);
                                t = self.norm(l, p, &mut goals)
                            }
                            None => break,
                        },
                        K::Tuple if !kids.is_empty() => t = *kids.last().unwrap(),
                        _ => break,
                    }
                }
                match self.ts.k(t) {
                    K::Prim(prim::STR) | K::Slice => Pr::Is(prim(prim::USIZE), goals),
                    K::Dyn => {
                        let Some(m) = w.defs.iter().position(|d| &*d.path == "core::ptr::metadata::DynMetadata") else {
                            return Pr::Rigid;
                        };
                        Pr::Is(self.ts.mk(K::Adt(D(m as u32)), &[t]), goals)
                    }
                    K::Var(_) => Pr::Ambig,
                    K::Param(_) | K::Proj(_) | K::Opaque(_) => {
                        let s = self.sized(t);
                        let ok = !s.is_local() && self.ask(s, p.env, p.depth + 1).v == V::Yes;
                        if ok {
                            Pr::Is(w.unit, goals)
                        } else {
                            Pr::Rigid
                        }
                    }
                    _ => Pr::Is(w.unit, goals),
                }
            }
            _ => {
                let K::Coroutine(_) = k else {
                    self.gap("built-in associated type");
                    return Pr::Ambig;
                };
                Pr::Is(kids[kids.len() - 3], vec![])
            }
        }
    }
    /// A part of a `dyn` type as a statement about `me`.
    fn dyn_goal(&mut self, q: T, me: T) -> T {
        let k = self.ts.node(q).kids.clone();
        let (g, n) = match self.ts.k(q) {
            K::DynAuto(d) => (self.ts.mk(K::Trait(d), &[me]), 0),
            K::DynTrait(d, n) => {
                let mut a = vec![me];
                a.extend(k.iter());
                (self.ts.mk(K::Trait(d), &a), n)
            }
            K::DynProj(d, n) => {
                let mut a = vec![me];
                a.extend(&k[..k.len() - 1]);
                let l = self.ts.mk(K::Proj(d), &a);
                (self.ts.mk(K::Eq, &[l, k[k.len() - 1]]), n)
            }
            k => unreachable!("{k:?}"),
        };
        if n > 0 {
            self.ts.mk(K::For(n), &[g])
        } else {
            g
        }
    }
    fn unsize(&mut self, d: D, a: T, b: T) -> (Vec<C>, bool) {
        let (ka, kb) = (self.ts.k(a), self.ts.k(b));
        let (xa, xb) = (self.ts.node(a).kids.clone(), self.ts.node(b).kids.clone());
        let w = self.w;
        let make = |eqs, goals| (vec![C { by: Cand::Built, how: How::Goals(eqs, goals), trivial: false }], false);
        let main = |s: &Self, k: &[T]| k[1..].iter().find(|&&q| matches!(s.ts.k(q), K::DynTrait(..))).copied();
        match (ka, kb) {
            (_, K::Var(_)) => (vec![], true),
            (K::Dyn, K::Dyn) => {
                let (ma, mb) = (main(self, &xa), main(self, &xb));
                let id = |s: &Self, m: Option<T>| {
                    m.map(|m| {
                        if let K::DynTrait(d, _) = s.ts.k(m) {
                            d
                        } else {
                            unreachable!()
                        }
                    })
                };
                let mut autos: Vec<D> = xa[1..]
                    .iter()
                    .filter_map(|&q| {
                        if let K::DynAuto(d) = self.ts.k(q) {
                            Some(d)
                        } else {
                            None
                        }
                    })
                    .collect();
                let mut ups = vec![];
                if let Some(m) = ma {
                    let g = self.dyn_goal(m, a);
                    let g = if let K::For(_) = self.ts.k(g) {
                        self.ts.kid(g, 0)
                    } else {
                        g
                    };
                    ups = self.supertraits(g);
                    for &u in &ups {
                        if let K::Trait(d) = self.ts.k(u) {
                            if w.traits.get(&d).is_some_and(|t| t.auto) {
                                autos.push(d)
                            }
                        }
                    }
                }
                if xb[1..]
                    .iter()
                    .any(|&q| matches!(self.ts.k(q), K::DynAuto(d) if !autos.contains(&d)))
                {
                    return (vec![], false);
                }
                if mb.is_none() {
                    return make(vec![], vec![]);
                }
                if id(self, ma) == id(self, mb) {
                    let keep: Vec<T> = xa[1..]
                        .iter()
                        .copied()
                        .filter(|&q| !matches!(self.ts.k(q), K::DynAuto(_)))
                        .chain(xb[1..].iter().copied().filter(|&q| matches!(self.ts.k(q), K::DynAuto(_))))
                        .collect();
                    let mut k = vec![xb[0]];
                    k.extend(keep);
                    let t = self.ts.mk(K::Dyn, &k);
                    return make(vec![(t, b)], vec![]);
                }
                let mut cs = vec![];
                for u in ups.into_iter().skip(1) {
                    let K::Trait(d) = self.ts.k(u) else { continue };
                    if Some(d) != id(self, mb) {
                        continue;
                    }
                    let ku = self.ts.node(u).kids.clone();
                    let km = self.ts.node(mb.unwrap()).kids.clone();
                    if km.iter().any(|&t| self.ts.node(t).outer > 0) {
                        self.gap("upcast under for");
                        continue;
                    }
                    let mut eqs: Vec<(T, T)> = ku[1..].iter().copied().zip(km.iter().copied()).collect();
                    let mut ok = true;
                    for &q in &xb[1..] {
                        if let K::DynProj(e, _) = self.ts.k(q) {
                            match xa[1..].iter().find(|&&r| matches!(self.ts.k(r), K::DynProj(f, _) if f == e)) {
                                Some(&r) => eqs.push((r, q)),
                                None => ok = false,
                            }
                        }
                    }
                    if ok {
                        cs.push(C { by: Cand::Built, how: How::Goals(eqs, vec![]), trivial: false })
                    }
                }
                (cs, false)
            }
            (_, K::Dyn) => {
                if xb[1..]
                    .iter()
                    .any(|&q| matches!(self.ts.k(q), K::DynTrait(d, _) if !w.traits.get(&d).is_some_and(|t| t.dyn_ok)))
                {
                    return (vec![], false);
                }
                let mut goals: Vec<T> = xb[1..].iter().map(|&q| self.dyn_goal(q, a)).collect();
                goals.push(self.sized(a));
                goals.push(self.ts.mk(K::TypeOutlives, &[a, xb[0]]));
                make(vec![], goals)
            }
            (K::Var(_), _) => (vec![], true),
            (K::Array, K::Slice) => make(vec![(xa[0], xb[0])], vec![]),
            (K::Adt(x), K::Adt(y)) if x == y => {
                let Some(ad) = w.adts.get(&x) else {
                    return (vec![], false);
                };
                let (true, Some(last)) = (ad.is_struct, ad.last) else {
                    return (vec![], false);
                };
                let used = |s: &Self, t: T| {
                    let mut v = vec![];
                    s.ts.visit(t, &mut |t| {
                        if let K::Param(i) = s.ts.k(t) {
                            v.push(i as usize)
                        }
                        true
                    });
                    v
                };
                let mut free = used(self, last.e);
                for f in &ad.fields {
                    if f.x != last.x {
                        let u = used(self, f.e);
                        free.retain(|i| !u.contains(i))
                    }
                }
                if free.is_empty() {
                    return (vec![], false);
                }
                let args: Vec<T> = (0..xa.len()).map(|i| if free.contains(&i) { xb[i] } else { xa[i] }).collect();
                let new = self.ts.mk(ka, &args);
                let (ta, tb) = (self.inst(last, &xa), self.inst(last, &xb));
                let g = self.ts.mk(K::Trait(d), &[ta, tb]);
                make(vec![(new, b)], vec![g])
            }
            _ => (vec![], false),
        }
    }
    /// What must hold for a type to make sense.
    pub fn well_formed(&mut self, t: T, p: &Pend, out: &mut Vec<Pend>) {
        self.wf_in(t, p, out, &mut vec![], &mut Default::default())
    }
    fn wf_in(&mut self, t: T, p: &Pend, out: &mut Vec<Pend>, seen: &mut Vec<T>, many: &mut rustc_hash::FxHashSet<T>) {
        let t = self.shallow(t);
        if seen.contains(&t) || seen.len() > 32 && !many.insert(t) {
            return;
        }
        if seen.len() <= 32 {
            seen.push(t)
        }
        let kids = self.ts.node(t).kids.clone();
        let w = self.w;
        let mut goals = vec![];
        let k = self.ts.k(t);
        if kids.is_empty() && !matches!(k, K::Var(_) | K::ConstVar(_) | K::Adt(_) | K::FnDef(_)) {
            return;
        }
        let clauses: &[Sch] = match k {
            K::Adt(d) => w.adts.get(&d).map_or(&[], |a| &a.clauses),
            K::FnDef(d) => w.fns.get(&d).map_or(&[], |f| &f.clauses),
            K::Opaque(d) => w.opaques.get(&d).map_or(&[], |o| &o.clauses),
            _ => &[],
        };
        for &c in clauses {
            goals.push(self.inst(c, &kids))
        }
        match k {
            K::Var(_) | K::ConstVar(_) => goals.push(self.ts.mk(K::Wf, &[t])),
            K::Array | K::Slice | K::Pat(_) => goals.push(self.sized(kids[0])),
            K::Tuple => {
                for &x in &kids[..kids.len() - 1] {
                    goals.push(self.sized(x))
                }
            }
            K::Ref(_) => {
                if self.explicit || (self.rules == Rules::New && self.ts.has(kids[1], VAR)) {
                    goals.push(self.ts.mk(K::TypeOutlives, &[kids[1], kids[0]]))
                }
            }
            K::Proj(d) => {
                if let Some(a) = w.assocs.get(&d) {
                    let n = w.traits.get(&a.of).map_or(0, |t| t.kinds.len());
                    goals.push(self.ts.mk(K::Trait(a.of), &kids[..n]));
                    for &c in &a.own {
                        goals.push(self.inst(c, &kids))
                    }
                }
            }
            K::Closure(_) | K::CoClosure(_) => {
                let u = kids[kids.len() - if k == K::Closure(D(0)) { 1 } else { 1 }];
                if matches!(k, K::Closure(_)) {
                    self.wf_in(u, p, out, seen, many)
                } else {
                    self.wf_in(kids[kids.len() - 2], p, out, seen, many)
                }
                return;
            }
            K::Dyn => {
                for &q in &kids[1..] {
                    if let K::DynTrait(d, _) = self.ts.k(q) {
                        goals.push(self.ts.mk(K::DynCompat(d), &[]))
                    }
                }
            }
            _ => {}
        }
        for goal in goals {
            if self.ts.node(goal).outer == 0 {
                out.push(Pend { goal, depth: p.depth + 1, raw: true, ..p.clone() })
            }
        }
        for &c in kids.iter() {
            self.wf_in(c, p, out, seen, many)
        }
    }
}
