//! Lifetimes that the text of signatures, fields and impls names, as lists beside the types: one entry for each slot of
//! the type (see slots.rs), in the same order. A type itself knows nothing of its lifetimes.
//! What cannot be followed is `UNKNOWN`, never a guess.
use super::*;
use crate::lex::Token;
use std::rc::Rc;

/// What a slot holds: `'static`; from 1 on the lifetimes of the item, in the order in which they turn up; one that a
/// type around the slot binds; or it is not known.
pub const STATIC: u32 = 0;
pub const BOUND: u32 = 1 << 30;
pub const UNKNOWN: u32 = NONE;
/// Here come all the slots of what stands for type parameter i, or of `Pat::tys[i]`, a type that depends on them.
/// Behind `T::Item<'a>` stand its own lifetimes.
pub const PARAM: u32 = 1 << 31;
pub const PROJ: u32 = 3 << 30;

/// The lifetimes of a type in terms of the lifetimes and types that an item has as parameters.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Pat {
    pub l: Vec<u32>,
    pub tys: Vec<Ty>,
}
/// Puts `p` behind `l`, a list with the types `tys`.
pub(super) fn put_behind(l: &mut Vec<u32>, tys: &mut Vec<Ty>, p: &Pat) {
    let n = tys.len() as u32;
    l.extend(p.l.iter().map(|x| if matches!(slot(*x), Slot::Proj(_)) { x + n } else { *x }));
    tys.extend(&p.tys);
}
/// The list `l`, which is about the types `tys` with what `of` says of them, by itself: two that say the same are
/// equal.
pub(super) fn alone(mut l: Vec<u32>, of_types: &[Ty]) -> Pat {
    let mut tys = vec![];
    for x in &mut l {
        let Slot::Proj(i) = slot(*x) else { continue };
        let t = of_types[i as usize];
        let i = tys.iter().position(|x| *x == t).unwrap_or_else(|| {
            tys.push(t);
            tys.len() - 1
        });
        *x = PROJ | i as u32;
    }
    Pat { l, tys }
}
impl Pat {
    /// Puts `p` behind it, with what that says of its types.
    pub(super) fn add(&mut self, p: &Pat) {
        put_behind(&mut self.l, &mut self.tys, p);
    }
}
/// `p` with `l` for its parameters from number `first` on.
fn with_params(p: &Pat, first: u32, l: &[Pat]) -> Pat {
    let mut r = Pat { l: vec![], tys: p.tys.clone() };
    for x in &p.l {
        let is = match slot(*x) {
            Slot::Param(i) => i.checked_sub(first).and_then(|i| l.get(i as usize)),
            _ => None,
        };
        match is {
            Some(is) => {
                put_behind(&mut r.l, &mut r.tys, is);
            }
            None => r.l.push(*x),
        }
    }
    r
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slot {
    Region(u32),
    Param(u32),
    Proj(u32),
}
pub fn slot(x: u32) -> Slot {
    if x == UNKNOWN || x & PARAM == 0 {
        Slot::Region(x)
    } else if x & BOUND != 0 {
        Slot::Proj(x & !PROJ)
    } else {
        Slot::Param(x & !PARAM)
    }
}
/// In the text of a body: `_`, of which only the type that it became says how many slots it has.
pub const HOLE: u32 = PARAM | 0xffff;

/// How deep an associated type may lie in others: that of a chain of ten iterators is the item of the first one.
pub const ITEMS_DEEP: u32 = 64;

/// The bound `who: tr<lifes, args, name = item>` or `who: tr(args) -> item`, with the name `Output`. A lifetime that is
/// any at each use is `BOUND + 1` and up.
#[derive(Clone, Debug)]
pub struct Ask {
    pub who: Ty,
    pub tr: TraitId,
    pub lifes: Vec<u32>,
    pub types: Vec<Ty>,
    pub args: Vec<Pat>,
    pub items: Vec<(u32, Pat)>,
    /// Of `Fn(A, B) -> C`: these types. `types` says nothing of them.
    pub sugar: Vec<Ty>,
    /// The lifetimes in `who`, as in `&'a F: IntoIterator<Item = &'a Field>`.
    pub own: Vec<u32>,
    /// What the text says of `who` where that is an associated type, as in `<T as Tr<'a>>::Item: Up<'a>`.
    pub said: Option<Pat>,
    /// `Item<'a> = T` with an `'a` that is not of the bound: the name of the item and all its own lifetimes.
    pub of_items: Vec<(u32, Vec<u32>)>,
}
impl Ask {
    /// `who: tr`, which says nothing of lifetimes.
    pub(super) fn plain(who: Ty, tr: TraitId) -> Self {
        Ask {
            who,
            tr,
            lifes: vec![],
            types: vec![],
            args: vec![],
            items: vec![],
            sugar: vec![],
            own: vec![],
            said: None,
            of_items: vec![],
        }
    }
}

/// The header of an impl of a trait, in terms of its own parameters: the type, the arguments of the trait, and the
/// associated types by name. `n`: as in `Sig`.
#[derive(Clone, Default, Debug)]
pub struct Head {
    /// The lifetimes that the trait is given.
    pub lifes: Vec<u32>,
    pub args: Vec<Pat>,
    pub items: Vec<(u32, Pat)>,
    pub n: u32,
}
/// An impl of a trait: also its bounds and `where`s, as in `Sig`.
#[derive(Default, Debug)]
pub struct Needs {
    pub head: Rc<Head>,
    pub asks: Vec<Ask>,
}

/// How long an object lives that is an argument and does not say so itself: what the parameter asks for.
enum ObjectLasts {
    Unsaid,
    /// `T: 'static`
    Always,
    /// As lifetime number so and so that the type or trait is given.
    As(usize),
    Unclear,
}

/// What is noted while something is laid out.
#[derive(Default)]
pub struct Record {
    /// As in `Pat`, see `with_types`.
    tys: Vec<Ty>,
    /// The impl that it is in.
    pub(super) item: Option<WrittenId>,
    /// Associated types of the impl itself, which stay as they are in signatures with type parameters, and what they
    /// are.
    pub(super) items: Vec<(Ty, Ty)>,
}

type HashMap<K, V> = std::collections::HashMap<K, V, crate::glob::Bh>;
#[derive(Default)]
pub struct Known {
    /// Per associated type: see `known_item`.
    pub items: HashMap<ATyId, Option<Rc<Vec<Ask>>>>,
    /// Per trait: see `trait_laid`.
    pub traits_laid: HashMap<TraitId, Rc<lay::TraitLaid>>,

    pub(super) aliases: HashMap<AliasId, Option<Rc<(Pat, Vec<(u32, u32)>)>>>,
    pub(super) alias_trees: HashMap<AliasId, Option<Rc<lay::AliasTree>>>,
    pub(super) laid: HashMap<TImplId, Option<Rc<Needs>>>,
    pub(super) laid_headers: HashMap<WrittenId, Option<Rc<lay::HeaderLaid>>>,
    pub(super) header_trees: HashMap<WrittenId, Option<Rc<lay::HeaderTrees>>>,
    /// The same of a trait.
    pub(super) defaults_of_traits: HashMap<(TraitId, u32), Option<Rc<Pat>>>,
    traits: HashMap<TraitId, u8>,
}

impl Fx<'_> {
    /// The same for the reading of trees, where nothing is said in a body.
    /// `unsaid`: where nothing says it.
    pub(super) fn object_of_part(&self, of: Def, i: u32, lifes: &[u32], unsaid: u32) -> u32 {
        match self.object_lasts(of, i) {
            Some(ObjectLasts::As(j)) => lifes.get(j).copied().unwrap_or(UNKNOWN),
            Some(ObjectLasts::Unclear) => UNKNOWN,
            Some(ObjectLasts::Always) => STATIC,
            Some(ObjectLasts::Unsaid) | None => unsaid,
        }
    }
    fn object_lasts(&self, of: Def, i: u32) -> Option<ObjectLasts> {
        let g = self.g;
        let (lt, gt, wh) = if dk(of) == d::TRAIT {
            let x = &g.traits[TraitId::at(di(of) as u32)];
            (x.lt, x.gt, g.find_where(x.tok))
        } else {
            let x = &g.adts[self.adt_of(of.ty())?];
            (x.lt, x.gt, x.wh)
        };
        let mut names = vec![];
        if gt & !GC != 0 {
            g.generics(gt, |name, _| names.push(name));
        }
        let name = *names.get(i as usize)?;
        let mut lives = self.lives_said(lt.max(gt & !GC), name);
        lives.extend(self.lives_said(wh, name));
        Some(match lives[..] {
            [] => ObjectLasts::Unsaid,
            [s::STATIC] => ObjectLasts::Always,
            [life] => {
                let at = own_lifes(g, lt).iter().position(|n| *n == life);
                at.map_or(ObjectLasts::Unclear, ObjectLasts::As)
            }
            _ => ObjectLasts::Unclear,
        })
    }
    /// What parameter `i` of the trait is that the bound `a` leaves out: `_O` of `Tr<'a>` with
    /// `trait Tr<'a, _O = &'a Self>`.
    pub(super) fn default_of_ask(&mut self, i: u32, a: &Ask) -> Option<Pat> {
        let p = self.known_default_of_trait(a.tr, i)?;
        self.ask_of(&Ask { args: vec![(*p).clone()], ..Ask::plain(t::PARAM0, a.tr) }, a)?
            .args
            .pop()
    }
    /// The lifetimes `'a` that `name: 'a + ..` says in the list or `where` at `q`.
    pub(super) fn lives_said(&self, q: u32, name: u32) -> Vec<u32> {
        let g = self.g;
        let (mut q, mut deep, mut mine, mut lives) = (q + 1, 0, false, vec![]);
        if q == 1 {
            return lives;
        }
        while deep >= 0 && !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) {
            match g.tok(q) {
                k::LT => deep += 1,
                k::SHL => deep += 2,
                k::GT => deep -= 1,
                k::SHR => deep -= 2,
                k::COMMA if deep == 0 => mine = false,
                k::COLON if deep == 0 => {
                    mine = g.tok(q - 1) == tok(k::IDENT, name) && !matches!(g.tok(q - 2).kind(), k::PATH | k::AND)
                }
                t if matches!(t.kind(), k::LP | k::LB) => q += t.payload(),
                t if t.kind() == k::LIFE && mine && deep == 0 => lives.push(t.payload()),
                _ => {}
            }
            q += 1;
        }
        lives
    }
    /// The list of `p` for the type that is laid out, which gets its types.
    fn said_here(&mut self, p: &Pat) -> Vec<u32> {
        let mut l = vec![];
        let c = self.slo.rec.as_mut().unwrap();
        put_behind(&mut l, &mut c.tys, p);
        l
    }
    /// Behind the `=` of parameter `i` in the list at `gt`.
    pub(super) fn default_at(&self, gt: u32, i: u32) -> Option<u32> {
        let g = self.g;
        let mut names = vec![];
        g.generics(gt, |_, q| names.push(q));
        let (mut q, mut deep) = (*names.get(i as usize)? + 1, 0);
        if g.tok(q - 2) == kw(s::CONST) {
            return None;
        }
        loop {
            match g.tok(q) {
                k::LT => deep += 1,
                k::SHL => deep += 2,
                k::GT | k::GE => deep -= 1,
                k::SHR | k::SHREQ => deep -= 2,
                k::EOF => return None,
                t if matches!(t.kind(), k::LP | k::LB | k::LC) => q += t.payload(),
                _ => {}
            }
            if deep < 0 || deep == 0 && g.tok(q) == k::COMMA {
                return None;
            }
            q += 1;
            if deep == 0 && matches!(g.tok(q - 1), k::EQ | k::GE | k::SHREQ) {
                return Some(q);
            }
        }
    }
    /// Is it an object, if only one of traits as `Send`, for which `object_of` has none?
    pub(super) fn is_object(&self, t: Ty) -> bool {
        if t == Ty::NONE || mods(t) != 0 {
            return false;
        }
        if t.is_local() {
            matches!(self.lk(t), Lt::Dyn(..))
        } else {
            matches!(self.g.itself(t), Some(Tk::Dyn(..)))
        }
    }
    /// The trait of an object.
    pub(super) fn object_of(&self, t: Ty) -> Option<TraitId> {
        if t == Ty::NONE || mods(t) != 0 {
            return None;
        }
        let d = if t.is_local() {
            let Lt::Dyn(d, ..) = self.lk(t) else { return None };
            d
        } else {
            let Some(Tk::Dyn(d, ..)) = self.g.itself(t) else {
                return None;
            };
            d
        };
        self.g.shape(d).0
    }
    /// Which of its lifetimes the types of the trait outlive, if that is only one: `trait Tr<'a>: 'a`, or one with
    /// `trait Sub<'a>: Tr<'a>`.
    pub(super) fn trait_region(&mut self, tr: TraitId, depth: u32) -> Option<u32> {
        let g = self.g;
        let x = &g.traits[tr];
        let names = own_lifes(g, x.lt);
        let mut l = vec![];
        let mut q = x.tok;
        while x.lt != 0
            && !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF | k::LT | k::LP)
            && g.tok(q) != kw(s::WHERE)
        {
            if g.tok(q).kind() == k::LIFE {
                l.extend(names.iter().position(|n| *n == g.tok(q).payload()).map(|i| i as u32));
            }
            q += 1;
        }
        if depth < 20 {
            for a in self.known_supers(tr).iter() {
                if self.trait_lives(a.tr, 0) == 2 {
                    let i = self.trait_region(a.tr, depth + 1)?;
                    let x = *a.lifes.get(i as usize)?;
                    l.push(x.checked_sub(1).filter(|x| (*x as usize) < names.len())?);
                }
            }
        }
        l.dedup();
        if let [i] = l[..] {
            Some(i)
        } else {
            None
        }
    }
    /// Does the trait, or one that comes with it, say how long its types live? 0: no, 1: for ever, 2: as long as
    /// something else.
    pub(super) fn trait_lives(&mut self, tr: TraitId, depth: u32) -> u8 {
        if let Some(r) = self.known_lives.traits.get(&tr) {
            return *r;
        }
        let g = self.g;
        let x = &g.traits[tr];
        let (mut q, mut deep, mut r) = (x.tok, 0, 0);
        // `trait T: A + 'a where Self: 'b {`
        let mut own = true;
        while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) {
            match g.tok(q) {
                k::LT => deep += 1,
                k::SHL => deep += 2,
                k::GT => deep -= 1,
                k::SHR => deep -= 2,
                t if t == kw(s::WHERE) || t == k::COMMA && deep == 0 => {
                    own = g.tok(q + 1) == kw(s::SELFTY) && g.tok(q + 2) == k::COLON
                }
                t if t.kind() == k::LP => q += t.payload(),
                t if t.kind() == k::LIFE && deep == 0 && own => {
                    r = if t.payload() == s::STATIC || r == 1 { 1 } else { 2 }
                }
                _ => {}
            }
            q += 1;
        }
        if x.state == BoundsAre::Unread {
            crate::decls::trait_bounds(g, tr);
        }
        let x = &g.traits[tr];
        if r != 1 && depth < 20 {
            for b in g.bounds.slice(x.b0, x.ns as usize) {
                if b.tr.is_trait() && b.tr != tr {
                    match self.trait_lives(b.tr.expect_trait(), depth + 1) {
                        0 => {}
                        n => r = if n == 1 || r == 1 { 1 } else { 2 },
                    }
                }
            }
        }
        self.known_lives.traits.insert(tr, r);
        r
    }
    /// The slots of a type of which the text says nothing.
    pub(super) fn unknown(&self, t: Ty, l: &mut Vec<u32>, tys: &mut Vec<Ty>) {
        let t = self.sh(t);
        let o = self.opened(t);
        if o.open {
            if t.is_local() {
                return;
            }
            match self.g.kind(t) {
                Tk::Param(i) => l.push(PARAM | i),
                _ => {
                    l.push(PROJ | tys.len() as u32);
                    tys.push(t);
                }
            }
            l.extend((0..o.n).map(|_| UNKNOWN));
            return;
        }
        l.extend((0..o.n).map(|_| UNKNOWN));
        for t in o.parts {
            self.unknown(t, l, tys);
        }
    }
    /// The type `t` in the slots of an associated type, where the first of `slots` are its lifetimes: these are taken
    /// from there and get numbers behind the lifetimes `own`, to which they are added. So an associated type in `t`
    /// has them already when it is looked up.
    pub(super) fn in_slots(&self, t: Ty, slots: &mut &[u32], own: &[u32]) -> (Pat, Vec<u32>) {
        let mut p = Pat::default();
        self.unknown(t, &mut p.l, &mut p.tys);
        let mut own = own.to_vec();
        for x in p.l.iter_mut().filter(|x| **x == UNKNOWN) {
            own.push(slots.split_off_first().copied().unwrap_or(UNKNOWN));
            *x = own.len() as u32;
        }
        (p, own)
    }
    /// Which impl it is may be up to the bounds here.
    pub(super) fn assume_own(&mut self) {
        if self.env.is_empty() && self.kb.1 != 0 {
            self.assume_all(self.g.bounds.slice(self.kb.0, self.kb.1 as usize));
        }
    }
    /// The associated type `it` for the arguments `a` of its trait, if an impl says it.
    pub(super) fn item_of_impl(&mut self, it: ATyId, a: Ty) -> Option<Ty> {
        let g = self.g;
        let tr = g.trait_of(it);
        self.assume_own();
        let (of, more) = self.item_args(it, a);
        let types: Vec<Ty> = self.g.trargs(tr, &of).iter().map(|t| self.own_items(*t)).collect();
        let (im, mut params) = self.chosen(tr, self.args_of_trait(&types))?;
        params.extend(more);
        let is = g.iitems[(g.timpls[im].items + g.iitem(it.def(), tr)) as usize];
        // One that the impl inherits is written elsewhere.
        (is.is_some()).then(|| self.nz(g.subst(is.ty(), &params)))
    }
    /// The types that a trait is given, `Self` first, as `G::trargs` takes them apart.
    pub(super) fn args_of_trait(&self, types: &[Ty]) -> Ty {
        match types {
            [t] => *t,
            _ => self.g.intern_tuple(types),
        }
    }
    /// What the trait of the associated type `it` is given, and what its own list is, as in `T::Of<U>`: `a` has both.
    pub(super) fn item_args(&self, it: ATyId, a: Ty) -> (Ty, Vec<Ty>) {
        if self.g.atys[it].np == 0 {
            return (a, vec![]);
        }
        let l = self.g.tuple_of(a);
        (l[0], self.g.tuple_of(l[1]).to_vec())
    }
    /// What the associated type `it` is for a trait with these arguments, of which each has a list as in `Pat::l`.
    /// `lent` and `more`: the lifetimes and the types of the item itself.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn by_impl(
        &mut self,
        it: ATyId,
        types: &[Ty],
        lifes: &[u32],
        pats: Vec<Vec<u32>>,
        lent: &[u32],
        more: Vec<(Ty, Vec<u32>)>,
        depth: u32,
    ) -> Option<Vec<u32>> {
        let g = self.g;
        let x = &g.atys[it];
        if depth > ITEMS_DEEP || x.np as usize != more.len() {
            return None;
        }
        let (im, mut params) = self.chosen(x.of.peek().expect_trait(), self.args_of_trait(types))?;
        let head = self.known_head(im)?;
        let mut own = vec![UNKNOWN; head.n as usize];
        let mut parts: Vec<Option<Vec<u32>>> = params.iter().map(|t| (self.entries(*t) == 0).then(Vec::new)).collect();
        for (h, l) in head.args.iter().zip(&pats) {
            let mut at = 0;
            for x in &h.l {
                match slot(*x) {
                    Slot::Region(i) => {
                        if let Some(o) = own.get_mut((i as usize).wrapping_sub(1)) {
                            *o = *l.get(at)?;
                        }
                        at += 1;
                    }
                    Slot::Param(i) => {
                        let n = self.entries(params[i as usize]);
                        parts[i as usize] = Some(l.get(at..at + n)?.to_vec());
                        at += n;
                    }
                    Slot::Proj(_) => return None,
                }
            }
            if at != l.len() {
                return None;
            }
        }
        for (x, y) in head.lifes.iter().zip(lifes) {
            if let Some(o) = own.get_mut((*x as usize).wrapping_sub(1)).filter(|o| **o == UNKNOWN) {
                *o = *y;
            }
        }
        if own.contains(&UNKNOWN) || parts.contains(&None) {
            self.own_by_bounds(im, &mut own, &mut parts, &params, depth);
        }
        // `impl<A, F: Fn() -> A> Tr for W<F>`: only the bound says what `A` is, and one here says that of `F`.
        for (part, t) in parts.iter_mut().zip(&params).filter(|x| x.0.is_none()) {
            let is = self.known_here(*t);
            *part = if self.life_slots(is) == 0 {
                let mut p = Pat::default();
                self.unknown(is, &mut p.l, &mut p.tys);
                Some(p.l).filter(|_| p.tys.is_empty())
            } else {
                self.given_by_own(*t).filter(|l| l.len() == self.entries(is))
            };
        }
        for (t, l) in more {
            params.push(t);
            parts.push(Some(l));
        }
        let Some((_, p)) = head.items.iter().find(|y| y.0 == x.name) else {
            // The impl leaves it to the trait.
            let p = self.known_default_of_item(it).filter(|_| lent.is_empty() && x.np == 0)?;
            let given: Vec<_> = pats.into_iter().map(Some).collect();
            return self.put_types(&p, lifes, &given, types, depth);
        };
        let mut p = p.clone();
        // Those of `type Of<'a>` stand behind those of the impl.
        let of_impl = own.len() as u32;
        own.extend(lent);
        for x in &mut p.l {
            if (1..=lent.len() as u32).contains(&x.wrapping_sub(BOUND)) {
                *x = of_impl + (*x - BOUND);
            }
        }
        self.put_types(&p, &own, &parts, &params, depth)
    }
    /// What `F` gives by the bound `F: Fn(A) -> B` of the impl that is read, if `t` is that.
    fn given_by_own(&mut self, t: Ty) -> Option<Vec<u32>> {
        let g = self.g;
        let Tk::Proj(it, args) = g.kind(t) else {
            return None;
        };
        let tr = g.trait_of(it);
        let im = self.slo.rec.as_ref()?.item.filter(|_| mods(t) == 0 && is_fn_trait(tr))?;
        let who = g.trargs(tr, &args)[0];
        let needs = self.known_needs(g.impl_at(im).id)?;
        let mut asks = needs.asks.iter().filter(|a| a.who == who && is_fn_trait(a.tr));
        let (Some(ask), None) = (asks.next(), asks.next()) else {
            return None;
        };
        let (_, gives) = ask.items.first()?;
        // One of a `for<'a>` depends on what is taken.
        let known = gives.tys.is_empty() && !gives.l.contains(&UNKNOWN);
        let bound = |x: &u32| matches!(slot(*x), Slot::Region(BOUND..)) && *x != STATIC;
        Some(gives.l.clone()).filter(|l| known && !l.iter().any(bound))
    }
    /// The same for the bound `F: Fn(&'a A) -> B`, where `F` is `for<'x> fn(&'x A) -> C<'x>`. What another type gives
    /// is not known here.
    fn own_by_pointer(
        &mut self,
        ask: &Ask,
        own: &mut [u32],
        parts: &mut [Option<Vec<u32>>],
        params: &[Ty],
        depth: u32,
    ) -> Option<()> {
        let g = self.g;
        let i = ask.who.param_row()? as usize;
        let who = *params.get(i)?;
        let Tk::FnPtr(e, _) = g.kind(who) else {
            return None;
        };
        let types: Vec<Ty> = g.tuple_of(e).iter().copied().filter(|t| *t != t::CABI).collect();
        let mut left = &parts.get(i)?.clone()?[..];
        let mut lists = vec![];
        for t in &types {
            let (l, more) = left.split_at_checked(self.entries(*t))?;
            lists.push(l);
            left = more;
        }
        let gives = lists.pop()?;
        if !left.is_empty() || lists.len() != ask.args.len() {
            return None;
        }
        // What those that it binds are here. All that the type itself binds have one number.
        let mut bound: HashMap<u32, u32> = HashMap::default();
        for (p, l) in ask.args.iter().zip(lists) {
            let given = self.put_types(p, own, parts, params, depth + 1)?;
            if given.len() != l.len() {
                return None;
            }
            for (x, y) in l.iter().zip(given).filter(|(x, _)| lay::is_bound(**x)) {
                bound
                    .entry(*x)
                    .and_modify(|z| *z = if *z == y { y } else { UNKNOWN })
                    .or_insert(y);
            }
        }
        let at = |x: &u32| {
            if lay::is_bound(*x) {
                bound.get(x).copied().unwrap_or(UNKNOWN)
            } else {
                *x
            }
        };
        let gives: Vec<u32> = gives.iter().map(at).collect();
        let said = &ask.items.first()?.1;
        if let (true, Some(Slot::Param(i))) = (said.l.len() == 1, said.l.first().map(|x| slot(*x))) {
            let part = parts.get_mut(i as usize).filter(|x| x.is_none())?;
            *part = Some(gives).filter(|l| !l.contains(&UNKNOWN));
        } else if said.l.len() == gives.len() {
            for (x, y) in said.l.iter().zip(gives) {
                if let Slot::Region(x @ 1..BOUND) = slot(*x) {
                    if let Some(o) = own.get_mut(x as usize - 1).filter(|o| **o == UNKNOWN) {
                        *o = y;
                    }
                }
            }
        }
        Some(())
    }
    /// The lifetimes of impl `im` that only its bounds tell: `'x` in `impl<'a, 'x, T: Tr<'a, Item = &'x u8>> Tr<'a> for
    /// W<T>` is that of `T::Item`.
    fn own_by_bounds(
        &mut self,
        im: TImplId,
        own: &mut [u32],
        parts: &mut [Option<Vec<u32>>],
        params: &[Ty],
        depth: u32,
    ) {
        let g = self.g;
        let Some(needs) = self.known_needs(im) else { return };
        for ask in needs.asks.iter().filter(|a| !a.items.is_empty()) {
            if is_fn_trait(ask.tr) {
                self.own_by_pointer(ask, own, parts, params, depth);
                continue;
            }
            let (Slot::Param(i), of) = (slot(ask.who.param_number() | PARAM), &g.traits[ask.tr]) else {
                continue;
            };
            let (Some(who), Some(Some(l))) = (params.get(i as usize), parts.get(i as usize)) else {
                continue;
            };
            let mut types = vec![*who];
            types.extend(ask.types.iter().map(|t| self.nz(g.subst(*t, params))));
            let mut pats = vec![l.clone()];
            for p in &ask.args {
                let Some(l) = self.put_types(p, own, parts, params, depth + 1) else {
                    return;
                };
                pats.push(l);
            }
            let lifes: Vec<u32> = ask
                .lifes
                .iter()
                .map(|x| own.get((*x as usize).wrapping_sub(1)).copied().unwrap_or(UNKNOWN))
                .collect();
            for it in of.t0.run(of.nt) {
                let Some((_, p)) = ask.items.iter().find(|x| x.0 == g.atys[it].name) else {
                    continue;
                };
                let is = self.by_impl(it, &types, &lifes, pats.clone(), &[], vec![], depth + 1);
                // `T: Tr<Item = X>`: that is `X`.
                if let [Slot::Param(i)] = p.l.iter().map(|x| slot(*x)).collect::<Vec<_>>()[..] {
                    if let Some(part) = parts.get_mut(i as usize).filter(|x| x.is_none()) {
                        let n = self.entries(params[i as usize]);
                        *part = is.filter(|l| l.len() == n);
                    }
                    continue;
                }
                let Some(is) = is.filter(|l| l.len() == p.l.len()) else {
                    continue;
                };
                for (x, y) in p.l.iter().zip(is) {
                    if let Slot::Region(x @ 1..BOUND) = slot(*x) {
                        if let Some(o) = own.get_mut(x as usize - 1).filter(|o| **o == UNKNOWN) {
                            *o = y;
                        }
                    }
                }
            }
        }
    }
    /// The list of `p`, a type of an impl, with these lifetimes and types for its own.
    pub(super) fn put_types(
        &mut self,
        p: &Pat,
        own: &[u32],
        parts: &[Option<Vec<u32>>],
        params: &[Ty],
        depth: u32,
    ) -> Option<Vec<u32>> {
        let g = self.g;
        let life = |x: &u32| match slot(*x) {
            Slot::Region(x) if x == STATIC || x >= BOUND => Some(x),
            Slot::Region(x) => own.get(x as usize - 1).copied(),
            _ => None,
        };
        let (mut r, mut at) = (vec![], 0);
        while let Some(x) = p.l.get(at) {
            at += 1;
            match slot(*x) {
                Slot::Region(_) => r.push(life(x)?),
                Slot::Param(i) => r.extend(parts.get(i as usize)?.as_ref()?),
                Slot::Proj(i) => {
                    let Tk::Proj(it, a) = g.kind(p.tys[i as usize]) else {
                        return None;
                    };
                    // Its own lifetimes come first.
                    let n = g.opened(p.tys[i as usize]).n as usize;
                    let lent = p.l.get(at..at + n)?.iter().map(life).collect::<Option<Vec<u32>>>()?;
                    let (lent, around) = lent.split_at((g.own_life_count(it) as usize).min(n));
                    at += n;
                    // `T::Item` of a parameter of the item that is read stays what it is.
                    // Nor is it known what one with types of its own has for those: `type Of<T: Tr> = <T as Tr>::Of`.
                    let mut named = vec![];
                    g.params_in(p.tys[i as usize], &mut named);
                    if named.iter().any(|i| *i as usize >= params.len()) {
                        return None;
                    }
                    let now = guard(|| self.nz(g.subst(p.tys[i as usize], params))).ok()?;
                    let stays = self.life_slots(now) == 0 && self.g.opened(now).open;
                    if stays {
                        let mut q = Pat::default();
                        self.unknown(now, &mut q.l, &mut q.tys);
                        r.extend(self.said_here(&q));
                    }
                    let (a, more) = self.item_args(it, a);
                    let of_trait = g.trargs(g.trait_of(it), &a).to_vec();
                    let n = of_trait.len();
                    if stays {
                        continue;
                    }
                    // Its slots: those of its trait, and those in each type that this is given.
                    let (lifes, mut around) = around.split_at((g.trait_life_count(it) as usize).min(around.len()));
                    let mut lifes = lifes.to_vec();
                    lifes.resize(g.trait_life_count(it) as usize, UNKNOWN);
                    let (mut types, mut pats) = (vec![], vec![]);
                    for t in of_trait.into_iter().chain(more) {
                        let (q, own) = self.in_slots(t, &mut around, own);
                        pats.push(self.put_types(&q, &own, parts, params, depth + 1)?);
                        types.push(self.nz(g.subst(t, params)));
                    }
                    // `<T::S as Us<T>>::Am<'n>`: its own lifetimes, those of the trait, and those in the types.
                    let o = self.g.opened(now);
                    let same = matches!(g.kind(now), Tk::Proj(x, _) if mods(now) == 0 && x == it);
                    if o.open && same {
                        let c = self.slo.rec.as_mut().unwrap();
                        r.push(PROJ | c.tys.len() as u32);
                        c.tys.push(now);
                        let within = pats.iter().flatten().filter(|x| matches!(slot(**x), Slot::Region(_)));
                        let mut l: Vec<u32> = lent.iter().chain(&lifes).chain(within).copied().collect();
                        l.resize(o.n as usize, UNKNOWN);
                        r.extend(l);
                        continue;
                    }
                    let more = types.split_off(n).into_iter().zip(pats.split_off(n)).collect();
                    r.extend(self.by_impl(it, &types, &lifes, pats, lent, more, depth + 1)?);
                }
            }
        }
        Some(r)
    }

    // ------------------------------------------------------------ items
    /// Begins to read lifetimes: those in the lists at `lists` are the item's.
    pub(super) fn start_record(&mut self, lists: &[u32], item: Option<WrittenId>) {
        self.slo = Default::default();
        self.marking = false;
        self.binder(false);
        for q in lists {
            if *q & !GC != 0 {
                self.bind_names(*q & !GC);
            }
        }
        self.slo.rec = Some(Box::new(Record { item, ..Default::default() }));
    }

    /// An error in what is only read for its lifetimes is no answer to a question about them.
    pub(super) fn heard<R>(&mut self, r: Result<R, CompileError>) -> Option<R> {
        r.map_err(|e| {
            // A panic of the compiler itself is no error in what was read.
            if e.is_internal() {
                e.raise();
            }
        })
        .ok()
    }
    /// `read` for an item of the module `m`, perhaps of another crate.
    pub(super) fn read_in<R>(&mut self, m: ModId, f: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let g = self.g;
        crate::image::in_text_of(g, m, || self.read(f))
    }
    /// Reads something elsewhere, with what is known here. `None` if there is an error in it.
    pub(super) fn read<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let mut fx = self.readers.pop().unwrap_or_else(|| Box::new(Fx::new(self.g)));
        std::mem::swap(&mut fx.known_lives, &mut self.known_lives);
        let r = guard(|| f(&mut fx));
        std::mem::swap(&mut fx.known_lives, &mut self.known_lives);
        let r = self.heard(r);
        // One that stopped in the middle is of no more use.
        if r.is_some() {
            (fx.slo, fx.marking, fx.used) = (Default::default(), false, true);
            // What was read may have ended within a `>>`.
            (fx.half, fx.halfo, fx.eqp) = (false, false, NONE);
            self.readers.push(fx);
        }
        r
    }
    /// The type `p` in the text of alias `a`, with the defaults for its parameters from number `given` on.
    pub(super) fn with_defaults(&mut self, a: AliasId, given: u32, p: &Pat) -> Pat {
        let mut defaults = vec![];
        while let Some(x) = self.alias_default(a, given + defaults.len() as u32) {
            // It may name those before it.
            let x = with_params(&x, given, &defaults);
            defaults.push(x);
        }
        with_params(p, given, &defaults)
    }
    /// What stands behind the `=` of parameter `i` of alias `a`, if there is one.
    fn alias_default(&mut self, a: AliasId, i: u32) -> Option<Pat> {
        let x = &self.g.aliases[a];
        let q = if x.gt & !GC == 0 {
            return None;
        } else {
            self.default_at(x.gt, i)?
        };
        self.type_in_alias(a, q)
    }
    /// The impl number `im` of `G::timpls`, as `G::impl_at` counts: by a fn in it, if there is one.
    pub(super) fn impl_of_trait(&self, im: TImplId) -> Option<WrittenId> {
        let g = self.g;
        let x = &g.timpls[im];
        if let Some(f) = g
            .iitems
            .slice(x.items as usize, g.traits[x.tr].nf as usize)
            .iter()
            .find(|f| f.is_some())
        {
            return g.fns[FnId::of(f.def())].imp.get();
        }
        if im < g.base.timpls {
            return (g.all(&g.lib_impls))
                .find(|i| g.lib_impls[*i].for_tok != 0 && g.lib_impls[*i].id == im)
                .map(|i| WrittenId::at(i.bits()));
        }
        g.impls
            .all()
            .iter()
            .position(|x| x.for_tok != 0 && x.id == im)
            .map(|i| g.base.impls.nth(i as u32))
    }
    /// Behind the name of the type `name` in impl `im`.
    pub(super) fn item_type(&self, im: WrittenId, name: u32) -> Option<u32> {
        let g = self.g;
        let x = g.impl_at(im);
        if im >= g.base.impls {
            return g
                .items(x)
                .iter()
                .find(|x| x.0 == name && dk(x.1) == d::ATYPE)
                .map(|x| g.type_at[di(x.1)]);
        }
        let mut q = x.for_tok.max(x.ty_tok);
        while g.tok(q).kind() != k::LC {
            q += 1;
        }
        let end = q + g.tok(q).payload();
        q += 1;
        while q < end {
            let t = g.tok(q);
            if t == kw(s::TYPE) && g.tok(q + 1) == tok(k::IDENT, name) {
                return Some(q + 2);
            }
            q += if matches!(t.kind(), k::LP | k::LB | k::LC | k::NTO) {
                t.payload() + 1
            } else {
                1
            };
        }
        self.item_by_macro(x.id, name)
    }
    /// The same for impl number `im` of the traits of the library where a macro in it writes the type, as in those of
    /// `Pattern`: that stands beside the fns, which are known.
    #[cold]
    fn item_by_macro(&self, im: TImplId, name: u32) -> Option<u32> {
        let g = self.g;
        let x = &g.timpls[im];
        let fns = g.iitems.slice(x.items as usize, g.traits[x.tr].nf as usize);
        let sig = fns
            .iter()
            .filter(|f| f.is_some())
            .map(|f| g.fns[FnId::of(f.def())].sig)
            .find(|q| *q >= crate::X0)?;
        let here = |q: u32| g.tok(q) == kw(s::TYPE) && g.tok(q + 1) == tok(k::IDENT, name);
        // All that this macro wrote: what other macros did is parted from it by the contexts of their tokens.
        let same = |q: &u32| !matches!(g.tok(*q).kind(), 63 | k::EOF);
        let before = (crate::X0..sig).rev().take_while(same).find(|q| here(*q));
        before
            .or_else(|| (sig..NONE).take_while(same).find(|q| here(*q)))
            .map(|q| q + 2)
    }
    /// What `f` finds out where the open types of `p`, and what is said of them, are there already. Those that come are
    /// put to them.
    pub(super) fn with_types<R>(&mut self, p: &mut Pat, f: impl FnOnce(&mut Self) -> R) -> R {
        let c = self.slo.rec.as_mut().unwrap();
        c.tys = std::mem::take(&mut p.tys);
        let r = f(self);
        let c = self.slo.rec.as_mut().unwrap();
        p.tys = std::mem::take(&mut c.tys);
        r
    }
    /// In a trait `Self` is known to be of just that trait.
    pub(super) fn own_trait(&self, tr: TraitId, names: &[(u32, u32)]) -> Ask {
        let x = &self.g.traits[tr];
        let lifes = if x.lt == 0 {
            vec![]
        } else {
            own_lifes(self.g, x.lt)
                .iter()
                .map(|n| names.iter().find(|x| x.0 == *n).map_or(UNKNOWN, |x| x.1))
                .collect()
        };
        let own = |i| {
            let mut p = Pat::default();
            self.unknown(Ty::param(i), &mut p.l, &mut p.tys);
            p
        };
        Ask {
            who: t::PARAM0,
            tr,
            lifes,
            types: vec![],
            args: (1..x.np as u32).map(own).collect(),
            items: vec![],
            sugar: vec![],
            own: vec![],
            said: None,
            of_items: vec![],
        }
    }
    /// The names in the `<..>` at `list` that no bound there or in the `where` names.
    pub(super) fn late_names(&self, list: u32, wh: u32) -> Vec<u32> {
        let g = self.g;
        let (mut own, mut asked) = (vec![], vec![]);
        let mut bound = false;
        if list != 0 {
            for q in list + 1..g.skip_angles(list) {
                match g.tok(q) {
                    t if t.kind() == k::LIFE => {
                        if bound {
                            asked.push(t.payload())
                        } else {
                            own.push(t.payload())
                        }
                    }
                    k::COLON => {
                        bound = true;
                        if g.tok(q - 1).kind() == k::LIFE {
                            asked.push(g.tok(q - 1).payload());
                        }
                    }
                    // Only lifetimes come before the first bound of a type; what is in the bounds of others is asked
                    // for in any case.
                    k::COMMA
                        if g.tok(q + 1).kind() == k::LIFE && matches!(g.tok(q + 2), k::COMMA | k::COLON | k::GT) =>
                    {
                        bound = false
                    }
                    _ => {}
                }
            }
        }
        if wh != 0 {
            let mut q = wh;
            while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) {
                if g.tok(q).kind() == k::LIFE {
                    asked.push(g.tok(q).payload());
                }
                q += 1;
            }
        }
        own.retain(|n| !asked.contains(n));
        own
    }
    /// `t` with those associated types in it replaced of which the impl itself says what they are.
    pub(super) fn own_items(&self, t: Ty) -> Ty {
        self.g
            .with_items(t, &|it, a| Some(self.own_item(self.g.intern(Tk::Proj(it, a)))))
    }
    fn own_item(&self, t: Ty) -> Ty {
        self.slo
            .rec
            .as_ref()
            .and_then(|c| c.items.iter().find(|x| x.0 == t))
            .map_or(t, |x| x.1)
    }
    /// What the bounds of this fn say that the associated type `t` is, or `t`.
    pub(super) fn known_here(&mut self, t: Ty) -> Ty {
        let u = self.known_in_scope(t);
        let bounds = self.g.bounds.slice(self.kb.0, self.kb.1 as usize);
        if u != t && !u.is_local() || !self.env.is_empty() || bounds.iter().all(|b| b.tr.is_trait()) {
            return u;
        }
        // The bounds of the fn are not in `env` when only its signature is read. Mostly they are not needed, but in
        // `impl<T, I: Get<Of = T>> IndexMut<u8> for W<I>` only they tell which `T` its `Index` has.
        let u = guard(|| {
            self.assume_all(bounds);
            self.known_in_scope(t)
        });
        self.cut_env(0);
        u.unwrap_or(t)
    }
    /// `t` as it is known here, or as it stands if that takes a bound that is not in force here.
    pub(super) fn nz_or(&mut self, t: Ty) -> Ty {
        let deep = self.projd;
        guard(|| self.nz(t)).unwrap_or_else(|_| {
            self.projd = deep;
            t
        })
    }
    fn known_in_scope(&mut self, t: Ty) -> Ty {
        let deep = self.projd;
        // Outside of bodies it would be left as it stands.
        let (inbody, waiting) = (std::mem::replace(&mut self.inbody, true), self.pending.len());
        // Mostly its bound is one of another fn, and cannot be proved here: that is no error, which would cost much
        // to throw and to catch.
        let missed = std::mem::replace(&mut self.missed, 1);
        let u = guard(|| self.nz(t))
            .ok()
            .filter(|_| self.missed == 1)
            .map_or(t, |u| self.norm(u, false));
        (self.inbody, self.missed, self.projd) = (inbody, missed, deep);
        self.pending.truncate(waiting);
        u
    }
    /// How long the list of a `Pat` is for this type.
    pub(super) fn entries(&self, t: Ty) -> usize {
        let o = self.opened(self.own_item(t));
        if o.open {
            1 + o.n as usize
        } else {
            o.n as usize + o.parts.iter().map(|t| self.entries(*t)).sum::<usize>()
        }
    }
    /// The lifetimes in the impl number `im` of `G::timpls`.
    pub(super) fn known_head(&mut self, im: TImplId) -> Option<Rc<Head>> {
        Some(self.known_needs(im)?.head.clone())
    }
    /// The impl of `tr` for `args`, and what its parameters are.
    pub(super) fn chosen(&mut self, tr: TraitId, args: Ty) -> Option<(TImplId, Vec<Ty>)> {
        let g = self.g;
        // These have no impl to choose, and `select` would keep it as the answer for all that there is none.
        if g.is_auto(tr) {
            return None;
        }
        let known = match guard(|| g.select(tr, args, 0)) {
            // More than one impl may do where the bounds here decide.
            Err(_) if g.hasp(args) => None,
            x => self.heard(x)?,
        };
        if let Some(x) = known {
            return Some((x.im, g.tuple_of(x.iargs).to_vec()));
        }
        // One may ask for what only the bounds here say, as `T: Eq`; and what an `impl Trait` gives is known only here.
        if self.fuel == 0 {
            self.fuel = super::FUEL;
        }
        let r = guard(|| self.impl_for(tr.into(), args));
        self.heard(r)?
    }
    /// What the bound `a` says of the trait `tr`, which its own trait or one above that asks for.
    pub(super) fn above(&mut self, a: &Ask, tr: TraitId, depth: u32) -> Option<Ask> {
        self.above_with(a, tr, None, depth)
    }
    /// The same with these types, if some are given: of `trait Num: Mul<Self> + for<'a> Mul<&'a Self>` it is one.
    pub(super) fn above_with(&mut self, a: &Ask, tr: TraitId, types: Option<&[Ty]>, depth: u32) -> Option<Ask> {
        if depth > 8 {
            return None;
        }
        for sup in self.known_supers(a.tr).iter() {
            let Some(sup) = self.ask_of(sup, a) else { continue };
            if sup.tr == tr && types.is_none_or(|l| given_these(self.g, &sup, l)) {
                return Some(sup);
            }
            if let Some(r) = self.above_with(&sup, tr, types, depth + 1) {
                return Some(r);
            }
        }
        None
    }
    /// The bound `sup` of a trait, for a type that has this trait as `a` says.
    pub(super) fn ask_of(&self, sup: &Ask, a: &Ask) -> Option<Ask> {
        // `F: Fn(A)` has a list of its own kind.
        if a.types.len() as u32 + 1 != self.g.traits[a.tr].np {
            return None;
        }
        let types: Vec<Ty> = std::iter::once(a.who).chain(a.types.iter().copied()).collect();
        // Those that are any in `sup` come behind those that are any in `a`, as in `T: for<'a> Sub<'a>` with
        // `trait Sub<'a>: for<'b> Tr<'a, 'b>`.
        let any = |x: &u32| matches!(slot(*x), Slot::Region(x) if x > BOUND && x != UNKNOWN);
        let there = a.lifes.iter().chain(a.args.iter().flat_map(|p| &p.l)).filter(|x| any(x)).max();
        let shift = there.map_or(0, |x| *x - BOUND);
        let life = |x: u32| {
            if any(&x) {
                Some(x + shift)
            } else if x == STATIC || x >= BOUND {
                Some(x)
            } else {
                a.lifes.get(x as usize - 1).copied()
            }
        };
        let pat = |p: &Pat| {
            let (mut r, mut at) = (Pat::default(), 0);
            while let Some(x) = p.l.get(at) {
                at += 1;
                match slot(*x) {
                    Slot::Region(x) => r.l.push(life(x)?),
                    Slot::Param(0) => {
                        let at = r.l.len();
                        self.unknown(a.who, &mut r.l, &mut r.tys);
                        // The lifetimes in `who`.
                        let mut open: Vec<&mut u32> = r.l[at..].iter_mut().filter(|x| **x == UNKNOWN).collect();
                        if open.len() == a.own.len() {
                            open.iter_mut().zip(&a.own).for_each(|(x, y)| **x = *y);
                        }
                    }
                    Slot::Param(i) => {
                        let q = a.args.get(i as usize - 1)?;
                        let n = r.tys.len() as u32;
                        r.l.extend(q.l.iter().map(|x| {
                            if let Slot::Proj(i) = slot(*x) {
                                PROJ | (i + n)
                            } else {
                                *x
                            }
                        }));
                        r.tys.extend(&q.tys);
                    }
                    Slot::Proj(i) => {
                        let was = p.tys[i as usize];
                        let is = self.g.subst(was, &types);
                        let n = self.g.opened(was).n as usize;
                        r.l.push(PROJ | r.tys.len() as u32);
                        r.tys.push(is);
                        for x in p.l.get(at..at + n)? {
                            r.l.push(life(*x)?);
                        }
                        at += n;
                        // `Self::Item` for a `Self` that has lifetimes has these, too.
                        let more = (self.g.opened(is).n as usize).saturating_sub(n);
                        r.l.extend(std::iter::repeat_n(UNKNOWN, more));
                    }
                }
            }
            Some(r)
        };
        Some(Ask {
            said: None,
            of_items: vec![],
            who: self.g.subst(sup.who, &types),
            tr: sup.tr,
            lifes: sup.lifes.iter().map(|x| life(*x)).collect::<Option<_>>()?,
            types: sup.types.iter().map(|t| self.g.subst(*t, &types)).collect(),
            args: sup.args.iter().map(pat).collect::<Option<_>>()?,
            items: sup.items.iter().map(|x| Some((x.0, pat(&x.1)?))).collect::<Option<_>>()?,
            sugar: sup.sugar.iter().map(|t| self.g.subst(*t, &types)).collect(),
            own: a.own.clone(),
        })
    }
    /// The same for one that has no text, as `derive` makes it: each lifetime of its type is one of its own, and what
    /// the trait is given is that type.
    pub(super) fn head_of(&mut self, im: TImplId) -> Head {
        let x = &self.g.timpls[im];
        let types = self.g.trargs(x.tr, &x.args).to_vec();
        let mut r = Head { n: 1, ..Default::default() };
        for t in &types {
            if *t == types[0] && !r.args.is_empty() {
                r.args.push(r.args[0].clone());
                continue;
            }
            let mut p = Pat::default();
            self.unknown(*t, &mut p.l, &mut p.tys);
            for y in p.l.iter_mut().filter(|y| **y == UNKNOWN) {
                *y = r.n;
                r.n += 1;
            }
            r.args.push(p);
        }
        r
    }
    /// The same for `T::Item` in `T::Item: Other`.
    pub(super) fn fill_whole(&mut self, whole: &mut [Ask], asks: &[Ask]) {
        for a in whole.iter_mut().filter(|a| a.own.contains(&UNKNOWN)) {
            let mut p = Pat::default();
            self.unknown(a.who, &mut p.l, &mut p.tys);
            let at: Vec<usize> = (0..p.l.len()).filter(|i| matches!(slot(p.l[*i]), Slot::Region(_))).collect();
            if at.len() == a.own.len() {
                at.iter().zip(&a.own).for_each(|(i, x)| p.l[*i] = *x);
                self.fill_by_bounds(&mut p, asks);
                a.own = at.iter().map(|i| p.l[*i]).collect();
            }
        }
    }
    /// What `T::Item` in `p` does not name, see `fill_around`, is what the bound `T: Tr<'a, X>` among `asks` says.
    pub(super) fn fill_by_bounds(&mut self, p: &mut Pat, asks: &[Ask]) {
        let g = self.g;
        for i in 0..p.l.len() {
            let Slot::Proj(j) = slot(p.l[i]) else { continue };
            let Tk::Proj(it, a) = g.kind(p.tys[j as usize]) else {
                continue;
            };
            let from = i + 1 + g.own_life_count(it) as usize;
            let to = i + 1 + g.opened(p.tys[j as usize]).n as usize;
            if !p.l.get(from..to).is_some_and(|l| l.contains(&UNKNOWN)) {
                continue;
            }
            let (tr, of) = (g.trait_of(it), self.item_args(it, a).0);
            let of = g.trargs(tr, &of).to_vec();
            let same = |x: &&Ask| x.who == of[0] && x.tr == tr && given_these(g, x, &of[1..]);
            let ask = asks.iter().find(same).cloned().or_else(|| {
                let mut below = asks.iter().filter(|x| x.who == of[0]);
                below.find_map(|x| self.above_with(x, tr, Some(&of[1..]), 0))
            });
            let ask = ask.or_else(|| self.declared_among(asks, of[0]).iter().find(same).cloned());
            // Those of the trait, then those in its types: `<<T as Tr<'a>>::Of as Up>::Item` has an `'a` in the first
            // one.
            let mut said = match &ask {
                Some(ask) if ask.lifes.len() == g.trait_life_count(it) as usize => ask.lifes.clone(),
                _ => vec![UNKNOWN; g.trait_life_count(it) as usize],
            };
            let captured = g.captured_in(it, a) != 0;
            for (i, t) in of.iter().enumerate().filter(|_| captured) {
                match ask.as_ref().filter(|_| i != 0).and_then(|a| a.args.get(i - 1)) {
                    Some(q) => said.extend(regions_of(q)),
                    None => {
                        let mut q = Pat::default();
                        self.unknown(*t, &mut q.l, &mut q.tys);
                        self.fill_by_bounds(&mut q, asks);
                        said.extend(regions_of(&q));
                    }
                }
            }
            if said.len() != to - from {
                continue;
            }
            for (x, y) in p.l[from..to].iter_mut().zip(said) {
                if *x == UNKNOWN && (y < BOUND || y == STATIC) {
                    *x = y;
                }
            }
        }
    }
    /// What the trait of the associated type `t` declares of it, as `type Mt: Im<'s, Self::To>`, by the bound among
    /// `asks` that says of which trait it is.
    pub(super) fn declared_among(&mut self, asks: &[Ask], t: Ty) -> Vec<Ask> {
        let g = self.g;
        let (0, Tk::Proj(it, args)) = (mods(t), g.kind(t)) else {
            return vec![];
        };
        if g.atys[it].np != 0 || g.is_hidden(it) {
            return vec![];
        }
        let tr = g.trait_of(it);
        let who = g.trargs(tr, &args)[0];
        let has = asks.iter().filter(|a| a.who == who).find_map(|a| {
            if a.tr == tr {
                Some(a.clone())
            } else {
                self.above(a, tr, 0)
            }
        });
        // `<T::Out as Bo<'p>>::Any` where only the trait of `T` says that `Out` is a `Bo<'p>`.
        let has = has.or_else(|| self.declared_among(asks, who).into_iter().find(|a| a.tr == tr));
        // A plain `T: Tr` is not among them. But it holds, as there is the item, and says no more of lifetimes.
        let has = has.or_else(|| {
            let types = &g.trargs(tr, &args)[1..];
            if g.traits[tr].lt != 0 || types.iter().any(|t| self.life_slots(*t) != 0) {
                return None;
            }
            let mut a = Ask::plain(who, tr);
            a.types = types.to_vec();
            for t in types {
                let mut p = Pat::default();
                self.unknown(*t, &mut p.l, &mut p.tys);
                a.args.push(p);
            }
            Some(a)
        });
        let (Some(has), Some(said)) = (has, self.known_item(it)) else {
            return vec![];
        };
        said.iter().filter_map(|a| self.ask_of(a, &has)).collect()
    }
}
/// Where the type `impl A + B` at `q` ends.
pub(super) fn impl_end(g: &G, mut q: u32) -> (u32, bool) {
    q += 1;
    let mut deep = 0;
    loop {
        match g.tok(q) {
            k::LT => deep += 1,
            k::SHL => deep += 2,
            k::GT if deep > 0 => deep -= 1,
            k::SHR if deep > 1 => deep -= 2,
            // The first `>` ends its own list, the other one that around it: `impl IntoIterator<Item = impl Into<u8>>`.
            k::SHR if deep == 1 => return (q, true),
            t if matches!(t.kind(), k::LP | k::LB) || deep > 0 && t.kind() == k::LC => q += t.payload(),
            t if matches!(t.kind(), k::RP | k::RB | k::LC | k::SEMI | k::EOF)
                || matches!(t, k::GT | k::SHR | k::GE | k::SHREQ)
                || t == kw(s::WHERE) =>
            {
                return (q, false)
            }
            k::COMMA | k::EQ if deep == 0 => return (q, false),
            _ => {}
        }
        q += 1;
    }
}
/// The lifetimes that the list at `q` begins with.
pub(super) fn own_lifes(g: &G, q: u32) -> Vec<u32> {
    let (mut l, mut q, mut head) = (vec![], q + 1, true);
    loop {
        match g.tok(q) {
            k::COMMA => head = true,
            k::HASH if head => {
                q = g.generic_attrs(q);
                continue;
            }
            t if t.kind() == k::LIFE => {
                if std::mem::take(&mut head) {
                    l.push(t.payload());
                }
            }
            k::COLON | k::PLUS => {}
            _ => return l,
        }
        q += 1;
    }
}
/// The `<..>` before the parameters at `sig`, if there is one: it may have lifetimes only.
pub fn own_list(g: &G, sig: u32) -> u32 {
    if !matches!(g.tok(sig - 1), k::GT | k::SHR) {
        return 0;
    }
    let (mut q, mut d) = (sig, 0);
    loop {
        q -= 1;
        match g.tok(q).kind() {
            // `Item<'a>=&'a T`
            k::GT | k::GE => d += 1,
            k::SHR | k::SHREQ => d += 2,
            k::LT => d -= 1,
            k::SHL => d -= 2,
            _ => {}
        }
        if d <= 0 {
            return q;
        }
    }
}
/// Is the trait of the bound given these types? `ask` has a `()` where the trait asks for a constant.
fn given_these(g: &G, a: &Ask, types: &[Ty]) -> bool {
    let differs = |i: usize| a.types.get(i).zip(types.get(i)).is_some_and(|(x, y)| x != y);
    let mut left: Vec<usize> = (0..types.len()).filter(|i| differs(*i)).collect();
    if left.iter().all(|i| a.types[*i] == t::UNIT) && !left.is_empty() {
        let (gt, mut i) = (g.traits[a.tr].gt, 0);
        g.generics(gt, |_, q| {
            left.retain(|x| *x != i || g.tok(q - 1) != kw(s::CONST));
            i += 1;
        });
    }
    left.is_empty()
}
/// The slots that `p` has in the item whose parameters it names: those have none there.
fn regions_of(p: &Pat) -> Vec<u32> {
    p.l.iter()
        .filter_map(|x| if let Slot::Region(x) = slot(*x) { Some(x) } else { None })
        .collect()
}
