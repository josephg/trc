//! Lifetimes that the text of signatures, fields and impls names, as lists beside the types: one entry for each slot of
//! the type (see slots.rs), in the same order. A type itself knows nothing of its lifetimes.
//!  The reader of types does the work (`Fx::ty_unsized`); while `Slots::rec` is set, it says what stands in each slot.
//! What cannot be followed is `UNKNOWN`, never a guess: the checks take that for a lifetime of which nothing is wanted.
use super::{slots::*, *};
use crate::lex::Token;
use std::rc::Rc;

/// What a slot holds: `'static`; from 1 on the lifetimes of the item, in the order in which they turn up; one that a
/// type around the slot binds; or it is not known.
pub const STATIC: u32 = 0;
pub const BOUND: u32 = 1 << 30;
pub const UNKNOWN: u32 = NONE;
/// Beside the shorter one in `Sig::outlives`: perhaps it is so. It may be taken for granted, but not asked for.
pub const PERHAPS: u32 = 1 << 29;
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
    /// Each associated type in it that stays: where its slots begin, behind that place, and which type it is.
    fn items(&self) -> impl Iterator<Item = (&Pat, usize, u32)> {
        self.l.iter().enumerate().filter_map(move |(i, x)| match slot(*x) {
            Slot::Proj(j) => Some((self, i, j)),
            _ => None,
        })
    }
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

/// The signature of a fn.
#[derive(Clone, Default, Debug)]
pub struct Sig {
    /// What `'_` means in the result, if one does.
    pub left_out: Option<Input>,
    pub params: Vec<Pat>,
    pub ret: Pat,
    /// The type that the impl around it is for.
    pub me: Option<Pat>,
    /// Of a fn of an impl: the trait in its header, with lifetimes and types.
    pub of_impl: Option<Ask>,
    /// How many lifetimes it has, `'static` included, and their names.
    pub n: u32,
    pub names: Vec<(u32, u32)>,
    /// Which of them a caller cannot name: those that are left out, and those of the fn in the types of parameters that
    /// nothing is asked of.
    pub late: Vec<bool>,
    /// `'a: 'b`, also those that the types of the parameters imply (`UNKNOWN`: it may outlive any), and `T: 'a`, where
    /// `NONE` stands for types that are not known.
    pub outlives: Vec<(u32, u32)>,
    pub types: Vec<(Ty, u32)>,
    pub asks: Vec<Ask>,
    /// Those on types that have lifetimes themselves.
    pub whole: Vec<Ask>,
    /// Of an `async fn`: what it says it gives. `ret` is the future.
    pub out: Option<Pat>,
    /// Of the `impl Trait` in its result.
    pub hides: Option<Hides>,
    /// `T::Item<'a>: 'b`: the type, its lifetimes, and `'b`.
    pub lasting: Vec<(Ty, Vec<u32>, u32)>,
}
/// What the text says of an `impl Trait` in a result: which lifetimes the type that it hides may have, and which that
/// has to outlive.
#[derive(Clone, Default, Debug)]
pub struct Hides {
    /// All of the fn: since 2024, and in traits.
    pub all: bool,
    pub may: Vec<u32>,
    pub outlives: Vec<u32>,
    /// Does each one say `use<..>`?
    pub uses: bool,
}
/// Stands for an `impl Trait` in its own bounds, see `Fx::asks_at`: a parameter that no item has.
pub(super) const ITSELF: Ty = Ty::param(60);
/// The same for one within the bounds of another.
pub(super) const WITHIN: Ty = Ty::param(61);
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
    /// Does it name neither a parameter nor a lifetime of the item, as `dyn Tr + 'static: Tr`? Then an impl goes first.
    pub(super) fn names_nothing(&self, g: &G) -> bool {
        let of_none = |x: &u32| matches!(slot(*x), Slot::Region(x) if x == STATIC || x > BOUND && x != UNKNOWN);
        !g.hasp(self.who)
            && !self.types.iter().any(|t| g.hasp(*t))
            && self
                .own
                .iter()
                .chain(&self.lifes)
                .chain(self.args.iter().flat_map(|p| &p.l))
                .all(of_none)
    }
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
/// The fields of a struct, or of all variants of an enum, one after the other.
#[derive(Clone, Default, Debug)]
pub struct Fields {
    pub l: Vec<Pat>,
    /// Where the type of each is.
    pub at: Vec<u32>,
    /// How many lifetimes it has, as in `Sig`, and what it says of them and of its parameters itself.
    pub n: u32,
    pub said: Vec<(u32, u32)>,
    pub said_types: Vec<(Ty, u32)>,
    /// What the associated types in them are, see `Record::items`.
    pub items: Vec<(Ty, Ty)>,
    /// As in `Sig`.
    pub outlives: Vec<(u32, u32)>,
    pub types: Vec<(Ty, u32)>,
    /// What the struct or enum asks of traits, as a fn does: `asks` and `whole`.
    pub sig: Rc<Sig>,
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
    /// As in `Sig`.
    pub whole: Vec<Ask>,
    pub outlives: Vec<(u32, u32)>,
    pub types: Vec<(Ty, u32)>,
}

/// The bounds on parameters and those on whole types with lifetimes, as `asks` and `whole` of `Sig`.
pub(super) fn all_asks<'a>(asks: &'a [Ask], whole: &'a [Ask]) -> std::borrow::Cow<'a, [Ask]> {
    if whole.is_empty() {
        asks.into()
    } else {
        [asks, whole].concat().into()
    }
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
    pub(super) item: Option<usize>,
    /// Associated types of the impl itself, which stay as they are in signatures with type parameters, and what they
    /// are.
    pub(super) items: Vec<(Ty, Ty)>,
}

