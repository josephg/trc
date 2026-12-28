//! Names that very many traits have an item of, and very many impls of one trait for one kind of type. Usually such
//! lists are short and read from end to end. A long one is sorted once, by the kinds of types (`G::head`) in it, when
//! it is first asked about: else each call and each impl would take longer the larger the program is.
use crate::glob::*;
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

/// Lists up to this length are read as they are. `-Z crowd-items=N` and `-Z crowd-impls=N` set another limit, for tests
/// and timings: what comes out is the same.
pub const CROWD: u32 = 64;
pub struct Crowds {
    /// The limits for `items` and `impls`.
    pub limits: (u32, u32),
    /// For a name and a kind of `Self` the items of that name (in `titems`) in traits with an impl for that kind.
    items: OnceLock<Layers<(u32, u32)>>,
    /// PROTOTYPE, train.rs: what the crate below knew: names that were crowded, how many items and impls there were.
    old_items: Option<(Layers<(u32, u32)>, HashSet<u32>, usize, usize)>,
    old_impls: Option<(Layers<(TraitId, u32, u32)>, usize)>,
    names: OnceLock<HashSet<u32>>,
    /// For a trait, the kind of `Self` and that of `G::second` the impls (+ 1).
    impls: OnceLock<Layers<(TraitId, u32, u32)>>,
}
impl Crowds {
    pub fn new(limits: (u32, u32)) -> Crowds {
        Crowds {
            limits,
            items: OnceLock::new(),
            impls: OnceLock::new(),
            old_items: None,
            old_impls: None,
            names: OnceLock::new(),
        }
    }
    /// The next crate begins with what this one had sorted.
    pub fn go_on(&mut self, old: &Crowds, _: usize) {
        self.old_items = match (old.items.get(), old.names.get()) {
            (Some(l), Some(n)) => Some((l.clone(), n.clone(), l.seen.0, l.seen.1)),
            _ => old.old_items.clone(),
        };
        self.old_impls = match old.impls.get() {
            Some(l) => Some((l.clone(), l.seen.1)),
            None => old.old_impls.clone(),
        };
    }
}
/// Sorted lists, each at least twice as long as the next: adding to them costs little, and there are few.
#[derive(Clone)]
struct Layers<K> {
    l: Vec<Arc<Vec<(K, u32)>>>,
    /// As many items and impls were there.
    seen: (usize, usize),
}
impl<K: Ord + Copy> Layers<K> {
    fn new(l: Vec<(K, u32)>, seen: (usize, usize)) -> Self {
        Layers { l: vec![Arc::new(l)], seen }
    }
    fn add(mut self, mut new: Vec<(K, u32)>, seen: (usize, usize)) -> Self {
        while self.l.last().is_some_and(|x| x.len() < 2 * new.len()) {
            new.extend(self.l.pop().unwrap().iter());
            new.sort_unstable();
            new.dedup();
        }
        if !new.is_empty() {
            self.l.push(Arc::new(new));
        }
        self.seen = seen;
        self
    }
}
/// What sorted lists have for the keys from `a` up to `b`, without that.
fn between<K: Ord + Copy>(l: &Layers<K>, a: K, b: K) -> impl Iterator<Item = &(K, u32)> {
    l.l.iter()
        .flat_map(move |l| l[l.partition_point(|x| x.0 < a)..].iter().take_while(move |x| x.0 < b))
}

