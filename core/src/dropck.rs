//! Which lifetimes the drop of a value can reach, as in dropck of rustc: an own `Drop` reaches all but what is
//! `#[may_dangle]`, and an object all; a pointer none.
use super::{graph::*, lifetimes::*, regions::Vars, *};
use crate::lex::Token;
use std::{collections::HashMap, rc::Rc};

/// Dropped is a value of the type, so that its own `Drop` runs. All: any lifetime in the type is used.
const DROPPED: u8 = 1;
const ALL: u8 = 2;

impl Fx<'_> {
    /// Per slot of type `t`: does its drop reach that? `None`: it reaches none of them.
    pub(super) fn drop_reaches(&mut self, t: Ty) -> Option<Rc<[bool]>> {
        if t == Ty::NONE || mods(t) != 0 {
            return None;
        }
        if let Some(r) = self.tl.known.drops.get(&t) {
            return r.clone();
        }
        // What is `Copy` by a bound has no destructor.
        let r = if self.g.life_slots(t) != 0 && (self.g.drops_now(t) || unknown_in(self.g, t) && self.moves_out(t)) {
            self.find_reach(t)
        } else {
            None
        };
        self.tl.known.drops.insert(t, r.clone());
        r
    }
    #[cold]
    fn find_reach(&mut self, t: Ty) -> Option<Rc<[bool]>> {
        let g = self.g;
        adts_in(g, t, &mut |a| self.reach_of(a));
        let mut l = vec![];
        let of = |t, a| self.tl.known.reach.get(&(a, item_drops(g, t))).cloned();
        reach(g, t, DROPPED, false, &of, &mut l, &mut vec![]);
        l.contains(&ALL).then(|| l.iter().map(|x| *x == ALL).collect())
    }
    /// Does the drop of a value of type `t` use all that a closure or an async block in it has captured?
    pub(super) fn drop_reaches_captured(&mut self, t: Ty) -> bool {
        if t == Ty::NONE || mods(t) != 0 || !self.g.hasc(t) {
            return false;
        }
        if let Some(r) = self.tl.known.inner_drops.get(&t) {
            return *r;
        }
        let g = self.g;
        adts_in(g, t, &mut |a| self.reach_of(a));
        let mut open = vec![];
        let of = |t, a| self.tl.known.reach.get(&(a, item_drops(g, t))).cloned();
        reach(g, t, DROPPED, false, &of, &mut vec![], &mut open);
        let r = open.into_iter().any(|(t, how)| how != 0 && self.uses_captured(t, how == ALL));
        self.tl.known.inner_drops.insert(t, r);
        r
    }
    /// The same of a closure or an async block itself. `whole`: it is not only dropped.
    fn uses_captured(&mut self, t: Ty, whole: bool) -> bool {
        let g = self.g;
        let Tk::Closure(c, _) = g.kind(t) else {
            return false;
        };
        if whole {
            return true;
        }
        let c = g.clos[c].clone();
        let list = |from: List| g.list(from).iter().copied();
        let block = c.kind.peek().is_block();
        // What a block has at some `.await` may be dropped with it, and that may refer to all.
        if block && list(c.inner.peek()).any(|t| t != Ty::NONE && (g.nd(t) != Answer::No || g.coro(t).is_some())) {
            return true;
        }
        let caps: Vec<Ty> = list(if block {
            c.real.peek().part(0, c.st.peek())
        } else {
            c.real.peek()
        })
        .filter(|t| g.life_slots(*t) != 0 || g.hasc(*t))
        .collect();
        // There is one lifetime for all of them: it counts only if none of them ends before.
        !caps.is_empty()
            && caps
                .iter()
                .all(|t| self.drop_reaches(*t).is_some() || self.drop_reaches_captured(*t))
    }
    /// Works out for an ADT, and those in it, how the drop of one reaches its lifetimes and its types.
    fn reach_of(&mut self, a: AdtId) {
        if self.tl.known.reach.contains_key(&(a, false)) {
            return;
        }
        let g = self.g;
        let mut all = vec![a];
        let mut now: HashMap<(AdtId, bool), Rc<Vars>> = HashMap::default();
        let mut i = 0;
        while let Some(&id) = all.get(i) {
            i += 1;
            crate::ceval::fields(g, id);
            let x = &g.adts[id];
            let (n, np) = (g.lifes_of(x.lt).len(), x.np as usize);
            let is = |l: La| g.is_lang(id, l);
            let first = if is(La::PHANTOM) {
                (vec![], vec![DROPPED; np])
            } else if let Some(im) = x.drop.get() {
                own_drop(g, im, n, np)
            } else {
                (vec![0; n], vec![0; np])
            };
            let first = Rc::new(first);
            now.insert((id, false), first.clone());
            let fields = g.fields.slice(x.f0 as usize, x.nf as usize);
            if fields.iter().any(|f| holds_item(g, f.ty)) {
                now.insert((id, true), first);
            }
            if is(La::PHANTOM) || is(La::MANUALLY) || x.repr & crate::attr::UNION != 0 {
                continue;
            }
            for f in fields {
                adts_in(g, f.ty, &mut |b| {
                    if !all.contains(&b) && !self.tl.known.reach.contains_key(&(b, false)) {
                        all.push(b)
                    }
                });
            }
        }
        let both: Vec<(AdtId, bool)> = all.iter().flat_map(|id| [(*id, false), (*id, true)]).collect();
        let both: Vec<_> = both.into_iter().filter(|x| now.contains_key(x)).collect();
        while both.iter().fold(false, |more, x| self.reach_more(*x, &mut now) | more) {}
        self.tl.known.reach.extend(now);
    }
    /// What the fields of `id` reach comes to what is known of it. Is there more now? `items`: also those that have
    /// an item of a parameter in their type.
    fn reach_more(&mut self, (id, items): (AdtId, bool), now: &mut HashMap<(AdtId, bool), Rc<Vars>>) -> bool {
        let g = self.g;
        let x = &g.adts[id];
        if [La::PHANTOM, La::MANUALLY].iter().any(|l| g.is_lang(id, *l)) || x.repr & crate::attr::UNION != 0 {
            return false;
        }
        let Some(known) = self.known_fields(id) else {
            return false;
        };
        let mut r = (*now[&(id, items)]).clone();
        for (f, p) in g.fields.slice(x.f0 as usize, x.nf as usize).iter().zip(&known.l) {
            if !items && holds_item(g, f.ty) {
                continue;
            }
            let mut l = vec![];
            reach(
                g,
                f.ty,
                DROPPED,
                true,
                &|t, a| {
                    let of = (a, item_drops(g, t));
                    now.get(&of).or_else(|| self.tl.known.reach.get(&of)).cloned()
                },
                &mut l,
                &mut vec![],
            );
            if l.len() != p.l.len() {
                continue;
            }
            for (x, v) in p.l.iter().zip(l) {
                let at = match slot(*x) {
                    Slot::Region(x) if x != STATIC && x < BOUND => r.0.get_mut(x as usize - 1),
                    Slot::Param(i) => r.1.get_mut(i as usize),
                    _ => None,
                };
                if let Some(at) = at {
                    *at = v.max(*at);
                }
            }
        }
        let more = r != *now[&(id, items)];
        if more {
            now.insert((id, items), Rc::new(r));
        }
        more
    }
}
/// What an own `Drop`, `G::timpls[i]`, reaches of `n` lifetimes and `np` types.
fn own_drop(g: &G, i: TImplId, n: usize, np: usize) -> Vars {
    let (lives, types) = dangling(g, i);
    let of = |l: Vec<bool>, n: usize| (0..n).map(|i| if l.get(i) == Some(&true) { 0 } else { ALL }).collect();
    (of(lives, n), of(types, np))
}
/// Per lifetime and per type in the list of parameters of `G::timpls[i]`: is it `#[may_dangle]`?
fn dangling(g: &G, i: TImplId) -> (Vec<bool>, Vec<bool>) {
    let (mut lives, mut types) = (vec![], vec![]);
    let Some(name) = g.syms.find("may_dangle") else {
        return (lives, types);
    };
    let mut p = g.timpls[i].tok;
    while p > 0 && g.tok(p) != kw(s::IMPL) {
        p -= 1;
    }
    p += 1;
    if g.tok(p) != k::LT {
        return (lives, types);
    }
    let end = g.skip_angles(p) - 1;
    let (mut deep, mut may, mut head) = (0, false, true);
    while {
        p += 1;
        p < end
    } {
        let t = g.tok(p);
        match t.kind() {
            // An attribute.
            k::HASH if head => {
                let to = p + 1 + g.tok(p + 1).payload();
                may |= (p..to).any(|q| g.tok(q) == tok(k::IDENT, name));
                p = to;
            }
            k::LP | k::LB | k::LC => p += t.payload(),
            k::LT => deep += 1,
            k::GT => deep -= 1,
            k::SHR => deep -= 2,
            k::COMMA if deep == 0 => (may, head) = (false, true),
            _ if head => {
                if t.kind() == k::LIFE { &mut lives } else { &mut types }.push(may);
                head = false;
            }
            _ => {}
        }
    }
    (lives, types)
}
/// Is there an `impl Trait` or a `T::Item<'a>` in the type? What the drop of that does is not known.
pub(super) fn unknown_in(g: &G, t: Ty) -> bool {
    unknown_beside(g, t, &mut vec![])
}
/// The same, but for the structs `seen`.
fn unknown_beside(g: &G, t: Ty, seen: &mut Vec<Ty>) -> bool {
    if t == Ty::NONE || t.is_local() {
        return false;
    }
    if mods(t) == 0 && matches!(g.itself(t), Some(Tk::Proj(..)))
        || g.opened(t).parts.iter().any(|t| unknown_beside(g, *t, seen))
    {
        return true;
    }
    // Or in what a value of it holds: `struct W<'a, T: Tr>(T::Item<'a>)`, if it is not known what `T` is.
    if mods(t) != 0 || !g.hasp(t) || seen.contains(&t) || seen.len() > 200 {
        return false;
    }
    let Some(Tk::App(a, ..)) = g.itself(t) else {
        return false;
    };
    if [La::MANUALLY, La::MAYBE_UNINIT].iter().any(|l| g.is_lang(a, *l)) {
        return false;
    }
    seen.push(t);
    g.drop_fields(t).iter().any(|x| mods(x.2) == 0 && unknown_beside(g, x.2, seen))
}
/// Has no value of the type anything to drop, whatever it is given for its parameters?
fn drops_nothing(g: &G, t: Ty) -> bool {
    t != Ty::NONE && !t.is_local() && !g.hasp(t) && g.nd(t) == Answer::No && !unknown_in(g, t)
}
/// Which of its own lifetimes can be in a value of the associated type `it`? With bounds `: 'x` on it those that are
/// known to outlive each `'x`, so none with `'static`.
fn held_in(g: &G, it: ATyId) -> Vec<bool> {
    let list = g.own_life_list(it);
    if list == 0 {
        return vec![];
    }
    let past = g.skip_angles(list);
    // The lifetimes that stand behind the `:` at `q`, and where that ends.
    let bounds = |mut q: u32| {
        let mut l = vec![];
        while matches!(g.tok(q), k::COLON | k::PLUS) {
            q += 1;
            if g.tok(q).kind() == k::LIFE {
                l.push(g.tok(q).payload());
                q += 1;
                continue;
            }
            while !matches!(g.tok(q).kind(), k::PLUS | k::COMMA | k::EQ | k::SEMI | k::LC | k::EOF | k::GT)
                && g.tok(q) != kw(s::WHERE)
            {
                q = if g.tok(q) == k::LT { g.skip_angles(q) } else { q + 1 };
            }
        }
        (l, q)
    };
    let (of_item, mut q) = bounds(past);
    // `long: short`, from the list and from behind `where`.
    let (mut names, mut pairs) = (vec![], vec![]);
    let mut p = list + 1;
    while p < past && g.tok(p).kind() == k::LIFE {
        names.push(g.tok(p).payload());
        let (l, end) = bounds(p + 1);
        pairs.extend(l.into_iter().map(|x| (g.tok(p).payload(), x)));
        p = end + 1;
    }
    if g.tok(q) == kw(s::WHERE) {
        while !matches!(g.tok(q).kind(), k::SEMI | k::EQ | k::EOF | k::LC) {
            q += 1;
            if g.tok(q).kind() == k::LIFE && g.tok(q + 1) == k::COLON {
                let long = g.tok(q).payload();
                let (l, end) = bounds(q + 1);
                pairs.extend(l.into_iter().map(|x| (long, x)));
                q = end - 1;
            }
        }
    }
    let outlives = |long: u32, short: u32| {
        let mut l = vec![long];
        let mut i = 0;
        while i < l.len() {
            let more: Vec<u32> = pairs.iter().filter(|x| x.0 == l[i] && !l.contains(&x.1)).map(|x| x.1).collect();
            l.extend(more);
            i += 1;
        }
        l.contains(&short)
    };
    names
        .iter()
        .map(|n| of_item.iter().all(|x| *x != s::STATIC && outlives(*n, *x)))
        .collect()
}
/// The structs and enums in a type.
fn adts_in(g: &G, t: Ty, f: &mut impl FnMut(AdtId)) {
    if t == Ty::NONE || t.is_local() {
        return;
    }
    if mods(t) == 0 {
        if let Some(Tk::App(a, ..) | Tk::Struct(a) | Tk::Enum(a)) = g.itself(t) {
            f(a);
        }
    }
    for t in g.opened(t).parts {
        adts_in(g, t, f);
    }
}
/// Is there a `T::Item` in the type of a field, of which only a use of the struct says what it is?
fn holds_item(g: &G, t: Ty) -> bool {
    mods(t) == 0 && (matches!(g.itself(t), Some(Tk::Proj(..))) || g.opened(t).parts.iter().any(|t| holds_item(g, *t)))
}
/// Has such a field of a value of type `t` something to drop, as far as it is known? In `T::Fun` it has not if that is
/// a `&'a dyn Fn()`.
fn item_drops(g: &G, t: Ty) -> bool {
    let drops = |x: &(u32, u32, Ty)| mods(x.2) == 0 && holds_item(g, g.fields[x.1 as usize].ty);
    // Those of a tuple or a closure have other numbers.
    matches!(g.itself(t), Some(Tk::App(..))) && g.drop_fields(t).iter().any(drops)
}
/// How each slot of `t` is reached if the whole is by `how`, and without `params`, which are as in `variances`, how
/// closures and the like in it are.
fn reach(
    g: &G,
    t: Ty,
    how: u8,
    params: bool,
    of: &dyn Fn(Ty, AdtId) -> Option<Rc<Vars>>,
    out: &mut Vec<u8>,
    inner: &mut Vec<(Ty, u8)>,
) {
    // `Split<'a, char>` has no destructor, though a `Split<'a, P>` may have one.
    if how == DROPPED && mods(t) == 0 && drops_nothing(g, t) && !g.hasc(t) {
        return out.extend((0..g.life_slots(t)).map(|_| 0));
    }
    let o = g.opened(t);
    if mods(t) == 0 && matches!(g.itself(t), Some(Tk::Closure(..))) {
        inner.push((t, how));
    }
    // The drop of one that is dropped goes as far as `by` says; all of what is used is used.
    let through = |by: u8| if how == DROPPED { by } else { how };
    if o.open {
        if params {
            out.push(how);
        }
        // The lifetimes of a `T::Item<'a>`: with `type Item<'a, 'b>: 'a` only those that outlive `'a`.
        let held = match g.kind(t) {
            Tk::Proj(it, _) if o.n != 0 => held_in(g, it),
            _ => vec![],
        };
        return out.extend((0..o.n as usize).map(|i| if held.get(i) == Some(&false) { 0 } else { through(ALL) }));
    }
    if mods(t) == 0 {
        if let Some(Tk::App(a, ..) | Tk::Struct(a) | Tk::Enum(a)) = g.itself(t) {
            let v = of(t, a);
            let get = |l: Option<&Vec<u8>>, i: usize| through(l.and_then(|l| l.get(i)).copied().unwrap_or(0));
            for i in 0..o.n as usize {
                out.push(get(v.as_ref().map(|v| &v.0), i));
            }
            for (i, t) in o.parts.iter().enumerate() {
                reach(g, *t, get(v.as_ref().map(|v| &v.1), i), params, of, out, inner);
            }
            return;
        }
    }
    let how = match g.kind(t) {
        _ if mods(t) != 0 => through(0),
        Tk::Dyn(..) | Tk::Proj(..) => through(ALL),
        Tk::FnPtr(..) | Tk::Ptr(_) | Tk::Array(_, Len::ZERO) => through(0),
        _ => how,
    };
    out.extend((0..o.n).map(|_| how));
    for t in o.parts {
        reach(g, t, how, params, of, out, inner);
    }
}
/// Bits for the places in some variables.
struct Bits {
    of: Vec<u32>,
    words: usize,
}
impl Bits {
    fn has(&self, n: u32, now: &[u64]) -> bool {
        let i = self.of[n as usize];
        i != NONE && now[i as usize / 64] >> (i % 64) & 1 != 0
    }
    fn put(&self, n: u32, on: bool, now: &mut [u64]) {
        let i = self.of[n as usize];
        if i == NONE {
            return;
        }
        let (at, bit) = (&mut now[i as usize / 64], 1 << (i % 64));
        if on {
            *at |= bit
        } else {
            *at &= !bit
        }
    }
}
impl Maker<'_, '_> {
    /// Of the variables that `holds` names, the statements where a drop uses lifetimes: at the end of a variable and
    /// where it gets another value, if it may have one then. In order. And the blocks at the end of which one has none,
    /// but where they lead to it may have one, by another way: block and variable.
    pub(super) fn drop_points(&mut self, gr: &Graph, holds: &[bool]) -> (Vec<u32>, Vec<(u32, u32)>) {
        let mut roots: Vec<u32> = vec![];
        for x in &gr.sts {
            if matches!(x.what, Do::Dead | Do::Set)
                && holds[x.node as usize]
                && self.nodes[x.node as usize].par == NONE
                && !roots.contains(&x.node)
            {
                roots.push(x.node);
            }
        }
        roots.retain(|n| self.drop_uses(*n));
        if roots.is_empty() {
            return Default::default();
        }
        // One that is moved part by part is there until its end for rustc, even if nothing is left of it.
        let mut of = vec![NONE; self.nodes.len()];
        for (i, r) in roots.iter().enumerate() {
            of[*r as usize] = i as u32;
        }
        let bits = Bits { of, words: roots.len().div_ceil(64) };
        // What there is before the body begins.
        let mut start = vec![0; bits.words];
        for r in &roots {
            if self.nodes[*r as usize].own != gr.id
                || self.fx.tl.params.iter().any(|p| self.root(p.1) == *r)
                || !gr.sts.iter().any(|x| x.node == *r && matches!(x.what, Do::Let | Do::Live))
            {
                bits.put(*r, true, &mut start);
            }
        }
        let mut f = std::mem::take(&mut self.w.flow);
        let mut l = vec![];
        let step = |x: &St, now: &mut [u64]| {
            let on = match x.what {
                Do::Let | Do::Set => true,
                Do::Live | Do::Dead => false,
                Do::Move if self.owned(x.node) => false,
                _ => return,
            };
            bits.put(x.node, on, now);
        };
        self.flow_from(&mut f, gr, bits.words, &start, step, |i, x, now| {
            if matches!(x.what, Do::Dead | Do::Set) && self.nodes[x.node as usize].par == NONE && bits.has(x.node, now)
            {
                l.push(i);
            }
        });
        let (w, mut gone, mut ends) = (bits.words, vec![], (NONE, vec![]));
        for &(from, to) in &gr.edges {
            if !gr.blocks[from as usize].seen || !gr.blocks[to as usize].seen {
                continue;
            }
            if ends.0 != from {
                ends = (from, f.states[from as usize * w..][..w].to_vec());
                for x in self.of_block(gr, from as usize) {
                    step(x, &mut ends.1);
                }
            }
            let there = &f.states[to as usize * w..][..w];
            for r in &roots {
                if !bits.has(*r, &ends.1) && bits.has(*r, there) && !gone.contains(&(from, *r)) {
                    gone.push((from, *r));
                }
            }
        }
        self.w.flow = f;
        l.sort();
        (l, gone)
    }
}