type HashMap<K, V> = std::collections::HashMap<K, V, crate::glob::Bh>;
#[derive(Default)]
pub struct Known {
    /// See `named_by_bounds`: of the fn, and the answer.
    pub named: Option<(Option<FnId>, (bool, bool))>,
    /// Per `impl Trait`: see `known_hidden`.
    pub hidden: HashMap<ATyId, Rc<Vec<Pat>>>,
    /// Per associated type: see `known_item`.
    pub items: HashMap<ATyId, Option<Rc<Vec<Ask>>>>,
    /// Per trait: see `trait_laid`.
    pub traits_laid: HashMap<TraitId, Rc<lay::TraitLaid>>,
    /// See `Fx::heard`.
    pub unread: Vec<(&'static std::panic::Location<'static>, String)>,
    /// Is one of these an error in the text?
    pub misread: bool,
    /// What the fields of a struct ask is added to its bounds, but not what an object asks in them.
    pub in_fields: bool,
    /// See `dropck.rs`: per type, and per struct or enum.
    pub drops: HashMap<Ty, Option<Rc<[bool]>>>,
    /// Per type: does its drop use what closures in it have captured?
    pub inner_drops: HashMap<Ty, bool>,
    pub reach: HashMap<(AdtId, bool), Rc<(Vec<u8>, Vec<u8>)>>,
    /// See `calm.rs`: per type, and per fn.
    pub about: std::cell::RefCell<crate::util::Pages<u32>>,
    pub calm: HashMap<FnId, bool>,
    pub consts: HashMap<ConstId, Option<Rc<Sig>>>,
    /// Per fn: 1 if `Fx::asks_little`, 2 if not.
    pub little: crate::util::Pages<u8>,
    /// Per fn: `Maker::asks_ever`.
    pub ever: HashMap<FnId, bool>,
    /// See `loans.rs`: per fn which of its parameters are pointers with a lifetime that stands nowhere else.
    pub apart: HashMap<FnId, u64>,
    /// Per impl: is there a `'static` in its header?
    pub forever: HashMap<u32, bool>,
    sigs: HashMap<FnId, Option<Rc<Sig>>>,

