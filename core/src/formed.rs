//! What declarations ask of lifetimes: the types in fields, headers, signatures, constants and associated types, the
//! traits that a header names, and what a trait says of an impl. What a type or a trait asks is found where that is
//! done for bodies, see `Maker::all_hold`; here is what is known at each place, and where rustc grants what it asks
//! elsewhere.
use super::{graph::Maker, lifetimes::*, regions::*, *};
use crate::lex::Token;
use std::{
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Mutex,
    },
};

#[derive(Clone, Copy)]
enum Item {
    Adt(AdtId),
    /// As `G::impl_at` counts.
    Impl(usize),
    Trait(TraitId),
    Fn(FnId),
    Const(ConstId),
}

/// The items of the crate, for all threads that have no more bodies to check. They are few and quick, but one after the
/// other behind the bodies all threads waited for them.
pub struct Items {
    list: Vec<Item>,
    next: AtomicUsize,
    errs: Mutex<Vec<CompileError>>,
}
impl Items {
    pub fn new(g: &G) -> Self {
        let mut list = vec![];
        if g.bck != 0 {
            list.extend(g.own_adts().map(Item::Adt));
            list.extend((0..g.impls.len()).map(|i| Item::Impl(i + g.base.impls as usize)));
            list.extend(g.own_traits().map(Item::Trait));
            list.extend(g.own_fns().map(Item::Fn));
            list.extend(g.own_consts().map(Item::Const));
        }
        Items { list, next: AtomicUsize::new(0), errs: Mutex::new(vec![]) }
    }
    /// Looks at items until there are none left. `fx` knows the fields that its bodies have asked for.
    pub fn check(&self, fx: &mut Fx) {
        while let Some(l) = self.list.chunks(FEW).nth(self.next.fetch_add(1, Relaxed)) {
            for x in l {
                let found = match guard(|| fx.declaration(*x)) {
                    Ok(found) => found,
                    // An error in its text is told already, or will be: that no more can be said of it is no news.
                    Err(e)
                        if fx.tl.known.misread
                            && crate::internal::has_errors()
                            && e.msg.starts_with(borrowck::UNDECIDED) =>
                    {
                        vec![]
                    }
                    Err(e) => vec![e],
                };
                if !found.is_empty() {
                    self.errs.lock().unwrap().extend(found);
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

/// Where types are written: what is known there, and what is asked.
struct Place {
    here: Rc<Sig>,
    known: Vec<Vec<bool>>,
    /// Its lifetimes and type parameters, each for itself.
    own: Vec<u32>,
    params: Vec<Ty>,
    /// How many more lifetimes there are in its types, of which nothing is known: any will do.
    any: u32,
    errs: Vec<CompileError>,
}
impl Place {
    fn new(here: Sig, np: u32) -> Self {
        Place {
            known: outlived(&here),
            own: (1..here.n).collect(),
            params: (0..np).map(Ty::param).collect(),
            here: Rc::new(here),
            any: 0,
            errs: vec![],
        }
    }
    fn lives(&self) -> Lives {
        let mut s = Lives::given(self.here.n);
        s.sig = Some(self.here.clone());
        (0..self.any).for_each(|_| drop(s.fresh()));
        s
    }
}
/// A trait with what it is given, `Self` first.
struct Given {
    tr: TraitId,
    lifes: Vec<u32>,
    of: Vec<Full>,
}

impl Fx<'_> {
    fn declaration(&mut self, x: Item) -> Vec<CompileError> {
        let g = self.g;
        self.reset();
        let place = match x {
            Item::Adt(a) if g.adts[a].tok != 0 => {
                self.enter_wf_adt(a);
                self.known_here_by((g.adts[a].b0, g.adts[a].nb), |m| m.adt(a))
            }
            Item::Impl(i) if !self.is_broken(g.impl_at(i)) => {
                self.enter_header(i);
                let x = g.impl_at(i);
                let bounds = if x.for_tok == 0 {
                    (0, 0)
                } else {
                    (g.timpls[x.id].b0, g.timpls[x.id].nb)
                };
                self.known_here_by(bounds, |m| m.header(i))
            }
            Item::Trait(tr) if g.traits[tr].tok != 0 => {
                self.enter_trait(tr, &g.traits[tr]);
                self.assume_self(tr);
                let bounds = g.bounds.slice(g.traits[tr].b0 as usize, g.traits[tr].nb as usize);
                self.assume_all(&bounds[g.traits[tr].ns as usize..]);
                self.known_here_by((g.traits[tr].b0, g.traits[tr].nb), |m| m.trait_(tr))
            }
            Item::Fn(f) if self.is_written(f) && !self.is_unread(&g.fns[f]) => {
                let fun = &g.fns[f];
                self.enter_wf(0, 0, Some(fun), fun.sig);
                self.module = fun.module;
                self.known_here_by((fun.b0, fun.nb.into()), |m| m.signature(f))
            }
            Item::Const(c) => {
                let k = &g.consts[c];
                if let Some(tr) = k.home.as_trait() {
                    self.enter_trait(tr, &g.traits[tr]);
                    self.assume_self(tr);
                } else {
                    self.enter_wf(k.b0, k.nb, None, k.tok);
                }
                self.module = k.module;
                self.known_here_by((k.b0, k.nb), |m| m.constant_type(c))
            }
            _ => None,
        };
        place.map_or(vec![], |p| p.errs)
    }
    /// Not a constructor, nor what calls `main`.
    fn is_written(&self, f: FnId) -> bool {
        self.has_text(f) && !matches!(self.g.fns[f].code.get(), FnCode::Constructor(_) | FnCode::Start(_))
    }
    /// Did the text of this fn have an error? Then it does not have the parameters that it declares.
    fn is_unread(&self, fun: &Func) -> bool {
        let list = own_list(self.g, fun.sig);
        list != 0 && crate::internal::has_errors() && self.g.generics(list, |_, _| {}).0 > fun.np as u32
    }
    /// Had the header of this impl one, or does it say of an item that it is itself? That is told elsewhere.
    fn is_broken(&self, x: &Impl) -> bool {
        let g = self.g;
        if x.for_tok == 0 {
            return false;
        }
        let ti = &g.timpls[x.id];
        let items = (0..g.traits[ti.tr].nt).map(|k| g.traits[ti.tr].t0.nth(k));
        let itself = |it: ATyId| {
            let is = g.iitems[(ti.items + g.iitem(it.def(), ti.tr)) as usize];
            is.is_some()
                && matches!(g.itself(is.ty()), Some(Tk::Proj(x, a)) if mods(is.ty()) == 0 && x == it && a == ti.args)
        };
        ti.tok == 0 || items.into_iter().any(itself)
    }
    /// The bounds of impl number `i` hold.
    fn enter_header(&mut self, i: usize) {
        let g = self.g;
        let x = g.impl_at(i);
        if x.for_tok != 0 {
            self.enter_wf_impl(&g.timpls[x.id]);
        } else {
            self.module = x.module;
            self.enter_impl(x, None, t::UNIT);
            let mut l = vec![];
            if x.gt != 0 {
                self.generics(x.gt, 0, false);
                self.p = g.skip_ty(x.ty_tok);
                self.impl_bounds(x.gt, &mut l);
            }
            self.reset();
            self.assume_all(&l);
        }
        self.module = x.module;
    }
    /// Where these bounds hold.
    fn known_here_by(&mut self, bounds: (u32, u32), f: impl FnOnce(&mut Maker) -> Option<Place>) -> Option<Place> {
        self.held_against(|m| {
            m.shadowed = m.shadow(bounds.0, bounds.1);
            let r = f(m);
            m.answered(&Lives::given(1));
            r
        })
    }
}

impl Maker<'_, '_> {
    /// The fields of a struct, enum or union. What they ask of its lifetimes and parameters rustc adds to its bounds by
    /// itself, but not that something lives for ever.
    fn adt(&mut self, id: AdtId) -> Option<Place> {
        let g = self.g;
        let a = &g.adts[id];
        let f = self.fx.known_fields(id).filter(|_| a.nf != 0)?;
        let mut here = Sig {
            asks: f.sig.asks.clone(),
            whole: f.sig.whole.clone(),
            names: f.sig.names.clone(),
            n: f.n,
            ..Default::default()
        };
        let said = f.said.iter().chain(f.outlives.iter().filter(|x| x.1 != STATIC));
        here.outlives.extend(said);
        let said = f.said_types.iter().chain(f.types.iter().filter(|x| x.1 != STATIC));
        here.types.extend(said);
        let mut place = Place::new(here, a.np);
        for ((x, p), at) in g.fields.slice(a.f0 as usize, a.nf as usize).iter().zip(&f.l).zip(&f.at) {
            self.type_at(&mut place, x.ty, p, *at);
        }
        self.wheres(&mut place, (a.b0, a.nb), a.tok);
        Some(place)
    }
    /// The header of an impl and its associated types. What the type and the arguments of the trait ask of lifetimes is
    /// granted here, but not that a type has a trait.
    fn header(&mut self, i: usize) -> Option<Place> {
        let g = self.g;
        let x = g.impl_at(i);
        let here = self.fx.sig_of_impl(i)?;
        let (me, of) = (here.me.clone()?, here.of_impl.clone());
        let Some(of) = of.filter(|_| x.for_tok != 0) else {
            let np = if x.gt == 0 { 0 } else { g.generics(x.gt, |_, _| {}).0 };
            let ty = self.fx.type_of_header(i)?;
            let mut place = Place::new(here, np);
            self.granted(&mut place, ty, &me);
            self.type_at(&mut place, ty, &me, x.ty_tok);
            return Some(place);
        };
        let ti = &g.timpls[x.id];
        let types = g.trargs(ti.tr, &ti.args).to_vec();
        let (n, np) = (here.n, ti.np);
        let mut place = Place::new(here, np);
        let mut s = place.lives();
        let mut given = Given { tr: ti.tr, lifes: of.lifes.clone(), of: vec![] };
        for (i, ty) in types.iter().enumerate() {
            let p = if i == 0 { &me } else { of.args.get(i - 1)? };
            let at = if i == 0 { x.for_tok + 1 } else { x.ty_tok };
            // One that the text leaves out is the default, which the trait says.
            let left_out = i != 0 && p.l.contains(&UNKNOWN);
            let default = if left_out {
                self.fx.known_default_of_trait(ti.tr, i as u32 - 1)
            } else {
                None
            };
            let a = match default {
                Some(p) => {
                    let parts: Vec<&[u32]> = given.of.iter().map(|a| &a.l[..]).collect();
                    let a = self.asked(&mut s, &p, *ty, &of.lifes, &parts, &types);
                    if let Some(a) = &a {
                        self.grant(&mut place, a);
                    }
                    a
                }
                None => {
                    self.granted(&mut place, *ty, p);
                    self.type_at(&mut place, *ty, p, at);
                    self.own_type(&mut s, p, *ty, &mut place)
                }
            };
            self.answered(&s);
            let Some(a) = a else { return Some(place) };
            given.of.push(a);
        }
        self.wheres(&mut place, (ti.b0, ti.nb), x.ty_tok);
        if ti.neg {
            return Some(place);
        }
        self.trait_holds(&mut place, &given, x.ty_tok, true);
        let laid = self.fx.items_laid(i)?;
        let tr = &g.traits[ti.tr];
        for it in (0..tr.nt).map(|k| tr.t0.nth(k)) {
            let a = &g.atys[it];
            let Some(item) = laid.items.iter().find(|x| x.name == a.name) else {
                continue;
            };
            // What an `impl Trait` is and has the fn says that defines it.
            let mut hidden = vec![];
            self.opaques_in(item.ty, &mut 0, &mut hidden);
            if !hidden.is_empty() {
                continue;
            }
            let mut here = (*place.here).clone();
            here.n = item.n;
            here.outlives.extend_from_slice(&item.outlives);
            here.types.extend_from_slice(&item.types);
            let mut inner = Place::new(here, np + a.np);
            // Those of the item come before the ones that nothing is known of.
            inner.any = place.any;
            let behind = |x: &u32| if (n..BOUND).contains(x) { x - n + item.n } else { *x };
            let of = given.of.iter().map(|x| Full { ty: x.ty, l: x.l.iter().map(behind).collect() });
            let given = Given { tr: ti.tr, lifes: given.lifes.clone(), of: of.collect() };
            if self.type_at(&mut inner, item.ty, &item.p, item.at) {
                let own: Vec<u32> = item.own.iter().copied().filter(|x| *x >= n).collect();
                self.item_holds(&mut inner, &given, it, &own, (item.ty, &item.p), item.at);
            }
            place.errs.append(&mut inner.errs);
        }
        Some(place)
    }
    fn trait_(&mut self, tr: TraitId) -> Option<Place> {
        let g = self.g;
        let t = &g.traits[tr];
        let mut place = Place::new((*self.fx.sig_of_trait(tr)).clone(), t.np);
        self.wheres(&mut place, (t.b0, t.nb), t.tok);
        for it in (0..t.nt).map(|k| t.t0.nth(k)).filter(|it| g.tok(g.atys[*it].tok) == k::COLON) {
            let a = &g.atys[it];
            let (Some(here), Some(asks)) = (self.fx.sig_of_item(it), self.fx.known_item(it)) else {
                continue;
            };
            self.fx.assume_all(g.bounds.slice(a.w0 as usize, a.nw as usize));
            let mut inner = Place::new(here, t.np + a.np);
            self.asks_hold(&mut inner, &asks, g.bounds.slice(a.b0 as usize, a.nb as usize), a.tok + 1);
            place.errs.append(&mut inner.errs);
        }
        Some(place)
    }
    /// The signature of a fn. What its types ask of lifetimes is asked of who calls it.
    fn signature(&mut self, f: FnId) -> Option<Place> {
        let g = self.g;
        let fun = &g.fns[f];
        let sig = self.fx.known_sig(f)?;
        let mut place = Place::new((*sig).clone(), fun.np as u32);
        let types: Vec<Ty> = g.list(fun.params).to_vec();
        let shows = sig.hides.is_none() && sig.out.is_none();
        for (ty, p) in types.iter().zip(&sig.params).chain(shows.then_some((&fun.ret, &sig.ret))) {
            self.granted(&mut place, *ty, p);
        }
        for (i, (ty, p)) in types.iter().zip(&sig.params).enumerate() {
            let at = crate::spans::sig_type(g, fun.sig, i as u32);
            self.type_at(&mut place, *ty, p, at);
        }
        if shows {
            let at = fun.sig + g.tok(fun.sig).payload() + 2;
            self.type_at(&mut place, fun.ret, &sig.ret, at);
        }
        self.wheres(&mut place, (fun.b0, fun.nb.into()), fun.sig);
        Some(place)
    }
    fn constant_type(&mut self, c: ConstId) -> Option<Place> {
        let k = self.g.consts[c].clone();
        let sig = self.fx.known_const(c)?;
        let mut place = Place::new((*sig).clone(), k.np);
        self.type_at(&mut place, k.ty, &sig.ret, k.tok + 1);
        Some(place)
    }

    // ------------------------------------------------------------ what is asked
    /// The type `ty` that an item names, where `p` says its lifetimes.
    fn own_type(&mut self, s: &mut Lives, p: &Pat, ty: Ty, place: &mut Place) -> Option<Full> {
        let known = self.known_as(ty, &place.params)?;
        let lost = s.lost.len();
        let mut r = self.in_own_terms(s, p, known);
        if r.is_none() {
            // An impl may say what it is.
            s.lost.truncate(lost);
            r = self.asked(s, p, ty, &place.own, &vec![&[][..]; place.params.len()], &place.params);
        }
        if r.is_none() {
            s.lose([ty, known]);
        }
        place.any = s.n - place.here.n;
        r
    }
    /// What the type `ty` asks of lifetimes is known here, since who names the item sees to it.
    fn granted(&mut self, place: &mut Place, ty: Ty, p: &Pat) {
        let mut s = place.lives();
        if let Some(a) = self.own_type(&mut s, p, ty, place) {
            self.grant(place, &a);
        }
    }
    fn grant(&mut self, place: &mut Place, a: &Full) {
        let q = self.pattern_of(a);
        let mut here = (*place.here).clone();
        self.fx.implied(a.ty, &q.l, &q.tys, &mut here.outlives, &mut here.types);
        (place.known, place.here) = (outlived(&here), Rc::new(here));
    }
    /// The type `ty` stands at `tk`. True if all holds that it asks.
    fn type_at(&mut self, place: &mut Place, ty: Ty, p: &Pat, tk: u32) -> bool {
        let g = self.g;
        if self.slots(ty) == 0 && !g.hasp(ty) {
            return true;
        }
        let mut s = place.lives();
        let Some(a) = self.own_type(&mut s, p, ty, place) else {
            self.answered(&s);
            return true;
        };
        self.answered(&s);
        self.is_well(place, &a, tk)
    }
    /// The same for a type whose lifetimes are known.
    fn is_well(&mut self, place: &mut Place, a: &Full, tk: u32) -> bool {
        let wrong = self.wrong_in(place, a, tk);
        if let Some(wrong) = &wrong {
            self.refuse(place, *wrong, tk);
        }
        wrong.is_none()
    }
    /// What is wrong with the type `a`: the innermost part of it that asks for more than is known.
    fn wrong_in(&mut self, place: &Place, a: &Full, tk: u32) -> Option<Wrong> {
        let g = self.g;
        let o = g.opened(a.ty);
        if o.open || a.l.is_empty() && !g.hasp(a.ty) {
            return None;
        }
        let (own, parts) = self.segments(a);
        let args: Vec<Full> = o.parts.iter().zip(parts).map(|(ty, l)| Full { ty: *ty, l: l.into() }).collect();
        for x in &args {
            let wrong = self.wrong_in(place, x, tk);
            if wrong.is_some() {
                return wrong;
            }
        }
        let mut s = place.lives();
        self.formed(&mut s, a, tk);
        let id = self.kind_of(a.ty);
        let fields = id.and_then(|id| self.fx.known_fields(id));
        if let Some(e) = self.not_given(&s, place) {
            // Is it an argument that would have to live longer?
            for (t, y) in fields.iter().flat_map(|f| &f.types) {
                let Some(x) = t.param_row().and_then(|i| args.get(i as usize)) else {
                    continue;
                };
                let y = match own.get((*y as usize).wrapping_sub(1)) {
                    _ if *y == STATIC => STATIC,
                    Some(y) => *y,
                    None => continue,
                };
                let mut s = place.lives();
                self.all_outlive(&mut s, x.ty, &x.l, y, tk, Why::Predicate);
                if let Some(e) = self.not_given(&s, place) {
                    return Some(e.of(x.ty));
                }
            }
            return Some(match e {
                Wrong::Life if mods(a.ty) != 0 => Wrong::Loan(a.ty),
                e => e,
            });
        }
        let (Some(id), Some(fields)) = (id, fields) else {
            return None;
        };
        let here = place.here.clone();
        let x = &g.adts[id];
        let types: Vec<Ty> = args.iter().map(|x| x.ty).collect();
        let parts: Vec<&[u32]> = args.iter().map(|x| &x.l[..]).collect();
        for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
            let mut s = place.lives();
            self.bound_asks(&mut s, &here, b, &fields.sig, own, &parts, &types, tk);
            self.answered(&s);
            if let Some(e) = self.not_given(&s, place) {
                let of = if b.tr.is_trait() {
                    g.trargs(b.tr.expect_trait(), &b.args)[0]
                } else {
                    a.ty
                };
                return Some(e.of(of.param_row().and_then(|i| types.get(i as usize)).copied().unwrap_or(a.ty)));
            }
        }
        None
    }
    fn refuse(&mut self, place: &mut Place, wrong: Wrong, tk: u32) {
        place.errs.push(match wrong {
            Wrong::Param(t, r) => {
                let code = if r == STATIC { 310 } else { 309 };
                let msg = format!("the parameter type `{}` may not live long enough", self.fx.tn(t));
                CompileError::new(tk, msg).with_code(code)
            }
            Wrong::Same => CompileError::new(tk, "incompatible lifetime on type"),
            Wrong::Item => CompileError::new(tk, "mismatched types"),
            Wrong::Life => CompileError::new(tk, "lifetime bound not satisfied"),
            Wrong::Unlike(x) => {
                let name = place.here.names.iter().find(|n| n.1 == x).map_or("_", |n| self.g.name(n.0));
                let msg = format!(
                    "cannot infer an appropriate lifetime for lifetime parameter `'{name}` due to conflicting \
                        requirements"
                );
                CompileError::new(tk, msg).with_code(803)
            }
            Wrong::Loan(t) => {
                let t = self.fx.tn(t);
                let msg = format!("in type `{t}`, reference has a longer lifetime than the data it references");
                CompileError::new(tk, msg)
            }
            Wrong::Type(t) => {
                let msg = format!("the type `{}` does not fulfill the required lifetime", self.fx.tn(t));
                CompileError::new(tk, msg)
            }
        });
    }
    /// The types in the bounds of the place, and what the traits there ask of their arguments.
    fn wheres(&mut self, place: &mut Place, bounds: (u32, u32), tk: u32) {
        let asks: Vec<Ask> = place.here.asks.iter().chain(&place.here.whole).cloned().collect();
        self.asks_hold(place, &asks, self.g.bounds.slice(bounds.0 as usize, bounds.1 as usize), tk);
    }
    /// The same for these `asks`, of which `bounds` has the types.
    fn asks_hold(&mut self, place: &mut Place, asks: &[Ask], bounds: &[Bound], tk: u32) {
        let g = self.g;
        // `St<T>: Copy` says nothing of lifetimes, and is not in `asks`.
        for b in bounds.iter().filter(|b| b.tr.is_trait() && !is_fn_trait(b.tr)) {
            let tr = b.tr.expect_trait();
            let types = g.trargs(tr, &b.args).to_vec();
            if g.traits[tr].lt != 0
                || types.iter().any(|t| self.slots(*t) != 0)
                || types
                    .iter()
                    .all(|t| matches!(g.itself(*t), Some(Tk::Param(_) | Tk::Proj(..)) if mods(*t) == 0))
                || asks
                    .iter()
                    .any(|a| a.tr == tr && a.who == types[0] && given_these(g, a, &types[1..]))
            {
                continue;
            }
            let given: Vec<Full> = types.into_iter().map(|ty| Full { ty, l: [].into() }).collect();
            if given.iter().all(|a| self.is_well(place, a, tk)) {
                self.trait_holds(place, &Given { tr, lifes: vec![], of: given }, tk, false);
            }
        }
        for a in asks {
            // What `Fn(&u8)` takes has any lifetime, and asks nothing here.
            if a.names_nothing(self.g) || !a.sugar.is_empty() || is_fn_trait(a.tr) {
                continue;
            }
            let mut p = Pat::default();
            if a.own.is_empty() {
                self.fx.unknown(a.who, &mut p.l, &mut p.tys);
            } else {
                let Some(q) = self.bound_whole(a) else { continue };
                p = q;
            }
            // `T: Iterator<Item = St<&'a u8>>`
            for (name, p) in &a.items {
                let is = bounds.iter().find_map(|b| {
                    let it = b.tr.as_item().filter(|it| g.atys[*it].name == *name)?;
                    let l = g.tuple_of(b.args);
                    (g.trargs(g.trait_of(it), &l[0])[0] == a.who).then_some(l[1])
                });
                let any = p.l.iter().any(|x| matches!(slot(*x), Slot::Region(BOUND..)));
                if let Some(ty) = is.filter(|_| !any) {
                    self.type_at(place, ty, p, tk);
                }
            }
            let given = std::iter::once((a.who, &p)).chain(a.types.iter().copied().zip(&a.args));
            let mut all = vec![];
            for (ty, p) in given {
                // What a `for<'a>` binds there is of no use elsewhere.
                if p.l.iter().any(|x| matches!(slot(*x), Slot::Region(x) if x >= BOUND)) {
                    break;
                }
                if !self.type_at(place, ty, p, tk) {
                    break;
                }
                let mut s = place.lives();
                let Some(full) = self.own_type(&mut s, p, ty, place) else {
                    self.answered(&s);
                    break;
                };
                all.push(full);
            }
            // `Self: Tr` in the trait itself does not name its parameters.
            let whole = all.len() == a.types.len() + 1 && all.len() == self.g.traits[a.tr].np as usize;
            if whole && a.lifes.iter().all(|x| *x < BOUND) {
                self.trait_holds(place, &Given { tr: a.tr, lifes: a.lifes.clone(), of: all }, tk, false);
            }
        }
    }
    /// What a trait asks of what it is given: of its arguments, and with `supers` of the type that has it.
    fn trait_holds(&mut self, place: &mut Place, x: &Given, tk: u32, supers: bool) {
        let g = self.g;
        let t = &g.traits[x.tr];
        let sig = self.fx.sig_of_trait(x.tr);
        let mut s = place.lives();
        if sig.n as usize != x.lifes.len() + 1 {
            s.lose([x.of[0].ty, Ty::NONE]);
            return self.answered(&s);
        }
        let own = |y: u32| if y == STATIC { STATIC } else { x.lifes[y as usize - 1] };
        for (a, b) in sig.outlives.iter().filter(|x| x.0 < sig.n && x.1 < sig.n) {
            s.edge(own(*a), own(*b), tk, Why::Predicate);
        }
        for (ty, b) in sig.types.iter().filter(|x| x.1 < sig.n) {
            let Some(i) = ty.param_row().map(|i| i as usize).filter(|i| *i < x.of.len()) else {
                continue;
            };
            if supers || i != 0 {
                self.all_outlive(&mut s, x.of[i].ty, &x.of[i].l, own(*b), tk, Why::Predicate);
                if let Some(e) = self.not_given(&s, place).filter(|_| !supers) {
                    return self.refuse(place, e.of(x.of[i].ty), tk);
                }
            }
        }
        if let Some(e) = self.not_given(&s, place) {
            return self.refuse(place, e, tk);
        }
        let types: Vec<Ty> = x.of.iter().map(|a| a.ty).collect();
        let parts: Vec<&[u32]> = x.of.iter().map(|a| &a.l[..]).collect();
        let here = place.here.clone();
        let from = if supers { 0 } else { t.ns as usize };
        for b in &g.bounds.slice(t.b0 as usize, t.nb as usize)[from..] {
            self.bound_asks(&mut s, &here, b, &sig, &x.lifes, &parts, &types, tk);
        }
        self.answered(&s);
        match self.not_given(&s, place) {
            Some(Wrong::Same) if supers => place.errs.push(CompileError::new(tk, "mismatched types")),
            Some(e) => self.refuse(place, e, tk),
            None => {}
        }
    }
    /// What the trait says of its associated type `it`, which is `ty` here: `own` are its own lifetimes.
    fn item_holds(&mut self, place: &mut Place, x: &Given, it: ATyId, own: &[u32], (ty, p): (Ty, &Pat), tk: u32) {
        let g = self.g;
        let a = &g.atys[it];
        let mut s = place.lives();
        let Some(is) = self.own_type(&mut s, p, ty, place) else {
            return self.answered(&s);
        };
        let lifes: Vec<u32> = x.lifes.iter().chain(own).copied().collect();
        for y in self.fx.item_outlives(it) {
            let to = if y == STATIC {
                STATIC
            } else {
                lifes.get(y as usize - 1).copied().unwrap_or(UNKNOWN)
            };
            if to < BOUND {
                self.all_outlive(&mut s, is.ty, &is.l, to, tk, Why::Predicate);
            }
        }
        if let Some(e) = self.not_given(&s, place) {
            return self.refuse(place, e.of(is.ty), tk);
        }
        let Some(asks) = self.fx.known_item(it) else { return };
        // It stands behind the parameters of the trait and its own, and so do the bounds see it.
        let (itself, np) = (self.fx.item_itself(it), g.traits[x.tr].np as u32);
        let stands = Ty::param(np + a.np);
        let mut types: Vec<Ty> = x.of.iter().map(|a| a.ty).collect();
        types.extend((0..a.np).map(|i| Ty::param(place.params.len() as u32 - a.np + i)));
        types.push(is.ty);
        let mut parts: Vec<&[u32]> = x.of.iter().map(|a| &a.l[..]).collect();
        parts.extend((0..a.np).map(|_| &[][..]));
        parts.push(&is.l);
        let of_item = |a: &Ask| {
            let mut a = a.clone();
            if a.who == itself {
                (a.who, a.own) = (stands, vec![]);
            }
            a
        };
        let sig = Rc::new(Sig {
            n: lifes.len() as u32 + 1,
            asks: asks.iter().map(of_item).collect(),
            ..Default::default()
        });
        let here = place.here.clone();
        for b in g.bounds.slice(a.b0 as usize, a.nb as usize) {
            // `Item: Tr<..>`, or `Item: Tr<Of = ..>` with the pair of what `Of` is of and what it is.
            let (of, is) = match b.tr.as_item() {
                Some(it) if g.atys[it].np == 0 => {
                    let l = g.tuple_of(b.args);
                    (l[0], Some((g.trait_of(it), l[1])))
                }
                Some(_) => continue,
                None => (b.args, None),
            };
            let mut l = g.trargs(is.map_or_else(|| b.tr.expect_trait(), |x| x.0), &of).to_vec();
            if l[0] != itself {
                continue;
            }
            l[0] = stands;
            let of = self.fx.args_of_trait(&l);
            let args = is.map_or(of, |x| g.intern_tuple(&[of, x.1]));
            let b = Bound { tr: b.tr, args };
            self.bound_asks(&mut s, &here, &b, &sig, &lifes, &parts, &types, tk);
        }
        self.answered(&s);
        if let Some(e) = self.not_given(&s, place) {
            self.refuse(place, e.of(is.ty), tk);
        }
    }
    /// Something that is asked and not known.
    fn not_given(&mut self, s: &Lives, place: &Place) -> Option<Wrong> {
        let (here, known) = (&place.here, &place.known);
        for a in 1..here.n {
            let by = s.reach(a);
            let far = |b: &u32| *b != a && by[*b as usize] != NONE && !known[a as usize][*b as usize];
            if let Some(b) = (0..here.n).find(far) {
                let mut x = b;
                while x != a {
                    let e = &s.edges[by[x as usize] as usize];
                    match e.why {
                        Why::Same if e.short == STATIC => return Some(Wrong::Same),
                        Why::Item => return Some(Wrong::Item),
                        Why::Same | Why::Header => return Some(Wrong::Unlike(a)),
                        _ => {}
                    }
                    x = e.long;
                }
                return Some(Wrong::Life);
            }
        }
        for &(t, r, _) in s.types.iter().filter(|x| x.1 < BOUND) {
            let by = s.reach(r);
            let asked = |b: u32| b == r || by[b as usize] != NONE;
            if (0..here.n).any(|b| asked(b) && !self.lives(here, known, t, b)) {
                return Some(Wrong::Param(t, r));
            }
        }
        None
    }
}
#[derive(Clone, Copy)]
enum Wrong {
    /// A lifetime would have to be `'static`, and not only to outlive it.
    Same,
    /// The same for an associated type that a bound says.
    Item,
    /// No lifetimes will do for the impl, because of this one.
    Unlike(u32),
    /// A lifetime does not live long enough, one of this type, or what this reference is to.
    Life,
    Type(Ty),
    Loan(Ty),
    /// A parameter does not outlive this lifetime.
    Param(Ty, u32),
}
impl Wrong {
    /// It was asked of all of `ty`.
    fn of(self, ty: Ty) -> Self {
        match self {
            Wrong::Life => Wrong::Type(ty),
            e => e,
        }
    }
}
