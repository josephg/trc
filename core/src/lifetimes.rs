//! Lifetimes that the text of signatures, fields and impls names, as lists beside the types: one entry for each slot of
//! the type (see slots.rs), in the same order. A type itself knows nothing of its lifetimes.
//!  The reader of types does the work (`Fx::ty_unsized`); while `Slots::rec` is set, it says what stands in each slot.
//! What cannot be followed is `UNKNOWN`, never a guess: the checks take that for a lifetime of which nothing is wanted.
use super::{slots::*, *};
use std::rc::Rc;

/// What a slot holds: `'static`; from 1 on the lifetimes of the item, in the order in which they turn up; one that a
/// type around the slot binds; or it is not known.
pub const STATIC: u32 = 0;
pub const BOUND: u32 = 1 << 30;
pub const UNKNOWN: u32 = NONE;
/// Beside the shorter one in `Sig::outlives`: perhaps it is so. It may be taken for granted, but not asked for.
pub const PERHAPS: u32 = 1 << 29;
/// Here come all the slots of what stands for type parameter i, or of `Pat::tys[i]`, a type that depends on them.
pub const PARAM: u32 = 1 << 31;
pub const PROJ: u32 = 3 << 30;

/// The lifetimes of a type in terms of the lifetimes and types that an item has as parameters.
#[derive(Clone, Default, Debug)]
pub struct Pat {
    pub l: Vec<u32>,
    pub tys: Vec<Ty>,
}
/// Puts `p` behind `l`, a list with the types `tys`.
fn put_behind(l: &mut Vec<u32>, tys: &mut Vec<Ty>, p: &Pat) {
    let n = tys.len() as u32;
    l.extend(p.l.iter().map(|x| if matches!(slot(*x), Slot::Proj(_)) { x + n } else { *x }));
    tys.extend(&p.tys);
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

/// The signature of a fn.
#[derive(Default, Debug)]
pub struct Sig {
    pub params: Vec<Pat>,
    pub ret: Pat,
    /// The type that the impl around it is for.
    pub me: Option<Pat>,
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
    /// Of an `async fn`: what it says it gives. `ret` is the future.
    pub out: Option<Pat>,
    /// Of the `impl Trait` in its result.
    pub hides: Option<Hides>,
}
/// What the text says of an `impl Trait` in a result: which lifetimes the type that it hides may have, and which that
/// has to outlive.
#[derive(Default, Debug)]
pub struct Hides {
    /// All of the fn: since 2024, and in traits.
    pub all: bool,
    pub may: Vec<u32>,
    pub outlives: Vec<u32>,
    /// Those in its associated types.
    pub items: Vec<u32>,
}
/// The bound `who: tr<lifes, args, name = item>` or `who: tr(args) -> item`, with the name `Output`. A lifetime that is
/// any at each use is `BOUND + 1` and up.
#[derive(Debug)]
pub struct Ask {
    pub who: Ty,
    pub tr: u32,
    pub lifes: Vec<u32>,
    pub types: Vec<Ty>,
    pub args: Vec<Pat>,
    pub items: Vec<(u32, Pat)>,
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
    /// As in `Sig`.
    pub outlives: Vec<(u32, u32)>,
    pub types: Vec<(Ty, u32)>,
}

/// The header of an impl of a trait, in terms of its own parameters: the type, the arguments of the trait, and the
/// associated types by name. `n`: as in `Sig`.
#[derive(Default, Debug)]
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
    pub head: Head,
    pub asks: Vec<Ask>,
    pub outlives: Vec<(u32, u32)>,
    pub types: Vec<(Ty, u32)>,
}

/// What the reader has seen. `starts`: of the types around the cursor, where they began in `l` and in the text. `segs`:
/// types that are done, how deep they were, and where they are in `l`.
#[derive(Default)]
pub struct Record {
    l: Vec<u32>,
    tys: Vec<Ty>,
    starts: Vec<(usize, u32)>,
    segs: Vec<(usize, usize, usize)>,
    pub(super) me: Option<Pat>,
    item: Option<usize>,
    /// In a body, where more is left to be found out.
    body: bool,
    /// Where the lifetime of the last object is that has one written.
    own: usize,
    /// Associated types of the impl itself, which stay as they are in signatures with type parameters, and what they
    /// are.
    items: Vec<(Ty, Ty)>,
    /// A bound is read: its own lifetimes have numbers.
    bound: bool,
    /// The `impl Trait` of the parameters: where they are, and which parameters they are.
    impls: Vec<(u32, Ty)>,
    /// Of the fn: the last opaque type of its result, and the trait it is of; the result is read.
    opaques: (u32, Option<u32>, bool),
    hides: Option<Hides>,
}

type HashMap<K, V> = std::collections::HashMap<K, V, crate::glob::Bh>;
#[derive(Default)]
pub struct Known {
    /// See `dropck.rs`: per type, and per struct or enum.
    pub drops: HashMap<Ty, Option<Rc<[bool]>>>,
    /// Per type: does its drop use what closures in it have captured?
    pub inner_drops: HashMap<Ty, bool>,
    pub reach: HashMap<u32, Rc<(Vec<u8>, Vec<u8>)>>,
    /// See `calm.rs`: per type, and per fn.
    pub about: std::cell::RefCell<Vec<u32>>,
    pub calm: HashMap<u32, bool>,
    pub consts: HashMap<u32, Option<Rc<Sig>>>,
    /// Per fn: 1 if `Fx::asks_little`, 2 if not.
    pub little: Vec<u8>,
    /// Per fn: `Maker::asks_ever`.
    pub ever: HashMap<u32, bool>,
    /// See `loans.rs`: per fn which of its parameters are pointers with a lifetime that stands nowhere else.
    pub apart: HashMap<u32, u64>,
    /// Per impl: is there a `'static` in its header?
    pub forever: HashMap<u32, bool>,
    sigs: HashMap<u32, Option<Rc<Sig>>>,
    fields: HashMap<u32, Option<Rc<Fields>>>,
    aliases: HashMap<usize, Option<Rc<KnownAlias>>>,
    /// What stands for a parameter of an ADT that is left out.
    defaults: HashMap<(u32, u32), Option<Rc<Pat>>>,
    pub vars: HashMap<u32, Rc<(Vec<u8>, Vec<u8>)>>,
    traits: HashMap<u32, u8>,
    heads: HashMap<u32, Option<Rc<Head>>>,
    needs: HashMap<u32, Option<Rc<Needs>>>,
    /// Per fn: `Fx::asks_any`; 0: not looked at, 1: no, 2: yes.
    pub ranks: Vec<u8>,
}