    fields: HashMap<AdtId, Option<Rc<Fields>>>,
    pub(super) aliases: HashMap<AliasId, Option<Rc<(Pat, Vec<(u32, u32)>)>>>,
    pub(super) alias_trees: HashMap<AliasId, Option<Rc<lay::AliasTree>>>,
    pub(super) laid: HashMap<TImplId, Option<Rc<Needs>>>,
    pub(super) sig_trees: HashMap<FnId, Option<Rc<lay::SigTrees>>>,
    pub(super) laid_headers: HashMap<usize, Option<Rc<lay::HeaderLaid>>>,
    pub(super) header_trees: HashMap<usize, Option<Rc<lay::HeaderTrees>>>,
    /// The same of a trait.
    pub(super) defaults_of_traits: HashMap<(TraitId, u32), Option<Rc<Pat>>>,
    pub vars: HashMap<AdtId, Rc<(Vec<u8>, Vec<u8>)>>,
    traits: HashMap<TraitId, u8>,
    /// Per fn: `Fx::asks_any`; 0: not looked at, 1: no, 2: yes.
    pub ranks: std::collections::HashMap<FnId, bool, crate::ids::Bh>,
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
    /// Does the trait of `it` say that this is `'static`, itself or by a trait that asks for it?
    pub(super) fn item_lives_for_ever(&mut self, it: ATyId) -> bool {
        let g = self.g;
        let x = &g.atys[it];
        let (mut q, mut deep) = (x.tok, 0);
        while !matches!(g.tok(q).kind(), k::SEMI | k::EOF | k::RC | k::EQ) && g.tok(q) != kw(s::WHERE) {
            match g.tok(q) {
                k::LT => deep += 1,
                k::SHL => deep += 2,
                k::GT => deep -= 1,
                k::SHR => deep -= 2,
                t if matches!(t.kind(), k::LP | k::LB) => q += t.payload(),
                t if deep == 0 && t.kind() == k::LIFE && t.payload() == s::STATIC => return true,
                _ => {}
            }
            q += 1;
        }
        g.bounds
            .slice(x.b0 as usize, x.nb as usize)
            .iter()
            .any(|b| b.tr.is_trait() && self.trait_lives(b.tr.expect_trait(), 0) == 1)
    }
    /// Does the trait say of its associated type `it` how long that lives? Then no more is asked.
    pub(super) fn item_lives(&mut self, it: ATyId) -> bool {
        let g = self.g;
        let x = &g.atys[it];
        let mut q = x.tok;
        while !matches!(g.tok(q).kind(), k::SEMI | k::EOF | k::RC) {
            if g.tok(q).kind() == k::LIFE {
                return true;
            }
            q += 1;
        }
        g.bounds
            .slice(x.b0 as usize, x.nb as usize)
            .iter()
            .any(|b| b.tr.is_trait() && self.trait_lives(b.tr.expect_trait(), 0) != 0)
    }
    /// Does the `impl Trait` numbered `it` say how long it lives: `impl Tr + 'a`?
    pub(super) fn opaque_lives(&self, it: ATyId) -> bool {
        self.opaque_bounds(it) != 0
    }
    /// Is one of its traits only for types that live for ever, as `Any` is?
    pub(super) fn opaque_for_ever(&mut self, it: ATyId) -> bool {
        let g = self.g;
        let x = &g.atys[it];
        let mut bounds = g.bounds.slice(x.b0 as usize, x.nb as usize).iter();
        bounds.any(|b| b.tr.is_trait() && self.trait_lives(b.tr.expect_trait(), 0) == 1)
    }
    /// How many lifetimes it says that of.
    pub(super) fn opaque_bounds(&self, it: ATyId) -> usize {
        let start = self.g.atys[it].tok;
        (start + 1..impl_end(self.g, start).0)
            .filter(|q| self.g.tok(*q).kind() == k::LIFE && (*q == start + 1 || self.g.tok(*q - 1) == k::PLUS))
            .count()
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
        if let Some(r) = self.tl.known.traits.get(&tr) {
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
            for b in g.bounds.slice(x.b0 as usize, x.ns as usize) {
                if b.tr.is_trait() && b.tr != tr {
                    match self.trait_lives(b.tr.expect_trait(), depth + 1) {
                        0 => {}
                        n => r = if n == 1 || r == 1 { 1 } else { 2 },
                    }
                }
            }
        }
        self.tl.known.traits.insert(tr, r);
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
            self.assume_all(self.g.bounds.slice(self.kb.0 as usize, self.kb.1 as usize));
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
        let (im, mut params) = self.chosen(x.of.expect_trait(), self.args_of_trait(types))?;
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
    pub(super) fn start_record(&mut self, lists: &[u32], item: Option<usize>) {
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
    /// Where names at `q` in the body are looked up: a block may have items of its own.
    pub(super) fn module_at(&self, q: u32) -> u32 {
        let around = |m: &&(u32, u32, u32)| (m.0..m.1).contains(&q);
        self.tl
            .written
            .iter()
            .rev()
            .find(around)
            .or_else(|| self.tl.mods.iter().find(around))
            .map_or(self.module, |m| m.2)
    }
    pub(super) fn end_record(&mut self) -> Vec<(u32, u32)> {
        let names = std::mem::take(&mut self.slo.binders[0].names);
        self.marking = false;
        self.slo = Default::default();
        names
    }

    /// An error in what is only read for its lifetimes is no answer to a question about them: it is told with the next
    /// body that is checked.
    #[track_caller]
    pub(super) fn heard<R>(&mut self, r: Result<R, CompileError>) -> Option<R> {
        let by = std::panic::Location::caller();
        r.map_err(|e| {
            // A panic of the compiler itself is no error in what was read.
            if e.is_internal() {
                e.raise();
            }
            let at = self.g.srcpos(e.tok);
            self.tl.known.misread = true;
            self.tl.known.unread.push((
                by,
                format!("{} ({}:{})", e.msg, self.g.cut(at).map_or("", |c| c.file.path), self.g.place(at).0),
            ))
        })
        .ok()
    }
    #[cold]
    #[track_caller]
    pub(super) fn unknown_fields(&mut self, t: Ty) {
        let m = format!("the lifetimes of a field of type `{}` are not known", self.tn(t));
        self.tl.known.unread.push((std::panic::Location::caller(), m));
    }
    /// What the text of the `impl Trait` numbered `it`, in the result of a fn with this signature, says of the types in
    /// `G::item_types`.
    pub(super) fn known_hidden(&mut self, it: ATyId, sig: &Sig) -> Rc<Vec<Pat>> {
        if let Some(x) = self.tl.known.hidden.get(&it) {
            return x.clone();
        }
        let g = self.g;

        let mut asks = g.fn_that_hides(it).map_or(vec![], |f| self.asks_at(it, f, sig));
        asks.retain(|a| a.who == ITSELF);
        let r: Rc<Vec<Pat>> = Rc::new(
            g.item_types(it)
                .map(|(item, t)| {
                    // Perhaps a trait above says it: `impl Lines<&D>` with `trait Lines<I>: Iterator<Item = I>`.
                    let said = asks.iter().find_map(|a| self.item_above(a, g.atys[item].name, 0));
                    said.unwrap_or_else(|| {
                        let mut p = Pat::default();
                        self.unknown(t, &mut p.l, &mut p.tys);
                        p
                    })
                })
                .collect(),
        );
        self.tl.known.hidden.insert(it, r.clone());
        r
    }
    /// The names that the signature of `fun` may use.
    pub(super) fn enter_fn(&mut self, fun: &Func) {
        self.reset();
        (self.p, self.module, self.self_ty) = (fun.sig, fun.module, fun.self_ty);
        let tr = fun.of_trait().is_some();
        if fun.igt | fun.gt != 0 || tr {
            self.generics(fun.igt, fun.gt, tr);
        }
        if fun.igt | fun.gt != 0 || !fun.home.is_own() {
            self.scope_item(fun.home);
            (self.kb, self.pl) = ((fun.b0, fun.nb as u32), fun.gt);
        }
        self.wh = fun.sig;
    }
    /// `read` for an item of the module `m`, perhaps of another crate.
    pub(super) fn read_in<R>(&mut self, m: u32, f: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let g = self.g;
        crate::image::in_text_of(g, m, || self.read(f))
    }
    /// Reads something elsewhere, with what is known here. `None` if there is an error in it.
    pub(super) fn read<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let mut fx = self.readers.pop().unwrap_or_else(|| Box::new(Fx::new(self.g)));
        std::mem::swap(&mut fx.tl.known, &mut self.tl.known);
        let r = guard(|| f(&mut fx));
        std::mem::swap(&mut fx.tl.known, &mut self.tl.known);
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
        let x = self.g.aliases[a];
        let q = if x.gt & !GC == 0 {
            return None;
        } else {
            self.default_at(x.gt, i)?
        };
        self.type_in_alias(a, q)
    }
    /// The impl number `im` of `G::timpls`, as `G::impl_at` counts: by a fn in it, if there is one.
    pub(super) fn impl_of_trait(&self, im: TImplId) -> Option<usize> {
        let g = self.g;
        let x = &g.timpls[im];
        if let Some(f) = g
            .iitems
            .slice(x.items as usize, g.traits[x.tr].nf as usize)
            .iter()
            .find(|f| f.is_some())
        {
            return (g.fns[FnId::of(f.def())].imp as usize).checked_sub(1);
        }
        if im < g.base.timpls {
            return g.all(&g.lib_impls).find(|i| {
                let x = &g.lib_impls[*i];
                x.for_tok != 0 && x.id == im
            });
        }
        g.impls
            .slice(0, g.impls.len())
            .iter()
            .position(|x| x.for_tok != 0 && x.id == im)
            .map(|i| i + g.base.impls as usize)
    }
    /// Behind the name of the type `name` in impl `im`.
    pub(super) fn item_type(&self, im: usize, name: u32) -> Option<u32> {
        let g = self.g;
        let x = g.impl_at(im);
        if im >= g.base.impls as usize {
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
    /// Is there a text that says what the lifetimes of fn `f` are? Without one it has no signature, and needs none;
    /// with one but no signature nobody knows.
    pub(super) fn has_text(&self, f: FnId) -> bool {
        let fun = &self.g.fns[f];
        fun.sig != 0 && !fun.derived()
    }
    /// The lifetimes in the signature of fn `f`, or `None` if they cannot be read.
    pub(super) fn known_sig(&mut self, f: FnId) -> Option<Rc<Sig>> {
        if let Some(x) = self.tl.known.sigs.get(&f) {
            return x.clone();
        }
        let fun = &self.g.fns[f];
        let r = if fun.constructs().is_some() {
            self.ctor_sig(f)
        } else if fun.sig == 0 || fun.derived() {
            None
        } else {
            self.known_by_trees(f)
        };
        self.tl.known.sigs.insert(f, r.clone());
        r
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
    /// What follows from all that is written in the signature `r` of `fun`, whose own list is at `list` and its `where`
    /// at `wh`.
    pub(super) fn finish_sig(&mut self, fun: &Func, mut r: Sig, list: u32, wh: u32) -> Sig {
        let g = self.g;
        // Now all bounds are there that say what a `T::Item` leaves out.
        let left_out = |p: &Pat| !p.tys.is_empty() && p.l.contains(&UNKNOWN);
        let of_asks =
            |a: &Ask| a.own.contains(&UNKNOWN) || a.args.iter().chain(a.items.iter().map(|x| &x.1)).any(left_out);
        if r.params.iter().chain([&r.ret]).any(left_out) || r.asks.iter().chain(&r.whole).any(of_asks) {
            let asks = r.asks.clone();
            self.fill_whole(&mut r.whole, &asks);
            let of_asks = r.asks.iter_mut().chain(&mut r.whole);
            let of_asks = of_asks.flat_map(|a| a.args.iter_mut().chain(a.items.iter_mut().map(|x| &mut x.1)));
            for p in r.params.iter_mut().chain([&mut r.ret]).chain(of_asks) {
                self.fill_by_bounds(p, &asks);
            }
        }
        r.late = self.late(&r, list, wh);
        let types: Vec<Ty> = g.list(fun.params).iter().copied().chain([fun.ret]).collect();
        let l: Vec<Pat> = r.params.iter().chain([&r.ret]).cloned().collect();
        for (t, p) in types.iter().zip(&l) {
            self.implied(*t, &p.l, &p.tys, &mut r.outlives, &mut r.types);
        }
        self.end_record();
        for t in &types {
            self.asked_by_item(*t, &r.asks, &mut r.types);
        }
        for p in &l {
            self.self_outlives(p, &mut r.types);
        }
        // The bounds of `T::Of<'a, 'b>` hold for its lifetimes, which are not kept.
        if r.params.iter().any(|p| p.tys.iter().any(|t| self.bounds_own(*t))) {
            for a in 1..r.n {
                r.outlives.extend((1..r.n).filter(|b| *b != a).map(|b| (a, b | PERHAPS)));
            }
        }
        r.outlives.sort();
        r.outlives.dedup();
        r.types.sort();
        r.types.dedup();
        r
    }
    /// What the traits of the associated types in `t` ask of their parameters, as `trait Tr<'a, A> where A: 'a` does:
    /// where there is an `<M as Tr<'a, A>>::Of` that holds.
    fn asked_by_item(&mut self, t: Ty, asks: &[Ask], types: &mut Vec<(Ty, u32)>) {
        let g = self.g;
        if t.is_local() || !g.hasj(t) {
            return;
        }
        let Some(Tk::Proj(it, a)) = g.itself(t) else {
            for t in g.opened(t).parts {
                self.asked_by_item(t, asks, types);
            }
            return;
        };
        if g.is_hidden(it) {
            return;
        }
        let tr = g.trait_of(it);
        if g.traits[tr].lt == 0 {
            return;
        }
        let (a, _) = self.item_args(it, a);
        let args = g.trargs(tr, &a);
        let Some(ask) = asks.iter().find(|x| x.tr == tr && x.who == args[0] && x.types == args[1..]) else {
            return;
        };
        for (who, life) in self.lasting_params(tr) {
            let at = |i: u32| args.get(i as usize).copied();
            if let (Tk::Param(i), Some(y)) = (g.kind(who), ask.lifes.get((life as usize).wrapping_sub(1))) {
                types.extend(at(i).filter(|_| mods(who) == 0).map(|t| (t, *y)));
            }
        }
    }
    /// `T: 'a`, if there is a `T::Of<'a>` in `p` and `type Of<'a> where Self: 'a`.
    fn self_outlives(&self, p: &Pat, types: &mut Vec<(Ty, u32)>) {
        let g = self.g;
        for (i, x) in p.l.iter().enumerate() {
            let Slot::Proj(j) = slot(*x) else { continue };
            let t = p.tys[j as usize];
            let Some(Tk::Proj(it, a)) = g.itself(t) else {
                continue;
            };
            let list = g.own_life_list(it);
            if list == 0 || g.is_hidden(it) {
                continue;
            }
            let who = g.trargs(g.trait_of(it), &a)[0];
            let names = own_lifes(g, list);
            let mut q = g.skip_angles(list);
            while !matches!(g.tok(q), k::SEMI | k::EQ | k::EOF) {
                if g.tok(q) == kw(s::SELFTY) && g.tok(q + 1) == k::COLON && g.tok(q + 2).kind() == k::LIFE {
                    let at = names.iter().position(|n| *n == g.tok(q + 2).payload());
                    if let Some(Slot::Region(to @ 0..BOUND)) = at.and_then(|k| p.l.get(i + 1 + k)).map(|x| slot(*x)) {
                        if self.opened(who).open {
                            types.push((who, to));
                        }
                        self.held_by(who, &mut |t| types.push((t, to)));
                    }
                }
                q += 1;
            }
        }
    }
    /// Is `t` an associated type like `T::Of<'a, 'b>` that says how its lifetimes are related: `type Of<'a, 'b: 'a>`,
    /// or `type Of<'a> where Self: 'a` for a `Self` that has some, too?
    fn bounds_own(&self, t: Ty) -> bool {
        let g = self.g;
        let Some(Tk::Proj(it, a)) = g.itself(t) else {
            return false;
        };
        if g.own_life_count(it) == 0 {
            return false;
        }
        if self.life_slots(a) != 0 {
            return true;
        }
        let mut q = g.own_life_list(it);
        while !matches!(g.tok(q), k::SEMI | k::EQ | k::EOF) {
            if g.tok(q).kind() == k::LIFE && g.tok(q + 1) == k::COLON {
                return true;
            }
            q += 1;
        }
        false
    }
    /// In a trait `Self` is known to be of just that trait.
    pub(super) fn own_trait(&self, tr: TraitId, sig: &Sig) -> Ask {
        let x = &self.g.traits[tr];
        let lifes = if x.lt == 0 {
            vec![]
        } else {
            own_lifes(self.g, x.lt)
                .iter()
                .map(|n| sig.names.iter().find(|x| x.0 == *n).map_or(UNKNOWN, |x| x.1))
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
    /// The lifetimes of the references in the type `t` of `self` that lead to something with the type `me` in it.
    pub(super) fn refs_to_self(&self, t: Ty, l: &[u32], me: Ty, out: &mut Vec<u32>) {
        let o = self.opened(t);
        if o.open {
            return;
        }
        if mods(t) != 0 && o.n == 1 && self.has_self(o.parts[0], me) && !out.contains(&l[0]) {
            out.push(l[0]);
        }
        let mut at = o.n as usize;
        for t in o.parts {
            let n = self.entries(t);
            if at + n > l.len() {
                return;
            }
            self.refs_to_self(t, &l[at..at + n], me, out);
            at += n;
        }
    }
    fn has_self(&self, t: Ty, me: Ty) -> bool {
        t == if me == Ty::NONE { t::PARAM0 } else { me }
            || me != Ty::NONE && mods(t) == 0 && self.adt_of(t).is_some_and(|a| self.adt_of(me) == Some(a))
            || self.opened(t).parts.into_iter().any(|t| self.has_self(t, me))
    }
    /// See `Sig::late`. `list`: the `<..>` of the fn, `wh`: its `where`, or 0.
    fn late(&self, r: &Sig, list: u32, wh: u32) -> Vec<bool> {
        let late = self.late_names(list, wh);
        (0..r.n)
            .map(|i| match r.names.iter().find(|n| n.1 == i) {
                Some((n, _)) => late.contains(n) && r.params.iter().any(|p| p.l.contains(&i)),
                None => i != STATIC,
            })
            .collect()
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
    /// What the traits of the type parameters, and of types like `[T; N]`, say of how long these live: for ever, or not
    /// known, so as long as anything.
    pub(super) fn by_traits(&mut self, fun: &Func, types: &mut Vec<(Ty, u32)>) {
        let g = self.g;
        let bounds = g.bounds.slice(fun.b0 as usize, fun.nb as usize);
        for b in bounds.iter().filter(|b| b.tr.is_trait()) {
            self.lives_by(g.trargs(b.tr.expect_trait(), &b.args)[0], b.tr.expect_trait(), types);
        }
        // For another type than a parameter an impl has to prove what its trait asks.
        if let Some(tr) = fun.of_trait().filter(|_| fun.self_ty.is_row() && mods(fun.self_ty) == 0) {
            if matches!(g.itself(fun.self_ty), Some(Tk::Param(_))) {
                self.lives_by(fun.self_ty, tr, types);
            }
        }
    }
    fn lives_by(&mut self, t: Ty, tr: TraitId, types: &mut Vec<(Ty, u32)>) {
        match self.trait_lives(tr, 0) {
            0 => {}
            1 => self.params_live(t, STATIC, types),
            _ => self.params_live(t, UNKNOWN, types),
        }
    }
    /// The parameters and unknown types within the type `t`.
    pub(super) fn held_by(&self, t: Ty, f: &mut impl FnMut(Ty)) {
        for x in self.opened(t).parts {
            if self.opened(x).open {
                f(x);
            }
            self.held_by(x, f);
        }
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
    /// The same for the types that the associated type `t` is given: `<&'a Vec<T> as Tr>::Of` says `T: 'a`, too. `own`
    /// are its slots.
    fn implied_in_args(&mut self, t: Ty, own: &[u32], out: &mut Vec<(u32, u32)>, types: &mut Vec<(Ty, u32)>) {
        let g = self.g;
        let Some(Tk::Proj(it, a)) = g.itself(t).filter(|_| mods(t) == 0) else {
            return;
        };
        if g.is_hidden(it) {
            return;
        }
        let mut own = own.iter().skip((g.own_life_count(it) + g.trait_life_count(it)) as usize);
        let (of, more) = self.item_args(it, a);
        let of = g.trargs(g.trait_of(it), &of).to_vec();
        let (mut lives, mut lasting) = (vec![], vec![]);
        for t in of.into_iter().chain(more) {
            let mut p = Pat::default();
            self.unknown(t, &mut p.l, &mut p.tys);
            for x in p.l.iter_mut().filter(|x| **x == UNKNOWN) {
                *x = own.next().copied().unwrap_or(UNKNOWN);
            }
            self.implied(t, &p.l, &p.tys, &mut lives, &mut lasting);
        }
        out.extend(lives.into_iter().filter(|x| x.1 != UNKNOWN));
        types.extend(lasting.into_iter().filter(|x| x.1 != UNKNOWN));
    }
    /// What a type that exists says of its lifetimes: all in `&'a T` outlive `'a`, and what a struct asks for holds.
    /// `l` is as in `Pat`.
    pub(super) fn implied(
        &mut self,
        t: Ty,
        l: &[u32],
        tys: &[Ty],
        out: &mut Vec<(u32, u32)>,
        types: &mut Vec<(Ty, u32)>,
    ) {
        let t = self.own_item(t);
        let o = self.opened(t);
        // `<T as Tr<'a>>::Of` may be known here, as `&'a T`: what that says holds, though which lifetimes it has is not
        // known.
        if o.open && !t.is_local() && matches!(self.g.kind(t), Tk::Proj(..)) {
            if let [_, own @ ..] = l {
                self.implied_in_args(t, own, out, types);
            }
            let u = self.known_here(t);
            if u != t && !u.is_local() && !self.opened(u).open {
                let (mut l, mut tys) = (vec![], vec![]);
                self.unknown(u, &mut l, &mut tys);
                self.implied(u, &l, &tys, out, types);
            }
            return;
        }
        if o.open || (o.n == 0 && o.parts.is_empty()) {
            return;
        }
        // Or the type is as it is known, and `l` as the text has it.
        if let ([x, own @ ..], [of]) = (l, tys) {
            if matches!(slot(*x), Slot::Proj(_)) && own.len() == self.opened(*of).n as usize {
                self.implied_in_args(*of, own, out, types);
                let (mut l, mut tys) = (vec![], vec![]);
                self.unknown(t, &mut l, &mut tys);
                if !matches!(l[..], [x, ..] if matches!(slot(x), Slot::Proj(_))) {
                    self.implied(t, &l, &tys, out, types);
                }
                return;
            }
        }
        let own = &l[..(o.n as usize).min(l.len())];
        let (mut at, mut parts) = (own.len(), vec![]);
        for t in o.parts.iter() {
            let n = self.entries(*t);
            let part = &l[at.min(l.len())..(at + n).min(l.len())];
            at += n;
            self.implied(*t, part, tys, out, types);
            parts.push(part);
        }
        // An object of a `trait Tr<'a>: 'a` lives as long as that, whatever its type says.
        if let ([x, lifes @ ..], Tk::Dyn(d, ..)) = (own, self.g.itself(t).unwrap_or(Tk::Prim)) {
            let tr = self
                .g
                .shape(d)
                .0
                .filter(|_| *x != STATIC && *x < BOUND && !self.tl.known.in_fields);
            if let Some(tr) = tr.filter(|tr| self.trait_lives(*tr, 0) != 0) {
                let n = self.g.traits[tr].np as usize - 1;
                let given = Ask {
                    lifes: lifes.to_vec(),
                    types: o.parts.iter().take(n).copied().collect(),
                    args: parts.iter().take(n).map(|l| Pat { l: l.to_vec(), tys: tys.to_vec() }).collect(),
                    ..Ask::plain(t::PARAM0, tr)
                };
                let mut lives = vec![];
                self.selves_live(&given, 0, &mut lives);
                out.extend(lives.into_iter().filter(|y| *y < BOUND).map(|y| (*x, y)));
            }
        }
        // The text says `T::Elem`, which a bound says is `L` or `Vec<L>`: then it is `L` that lives so long.
        let mut named: Vec<(Ty, u32)> = vec![];
        let g = self.g;
        let mut all = |l: &[u32], y: u32| {
            let mut l = l.iter();
            while let Some(x) = l.next() {
                match slot(*x) {
                    Slot::Region(x) if x >= BOUND || x == STATIC => {}
                    Slot::Region(x) => out.push((x, y)),
                    Slot::Param(i) => types.push((Ty::param(i), y)),
                    // `<T as Tr<'a>>::Item: 'b` says nothing of the `'a`, which stands behind it.
                    Slot::Proj(i) => {
                        let of = tys.get(i as usize).copied();
                        types.push((of.unwrap_or(Ty::NONE), y));
                        let behind = of.map_or(0, |t| g.opened(t).n as usize);
                        l = l.as_slice().get(behind..).unwrap_or(&[]).iter();
                    }
                }
            }
        };
        // An `impl Trait` that says how long it lives asks nothing of what it captures, and what one that does not
        // would ask is not to be assumed.
        if mods(t) != 0
            && matches!(self.g.kind(o.parts[0]), Tk::Proj(it, _) if mods(o.parts[0]) == 0
                && self.g.is_hidden(it))
        {
            return;
        }
        if mods(t) != 0 {
            // In a pointer to a fn that binds it nothing is asked of it.
            if let [y] = own.iter().filter(|x| **x < BOUND || **x == UNKNOWN).collect::<Vec<_>>()[..] {
                all(parts[0], *y);
                if parts[0].iter().any(|x| matches!(slot(*x), Slot::Proj(_))) {
                    self.params_live(o.parts[0], *y, types);
                }
            }
            return;
        }
        // What the trait asks of its arguments is not read.
        if matches!(self.g.kind(t), Tk::Dyn(..)) && own.len() > 1 {
            return parts.iter().for_each(|p| all(p, UNKNOWN));
        }
        let Some(a) = self.adt_of(t) else { return };
        let Some(f) = self.known_fields(a) else { return };
        let to = |y: u32| {
            if y == UNKNOWN || y & !PERHAPS == STATIC {
                Some(y)
            } else {
                own.get((y & !PERHAPS) as usize - 1)
                    .copied()
                    .filter(|x| *x < BOUND || *x == UNKNOWN)
                    .map(|x| x | y & PERHAPS)
            }
        };
        for (x, y) in &f.outlives {
            if let (Some(x), Some(y)) = (to(*x), to(*y)) {
                all(&[x], y);
            }
        }
        for (i, y) in &f.types {
            if let Some(y) = to(*y) {
                let i = i.param_number() as usize;
                match parts.get(i) {
                    Some(x) => {
                        all(x, y);
                        if x.iter().any(|x| matches!(slot(*x), Slot::Proj(_))) {
                            named.push((o.parts[i], y));
                        }
                    }
                    None => {
                        // An associated type of the arguments: which lifetimes it has is not known.
                        all(&[PROJ | tys.len() as u32], y);

                        for x in parts.iter().flat_map(|x| *x).filter(|x| **x < BOUND) {
                            all(&[*x], y | PERHAPS);
                        }
                    }
                }
            }
        }
        for (t, y) in named {
            self.params_live(t, y, types);
        }
    }
    /// What the bounds of this fn say that the associated type `t` is, or `t`.
    pub(super) fn known_here(&mut self, t: Ty) -> Ty {
        let u = self.known_in_scope(t);
        let bounds = self.g.bounds.slice(self.kb.0 as usize, self.kb.1 as usize);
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
    /// `t` lives for `y`, and so do the parameters it is made of.
    pub(super) fn params_live(&mut self, t: Ty, y: u32, types: &mut Vec<(Ty, u32)>) {
        if t == Ty::NONE || t.is_local() {
            return;
        }
        if mods(t) == 0 {
            match self.g.tys[t] {
                Tk::Param(_) => return types.push((t, y)),
                // What an `impl Trait` captures may live shorter than it.
                Tk::Proj(it, _) if self.g.opaque(it) => return,
                Tk::Proj(it, a) => {
                    // The bounds of the fn are not in `env` when only its signature is read.
                    let bounds = self.g.bounds.slice(self.kb.0 as usize, self.kb.1 as usize);
                    let told = bounds
                        .iter()
                        .filter(|b| b.tr == Asks::item(it) && !b.args.is_local())
                        .map(|b| self.pair(b.args))
                        .find(|b| b.0 == a);
                    let tr = self.g.trait_of(it);
                    let u = match told {
                        Some(b) => b.1,
                        // A bound goes before an impl, also `impl<S> Tr for S { type Of = S; }`: `&'a T::Of` says
                        // nothing of `T`.
                        None if bounds.iter().any(|b| b.tr == tr && b.args == a) => t,
                        None => self.known_here(t),
                    };
                    if u != t {
                        self.params_live(u, y, types);
                    }
                    return;
                }
                _ => {}
            }
        }
        for t in self.opened(t).parts {
            self.params_live(t, y, types);
        }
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
            if sup.tr == tr && types.is_none_or(|l| super::regions::given_these(self.g, &sup, l)) {
                return Some(sup);
            }
            if let Some(r) = self.above_with(&sup, tr, types, depth + 1) {
                return Some(r);
            }
        }
        None
    }
    /// How long the types of the trait in `a` live, as it says itself or one above it.
    fn selves_live(&mut self, a: &Ask, depth: u32, out: &mut Vec<u32>) {
        if self.trait_lives(a.tr, 0) == 1 {
            return out.push(STATIC);
        }
        for (t, y) in &self.sig_of_trait(a.tr).types {
            if *t == t::PARAM0 {
                let given = a.lifes.get((*y as usize).wrapping_sub(1)).copied();
                out.push(if *y == STATIC { STATIC } else { given.unwrap_or(UNKNOWN) });
            }
        }
        if depth > 8 {
            return;
        }
        for sup in self.known_supers(a.tr).iter() {
            if let Some(sup) = self.ask_of(sup, a) {
                self.selves_live(&sup, depth + 1, out);
            }
        }
    }
    /// What the associated type `name` is as the bound `a` says, or a trait above its trait: `trait Digits<'a>:
    /// Iterator<Item = &'a u8>`.
    pub(super) fn item_above(&mut self, a: &Ask, name: u32, depth: u32) -> Option<Pat> {
        if let Some(x) = a.items.iter().find(|x| x.0 == name) {
            return Some(x.1.clone());
        }
        if depth > 8 {
            return None;
        }
        for sup in self.known_supers(a.tr).iter() {
            let Some(sup) = self.ask_of(sup, a) else { continue };
            if let Some(r) = self.item_above(&sup, name, depth + 1) {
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
            let same = |x: &&Ask| x.who == of[0] && x.tr == tr && super::regions::given_these(g, x, &of[1..]);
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
                    Some(q) => said.extend(super::regions::regions_of(q)),
                    None => {
                        let mut q = Pat::default();
                        self.unknown(*t, &mut q.l, &mut q.tys);
                        self.fill_by_bounds(&mut q, asks);
                        said.extend(super::regions::regions_of(&q));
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
    /// The lifetimes in the types of the fields of `a`, in the order of `G::fields` from `Adt::f0` on.
    /// That of a tuple struct or variant as a fn, see `G::ctor_fn`: it takes its fields.
    #[cold]
    fn ctor_sig(&mut self, f: FnId) -> Option<Rc<Sig>> {
        let g = self.g;
        let fun = &g.fns[f];
        let id = self.adt_of(fun.ret)?;
        let fields = self.known_fields(id)?;
        let first = if dk(fun.constructs().unwrap()) == d::VARIANT {
            g.variants[di(fun.constructs().unwrap())].fields
        } else {
            g.adts[id].fields
        } - g.adt(fun.ret)?.f0;
        let params: Vec<Pat> = fields.l.get(first as usize..(first + fun.params.len()) as usize)?.to_vec();
        let n = g.lifes_of(g.adts[id].lt).len() as u32;
        let ret = Pat {
            l: (1..=n).chain((0..fun.np as u32).map(|i| PARAM | i)).collect(),
            ..Default::default()
        };
        Some(Rc::new(Sig { params, ret, n: n + 1, late: vec![false; n as usize + 1], ..Default::default() }))
    }
    pub(super) fn known_fields(&mut self, a: AdtId) -> Option<Rc<Fields>> {
        if let Some(x) = self.tl.known.fields.get(&a) {
            return x.clone();
        }
        crate::ceval::fields(self.g, a);
        // One that contains itself says nothing new there.
        self.tl.known.fields.insert(a, None);
        let r = self.fields_by_trees(a).map(Rc::new);
        self.tl.known.fields.insert(a, r.clone());
        r
    }
    /// What follows from the types and bounds `r` of `id`.
    pub(super) fn finish_fields(&mut self, id: AdtId, mut r: Fields) -> Option<Fields> {
        let g = self.g;
        let a = g.adts[id];
        if r.l.len() != a.nf as usize {
            return None;
        }
        if r.l.iter().any(|p| !p.tys.is_empty()) {
            self.asked_by_traits(&mut r);
        }
        r.items = self.slo.rec.as_ref().unwrap().items.clone();
        (r.said, r.said_types) = (r.outlives.clone(), r.types.clone());
        let own = r.n > 1
            && g.fields
                .slice(a.f0 as usize, a.nf as usize)
                .iter()
                .any(|f| super::regions::has_adt(g, f.ty, id));
        loop {
            let old = r.outlives.len() + r.types.len();
            for (f, p) in g.fields.slice(a.f0 as usize, a.nf as usize).iter().zip(&r.l) {
                self.tl.known.in_fields = true;
                self.implied(f.ty, &p.l, &p.tys, &mut r.outlives, &mut r.types);
                self.tl.known.in_fields = false;
            }
            r.outlives.sort();
            r.outlives.dedup();
            r.types.sort();
            r.types.dedup();
            // What one asks that contains itself, `struct N<'a, 'b>(&'b N<'b, 'a>)`, holds for that too.
            if !own || r.outlives.len() + r.types.len() == old {
                break;
            }
            self.tl.known.fields.insert(id, Some(Rc::new(r.clone())));
        }
        self.end_record();
        Some(r)
    }
    /// `F(D::F)` with `D: Ptr<'a, A>` and `trait Ptr<'a, A> where A: 'a` asks for that, too.
    fn asked_by_traits(&mut self, r: &mut Fields) {
        let g = self.g;
        let (mut outlives, mut types) = (vec![], vec![]);
        for (p, i, j) in r.l.iter().flat_map(|p| p.items()) {
            let t = p.tys[j as usize];
            let Tk::Proj(it, a) = g.kind(t) else {
                continue;
            };
            let known = |x: u32| matches!(slot(x), Slot::Region(x) if x < BOUND);
            let from = i + 1 + g.own_life_count(it) as usize;
            let (of_trait, _) = self.item_args(it, a);
            let types_of = g.trargs(g.trait_of(it), &of_trait).to_vec();
            for (t, x) in self.lasting_params(g.trait_of(it)).into_iter().filter(|x| x.1 < BOUND) {
                let to = if x == STATIC {
                    STATIC
                } else {
                    p.l.get(from + x as usize - 1).copied().unwrap_or(UNKNOWN)
                };
                let Some(number) = t.param_row().filter(|i| known(to) && (*i as usize) < types_of.len()) else {
                    continue;
                };
                let (before, rest) = types_of.split_at(number as usize);
                let slots = |l: &[Ty]| l.iter().map(|t| self.life_slots(*t) as usize).sum::<usize>();
                let at = from + g.trait_life_count(it) as usize + slots(before);
                let lifes = p.l.get(at..at + slots(&rest[..1])).unwrap_or(&[]);
                outlives.extend(lifes.iter().filter(|x| known(**x) && **x != STATIC).map(|x| (*x, to)));
                let mut q = Pat::default();
                self.unknown(rest[0], &mut q.l, &mut q.tys);
                types.extend(q.l.iter().filter_map(|x| match slot(*x) {
                    Slot::Param(i) => Some((Ty::param(i), to)),
                    _ => None,
                }));
            }
        }
        r.outlives.extend(outlives);
        r.types.extend(types);
    }
    /// Goes over the fields of `id`, of an enum those of each variant: `f` reads the type at the cursor.
    pub(super) fn each_field(&mut self, id: AdtId, f: &mut dyn FnMut(&mut Self)) -> Option<()> {
        let g = self.g;
        let a = g.adts[id];
        if !a.is_enum() {
            return self.each_in(a.tok, a.kind, f);
        }
        let mut p = a.tok + 1;
        for v in a.variants..a.variants + a.nvariants {
            p = g.present(p, NONE, |q| g.skip_variant(q)) + 1;
            let v = g.variants[v as usize];
            self.each_in(p, v.kind, f)?;
            if v.kind != Form::Unit {
                p += g.tok(p).payload() + 1;
            }
            if v.tok != 0 {
                p = g.skip_expr(p + 1);
            }
            p += 1;
        }
        Some(())
    }
    fn each_in(&mut self, q: u32, kind: Form, f: &mut dyn FnMut(&mut Self)) -> Option<()> {
        if kind == Form::Unit {
            return Some(());
        }
        let g = self.g;
        let end = q + g.tok(q).payload();
        let mut p = q + 1;
        while p < end {
            p = g.present(p, end, |q| g.skip_field(q, end));
            if p >= end {
                break;
            }
            if g.tok(p) == kw(s::PUB) {
                p += 1;
                if g.tok(p).kind() == k::LP && kind == Form::Named {
                    p += g.tok(p).payload() + 1;
                } else if g.tok(p).kind() == k::LP
                    && matches!(g.tok(p + 1), x if x == kw(s::CRATE) || x == kw(s::SUPER) || x == kw(s::SELF)
                        || x == kw(s::IN))
                {
                    p += g.tok(p).payload() + 1;
                }
            }
            if kind == Form::Named {
                p += 2;
            }
            self.p = p;
            f(self);
            p = self.p;
            if p < end {
                if g.tok(p) != k::COMMA {
                    return None;
                }
                p += 1;
            }
        }
        Some(())
    }
}
impl Fx<'_> {
    /// Before the `(` of a call: the `<` of its `::<..>` if there is a lifetime with a name in it, else 0.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_said(&self) -> u32 {
        let q = own_list(self.g, self.p);
        // Else of the type before the name: `A::<'a>::new(..)`, `<A<'a>>::new(..)`.
        if q == 0 && self.g.tok(self.p - 3) == kw(s::SELFTY) {
            return if self.self_ty == Ty::NONE || self.life_slots(self.self_ty) == 0 {
                0
            } else {
                self.p - 3
            };
        }
        if q == 0 {
            return self.tl_named(own_list(self.g, self.p - 2));
        }
        if self.g.tok(q - 1) != k::PATH {
            0
        } else {
            self.tl_named(q)
        }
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
pub(super) fn own_list(g: &G, sig: u32) -> u32 {
    if !matches!(g.tok(sig - 1), k::GT | k::SHR) {
        return 0;
    }
    let (mut q, mut d) = (sig, 0);
    loop {
        q -= 1;
        match g.tok(q).kind() {
            k::GT => d += 1,
            k::SHR => d += 2,
            k::LT => d -= 1,
            k::SHL => d -= 2,
            _ => {}
        }
        if d <= 0 {
            return q;
        }
    }
}
