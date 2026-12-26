//! Which lifetimes the drop of a value can reach, as in dropck of rustc: an own `Drop` reaches all but what is
//! `#[may_dangle]`, and an object all; a pointer none.
use super::{graph::*, lifetimes::*, regions::Vars, trail::*, *};
use std::{collections::HashMap, rc::Rc};

/// Dropped is a value of the type, so that its own `Drop` runs. All: any lifetime in the type is used.
const DROPPED: u8 = 1;
const ALL: u8 = 2;

impl Fx<'_> {
    /// Per slot of type `t`: does its drop reach that? `None`: it reaches none of them.
    pub(super) fn drop_reaches(&mut self, t: Ty) -> Option<Rc<[bool]>> {
        if t == NONE || mods(t) != 0 {
            return None;
        }
        if let Some(r) = self.tl.known.drops.get(&t) {
            return r.clone();
        }
        let r = if self.g.life_slots(t) != 0 && (self.g.drops_now(t) || opaque_in(self.g, t)) {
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
        reach(g, t, DROPPED, false, &|a| self.tl.known.reach.get(&a).cloned(), &mut l, &mut vec![]);
        l.contains(&ALL).then(|| l.iter().map(|x| *x == ALL).collect())
    }
    /// Does the drop of a value of type `t` use all that a closure or an async block in it has captured?
    pub(super) fn drop_reaches_captured(&mut self, t: Ty) -> bool {
        if t == NONE || mods(t) != 0 || !self.g.hasc(t) {
            return false;
        }
        if let Some(r) = self.tl.known.inner_drops.get(&t) {
            return *r;
        }
        let g = self.g;
        adts_in(g, t, &mut |a| self.reach_of(a));
        let mut open = vec![];
        reach(g, t, DROPPED, false, &|a| self.tl.known.reach.get(&a).cloned(), &mut vec![], &mut open);
        let r = open.into_iter().any(|(t, how)| how != 0 && self.uses_captured(t, how == ALL));
        self.tl.known.inner_drops.insert(t, r);
        r
    }
    /// The same of a closure or an async block itself. `whole`: it is not only dropped.
    fn uses_captured(&mut self, t: Ty, whole: bool) -> bool {
        let g = self.g;
        let Tk::Closure(c, _) = g.tys[(t & BASE) as usize] else {
            return false;
        };
        if whole {
            return true;
        }
        let c = *g.clos.at(c as usize);
        let list = |from: u32, n: u32| (from..from + n).map(|i| g.tylist[i as usize]);
        let block = c.kind >= CORO;
        // What a block has at some `.await` may be dropped with it, and that may refer to all.
        if block && list(c.inner.0, c.inner.1).any(|t| t != NONE && (g.nd(t) != 0 || g.coro(t).is_some())) {
            return true;
        }
        let caps: Vec<Ty> = list(c.real, if block { c.st } else { c.ncaps })
            .filter(|t| g.life_slots(*t) != 0 || g.hasc(*t))
            .collect();
        // There is one lifetime for all of them: it counts only if none of them ends before.
        !caps.is_empty()
            && caps
                .iter()
                .all(|t| self.drop_reaches(*t).is_some() || self.drop_reaches_captured(*t))
    }
    /// Works out for an ADT, and those in it, how the drop of one reaches its lifetimes and its types.
    fn reach_of(&mut self, a: u32) {
        if self.tl.known.reach.contains_key(&a) {
            return;
        }
        let g = self.g;
        let mut all = vec![a];
        let mut now: HashMap<u32, Rc<Vars>> = HashMap::default();
        let mut i = 0;
        while let Some(&id) = all.get(i) {
            i += 1;
            crate::ceval::fields(g, id);
            let x = &g.adts[id as usize];
            let (n, np) = (g.lifes_of(x.lt).len(), x.np as usize);
            let is = |l: La| g.lang[l as usize] == id;
            let first = if is(La::PHANTOM) {
                (vec![], vec![DROPPED; np])
            } else if x.drop != 0 {
                own_drop(g, x.drop - 1, n, np)
            } else {
                (vec![0; n], vec![0; np])
            };
            now.insert(id, Rc::new(first));
            if is(La::PHANTOM) || is(La::MANUALLY) || x.repr & crate::attr::UNION != 0 {
                continue;
            }
            for f in g.fields.slice(x.f0 as usize, x.nf as usize) {
                adts_in(g, f.ty, &mut |b| {
                    if !all.contains(&b) && !self.tl.known.reach.contains_key(&b) {
                        all.push(b)
                    }
                });
            }
        }
        while all.iter().fold(false, |more, id| self.reach_more(*id, &mut now) | more) {}
        self.tl.known.reach.extend(now);
    }
    /// What the fields of `id` reach comes to what is known of it. Is there more now?
    fn reach_more(&mut self, id: u32, now: &mut HashMap<u32, Rc<Vars>>) -> bool {
        let g = self.g;
        let x = &g.adts[id as usize];
        if [La::PHANTOM, La::MANUALLY].iter().any(|l| g.lang[*l as usize] == id) || x.repr & crate::attr::UNION != 0 {
            return false;
        }
        let Some(known) = self.known_fields(id) else {
            return false;
        };
        let mut r = (*now[&id]).clone();
        for (f, p) in g.fields.slice(x.f0 as usize, x.nf as usize).iter().zip(&known.l) {
            let mut l = vec![];
            reach(
                g,
                f.ty,
                DROPPED,
                true,
                &|a| now.get(&a).or_else(|| self.tl.known.reach.get(&a)).cloned(),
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
        let more = r != *now[&id];
        if more {
            now.insert(id, Rc::new(r));
        }
        more
    }
}
/// What an own `Drop`, `G::timpls[i]`, reaches of `n` lifetimes and `np` types.
fn own_drop(g: &G, i: u32, n: usize, np: usize) -> Vars {
    let (lives, types) = dangling(g, i as usize);
    let of = |l: Vec<bool>, n: usize| (0..n).map(|i| if l.get(i) == Some(&true) { 0 } else { ALL }).collect();
    (of(lives, n), of(types, np))
}
/// Per lifetime and per type in the list of parameters of `G::timpls[i]`: is it `#[may_dangle]`?
fn dangling(g: &G, i: usize) -> (Vec<bool>, Vec<bool>) {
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
        match t & 63 {
            // An attribute.
            k::HASH if head => {
                let to = p + 1 + (g.tok(p + 1) >> 6);
                may |= (p..to).any(|q| g.tok(q) == tok(k::IDENT, name));
                p = to;
            }
            k::LP | k::LB | k::LC => p += t >> 6,
            k::LT => deep += 1,
            k::GT => deep -= 1,
            k::SHR => deep -= 2,
            k::COMMA if deep == 0 => (may, head) = (false, true),
            _ if head => {
                if t & 63 == k::LIFE { &mut lives } else { &mut types }.push(may);
                head = false;
            }
            _ => {}
        }
    }
    (lives, types)
}
/// Is there an `impl Trait` in the type? What the drop of that does is not known.
pub(super) fn opaque_in(g: &G, t: Ty) -> bool {
    if t == NONE || t & LOCAL != 0 {
        return false;
    }
    mods(t) == 0 && matches!(g.tys[t as usize], Tk::Proj(it, _) if g.is_hidden(it))
        || g.opened(t).parts.iter().any(|t| opaque_in(g, *t))
}
/// The structs and enums in a type.
fn adts_in(g: &G, t: Ty, f: &mut impl FnMut(u32)) {
    if t == NONE || t & LOCAL != 0 {
        return;
    }
    if mods(t) == 0 {
        if let Tk::App(a, ..) | Tk::Struct(a) | Tk::Enum(a) = g.tys[t as usize] {
            f(a);
        }
    }
    for t in g.opened(t).parts {
        adts_in(g, t, f);
    }
}
/// How each slot of `t` is reached if the whole is by `how`, and without `params`, which are as in `variances`, how
/// closures and the like in it are.
fn reach(
    g: &G,
    t: Ty,
    how: u8,
    params: bool,
    of: &dyn Fn(u32) -> Option<Rc<Vars>>,
    out: &mut Vec<u8>,
    inner: &mut Vec<(Ty, u8)>,
) {
    let o = g.opened(t);
    if o.open {
        if params {
            out.push(how);
        }
        return;
    }
    if mods(t) == 0 && matches!(g.tys[t as usize], Tk::Closure(..)) {
        inner.push((t, how));
    }
    // The drop of one that is dropped goes as far as `by` says; all of what is used is used.
    let through = |by: u8| if how == DROPPED { by } else { how };
    if mods(t) == 0 {
        if let Tk::App(a, ..) | Tk::Struct(a) | Tk::Enum(a) = g.tys[t as usize] {
            let v = of(a);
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
    let how = match g.tys[(t & BASE) as usize] {
        _ if mods(t) != 0 => through(0),
        Tk::Dyn(..) | Tk::Proj(..) => through(ALL),
        Tk::FnPtr(..) | Tk::Ptr(_) | Tk::Array(_, 0) => through(0),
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
        let mut n = 0;
        let of = self
            .nodes
            .iter()
            .map(|x| {
                if roots.contains(&x.root) {
                    n += 1;
                    n - 1
                } else {
                    NONE
                }
            })
            .collect();
        let bits = Bits { of, words: (n as usize).div_ceil(64) };
        // What there is before the body begins.
        let mut start = vec![0; bits.words];
        for r in &roots {
            if self.nodes[*r as usize].own != gr.id
                || self.fx.tl.params.iter().any(|p| self.root(p.1) == *r)
                || !gr.sts.iter().any(|x| x.node == *r && matches!(x.what, Do::Let | Do::Live))
            {
                self.within(*r, &mut |n| bits.put(n, true, &mut start));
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
            self.within(x.node, &mut |n| bits.put(n, on, now));
        };
        self.flow_from(&mut f, gr, bits.words, &start, step, |i, x, now| {
            if matches!(x.what, Do::Dead | Do::Set)
                && self.nodes[x.node as usize].par == NONE
                && self.valued(x.node, &bits, now)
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
    /// May there be something in `n` that a drop has to do with? Of what has moved in part, only the places that are
    /// named.
    fn valued(&self, n: u32, bits: &Bits, now: &[u64]) -> bool {
        if !bits.has(n, now) {
            return false;
        }
        let (mut i, mut any, mut gone) = (self.nodes[n as usize].child, false, false);
        while i != NONE {
            if matches!(self.nodes[i as usize].el, El::Field(_)) {
                if self.valued(i, bits, now) {
                    let t = self.ty(i);
                    any |= t != NONE && self.g.drops_now(t);
                } else {
                    gone = true;
                }
            }
            i = self.nodes[i as usize].next;
        }
        !gone || any
    }
}
