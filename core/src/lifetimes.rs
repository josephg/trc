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
