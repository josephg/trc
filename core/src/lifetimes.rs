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
/// In an alias with an `impl Trait` that may have any of its lifetimes: one that all of them outlive.
const AMONG: u32 = BOUND - 1;
/// An associated type of the parameters of an alias, while the alias is read.
const LATER: u32 = PROJ | 0xffff;

/// The lifetimes of a type in terms of the lifetimes and types that an item has as parameters. `of`: what is said of
/// projections in `tys`, as these have no slots for it.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Pat {
    pub l: Vec<u32>,
    pub tys: Vec<Ty>,
    pub of: Vec<Of>,
}
/// The projection `ty` is written `<Q as Tr<'a, X>>::Item`: the lifetimes that the trait has there, and what is said of
/// `Q` and `X`.
#[derive(Clone, PartialEq, Debug)]
pub struct Of {
    pub ty: Ty,
    pub lifes: Vec<u32>,
    pub args: Vec<Pat>,
}
impl Of {
    /// Two that differ for one type cannot be told apart later.
    fn forget(&mut self) {
        self.lifes.fill(UNKNOWN);
        for x in self.args.iter_mut().flat_map(|p| &mut p.l) {
            if matches!(slot(*x), Slot::Region(_)) {
                *x = UNKNOWN;
            }
        }
    }
}
/// Puts `p` behind `l`, a list with the types `tys`.
pub(super) fn put_behind(l: &mut Vec<u32>, tys: &mut Vec<Ty>, p: &Pat) {
    let n = tys.len() as u32;
    l.extend(p.l.iter().map(|x| if matches!(slot(*x), Slot::Proj(_)) { x + n } else { *x }));
    tys.extend(&p.tys);
}
/// The list `l`, which is about the types `tys` with what `of` says of them, by itself: two that say the same are
/// equal.
pub(super) fn alone(mut l: Vec<u32>, of_types: &[Ty], of: &[Of]) -> Pat {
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
    let of = of.iter().filter(|x| tys.contains(&x.ty)).cloned().collect();
    Pat { l, tys, of }
}
pub(super) fn say_of(l: &mut Vec<Of>, x: Of) {
    match l.iter_mut().find(|y| y.ty == x.ty) {
        Some(y) => {
            if *y != x {
                y.forget();
            }
        }
        None => l.push(x),
    }
}
impl Pat {
    /// Puts `p` behind it, with what that says of its types.
    pub(super) fn add(&mut self, p: &Pat) {
        put_behind(&mut self.l, &mut self.tys, p);
        for x in &p.of {
            say_of(&mut self.of, x.clone());
        }
    }
}
/// `p` with `l` for its parameters from number `first` on.
fn with_params(p: &Pat, first: u32, l: &[Pat]) -> Pat {
    let mut r = Pat { l: vec![], tys: p.tys.clone(), of: p.of.clone() };
    for x in &p.l {
        let is = match slot(*x) {
            Slot::Param(i) => i.checked_sub(first).and_then(|i| l.get(i as usize)),
            _ => None,
        };
        match is {
            Some(is) => {
                put_behind(&mut r.l, &mut r.tys, is);
                r.of.extend(is.of.iter().filter(|x| !p.of.iter().any(|y| y.ty == x.ty)).cloned());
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
    /// What the text says of projections, wherever that is: `where Rest<'a, T>: Tr`.
    pub of: Vec<Of>,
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

/// What an impl says to the signature of each fn in it: see `Fx::impl_part`. The numbers of the lifetimes are those in
/// the first of these signatures that was read. `names`: the names of the impl among these.
#[derive(Default)]
struct ImplPart {
    names: Vec<(u32, u32)>,
    me: Pat,
    outlives: Vec<(u32, u32)>,
    types: Vec<(Ty, u32)>,
    asks: Vec<Ask>,
    whose: Vec<Of>,
    lasting: Vec<(Ty, Vec<u32>, u32)>,
    items: Vec<(Ty, Ty)>,
    /// What follows from its header.
    implied: (Vec<(u32, u32)>, Vec<(Ty, u32)>),
    of_impl: Option<Ask>,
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

/// What the reader has seen. `starts`: of the types around the cursor, where they began in `l` and in the text. `segs`:
/// types that are done, how deep they were, and where they are in `l`.
#[derive(Default)]
pub struct Record {
    l: Vec<u32>,
    tys: Vec<Ty>,
    /// As in `Pat`.
    of: Vec<Of>,
    /// Those of types that a `where` is about.
    whose: Vec<Of>,
    /// See `Sig::lasting`.
    lasting: Vec<(Ty, Vec<u32>, u32)>,
    /// `'a: 'm` for each lifetime `'a` that an alias with `AMONG` is given.
    among: Vec<(u32, u32)>,
    starts: Vec<(usize, u32)>,
    segs: Vec<(usize, usize, usize)>,
    pub(super) me: Option<Pat>,
    /// What is known of the impl that the fn is in, and which numbers its lifetimes have here.
    part: Option<(Rc<ImplPart>, HashMap<u32, u32>)>,
    item: Option<usize>,
    /// In a body, where more is left to be found out.
    body: bool,
    /// Where the lifetime of the last object is that has one written.
    own: usize,
    /// The list and the `where` of the fn whose signature is read.
    fn_lists: (u32, u32),
    /// Associated types of the impl itself, which stay as they are in signatures with type parameters, and what they
    /// are.
    pub(super) items: Vec<(Ty, Ty)>,
    /// A bound is read: its own lifetimes have numbers.
    bound: bool,
    /// The `Item: ..` in the bound that was read last: the name, and where the `:` is.
    items_bound: Vec<(u32, u32, Vec<u32>)>,
    /// What was given to the alias that was read last.
    pub alias_args: Vec<Ty>,
    /// The `impl Trait` of the parameters: where they are, and which parameters they are.
    impls: Vec<(u32, Ty)>,
    /// Of the fn: the last opaque type of its result, and the trait it is of; the result is read.
    opaques: (Maybe<ATyId>, Option<TraitId>, bool),
    hides: Option<Hides>,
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
    /// Per trait: see `trait_types`.
    trait_types: HashMap<TraitId, Rc<Vec<(Ty, u32)>>>,
    /// Per trait: see `known_supers`.
    pub supers: HashMap<TraitId, Rc<Vec<Ask>>>,
    /// See `Fx::heard`.
    pub unread: Vec<(&'static std::panic::Location<'static>, String)>,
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

    /// Of fns of traits: see `Fx::plain_kind`.
    pub(super) plain_fns: HashMap<FnId, Option<matching::Plain>>,
    fields: HashMap<AdtId, Option<Rc<Fields>>>,
    aliases: HashMap<AliasId, Option<Rc<(Pat, Vec<(u32, u32)>)>>>,
    pub(super) alias_trees: HashMap<AliasId, Option<Rc<lay::AliasTree>>>,
    /// The reader takes what impls say from trees, and what that is.
    pub(super) by_trees: bool,
    /// What the other reading knows, while both run: see `Fx::by_trees`.
    pub(super) others: Option<Box<Known>>,
    pub(super) laid: HashMap<TImplId, Option<Rc<Needs>>>,
    pub(super) sig_trees: HashMap<FnId, Option<Rc<lay::SigTrees>>>,
    pub(super) laid_headers: HashMap<usize, Option<Rc<lay::HeaderLaid>>>,
    pub(super) header_trees: HashMap<usize, Option<Rc<lay::HeaderTrees>>>,
    /// What stands for a parameter of an ADT that is left out.
    defaults: HashMap<(AdtId, u32), Option<Rc<Pat>>>,
    /// The same of a trait.
    defaults_of_traits: HashMap<(TraitId, u32), Option<Rc<Pat>>>,
    pub vars: HashMap<AdtId, Rc<(Vec<u8>, Vec<u8>)>>,
    traits: HashMap<TraitId, u8>,
    heads: HashMap<TImplId, Option<Rc<Head>>>,
    needs: HashMap<TImplId, Option<Rc<Needs>>>,
    /// Per impl, by its number in the text.
    parts: HashMap<usize, Rc<ImplPart>>,
    /// Per fn: `Fx::asks_any`; 0: not looked at, 1: no, 2: yes.
    pub ranks: std::collections::HashMap<FnId, bool, crate::ids::Bh>,
}

/// Gives the lifetimes of an `ImplPart` the numbers that they have in the signature that is read.
struct Renumber<'a> {
    to: HashMap<u32, u32>,
    from: &'a [(u32, u32)],
    binder: &'a mut super::slots::Binder,
}
impl Renumber<'_> {
    fn region(&mut self, x: u32) -> u32 {
        let (x, flag) = if x < BOUND { (x & !PERHAPS, x & PERHAPS) } else { (x, 0) };
        if x == STATIC || x >= BOUND {
            return x | flag;
        }
        if let Some(y) = self.to.get(&x) {
            return y | flag;
        }
        let b = &mut *self.binder;
        let name = self.from.iter().find(|n| n.1 == x).map(|n| n.0);
        let there = name.and_then(|name| b.names.iter_mut().find(|n| n.0 == name));
        let y = match there {
            Some(n) if n.1 != NONE => n.1 + 1,
            there => {
                if let Some(n) = there {
                    n.1 = b.n;
                }
                b.n += 1;
                b.n
            }
        };
        self.to.insert(x, y);
        y | flag
    }
    fn list(&mut self, l: &[u32]) -> Vec<u32> {
        l.iter().map(|x| self.region(*x)).collect()
    }
    fn of(&mut self, x: &Of) -> Of {
        Of {
            ty: x.ty,
            lifes: self.list(&x.lifes),
            args: x.args.iter().map(|p| self.pat(p)).collect(),
        }
    }
    fn pat(&mut self, p: &Pat) -> Pat {
        Pat {
            l: self.list(&p.l),
            tys: p.tys.clone(),
            of: p.of.iter().map(|x| self.of(x)).collect(),
        }
    }
    fn ask(&mut self, a: &Ask) -> Ask {
        Ask {
            lifes: self.list(&a.lifes),
            args: a.args.iter().map(|p| self.pat(p)).collect(),
            items: a.items.iter().map(|x| (x.0, self.pat(&x.1))).collect(),
            own: self.list(&a.own),
            said: a.said.as_ref().map(|p| self.pat(p)),
            of_items: a.of_items.iter().map(|x| (x.0, self.list(&x.1))).collect(),
            types: a.types.clone(),
            sugar: a.sugar.clone(),
            ..*a
        }
    }
    fn pairs(&mut self, l: &[(u32, u32)]) -> Vec<(u32, u32)> {
        l.iter().map(|x| (self.region(x.0), self.region(x.1))).collect()
    }
    fn types(&mut self, l: &[(Ty, u32)]) -> Vec<(Ty, u32)> {
        l.iter().map(|x| (x.0, self.region(x.1))).collect()
    }
}
impl Record {
    fn put(&mut self, x: u32) {
        self.l.push(x);
    }
    fn alone(&self, l: Vec<u32>) -> Pat {
        alone(l, &self.tys, &self.of)
    }
    fn say_of(&mut self, x: Of) {
        say_of(&mut self.of, x);
    }
    fn region(&self, r: Option<(usize, u32)>, name: u32) -> u32 {
        match r {
            Some((0, i)) => i + 1,
            Some((1, i)) if self.bound => BOUND + 1 + i,
            Some(_) => BOUND,
            None if name == s::STATIC => STATIC,
            None => UNKNOWN,
        }
    }
}
pub(super) fn regions(l: &[u32]) -> u32 {
    l.iter().filter(|x| matches!(slot(**x), Slot::Region(_))).count() as u32
}

impl Fx<'_> {
    /// The next slot has the lifetime `name`, which is `r`.
    pub(super) fn record(&mut self, r: Option<(usize, u32)>, name: u32) {
        let c = self.slo.rec.as_mut().unwrap();
        let x = c.region(r, name);
        c.put(x);
    }
    /// An object begins at `start`. If nothing else says how long it lives: as long as the reference to it, or for
    /// ever; but behind a lifetime, as in `Ref<'a, dyn Tr>`, it may be up to that.
    pub(super) fn record_own(&mut self, near: Option<(usize, u32)>, start: u32) {
        let owner = self.slo.owner.take().filter(|o| o.0 == start && near.is_none());
        let by_owner = owner.and_then(|(_, of, i, lifes)| self.object_default(of, i, &lifes));
        let after = self.g.tok(start.max(1) - 1) == k::COMMA && self.behind_life(start);
        let c = self.slo.rec.as_mut().unwrap();
        let x = if near.is_some() {
            c.region(near, 0)
        } else if let Some(x) = by_owner {
            x
        } else if after || c.body {
            UNKNOWN
        } else {
            STATIC
        };
        self.slo.binders.last_mut().unwrap().own = c.l.len();
        c.put(x);
    }
    /// The object that may begin at the cursor is argument `i` of the types of `of`. `types_at`: where these begin in
    /// `Record::l`, behind the lifetimes.
    #[cold]
    pub(super) fn object_in_list(&mut self, of: Def, i: u32, types_at: Option<usize>) {
        let g = self.g;
        let lt = match dk(of) {
            d::TRAIT => g.traits[TraitId::at(di(of) as u32)].lt,
            d::TYPE => self.adt_of(of.ty()).map_or(0, |a| g.adts[a].lt),
            _ => return,
        };
        let lifes = if lt == 0 { 0 } else { own_lifes(g, lt).len() };
        let given = types_at.and_then(|to| {
            let c = self.slo.rec.as_ref()?;
            Some(c.l.get(to.checked_sub(lifes)?..to)?.to_vec())
        });
        if let Some(lifes) = given {
            self.object_of_owner(of, i, lifes);
        }
    }
    /// The same if `of` is given the lifetimes `lifes`.
    fn object_of_owner(&mut self, of: Def, i: u32, lifes: Vec<u32>) {
        let mut q = self.p;
        while self.g.tok(q).kind() == k::LP {
            q += 1;
        }
        self.slo.owner = Some((q, of, i, lifes));
    }
    /// How long an object lives that is argument `i` of `of` and does not say so itself: as long as this asks of its
    /// parameter, `struct Ref<'a, T: 'a + ?Sized>`. `lifes`: the lifetimes that `of` is given.
    fn object_default(&mut self, of: Def, i: u32, lifes: &[u32]) -> Option<u32> {
        match self.object_lasts(of, i)? {
            ObjectLasts::Unsaid if self.slo.rec.as_ref().unwrap().body => None,
            ObjectLasts::Unsaid | ObjectLasts::Always => Some(STATIC),
            ObjectLasts::As(j) => lifes.get(j).copied(),
            ObjectLasts::Unclear => None,
        }
    }
    /// The same for the reading of trees, where nothing is said in a body.
    pub(super) fn object_of_part(&self, of: Def, i: u32, lifes: &[u32]) -> u32 {
        match self.object_lasts(of, i) {
            Some(ObjectLasts::As(j)) => lifes.get(j).copied().unwrap_or(UNKNOWN),
            Some(ObjectLasts::Unclear) => UNKNOWN,
            _ => STATIC,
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
    /// Is there a lifetime before `start` in the list of arguments that this is in?
    fn behind_life(&self, start: u32) -> bool {
        let mut deep = 0;
        for q in (0..start).rev() {
            match self.g.tok(q) {
                k::LT => deep -= 1,
                k::SHL => deep -= 2,
                k::GT => deep += 1,
                k::SHR => deep += 2,
                t if matches!(t.kind(), k::RP | k::RB) => deep += 1,
                t if matches!(t.kind(), k::LP | k::LB) => deep -= 1,
                t if deep == 0 && t.kind() == k::LIFE => return true,
                _ => {}
            }
            if deep < 0 {
                break;
            }
        }
        false
    }
    pub(super) fn record_bound(&mut self, r: Option<(usize, u32)>, name: u32) {
        let at = self.slo.binders.last().unwrap().own;
        let c = self.slo.rec.as_mut().unwrap();
        let x = c.region(r, name);
        c.own = at;
        if let Some(y) = c.l.get_mut(at) {
            *y = x;
        }
    }
    /// `_` at the cursor.
    #[cold]
    pub(super) fn record_hole(&mut self) {
        self.slo.rec.as_mut().unwrap().l.push(HOLE);
    }
    pub(super) fn record_here(&mut self) {
        let p = self.p;
        let c = self.slo.rec.as_mut().unwrap();
        c.starts.push((c.l.len(), p));
    }
    /// The type that ends at the cursor is `t`, with `n` slots. `plain`: what was said in it is about its own slots.
    pub(super) fn record_type(&mut self, mut t: Ty, mut n: u32, plain: bool) {
        if !t.is_local() && self.g.hasj(t) {
            t = self.nz(t);
            n = self.life_slots(t);
        }
        let (alias, via) = (self.slo.alias.take(), self.slo.projected.take());
        let c = self.slo.rec.as_mut().unwrap();
        let (at, start) = c.starts.pop().unwrap();
        let deep = c.starts.len();
        // What the trait asks of all its types comes before what is around the object.
        let written = std::mem::replace(&mut c.own, usize::MAX) == at;
        if let (false, Some(tr)) = (written, self.object_of(t)) {
            let lives = match self.trait_lives(tr, 0) {
                0 => None,
                1 => Some(STATIC),
                _ => self.object_lives_for(tr, at),
            };
            if let (Some(x), Some(y)) = (lives, self.slo.rec.as_mut().unwrap().l.get_mut(at)) {
                *y = x;
            }
        }
        if plain {
            self.record_defaults(t, at);
        }
        // Of an alias, as `Result<<&'a T as Tr>::Item, E>`; one that stands alone is asked for below.
        let alone = t.is_row() && mods(t) == 0 && matches!(self.g.tys[t], Tk::Proj(..));
        if alias.is_some() && !alone && self.g.hasp(t) {
            self.items_within(t);
        }
        let c = self.slo.rec.as_mut().unwrap();
        // `Option<<&'a M<T> as Tr>::Item>`: that is known to be a type with a lifetime, though it is still written as a
        // projection.
        let held = regions(&c.l[at..]);
        let whole = held == n || !c.items.is_empty() && held == self.own_slots(t) as u32;
        let c = self.slo.rec.as_mut().unwrap();
        if !plain || !whole {
            let said = c.l.split_off(at);
            let parts: Vec<Vec<u32>> = c
                .segs
                .iter()
                .filter(|x| x.0 == deep + 1 && x.1 >= at)
                .map(|x| said[(x.1 - at).min(said.len())..(x.2 - at).min(said.len())].to_vec())
                .collect();
            c.segs.retain(|x| x.0 <= deep);
            let gat = self.gat(t).is_some();
            let l = if plain || gat {
                None
            } else {
                self.said_elsewhere(t, start, alias, &said, &parts)
                    .or_else(|| via.and_then(|(it, a)| self.said_by_impl(t, it, a, start, &said)))
                    .or_else(|| via.and_then(|(it, a)| self.said_by_none(t, it, a)))
                    .or_else(|| self.said_by_itself(t, start, &said))
            };
            let own = if gat {
                self.behind_its_own(t, start, &said)
            } else {
                vec![]
            };
            let c = self.slo.rec.as_mut().unwrap();
            c.l.truncate(at);
            c.segs.retain(|x| x.0 <= deep);
            let item = c.items.iter().any(|x| x.0 == t);
            let l = if gat {
                let region = |x: &&u32| matches!(slot(**x), Slot::Region(_));
                let mut own = own;
                // Those of the trait, which the text does not name, come next.
                if let Tk::Proj(it, _) = self.g.tys[t.base()] {
                    let (count, around) = (self.g.own_life_count(it) as usize, self.g.trait_life_count(it) as usize);
                    if own.len() == count && around != 0 {
                        own.resize(count + around, UNKNOWN);
                    }
                }
                // `Self::Of<'_>` in an impl for `&'a T`: behind its own come those of `Self`.
                let im = c.item.filter(|_| own.len() < n as usize && self.g.tok(start) == kw(s::SELFTY));
                if let Some(p) = im.and_then(|im| self.own_header(im)) {
                    own.extend(self.said_here(&p).iter().filter(region));
                    own.truncate(if own.len() == n as usize { own.len() } else { 0 });
                }
                let c = self.slo.rec.as_mut().unwrap();
                c.tys.push(t);
                own.len()
                    .checked_sub(n as usize)
                    .map(|i| &own[i..])
                    .map(|own| [&[PROJ | (c.tys.len() - 1) as u32], own].concat())
                    .map(|mut l| {
                        self.fill_around(t, start, &mut l);
                        l
                    })
            } else {
                l
            };
            let slots = self.own_slots(t) as u32;
            let c = self.slo.rec.as_mut().unwrap();
            match l.filter(|l| item || regions(l) == slots) {
                Some(l) => c.l.extend(l),
                None => {
                    if let Some((it, a)) = via {
                        self.keep_said(t, it, a, start, &said);
                    }
                    let c = self.slo.rec.as_mut().unwrap();
                    let (mut l, mut tys) = (std::mem::take(&mut c.l), std::mem::take(&mut c.tys));
                    self.unknown(t, &mut l, &mut tys);
                    self.object_of_alias(t, &mut l[at..], &said);
                    // Those of an `impl Trait` are asked for where the fn is called.
                    let hidden =
                        t.is_row() && mods(t) == 0 && matches!(self.g.tys[t], Tk::Proj(it, _) if self.g.is_hidden(it));
                    if !hidden && !self.fill_around(t, start, &mut l[at..]) && l[at..].contains(&UNKNOWN) {
                        self.not_read(t);
                    }
                    if hidden {
                        self.captured_by_alias(t, &mut l[at..]);
                    }
                    let c = self.slo.rec.as_mut().unwrap();
                    (c.l, c.tys) = (l, tys);
                }
            }
        }
        let c = self.slo.rec.as_mut().unwrap();
        c.segs.retain(|x| x.0 <= deep);
        c.segs.push((deep, at, c.l.len()));
    }
    /// The lifetimes of `<&'a T as Tr<'b>>::Of<'w>`, which stays what it is, in the order of its slots: its own, here
    /// `'w`, then those of the trait, here `'b`, and then those in `Self` and the types of the trait.
    fn behind_its_own(&mut self, t: Ty, start: u32, said: &[u32]) -> Vec<u32> {
        let g = self.g;
        let regions = |l: &[u32]| {
            l.iter()
                .filter(|x| matches!(slot(**x), Slot::Region(_)))
                .copied()
                .collect::<Vec<u32>>()
        };
        let there = matches!(g.tok(start), k::LT | k::SHL) && t.is_row() && mods(t) == 0;
        let Tk::Proj(it, a) = (if there { g.tys[t] } else { Tk::Prim }) else {
            return regions(said);
        };
        let tr = g.trait_of(it);
        let of = said
            .len()
            .checked_sub(g.own_life_count(it) as usize)
            .filter(|_| g.atys[it].np == 0);
        let Some((around, own)) = of.map(|n| said.split_at(n)) else {
            return regions(said);
        };
        match self.split_said(tr, g.trargs(tr, &a), around) {
            // What the types of the trait have counts only if the slots do.
            Some((lifes, _)) if g.captured_in(it, a) == 0 => [own, &lifes].concat(),
            Some((lifes, args)) => [own, &lifes, &regions(&args.concat())].concat(),
            None => regions(said),
        }
    }
    /// `T::Item` of a `trait Tr<'a, X>`, which has the list `l` so far, names neither that `'a` nor what is in `X`. In
    /// the trait and its impls these are the ones there; else a bound says them, see `Maker::projected`. Is nothing
    /// else unknown?
    fn fill_around(&mut self, t: Ty, start: u32, l: &mut [u32]) -> bool {
        let g = self.g;
        let Tk::Proj(it, _) = (if t.is_row() && mods(t) == 0 { g.tys[t] } else { Tk::Prim }) else {
            return false;
        };
        let (at, n) = (1 + g.own_life_count(it) as usize, g.trait_life_count(it) as usize);
        if l.len() <= at || l.len() < at + n || l[..at].contains(&UNKNOWN) {
            return false;
        }
        let of_self = g.tok(start) == kw(s::SELFTY);
        // Behind them are those of `Self`, which the header of the impl has.
        if of_self && l[at + n..].contains(&UNKNOWN) {
            let im = self.slo.rec.as_ref().unwrap().item;
            if let Some(p) = im.and_then(|im| self.own_header(im)) {
                let region = |x: &&u32| matches!(slot(**x), Slot::Region(_));
                let of: Vec<u32> = self.said_here(&p).iter().filter(region).copied().collect();
                if of.len() == l.len() - at - n {
                    l[at + n..].copy_from_slice(&of);
                }
            }
        }
        if of_self && n != 0 {
            let tr = g.trait_of(it);
            let c = self.slo.rec.as_ref().unwrap();
            let lifes = if c.item.is_some() {
                self.above_impl(tr).unwrap_or_default()
            } else {
                own_lifes(g, g.traits[tr].lt)
                    .into_iter()
                    .map(|name| {
                        let r = self.bound_by(name);
                        self.slo.rec.as_ref().unwrap().region(r, name)
                    })
                    .collect()
            };
            for (x, y) in l[at..at + n].iter_mut().zip(lifes) {
                *x = y;
            }
        }
        true
    }
    /// `dyn Call` of `trait Call = Fn(&u8) -> u8`: the text only says how long the object lives. What the alias leaves
    /// out is any lifetime at each call.
    fn object_of_alias(&self, t: Ty, l: &mut [u32], said: &[u32]) {
        let calls = !t.is_local()
            && mods(t) == 0
            && matches!(self.g.tys[t], Tk::Dyn(d, ..) if self.g.shape(d).0.is_some_and(is_fn_trait));
        if let (true, [own], [first, rest @ ..]) = (calls, said, l) {
            *first = *own;
            rest.fill(BOUND);
        }
    }
    /// How much has been recorded, for `record_constant`.
    pub(super) fn recorded_so_far(&self) -> Option<(usize, usize)> {
        self.slo
            .rec
            .as_ref()
            .filter(|_| self.marking)
            .map(|c| (c.l.len(), c.segs.len()))
    }
    /// A constant in a list of arguments was read. It has no lifetimes, but it counts; the types that were read for it,
    /// such as its own, do not.
    pub(super) fn record_constant(&mut self, before: Option<(usize, usize)>) {
        if let (Some(c), Some((l, segs))) = (&mut self.slo.rec, before) {
            c.l.truncate(l);
            c.segs.truncate(segs);
            c.segs.push((c.starts.len(), l, l));
        }
    }
    #[cold]
    #[track_caller]
    fn not_read(&mut self, t: Ty) {
        let q = self.g.srcpos(self.p);
        let m = format!(
            "the lifetimes in `{}` are not known ({}:{})",
            self.tn(t),
            self.g.cut(q).map_or("", |c| c.file.path),
            self.g.place(q).0
        );
        self.tl.known.unread.push((std::panic::Location::caller(), m));
    }
    /// What stands for the last arguments of `t` if the text at `at` leaves them out: the defaults, with the lifetimes
    /// and the arguments that are there.
    fn record_defaults(&mut self, t: Ty, at: usize) {
        let o = self.opened(t);
        if o.parts.is_empty() || o.open {
            return;
        }
        let Some(a) = self.adt_of(t) else { return };
        let mut said = self.slo.rec.as_ref().unwrap().l[at..].to_vec();
        // Where each argument begins.
        let mut starts = vec![o.n as usize];
        for t in o.parts.iter() {
            starts.push(starts.last().unwrap() + self.entries(*t));
        }
        let Some(n) = starts[..o.parts.len()].iter().position(|x| *x == said.len()) else {
            return;
        };
        for i in n..o.parts.len() {
            let (mut l, mut known) = (vec![], false);
            if let Some(p) = self.known_default(a, i as u32) {
                // What an argument has that stands for it was told, or kept back, where that was read.
                known = !p.l.contains(&UNKNOWN);
                let own = said[..o.n as usize].to_vec();
                let parts: Vec<_> = (0..i).map(|j| Some(said[starts[j]..starts[j + 1]].to_vec())).collect();
                l = self.put_types(&p, &own, &parts, &o.parts, 0).unwrap_or_default();
            }
            if l.len() != starts[i + 1] - starts[i] {
                known = false;
                l.clear();
                let mut tys = std::mem::take(&mut self.slo.rec.as_mut().unwrap().tys);
                self.unknown(o.parts[i], &mut l, &mut tys);
                self.slo.rec.as_mut().unwrap().tys = tys;
            }
            if !known && l.contains(&UNKNOWN) {
                self.not_read(t);
            }
            said.extend(l);
        }
        let c = self.slo.rec.as_mut().unwrap();
        c.l.truncate(at);
        c.l.extend(said);
    }
    /// What the list of ADT `a` says that parameter `i` of its types is if it is left out. `None`: nothing, or what is
    /// not known.
    fn known_default(&mut self, a: AdtId, i: u32) -> Option<Rc<Pat>> {
        if let Some(x) = self.tl.known.defaults.get(&(a, i)) {
            return x.clone();
        }
        self.tl.known.defaults.insert((a, i), None);
        let r = self
            .default_at(self.g.adts[a].gt, i)
            .and_then(|q| {
                self.read(|fx| {
                    fx.enter_adt(&fx.g.adts[a]);
                    fx.item_names(fx.g.adts[a].lt);
                    fx.p = q;
                    fx.ty_unsized();
                    let p = fx.recorded();
                    fx.end_record();
                    p
                })
            })
            .map(Rc::new);
        self.tl.known.defaults.insert((a, i), r.clone());
        r
    }
    /// The same of the list of trait `tr`, in which `Self` is not counted.
    pub(super) fn known_default_of_trait(&mut self, tr: TraitId, i: u32) -> Option<Rc<Pat>> {
        if let Some(x) = self.tl.known.defaults_of_traits.get(&(tr, i)) {
            return x.clone();
        }
        self.tl.known.defaults_of_traits.insert((tr, i), None);
        let g = self.g;
        let r = self.default_at(g.traits[tr].gt, i).and_then(|q| {
            self.read(|fx| {
                let x = &g.traits[tr];
                fx.enter_trait(tr, x);
                fx.item_names(x.lt);
                fx.p = q;
                fx.ty_unsized();
                let p = fx.recorded();
                fx.end_record();
                p
            })
        });
        let r = r.map(Rc::new);
        self.tl.known.defaults_of_traits.insert((tr, i), r.clone());
        r
    }
    /// The same for `type Item = &'a Self::Of;` in a trait.
    pub(super) fn known_default_of_item(&mut self, it: ATyId) -> Option<Rc<Pat>> {
        let g = self.g;
        let tr = g.trait_of(it);
        let (mut q, mut deep) = (g.atys[it].tok, 0);
        while deep > 0 || g.tok(q) != k::EQ {
            match g.tok(q) {
                k::LT => deep += 1,
                k::SHL => deep += 2,
                k::GT => deep -= 1,
                k::SHR => deep -= 2,
                k::SEMI | k::EOF => return None,
                _ => {}
            }
            q += 1;
        }
        self.read(|fx| {
            let x = &g.traits[tr];
            fx.enter_trait(tr, x);
            fx.item_names(x.lt);
            fx.p = q + 1;
            fx.ty_unsized();
            let p = fx.recorded();
            fx.end_record();
            Rc::new(p)
        })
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
    /// The trait of an object.
    pub(super) fn object_of(&self, t: Ty) -> Option<TraitId> {
        if t == Ty::NONE || mods(t) != 0 {
            return None;
        }
        let d = if t.is_local() {
            let Lt::Dyn(d, ..) = self.lk(t) else { return None };
            d
        } else {
            let Tk::Dyn(d, ..) = self.g.tys[t] else {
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
    /// The `impl Tr + 'a` of a `type Of<'a> = impl Tr + 'a` lives as long as it says, else as long as the lifetime of
    /// the alias, if that has one only. The same holds of what is in its associated types.
    fn captured_by_alias(&mut self, t: Ty, l: &mut [u32]) {
        let g = self.g;
        let c = self.slo.rec.as_ref().unwrap();
        let (Tk::Proj(it, _), (Maybe::<ATyId>::NONE, None, true)) = (g.tys[t.base()], c.opaques) else {
            return;
        };
        let start = g.atys[it].tok;
        let said = (start + 1..impl_end(g, start).0)
            .filter(|q| g.tok(*q).kind() == k::LIFE && (*q == start + 1 || g.tok(*q - 1) == k::PLUS))
            .map(|q| g.tok(q).payload())
            .collect::<Vec<_>>();
        let names: Vec<u32> = self.slo.binders[0].names.iter().map(|n| n.0).collect();
        let mut region = |name: u32| {
            if name == s::STATIC {
                return Some(STATIC);
            }
            self.bound_by(name).filter(|r| r.0 == 0).map(|r| r.1 + 1)
        };
        // What it captures of its types has slots of its own.
        let life = match (&said[..], &names[..]) {
            ([name], _) => region(*name),
            ([], []) => Some(STATIC),
            ([], [one]) => region(*one),
            ([], _) => Some(AMONG),
            _ => None,
        };
        if let Some(life) = life {
            l[..g.hidden_slots(it) as usize].fill(life);
        }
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
    /// How long the object at `at` lives, whose trait says `trait Tr<'a>: 'a`. `None`: that counts for nothing, as `'a`
    /// is any lifetime at each use of the signature.
    fn object_lives_for(&mut self, tr: TraitId, at: usize) -> Option<u32> {
        let i = self.trait_region(tr, 0);
        let c = self.slo.rec.as_ref().unwrap();
        let Some(x) = i.and_then(|i| c.l.get(at + 1 + i as usize).copied()) else {
            return Some(UNKNOWN);
        };
        let (list, wh) = c.fn_lists;
        let name = self.slo.binders[0]
            .names
            .iter()
            .find(|n| x != STATIC && n.1 == x - 1)
            .map(|n| n.0);
        let late = !c.body && name.is_some_and(|n| self.late_names(list, wh).contains(&n));
        (!late).then_some(if matches!(slot(x), Slot::Region(_)) { x } else { UNKNOWN })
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
            match self.g.tys[t.base()] {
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
    /// `Eq<C, &'a u8>` of `type Eq<C, T> = Both<C, <T as Expr>::Of>`: behind each associated type of the alias, `LATER`
    /// in `l`, come the lifetimes of what it is given.
    fn put_captured(&self, l: &mut Vec<u32>, alias: &Pat, parts: &[Vec<u32>]) {
        let given = alias.l.iter().filter_map(|x| match slot(*x) {
            Slot::Proj(i) => Some(alias.tys[i as usize]).filter(|t| self.g.hasp(*t)),
            _ => None,
        });
        let mut at = 0;
        for t in given {
            let Some(i) = l[at..].iter().position(|x| *x == LATER) else {
                return;
            };
            at += i + 1;
            let mut own = vec![];
            self.lifes_through(t, parts, &mut own);
            l.splice(at..at, own);
        }
    }
    /// The lifetimes in `t`, a type of an alias with these lists for its parameters.
    fn lifes_through(&self, t: Ty, parts: &[Vec<u32>], to: &mut Vec<u32>) {
        let g = self.g;
        let o = self.opened(t);
        match g.tys[t.base()] {
            Tk::Param(i) if o.open => {
                let part = parts.get(i as usize).into_iter().flatten();
                to.extend(part.filter(|x| matches!(slot(**x), Slot::Region(_))));
            }
            Tk::Proj(it, a) if o.open && g.atys[it].np == 0 => {
                for t in g.trargs(g.trait_of(it), &a) {
                    self.lifes_through(*t, parts, to);
                }
            }
            _ => {
                to.extend((0..o.n).map(|_| UNKNOWN));
                for t in o.parts {
                    self.lifes_through(t, parts, to);
                }
            }
        }
    }
    /// `t` is what an alias that is only an associated type, its entry `x`, stands for, with these lists for the
    /// parameters of the alias.
    fn said_of_lone(&mut self, t: Ty, x: Slot, alias: &Pat, parts: &[Vec<u32>]) -> Option<Vec<u32>> {
        let g = self.g;
        let Slot::Proj(i) = x else { return None };
        let Tk::Proj(it, a) = g.tys[alias.tys[i as usize].base()] else {
            return None;
        };
        if g.atys[it].np != 0 || g.is_hidden(it) || g.trait_life_count(it) != 0 {
            return None;
        }
        let mut own = vec![];
        for t in g.trargs(g.trait_of(it), &a) {
            let Tk::Param(i) = (if mods(*t) == 0 { g.tys[t.base()] } else { Tk::Prim }) else {
                return None;
            };
            own.extend(parts.get(i as usize)?.iter().filter(|x| matches!(slot(**x), Slot::Region(_))));
        }
        if own.len() as u32 != self.life_slots(t) {
            return None;
        }
        let c = self.slo.rec.as_mut().unwrap();
        c.tys.push(t);
        own.insert(0, PROJ | (c.tys.len() - 1) as u32);
        Some(own)
    }
    /// `Self`, `Self::Item` or an alias stood at `start`, up to the cursor: what the header of the impl, the item or
    /// the alias says. `said`: the lifetimes in the text itself, `parts`: those of its type arguments.
    fn said_elsewhere(
        &mut self,
        t: Ty,
        start: u32,
        alias: Option<AliasId>,
        said: &[u32],
        parts: &[Vec<u32>],
    ) -> Option<Vec<u32>> {
        let g = self.g;
        if g.tok(start) == kw(s::SELFTY) {
            let im = self.slo.rec.as_ref().unwrap().item?;
            if self.p == start + 1 {
                let p = self.own_header(im)?;
                return Some(self.said_here(&p));
            }
            // `Self::Item<'a>`: what it says of its own lifetimes.
            let own = self.p != start + 3;
            if own && !(g.tok(start + 3) == k::LT && g.skip_angles(start + 3) == self.p) {
                return None;
            }
            let (r, mut p) = self.read_item(im, g.tok(start + 2).payload(), false)?;
            if own {
                for x in &mut p.l {
                    if matches!(slot(*x), Slot::Region(x) if x > BOUND && x != UNKNOWN) {
                        *x = said.get((*x - BOUND - 1) as usize).copied().unwrap_or(UNKNOWN);
                    }
                }
            }
            let l = self.said_here(&p);
            if t != r && t.is_row() && mods(t) == 0 && matches!(g.tys[t], Tk::Proj(..)) {
                self.slo.rec.as_mut().unwrap().items.push((t, r));
            }
            return Some(l);
        }
        let a = self.known_alias(alias?)?;
        // Its lifetimes come first, all or none.
        let own = said.len().checked_sub(parts.iter().map(|p| p.len()).sum())?;
        let mut among = UNKNOWN;
        if a.0.l.contains(&AMONG) && own != 0 && !self.slo.rec.as_ref().unwrap().body {
            self.slo.binders[0].n += 1;
            among = self.slo.binders[0].n;
            let given = said[..own].iter().map(|x| (*x, among));
            self.slo.rec.as_mut().unwrap().among.extend(given);
        }
        let life = |x: u32| {
            if x == STATIC {
                return STATIC;
            }
            if x == AMONG {
                return among;
            }
            let i = a.1.iter().position(|n| n.1 + 1 == x);
            i.filter(|i| *i < own)
                .map_or(if x == BOUND { BOUND } else { UNKNOWN }, |i| said[i])
        };
        // Those that are left out have their defaults, as in `type Res<I, T, E = Error<I>>`.
        let a = (self.with_defaults(alias?, parts.len() as u32, &a.0), a.1.clone());
        let mut l = vec![];
        for x in &a.0.l {
            match slot(*x) {
                Slot::Region(x) => l.push(life(x)),
                Slot::Param(i) => l.extend(parts.get(i as usize).into_iter().flatten()),
                // An `impl Trait` in the alias.
                Slot::Proj(i) if !g.hasp(a.0.tys[i as usize]) => {
                    let c = self.slo.rec.as_mut().unwrap();
                    l.push(PROJ | c.tys.len() as u32);
                    c.tys.push(a.0.tys[i as usize]);
                }
                Slot::Proj(_) => l.push(LATER),
            }
        }
        let mut stay = None;
        if l.contains(&LATER) && !self.slo.rec.as_ref().unwrap().items.is_empty() {
            stay = self.put_items(alias?, &mut l, &a.0, &life, parts)?;
        }
        // `<A as Tr>::Item` of arguments without lifetimes can have none but `'static` in it.
        let any = |x: &u32| matches!(slot(*x), Slot::Region(x) if x >= BOUND);
        if l.contains(&LATER) && said.is_empty() && !g.hasp(t) && !l.iter().any(any) {
            return Some(vec![STATIC; self.life_slots(t) as usize]);
        }
        if l.contains(&LATER) && !g.hasp(t) {
            return self.said_by_arguments(alias?, &a.0, &life, parts);
        }
        // In a body `t` is what the item is, also with parameters in it.
        let known = l.contains(&LATER) && !matches!(g.tys[t.base()], Tk::Proj(..));
        if let Some(l) = known.then(|| self.said_by_arguments(alias?, &a.0, &life, parts)).flatten() {
            // Where items stay in `t`, the list of what they are may be as long by chance.
            let regions = l.iter().filter(|x| matches!(slot(**x), Slot::Region(_))).count();
            if l.len() == self.entries(t) && regions == self.own_slots(t) as usize {
                return Some(l);
            }
        }
        // `type Of<D, T> = <D as Tr>::Of<T>` with a parameter here for `T`: it stays a projection, with the slots of
        // what it is.
        if let (true, Some((it, args))) = (l.contains(&LATER), self.item_with_types(t)) {
            if let Some(is) = self.item_of_impl(it, args).filter(|is| *is != t) {
                let l = self.said_by_arguments(alias?, &a.0, &life, parts)?;
                self.slo.rec.as_mut().unwrap().items.push((t, is));
                return Some(l);
            }
        }
        // `type Id<T> = <T as Tr>::Id` for `&'a P` stays a projection, with the lifetimes of its arguments.
        if let ([x], true) = (&a.0.l[..], l.len() < self.entries(t)) {
            return self.said_of_lone(t, slot(*x), &a.0, parts);
        }
        if l.len() < self.entries(t) {
            self.put_captured(&mut l, &a.0, parts);
        }
        if l.len() != self.entries(t) {
            return None;
        }
        // An associated type of a parameter, as in `type Rest<U, N> = Array<<U as Sub<N>>::Output>`: for the arguments
        // here it is what `t` has at the same place.
        if l.contains(&LATER) {
            let mut own = Pat::default();
            match &stay {
                Some(stay) => {
                    let later = l.iter().filter(|x| **x == LATER).count();
                    if later != stay.len() {
                        return None;
                    }
                    own.tys = stay.iter().map(|x| x.1).collect();
                    let mut n = 0;
                    let number = |x: &u32| {
                        n += (*x == LATER) as u32;
                        PROJ | n.saturating_sub(1)
                    };
                    own.l = l.iter().map(number).collect();
                }
                None => self.unknown(t, &mut own.l, &mut own.tys),
            }
            let region = |x: &u32| matches!(slot(*x), Slot::Region(_));
            let plain = if parts.iter().flatten().any(region) {
                self.items_of_params(&a.0)
            } else {
                vec![]
            };
            let c = self.slo.rec.as_mut().unwrap();
            // In the order of the alias; those that came with an argument have a number of their own.
            let mut there =
                a.0.l
                    .iter()
                    .filter_map(|x| {
                        if let Slot::Proj(i) = slot(*x) {
                            Some(a.0.tys[i as usize])
                        } else {
                            None
                        }
                    })
                    .filter(|t| g.hasp(*t) && stay.as_ref().is_none_or(|l| l.iter().any(|x| x.0 == *t)));
            for (x, y) in l.iter_mut().zip(&own.l).filter(|x| *x.0 == LATER) {
                let Slot::Proj(i) = slot(*y) else { return None };
                let item = there.next();
                let of = item.and_then(|t| {
                    let said = a.0.of.iter().find(|x| x.ty == t);
                    // `<D as Tr>::Item` of an alias with a `&'a T` or `Self` for `D`.
                    said.cloned().or_else(|| plain.iter().find(|x| x.ty == t).cloned())
                });
                if let Some(of) = of {
                    // `Rest<'a, U>` of `type Rest<'b, T> = <&'b T as Tr<'b>>::Item`.
                    let pat = |p: &Pat| {
                        let mut l = vec![];
                        for x in &p.l {
                            match slot(*x) {
                                Slot::Region(x) => l.push(life(x)),
                                Slot::Param(i) => l.extend(parts.get(i as usize)?),
                                Slot::Proj(_) => return None,
                            }
                        }
                        Some(c.alone(l))
                    };
                    let args: Option<Vec<Pat>> = of.args.iter().map(pat).collect();
                    c.say_of(Of {
                        ty: own.tys[i as usize],
                        lifes: of.lifes.iter().map(|x| life(*x)).collect(),
                        args: args.unwrap_or_default(),
                    });
                }
                *x = PROJ | c.tys.len() as u32;
                c.tys.push(own.tys[i as usize]);
            }
        }
        Some(l)
    }
    /// The associated types of the impl that is read count as what they are, see `own_item`. So do those in the alias
    /// `p`, which are `LATER` in `l`. If there are any: the others, as the alias names them and for its arguments.
    fn put_items(
        &mut self,
        alias: AliasId,
        l: &mut Vec<u32>,
        p: &Pat,
        life: &impl Fn(u32) -> u32,
        parts: &[Vec<u32>],
    ) -> Option<Option<Vec<(Ty, Ty)>>> {
        let given = self.slo.rec.as_ref().unwrap().alias_args.clone();
        if given.len() != parts.len() {
            return Some(None);
        }
        let (given, parts) = self.with_default_parts(alias, given, parts.to_vec(), life)?;
        let (mut at, mut stay, mut any) = (0, vec![], false);
        for x in &p.l {
            let Slot::Proj(i) = slot(*x) else { continue };
            let ty = p.tys[i as usize];
            if !self.g.hasp(ty) {
                continue;
            }
            at += l[at..].iter().position(|x| *x == LATER)?;
            let now = self.g.subst(ty, &given);
            if self.g.opened(ty).n == 0 && self.own_item(now) != now {
                any = true;
                let is = if self.entries(now) == 0 {
                    vec![]
                } else {
                    let one = Pat { l: vec![PROJ], tys: vec![ty], of: p.of.clone() };
                    self.said_in_alias(&one, life, &parts, &given)?
                };
                let n = is.len();
                l.splice(at..at + 1, is);
                at += n;
            } else {
                stay.push((ty, now));
                at += 1;
            }
        }
        Some(any.then_some(stay))
    }
    /// The associated types in `p`, the type of an alias, of which that says nothing more than the types they are of.
    fn items_of_params(&mut self, p: &Pat) -> Vec<Of> {
        let mut l = vec![];
        for &ty in p.tys.iter().filter(|t| p.of.iter().all(|x| x.ty != **t)) {
            let Tk::Proj(it, args) = self.g.tys[ty.base()] else {
                continue;
            };
            let (args, more) = self.item_args(it, args);
            let of = self.g.trargs(self.g.trait_of(it), &args).iter().copied().chain(more);
            let args = of.map(|t| {
                let mut p = Pat::default();
                self.unknown(t, &mut p.l, &mut p.tys);
                p
            });
            l.push(Of { ty, lifes: vec![], args: args.collect() });
        }
        l
    }
    /// The type of an alias that is `p`, with associated types of its parameters in it that are known for the
    /// arguments, as in `Al<&'a u8>` with `type Al<T> = Option<<T as Tr>::Item>`. `life`: what its lifetimes are,
    /// `parts`: those in the arguments.
    fn said_by_arguments(
        &mut self,
        alias: AliasId,
        p: &Pat,
        life: &impl Fn(u32) -> u32,
        parts: &[Vec<u32>],
    ) -> Option<Vec<u32>> {
        let given = std::mem::take(&mut self.slo.rec.as_mut().unwrap().alias_args);
        if parts.len() > given.len() {
            return None;
        }
        let (given, parts) = self.with_default_parts(alias, given, parts.to_vec(), life)?;
        self.said_in_alias(p, life, &parts, &given)
    }
    /// The types `given` to an alias and their lists `parts`, and behind them what the alias has by itself for the
    /// rest.
    fn with_default_parts(
        &mut self,
        alias: AliasId,
        given: Vec<Ty>,
        mut parts: Vec<Vec<u32>>,
        life: &impl Fn(u32) -> u32,
    ) -> Option<(Vec<Ty>, Vec<Vec<u32>>)> {
        let given = self.with_default_types(alias, given)?;
        while let Some(x) = self.alias_default(alias, parts.len() as u32) {
            let l = self.said_in_alias(&x, life, &parts, &given)?;
            parts.push(l);
        }
        Some((given, parts))
    }
    /// The list of `p`, a type in the text of an alias, for the arguments `given`, which have the lists `parts`.
    fn said_in_alias(
        &mut self,
        p: &Pat,
        life: &impl Fn(u32) -> u32,
        parts: &[Vec<u32>],
        given: &[Ty],
    ) -> Option<Vec<u32>> {
        let g = self.g;
        let put_in = |l: &[u32]| {
            let mut r = vec![];
            for x in l {
                match slot(*x) {
                    Slot::Region(x) => r.push(life(x)),
                    Slot::Param(i) => r.extend(parts.get(i as usize)?),
                    Slot::Proj(_) => return None,
                }
            }
            Some(r)
        };
        let (mut l, mut at) = (vec![], 0);
        while let Some(x) = p.l.get(at) {
            at += 1;
            let Slot::Proj(i) = slot(*x) else {
                l.extend(put_in(&[*x])?);
                continue;
            };
            let t = p.tys[i as usize];
            let (0, Tk::Proj(it, args)) = (mods(t), g.tys[t.base()]) else {
                return None;
            };
            // Its own lifetimes, as in `<D as Data>::Value<'a>`, come behind it.
            let n = g.opened(t).n as usize;
            let mut lent = put_in(p.l.get(at..at + n)?)?;
            lent.truncate(g.own_life_count(it) as usize);
            at += n;
            // Those of its trait, and then its own, as in `<D as Shape>::Of<I>`.
            let (args, more) = self.item_args(it, args);
            let mut types = g.trargs(g.trait_of(it), &args).to_vec();
            let of_trait = types.len();
            types.extend(more);
            // What the alias says of its lifetimes, if there are any but those of the parameters.
            let of = p.of.iter().find(|x| x.ty == t);
            let mut pats = vec![];
            for (i, t) in types.iter().enumerate() {
                let mut own = Pat::default();
                match of {
                    Some(of) => own = of.args.get(i)?.clone(),
                    None => self.unknown(*t, &mut own.l, &mut own.tys),
                }
                // `<<S as System>::In as Input>::Inner<'a>` has one in another.
                pats.push(self.said_in_alias(&own, life, parts, given)?);
            }
            let lifes: Vec<u32> = of.map_or(vec![], |of| of.lifes.iter().map(|x| life(*x)).collect());
            let types: Vec<Ty> = types.iter().map(|t| self.nz(g.subst(*t, given))).collect();
            let more = types[of_trait..].iter().copied().zip(pats.split_off(of_trait)).collect();
            l.extend(self.by_impl(it, &types[..of_trait], &lifes, pats, &lent, more, 0)?);
        }
        Some(l)
    }
    /// `t` as the projection that it stays in a signature, if it has types of its own.
    fn item_with_types(&self, t: Ty) -> Option<(ATyId, Ty)> {
        match self.g.tys[t.base()] {
            Tk::Proj(it, a) if mods(t) == 0 && self.g.atys[it].np != 0 => Some((it, a)),
            _ => None,
        }
    }
    /// The types `l` that an alias is given, and those that it has by itself for the rest.
    fn with_default_types(&mut self, alias: AliasId, mut l: Vec<Ty>) -> Option<Vec<Ty>> {
        let x = &self.g.aliases[alias];
        if l.len() < x.np as usize {
            l = self.read(|fx| {
                fx.reset();
                fx.defaults(x.gt, x.module, None, &mut l);
                l
            })?;
        }
        Some(l)
    }
    /// What impls say that associated types within `t` are, which stay projections in signatures.
    fn items_within(&mut self, t: Ty) {
        if t.is_local() || self.slo.rec.as_ref().unwrap().items.iter().any(|x| x.0 == t) {
            return;
        }
        if let (0, Tk::Proj(it, a)) = (mods(t), self.g.tys[t.base()]) {
            // One with lifetimes of its own has been read as it stands: `Self::Of<'_>`.
            if !self.g.is_hidden(it)
                && self.g.own_life_count(it) == 0
                && self.g.trait_life_count(it) + self.g.captured_in(it, a) != 0
            {
                if let Some(is) = self.item_of_impl(it, a).filter(|is| *is != t) {
                    self.slo.rec.as_mut().unwrap().items.push((t, is));
                }
            }
            return;
        }
        for t in self.g.opened(t).parts {
            self.items_within(t);
        }
    }
    /// `Self::Item` for a `&'a T` is a type without any lifetimes there, as in `type Item = T::Item`.
    fn said_by_none(&mut self, t: Ty, it: ATyId, a: Ty) -> Option<Vec<u32>> {
        if !t.is_row() || mods(t) != 0 || !matches!(self.g.tys[t], Tk::Proj(..)) || self.life_slots(t) == 0 {
            return None;
        }
        // Or the type it is of is such an item: `<<&'a T as Tr>::Item as Other>::Of`.
        let is = self.item_of_impl(it, a).unwrap_or_else(|| self.known_here(t));
        if is == t || self.life_slots(is) != 0 {
            return None;
        }
        let mut p = Pat::default();
        self.unknown(is, &mut p.l, &mut p.tys);
        self.slo.rec.as_mut().unwrap().items.push((t, is));
        Some(self.said_here(&p))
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
    /// `<&'a T as Tr>::Item`, which stays what it is, has the lifetimes that are in its text.
    fn said_by_itself(&mut self, t: Ty, start: u32, said: &[u32]) -> Option<Vec<u32>> {
        let there = matches!(self.g.tok(start), k::LT | k::SHL) && t.is_row() && mods(t) == 0;
        let Tk::Proj(it, a) = (if there { self.g.tys[t] } else { Tk::Prim }) else {
            return None;
        };
        // One without slots may still have something said of it: see `keep_said`. One with types of its own has them
        // beside those of the trait.
        if self.g.is_hidden(it) || self.life_slots(t) == 0 || self.g.atys[it].np != 0 {
            return None;
        }
        // For the arguments of an impl it is another type, that has these.
        self.keep_said(t, it, a, start, said);
        let tr = self.g.trait_of(it);
        let types = self.g.trargs(tr, &a).to_vec();
        let own = match self.split_said(tr, &types, said) {
            Some((lifes, args)) => [lifes, args.concat()].concat(),
            None => said.to_vec(),
        };
        let own: Vec<u32> = own.into_iter().filter(|x| matches!(slot(*x), Slot::Region(_))).collect();
        if own.len() as u32 != self.life_slots(t) {
            return None;
        }
        let c = self.slo.rec.as_mut().unwrap();
        c.tys.push(t);
        Some(std::iter::once(PROJ | (c.tys.len() - 1) as u32).chain(own).collect())
    }
    /// `<Q as Tr<'a>>::Item` stays a projection `t`: what is said of it. `said`: the lifetimes in `Q` and behind it.
    fn keep_said(&mut self, t: Ty, it: ATyId, a: Ty, start: u32, said: &[u32]) {
        let g = self.g;
        let tr = g.trait_of(it);
        if !matches!(g.tok(start), k::LT | k::SHL) || mods(t) != 0 || !t.is_row() || !matches!(g.tys[t], Tk::Proj(..)) {
            return;
        }
        let (a, more) = self.item_args(it, a);
        let types = g.trargs(tr, &a).to_vec();
        let Some((lifes, mut args)) = self.split_said(tr, &types, said) else {
            return;
        };
        // Behind those of the trait come the lifetimes of the item itself and then its types.
        let at = lifes.len() + args.iter().map(Vec::len).sum::<usize>() + g.own_life_count(it) as usize;
        args.extend(self.split_own(more, said, at).into_iter().map(|x| x.1));
        if lifes.is_empty() && !args.iter().flatten().any(|x| matches!(slot(*x), Slot::Region(_))) {
            return;
        }
        let c = self.slo.rec.as_mut().unwrap();
        let args = args.into_iter().map(|l| c.alone(l)).collect();
        c.say_of(Of { ty: t, lifes, args });
    }
    /// What the trait of the associated type `it` is given, and what its own list is, as in `T::Of<U>`: `a` has both.
    pub(super) fn item_args(&self, it: ATyId, a: Ty) -> (Ty, Vec<Ty>) {
        if self.g.atys[it].np == 0 {
            return (a, vec![]);
        }
        let l = self.g.tuple_of(a);
        (l[0], self.g.tuple_of(l[1]).to_vec())
    }
    /// The own types of an associated type, each with its list, which are in `said` from `at` on.
    fn split_own(&self, types: Vec<Ty>, said: &[u32], mut at: usize) -> Vec<(Ty, Vec<u32>)> {
        types
            .into_iter()
            .map_while(|t| {
                let n = self.entries(t);
                let l = said.get(at..at + n)?;
                at += n;
                Some((t, l.to_vec()))
            })
            .collect()
    }
    /// The lifetimes of `Tr` and the lists of `Q` and `X`, of those in `<Q as Tr<'a, X>>`: these stand behind `Q`.
    fn split_said(&mut self, tr: TraitId, types: &[Ty], said: &[u32]) -> Option<(Vec<u32>, Vec<Vec<u32>>)> {
        let g = self.g;
        let (mut at, mut lifes, mut args) = (0, vec![], Vec::<Vec<u32>>::new());
        for (i, t) in types.iter().enumerate() {
            // `<&'a T as Add>::Output`: what is left out is `Self`.
            if i != 0 && at == said.len() && *t == types[0] {
                args.push(args[0].clone());
                continue;
            }
            let n = self.entries(*t);
            // Another default, as in `trait Tr<'n, T, G = &'n T>`.
            if i != 0 && n != 0 && at == said.len() {
                let p = self.default_of_trait(tr, i as u32 - 1)?;
                let parts: Vec<_> = args.iter().cloned().map(Some).collect();
                args.push(self.put_types(&p, &lifes, &parts, types, 0).filter(|l| l.len() == n)?);
                continue;
            }
            args.push(said.get(at..at + n)?.to_vec());
            at += n;
            if i == 0 {
                lifes = said[at..].iter().copied().take(g.lifes_of(g.traits[tr].lt).len()).collect();
                at += lifes.len();
            }
        }
        Some((lifes, args))
    }
    /// What the list of the trait `tr` says that its parameter `i` is if it is left out.
    fn default_of_trait(&mut self, tr: TraitId, i: u32) -> Option<Pat> {
        let q = self.default_at(self.g.traits[tr].gt, i)?;
        self.read(|fx| {
            let x = &fx.g.traits[tr];
            fx.enter_trait(tr, x);
            fx.item_names(x.lt);
            fx.p = q;
            fx.ty_unsized();
            let p = fx.recorded();
            fx.end_record();
            p
        })
    }
    /// `Self::Item` or `<Q as Tr<..>>::Item` stood at `start`, the associated type `it` of a trait with the arguments
    /// `a`: what the impl of that says. `said`: the lifetimes in `Q` and `Tr<..>`.
    fn said_by_impl(&mut self, t: Ty, it: ATyId, a: Ty, start: u32, said: &[u32]) -> Option<Vec<u32>> {
        let g = self.g;
        let x = &g.atys[it];
        if a.is_local() || g.is_hidden(it) {
            return None;
        }
        let (of, more) = self.item_args(it, a);
        let types = g.trargs(x.of.expect_trait(), &of).to_vec();
        // In a trait no impl says what `Self::Item` is.
        if self.is_param(types[0]) && g.tok(start) == kw(s::SELFTY) {
            return None;
        }
        self.assume_own();
        // `<Self as Tr<Self::Item>>::Of` in the impl that says what `Item` is; also in a default, `&'a Self::Item`.
        let types: Vec<Ty> = types.iter().map(|t| self.own_items(*t)).collect();
        let (mut pats, mut at) = (vec![], 0);
        let lifes;
        if matches!(g.tok(start), k::LT | k::SHL) {
            (lifes, pats) = self.split_said(x.of.expect_trait(), &types, said)?;
            at = lifes.len() + pats.iter().map(Vec::len).sum::<usize>();
        } else {
            for (i, t) in types.iter().enumerate() {
                let im = self
                    .slo
                    .rec
                    .as_ref()
                    .unwrap()
                    .item
                    .filter(|_| i == 0 && g.tok(start) == kw(s::SELFTY));
                let p = match im {
                    Some(im) => self.own_header(im)?,
                    None => {
                        let mut p = Pat::default();
                        self.unknown(*t, &mut p.l, &mut p.tys);
                        p
                    }
                };
                pats.push(self.said_here(&p));
            }
            lifes = self.above_impl(x.of.expect_trait()).unwrap_or_default();
        }
        let of_item = g.own_life_count(it) as usize;
        let own = said.get(at..at + of_item).unwrap_or(&[]);
        let more = self.split_own(more, said, at + of_item);
        let l = self.by_impl(it, &types, &lifes, pats, own, more, 0)?;
        if l.contains(&UNKNOWN) {
            self.not_read(t);
        }
        // With parameters in it the type itself may still be the projection, with the slots of what it is.
        if t.is_row() && mods(t) == 0 && matches!(g.tys[t], Tk::Proj(..)) {
            let is = self.item_of_impl(it, a)?;
            self.slo.rec.as_mut().unwrap().items.push((t, is));
        }
        Some(l)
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
        let args =
            p.of.iter_mut()
                .flat_map(|o| o.lifes.iter_mut().chain(o.args.iter_mut().flat_map(|a| &mut a.l)));
        for x in p.l.iter_mut().chain(args) {
            if (1..=lent.len() as u32).contains(&x.wrapping_sub(BOUND)) {
                *x = of_impl + (*x - BOUND);
            }
        }
        self.put_types(&p, &own, &parts, &params, depth)
    }
    /// What `F` gives by the bound `F: Fn(A) -> B` of the impl that is read, if `t` is that.
    fn given_by_own(&mut self, t: Ty) -> Option<Vec<u32>> {
        let g = self.g;
        let Tk::Proj(it, args) = g.tys[t.base()] else {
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
        let Tk::FnPtr(e, _) = g.tys[who.base()] else {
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
                    let Tk::Proj(it, a) = g.tys[p.tys[i as usize].base()] else {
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
                    let said = p.of.iter().find(|x| x.ty == p.tys[i as usize]);
                    let (a, more) = self.item_args(it, a);
                    let of_trait = g.trargs(g.trait_of(it), &a).to_vec();
                    let n = of_trait.len();
                    let (mut types, mut pats) = (vec![], vec![]);
                    for (i, t) in of_trait.into_iter().chain(more).enumerate() {
                        let mut q = Pat::default();
                        match said.and_then(|x| x.args.get(i)) {
                            Some(x) => q = x.clone(),
                            None => self.unknown(t, &mut q.l, &mut q.tys),
                        }
                        pats.push(self.put_types(&q, own, parts, params, depth + 1)?);
                        types.push(self.nz(g.subst(t, params)));
                    }
                    // The lifetimes of its trait: what is written of them, else what the slots say.
                    let mut lifes: Vec<u32> = said.map_or(Some(vec![]), |x| x.lifes.iter().map(life).collect())?;
                    lifes.resize(g.trait_life_count(it) as usize, UNKNOWN);
                    for (x, y) in lifes.iter_mut().zip(around).filter(|(x, _)| **x == UNKNOWN) {
                        *x = *y;
                    }
                    if stays {
                        // `<Ph<&'a T> as Tr>::Item`: a body may know which impl it is.
                        let same = matches!(g.tys[now.base()], Tk::Proj(x, _) if mods(now) == 0 && x == it);
                        if same && pats.iter().flatten().any(|x| matches!(slot(*x), Slot::Region(_))) {
                            let c = self.slo.rec.as_mut().unwrap();
                            let args = pats.into_iter().map(|l| c.alone(l)).collect();
                            c.say_of(Of { ty: now, lifes, args });
                        }
                        continue;
                    }
                    // `<T::S as Us<T>>::Am<'n>`: its own lifetimes, those of the trait, and those in the types.
                    let o = self.g.opened(now);
                    let same = matches!(g.tys[now.base()], Tk::Proj(x, _) if mods(now) == 0 && x == it);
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
    /// What `f` takes of the part of the impl, with the numbers that the lifetimes have here.
    fn with_part<R>(&mut self, f: impl FnOnce(&ImplPart, &mut Renumber) -> R) -> R {
        let c = self.slo.rec.as_mut().unwrap();
        let (part, to) = c.part.take().unwrap();
        let mut own = Renumber { to, from: &part.names, binder: &mut self.slo.binders[0] };
        let r = f(&part, &mut own);
        let to = own.to;
        self.slo.rec.as_mut().unwrap().part = Some((part, to));
        r
    }
    /// The names in the list at `q` get their numbers in the order in which they are declared there.
    fn number_list(&mut self, q: u32) {
        if q & !GC == 0 {
            return;
        }
        let b = &mut self.slo.binders[0];
        for name in own_lifes(self.g, q & !GC) {
            if let Some(n) = b.names.iter_mut().find(|n| n.0 == name && n.1 == NONE) {
                n.1 = b.n;
                b.n += 1;
            }
        }
    }
    /// The lifetimes of the type in the header of impl `im`.
    pub(super) fn own_header(&mut self, im: usize) -> Option<Pat> {
        if self.slo.rec.as_ref().unwrap().me.is_none() && self.slo.rec.as_ref().unwrap().part.is_some() {
            let p = self.with_part(|p, own| own.pat(&p.me));
            self.slo.rec.as_mut().unwrap().me = Some(p);
        }
        if self.slo.rec.as_ref().unwrap().me.is_none() {
            let x = self.g.impl_at(im);
            // The fn may have a parameter with the name of the type: `impl Hash for H<'_> { fn hash<H: Hasher>(..) }`.
            let mut n = 0;
            if x.gt & !GC != 0 {
                self.g.generics(x.gt, |_, _| n += 1);
            }
            let own = self.psc.split_off(self.psc.len().min(n));
            let r = self.read_at(if x.for_tok != 0 { x.for_tok + 1 } else { x.ty_tok });
            self.psc.truncate(n);
            self.psc.extend(own);
            let (_, p) = r?;
            self.slo.rec.as_mut().unwrap().me = Some(p);
        }
        self.slo.rec.as_ref().unwrap().me.clone()
    }
    /// The associated type `name` in impl `im`. The lifetimes in its own list are `BOUND + 1` and up. If types are
    /// there, too, these are parameters behind those of the impl, but `None` unless `types`.
    fn read_item(&mut self, im: usize, name: u32, types: bool) -> Option<(Ty, Pat)> {
        let g = self.g;
        let list = self.item_type(im, name)?;
        if g.tok(list) == k::EQ {
            return self.read_at(list + 1);
        }
        let q = g.skip_angles(list);
        // Glued to what ends the list, as in `type Item<'a>=&'a u8;`.
        if g.tok(list) != k::LT || !matches!(g.tok(q), k::EQ | k::GE | k::SHREQ) {
            return None;
        }
        if !types && (list..q).any(|q| g.tok(q).kind() == k::IDENT) {
            return None;
        }
        let around = self.psc.len();
        g.generics(list, |name, at| {
            let t = Ty::param(self.psc.len() as u32);
            let c = if g.tok(at - 1) == kw(s::CONST) {
                self.cpar_ty(at)
            } else {
                cgen::NO_CONST
            };
            self.psc.push((name, t, c));
        });
        let (marking, bound) = (self.marking, std::mem::replace(&mut self.slo.rec.as_mut().unwrap().bound, true));
        self.binder(false);
        self.bind_names(list);
        self.number_in_order();
        // `S::Of` in `type X<S: Tr> = S::Of` is found by the bounds here.
        let gat = std::mem::replace(&mut self.gat, list);
        let r = self.read_at(q + 1);
        self.gat = gat;
        self.slo.binders.pop();
        self.psc.truncate(around);
        self.slo.rec.as_mut().unwrap().bound = bound;
        self.marking = marking;
        r
    }
    /// The names of the last binder have numbers as they are written, so that they are those of the arguments.
    fn number_in_order(&mut self) {
        let b = self.slo.binders.last_mut().unwrap();
        for (i, n) in b.names.iter_mut().enumerate() {
            n.1 = i as u32;
        }
        b.n = b.names.len() as u32;
    }
    /// The list of `p` for the type that is being read, which gets its types.
    fn said_here(&mut self, p: &Pat) -> Vec<u32> {
        let mut l = vec![];
        let c = self.slo.rec.as_mut().unwrap();
        put_behind(&mut l, &mut c.tys, p);
        for x in &p.of {
            c.say_of(x.clone());
        }
        l
    }
    /// What the type at `q` says, outside of the text that is being read.
    fn read_at(&mut self, q: u32) -> Option<(Ty, Pat)> {
        let p = std::mem::replace(&mut self.p, q);
        let b = &mut self.slo.binders[0];
        let (inputs, elides) = (b.inputs.clone(), std::mem::replace(&mut b.elides, ARGS));
        let was = std::mem::replace(&mut self.marking, true);
        // The cursor may be within a `>>`.
        let half = std::mem::take(&mut self.half);
        let c = self.slo.rec.as_mut().unwrap();
        let (n, tys, of, starts, segs) = (
            c.l.len(),
            std::mem::take(&mut c.tys),
            std::mem::take(&mut c.of),
            std::mem::take(&mut c.starts),
            std::mem::take(&mut c.segs),
        );
        let t = self.ty_unsized();
        (self.p, self.half) = (p, half);
        self.marking = was;
        let b = &mut self.slo.binders[0];
        (b.inputs, b.elides) = (inputs, elides);
        let c = self.slo.rec.as_mut().unwrap();
        (c.starts, c.segs) = (starts, segs);
        Some((
            t,
            Pat {
                l: c.l.split_off(n),
                tys: std::mem::replace(&mut c.tys, tys),
                of: std::mem::replace(&mut c.of, of),
            },
        ))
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
        self.slo.rec = Some(Box::new(Record { item, own: usize::MAX, ..Default::default() }));
    }
    /// The same for an ADT with the lifetimes at `lt`, with numbers in the order of the list, so that they are those of
    /// the arguments.
    fn item_names(&mut self, lt: u32) {
        self.start_record(&[lt], None);
        self.number_in_order();
    }
    /// Where names at `q` in the body are looked up: a block may have items of its own.
    fn module_at(&self, q: u32) -> u32 {
        let around = |m: &&(u32, u32, u32)| (m.0..m.1).contains(&q);
        self.tl
            .written
            .iter()
            .rev()
            .find(around)
            .or_else(|| self.tl.mods.iter().find(around))
            .map_or(self.module, |m| m.2)
    }
    /// The type at `q` in the body of a fn with these lifetimes.
    /// `own`: one that is left out gets a number of its own, behind those of the fn.
    pub(super) fn known_at(&mut self, q: u32, sig: &Sig, own: bool) -> Option<Pat> {
        self.known_type_at(q, sig, own).map(|x| x.1)
    }
    /// The same, and the type itself.
    pub(super) fn known_type_at(&mut self, q: u32, sig: &Sig, own: bool) -> Option<(Ty, Pat)> {
        let (p, old, marking, module) = (self.p, std::mem::take(&mut self.slo), self.marking, self.module);
        // The last type may have ended within a `>>`.
        let half = std::mem::take(&mut self.half);
        self.module = self.module_at(q);
        let im = if self.cur.is_none() {
            0
        } else {
            self.g.fns[self.cur.unwrap()].imp
        };
        self.start_record(&[], im.checked_sub(1).map(|i| i as usize));
        self.slo.rec.as_mut().unwrap().me = sig.me.clone();
        let b = &mut self.slo.binders[0];
        b.names = sig.names.iter().map(|n| (n.0, n.1 - 1)).collect();
        b.n = sig.n - 1;
        if own {
            b.elides = ARGS;
        }
        self.slo.rec.as_mut().unwrap().body = true;
        self.p = q;
        // The type is to say which lifetimes it binds itself.
        self.marking = true;
        let r = guard(|| (self.ty_unsized(), self.recorded()));
        let r = self.heard(r);
        (self.p, self.slo, self.marking, self.module, self.half) = (p, old, marking, module, half);
        r
    }
    /// Numbers also the names that no type has, as a body may name them: how many lifetimes there are, with `'static`.
    pub(super) fn number_names(&mut self) -> u32 {
        let b = &mut self.slo.binders[0];
        for n in &mut b.names {
            if n.1 == NONE {
                n.1 = b.n;
                b.n += 1;
            }
        }
        b.n + 1
    }
    /// The names of the item, each with its number in a `Sig`.
    pub(super) fn names_read(&self) -> Vec<(u32, u32)> {
        self.slo.binders[0]
            .names
            .iter()
            .filter(|n| n.1 != NONE)
            .map(|n| (n.0, n.1 + 1))
            .collect()
    }
    /// The trait at `q` in the body of a fn with these lifetimes, and what it is given.
    pub(super) fn known_ask(&mut self, q: u32, sig: &Sig) -> Option<Ask> {
        let (p, old, marking, module) = (self.p, std::mem::take(&mut self.slo), self.marking, self.module);
        // The last type may have ended within a `>>`.
        let half = std::mem::take(&mut self.half);
        self.module = self.module_at(q);
        self.start_record(&[], None);
        let b = &mut self.slo.binders[0];
        (b.names, b.n) = (sig.names.iter().map(|n| (n.0, n.1 - 1)).collect(), sig.n - 1);
        self.slo.rec.as_mut().unwrap().body = true;
        self.p = q;
        let r = guard(|| self.ask(Ty::NONE));
        let r = self.heard(r).flatten();
        (self.p, self.slo, self.marking, self.module, self.half) = (p, old, marking, module, half);
        r
    }
    pub(super) fn end_record(&mut self) -> Vec<(u32, u32)> {
        let names = std::mem::take(&mut self.slo.binders[0].names);
        self.marking = false;
        self.slo = Default::default();
        names
    }
    /// The type that was read since `at`.
    pub(super) fn recorded(&mut self) -> Pat {
        let c = self.slo.rec.as_mut().unwrap();
        c.segs.clear();
        Pat {
            l: std::mem::take(&mut c.l),
            tys: std::mem::take(&mut c.tys),
            of: std::mem::take(&mut c.of),
        }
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
    /// The bounds of the `impl Trait` at `start`, which is `ITSELF` in them, in the result of fn `f` with this
    /// signature, that are on traits which are given something.
    pub(super) fn asks_at(&mut self, start: u32, f: FnId, sig: &Sig) -> Vec<Ask> {
        let fun = &self.g.fns[f];
        self.read(|fx| {
            fx.enter_fn(fun);
            fx.start_record(&[], fun.imp.checked_sub(1).map(|i| i as usize));
            let c = fx.slo.rec.as_mut().unwrap();
            (c.opaques, c.me) = ((fun.opaques, fun.of_trait(), true), sig.me.clone());
            let b = &mut fx.slo.binders[0];
            (b.names, b.n) = (sig.names.iter().map(|n| (n.0, n.1 - 1)).collect(), sig.n - 1);
            // `'_` is what it is in the result.
            if let Some(x) = sig.left_out {
                (b.elides, b.inputs, fx.marking) = (super::slots::OUT, vec![x], true);
            }
            let mut l = vec![];
            fx.read_bounds(&[(start, Some(ITSELF))], &mut vec![], &mut vec![], Some(&mut l));
            l
        })
        .unwrap_or_default()
    }
    /// What the text of the `impl Trait` numbered `it`, in the result of a fn with this signature, says of the types in
    /// `G::item_types`.
    pub(super) fn known_hidden(&mut self, it: ATyId, sig: &Sig) -> Rc<Vec<Pat>> {
        if let Some(x) = self.tl.known.hidden.get(&it) {
            return x.clone();
        }
        let g = self.g;
        let x = &g.atys[it];
        let mut asks = g.fn_that_hides(it).map_or(vec![], |f| self.asks_at(x.tok, f, sig));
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
    pub(super) fn known_alias(&mut self, a: AliasId) -> Option<Rc<(Pat, Vec<(u32, u32)>)>> {
        if let Some(x) = self.tl.known.aliases.get(&a) {
            return x.clone();
        }
        let r = self.read(|fx| {
            let x = fx.g.aliases[a];
            fx.reset();
            (fx.p, fx.module) = (x.tok, x.module);
            // `T::Residual` in it is found by the bounds on its parameters.
            fx.pl = x.gt;
            let end = if x.gt != 0 { fx.g.skip_angles(x.gt & !GC) } else { 0 };
            fx.wh = if fx.g.tok(end) == kw(s::WHERE) { end } else { 0 };
            fx.generics(x.gt & !GC, 0, false);
            fx.start_record(&[x.lt], None);
            fx.slo.rec.as_mut().unwrap().opaques.2 = true;
            fx.ty_unsized();
            let p = fx.recorded();
            Rc::new((p, fx.end_record()))
        });
        self.tl.known.aliases.insert(a, r.clone());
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
        self.read(|fx| {
            fx.reset();
            fx.module = x.module;
            fx.generics(x.gt & !GC, 0, false);
            fx.start_record(&[x.lt], None);
            fx.p = q;
            fx.ty_unsized();
            let p = fx.recorded();
            fx.end_record();
            p
        })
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
    /// The trait in the header of impl `x` for `me`: each lifetime that is left out there is one of its own.
    pub(super) fn trait_of_header(&mut self, x: &Impl, me: Ty) -> Option<Ask> {
        let was = std::mem::replace(&mut self.slo.binders[0].elides, ARGS);
        let r = self.read_ask(x.ty_tok, me);
        self.slo.binders[0].elides = was;
        r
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
        } else if self.reads_trees() {
            self.known_by_trees(f)
        } else {
            let im = (fun.imp as usize).checked_sub(1);
            self.read_in(fun.module, |fx| fx.read_lifetimes(fun, im)).flatten().map(Rc::new)
        };
        self.tl.known.sigs.insert(f, r.clone());
        if said::Reading::now() == said::Reading::Both {
            if let Some(old) = &r {
                self.compare_sig(f, old);
            }
        }
        r
    }
    /// What `f` finds out where the open types of `p`, and what is said of them, are there already. Those that come are
    /// put to them.
    pub(super) fn with_types<R>(&mut self, p: &mut Pat, f: impl FnOnce(&mut Self) -> R) -> R {
        let c = self.slo.rec.as_mut().unwrap();
        (c.tys, c.of) = (std::mem::take(&mut p.tys), std::mem::take(&mut p.of));
        let r = f(self);
        let c = self.slo.rec.as_mut().unwrap();
        (p.tys, p.of) = (std::mem::take(&mut c.tys), std::mem::take(&mut c.of));
        r
    }
    /// What the bounds of the impl say, for the signature `r` of a fn in it. It was read for another one.
    fn bounds_of_part(&mut self, r: &mut Sig) {
        let (whose, lasting, items) = self.with_part(|p, own| {
            r.outlives.extend(own.pairs(&p.outlives));
            r.types.extend(own.types(&p.types));
            r.asks.extend(p.asks.iter().map(|a| own.ask(a)));
            let whose: Vec<Of> = p.whose.iter().map(|x| own.of(x)).collect();
            let lasting: Vec<_> = p.lasting.iter().map(|x| (x.0, own.list(&x.1), own.region(x.2))).collect();
            (whose, lasting, p.items.clone())
        });
        let c = self.slo.rec.as_mut().unwrap();
        c.whose.extend(whose);
        c.lasting.extend(lasting);
        for x in items {
            if c.items.iter().all(|y| y.0 != x.0) {
                c.items.push(x);
            }
        }
    }
    /// Keeps what impl `im` with the list at `list` says for the other fns in it: `r` is the signature of the first.
    fn keep_part(&mut self, im: usize, list: u32, mut part: ImplPart, r: &Sig) {
        let g = self.g;
        let Some(me) = r.me.clone() else { return };
        let mine = if list & !GC == 0 {
            vec![]
        } else {
            own_lifes(g, list & !GC)
        };
        let names = self.names_read();
        part.names = names.into_iter().filter(|n| mine.contains(&n.0)).collect();
        (part.me, part.of_impl) = (me, r.of_impl.clone());
        // Those that are about a parameter of the fn itself are not of the impl.
        let (mut np, gt) = (0, g.impl_at(im).gt);
        if gt & !GC != 0 {
            g.generics(gt, |_, _| np += 1);
        }
        let about_impl = |t: Ty| {
            let mut l = vec![];
            g.params_in(t, &mut l);
            l.iter().all(|i| *i < np)
        };
        let items = &self.slo.rec.as_ref().unwrap().items;
        part.items = items.iter().filter(|x| about_impl(x.0) && about_impl(x.1)).copied().collect();
        self.tl.known.parts.insert(im, Rc::new(part));
    }
    fn read_lifetimes(&mut self, fun: &Func, im: Option<usize>) -> Option<Sig> {
        let g = self.g;
        self.enter_fn(fun);
        let end = self.p + self.t().payload();
        self.p += 1;
        let own = match im {
            Some(i) => g.impl_at(i).lt,
            None if fun.of_trait().is_some() => g.traits[fun.home.expect_trait()].lt,
            None => 0,
        };
        let mine = if fun.gt != 0 { fun.gt } else { own_list(g, fun.sig) };
        self.start_record(&[own, mine], im);
        let c = self.slo.rec.as_mut().unwrap();
        c.opaques = (fun.opaques, fun.of_trait(), false);
        c.fn_lists = (mine & !GC, g.find_where(end + 1));
        c.part = im
            .and_then(|i| self.tl.known.parts.get(&i))
            .map(|p| (p.clone(), HashMap::default()));
        let part_known = c.part.is_some();
        self.slot_args();
        let (mut r, mut me) = (Sig::default(), None);
        while self.p < end {
            if self.t() == k::HASH {
                self.param_attrs(end);
                continue;
            }
            let q = self.p;
            if r.params.is_empty() && fun.has_self {
                self.record_here();
                let amp = self.eat(k::AND);
                let named = amp && self.t().kind() == k::LIFE;
                self.p += named as u32;
                if amp {
                    let name = if named {
                        g.tok(self.p - 1).payload()
                    } else {
                        s::UNDERSCORE
                    };
                    me = Some(Input::new(self.slot(name), name, 0));
                }
                self.eat(kw(s::MUT));
                if !self.eat(kw(s::SELF)) {
                    return None;
                }
                let p = if self.eat(k::COLON) {
                    self.recorded();
                    let from = self.p;
                    let t = self.ty_unsized();
                    let p = self.recorded();
                    let mut l = vec![];
                    // Under the name of an alias it does not count as `self`.
                    let name = self.adt_of(fun.self_ty).map(|a| g.adts[a].name);
                    if name.is_none()
                        || (from..self.p).any(|q| {
                            g.tok(q) == kw(s::SELFTY) || Some(g.tok(q).payload()) == name && g.tok(q).kind() == k::IDENT
                        })
                    {
                        self.refs_to_self(t, &p.l, fun.self_ty, &mut l);
                    }
                    // Else only the other parameters count.
                    if l.is_empty() {
                        self.slo.binders[0].inputs.clear();
                    }
                    if let [x] = l[..] {
                        me = match slot(x) {
                            Slot::Region(STATIC) => Some(Input::Static),
                            Slot::Region(x) if x < BOUND => Some(Input::Own(x - 1)),
                            _ => me,
                        };
                    }
                    p
                } else {
                    let mut p = self.recorded();
                    if im.is_some() {
                        let me = self.own_header(im?)?;
                        put_behind(&mut p.l, &mut p.tys, &me);
                        p.of = me.of;
                    } else {
                        self.unknown(fun.self_ty, &mut p.l, &mut p.tys);
                    }
                    p
                };
                let c = self.slo.rec.as_mut().unwrap();
                c.starts.clear();
                c.segs.clear();
                r.params.push(p);
            } else {
                // In edition 2015 a fn of a trait may leave the name out.
                if g.colon(self.p, end) {
                    self.skip_to(k::COLON);
                    self.p += 1;
                }
                if self.t() == k::DOT2 {
                    break;
                }
                // `f: for<'a> fn(&'a u8) -> <T as Tr<'a>>::Out`: which one it binds is where in `Out` is known only by
                // this text, so it is kept as in a bound.
                let code = [s::FOR, s::FN, s::UNSAFE, s::EXTERN].map(kw).contains(&self.t());
                self.slo.rec.as_mut().unwrap().bound = code;
                self.ty_unsized();
                self.slo.rec.as_mut().unwrap().bound = false;
                r.params.push(self.recorded());
            }
            if !self.eat(k::COMMA) && self.p != end || self.p == q {
                return None;
            }
        }
        self.p = end + 1;
        if self.t() == k::ARROW {
            self.p += 1;
            self.slo.rec.as_mut().unwrap().opaques.2 = true;
            self.slot_out();
            if let Some(x) = me {
                self.slo.binders[0].inputs = vec![x];
            }
            if let [x] = self.slo.binders[0].inputs[..] {
                r.left_out = Some(x);
            }
            self.ty_unsized();
            r.ret = self.recorded();
        }
        if fun.asyn {
            r.out = Some(std::mem::take(&mut r.ret));
            self.unknown(fun.ret, &mut r.ret.l, &mut r.ret.tys);
        }
        self.slot_done();
        let heads = [
            own.max(fun.igt & !GC),
            mine,
            match im {
                Some(i) => {
                    let x = g.impl_at(i);
                    g.find_where(x.for_tok.max(x.ty_tok))
                }
                None => fun.of_trait().map_or(0, |t| g.find_where(g.traits[t].tok)),
            },
            g.find_where(end + 1),
        ];
        let own_where = heads[3];
        let mut heads: Vec<(u32, Option<Ty>)> = heads
            .into_iter()
            .map(|q| (q, None))
            .chain(self.slo.rec.as_ref().unwrap().impls.iter().map(|x| (x.0, Some(x.1))))
            .collect();
        // One in a bound of a parameter is one more parameter, as those of the arguments are.
        self.slo.rec.as_mut().unwrap().opaques.2 = false;
        let before = self.slo.rec.as_ref().unwrap().impls.len();
        let mut part = ImplPart::default();
        if im.is_some() {
            self.number_list(own);
            if !part_known {
                self.read_bounds(&[heads[0], heads[2]], &mut part.outlives, &mut part.types, Some(&mut part.asks));
                let c = self.slo.rec.as_ref().unwrap();
                (part.whose, part.lasting) = (c.whose.clone(), c.lasting.clone());
                r.outlives.extend_from_slice(&part.outlives);
                r.types.extend_from_slice(&part.types);
                r.asks.extend_from_slice(&part.asks);
            } else {
                self.bounds_of_part(&mut r);
            }
            heads.remove(2);
            heads.remove(0);
        }
        self.read_bounds(&heads, &mut r.outlives, &mut r.types, Some(&mut r.asks));
        let more: Vec<_> = self.slo.rec.as_ref().unwrap().impls[before..]
            .iter()
            .map(|x| (x.0, Some(x.1)))
            .collect();
        self.read_bounds(&more, &mut r.outlives, &mut r.types, Some(&mut r.asks));
        (r.asks, r.whole) = std::mem::take(&mut r.asks).into_iter().partition(|a| a.own.is_empty());
        self.by_traits(fun, &mut r.types);
        // Of what the impl is for holds what its type asks, even if no parameter has it.
        if let Some(p) = im.and_then(|i| self.own_header(i)) {
            if !part_known {
                self.implied(fun.self_ty, &p.l, &p.tys, &mut part.implied.0, &mut part.implied.1);
            }
            r.me = Some(p);
        }
        r.n = self.number_names();
        // Also what the arguments of the trait in the header ask.
        if let Some(x) = im.map(|i| g.impl_at(i)).filter(|x| x.for_tok != 0 && !part_known) {
            r.of_impl = self.trait_of_header(x, fun.self_ty);
            r.n = self.slo.binders[0].n + 1;
            for (t, p) in r.of_impl.iter().flat_map(|a| a.types.iter().zip(&a.args)) {
                self.implied(*t, &p.l, &p.tys, &mut part.implied.0, &mut part.implied.1);
            }
        }
        if part_known {
            let (of_impl, outlives, types) = self.with_part(|p, own| {
                let of_impl = p.of_impl.as_ref().map(|a| own.ask(a));
                (of_impl, own.pairs(&p.implied.0), own.types(&p.implied.1))
            });
            r.of_impl = of_impl;
            r.n = self.slo.binders[0].n + 1;
            r.outlives.extend(outlives);
            r.types.extend(types);
        } else if let Some(i) = im {
            r.outlives.extend_from_slice(&part.implied.0);
            r.types.extend_from_slice(&part.implied.1);
            self.keep_part(i, own, part, &r);
        }
        r.of = std::mem::take(&mut self.slo.rec.as_mut().unwrap().whose);
        r.lasting = std::mem::take(&mut self.slo.rec.as_mut().unwrap().lasting);
        r.outlives.append(&mut self.slo.rec.as_mut().unwrap().among);
        r.names = self.names_read();
        r.hides = self.slo.rec.as_mut().unwrap().hides.take();
        if let Some(h) = &mut r.hides {
            h.all |= !fun.home.is_own() && !h.uses;
        }
        if let Some(tr) = fun.of_trait() {
            let a = self.own_trait(tr, &r);
            r.asks.push(a);
        }
        Some(self.finish_sig(fun, r, mine & !GC, own_where))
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
        let types: Vec<Ty> = g
            .tylist
            .slice(fun.params as usize, fun.nparams as usize)
            .iter()
            .copied()
            .chain([fun.ret])
            .collect();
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
        let Tk::Proj(it, a) = (if mods(t) == 0 { g.tys[t] } else { Tk::Prim }) else {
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
            if let (Tk::Param(i), Some(y)) = (g.tys[who.base()], ask.lifes.get((life as usize).wrapping_sub(1))) {
                types.extend(at(i).filter(|_| mods(who) == 0).map(|t| (t, *y)));
            }
        }
    }
    /// `A: 'a` in the list or the `where` of the trait `tr<'a, A>`, with the number that `'a` has in its list.
    fn lasting_params(&mut self, tr: TraitId) -> Vec<(Ty, u32)> {
        self.read(|fx| {
            let x = &fx.g.traits[tr];
            fx.enter_trait(tr, x);
            fx.item_names(x.lt);
            let (mut outlives, mut types) = (vec![], vec![]);
            // `trait Tr: Up<Item: 'static>` says it, too.
            let own = if fx.g.tok(x.tok) == k::COLON { x.tok } else { 0 };
            let heads = [(x.lt.max(x.gt & !GC), None), (own, Some(t::PARAM0)), (fx.g.find_where(x.tok), None)];
            fx.read_bounds(&heads, &mut outlives, &mut types, None);
            types
        })
        .unwrap_or_default()
    }
    /// `T: 'a`, if there is a `T::Of<'a>` in `p` and `type Of<'a> where Self: 'a`.
    fn self_outlives(&self, p: &Pat, types: &mut Vec<(Ty, u32)>) {
        let g = self.g;
        for (i, x) in p.l.iter().enumerate() {
            let Slot::Proj(j) = slot(*x) else { continue };
            let t = p.tys[j as usize];
            let Tk::Proj(it, a) = (if t.is_row() && mods(t) == 0 { g.tys[t] } else { Tk::Prim }) else {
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
        let Tk::Proj(it, a) = (if t.is_row() && mods(t) == 0 { g.tys[t] } else { Tk::Prim }) else {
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
    /// What the `impl Trait` at `start`, up to the cursor, says of what it hides.
    fn read_hides(&mut self, start: u32) {
        let g = self.g;
        let uses = (start..self.p).find(|q| g.tok(*q) == kw(s::USE));
        let all = uses.is_none() && g.edition_of(start) >= "2024";
        let mut h = Hides { all, uses: uses.is_some(), ..Default::default() };
        let (mut deep, mut own) = (0, start);
        for q in start..self.p {
            match g.tok(q) {
                k::LT => deep += 1,
                k::SHL => deep += 2,
                k::GT => deep -= 1,
                k::SHR => deep -= 2,
                // What `Fn(&T) -> &T` leaves out is its own, any at each call.
                t if t.kind() == k::LP && matches!(g.tok(q - 1), x if x.kind() == k::IDENT || x == kw(s::FN)) => {
                    own = own.max(fn_type_end(g, q))
                }
                k::AND if q < own && g.tok(q + 1).kind() != k::LIFE => {}
                t if q < own && t == s::UNDERSCORE << 6 | k::LIFE => {}
                k::AND if g.tok(q + 1).kind() != k::LIFE => {
                    if let Some((0, i)) = self.bound_by(s::UNDERSCORE) {
                        h.may.push(i + 1);
                    }
                }
                t if t.kind() == k::LIFE => {
                    let Some((0, i)) = self.bound_by(t.payload()) else {
                        if t.payload() == s::STATIC && deep == 0 {
                            h.outlives.push(STATIC);
                        }
                        continue;
                    };
                    if uses.is_none_or(|u| q > u) {
                        h.may.push(i + 1);
                    }
                    if deep == 0 && (g.tok(q - 1) == k::PLUS || q == start + 1) {
                        h.outlives.push(i + 1);
                    }
                }
                t if (t.kind() == k::IDENT
                    || matches!(t.kind(), k::KW)
                        && matches!(t.payload(), s::CRATE | s::SUPER | s::SELF)
                        && g.tok(q + 1) == k::PATH)
                    && q >= own
                    && self.leaves_out(q) =>
                {
                    if let Some((0, i)) = self.bound_by(s::UNDERSCORE) {
                        h.may.push(i + 1);
                    }
                }
                // `impl Into<Self>` names all that the type of the impl has.
                t if t == kw(s::SELFTY) && q >= own => {
                    let im = self.slo.rec.as_ref().unwrap().item;
                    let me = im.and_then(|im| self.own_header(im));
                    for x in me.iter().flat_map(|p| &p.l) {
                        if matches!(slot(*x), Slot::Region(x) if x != STATIC && x < BOUND) {
                            h.may.push(*x);
                        }
                    }
                }
                _ => {}
            }
        }
        if self.outlives_any(start) {
            h.outlives = vec![STATIC];
        }
        let c = self.slo.rec.as_mut().unwrap();
        // With several it is not known which hides what.
        if let Some(l) = &c.hides {
            h.all |= l.all;
            h.uses &= l.uses;
            h.may.extend(&l.may);
            h.outlives.clear();
        }
        c.hides = Some(h);
    }
    /// Has it a bound as `for<'a> Tr<'a>`, with a `trait Tr<'a>: 'a`? Then it outlives all.
    fn outlives_any(&mut self, start: u32) -> bool {
        let g = self.g;
        (start..self.p).any(|q| {
            if g.tok(q) != kw(s::FOR) || g.tok(q + 1) != k::LT || g.tok(q + 2).kind() != k::LIFE {
                return false;
            }
            let (any, name) = (g.tok(q + 2), g.skip_angles(q + 1));
            if g.tok(name).kind() != k::IDENT || g.tok(name + 1) != k::LT || g.tok(name + 2) != any {
                return false;
            }
            let at = std::mem::replace(&mut self.p, name + 1);
            let of = guard(|| self.tpath(g.tok(name)));
            self.p = at;
            let Some(tr) = of.ok().filter(|x| dk(*x) == d::TRAIT) else {
                return false;
            };
            let own = g.traits[TraitId::at(di(tr) as u32)].lt;
            if own == 0 {
                return false;
            }
            let end = g.skip_angles(own);
            g.tok(end) == k::COLON && g.tok(end + 1) == g.tok(own + 1)
        })
    }
    /// Does the path that begins at `q` name a type or trait with lifetimes, and leave these out?
    fn leaves_out(&mut self, q: u32) -> bool {
        let g = self.g;
        let sym = g.tok(q).payload();
        if g.tok(q - 1) == k::PATH || g.tok(q + 1) == k::EQ || self.psc.iter().any(|x| x.0 == sym) {
            return false;
        }
        let at = std::mem::replace(&mut self.p, q + 1);
        let of = guard(|| self.tpath(g.tok(q))).map_or(0, |x| match dk(x) {
            d::TRAIT => g.traits[TraitId::at(di(x) as u32)].lt,
            d::ALIAS => g.aliases[AliasId::of(x)].lt,
            d::TYPE => self.adt_of(x.ty()).map_or(0, |a| g.adts[a].lt),
            _ => 0,
        });
        let end = std::mem::replace(&mut self.p, at);
        !g.lifes_of(of).is_empty() && !(g.tok(end) == k::LT && g.tok(end + 1).kind() == k::LIFE)
    }
    /// `impl Trait` at `start` in a signature that was read before.
    #[cold]
    pub(super) fn impl_known(&mut self, start: u32) -> Ty {
        let g = self.g;
        (self.p, self.half) = impl_end(g, start);
        // One within another was numbered with that.
        if let Some(x) = self.slo.rec.as_ref().unwrap().impls.iter().find(|x| x.0 == start) {
            return x.1;
        }
        let (last, tr, ret) = self.slo.rec.as_ref().unwrap().opaques;
        // An alias has neither: what its `impl Trait` hides is asked of the fns that define it.
        let alias = ret && last.is_none() && tr.is_none();
        if ret && !alias {
            self.read_hides(start);
        }
        let n = self.psc.len() as u32;
        if !ret {
            let t = Ty::param(n);
            self.psc.push((opaque::NONAME, t, cgen::NO_CONST));
            self.slo.rec.as_mut().unwrap().impls.push((start, t));
            // Those in its bounds are read later, but have the next numbers, as `impl_ty` gave them.
            for q in (start + 1..self.p).filter(|q| g.tok(*q) == kw(s::IMPL)) {
                let t = Ty::param(self.psc.len() as u32);
                self.psc.push((opaque::NONAME, t, cgen::NO_CONST));
                self.slo.rec.as_mut().unwrap().impls.push((q, t));
            }
            return t;
        }
        if let Some(tr) = tr {
            // As `ret_ty` made it.
            let own: Vec<Ty> = (g.traits[tr].np as u32..n).map(|i| Ty::param(i)).collect();
            let mut args = self.identity(tr);
            if !own.is_empty() {
                let own = g.intern_tuple(&own);
                args = g.intern_tuple(&[args, own]);
            }
            // One in a bound of the parameters is no type of the trait.
            let Some(it) = self.ret_at(tr, start) else {
                fail(start, "an opaque type that is not known")
            };
            return g.intern(Tk::Proj(it, args));
        }
        let mut found = last.get();
        while let Some(it) = found.filter(|it| g.atys[*it].tok != start) {
            found = g.atys[it].before();
        }
        if alias {
            found = g.all(&g.atys).find(|i| g.atys[*i].tok == start && g.opaque(*i));
        }
        let Some(it) = found else {
            fail(start, "an opaque type that is not known");
        };
        let own: Vec<Ty> = (0..n).map(|i| Ty::param(i)).collect();
        g.intern(Tk::Proj(it, g.intern_tuple(&own)))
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
            if matches!(g.tys[fun.self_ty], Tk::Param(_)) {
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
    /// `'a: 'b + 'c` and `T: .. + 'a` in the lists of parameters and the `where`s at `heads`, and of the `impl Trait`
    /// that is the parameter there.
    pub(super) fn read_bounds(
        &mut self,
        heads: &[(u32, Option<Ty>)],
        out: &mut Vec<(u32, u32)>,
        types: &mut Vec<(Ty, u32)>,
        mut asks: Option<&mut Vec<Ask>>,
    ) {
        let g = self.g;
        for &(q, param) in heads {
            let q = q & !GC;
            if q == 0 {
                continue;
            }
            let list = g.tok(q) == k::LT;
            let end = if list { g.skip_angles(q) } else { NONE };
            // `item`: in `Trait<Item: ..>`. `own`: it is said of `Self` in an impl.
            let mut own = false;
            // `fors`: the `for` before what is bound, as in `where for<'a> F: Fn(&'a T)`.
            let (mut p, mut deep, mut who, mut head, mut item, mut fors) =
                (q + 1, 0, param.map(Ok), param.is_none(), false, 0);
            // Those of the type that is bound, if it is more than a name.
            let (mut lifes, mut said) = (vec![], None);
            while p < end {
                // The first bound of an `impl Trait` stands behind the `impl`.
                let before = if param.is_some() && p == q + 1 {
                    k::PLUS
                } else {
                    g.tok(p - 1)
                };
                // `F: [const] Fn(&T)` and `F: (Fn(&T))` say the same as without these.
                while deep == 0 && matches!(before, k::COLON | k::PLUS) {
                    p += match g.tok(p).kind() {
                        k::LB => g.tok(p).payload() + 1,
                        k::LP => 1,
                        _ => break,
                    };
                }
                let t = g.tok(p);
                if let (0, true, false, true) = (deep, head, list, asks.is_some()) {
                    // `where Vec<T>: From<&'a T>`
                    if let Some((t, q, l, of_it)) = self.whose(p, fors) {
                        (who, head, p, lifes, said) = (Some(Ok(t)), false, q + 1, l, of_it);
                        continue;
                    }
                }
                if let (0, Some(Ok(who)), Some(asks), k::COLON | k::PLUS) = (deep, who, &mut asks, before) {
                    if let Some(a) = self.read_ask_for(fors, p, who) {
                        self.bounds_of_items(fors, &a, asks);
                        asks.push(Ask { own: lifes.clone(), said: said.clone(), ..a });
                    } else if let (false, Some(tr)) = (lifes.is_empty(), self.trait_at(p)) {
                        // `where &'a T: Tr`
                        asks.push(Ask { own: lifes.clone(), ..Ask::plain(who, tr) });
                    }
                    let item = mods(who) == 0 && matches!(g.tys[who.base()], Tk::Proj(..));
                    if fors == 0 && !lifes.is_empty() && !item && self.lasting_trait(p) {
                        out.extend(lifes.iter().filter(|x| **x != STATIC && **x < BOUND).map(|x| (*x, STATIC)));
                    }
                }
                match t.kind() {
                    k::COMMA | k::RP | k::RB | k::GT | k::SHR | k::GE | k::SHREQ if param.is_some() && deep <= 0 => {
                        break
                    }
                    k::KW if param.is_some() && t == kw(s::WHERE) => break,
                    k::LC | k::SEMI | k::EOF if !list => break,
                    k::LP | k::LB | k::LC | k::NTO => {
                        p += t.payload() + 1;
                        head = false;
                        continue;
                    }
                    k::HASH if deep == 0 && head => {
                        p = g.generic_attrs(p);
                        continue;
                    }
                    k::KW if deep == 0 && head && t == kw(s::FOR) => {
                        fors = p;
                        p = g.skip_angles(p + 1);
                        continue;
                    }
                    k::LT => deep += 1,
                    k::SHL => deep += 2,
                    k::GT => deep -= 1,
                    k::SHR => deep -= 2,
                    k::COMMA if deep == 0 => {
                        (who, head, own, fors) = (None, true, false, 0);
                        (lifes, said) = (vec![], None);
                        p += 1;
                        continue;
                    }
                    k::IDENT if deep > 0 && g.tok(p + 1) == k::COLON => item = true,
                    k::COMMA => item = false,
                    // It is said of an associated type: of which one is not kept.
                    k::LIFE if deep > 0 && item && matches!(g.tok(p - 1), k::COLON | k::PLUS) => {
                        let to = self.bound_by(t.payload());
                        types.push((Ty::NONE, self.slo.rec.as_ref().unwrap().region(to, t.payload())));
                    }
                    k::LIFE if deep == 0 && head => who = Some(Err(t.payload())),
                    // Not that of a pointer, as in `F: Fn() -> &'static T`.
                    k::LIFE if deep == 0 && matches!(before, k::COLON | k::PLUS) => {
                        let to = self.bound_by(t.payload());
                        let to = self.slo.rec.as_ref().unwrap().region(to, t.payload());
                        // `Vec<&'b T>: 'a` says it of `'b` and of `T`.
                        let item = |t: Ty| mods(t) == 0 && matches!(g.tys[t.base()], Tk::Proj(..));
                        if let Some(Ok(t)) = who.filter(|w| !lifes.is_empty() && w.is_ok_and(item)) {
                            // Which says nothing of `'b` in `T::Item<'b>: 'a`.
                            self.slo.rec.as_mut().unwrap().lasting.push((t, lifes.clone(), to));
                        } else if let (Some(Ok(t)), 0) = (who, fors) {
                            out.extend(lifes.iter().filter(|x| **x != STATIC && **x < BOUND).map(|x| (*x, to)));
                            self.held_by(t, &mut |t| types.push((t, to)));
                        }
                        match who {
                            Some(Err(a)) => {
                                let a = self.bound_by(a);
                                if let Some((0, a)) = a {
                                    out.push((a + 1, to));
                                }
                            }
                            // `<T as Tr>::Item: 'a` is said of what that is, if it is known.
                            Some(Ok(t)) => {
                                types.push((self.nz_or(t), to));
                                if item(t) {
                                    self.params_live(t, to, types);
                                }
                            }
                            None if own => self.own_outlives(to, out, types),
                            None => types.push((Ty::NONE, to)),
                        }
                    }
                    // A constant lives for ever: `struct A<const N: usize>`, `&'a A<N>`.
                    k::KW if deep == 0 && head && t == kw(s::CONST) => {
                        if let Some(x) = self.psc.iter().find(|x| x.0 == g.tok(p + 1).payload()) {
                            types.push((x.1, STATIC));
                        }
                    }
                    k::IDENT | k::KW if deep == 0 && head && g.tok(p + 1) == k::COLON => {
                        who = self
                            .psc
                            .iter()
                            .find(|x| x.0 == t.payload() && x.2 == cgen::NO_CONST)
                            .map(|x| Ok(x.1));
                        own = who.is_none() && t == kw(s::SELFTY);
                    }
                    _ => {}
                }
                head = false;
                p += 1;
            }
        }
    }
    /// The trait that the bound at `q` names.
    fn trait_at(&mut self, q: u32) -> Option<TraitId> {
        if !matches!(self.g.tok(q).kind(), k::IDENT | k::PATH) {
            return None;
        }
        let at = std::mem::replace(&mut self.p, q + 1);
        let tr = guard(|| self.tpath(self.g.tok(q)));
        let tr = self.heard(tr);
        self.p = at;
        tr.filter(|x| dk(*x) == d::TRAIT).map(|x| TraitId::at(di(x) as u32))
    }
    /// Is the bound at `q` a trait whose types live for ever, as `Any` is?
    fn lasting_trait(&mut self, q: u32) -> bool {
        self.trait_at(q).is_some_and(|tr| self.trait_lives(tr, 0) == 1)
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
    /// The type at `q` in a `where`, if it is more than a parameter, where the `:` behind it is, and its lifetimes.
    /// `fors`: where a `for<..>` before it is, or 0.
    fn whose(&mut self, q: u32, fors: u32) -> Option<(Ty, u32, Vec<u32>, Option<Pat>)> {
        let g = self.g;
        // `T: Tr`, but not `Id: Tr` with a `struct Id`.
        let param = |t: u32| t == kw(s::SELFTY) || self.psc.iter().any(|x| x.0 == t.payload());
        if !matches!(g.tok(q).kind(), k::IDENT | k::PATH | k::LP | k::LB | k::AND | k::ANDAND | k::LT | k::SHL)
            && g.tok(q) != kw(s::SELFTY)
            || g.tok(q + 1) == k::COLON && param(g.tok(q))
        {
            return None;
        }
        let (at, half, marking) = (self.p, (self.half, self.halfo), self.marking);
        (self.p, self.half, self.halfo) = (q, false, false);
        // Its list is of no use, but what it says of projections is.
        let of = std::mem::take(&mut self.slo.rec.as_mut().unwrap().of);
        // The names of a `for<..>` count in the order of their use, so only a single one is the same in the bound.
        let one = fors == 0 || own_lifes(g, fors + 1).len() == 1;
        if fors != 0 {
            self.binder(false);
            self.slo.rec.as_mut().unwrap().bound = true;
            self.p = fors;
            self.for_lifetimes();
            self.p = q;
        }
        self.marking = true;
        let t = guard(|| self.ty_unsized());
        let t = self.heard(t);
        let end = self.p;
        self.slo.binders.truncate(1);
        let c = self.slo.rec.as_mut().unwrap();
        c.starts.clear();
        c.bound = false;
        let pat = self.recorded();
        let (said, more) = (&pat.l, pat.of.clone());
        let c = self.slo.rec.as_mut().unwrap();
        c.of = of;
        c.whose.extend(more);
        (self.p, self.half, self.halfo, self.marking) = (at, half.0, half.1, marking);
        let t = t.filter(|t| g.tok(end) == k::COLON && !t.is_local())?;
        if self.life_slots(t) == 0 {
            let is = self.nz_or(t);
            // `<Ph<&'a T> as Tr>::Item` may be read as what it is.
            let region = |x: &u32| matches!(slot(*x), Slot::Region(x) if x != UNKNOWN);
            let told = |p: &Pat| !p.of.is_empty() || p.l.iter().any(region);
            return Some((is, end, vec![], Some(pat).filter(|p| is == t && told(p))));
        }
        // Only if all of them are known, and it is not itself an associated type.
        let own: Vec<u32> = said.iter().copied().filter(|x| matches!(slot(*x), Slot::Region(_))).collect();
        // Of these only `T::Item<'a>` as such, and `<T::Item<'a> as Id>::Same: 'b`, see `Regions::lasting_items`.
        let lives = own.len() == 1 && g.tok(end + 1).kind() == k::LIFE;
        let item = mods(t) == 0 && matches!(g.tys[t.base()], Tk::Proj(_, a) if lives || !g.hasj(a));
        // What the text of an associated type leaves out is filled in later, see `fill_whole`.
        let known = match g.tys[t.base()] {
            Tk::Proj(it, _) if item => g.own_life_count(it) as usize,
            _ => own.len(),
        };
        let known = !own.iter().take(known).any(|x| *x == UNKNOWN);
        let whole = one && own.len() as u32 == self.life_slots(t) && known && (item || !g.hasj(t));
        whole.then_some((t, end, own, None))
    }
    /// `Self: 'to` in an impl.
    fn own_outlives(&mut self, to: u32, out: &mut Vec<(u32, u32)>, types: &mut Vec<(Ty, u32)>) {
        let Some(p) = self.slo.rec.as_ref().unwrap().item.and_then(|i| self.own_header(i)) else {
            return types.push((Ty::NONE, to));
        };
        for x in &p.l {
            match slot(*x) {
                Slot::Region(x) if x >= BOUND => {}
                Slot::Region(x) => out.push((x, to)),
                Slot::Param(i) => types.push((Ty::param(i), to)),
                Slot::Proj(_) => types.push((Ty::NONE, to)),
            }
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
    /// The bound at `q`, if it is on a trait that is given something.
    pub(super) fn read_ask(&mut self, q: u32, who: Ty) -> Option<Ask> {
        self.read_ask_for(0, q, who)
    }
    /// The same behind the `for<..>` at `fors`, if that is not 0.
    fn read_ask_for(&mut self, fors: u32, mut q: u32, who: Ty) -> Option<Ask> {
        let g = self.g;
        // `F: (Fn(u8) -> u8)`.
        while g.tok(q).kind() == k::LP {
            q += 1;
        }
        let mut p = if g.tok(q) == kw(s::FOR) {
            g.skip_angles(q + 1)
        } else {
            q
        };
        // `[const] Tr<'a>`
        if g.tok(p).kind() == k::LB {
            p += g.tok(p).payload() + 1;
        }
        while matches!(g.tok(p).kind(), k::IDENT | k::KW | k::PATH) && g.tok(p) != kw(s::WHERE) {
            p += 1;
        }
        // `V: Into<<T as Tr<'a>>::Item>`
        if p == q || !matches!(g.tok(p), k::LT | k::SHL) && g.tok(p).kind() != k::LP {
            return None;
        }
        let (at, half) = (self.p, (self.half, self.halfo));
        (self.p, self.half, self.halfo) = (q, false, false);
        let marking = self.marking;
        self.binder(false);
        self.slo.rec.as_mut().unwrap().bound = true;
        if fors != 0 {
            self.p = fors;
            self.for_lifetimes();
            self.p = q;
        }
        self.slo.rec.as_mut().unwrap().items_bound.clear();
        let r = guard(|| self.ask(who));
        let r = self.heard(r).flatten();
        self.slo.binders.truncate(1);
        self.marking = marking;
        let c = self.slo.rec.as_mut().unwrap();
        c.bound = false;
        c.starts.clear();
        self.recorded();
        (self.p, self.half, self.halfo) = (at, half.0, half.1);
        r
    }
    /// What the bound `a`, which was read last, says of its associated types: `S: System<In: Input<Of = &'a u8>>` is
    /// `S: System` and `S::In: Input<Of = &'a u8>`.
    fn bounds_of_items(&mut self, fors: u32, a: &Ask, asks: &mut Vec<Ask>) {
        let g = self.g;
        if a.who == Ty::NONE {
            return self.slo.rec.as_mut().unwrap().items_bound.clear();
        }
        let x = &g.traits[a.tr];
        let types: Vec<Ty> = std::iter::once(a.who).chain(a.types.iter().copied()).collect();
        for (name, colon, own) in std::mem::take(&mut self.slo.rec.as_mut().unwrap().items_bound) {
            let Some(it) = x.t0.run(x.nt).find(|i| g.atys[*i].name == name) else {
                continue;
            };
            let of = g.intern(Tk::Proj(it, self.args_of_trait(&types)));
            // Which lifetimes there are in `<&'a T as Tr>::Item` is not kept.
            if self.life_slots(of) as usize != own.len() {
                continue;
            }
            let end = self.arg_end(colon);
            let mut q = colon;
            while q < end {
                if let Some(a) = self.read_ask_for(fors, q + 1, of) {
                    self.bounds_of_items(fors, &a, asks);
                    asks.push(Ask { own: own.clone(), ..a });
                } else if let (false, Some(tr)) = (own.is_empty(), self.trait_at(q + 1)) {
                    asks.push(Ask { own: own.clone(), ..Ask::plain(of, tr) });
                }
                q = self.next_bound(q + 1, end);
            }
        }
    }
    /// Where the next `+` of the list of bounds from `q` to `end` is, or `end`.
    fn next_bound(&self, mut q: u32, end: u32) -> u32 {
        let g = self.g;
        while q < end && g.tok(q) != k::PLUS {
            q = match g.tok(q) {
                k::LT => g.skip_angles(q),
                t if matches!(t.kind(), k::LP | k::LB | k::LC | k::NTO) => q + t.payload() + 1,
                _ => q + 1,
            };
        }
        q.min(end)
    }
    /// Where the argument at `q` of a list ends: at the comma or the `>` behind it.
    fn arg_end(&self, mut q: u32) -> u32 {
        let mut deep = 0;
        loop {
            match self.g.tok(q) {
                k::COMMA | k::GT | k::SHR | k::GE | k::SHREQ if deep == 0 => return q,
                k::EOF => return q,
                k::LT => deep += 1,
                k::SHL => deep += 2,
                k::GT => deep -= 1,
                k::SHR => {
                    if deep == 1 {
                        return q;
                    }
                    deep -= 2
                }
                t if matches!(t.kind(), k::LP | k::LB | k::LC | k::NTO) => q += t.payload(),
                _ => {}
            }
            q += 1;
        }
    }
    fn ask(&mut self, who: Ty) -> Option<Ask> {
        let g = self.g;
        self.for_lifetimes();
        if self.t().kind() == k::LB {
            self.p += self.t().payload() + 1;
        }
        self.p += 1;
        let tr = self.tpath(self.g.tok(self.p - 1));
        if dk(tr) != d::TRAIT {
            return None;
        }
        let mut r = Ask {
            who,
            tr: TraitId::at(di(tr) as u32),
            lifes: vec![],
            types: vec![],
            args: vec![],
            items: vec![],
            sugar: vec![],
            own: vec![],
            said: None,
            of_items: vec![],
        };
        if self.t().kind() == k::LP {
            let end = self.p + self.t().payload();
            self.p += 1;
            self.slot_args();
            while self.p < end {
                let t = self.ty_unsized();
                r.sugar.push(t);
                r.args.push(self.recorded());
                if !self.eat(k::COMMA) && self.p != end {
                    return None;
                }
            }
            self.p = end + 1;
            self.slot_out();
            if self.eat(k::ARROW) {
                let t = self.ty();
                r.sugar.push(t);
                r.items.push((s::OUTPUT, self.recorded()));
            }
            return Some(r);
        }
        let mut consts = vec![];
        let gt = self.g.traits[r.tr].gt;
        if gt & !GC != 0 {
            g.generics(gt, |_, q| consts.push(g.tok(q - 1) == kw(s::CONST)));
        }
        self.open_lt();
        while !matches!(self.t(), k::GT | k::SHR | k::GE | k::SHREQ) {
            if self.t().kind() == k::LIFE {
                let name = self.t().payload();
                let to = self.bound_by(name);
                r.lifes.push(self.slo.rec.as_ref().unwrap().region(to, name));
                self.p += 1;
            } else if let Some(q) = self.gat_bind().filter(|q| g.tok(*q) != k::COLON) {
                // `Item<'a> = &'a T`: in it `'a` is the first of its own lifetimes.
                let name = self.t().payload();
                let own: Vec<u32> = (self.p..q)
                    .filter(|q| g.tok(*q).kind() == k::LIFE)
                    .map(|q| {
                        let name = g.tok(q).payload();
                        let to = self.bound_by(name);
                        self.slo.rec.as_ref().unwrap().region(to, name)
                    })
                    .collect();
                self.p = q + 1;
                self.ty_unsized();
                let mut p = self.recorded();
                for x in
                    p.l.iter_mut()
                        .filter(|x| **x > BOUND && matches!(slot(**x), Slot::Region(x) if x != UNKNOWN))
                {
                    *x = own.iter().position(|y| y == x).map_or(BOUND, |i| BOUND + 1 + i as u32);
                }
                r.items.push((name, p));
                if own.iter().any(|x| *x < BOUND) {
                    r.of_items.push((name, own));
                }
            } else if self.t().kind() == k::IDENT && (self.peek(1) == k::COLON || self.gat_bind().is_some()) {
                // `Deref<Target: Unpin>` says nothing of its lifetimes; see `bounds_of_items`.
                let name = self.t().payload();
                let bound = if self.peek(1) == k::COLON {
                    Some((name, self.p + 1, vec![]))
                } else {
                    // `Of<'a>: Tr`
                    let colon = self.gat_bind().filter(|q| g.tok(*q) == k::COLON);
                    colon.map(|q| {
                        let own = (self.p..q).filter(|q| g.tok(*q).kind() == k::LIFE).map(|q| {
                            let name = g.tok(q).payload();
                            let to = self.bound_by(name);
                            self.slo.rec.as_ref().unwrap().region(to, name)
                        });
                        (name, q, own.collect())
                    })
                };
                self.slo.rec.as_mut().unwrap().items_bound.extend(bound);
                self.p = self.arg_end(self.p);
            } else if consts.get(r.args.len()) == Some(&true) && !(self.t().kind() == k::IDENT && self.peek(1) == k::EQ)
            {
                self.p = self.arg_end(self.p);
                r.types.push(t::UNIT);
                r.args.push(Pat::default());
            } else {
                let name = (self.t().kind() == k::IDENT && self.peek(1) == k::EQ).then_some(self.t().payload());
                if name.is_some() {
                    self.p += 2;
                } else {
                    self.object_of_owner(tr, r.args.len() as u32, r.lifes.clone());
                }
                let t = self.ty_unsized();
                let p = self.recorded();
                match name {
                    Some(n) => r.items.push((n, p)),
                    None => {
                        r.types.push(t);
                        r.args.push(p);
                    }
                }
            }
            if !self.eat(k::COMMA) {
                break;
            }
        }
        // `Tr<A>` of `trait Tr<A, B = Self>`.
        let x = &g.traits[r.tr];
        if r.types.len() as u32 + 1 < x.np {
            self.marking = false;
            if who != Ty::NONE {
                self.defaults(x.gt, x.module, Some(who), &mut r.types);
            } else {
                // That of an `impl Tr`: which type `Self` is there is not said.
                let mut types = r.types.clone();
                // Where it is asked for, that ends in the middle.
                let (rec, psc, dfl) = (self.slo.rec.take(), self.psc.clone(), self.dfl);
                let at = (self.p, self.module, self.self_ty, self.half, self.halfo);
                if guard(|| self.defaults(x.gt, x.module, None, &mut types)).is_ok() {
                    r.types = types;
                } else {
                    (self.psc, self.dfl, self.marking) = (psc, dfl, false);
                    (self.p, self.module, self.self_ty, self.half, self.halfo) = at;
                }
                self.slo.rec = rec;
            }
            let given = r.args.len();
            for t in &r.types[given..] {
                let mut p = Pat::default();
                self.unknown(*t, &mut p.l, &mut p.tys);
                r.args.push(p);
            }
            for i in given..r.args.len() {
                if !r.args[i].l.contains(&UNKNOWN) {
                    continue;
                }
                // `_O` of `Tr<'a>` with `trait Tr<'a, _O = &'a Self>`
                let of = self.known_default_of_trait(r.tr, i as u32);
                let of =
                    of.and_then(|p| self.ask_of(&Ask { args: vec![(*p).clone()], ..Ask::plain(t::PARAM0, r.tr) }, &r));
                if let Some(p) = of.and_then(|mut a| a.args.pop()).filter(|p| p.l.len() == r.args[i].l.len()) {
                    r.args[i] = p;
                }
            }
        }
        Some(r)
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
        if o.open && !t.is_local() && matches!(self.g.tys[t.base()], Tk::Proj(..)) {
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
        // An object of a `trait Tr: 'static` lives for ever, whatever its type says.
        if let ([x, ..], Tk::Dyn(d, ..)) = (own, if mods(t) == 0 { self.g.tys[t] } else { Tk::Prim }) {
            let tr = self.g.shape(d).0;
            if *x != STATIC && *x < BOUND && tr.is_some_and(|tr| self.trait_lives(tr, 0) == 1) {
                out.push((*x, STATIC | PERHAPS));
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
            && matches!(self.g.tys[o.parts[0].base()], Tk::Proj(it, _) if mods(o.parts[0]) == 0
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
        if matches!(self.g.tys[t.base()], Tk::Dyn(..)) && own.len() > 1 {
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
                    // `Self::Of` in the trait itself.
                    let of_self = self.slo.rec.as_ref().is_some_and(|r| r.opaques.1 == Some(tr))
                        && self.g.trargs(tr, &a)[0] == self.self_ty;
                    let u = match told {
                        Some(b) => b.1,
                        // A bound goes before an impl, also `impl<S> Tr for S { type Of = S; }`: `&'a T::Of` says
                        // nothing of `T`.
                        None if of_self || bounds.iter().any(|b| b.tr == tr && b.args == a) => t,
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
    /// How many lifetimes the type has, also in what is noted in `Record::items`.
    fn own_slots(&self, t: Ty) -> usize {
        let o = self.opened(self.own_item(t));
        o.n as usize + o.parts.iter().map(|t| self.own_slots(*t)).sum::<usize>()
    }
    /// How long the list of a `Pat` is for this type.
    fn entries(&self, t: Ty) -> usize {
        let o = self.opened(self.own_item(t));
        if o.open {
            1 + o.n as usize
        } else {
            o.n as usize + o.parts.iter().map(|t| self.entries(*t)).sum::<usize>()
        }
    }
    /// The lifetimes in the impl number `im` of `G::timpls`.
    pub(super) fn known_head(&mut self, im: TImplId) -> Option<Rc<Head>> {
        if self.reads_trees() {
            return Some(self.needs_by_trees(im)?.head.clone());
        }
        if let Some(x) = self.tl.known.heads.get(&im) {
            return x.clone();
        }
        let r = match self.impl_of_trait(im) {
            Some(i) => self
                .read_in(self.g.impl_at(i).module, |fx| fx.read_head(i, im, None, &mut vec![], &mut vec![]))
                .flatten(),
            None => Some(self.head_of(im)),
        }
        .map(Rc::new);
        self.tl.known.heads.insert(im, r.clone());
        if said::Reading::now() == said::Reading::Both {
            if let (Some(old), Some(i)) = (&r, self.impl_of_trait(im)) {
                self.compare_head(im, i, old);
            }
        }
        r
    }
    /// The same, and what the impl asks for itself.
    pub(super) fn known_needs(&mut self, im: TImplId) -> Option<Rc<Needs>> {
        if self.reads_trees() {
            return self.needs_by_trees(im);
        }
        if let Some(x) = self.tl.known.needs.get(&im) {
            return x.clone();
        }
        let r = if self.impl_of_trait(im).is_none() {
            Some(Rc::new(Needs { head: Rc::new(self.head_of(im)), ..Default::default() }))
        } else {
            None
        };
        let r = r.or_else(|| {
            self.impl_of_trait(im).and_then(|i| {
                self.read_in(self.g.impl_at(i).module, |fx| {
                    let mut r = Needs::default();
                    r.head = fx.read_head(i, im, Some(&mut r.asks), &mut r.outlives, &mut r.types)?.into();
                    (r.asks, r.whole) = std::mem::take(&mut r.asks).into_iter().partition(|a| a.own.is_empty());
                    Some(r)
                })
                .flatten()
                .map(Rc::new)
            })
        });
        self.tl.known.needs.insert(im, r.clone());
        if said::Reading::now() == said::Reading::Both {
            if let (Some(old), Some(i)) = (&r, self.impl_of_trait(im)) {
                self.compare_needs(im, i, old);
            }
        }
        r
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
    /// What a trait says of its associated type `it` itself, as `type Iter: Iterator<Item = &'a K>`: in terms of the
    /// lifetimes of the trait.
    pub(super) fn known_item(&mut self, it: ATyId) -> Option<Rc<Vec<Ask>>> {
        if let Some(x) = self.tl.known.items.get(&it) {
            return x.clone();
        }
        let g = self.g;
        let a = &g.atys[it];
        let r = if g.tok(a.tok) != k::COLON {
            None
        } else {
            self.read(|fx| {
                let x = &g.traits[a.of.expect_trait()];
                fx.enter_trait(a.of.expect_trait(), x);
                // Its own come behind those of the trait.
                fx.start_record(&[x.lt, g.own_life_list(it)], None);
                fx.number_in_order();
                let mut asks = vec![];
                fx.read_bounds(&[(a.tok, Some(Ty::NONE))], &mut vec![], &mut vec![], Some(&mut asks));
                fx.fill_in_trait(a.of.expect_trait(), &mut asks);
                asks
            })
        }
        .map(Rc::new);
        self.tl.known.items.insert(it, r.clone());
        r
    }
    /// In an impl of a trait below `tr`: the lifetimes that `tr` has there, as in `impl<'a> Sub<'a> for X` of `trait
    /// Sub<'a>: Tr<'a>`.
    fn above_impl(&mut self, tr: TraitId) -> Option<Vec<u32>> {
        let g = self.g;
        let x = g.impl_at(self.slo.rec.as_ref().unwrap().item?);
        if x.for_tok == 0 || g.lifes_of(g.traits[tr].lt).is_empty() {
            return None;
        }
        let own = g.timpls.at(x.id);
        // With `Self` in it the list of the header is none that can be asked for here.
        let mut q = x.ty_tok;
        while !matches!(g.tok(q), k::LT) && q < x.for_tok {
            q += 1;
        }
        let mut lifes = vec![];
        while q < x.for_tok && lifes.len() < g.lifes_of(g.traits[own.tr].lt).len() {
            q += 1;
            if g.tok(q).kind() == k::LIFE {
                let r = self.bound_by(g.tok(q).payload());
                lifes.push(self.slo.rec.as_ref().unwrap().region(r, g.tok(q).payload()));
            }
        }
        if own.tr == tr {
            return Some(lifes);
        }
        let types = g.trargs(own.tr, &own.args)[1..].to_vec();
        let args = types
            .iter()
            .map(|t| {
                let mut p = Pat::default();
                self.unknown(*t, &mut p.l, &mut p.tys);
                p
            })
            .collect();
        self.above(
            &Ask {
                who: t::PARAM0,
                tr: own.tr,
                lifes,
                types,
                args,
                items: vec![],
                sugar: vec![],
                own: vec![],
                said: None,
                of_items: vec![],
            },
            tr,
            0,
        )
        .map(|a| a.lifes)
    }
    /// What a trait asks of `Self`, as `trait Sub<'a>: Up<'a>`: in terms of the lifetimes of the trait.
    pub(super) fn known_supers(&mut self, tr: TraitId) -> Rc<Vec<Ask>> {
        if let Some(x) = self.tl.known.supers.get(&tr) {
            return x.clone();
        }
        let g = self.g;
        let r = Rc::new(
            self.read(|fx| {
                let x = &g.traits[tr];
                fx.enter_trait(tr, x);
                fx.item_names(x.lt);
                let mut asks = vec![];
                // The colon behind the name stands for the start of a list, or the `=` of `trait Call = Fn(&u8) -> u8`.
                let own = if matches!(g.tok(x.tok), k::COLON | k::EQ) {
                    x.tok
                } else {
                    0
                };
                fx.read_bounds(
                    &[(own, Some(t::PARAM0)), (g.find_where(x.tok), None)],
                    &mut vec![],
                    &mut vec![],
                    Some(&mut asks),
                );
                fx.fill_in_trait(tr, &mut asks);
                asks.retain(|a| a.who == t::PARAM0 && a.own.is_empty());
                asks
            })
            .unwrap_or_default(),
        );
        self.tl.known.supers.insert(tr, r.clone());
        r
    }
    /// In `trait Tr<'a, I: In<'a>>: Up<I::To>` only the list of the trait says which lifetime is in `I::To`.
    fn fill_in_trait(&mut self, tr: TraitId, asks: &mut [Ask]) {
        let open = |a: &Ask| {
            a.args
                .iter()
                .chain(a.items.iter().map(|x| &x.1))
                .any(|p| p.l.contains(&UNKNOWN))
        };
        if !asks.iter().any(open) {
            return;
        }
        let x = &self.g.traits[tr];
        let mut known = vec![];
        let heads = [(x.lt.max(x.gt & !GC), None), (self.g.find_where(x.tok), None)];
        self.read_bounds(&heads, &mut vec![], &mut vec![], Some(&mut known));
        for p in asks
            .iter_mut()
            .flat_map(|a| a.args.iter_mut().chain(a.items.iter_mut().map(|x| &mut x.1)))
        {
            self.fill_by_bounds(p, &known);
        }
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
            who: a.who,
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
    fn read_head(
        &mut self,
        i: usize,
        im: TImplId,
        asks: Option<&mut Vec<Ask>>,
        outlives: &mut Vec<(u32, u32)>,
        types: &mut Vec<(Ty, u32)>,
    ) -> Option<Head> {
        let g = self.g;
        let (x, tr) = (g.impl_at(i), g.timpls[im].tr);
        self.reset();
        self.enter_impl(x, Some(tr), g.timpls[im].args);
        self.kb = (g.timpls[im].b0, g.timpls[im].nb);
        self.module = x.module;
        if x.gt != 0 {
            self.generics(x.gt, 0, false);
        }
        self.start_record(&[x.lt], Some(i));
        let mut r = Head::default();
        self.p = x.for_tok + 1;
        // Each lifetime that is left out is one of its own, and that of `&dyn Tr` is the object's, too.
        self.slot_args();
        let me = self.ty_unsized();
        self.self_ty = me;
        r.args.push(self.recorded());
        self.slo.rec.as_mut().unwrap().me = Some(r.args[0].clone());
        if g.traits[tr].np > 1 || g.traits[tr].lt != 0 {
            // Behind the last name of the path.
            let mut q = x.ty_tok;
            while !matches!(g.tok(q), k::LT | k::SHL) && q < x.for_tok {
                q += 1;
            }
            self.p = q;
            if q < x.for_tok {
                self.open_lt();
            }
            let mut consts = vec![false];
            let gt = g.traits[tr].gt;
            if gt & !GC != 0 {
                g.generics(gt, |_, q| consts.push(g.tok(q - 1) == kw(s::CONST)));
            }
            while q < x.for_tok {
                if self.t().kind() == k::LIFE {
                    let name = self.t().payload();
                    let to = self.bound_by(name);
                    r.lifes.push(self.slo.rec.as_ref().unwrap().region(to, name));
                    self.p += 1;
                } else if consts.get(r.args.len()) == Some(&true) {
                    self.p = self.arg_end(self.p);
                    r.args.push(Pat::default());
                } else {
                    self.ty_unsized();
                    r.args.push(self.recorded());
                }
                if !self.eat(k::COMMA) || self.p >= x.for_tok || self.t() == k::GT {
                    break;
                }
            }
            // Those that are left out have defaults, mostly `Self`.
            let types = g.trargs(tr, &g.timpls[im].args).to_vec();
            while let Some(t) = types.get(r.args.len()) {
                let p = if *t == types[0] {
                    r.args[0].clone()
                } else {
                    let mut p = Pat::default();
                    self.unknown(*t, &mut p.l, &mut p.tys);
                    p
                };
                r.args.push(p);
            }
        }
        self.slot_done();
        let t = &g.traits[tr];
        for a in g.atys.slice(t.t0, t.nt as usize) {
            if let Some((_, p)) = self.read_item(i, a.name, true) {
                r.items.push((a.name, p));
            }
        }
        let left_out = r.items.iter().any(|(_, p)| p.l.contains(&UNKNOWN));
        let mut own = vec![];
        if let Some(asks) = asks.or(left_out.then_some(&mut own)) {
            self.marking = true;
            let list = x.lt.max(x.gt & !GC);
            self.read_bounds(
                &[(list, None), (g.find_where(x.for_tok.max(x.ty_tok)), None)],
                outlives,
                types,
                Some(asks),
            );
            self.number_names();
            for (_, p) in r.items.iter_mut().filter(|_| left_out) {
                self.fill_by_bounds(p, asks);
            }
            if asks.iter().any(|a| a.own.contains(&UNKNOWN)) {
                let known = asks.clone();
                self.fill_whole(asks, &known);
            }
        }
        r.n = self.slo.binders[0].n + 1;
        self.end_record();
        Some(r)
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
            let Tk::Proj(it, a) = g.tys[p.tys[j as usize].base()] else {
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
        let (0, Tk::Proj(it, args)) = (mods(t), g.tys[t.base()]) else {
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
        said.iter()
            .filter_map(|a| Some(Ask { who: t, ..self.ask_of(a, &has)? }))
            .collect()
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
        let params: Vec<Pat> = fields.l.get(first as usize..(first + fun.nparams) as usize)?.to_vec();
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
        let r = if self.reads_trees() {
            self.fields_by_trees(a)
        } else {
            let r = self.read_in(self.g.adts[a].module, |fx| fx.read_field_lifetimes(a));
            r.flatten()
        };
        let r = r.map(Rc::new);
        self.tl.known.fields.insert(a, r.clone());
        if said::Reading::now() == said::Reading::Both && !self.reads_trees() {
            self.compare_fields(a, r.as_deref());
        }
        r
    }
    fn read_field_lifetimes(&mut self, id: AdtId) -> Option<Fields> {
        let g = self.g;
        let a = g.adts[id];
        self.enter_adt(&a);
        self.item_names(a.lt);
        let own: Vec<u32> = (0..self.slo.binders[0].n)
            .map(|i| i + 1)
            .chain((0..a.np).map(|i| PARAM | i))
            .collect();
        self.slo.rec.as_mut().unwrap().me = Some(Pat { l: own, ..Default::default() });
        self.slo.rec.as_mut().unwrap().item = Some(0);
        let mut r = Fields::default();
        self.each_field(id, &mut |fx| {
            r.at.push(fx.p);
            fx.ty_unsized();
            r.l.push(fx.recorded());
        })?;
        // `Error(L::Error)` with `L: Lex<'s>`, or with `L: Lex<&'s u8>`: only the bounds say which lifetime that is.
        let of_lent = |t: &Ty| {
            matches!(g.tys[t.base()], Tk::Proj(it, _)
            if g.traits[g.trait_of(it)].lt != 0 || g.opened(*t).n > g.own_life_count(it))
        };
        let open = r.l.iter().any(|p| p.tys.iter().any(of_lent));
        let mut asks = vec![];
        let heads = [(a.lt.max(a.gt & !GC), None), (a.wh, None)];
        self.read_bounds(&heads, &mut r.outlives, &mut r.types, open.then_some(&mut asks));
        if open {
            r.l = std::mem::take(&mut r.l)
                .into_iter()
                .map(|p| {
                    let mut p = self.said_by_bounds(p, &asks);
                    self.fill_by_bounds(&mut p, &asks);
                    p
                })
                .collect();
        }
        r.n = self.slo.binders[0].n + 1;
        self.finish_fields(id, r)
    }
    /// What follows from the types and bounds `r` of `id`.
    pub(super) fn finish_fields(&mut self, id: AdtId, mut r: Fields) -> Option<Fields> {
        let g = self.g;
        let a = g.adts[id];
        if r.l.len() != a.nf as usize {
            return None;
        }
        if r.l.iter().any(|p| !p.of.is_empty()) {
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
                self.implied(f.ty, &p.l, &p.tys, &mut r.outlives, &mut r.types);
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
        for of in r.l.iter().flat_map(|p| &p.of) {
            let Tk::Proj(it, _) = g.tys[of.ty.base()] else {
                continue;
            };
            let known = |x: u32| matches!(slot(x), Slot::Region(x) if x < BOUND);
            for &(t, x) in self.trait_types(g.trait_of(it)).iter() {
                let to = if x == STATIC {
                    Some(&STATIC)
                } else {
                    of.lifes.get(x as usize - 1)
                };
                let (Some(&to), Some(p)) = (to.filter(|x| known(**x)), of.args.get(t.param_number() as usize)) else {
                    continue;
                };
                for x in &p.l {
                    match slot(*x) {
                        Slot::Param(i) => types.push((Ty::param(i), to)),
                        Slot::Region(x) if x != STATIC && x < BOUND => outlives.push((x, to)),
                        _ => {}
                    }
                }
            }
        }
        r.outlives.extend(outlives);
        r.types.extend(types);
    }
    /// How long the types live that a trait with lifetimes is given, as it says itself.
    fn trait_types(&mut self, tr: TraitId) -> Rc<Vec<(Ty, u32)>> {
        if let Some(x) = self.tl.known.trait_types.get(&tr) {
            return x.clone();
        }
        let g = self.g;
        let r = self.read(|fx| {
            let x = &g.traits[tr];
            fx.enter_trait(tr, x);
            fx.item_names(x.lt);
            let mut types = vec![];
            let heads = [(x.lt.max(x.gt & !GC), None), (g.find_where(x.tok), None)];
            fx.read_bounds(&heads, &mut vec![], &mut types, None);
            types.retain(|t| t.0 != Ty::NONE && t.1 < BOUND);
            types
        });
        let r = Rc::new(r.unwrap_or_default());
        self.tl.known.trait_types.insert(tr, r.clone());
        r
    }
    /// `p` with what these bounds say of the associated types in it, of which the text says nothing else.
    pub(super) fn said_by_bounds(&mut self, mut p: Pat, asks: &[Ask]) -> Pat {
        let g = self.g;
        for t in p.tys.clone() {
            let (0, Tk::Proj(it, a)) = (mods(t), g.tys[t.base()]) else {
                continue;
            };
            if g.atys[it].np != 0 || g.is_hidden(it) || p.of.iter().any(|x| x.ty == t) {
                continue;
            }
            let tr = g.trait_of(it);
            let types = g.trargs(tr, &a).to_vec();
            let says = |fx: &mut Self, a: &Ask| match a.tr == tr {
                true => Some(a.clone()).filter(|a| super::regions::given_these(g, a, &types[1..])),
                false => fx.above_with(a, tr, Some(&types[1..]), 0),
            };
            let Some(ask) = asks.iter().filter(|a| a.who == types[0]).find_map(|a| says(self, a)) else {
                continue;
            };
            // With a `for<'x>` it is any.
            if ask
                .lifes
                .iter()
                .chain(ask.args.iter().flat_map(|p| &p.l))
                .any(|x| matches!(slot(*x), Slot::Region(BOUND..)))
            {
                continue;
            }
            let mut me = Pat::default();
            self.unknown(types[0], &mut me.l, &mut me.tys);
            p.of.push(Of { ty: t, lifes: ask.lifes, args: std::iter::once(me).chain(ask.args).collect() });
        }
        p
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
/// Where the type `fn(..) -> ..` or the bound `Fn(..) -> ..` ends whose parameters are at `q`.
fn fn_type_end(g: &G, q: u32) -> u32 {
    let mut p = q + g.tok(q).payload() + 1;
    if g.tok(p) != k::ARROW {
        return p;
    }
    let mut deep = 0;
    loop {
        p += 1;
        match g.tok(p) {
            k::LT => deep += 1,
            k::SHL => deep += 2,
            k::GT if deep > 0 => deep -= 1,
            k::SHR if deep > 1 => deep -= 2,
            k::GT | k::SHR | k::GE | k::SHREQ => return p,
            k::PLUS | k::COMMA | k::EQ if deep == 0 => return p,
            t if matches!(t.kind(), k::LP | k::LB) => p += t.payload(),
            t if matches!(t.kind(), k::RP | k::RB | k::LC | k::SEMI | k::EOF) || t == kw(s::WHERE) => return p,
            _ => {}
        }
    }
}
