//! Names that very many traits have an item of, and very many impls of one trait for one kind of type. Usually such
//! lists are short and read from end to end. A long one is sorted once, by the kinds of types (`G::head`) in it, when
//! it is first asked about: else each call and each impl would take longer the larger the program is.
use crate::glob::*;
use std::sync::OnceLock;

/// Lists up to this length are read as they are. `-Z crowd-items=N` and `-Z crowd-impls=N` set another limit, for tests
/// and timings: what comes out is the same.
pub const CROWD: u32 = 64;
pub struct Crowds {
    /// The limits for `items` and `impls`.
    pub limits: (u32, u32),
    /// For a name and a kind of `Self` the items of that name (in `titems`) in traits with an impl for that kind.
    items: OnceLock<Vec<((u32, u32), u32)>>,
    /// For a trait, the kind of `Self` and that of `G::second` the impls (+ 1).
    impls: OnceLock<Vec<((u32, u32, u32), u32)>>,
}
impl Crowds {
    pub fn new(limits: (u32, u32)) -> Crowds {
        Crowds { limits, items: OnceLock::new(), impls: OnceLock::new() }
    }
}
/// What a sorted list has for the keys from `a` up to `b`, without that.
fn between<K: Ord + Copy>(l: &[(K, u32)], a: K, b: K) -> &[(K, u32)] {
    let l = &l[l.partition_point(|x| x.0 < a)..];
    &l[..l.iter().take_while(|x| x.0 < b).count()]
}