/// What an alias stands for. `names`: its lifetimes, each with its number in `is`. `defaults`: of its type parameters.
pub(super) struct KnownAlias {
    is: Pat,
    names: Vec<(u32, u32)>,
    defaults: Vec<Option<Pat>>,
}
impl Record {
    fn put(&mut self, x: u32) {
        self.l.push(x);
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
/// The list of `p`, a type in terms of parameters, for a type in which `of` says what its lifetimes are, and `parts`
/// what its type parameters have.
fn put_in(p: &Pat, of: impl Fn(u32) -> u32, parts: &[Vec<u32>]) -> Option<Vec<u32>> {
    if !p.tys.is_empty() {
        return None;
    }
    let mut l = vec![];
    for x in &p.l {
        match slot(*x) {
            Slot::Region(STATIC) => l.push(STATIC),
            Slot::Region(x) => l.push(of(x)),
            Slot::Param(i) => l.extend(parts.get(i as usize)?),
            Slot::Proj(_) => return None,
        }
    }
    Some(l)
}
fn regions(l: &[u32]) -> u32 {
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
    /// ever; but behind other arguments of a type it may depend on these.
    pub(super) fn record_own(&mut self, near: Option<(usize, u32)>, start: u32) {
        let after = self.g.tok(start.max(1) - 1) == k::COMMA;
        let c = self.slo.rec.as_mut().unwrap();
        let x = if near.is_some() {
            c.region(near, 0)
        } else if after || c.body {
            UNKNOWN
        } else {
            STATIC
        };
        self.slo.binders.last_mut().unwrap().own = c.l.len();
        c.put(x);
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
    pub(super) fn record_here(&mut self) {
        let p = self.p;
        let c = self.slo.rec.as_mut().unwrap();
        c.starts.push((c.l.len(), p));
    }
    /// The type that ends at the cursor is `t`, with `n` slots. `plain`: what was said in it is about its own slots.
    pub(super) fn record_type(&mut self, mut t: Ty, mut n: u32, plain: bool) {
        if t & LOCAL == 0 && self.g.hasj(t) {
            t = self.nz(t);
            n = self.life_slots(t);
        }
        let alias = self.slo.alias.take();
        let c = self.slo.rec.as_mut().unwrap();
        let (at, start) = c.starts.pop().unwrap();
        let deep = c.starts.len();
        // What the trait asks of all its types comes before what is around the object.
        let written = std::mem::replace(&mut c.own, usize::MAX) == at;
        if let (false, Some(tr)) = (written, self.object_of(t)) {
            match self.trait_lives(tr, 0) {
                0 => {}
                n => {
                    if let Some(y) = self.slo.rec.as_mut().unwrap().l.get_mut(at) {
                        *y = if n == 1 { STATIC } else { UNKNOWN };
                    }
                }
            }
        }
        if plain {
            self.record_defaults(t, at);
        }
        let c = self.slo.rec.as_mut().unwrap();
        if !plain || regions(&c.l[at..]) != n {
            let said = c.l.split_off(at);
            let parts: Vec<Vec<u32>> = c
                .segs
                .iter()
                .filter(|x| x.0 == deep + 1 && x.1 >= at)
                .map(|x| said[(x.1 - at).min(said.len())..(x.2 - at).min(said.len())].to_vec())
                .collect();
            c.segs.retain(|x| x.0 <= deep);
            let l = if plain {
                None
            } else {
                self.said_elsewhere(t, start, alias, &said, &parts)
            };
            let c = self.slo.rec.as_mut().unwrap();
            c.l.truncate(at);
            c.segs.retain(|x| x.0 <= deep);
            let item = c.items.iter().any(|x| x.0 == t);
            match l.filter(|l| item || regions(l) == n) {
                Some(l) => c.l.extend(l),
                None => {
                    let mut l = std::mem::take(&mut c.l);
                    let mut tys = std::mem::take(&mut c.tys);
                    self.unknown(t, &mut l, &mut tys);
                    let c = self.slo.rec.as_mut().unwrap();
                    (c.l, c.tys) = (l, tys);
                }
            }
        }
        let c = self.slo.rec.as_mut().unwrap();
        c.segs.retain(|x| x.0 <= deep);
        c.segs.push((deep, at, c.l.len()));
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
            let mut l = vec![];
            for x in self.known_default(a, i as u32).iter().flat_map(|p| &p.l) {
                match slot(*x) {
                    Slot::Region(STATIC) => l.push(STATIC),
                    Slot::Region(x) => l.push(
                        said[..o.n as usize]
                            .get((x as usize).wrapping_sub(1))
                            .copied()
                            .unwrap_or(UNKNOWN),
                    ),
                    Slot::Param(j) if (j as usize) < i => {
                        l.extend_from_slice(&said[starts[j as usize]..starts[j as usize + 1]])
                    }
                    _ => l.push(UNKNOWN),
                }
            }
            if l.len() != starts[i + 1] - starts[i] {
                l.clear();
                let mut tys = std::mem::take(&mut self.slo.rec.as_mut().unwrap().tys);
                self.unknown(o.parts[i], &mut l, &mut tys);
                self.slo.rec.as_mut().unwrap().tys = tys;
            }
            said.extend(l);
        }
        let c = self.slo.rec.as_mut().unwrap();
        c.l.truncate(at);
        c.l.extend(said);
    }
    /// What the list of ADT `a` says that parameter `i` of its types is if it is left out. `None`: nothing, or what is
    /// not known.
    fn known_default(&mut self, a: u32, i: u32) -> Option<Rc<Pat>> {
        if let Some(x) = self.tl.known.defaults.get(&(a, i)) {
            return x.clone();
        }
        self.tl.known.defaults.insert((a, i), None);
        let r = self
            .default_at(self.g.adts[a as usize].gt, i)
            .and_then(|q| {
                self.read(|fx| {
                    fx.enter_adt(&fx.g.adts[a as usize]);
                    fx.item_names(fx.g.adts[a as usize].lt);
                    fx.p = q;
                    fx.ty_unsized();
                    let p = fx.recorded();
                    fx.end_record();
                    p
                })
            })
            .filter(|p| p.tys.is_empty())
            .map(Rc::new);
        self.tl.known.defaults.insert((a, i), r.clone());
        r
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
                t if matches!(t & 63, k::LP | k::LB | k::LC) => q += t >> 6,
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
    pub(super) fn object_of(&self, t: Ty) -> Option<u32> {
        if t == NONE || mods(t) != 0 {
            return None;
        }
        let d = if t & LOCAL != 0 {
            let Lt::Dyn(d, ..) = self.lk(t) else { return None };
            d
        } else {
            let Tk::Dyn(d, ..) = self.g.tys[t as usize] else {
                return None;
            };
            d
        };
        Some(self.g.shape(d).0).filter(|t| *t != NONE)
    }
    /// Does the trait say of its associated type `it` how long that lives? Then no more is asked.
    pub(super) fn item_lives(&mut self, it: u32) -> bool {
        let g = self.g;
        let x = &g.atys[it as usize];
        let mut q = x.tok;
        while !matches!(g.tok(q) & 63, k::SEMI | k::EOF | k::RC) {
            if g.tok(q) & 63 == k::LIFE {
                return true;
            }
            q += 1;
        }
        g.bounds
            .slice(x.b0 as usize, x.nb as usize)
            .iter()
            .any(|b| b.tr & BIND == 0 && self.trait_lives(b.tr, 0) != 0)
    }
    /// Does the `impl Trait` numbered `it` say how long it lives: `impl Tr + 'a`?
    pub(super) fn opaque_lives(&self, it: u32) -> bool {
        let start = self.g.atys[it as usize].tok;
        (start + 1..impl_end(self.g, start))
            .any(|q| self.g.tok(q) & 63 == k::LIFE && (q == start + 1 || self.g.tok(q - 1) == k::PLUS))
    }
    /// Does the trait, or one that comes with it, say how long its types live? 0: no, 1: for ever, 2: as long as
    /// something else.
    pub(super) fn trait_lives(&mut self, tr: u32, depth: u32) -> u8 {
        if let Some(r) = self.tl.known.traits.get(&tr) {
            return *r;
        }
        let g = self.g;
        let x = &g.traits[tr as usize];
        let (mut q, mut deep, mut r) = (x.tok, 0, 0);
        // `trait T: A + 'a where Self: 'b {`
        let mut own = true;
        while !matches!(g.tok(q) & 63, k::LC | k::SEMI | k::EOF) {
            match g.tok(q) {
                k::LT => deep += 1,
                k::SHL => deep += 2,
                k::GT => deep -= 1,
                k::SHR => deep -= 2,
                t if t == kw(s::WHERE) || t == k::COMMA && deep == 0 => {
                    own = g.tok(q + 1) == kw(s::SELFTY) && g.tok(q + 2) == k::COLON
                }
                t if t & 63 == k::LP => q += t >> 6,
                t if t & 63 == k::LIFE && deep == 0 && own => r = if t >> 6 == s::STATIC || r == 1 { 1 } else { 2 },
                _ => {}
            }
            q += 1;
        }
        if x.state == 0 {
            crate::decls::trait_bounds(g, tr as usize);
        }
        let x = &g.traits[tr as usize];
        if r != 1 && depth < 20 {
            for b in g.bounds.slice(x.b0 as usize, x.ns as usize) {
                if b.tr & BIND == 0 && b.tr != tr {
                    match self.trait_lives(b.tr, depth + 1) {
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
            if t & LOCAL != 0 {
                return;
            }
            match self.g.tys[(t & BASE) as usize] {
                Tk::Param(i) => l.push(PARAM | i),
                _ => {
                    l.push(PROJ | tys.len() as u32);
                    tys.push(t);
                }
            }
            return;
        }
        l.extend((0..o.n).map(|_| UNKNOWN));
        for t in o.parts {
            self.unknown(t, l, tys);
        }
    }
    /// `Self`, `Self::Item` or an alias stood at `start`, up to the cursor: what the header of the impl, the item or
    /// the alias says. `said`: the lifetimes in the text itself, `parts`: those of its type arguments.
    fn said_elsewhere(
        &mut self,
        t: Ty,
        start: u32,
        alias: Option<usize>,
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
            if self.p != start + 3 {
                return None;
            }
            let name = g.tok(start + 2) >> 6;
            let q = self.item_type(im, name)?;
            if g.tok(q) != k::EQ {
                return None;
            }
            let (r, p) = self.read_at(q + 1)?;
            let l = self.said_here(&p);
            if t != r && t < LOCAL && mods(t) == 0 && matches!(g.tys[t as usize], Tk::Proj(..)) {
                self.slo.rec.as_mut().unwrap().items.push((t, r));
            }
            return Some(l);
        }
        let a = self.known_alias(alias?)?;
        // Its lifetimes come first, all or none.
        let own = said.len().checked_sub(parts.iter().map(|p| p.len()).sum())?;
        let of = |x: u32| {
            let i = a.names.iter().position(|n| n.1 + 1 == x);
            i.filter(|i| *i < own)
                .map_or(if x == BOUND { BOUND } else { UNKNOWN }, |i| said[i])
        };
        // Parameters that are left out are what their defaults say, which may name those before them.
        let mut parts = parts.to_vec();
        for default in a.defaults.get(parts.len()..).unwrap_or(&[]) {
            let Some(l) = default.as_ref().and_then(|p| put_in(p, of, &parts)) else {
                break;
            };
            parts.push(l);
        }
        put_in(&a.is, of, &parts)
    }
    /// The lifetimes of the type in the header of impl `im`.
    pub(super) fn own_header(&mut self, im: usize) -> Option<Pat> {
        if self.slo.rec.as_ref().unwrap().me.is_none() {
            let x = self.g.impl_at(im);
            let (_, p) = self.read_at(if x.for_tok != 0 { x.for_tok + 1 } else { x.ty_tok })?;
            self.slo.rec.as_mut().unwrap().me = Some(p);
        }
        self.slo.rec.as_ref().unwrap().me.clone()
    }
    /// The list of `p` for the type that is being read, which gets its types.
    fn said_here(&mut self, p: &Pat) -> Vec<u32> {
        let mut l = vec![];
        put_behind(&mut l, &mut self.slo.rec.as_mut().unwrap().tys, p);
        l
    }
    /// What the type at `q` says, outside of the text that is being read.
    fn read_at(&mut self, q: u32) -> Option<(Ty, Pat)> {
        let p = std::mem::replace(&mut self.p, q);
        let b = &mut self.slo.binders[0];
        let (inputs, elides) = (b.inputs.clone(), std::mem::replace(&mut b.elides, ARGS));
        let was = std::mem::replace(&mut self.marking, true);
        let c = self.slo.rec.as_mut().unwrap();
        let (n, tys) = (c.l.len(), std::mem::take(&mut c.tys));
        let t = self.ty_unsized();
        self.p = p;
        self.marking = was;
        let b = &mut self.slo.binders[0];
        (b.inputs, b.elides) = (inputs, elides);
        let c = self.slo.rec.as_mut().unwrap();
        Some((t, Pat { l: c.l.split_off(n), tys: std::mem::replace(&mut c.tys, tys) }))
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
    /// The same for an ADT with the lifetimes at `lt`, with numbers in the order of the list, so that they are those of
    /// the arguments.
    fn item_names(&mut self, lt: u32) {
        self.start_record(&[lt], None);
        for (i, n) in self.slo.binders[0].names.iter_mut().enumerate() {
            n.1 = i as u32;
        }
        self.slo.binders[0].n = self.slo.binders[0].names.len() as u32;
    }
    /// Where names at `q` in the body are looked up: a block may have items of its own.
    fn module_at(&self, q: u32) -> u32 {
        self.tl
            .mods
            .iter()
            .find(|m| (m.0..m.1).contains(&q))
            .map_or(self.module, |m| m.2)
    }
    /// The type at `q` in the body of a fn with these lifetimes.
    /// `own`: one that is left out gets a number of its own, behind those of the fn.
    pub(super) fn known_at(&mut self, q: u32, sig: &Sig, own: bool) -> Option<Pat> {
        let (p, old, marking, module) = (self.p, std::mem::take(&mut self.slo), self.marking, self.module);
        self.module = self.module_at(q);
        self.start_record(&[], None);
        let b = &mut self.slo.binders[0];
        b.names = sig.names.iter().map(|n| (n.0, n.1 - 1)).collect();
        b.n = sig.n - 1;
        if own {
            b.elides = ARGS;
        }
        self.slo.rec.as_mut().unwrap().body = true;
        self.p = q;
        let r = guard(|| {
            self.ty_unsized();
            self.recorded()
        })
        .ok();
        (self.p, self.slo, self.marking, self.module) = (p, old, marking, module);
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
        self.module = self.module_at(q);
        self.start_record(&[], None);
        let b = &mut self.slo.binders[0];
        (b.names, b.n) = (sig.names.iter().map(|n| (n.0, n.1 - 1)).collect(), sig.n - 1);
        self.slo.rec.as_mut().unwrap().body = true;
        self.p = q;
        let r = guard(|| self.ask(NONE)).ok().flatten();
        (self.p, self.slo, self.marking, self.module) = (p, old, marking, module);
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
        Pat { l: std::mem::take(&mut c.l), tys: std::mem::take(&mut c.tys) }
    }

    /// Reads something elsewhere, with what is known here. `None` if there is an error in it.
    pub(super) fn read<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let mut fx = self.readers.pop().unwrap_or_else(|| Box::new(Fx::new(self.g)));
        std::mem::swap(&mut fx.tl.known, &mut self.tl.known);
        let r = guard(|| f(&mut fx)).ok();
        std::mem::swap(&mut fx.tl.known, &mut self.tl.known);
        // One that stopped in the middle is of no more use.
        if r.is_some() {
            (fx.slo, fx.marking, fx.used) = (Default::default(), false, true);
            self.readers.push(fx);
        }
        r
    }
    fn known_alias(&mut self, a: usize) -> Option<Rc<KnownAlias>> {
        if let Some(x) = self.tl.known.aliases.get(&a) {
            return x.clone();
        }
        let r = self.read(|fx| {
            let x = fx.g.aliases[a];
            fx.reset();
            (fx.p, fx.module) = (x.tok, x.module);
            fx.generics(x.gt & !GC, 0, false);
            fx.start_record(&[x.lt], None);
            fx.ty_unsized();
            let is = fx.recorded();
            let mut defaults = vec![];
            for i in 0..x.np as u32 {
                let default = fx.default_at(x.gt & !GC, i);
                defaults.push(default.map(|q| {
                    fx.p = q;
                    fx.ty_unsized();
                    fx.recorded()
                }));
            }
            Rc::new(KnownAlias { is, names: fx.end_record(), defaults })
        });
        self.tl.known.aliases.insert(a, r.clone());
        r
    }
    /// The impl number `im` of `G::timpls`, as `G::impl_at` counts: by a fn in it, or else only one of this crate.
    pub(super) fn impl_of_trait(&self, im: u32) -> Option<usize> {
        let g = self.g;
        let x = &g.timpls[im as usize];
        if let Some(f) = g
            .iitems
            .slice(x.items as usize, g.traits[x.tr as usize].nf as usize)
            .iter()
            .find(|f| **f != 0)
        {
            return (g.fns[di(*f)].imp as usize).checked_sub(1);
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
                .map(|x| di(x.1) as u32);
        }
        let mut q = x.for_tok.max(x.ty_tok);
        while g.tok(q) & 63 != k::LC {
            q += 1;
        }
        let end = q + (g.tok(q) >> 6);
        q += 1;
        while q < end {
            let t = g.tok(q);
            if t == kw(s::TYPE) && g.tok(q + 1) == tok(k::IDENT, name) {
                return Some(q + 2);
            }
            q += if matches!(t & 63, k::LP | k::LB | k::LC | k::NTO) {
                (t >> 6) + 1
            } else {
                1
            };
        }
        None
    }
    /// The lifetimes in the signature of fn `f`, or `None` if they cannot be read.
    pub(super) fn known_sig(&mut self, f: u32) -> Option<Rc<Sig>> {
        if let Some(x) = self.tl.known.sigs.get(&f) {
            return x.clone();
        }
        let fun = &self.g.fns[f as usize];
        let r = if fun.derived() && fun.import == 2 {
            self.ctor_sig(f)
        } else if fun.sig == 0 || fun.derived() || fun.asyn && self.g.flow_of(fun.sig) != CORO {
            None
        } else {
            let im = (fun.imp as usize).checked_sub(1);
            self.read(|fx| fx.read_lifetimes(fun, im)).flatten().map(Rc::new)
        };
        self.tl.known.sigs.insert(f, r.clone());
        r
    }
    fn read_lifetimes(&mut self, fun: &Func, im: Option<usize>) -> Option<Sig> {
        let g = self.g;
        self.reset();
        (self.p, self.module, self.self_ty) = (fun.sig, fun.module, fun.self_ty);
        let end = self.p + (self.t() >> 6);
        let tr = fun.of_trait().is_some();
        if fun.igt | fun.gt != 0 || tr {
            self.generics(fun.igt, fun.gt, tr);
        }
        if fun.igt | fun.gt | fun.tr != 0 {
            self.scope_item(fun.tr);
            (self.kb, self.pl) = ((fun.b0, fun.nb as u32), fun.gt);
        }
        self.wh = fun.sig;
        self.p += 1;
        let own = match im {
            Some(i) => g.impl_at(i).lt,
            None if fun.of_trait().is_some() => g.traits[fun.tr as usize - 1].lt,
            None => 0,
        };
        let mine = if fun.gt != 0 { fun.gt } else { own_list(g, fun.sig) };
        self.start_record(&[own, mine], im);
        self.slo.rec.as_mut().unwrap().opaques = (fun.opaques, fun.of_trait(), false);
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
                let named = amp && self.t() & 63 == k::LIFE;
                self.p += named as u32;
                if amp {
                    me = self.slot(if named { g.tok(self.p - 1) >> 6 } else { s::UNDERSCORE });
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
                    let name = self.adt_of(fun.self_ty).map(|a| g.adts[a as usize].name);
                    if name.is_none()
                        || (from..self.p).any(|q| {
                            g.tok(q) == kw(s::SELFTY) || Some(g.tok(q) >> 6) == name && g.tok(q) & 63 == k::IDENT
                        })
                    {
                        self.refs_to_self(t, &p.l, fun.self_ty, &mut l);
                    }
                    // Else only the other parameters count.
                    if l.is_empty() {
                        self.slo.binders[0].inputs.clear();
                    }
                    if let [x] = l[..] {
                        if slot(x) == Slot::Region(x) && x != STATIC && x < BOUND {
                            me = Some((0, x - 1));
                        }
                    }
                    p
                } else {
                    let mut p = self.recorded();
                    if im.is_some() {
                        let me = self.own_header(im?)?;
                        put_behind(&mut p.l, &mut p.tys, &me);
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
                if !g.colon(self.p, end) {
                    return None;
                }
                self.skip_to(k::COLON);
                self.p += 1;
                if self.t() == k::DOT2 {
                    break;
                }
                self.ty_unsized();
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
            if let Some((_, i)) = me {
                self.slo.binders[0].inputs = vec![(i, 0)];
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
                None => fun.of_trait().map_or(0, |t| g.find_where(g.traits[t as usize].tok)),
            },
            g.find_where(end + 1),
        ];
        let heads: Vec<(u32, Option<Ty>)> = heads
            .into_iter()
            .map(|q| (q, None))
            .chain(self.slo.rec.as_ref().unwrap().impls.iter().map(|x| (x.0, Some(x.1))))
            .collect();
        self.read_bounds(&heads, &mut r.outlives, &mut r.types, Some(&mut r.asks));
        self.by_traits(fun, &mut r.types);
        // Of what the impl is for holds what its type asks, even if no parameter has it.
        if let Some(p) = im.and_then(|i| self.own_header(i)) {
            self.implied(fun.self_ty, &p.l, &p.tys, &mut r.outlives, &mut r.types);
            r.me = Some(p);
        }
        r.n = self.number_names();
        // Also what the arguments of the trait in the header ask.
        if let Some(x) = im.map(|i| g.impl_at(i)).filter(|x| x.for_tok != 0) {
            for (t, p) in self
                .read_ask(x.ty_tok, fun.self_ty)
                .iter()
                .flat_map(|a| a.types.iter().zip(&a.args))
            {
                self.implied(*t, &p.l, &p.tys, &mut r.outlives, &mut r.types);
            }
        }
        r.names = self.names_read();
        r.hides = self.slo.rec.as_mut().unwrap().hides.take();
        if let Some(h) = &mut r.hides {
            h.all |= fun.tr != 0;
        }
        if let Some(tr) = fun.of_trait() {
            let a = self.own_trait(tr, &r);
            r.asks.push(a);
        }
        r.late = self.late(&r, mine & !GC, heads[3].0);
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
        // The bounds of `T::Of<'a, 'b>` hold for its lifetimes, which are not kept.
        let lends = |t: &Ty| {
            *t < LOCAL
                && mods(*t) == 0
                && matches!(g.tys[*t as usize], Tk::Proj(it, _) if !g.opaque(it)
                    && matches!(g.tok(g.atys[it as usize].tok - 1), k::GT | k::SHR))
        };
        if r.params.iter().any(|p| p.tys.iter().any(lends)) {
            for a in 1..r.n {
                r.outlives.extend((1..r.n).filter(|b| *b != a).map(|b| (a, b | PERHAPS)));
            }
        }
        for l in [&mut r.outlives, &mut r.types] {
            l.sort();
            l.dedup();
        }
        Some(r)
    }
    /// What the `impl Trait` at `start`, up to the cursor, says of what it hides.
    fn read_hides(&mut self, start: u32) {
        let g = self.g;
        let uses = (start..self.p).find(|q| g.tok(*q) == kw(s::USE));
        let mut h = Hides { all: uses.is_none() && g.edition_of(start) >= "2024", ..Default::default() };
        let (mut deep, mut own) = (0, start);
        for q in start..self.p {
            match g.tok(q) {
                k::LT => deep += 1,
                k::SHL => deep += 2,
                k::GT => deep -= 1,
                k::SHR => deep -= 2,
                // What `Fn(&T) -> &T` leaves out is its own, any at each call.
                t if t & 63 == k::LP && matches!(g.tok(q - 1), x if x & 63 == k::IDENT || x == kw(s::FN)) => {
                    own = own.max(fn_type_end(g, q))
                }
                k::AND if q < own && g.tok(q + 1) & 63 != k::LIFE => {}
                t if q < own && t == s::UNDERSCORE << 6 | k::LIFE => {}
                k::AND if g.tok(q + 1) & 63 != k::LIFE => {
                    if let Some((0, i)) = self.bound_by(s::UNDERSCORE) {
                        h.may.push(i + 1);
                        if deep > 0 {
                            h.items.push(i + 1);
                        }
                    }
                }
                t if t & 63 == k::LIFE => {
                    let Some((0, i)) = self.bound_by(t >> 6) else {
                        if t >> 6 == s::STATIC {
                            if deep == 0 { &mut h.outlives } else { &mut h.items }.push(STATIC);
                        }
                        continue;
                    };
                    if deep > 0 && uses.is_none_or(|u| q < u) {
                        h.items.push(i + 1);
                    }
                    if uses.is_none_or(|u| q > u) {
                        h.may.push(i + 1);
                    }
                    if deep == 0 && (g.tok(q - 1) == k::PLUS || q == start + 1) {
                        h.outlives.push(i + 1);
                    }
                }
                t if (t & 63 == k::IDENT
                    || matches!(t & 63, k::KW)
                        && matches!(t >> 6, s::CRATE | s::SUPER | s::SELF)
                        && g.tok(q + 1) == k::PATH)
                    && q >= own
                    && self.leaves_out(q) =>
                {
                    if let Some((0, i)) = self.bound_by(s::UNDERSCORE) {
                        h.may.push(i + 1);
                        if deep > 0 {
                            h.items.push(i + 1);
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
            h.may.extend(&l.may);
            h.items.extend(&l.items);
            h.outlives.clear();
        }
        c.hides = Some(h);
    }
    /// Has it a bound as `for<'a> Tr<'a>`, with a `trait Tr<'a>: 'a`? Then it outlives all.
    fn outlives_any(&mut self, start: u32) -> bool {
        let g = self.g;
        (start..self.p).any(|q| {
            if g.tok(q) != kw(s::FOR) || g.tok(q + 1) != k::LT || g.tok(q + 2) & 63 != k::LIFE {
                return false;
            }
            let (any, name) = (g.tok(q + 2), g.skip_angles(q + 1));
            if g.tok(name) & 63 != k::IDENT || g.tok(name + 1) != k::LT || g.tok(name + 2) != any {
                return false;
            }
            let at = std::mem::replace(&mut self.p, name + 1);
            let of = guard(|| self.tpath(g.tok(name)));
            self.p = at;
            let Some(tr) = of.ok().filter(|x| dk(*x) == d::TRAIT) else {
                return false;
            };
            let own = g.traits[di(tr)].lt;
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
        let sym = g.tok(q) >> 6;
        if g.tok(q - 1) == k::PATH || g.tok(q + 1) == k::EQ || self.psc.iter().any(|x| x.0 == sym) {
            return false;
        }
        let at = std::mem::replace(&mut self.p, q + 1);
        let of = guard(|| self.tpath(g.tok(q))).map_or(0, |x| match dk(x) {
            d::TRAIT => g.traits[di(x)].lt,
            d::ALIAS => g.aliases[di(x)].lt,
            d::TYPE => self.adt_of(di(x) as u32).map_or(0, |a| g.adts[a as usize].lt),
            _ => 0,
        });
        let end = std::mem::replace(&mut self.p, at);
        !g.lifes_of(of).is_empty() && !(g.tok(end) == k::LT && g.tok(end + 1) & 63 == k::LIFE)
    }
    /// `impl Trait` at `start` in a signature that was read before.
    #[cold]
    pub(super) fn impl_known(&mut self, start: u32) -> Ty {
        let g = self.g;
        self.p = impl_end(g, start);
        if self.slo.rec.as_ref().unwrap().opaques.2 {
            self.read_hides(start);
        }
        let (last, tr, ret) = self.slo.rec.as_ref().unwrap().opaques;
        let n = self.psc.len() as u32;
        if !ret {
            let t = t::PARAM0 + n;
            self.psc.push((opaque::NONAME, t, 0));
            self.slo.rec.as_mut().unwrap().impls.push((start, t));
            return t;
        }
        if let Some(tr) = tr {
            // As `ret_ty` made it.
            let own: Vec<Ty> = (g.traits[tr as usize].np as u32..n).map(|i| t::PARAM0 + i).collect();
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
        let mut it = last;
        while it != 0 && g.atys[it as usize - 1].tok != start {
            it = g.atys[it as usize - 1].name;
        }
        if it == 0 {
            fail(start, "an opaque type that is not known");
        }
        let own: Vec<Ty> = (0..n).map(|i| t::PARAM0 + i).collect();
        g.intern(Tk::Proj(it - 1, g.intern_tuple(&own)))
    }
    /// In a trait `Self` is known to be of just that trait.
    fn own_trait(&self, tr: u32, sig: &Sig) -> Ask {
        let x = &self.g.traits[tr as usize];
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
            self.unknown(t::PARAM0 + i, &mut p.l, &mut p.tys);
            p
        };
        Ask {
            who: t::PARAM0,
            tr,
            lifes,
            types: vec![],
            args: (1..x.np as u32).map(own).collect(),
            items: vec![],
        }
    }
    /// The lifetimes of the references in the type `t` of `self` that lead to something with the type `me` in it.
    fn refs_to_self(&self, t: Ty, l: &[u32], me: Ty, out: &mut Vec<u32>) {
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
        t == if me == NONE { t::PARAM0 } else { me }
            || me != NONE && mods(t) == 0 && self.adt_of(t).is_some_and(|a| self.adt_of(me) == Some(a))
            || self.opened(t).parts.into_iter().any(|t| self.has_self(t, me))
    }
    /// See `Sig::late`. `list`: the `<..>` of the fn, `wh`: its `where`, or 0.
    fn late(&self, r: &Sig, list: u32, wh: u32) -> Vec<bool> {
        let g = self.g;
        let (mut own, mut asked) = (vec![], vec![]);
        let mut bound = false;
        if list != 0 {
            for q in list + 1..g.skip_angles(list) {
                match g.tok(q) {
                    t if t & 63 == k::LIFE => {
                        if bound {
                            asked.push(t >> 6)
                        } else {
                            own.push(t >> 6)
                        }
                    }
                    k::COLON => {
                        bound = true;
                        if g.tok(q - 1) & 63 == k::LIFE {
                            asked.push(g.tok(q - 1) >> 6);
                        }
                    }
                    // Only lifetimes come before the first bound of a type; what is in the bounds of others is asked
                    // for in any case.
                    k::COMMA if g.tok(q + 1) & 63 == k::LIFE && matches!(g.tok(q + 2), k::COMMA | k::COLON | k::GT) => {
                        bound = false
                    }
                    _ => {}
                }
            }
        }
        if wh != 0 {
            let mut q = wh;
            while !matches!(g.tok(q) & 63, k::LC | k::SEMI | k::EOF) {
                if g.tok(q) & 63 == k::LIFE {
                    asked.push(g.tok(q) >> 6);
                }
                q += 1;
            }
        }
        (0..r.n)
            .map(|i| match r.names.iter().find(|n| n.1 == i) {
                Some((n, _)) => own.contains(n) && !asked.contains(n) && r.params.iter().any(|p| p.l.contains(&i)),
                None => i != STATIC,
            })
            .collect()
    }
    /// What the traits of the type parameters, and of types like `[T; N]`, say of how long these live: for ever, or not
    /// known, so as long as anything.
    fn by_traits(&mut self, fun: &Func, types: &mut Vec<(Ty, u32)>) {
        let g = self.g;
        let bounds = g.bounds.slice(fun.b0 as usize, fun.nb as usize);
        for b in bounds.iter().filter(|b| b.tr & BIND == 0) {
            self.lives_by(g.trargs(b.tr, &b.args)[0], b.tr, types);
        }
        // For another type than a parameter an impl has to prove what its trait asks.
        if let Some(tr) = fun.of_trait().filter(|_| fun.self_ty < LOCAL && mods(fun.self_ty) == 0) {
            if matches!(g.tys[fun.self_ty as usize], Tk::Param(_)) {
                self.lives_by(fun.self_ty, tr, types);
            }
        }
    }
    fn lives_by(&mut self, t: Ty, tr: u32, types: &mut Vec<(Ty, u32)>) {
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
            let (mut p, mut deep, mut who, mut head, mut item) = (q + 1, 0, param.map(Ok), param.is_none(), false);
            while p < end {
                let t = g.tok(p);
                // The first bound of an `impl Trait` stands behind the `impl`.
                let before = if param.is_some() && p == q + 1 {
                    k::PLUS
                } else {
                    g.tok(p - 1)
                };
                if let (0, Some(Ok(who)), Some(asks), k::COLON | k::PLUS) = (deep, who, &mut asks, before) {
                    asks.extend(self.read_ask(p, who));
                }
                match t & 63 {
                    k::COMMA | k::RP | k::RB | k::GT | k::SHR | k::GE | k::SHREQ if param.is_some() && deep <= 0 => {
                        break
                    }
                    k::KW if param.is_some() && t == kw(s::WHERE) => break,
                    k::LC | k::SEMI | k::EOF if !list => break,
                    k::LP | k::LB | k::LC | k::NTO => {
                        p += (t >> 6) + 1;
                        head = false;
                        continue;
                    }
                    k::HASH if deep == 0 && head => {
                        p = g.generic_attrs(p);
                        continue;
                    }
                    k::LT => deep += 1,
                    k::SHL => deep += 2,
                    k::GT => deep -= 1,
                    k::SHR => deep -= 2,
                    k::COMMA if deep == 0 => {
                        (who, head, own) = (None, true, false);
                        p += 1;
                        continue;
                    }
                    k::IDENT if deep > 0 && g.tok(p + 1) == k::COLON => item = true,
                    k::COMMA => item = false,
                    // It is said of an associated type: of which one is not kept.
                    k::LIFE if deep > 0 && item && matches!(g.tok(p - 1), k::COLON | k::PLUS) => {
                        let to = self.bound_by(t >> 6);
                        types.push((NONE, self.slo.rec.as_ref().unwrap().region(to, t >> 6)));
                    }
                    k::LIFE if deep == 0 && head => who = Some(Err(t >> 6)),
                    // Not that of a pointer, as in `F: Fn() -> &'static T`.
                    k::LIFE if deep == 0 && matches!(before, k::COLON | k::PLUS) => {
                        let to = self.bound_by(t >> 6);
                        let to = self.slo.rec.as_ref().unwrap().region(to, t >> 6);
                        match who {
                            Some(Err(a)) => {
                                let a = self.bound_by(a);
                                if let Some((0, a)) = a {
                                    out.push((a + 1, to));
                                }
                            }
                            Some(Ok(i)) => types.push((i, to)),
                            None if own => self.own_outlives(to, out, types),
                            None => types.push((NONE, to)),
                        }
                    }
                    // A constant lives for ever: `struct A<const N: usize>`, `&'a A<N>`.
                    k::KW if deep == 0 && head && t == kw(s::CONST) => {
                        if let Some(x) = self.psc.iter().find(|x| x.0 == g.tok(p + 1) >> 6) {
                            types.push((x.1, STATIC));
                        }
                    }
                    k::IDENT | k::KW if deep == 0 && head && g.tok(p + 1) == k::COLON => {
                        who = self.psc.iter().find(|x| x.0 == t >> 6 && x.2 == 0).map(|x| Ok(x.1));
                        own = who.is_none() && t == kw(s::SELFTY);
                    }
                    _ => {}
                }
                head = false;
                p += 1;
            }
        }
    }
    /// `Self: 'to` in an impl.
    fn own_outlives(&mut self, to: u32, out: &mut Vec<(u32, u32)>, types: &mut Vec<(Ty, u32)>) {
        let Some(p) = self.slo.rec.as_ref().unwrap().item.and_then(|i| self.own_header(i)) else {
            return types.push((NONE, to));
        };
        for x in &p.l {
            match slot(*x) {
                Slot::Region(BOUND | UNKNOWN) => {}
                Slot::Region(x) => out.push((x, to)),
                Slot::Param(i) => types.push((t::PARAM0 + i, to)),
                Slot::Proj(_) => types.push((NONE, to)),
            }
        }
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
        let g = self.g;
        let mut p = if g.tok(q) == kw(s::FOR) {
            g.skip_angles(q + 1)
        } else {
            q
        };
        while matches!(g.tok(p) & 63, k::IDENT | k::KW | k::PATH) && g.tok(p) != kw(s::WHERE) {
            p += 1;
        }
        if p == q || g.tok(p) != k::LT && g.tok(p) & 63 != k::LP {
            return None;
        }
        let (at, half) = (self.p, (self.half, self.halfo));
        (self.p, self.half, self.halfo) = (q, false, false);
        self.binder(false);
        self.slo.rec.as_mut().unwrap().bound = true;
        let r = guard(|| self.ask(who)).ok().flatten();
        self.slo.binders.truncate(1);
        self.marking = false;
        let c = self.slo.rec.as_mut().unwrap();
        c.bound = false;
        c.starts.clear();
        self.recorded();
        (self.p, self.half, self.halfo) = (at, half.0, half.1);
        r
    }
    fn ask(&mut self, who: Ty) -> Option<Ask> {
        self.for_lifetimes();
        self.p += 1;
        let tr = self.tpath(self.g.tok(self.p - 1));
        if dk(tr) != d::TRAIT {
            return None;
        }
        let mut r = Ask {
            who,
            tr: di(tr) as u32,
            lifes: vec![],
            types: vec![],
            args: vec![],
            items: vec![],
        };
        if self.t() & 63 == k::LP {
            let end = self.p + (self.t() >> 6);
            self.p += 1;
            self.slot_args();
            while self.p < end {
                self.ty_unsized();
                r.args.push(self.recorded());
                if !self.eat(k::COMMA) && self.p != end {
                    return None;
                }
            }
            self.p = end + 1;
            self.slot_out();
            if self.eat(k::ARROW) {
                self.ty();
                r.items.push((s::OUTPUT, self.recorded()));
            }
            return Some(r);
        }
        self.open_lt();
        while !matches!(self.t(), k::GT | k::SHR | k::GE | k::SHREQ) {
            if self.t() & 63 == k::LIFE {
                let name = self.t() >> 6;
                let to = self.bound_by(name);
                r.lifes.push(self.slo.rec.as_ref().unwrap().region(to, name));
                self.p += 1;
            } else {
                let name = (self.t() & 63 == k::IDENT && self.peek(1) == k::EQ).then_some(self.t() >> 6);
                if name.is_some() {
                    self.p += 2;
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
        if o.open && t & LOCAL == 0 && matches!(self.g.tys[(t & BASE) as usize], Tk::Proj(..)) {
            let u = self.known_here(t);
            if u != t && u & LOCAL == 0 && !self.opened(u).open {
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
        if let ([x], [_]) = (l, tys) {
            if matches!(slot(*x), Slot::Proj(_)) {
                let (mut l, mut tys) = (vec![], vec![]);
                self.unknown(t, &mut l, &mut tys);
                if !matches!(l[..], [x] if matches!(slot(x), Slot::Proj(_))) {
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
        if let ([x, ..], Tk::Dyn(d, ..)) = (own, if mods(t) == 0 { self.g.tys[t as usize] } else { Tk::Prim }) {
            let tr = self.g.shape(d).0;
            if *x != STATIC && *x < BOUND && tr != NONE && self.trait_lives(tr, 0) == 1 {
                out.push((*x, STATIC | PERHAPS));
            }
        }
        // The text says `T::Elem`, which a bound says is `L` or `Vec<L>`: then it is `L` that lives so long.
        let mut named: Vec<(Ty, u32)> = vec![];
        let mut all = |l: &[u32], y: u32| {
            for x in l {
                match slot(*x) {
                    Slot::Region(BOUND | UNKNOWN | STATIC) => {}
                    Slot::Region(x) => out.push((x, y)),
                    Slot::Param(i) => types.push((t::PARAM0 + i, y)),
                    Slot::Proj(i) => types.push((tys.get(i as usize).copied().unwrap_or(NONE), y)),
                }
            }
        };
        // An `impl Trait` that says how long it lives asks nothing of what it captures, and what one that does not
        // would ask is not to be assumed.
        if mods(t) != 0
            && matches!(self.g.tys[(o.parts[0] & BASE) as usize], Tk::Proj(it, _) if mods(o.parts[0]) == 0
                && self.g.opaque(it))
        {
            return;
        }
        if mods(t) != 0 {
            if let ([y], true) = (own, !matches!(own, [BOUND])) {
                all(parts[0], *y);
                if parts[0].iter().any(|x| matches!(slot(*x), Slot::Proj(_))) {
                    self.params_live(o.parts[0], *y, types);
                }
            }
            return;
        }
        // What the trait asks of its arguments is not read.
        if matches!(self.g.tys[(t & BASE) as usize], Tk::Dyn(..)) && own.len() > 1 {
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
                let i = i.wrapping_sub(t::PARAM0) as usize;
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
    fn known_here(&mut self, t: Ty) -> Ty {
        let u = self.known_in_scope(t);
        let bounds = self.g.bounds.slice(self.kb.0 as usize, self.kb.1 as usize);
        if u != t && u & LOCAL == 0 || !self.env.is_empty() || bounds.iter().all(|b| b.tr & BIND == 0) {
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
    fn known_in_scope(&mut self, t: Ty) -> Ty {
        // Outside of bodies it would be left as it stands.
        let (inbody, waiting) = (std::mem::replace(&mut self.inbody, true), self.pending.len());
        // Mostly its bound is one of another fn, and cannot be proved here: that is no error, which would cost much
        // to throw and to catch.
        let missed = std::mem::replace(&mut self.missed, 1);
        let u = guard(|| self.nz(t))
            .ok()
            .filter(|_| self.missed == 1)
            .map_or(t, |u| self.norm(u, false));
        (self.inbody, self.missed) = (inbody, missed);
        self.pending.truncate(waiting);
        u
    }
    /// `t` lives for `y`, and so do the parameters it is made of.
    fn params_live(&mut self, t: Ty, y: u32, types: &mut Vec<(Ty, u32)>) {
        if t == NONE || t & LOCAL != 0 {
            return;
        }
        if mods(t) == 0 {
            match self.g.tys[t as usize] {
                Tk::Param(_) => return types.push((t, y)),
                // What an `impl Trait` captures may live shorter than it.
                Tk::Proj(it, _) if self.g.opaque(it) => return,
                Tk::Proj(it, a) => {
                    // The bounds of the fn are not in `env` when only its signature is read.
                    let bounds = self.g.bounds.slice(self.kb.0 as usize, self.kb.1 as usize);
                    let told = bounds
                        .iter()
                        .filter(|b| b.tr == BIND | it && b.args & LOCAL == 0)
                        .map(|b| self.pair(b.args))
                        .find(|b| b.0 == a);
                    let u = match told {
                        Some(b) => b.1,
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
    fn entries(&self, t: Ty) -> usize {
        let o = self.opened(self.own_item(t));
        if o.open {
            1
        } else {
            o.n as usize + o.parts.iter().map(|t| self.entries(*t)).sum::<usize>()
        }
    }
    /// The lifetimes in the impl number `im` of `G::timpls`.
    pub(super) fn known_head(&mut self, im: u32) -> Option<Rc<Head>> {
        if let Some(x) = self.tl.known.heads.get(&im) {
            return x.clone();
        }
        let r = self.impl_of_trait(im).and_then(|i| {
            self.read(|fx| fx.read_head(i, im as usize, None, &mut vec![], &mut vec![]))
                .flatten()
                .map(Rc::new)
        });
        self.tl.known.heads.insert(im, r.clone());
        r
    }
    /// The same, and what the impl asks for itself.
    pub(super) fn known_needs(&mut self, im: u32) -> Option<Rc<Needs>> {
        if let Some(x) = self.tl.known.needs.get(&im) {
            return x.clone();
        }
        let r = self.impl_of_trait(im).and_then(|i| {
            self.read(|fx| {
                let mut r = Needs::default();
                r.head = fx.read_head(i, im as usize, Some(&mut r.asks), &mut r.outlives, &mut r.types)?;
                Some(r)
            })
            .flatten()
            .map(Rc::new)
        });
        self.tl.known.needs.insert(im, r.clone());
        r
    }
    fn read_head(
        &mut self,
        i: usize,
        im: usize,
        asks: Option<&mut Vec<Ask>>,
        outlives: &mut Vec<(u32, u32)>,
        types: &mut Vec<(Ty, u32)>,
    ) -> Option<Head> {
        let g = self.g;
        let (x, tr) = (g.impl_at(i), g.timpls[im].tr);
        self.reset();
        self.enter_impl(x, tr, g.timpls[im].args);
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
        if g.traits[tr as usize].np > 1 || asks.is_some() && g.traits[tr as usize].lt != 0 {
            // Behind the last name of the path.
            let mut q = x.ty_tok;
            while g.tok(q) != k::LT {
                if q >= x.for_tok {
                    return None;
                }
                q += 1;
            }
            self.p = q + 1;
            loop {
                if self.t() & 63 == k::LIFE {
                    let name = self.t() >> 6;
                    let to = self.bound_by(name);
                    r.lifes.push(self.slo.rec.as_ref().unwrap().region(to, name));
                    self.p += 1;
                } else {
                    self.ty_unsized();
                    r.args.push(self.recorded());
                }
                if !self.eat(k::COMMA) || self.p >= x.for_tok || self.t() == k::GT {
                    break;
                }
            }
            // Those that are left out have defaults.
            if r.args.len() != g.traits[tr as usize].np as usize {
                return None;
            }
        }
        self.slot_done();
        let t = &g.traits[tr as usize];
        for a in g.atys.slice(t.t0 as usize, t.nt as usize) {
            let Some(q) = self.item_type(i, a.name) else { continue };
            if g.tok(q) != k::EQ {
                continue;
            }
            self.p = q + 1;
            self.ty_unsized();
            let p = self.recorded();
            r.items.push((a.name, p));
        }
        if let Some(asks) = asks {
            self.marking = true;
            let list = x.lt.max(x.gt & !GC);
            self.read_bounds(
                &[(list, None), (g.find_where(x.for_tok.max(x.ty_tok)), None)],
                outlives,
                types,
                Some(asks),
            );
            self.number_names();
        }
        r.n = self.slo.binders[0].n + 1;
        self.end_record();
        Some(r)
    }
    /// The lifetimes in the types of the fields of `a`, in the order of `G::fields` from `Adt::f0` on.
    /// That of a tuple struct or variant as a fn, see `G::ctor_fn`: it takes its fields.
    #[cold]
    fn ctor_sig(&mut self, f: u32) -> Option<Rc<Sig>> {
        let g = self.g;
        let fun = &g.fns[f as usize];
        let id = self.adt_of(fun.ret)?;
        let fields = self.known_fields(id)?;
        let first = if dk(fun.igt) == d::VARIANT {
            g.variants[di(fun.igt)].fields
        } else {
            g.adts[id as usize].fields
        } - g.adt(fun.ret)?.f0;
        let params: Vec<Pat> = fields.l.get(first as usize..(first + fun.nparams) as usize)?.to_vec();
        let n = g.lifes_of(g.adts[id as usize].lt).len() as u32;
        let ret = Pat { l: (1..=n).chain((0..fun.np as u32).map(|i| PARAM | i)).collect(), tys: vec![] };
        Some(Rc::new(Sig { params, ret, n: n + 1, late: vec![false; n as usize + 1], ..Default::default() }))
    }
    pub(super) fn known_fields(&mut self, a: u32) -> Option<Rc<Fields>> {
        if let Some(x) = self.tl.known.fields.get(&a) {
            return x.clone();
        }
        crate::ceval::fields(self.g, a);
        // One that contains itself says nothing new there.
        self.tl.known.fields.insert(a, None);
        let r = self.read(|fx| fx.read_field_lifetimes(a)).flatten().map(Rc::new);
        self.tl.known.fields.insert(a, r.clone());
        r
    }
    fn read_field_lifetimes(&mut self, id: u32) -> Option<Fields> {
        let g = self.g;
        let a = g.adts[id as usize];
        self.enter_adt(&a);
        self.item_names(a.lt);
        let own: Vec<u32> = (0..self.slo.binders[0].n)
            .map(|i| i + 1)
            .chain((0..a.np).map(|i| PARAM | i))
            .collect();
        self.slo.rec.as_mut().unwrap().me = Some(Pat { l: own, tys: vec![] });
        self.slo.rec.as_mut().unwrap().item = Some(0);
        let mut r = Fields::default();
        if !a.is_enum() {
            self.read_fields(a.tok, a.kind, &mut r)?;
        } else {
            let mut p = a.tok + 1;
            for v in a.variants..a.variants + a.nvariants {
                p = g.present(p, NONE, |q| g.skip_variant(q)) + 1;
                let v = g.variants[v as usize];
                self.read_fields(p, v.kind, &mut r)?;
                if v.kind != 2 {
                    p += (g.tok(p) >> 6) + 1;
                }
                if v.tok != 0 {
                    p = g.skip_expr(p + 1);
                }
                p += 1;
            }
        }
        self.read_bounds(&[(a.lt.max(a.gt & !GC), None), (a.wh, None)], &mut r.outlives, &mut r.types, None);
        if r.l.len() != a.nf as usize {
            return None;
        }
        (r.n, r.said, r.said_types) = (self.slo.binders[0].n + 1, r.outlives.clone(), r.types.clone());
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
            for l in [&mut r.outlives, &mut r.types] {
                l.sort();
                l.dedup();
            }
            // What one asks that contains itself, `struct N<'a, 'b>(&'b N<'b, 'a>)`, holds for that too.
            if !own || r.outlives.len() + r.types.len() == old {
                break;
            }
            self.tl.known.fields.insert(id, Some(Rc::new(r.clone())));
        }
        self.end_record();
        Some(r)
    }
    fn read_fields(&mut self, q: u32, kind: u8, r: &mut Fields) -> Option<()> {
        if kind == 2 {
            return Some(());
        }
        let g = self.g;
        let end = q + (g.tok(q) >> 6);
        let mut p = q + 1;
        while p < end {
            p = g.present(p, end, |q| g.skip_field(q, end));
            if p >= end {
                break;
            }
            if g.tok(p) == kw(s::PUB) {
                p += 1;
                if g.tok(p) & 63 == k::LP && kind == 0 {
                    p += (g.tok(p) >> 6) + 1;
                } else if g.tok(p) & 63 == k::LP
                    && matches!(g.tok(p + 1), x if x == kw(s::CRATE) || x == kw(s::SUPER) || x == kw(s::SELF)
                        || x == kw(s::IN))
                {
                    p += (g.tok(p) >> 6) + 1;
                }
            }
            if kind == 0 {
                p += 2;
            }
            self.p = p;
            self.ty_unsized();
            r.l.push(self.recorded());
            r.at.push(p);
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
            return if self.self_ty == NONE || self.life_slots(self.self_ty) == 0 {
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
fn impl_end(g: &G, mut q: u32) -> u32 {
    q += 1;
    loop {
        match g.tok(q) {
            k::LT | k::SHL => {
                q = g.skip_angles(q);
                continue;
            }
            t if matches!(t & 63, k::LP | k::LB) => q += t >> 6,
            t if matches!(t & 63, k::RP | k::RB | k::LC | k::SEMI | k::EOF)
                || matches!(t, k::COMMA | k::GT | k::SHR | k::GE | k::SHREQ | k::EQ)
                || t == kw(s::WHERE) =>
            {
                return q
            }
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
            t if t & 63 == k::LIFE => {
                if std::mem::take(&mut head) {
                    l.push(t >> 6);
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
        match g.tok(q) & 63 {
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
    let mut p = q + (g.tok(q) >> 6) + 1;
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
            t if matches!(t & 63, k::LP | k::LB) => p += t >> 6,
            t if matches!(t & 63, k::RP | k::RB | k::LC | k::SEMI | k::EOF) || t == kw(s::WHERE) => return p,
            _ => {}
        }
    }
}