/// Items of traits that have one name, each with its trait: those from `next` on in the list of `G::tsym`, or `some`.
pub struct Named {
    next: u32,
    some: Option<Vec<(TraitId, Def)>>,
    /// Without those that `inner_last` has put last.
    outer: bool,
}
impl Named {
    #[inline]
    pub fn next(&mut self, g: &G) -> Option<(TraitId, Def)> {
        if let Some(l) = &mut self.some {
            return l.pop();
        }
        if self.next == 0 {
            return None;
        }
        let it = &g.titems[self.next as usize - 1];
        if self.outer && it.n == 0 {
            return None;
        }
        self.next = g.next_item(self.next);
        Some((it.tr, it.def))
    }
}
/// Impls of one trait for one kind of type, as `Named`.
pub struct Impls {
    next: Option<TImplId>,
    some: Option<Vec<TImplId>>,
}
impl Impls {
    /// The next one.
    #[inline]
    pub fn next(&mut self, g: &G) -> Option<(TImplId, TImpl)> {
        let c = match &mut self.some {
            None => {
                let c = self.next?;
                self.next = g.next_impl(c);
                c
            }
            Some(l) => l.pop()?,
        };
        Some((c, g.timpls[c]))
    }
}
impl G {
    /// `head`; an associated type may be any type.
    fn crowd_key(&self, t: Ty) -> u32 {
        if mods(t) == 0 && matches!(self.itself(t), Some(Tk::Proj(..))) {
            ANY
        } else {
            self.head(t)
        }
    }
    /// Puts trait item `i` in the list of those called `name`. In serial code.
    pub fn list_item(&self, name: u32, i: u32) {
        if let Some(l) = &self.lists {
            // Behind all that is later in the project, so that the order is always the same. Others may be reading.
            let _one = l.lock.lock().unwrap();
            let (mut before, mut next) = (0, self.tsym.row(name as usize).get());
            while next > i + 1 {
                (before, next) = (next, self.item_links.row((next - 1) as usize).get());
            }
            self.titems.at(i as usize).n = 1;
            self.item_links.row(i as usize).set(next);
            if before == 0 {
                self.tsym.row(name as usize).set(i + 1);
            } else {
                self.item_links.row(before as usize - 1).set(i + 1);
            }
            return;
        }
        let old = self.tsym.row(name as usize).get();
        let n = if old != 0 { self.titems[old as usize - 1].n } else { 0 };
        self.titems.at(i as usize).n = 1 + n;
        self.item_links.row(i as usize).put(old);
        self.tsym.row(name as usize).put(i + 1);
    }
    /// The items of traits of crates that std has for itself, as gimli, go to the end of these lists, with an `n` of 0:
    /// a program can name none of these traits, so its own code does not look at them.
    pub fn inner_last(&self) {
        let open: Vec<ModId> = self
            .crates
            .iter()
            .filter(|c| matches!(c.name.as_str(), "core" | "alloc" | "std"))
            .map(|c| c.root)
            .collect();
        for name in 0..self.syms.count() as u32 {
            let (mut outer, mut inner) = (vec![], vec![]);
            let mut i = self.tsym.row(name as usize).get();
            while i != 0 {
                let it = self.titems[i as usize - 1];
                if open.contains(&self.crate_of(self.traits[it.tr].module)) {
                    outer.push(i);
                } else {
                    inner.push(i);
                }
                i = self.item_links.row((i - 1) as usize).get();
            }
            if inner.is_empty() {
                continue;
            }
            let n = outer.len();
            let l = [outer, inner].concat();
            for (k, i) in l.iter().enumerate() {
                self.titems.at(*i as usize - 1).n = n.saturating_sub(k) as u32;
                self.item_links.row(*i as usize - 1).put(l.get(k + 1).copied().unwrap_or(0));
            }
            self.tsym.row(name as usize).put(l[0]);
        }
    }
    /// Has a trait that a program can name an item `name`?
    #[inline]
    pub fn in_traits(&self, name: u32) -> bool {
        let i = self.first_item(name);
        i != 0 && self.titems[i as usize - 1].n != 0
    }
    /// Do many traits have an item `name`?
    #[inline]
    pub fn crowded(&self, name: u32) -> bool {
        let i = self.first_item(name);
        i != 0 && self.titems[i as usize - 1].n > self.crowds.limits.0
    }
    /// All items of traits that are called `name`.
    #[inline]
    pub fn named(&self, name: u32) -> Named {
        Named { next: self.first_item(name), some: None, outer: false }
    }
    /// Those that a program can name.
    #[inline]
    pub fn named_outside(&self, name: u32) -> Named {
        Named { outer: true, ..self.named(name) }
    }
    /// Those of them that a type of kind `h` may have by an impl, or by one of the bounds `env`, each once. Of
    /// associated types some may be missing.
    pub fn named_for<'a>(&self, name: u32, h: u32, env: impl Iterator<Item = &'a Bound>) -> Named {
        let all = self.crowds.items.get_or_init(|| self.sort_items());
        let mut l: Vec<_> = [h, ANY]
            .iter()
            .flat_map(|h| between(all, (name, *h), (name, *h + 1)))
            .map(|x| {
                let it = self.titems[x.1 as usize];
                (it.tr, it.def)
            })
            .collect();
        l.extend(
            env.filter(|b| b.tr.is_trait())
                .map(|b| b.tr.expect_trait())
                .map(|tr| (tr, self.names.get(Owner::of_trait(tr), name).val))
                .filter(|x| x.1.is_some()),
        );
        l.sort_unstable();
        l.dedup();
        Named { next: 0, some: Some(l), outer: false }
    }
    fn sort_items(&self) -> Layers<(u32, u32)> {
        let seen = (self.titems.len(), self.timpls.len());
        let name_of = |it: &TItem| match dk(it.def) {
            d::FN => self.fns[FnId::of(it.def)].name,
            d::CONST => self.consts[ConstId::of(it.def)].name,
            _ => self.atys[ATyId::of(it.def)].name,
        };
        if let Some((old, names, n, impls)) = &self.crowds.old_items {
            let new = self.titems.slice(*n, seen.0 - *n);
            if new.iter().all(|it| !self.crowded(name_of(it)) || names.contains(&name_of(it))) {
                let mut out = vec![];
                // The items of a trait lie together, but what counts is that they are few.
                for (i, it) in new.iter().enumerate() {
                    let t = &self.traits[it.tr];
                    if (it.tr < NBT || t.auto || t.lang.is_some()) && names.contains(&name_of(it)) {
                        out.push(((name_of(it), ANY), (*n + i) as u32));
                    }
                }
                let mut own: std::collections::HashMap<TraitId, Vec<(u32, u32)>> = Default::default();
                for (i, it) in new.iter().enumerate().filter(|x| names.contains(&name_of(x.1))) {
                    own.entry(it.tr).or_default().push((name_of(it), (*n + i) as u32));
                }
                let first_new = new.iter().map(|it| it.tr).min();
                for im in self
                    .timpls
                    .slice(TImplId::new(*impls), seen.1 - *impls)
                    .iter()
                    .filter(|im| !im.shown)
                {
                    let kind = self.crowd_key(self.trargs(im.tr, &im.args)[0]);
                    if first_new.is_none_or(|first| im.tr < first) {
                        // A trait from below: what it has is found under its names.
                        let t = &self.traits[im.tr];
                        let fns = (t.f0.run(t.nf)).map(|f| self.fns[f].name);
                        for name in fns.chain(t.c0.run(t.nc).map(|c| self.consts[c].name)) {
                            if !names.contains(&name) {
                                continue;
                            }
                            let mut i = self.tsym.row(name as usize).get();
                            while i != 0 {
                                let it = self.titems[i as usize - 1];
                                if it.tr == im.tr {
                                    out.push(((name, kind), i - 1));
                                }
                                i = self.item_links.row((i - 1) as usize).get();
                            }
                        }
                    }
                    for (name, i) in own.get(&im.tr).into_iter().flatten() {
                        out.push(((*name, kind), *i));
                    }
                }
                out.sort_unstable();
                out.dedup();
                let _ = self.crowds.names.set(names.clone());
                return old.clone().add(out, seen);
            }
        }
        // Per trait its items with such names.
        let mut own = vec![];
        let mut out = vec![];
        let mut names = HashSet::new();
        for (i, it) in self.all(&self.titems).map(|i| (i, &self.titems[i])) {
            let name = match dk(it.def) {
                d::FN => self.fns[FnId::of(it.def)].name,
                d::CONST => self.consts[ConstId::of(it.def)].name,
                _ => self.atys[ATyId::of(it.def)].name,
            };
            // The first one of a list leads to the others.
            if !self.crowded(name) || self.tsym.row(name as usize).get() != i as u32 + 1 {
                continue;
            }
            names.insert(name);
            let mut i = i as u32 + 1;
            while i != 0 {
                let it = self.titems[i as usize - 1];
                own.push((it.tr, (name, i - 1)));
                // What the compiler knows may hold without an impl.
                let t = &self.traits[it.tr];
                if it.tr < NBT || t.auto || t.lang.is_some() {
                    out.push(((name, ANY), i - 1));
                }
                i = self.item_links.row((i - 1) as usize).get();
            }
        }
        own.sort_unstable();
        for im in self.all(&self.timpls).map(|i| &self.timpls[i]).filter(|im| !im.shown) {
            let from = own.partition_point(|x| x.0 < im.tr);
            for (_, (name, i)) in own[from..].iter().take_while(|x| x.0 == im.tr) {
                out.push(((*name, self.crowd_key(self.trargs(im.tr, &im.args)[0])), *i));
            }
        }
        out.sort_unstable();
        out.dedup();
        let _ = self.crowds.names.set(names);
        Layers::new(out, seen)
    }
    /// Puts impl `id` in the list of those of trait `tr` for the kind of type `head` (with `HEAD`). In serial code.
    /// Under the same name as a type is how many there are.
    pub fn list_impl(&self, tr: TraitId, head: u32, id: TImplId) {
        let to_id = Maybe::from(Some(id)).bits();
        if let Some(l) = &self.lists {
            let one = l.lock.lock().unwrap();
            // Before anything is changed. If the table is full, who waits for the lock must not find it broken.
            let e = match guard(|| l.impls.at(Owner::of_trait(tr), head)) {
                Ok(e) => e,
                Err(full) => {
                    drop(one);
                    full.raise()
                }
            };
            let (n, first) = self.names.listed(tr, head);
            // The library's part of the list stays behind all others.
            let (mut before, mut link) = (None, first);
            while let Some(next) = Maybe::of_bits(link).get().filter(|next| *next > id) {
                (before, link) = (Some(next), self.impl_links.row(next).get());
            }
            self.impl_links.row(id).set(link);
            if let Some(before) = before {
                self.impl_links.row(before).set(to_id);
            }
            e.put(0, n + 1);
            e.put(1, if before.is_none() { to_id } else { first });
            return;
        }
        let (n, first) = self.names.listed(tr, head);
        self.impl_links.row(id).put(first);
        self.names.list(tr, head, n + 1, to_id);
    }
    /// The impls of `tr` for types of kind `h`; if they are very many, only those that fit `second`, which gives a kind
    /// (see there) if it is known.
    #[inline]
    pub fn impls_for(&self, tr: TraitId, h: u32, second: impl FnOnce() -> Option<u32>) -> Impls {
        let (n, first) = self.names.listed(tr, HEAD | h);
        if n > self.crowds.limits.1 && self.ready.peek() >= 3 {
            if let Some(k) = second() {
                return self.some_impls(tr, h, k);
            }
        }
        Impls { next: self.seen_impl(first), some: None }
    }
    #[cold]
    #[inline(never)]
    fn some_impls(&self, tr: TraitId, h: u32, k: u32) -> Impls {
        let all = self.sorted_impls();
        let of = |k: u32| between(all, (tr, h, k), (tr, h, k + 1)).map(|x| TImplId::at(x.1));
        let mut l: Vec<TImplId> = of(k).collect();
        if k != ANY {
            l.extend(of(ANY));
        }
        // These came later.
        if self.reveals.load(std::sync::atomic::Ordering::Relaxed) && crate::fail::shown() {
            l.extend(self.own_timpls().filter(|i| {
                let im = &self.timpls[*i];
                im.shown && im.tr == tr && self.head(self.trargs(tr, &im.args)[0]) == h
            }));
        }
        if k != ANY || self.reveals.load(std::sync::atomic::Ordering::Relaxed) {
            l.sort_unstable();
        }
        Impls { next: None, some: Some(l) }
    }
    fn sorted_impls(&self) -> &Layers<(TraitId, u32, u32)> {
        self.crowds.impls.get_or_init(|| {
            let from = self.crowds.old_impls.as_ref().map_or(0, |o| o.1);
            let mut l: Vec<_> = self
                .timpls
                .slice(TImplId::new(from), self.timpls.len() - from)
                .iter()
                .enumerate()
                .map(|(i, im)| (i + from, im))
                .filter(|x| !x.1.part && !x.1.shown && (!x.1.neg || self.is_auto(x.1.tr)))
                .map(|(i, im)| {
                    ((im.tr, self.head(self.trargs(im.tr, &im.args)[0]), self.second(im.tr, im.args)), i as u32)
                })
                .collect();
            l.sort_unstable();
            let seen = (0, self.timpls.len());
            match &self.crowds.old_impls {
                Some(o) => o.0.clone().add(l, seen),
                None => Layers::new(l, seen),
            }
        })
    }
    /// What tells impls for one kind of type apart, as a kind behind all pointers: what `Self` points to, else the next
    /// argument of the trait, else the first one of `Self`.
    pub fn second(&self, tr: TraitId, args: Ty) -> u32 {
        let l = self.trargs(tr, &args);
        let mut t = if mods(l[0]) != 0 {
            l[0]
        } else if l.len() > 1 {
            l[1]
        } else {
            match self.tys[l[0]] {
                Tk::App(_, a) | Tk::Tuple(a) if a.len() != 0 => self.list(a)[0],
                Tk::Array(e, _) | Tk::Slice(e) => e,
                _ => return ANY,
            }
        };
        while mods(t) != 0 {
            t = self.deref(t).1;
        }
        self.crowd_key(t)
    }
    /// The impls that `overlaps` has to compare with impl `i`, of the crate: each pair once. `many`: this crate has
    /// many impls for all types.
    pub fn rivals(&self, i: TImplId, many: bool) -> Impls {
        let a = &self.timpls[i];
        let h = self.head(self.trargs(a.tr, &a.args)[0]);
        let mut l: Vec<TImplId> = if h == ANY {
            let of = |j: &TImplId| {
                let b = &self.timpls[*j];
                b.tr == a.tr && *j != i && (*j < i || self.head(self.trargs(b.tr, &b.args)[0]) != ANY)
            };
            if many {
                between(self.sorted_impls(), (a.tr, 0, 0), (TraitId::at(a.tr.bits() + 1), 0, 0))
                    .map(|x| TImplId::at(x.1))
                    .filter(of)
                    .collect()
            } else {
                self.impls_of(a.tr).into_iter().filter(of).collect()
            }
        } else if self.names.listed(a.tr, HEAD | h).0 <= self.crowds.limits.1 {
            return Impls { next: self.next_impl(i), some: None };
        } else {
            let (l, k) = (self.sorted_impls(), self.second(a.tr, a.args));
            let mut found: Vec<TImplId> = if k == ANY {
                between(l, (a.tr, h, 0), (a.tr, h + 1, 0)).map(|x| TImplId::at(x.1)).collect()
            } else {
                between(l, (a.tr, h, k), (a.tr, h, k + 1))
                    .chain(between(l, (a.tr, h, ANY), (a.tr, h, ANY + 1)))
                    .map(|x| TImplId::at(x.1))
                    .collect()
            };
            found.retain(|j| *j < i);
            found
        };
        l.sort_unstable();
        Impls { next: None, some: Some(l) }
    }
}