/// Items of traits that have one name, each with its trait: those from `next` on in the list of `G::tsym`, or `some`.
pub struct Named {
    next: u32,
    some: Option<Vec<(u32, Def)>>,
    /// Without those that `inner_last` has put last.
    outer: bool,
}
impl Named {
    #[inline]
    pub fn next(&mut self, g: &G) -> Option<(u32, Def)> {
        if let Some(l) = &mut self.some {
            return l.pop();
        }
        if self.next == 0 {
            return None;
        }
        let it = g.titems[self.next as usize - 1];
        if self.outer && it.n == 0 {
            return None;
        }
        self.next = it.next;
        Some((it.tr, it.def))
    }
}
/// Impls of one trait for one kind of type, as `Named`.
pub struct Impls {
    next: u32,
    some: Option<Vec<u32>>,
}
impl Impls {
    /// The next one and its number + 1.
    #[inline]
    pub fn next(&mut self, g: &G) -> Option<(u32, TImpl)> {
        let c = match &mut self.some {
            None => self.next,
            Some(l) => l.pop()?,
        };
        if c == 0 {
            return None;
        }
        let im = g.timpls[c as usize - 1];
        self.next = im.next;
        Some((c, im))
    }
}
impl G {
    /// `head`; an associated type may be any type.
    fn kind(&self, t: Ty) -> u32 {
        if mods(t) == 0 && matches!(self.tys[t as usize], Tk::Proj(..)) {
            ANY
        } else {
            self.head(t)
        }
    }
    /// Puts trait item `i` in the list of those called `name`. In serial code.
    pub fn list_item(&self, name: u32, i: u32) {
        let old = self.tsym.raw_get(name);
        let x = self.titems.at(i as usize);
        (x.next, x.n) = (old, 1 + if old != 0 { self.titems[old as usize - 1].n } else { 0 });
        self.tsym.set(name as usize, i + 1);
    }
    /// The items of traits of crates that std has for itself, as gimli, go to the end of these lists, with an `n` of 0:
    /// a program can name none of these traits, so its own code does not look at them.
    pub fn inner_last(&self) {
        let open: Vec<u32> = self
            .crates
            .iter()
            .filter(|c| matches!(c.name.as_str(), "core" | "alloc" | "std"))
            .map(|c| c.root)
            .collect();
        for name in 0..self.syms.count() as u32 {
            let (mut outer, mut inner) = (vec![], vec![]);
            let mut i = self.tsym.raw_get(name);
            while i != 0 {
                let it = self.titems[i as usize - 1];
                if open.contains(&self.crate_of(self.traits[it.tr as usize].module)) {
                    outer.push(i);
                } else {
                    inner.push(i);
                }
                i = it.next;
            }
            if inner.is_empty() {
                continue;
            }
            let n = outer.len();
            let l = [outer, inner].concat();
            for (k, i) in l.iter().enumerate() {
                let x = self.titems.at(*i as usize - 1);
                (x.next, x.n) = (l.get(k + 1).copied().unwrap_or(0), n.saturating_sub(k) as u32);
            }
            self.tsym.set(name as usize, l[0]);
        }
    }
    /// Has a trait that a program can name an item `name`?
    #[inline]
    pub fn in_traits(&self, name: u32) -> bool {
        let i = self.tsym.raw_get(name);
        i != 0 && self.titems[i as usize - 1].n != 0
    }
    /// Do many traits have an item `name`?
    #[inline]
    pub fn crowded(&self, name: u32) -> bool {
        let i = self.tsym.raw_get(name);
        i != 0 && self.titems[i as usize - 1].n > self.crowds.limits.0
    }
    /// All items of traits that are called `name`.
    #[inline]
    pub fn named(&self, name: u32) -> Named {
        Named { next: self.tsym.raw_get(name), some: None, outer: false }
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
            env.filter(|b| b.tr & BIND == 0)
                .map(|b| (b.tr, self.names.get(TROWN | b.tr, name).val))
                .filter(|x| x.1 != 0),
        );
        l.sort_unstable();
        l.dedup();
        Named { next: 0, some: Some(l), outer: false }
    }
    fn sort_items(&self) -> Vec<((u32, u32), u32)> {
        // Per trait its items with such names.
        let mut own = vec![];
        let mut out = vec![];
        for (i, it) in self.titems.slice(0, self.titems.len()).iter().enumerate() {
            let name = match dk(it.def) {
                d::FN => self.fns[di(it.def)].name,
                d::CONST => self.consts[di(it.def)].name,
                _ => self.atys[di(it.def)].name,
            };
            // The first one of a list leads to the others.
            if !self.crowded(name) || self.tsym.raw_get(name) != i as u32 + 1 {
                continue;
            }
            let mut i = i as u32 + 1;
            while i != 0 {
                let it = self.titems[i as usize - 1];
                own.push((it.tr, (name, i - 1)));
                // What the compiler knows may hold without an impl.
                let t = &self.traits[it.tr as usize];
                if it.tr < NBT || t.auto || t.lang != 0 {
                    out.push(((name, ANY), i - 1));
                }
                i = it.next;
            }
        }
        own.sort_unstable();
        for im in self.timpls.slice(0, self.timpls.len()) {
            let from = own.partition_point(|x| x.0 < im.tr);
            for (_, (name, i)) in own[from..].iter().take_while(|x| x.0 == im.tr) {
                out.push(((*name, self.kind(self.trargs(im.tr, &im.args)[0])), *i));
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
    /// Puts impl `id` in the list of those of trait `tr` for the kind of type `head` (with `HEAD`). In serial code.
    /// Under the same name as a type is how many there are.
    pub fn list_impl(&self, tr: u32, head: u32, id: u32) {
        let (n, first) = {
            let e = self.names.get(TROWN | tr, head);
            (e.ty, e.val)
        };
        self.timpls.at(id as usize).next = first;
        self.names.set(TROWN | tr, head, 0, n + 1);
        self.names.set(TROWN | tr, head, 1, id + 1);
    }
    /// The impls of `tr` for types of kind `h`; if they are very many, only those that fit `second`, which gives a kind
    /// (see there) if it is known.
    #[inline]
    pub fn impls_for(&self, tr: u32, h: u32, second: impl FnOnce() -> Option<u32>) -> Impls {
        let e = self.names.get(TROWN | tr, HEAD | h);
        if e.ty > self.crowds.limits.1 && *self.ready >= 3 {
            if let Some(k) = second() {
                return self.some_impls(tr, h, k);
            }
        }
        Impls { next: e.val, some: None }
    }
    #[cold]
    #[inline(never)]
    fn some_impls(&self, tr: u32, h: u32, k: u32) -> Impls {
        let all = self.sorted_impls();
        let of = |k: u32| between(all, (tr, h, k), (tr, h, k + 1)).iter().map(|x| x.1);
        let mut l: Vec<u32> = of(k).collect();
        if k != ANY {
            l.extend(of(ANY));
            l.sort_unstable();
        }
        Impls { next: 0, some: Some(l) }
    }
    fn sorted_impls(&self) -> &[((u32, u32, u32), u32)] {
        self.crowds.impls.get_or_init(|| {
            let mut l: Vec<_> = self
                .timpls
                .slice(0, self.timpls.len())
                .iter()
                .enumerate()
                .filter(|x| !x.1.part && (!x.1.neg || self.is_auto(x.1.tr)))
                .map(|(i, im)| {
                    ((im.tr, self.head(self.trargs(im.tr, &im.args)[0]), self.second(im.tr, im.args)), i as u32 + 1)
                })
                .collect();
            l.sort_unstable();
            l
        })
    }
    /// What tells impls for one kind of type apart, as a kind behind all pointers: what `Self` points to, else the next
    /// argument of the trait, else the first one of `Self`.
    pub fn second(&self, tr: u32, args: Ty) -> u32 {
        let l = self.trargs(tr, &args);
        let mut t = if mods(l[0]) != 0 {
            l[0]
        } else if l.len() > 1 {
            l[1]
        } else {
            match self.tys[l[0] as usize] {
                Tk::App(_, a, n) | Tk::Tuple(a, n) if n != 0 => self.tylist[a as usize],
                Tk::Array(e, _) | Tk::Slice(e) => e,
                _ => return ANY,
            }
        };
        while mods(t) != 0 {
            t = self.deref(t).1;
        }
        self.kind(t)
    }
    /// The impls that `overlaps` has to compare with impl `i`, of the crate: each pair once. `many`: this crate has
    /// many impls for all types.
    pub fn rivals(&self, i: usize, many: bool) -> Impls {
        let a = &self.timpls[i];
        let (h, i) = (self.head(self.trargs(a.tr, &a.args)[0]), i as u32 + 1);
        let mut l: Vec<u32> = if h == ANY {
            let of = |j: &u32| {
                let b = &self.timpls[*j as usize - 1];
                b.tr == a.tr && *j != i && (*j < i || self.head(self.trargs(b.tr, &b.args)[0]) != ANY)
            };
            if many {
                between(self.sorted_impls(), (a.tr, 0, 0), (a.tr + 1, 0, 0))
                    .iter()
                    .map(|x| x.1)
                    .filter(of)
                    .collect()
            } else {
                (1..=self.timpls.len() as u32).filter(of).collect()
            }
        } else if self.names.get(TROWN | a.tr, HEAD | h).ty <= self.crowds.limits.1 {
            return Impls { next: a.next, some: None };
        } else {
            let (l, k) = (self.sorted_impls(), self.second(a.tr, a.args));
            let l = if k == ANY {
                [between(l, (a.tr, h, 0), (a.tr, h + 1, 0)), &[]]
            } else {
                [between(l, (a.tr, h, k), (a.tr, h, k + 1)), between(l, (a.tr, h, ANY), (a.tr, h, ANY + 1))]
            };
            l.iter().flat_map(|l| l.iter()).map(|x| x.1).filter(|j| *j < i).collect()
        };
        l.sort_unstable();
        Impls { next: 0, some: Some(l) }
    }
}
