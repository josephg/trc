//! What a name means, as the least fixed point over sets. It never takes anything back: what is written in a scope
//! hides the rest, and that is known beforehand; everything else is a union. So the answer does not depend on the
//! order, and globs in a circle need no special case. The same code serves tables, lazy facts and macro calls.
use super::{model::*, syntax::*};

/// Where the solver writes down what it looked at, and where it finds what is solved already.
pub trait Notes {
    fn note(&mut self, _: Ask32) {}
    fn known(&mut self, _: Key) -> Option<Vec<Cand>> {
        None
    }
    /// The path of `leaf` looked at the cell.
    fn watch(&mut self, _: Key, _: LeafId) {}
    /// The scopes a glob leads to, if they are known.
    fn targets(&mut self, _: LeafId) -> Option<Vec<ItemId>> {
        None
    }
}
struct Memo {
    val: Vec<Cand>,
    open: bool,
}
pub struct Solver<'a, N: Notes> {
    pub v: View<'a>,
    pub syms: &'a Symbols,
    pub n: N,
    memo: Map<Key, Memo>,
    order: Vec<Key>,
    circle: bool,
    leaf: Option<LeafId>,
}

impl<'a, N: Notes> Solver<'a, N> {
    pub fn new(v: View<'a>, syms: &'a Symbols, n: N) -> Self {
        Solver { v, syms, n, memo: Map::default(), order: vec![], circle: false, leaf: None }
    }
    /// Repeats `f` until nothing it looked at changes any more.
    pub fn settle<R>(&mut self, mut f: impl FnMut(&mut Self) -> R) -> R {
        self.circle = false;
        let from = self.order.len(); // what was solved before stays
        let r = f(self);
        if !self.circle {
            return r;
        }
        loop {
            let mut changed = false;
            let mut i = from;
            while i < self.order.len() {
                let k = self.order[i];
                let new = self.eval(k);
                let m = self.memo.get_mut(&k).unwrap();
                if m.val != new {
                    m.val = new;
                    changed = true
                }
                i += 1;
            }
            if !changed {
                break;
            }
        }
        f(self)
    }
    pub fn cell(&mut self, k: Key) -> Vec<Cand> {
        if let Some(l) = self.leaf {
            self.n.watch(k, l)
        }
        if let Some(m) = self.memo.get(&k) {
            if m.open {
                self.circle = true
            }
            return m.val.clone();
        }
        if let Some(v) = self.n.known(k) {
            return v;
        }
        self.memo.insert(k, Memo { val: vec![], open: true });
        self.order.push(k);
        let val = self.eval(k);
        self.memo.insert(k, Memo { val: val.clone(), open: false });
        val
    }
    fn eval(&mut self, k: Key) -> Vec<Cand> {
        let (scope, ns, name) = k;
        let v = self.v;
        let leaf = self.leaf.take();
        let mut out = vec![];
        self.n.note(q::cell(k));
        let own = v.raw(k);
        for &(i, _) in own {
            if v.counts(i, scope) {
                out.push(Cand {
                    tag: if written(&v, i, scope) { Tag::Own } else { Tag::Made },
                    def: Def::item(i),
                    vis: v.vis(i),
                })
            }
        }
        let all = name == kw::UNDERSCORE;
        let own_only = |out: &mut Vec<Cand>, tag: Tag| {
            if !all && out.iter().any(|c| c.tag == tag) {
                out.retain(|c| c.tag == tag);
                out.sort();
                out.dedup();
                true
            } else {
                false
            }
        };
        if !own_only(&mut out, Tag::Own) && matches!(v.item(scope).kind, Kind::Mod | Kind::Block) {
            self.n.note(q::cell((scope, Ns::Import, name)));
            let mut claimed = false;
            for &(i, l) in v.raw((scope, Ns::Import, name)) {
                if !v.counts(i, scope) {
                    continue;
                }
                let tag = if v.item(i).list == scope {
                    claimed = true;
                    Tag::Named
                } else {
                    Tag::Made
                };
                let vis = v.vis(i);
                out.extend(self.leaf((i, l), ns).into_iter().map(|def| Cand { tag, def, vis }));
            }
            if claimed && !all {
                out.retain(|c| c.tag == Tag::Named)
            } else {
                self.n.note(q::globs(scope));
                for &(i, l) in v.names(scope).map_or(&[][..], |n| &n.globs) {
                    if !v.counts(i, scope) || v.item(i).leaves[l as usize].only_macros && ns != Ns::M {
                        continue;
                    }
                    let vis = v.vis(i);
                    for g in self.glob((i, l)) {
                        for c in self.cell((g, ns, name)) {
                            if !v.sees(scope, c.vis) {
                                continue;
                            }
                            // the narrower of the two; both hold for this module, so one lies within the other
                            let vis = if vis == PUBLIC || c.vis != PUBLIC && v.sees(c.vis, vis) {
                                c.vis
                            } else {
                                vis
                            };
                            out.push(Cand { tag: Tag::Glob, def: c.def, vis });
                        }
                    }
                }
            }
        }
        out.sort();
        out.dedup();
        self.leaf = leaf;
        out
    }
    /// The scopes that a glob opens.
    pub fn glob(&mut self, l: LeafId) -> Vec<ItemId> {
        if let Some(t) = self.n.targets(l) {
            return t;
        }
        let v = self.v;
        self.leaf(l, Ns::T)
            .into_iter()
            .filter_map(|d| d.as_item())
            .filter(|i| matches!(v.item(*i).kind, Kind::Mod | Kind::Enum))
            .collect()
    }
    /// What the path of one leaf leads to.
    pub fn leaf(&mut self, l: LeafId, ns: Ns) -> Vec<Def> {
        let it = self.v.item(l.0);
        let f = &it.leaves[l.1 as usize];
        if f.only_type && ns != Ns::T {
            return vec![];
        }
        let before = self.leaf.replace(l);
        let r = self.path(it.scope, f.start, &f.path, ns, l.0);
        self.leaf = before;
        r
    }
    pub fn extern_(&mut self, krate: usize, n: Sym) -> Option<Def> {
        self.n.note(q::extern_(krate, n));
        extern_crate(self.v, self.syms, krate, n)
    }
    pub fn path(&mut self, scope: ItemId, start: Start, segs: &[Sym], ns: Ns, at: ItemId) -> Vec<Def> {
        let v = self.v;
        let home = v.lexical(scope);
        let krate = scope.krate();
        let mut i = 0;
        let mut cur: Vec<Def> = vec![];
        match start {
            Start::Crate(c) => cur.extend(crate_named(v, c).map(Def::item)),
            Start::Global => {
                i = 1;
                cur.extend(segs.first().and_then(|s| self.extern_(krate, *s)))
            }
            Start::Plain => {
                let mut m = v.module(home);
                while let Some(&s) = segs.get(i) {
                    if s == kw::CRATE {
                        m = v.krate(krate).root
                    } else if s == kw::SUPER {
                        let Some(p) = v.parent_module(m) else { return vec![] };
                        m = p
                    } else if s != kw::SELF {
                        break;
                    }
                    i += 1;
                }
                if i > 0 {
                    cur.push(Def::item(m))
                } else if let Some(&n) = segs.first() {
                    i = 1;
                    let ns1 = if segs.len() == 1 { ns } else { Ns::T };
                    let mut stop = false;
                    if ns1 == Ns::M {
                        self.n.note(q::defs(krate, n));
                        if let Some(l) = self.leaf {
                            self.n.watch((NO_ITEM, Ns::M, n), l)
                        }
                        let (d, s) = textual(v, at, None, n);
                        cur.extend(d.into_iter().map(Def::item));
                        stop = s
                    }
                    let mut s = Some(home);
                    // `use a::a; use a::b;`: a crate comes before other imports, but not before items
                    let outside = if ns1 == Ns::T { self.extern_(krate, n) } else { None };
                    if outside.is_some() {
                        let mut x = s;
                        while let Some(y) = x {
                            let k = (y, ns1, n);
                            self.n.note(q::cell(k));
                            if let Some(l) = self.leaf {
                                self.n.watch(k, l)
                            }
                            if v.raw((y, ns1, n)).iter().any(|b| written(&v, b.0, y)) {
                                break;
                            }
                            x = v.outer(y)
                        }
                        if x.is_none() {
                            cur.extend(outside);
                            stop = true
                        }
                    }
                    while let Some(x) = s
                        && !stop
                    {
                        cur.extend(self.cell((x, ns1, n)).into_iter().map(|c| c.def));
                        stop = v.raw((x, ns1, n)).iter().any(|b| written(&v, b.0, x));
                        s = v.outer(x);
                    }
                    // macros of the root, and what `#[macro_use] extern crate` brings there, are known without a path
                    let root = v.krate(krate).root;
                    if ns1 == Ns::M && !stop && v.module(home) != root {
                        cur.extend(self.cell((root, ns1, n)).into_iter().map(|c| c.def))
                    }
                }
            }
        }
        if i >= segs.len()
            && ns != Ns::T
            && (start != Start::Plain || i == 0 || segs[0] == kw::CRATE || segs[0] == kw::SELF || segs[0] == kw::SUPER)
        {
            return vec![];
        }
        while i < segs.len() {
            let ns_i = if i + 1 == segs.len() { ns } else { Ns::T };
            let mut next = vec![];
            for d in cur {
                match d.as_item() {
                    None => next.extend(d.join(segs[i], self.syms)),
                    Some(m) if matches!(v.item(m).kind, Kind::Mod | Kind::Enum) => next.extend(
                        self.cell((m, ns_i, segs[i]))
                            .into_iter()
                            .filter(|c| v.sees(home, c.vis))
                            .map(|c| c.def),
                    ),
                    Some(_) => {}
                }
            }
            cur = next;
            i += 1;
        }
        cur.sort();
        cur.dedup();
        cur
    }
    /// The macros that an item-level call may mean.
    pub fn call(&mut self, i: ItemId) -> Vec<Def> {
        let it = self.v.item(i);
        let l = &it.leaves[0];
        let mut r = self.path(it.scope, l.start, &l.path, Ns::M, i);
        // the one macro of `std` whose arguments are items
        if l.start == Start::Plain && l.path == [kw::THREAD_LOCAL] && !textual(self.v, i, None, l.name).1 {
            r.push(Def::ext_root(kw::THREAD_LOCAL, self.syms))
        }
        r
    }
}
pub fn written(v: &View, i: ItemId, scope: ItemId) -> bool {
    v.item(i).list == scope || v.item(i).kind == Kind::MacroDef && v.makers(i, scope).next().is_none()
}
pub fn crate_named(v: View, name: Sym) -> Option<ItemId> {
    if let Some(c) = v.me
        && c.name == name
    {
        return Some(c.root);
    }
    v.crates.iter().flatten().find(|c| c.name == name).map(|c| c.root)
}
pub fn extern_crate(v: View, syms: &Symbols, krate: usize, n: Sym) -> Option<Def> {
    match v.krate(krate).externs.get(&n) {
        Some(Some(r)) => Some(Def::item(*r)),
        Some(None) => Some(Def::ext_root(n, syms)),
        None => [kw::STD, kw::CORE, kw::ALLOC].contains(&n).then(|| Def::ext_root(n, syms)),
    }
}
/// The `macro_rules` called `n` that are in force at item `at` (or before kid number `sub` of it), and whether one
/// that is written, not made by another macro, ends the search. What macros made is ambiguous with what it hides.
pub fn textual(v: View, at: ItemId, sub: Option<u32>, n: Sym) -> (Vec<ItemId>, bool) {
    let Some(defs) = v.krate(at.krate()).defs.get(&n) else {
        return (vec![], false);
    };
    let mut around: Vec<(ItemId, u32)> = vec![]; // list, and our place in it
    if let Some(k) = sub {
        around.push((at, k))
    }
    let mut i = at;
    while i != NO_ITEM {
        let it = v.item(i);
        around.push((it.list, it.pos));
        i = it.list
    }
    let mut seen: Vec<(Vec<u32>, ItemId, bool)> = vec![];
    'def: for &d in defs {
        if !v.counts(d, NO_ITEM) {
            continue;
        }
        let (mut i, mut made, mut place) = (d, false, vec![]);
        loop {
            let it = v.item(i);
            place.push(it.pos);
            if let Some(level) = around.iter().position(|a| a.0 == it.list) {
                if it.pos >= around[level].1 {
                    continue 'def;
                }
                // farther out comes first when sorted
                place.push((around.len() - level) as u32);
                place.reverse();
                seen.push((place, d, made));
                break;
            }
            let l = v.item(it.list);
            match l.kind {
                Kind::Exp => made = true,
                Kind::Call => {}
                Kind::Mod if l.flags & flag::MACRO_USE != 0 => {}
                _ => continue 'def,
            }
            i = it.list;
        }
    }
    seen.sort_by(|a, b| b.0.cmp(&a.0));
    let stop = seen.iter().position(|s| !s.2);
    if let Some(k) = stop {
        seen.truncate(k + 1)
    }
    (seen.into_iter().map(|s| s.1).collect(), stop.is_some())
}
