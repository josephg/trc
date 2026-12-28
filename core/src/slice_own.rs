//! TRIAL: what a body owns: values moved in part, drop flags, and what a panic drops.
//!
//! The reader says of each drop `Full`, `Empty`, `Flag` or `Parts`. Where it says `Flag`, there is a flag here for the
//! value and for each part that is moved anywhere in the body.
use super::slice::*;
use super::*;
use common::code::{self as lc, Op as LOp, View};
use std::collections::HashMap;
use crate::fx::drops::CONTENT;
use crate::glob::NONE;

const LIVE_IN: u32 = 1;
/// The root of what a closure holds, among the roots by local.
const ENV: u32 = NONE;

#[derive(Default)]
pub struct Own {
    roots: HashMap<u32, u32>,
    kids: Vec<Vec<u32>>,
    /// By path: its flag, or `NONE`.
    pub flags: Vec<u32>,
    /// What a panic drops from this place of a chain on (`DropId` + 1).
    nodes: HashMap<u32, u32>,
    /// The chain that `Drops::top` stands for, if it is one.
    now: Option<u32>,
}
#[derive(Clone, Copy, PartialEq)]
enum Is {
    Live,
    Dead,
    Asked,
}

impl<'g> Fx<'g> {
    /// The part of a value of type `ty` that `x` leads to, as `Path` counts, and its type. `None`: what is behind a
    /// reference, or no single part.
    fn s_part(&self, ty: Ty, x: lc::Proj) -> Res<Option<(u32, Ty)>> {
        let g = self.g;
        Ok(match x {
            lc::Proj::Deref => (mods(ty) == 0).then(|| (CONTENT, g.boxed(ty))),
            lc::Proj::Field { variant, field } => Some(self.s_field(ty, variant, field)?),
            lc::Proj::At { index, from_end } => match g.itself(ty) {
                Some(Tk::Array(of, n)) => Some((if from_end { n.or_many() - index } else { index }, of)),
                _ => None,
            },
            _ => None,
        })
    }
    /// The number of a field, as `FIELD` has it, and its type.
    pub(super) fn s_field(&self, ty: Ty, variant: u32, field: u32) -> Res<(u32, Ty)> {
        let g = self.g;
        if let Some(Tk::Tuple(..)) = g.itself(ty) {
            return Ok((field, g.tuple_of(ty)[field as usize]));
        }
        let a = g.adt(ty).ok_or("field")?;
        let first = if a.is_enum() { g.variants[a.variants.nth(variant)].fields } else { a.fields };
        let n = first.nth(field).bits();
        Ok((n, g.all_fields(ty).into_iter().find(|x| x.1 == n).ok_or("no such field")?.2))
    }
    fn child_of(&mut self, o: &mut Of, par: u32, fld: u32, ty: Ty) -> u32 {
        if let Some(q) = o.own.kids[par as usize].iter().find(|q| self.b.paths[**q as usize].fld == fld) {
            return *q;
        }
        let q = self.new_of(o, Path { par, fld, ty });
        o.own.kids[par as usize].push(q);
        q
    }
    fn new_of(&mut self, o: &mut Of, p: Path) -> u32 {
        self.b.paths.push(p);
        o.own.kids.push(vec![]);
        o.own.flags.push(NONE);
        self.b.paths.len() as u32 - 1
    }
    /// The paths of a place that this body owns: several for a run of elements. None if it is behind a reference.
    pub(super) fn s_paths(&mut self, o: &mut Of, p: lc::PlaceId) -> Res<Vec<u32>> {
        let place = o.code.places[p.index()];
        let mut projs = &o.code.projs[place.from as usize..][..place.len as usize];
        let (mut q, mut ty);
        if o.is_own(place.local.index()) {
            ty = self.lty(o, o.code.locals[place.local.index()].ty)?;
            let l = place.local.index() as u32;
            q = match o.own.roots.get(&l) {
                Some(q) => *q,
                None => {
                    let live = l < o.first + o.fun.params && l >= o.first;
                    let q = self.new_of(o, Path { par: NONE, fld: live as u32 * LIVE_IN, ty });
                    o.own.roots.insert(l, q);
                    q
                }
            };
        } else {
            let (k, n) = o.captured(place)?;
            if o.fun.captures[k].by != lc::By::Move {
                return Ok(vec![]);
            }
            ty = o.caps[k];
            let env = self.env_path(o);
            q = self.child_of(o, env, k as u32, ty);
            projs = &projs[n..];
        }
        for (i, x) in projs.iter().enumerate() {
            if let (lc::Proj::Sub { from, to }, Some(Tk::Array(of, n))) = (*x, self.g.itself(ty)) {
                if i + 1 != projs.len() {
                    return no("a part of a run");
                }
                return Ok((from..n.or_many() - to).map(|i| self.child_of(o, q, i, of)).collect());
            }
            let Some((fld, t)) = self.s_part(ty, *x)? else { return Ok(vec![]) };
            q = self.child_of(o, q, fld, t);
            ty = t;
        }
        Ok(vec![q])
    }
    fn env_path(&mut self, o: &mut Of) -> u32 {
        if let Some(q) = o.own.roots.get(&ENV) {
            return *q;
        }
        let q = self.new_of(o, Path { par: NONE, fld: LIVE_IN, ty: o.env.unwrap().1 });
        o.own.roots.insert(ENV, q);
        q
    }
    fn below(o: &Of, q: u32, f: &mut dyn FnMut(u32)) {
        f(q);
        for c in &o.own.kids[q as usize] {
            Self::below(o, *c, f);
        }
    }
    /// Before anything is written: all that is moved, and which of it needs a flag.
    pub(super) fn find_flags(&mut self, o: &mut Of) -> Res<()> {
        if !self.bdr {
            return Ok(());
        }
        let mut moved = vec![];
        for n in 0..o.ex.len() {
            let i = o.fun.insts[o.ex[n] as usize];
            let mut l = vec![];
            o.each_operand(i, &mut |x| {
                if let View::Move(p) = x.view() {
                    l.push(p);
                }
            });
            if i.op == LOp::Closure {
                l.extend(o.closure_of(i.ty)?.1.captures.iter().filter(|c| c.by == lc::By::Move).map(|c| c.place));
            }
            for p in l {
                let ty = self.type_at(o, p)?;
                if self.nd(ty) {
                    moved.extend(self.s_paths(o, p)?);
                }
            }
        }
        let mut asked = vec![];
        for n in 0..o.fun.drops.len() {
            let x = o.fun.drops[n];
            self.s_asked(o, x.place, x.state, x.parts, &mut asked)?;
        }
        for n in 0..o.ex.len() {
            let i = o.fun.insts[o.ex[n] as usize];
            if i.op == LOp::Drop {
                let state = lc::DropState::of_byte(i.flags).unwrap();
                self.s_asked(o, lc::PlaceId(i.a), state, (i.b, i.b + i.n as u32), &mut asked)?;
            }
        }
        // Nobody says what a closure that can be called once has left of its captures: see the report.
        if let Some(env) = o.own.roots.get(&ENV) {
            asked.extend(&o.own.kids[*env as usize]);
        }
        for q in asked {
            let mut l = vec![];
            Self::below(o, q, &mut |q| l.push(q));
            for q in l {
                if o.own.flags[q as usize] == NONE {
                    let mut r = q;
                    while self.b.paths[r as usize].par != NONE {
                        r = self.b.paths[r as usize].par;
                    }
                    let on = self.b.paths[r as usize].fld == LIVE_IN;
                    let ty = self.b.paths[q as usize].ty;
                    let l = self.newlocal(ty, MEM | DFLAG);
                    let x = &mut self.b.locals[l as usize];
                    (x.end, x.weight, x.starts) = (TO_THE_END, 1, if on { Starts::ON } else { Starts::OFF });
                    o.own.flags[q as usize] = l;
                }
            }
        }
        Ok(())
    }
    fn s_asked(&mut self, o: &mut Of, p: lc::PlaceId, s: lc::DropState, parts: (u32, u32), l: &mut Vec<u32>) -> Res<()> {
        match s {
            lc::DropState::Flag => {
                let ty = self.type_at(o, p)?;
                if self.nd(ty) {
                    let q = self.s_paths(o, p)?;
                    if q.is_empty() {
                        return no("a flag for what is behind a reference");
                    }
                    l.extend(q);
                }
            }
            lc::DropState::Parts => {
                for n in parts.0..parts.1 {
                    let x = o.fun.parts[n as usize];
                    let ty = self.type_at(o, x.place)?;
                    if !self.nd(ty) {
                        continue;
                    }
                    let q = self.s_paths(o, x.place)?;
                    if x.state == lc::DropState::Flag {
                        l.extend(q);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub(super) fn type_at(&mut self, o: &mut Of, p: lc::PlaceId) -> Res<Ty> {
        let place = o.code.places[p.index()];
        let mut ty = self.lty(o, o.code.locals[place.local.index()].ty)?;
        for x in &o.code.projs[place.from as usize..][..place.len as usize] {
            ty = match (*x, self.g.itself(ty)) {
                (lc::Proj::Deref, _) if mods(ty) != 0 => self.g.deref(ty).1,
                (lc::Proj::Index(_) | lc::Proj::At { .. }, Some(Tk::Array(of, _) | Tk::Slice(of))) => of,
                (lc::Proj::Sub { from, to }, Some(Tk::Array(of, n))) => {
                    self.g.intern(Tk::Array(of, Len::of(n.or_many() - from - to)))
                }
                (lc::Proj::Sub { .. }, _) => ty,
                (x, _) => self.s_part(ty, x)?.ok_or("a part")?.1,
            };
        }
        Ok(ty)
    }
    /// The value at `p` is there from now on, or gone: tells the flags.
    pub(super) fn tell_flags(&mut self, o: &mut Of, p: lc::PlaceId, on: bool) -> Res<()> {
        if o.own.flags.iter().all(|f| *f == NONE) || self.dead {
            return Ok(());
        }
        let q = self.s_paths(o, p)?;
        self.set_flags(o, &q, on);
        Ok(())
    }
    fn set_flags(&mut self, o: &Of, q: &[u32], on: bool) {
        let mut l = vec![];
        for q in q {
            Self::below(o, *q, &mut |q| {
                // One that was seen first now has none, and nobody asks for it.
                let f = o.own.flags[q as usize];
                if f != NONE {
                    l.push(f);
                }
            });
        }
        let (a, b) = match l[..] {
            [] => return,
            [f] => (f, 0),
            _ => (self.b.extra.len() as u32, l.len() as u32),
        };
        if b != 0 {
            self.b.extra.extend(l);
        }
        self.raw(op::DSET, Mode::flag(on), t::UNIT, a, b);
    }
    /// What is left of path `q`, of which `told` says more; `None`: nothing.
    fn left_of(&mut self, o: &Of, q: u32, is: Is, told: &[(u32, Is)]) -> Option<Left> {
        fn walk(o: &Of, q: u32, is: Is, told: &[(u32, Is)], l: &mut Vec<(u32, u32)>) {
            let is = told.iter().find(|x| x.0 == q).map_or(is, |x| x.1);
            let s = match is {
                Is::Live => ST_LIVE,
                Is::Dead => ST_DEAD,
                Is::Asked => o.own.flags[q as usize],
            };
            let k = l.len();
            l.push((q, s));
            for c in &o.own.kids[q as usize] {
                // Without a flag: nobody moves it, so it is as what it is in.
                if is != Is::Asked || o.own.flags[*c as usize] != NONE {
                    walk(o, *c, is, told, l);
                }
            }
            if is != Is::Asked && l[k..].iter().all(|x| x.1 == s) {
                l.truncate(k + 1);
            }
        }
        let mut l = vec![];
        walk(o, q, is, told, &mut l);
        Some(match l[..] {
            [(_, ST_DEAD)] => return None,
            [(_, ST_LIVE)] => Left::All,
            [(_, f)] => Left::IfFlag(f),
            _ => {
                let at = self.b.extra.len() as u32;
                self.b.extra.push(l.len() as u32);
                self.b.extra.extend(l.iter().flat_map(|x| [x.0, x.1]));
                Left::Parts(at)
            }
        })
    }
    fn left_at(&mut self, o: &mut Of, p: lc::PlaceId, s: lc::DropState, parts: (u32, u32)) -> Res<Option<Left>> {
        use lc::DropState::*;
        if s == Empty {
            return Ok(None);
        }
        if s == Full {
            return Ok(Some(Left::All));
        }
        let q = self.s_paths(o, p)?[0];
        if s == Flag {
            return Ok(self.left_of(o, q, Is::Asked, &[]));
        }
        let mut told = vec![];
        for n in parts.0..parts.1 {
            let x = o.fun.parts[n as usize];
            // A `u8` that a closure has taken from a value with a `drop` of its own is no part that is gone.
            let ty = self.type_at(o, x.place)?;
            if !self.nd(ty) {
                continue;
            }
            let is = match x.state {
                Full => Is::Live,
                Empty => Is::Dead,
                Flag => Is::Asked,
                Parts => return no("parts of a part"),
            };
            told.extend(self.s_paths(o, x.place)?.into_iter().map(|q| (q, is)));
        }
        Ok(self.left_of(o, q, Is::Live, &told))
    }
    fn drop_left(&mut self, ty: Ty, p: Ref, off: u32, left: Left) {
        if self.dead {
            return;
        }
        self.drop_at(ty, p, off, NONE, Mode::NONE);
        let at = self.last_call as usize;
        self.b.insts[at].set_left(left);
    }

    // ------------------------------------------------------------ what a panic drops
    /// The node for a place in a chain; it and what is behind it are made when they are first asked for.
    fn node_at(&mut self, o: &mut Of, at: u32) -> Res<u32> {
        if let Some(n) = o.own.nodes.get(&at) {
            return Ok(*n);
        }
        let n = if at == 0 {
            // The lowest of all: what a closure that is called once holds.
            match o.env {
                Some((p, ty)) if o.fun.kind == Some(lc::ClosureKind::FnOnce) && self.nd(ty) => {
                    let q = self.env_path(o);
                    let told = self.captures_told(o, q);
                    match self.left_of(o, q, Is::Live, &told) {
                        Some(left) => self.push_node(ty, p, 0, left, NONE),
                        None => NONE,
                    }
                }
                _ => NONE,
            }
        } else {
            let x = o.fun.drops[at as usize - 1];
            let up = self.node_at(o, x.next.map_or(0, |n| n.0 + 1))?;
            let ty = self.type_at(o, x.place)?;
            match if self.nd(ty) { self.left_at(o, x.place, x.state, x.parts)? } else { None } {
                Some(left) => {
                    self.begin_local(o, o.code.places[x.place.index()].local.index())?;
                    let V::L(p, off) = self.place_of(o, x.place)?.v() else { return no("what is due is in no memory") };
                    self.push_node(ty, p, off, left, up)
                }
                None => up,
            }
        };
        o.own.nodes.insert(at, n);
        Ok(n)
    }
    fn captures_told(&self, o: &Of, env: u32) -> Vec<(u32, Is)> {
        o.own.kids[env as usize].iter().map(|q| (*q, Is::Asked)).collect()
    }
    fn push_node(&mut self, ty: Ty, p: Ref, off: u32, left: Left, up: u32) -> u32 {
        let mut n = Node { ty, p, off, x: 0, b: NONE, up };
        n.set_left(left);
        self.b.nodes.push(n);
        self.b.nodes.len() as u32 - 1
    }
    /// From here on a panic drops what is due from node `top` on.
    pub(super) fn set_top(&mut self, top: u32) {
        self.d.table_top = top;
        self.d.table_keep.clear();
        let mut n = top;
        while n != NONE {
            let x = self.b.nodes[n as usize];
            if let Some(l) = self.findable(x.p) {
                self.d.table_keep.push(l);
            }
            n = x.up;
        }
    }
    /// The same for the place `at` of a chain.
    fn set_due(&mut self, o: &mut Of, at: u32) -> Res<()> {
        if self.d.by_table && o.own.now != Some(at) {
            let n = self.node_at(o, at)?;
            self.set_top(n);
            o.own.now = Some(at);
        }
        Ok(())
    }
    /// Before instruction `i` of the reader.
    pub(super) fn due_before(&mut self, o: &mut Of, i: u32) -> Res<()> {
        let n = o.fun.unwind.partition_point(|x| x.0 <= i);
        let at = n.checked_sub(1).and_then(|n| o.fun.unwind[n].1).map_or(0, |d| d.0 + 1);
        self.set_due(o, at)
    }
    /// The last instruction may panic: called by `raw`.
    pub(crate) fn due_by_table(&mut self) {
        let i = self.pos() - 1;
        for k in 0..self.d.table_keep.len() {
            let l = self.d.table_keep[k];
            self.stays(l);
        }
        let top = self.d.table_top;
        // Behind a drop it has to be said again: one of a value in parts leaves the table at its last part.
        let drops = self.b.insts[i as usize].op() == op::DROP;
        let behind = std::mem::replace(&mut self.d.table_drop, drops);
        let last = self.b.due.last().map_or(NONE, |d| d.1);
        if last != top || behind && top != NONE {
            self.b.due.push((i, top));
        }
    }

    // ------------------------------------------------------------ drops
    /// The drops of a chain, from `from` to where `to` stands in it.
    pub(super) fn s_chain(&mut self, o: &mut Of, mut from: u32, to: u32) -> Res<()> {
        while from != to {
            if from == 0 {
                return no("a chain that does not get there");
            }
            let n = o.fun.drops[from as usize - 1];
            from = n.next.map_or(0, |n| n.0 + 1);
            self.set_due(o, from)?;
            self.one_drop(o, n.place, n.state, n.parts)?;
        }
        Ok(())
    }
    pub(super) fn one_drop(&mut self, o: &mut Of, p: lc::PlaceId, s: lc::DropState, parts: (u32, u32)) -> Res<()> {
        let ty = self.type_at(o, p)?;
        if !self.nd(ty) {
            return Ok(());
        }
        let Some(left) = self.left_at(o, p, s, parts)? else { return Ok(()) };
        self.begin_local(o, o.code.places[p.index()].local.index())?;
        match self.place_of(o, p)?.v() {
            V::L(p, off) => self.drop_left(ty, p, off, left),
            _ => return no("drop of what is in no memory"),
        }
        // Also if it was known to be there: the chains of the reader come to it again.
        self.tell_flags(o, p, false)?;
        Ok(())
    }
    /// `Op::Drop` before instruction `next`, which may store a new value there: a panic in the drop puts that in the
    /// place all the same, as rustc does.
    pub(super) fn drop_before(&mut self, o: &mut Of, x: lc::Inst, next: Option<lc::Inst>) -> Res<()> {
        let (p, s) = (lc::PlaceId(x.a), lc::DropState::of_byte(x.flags).unwrap());
        let parts = (x.b, x.b + x.n as u32);
        let ty = self.type_at(o, p)?;
        if !self.d.by_table || s == lc::DropState::Empty || !self.nd(ty) {
            return self.one_drop(o, p, s, parts);
        }
        // The chain without the value itself.
        let at = o.own.now.unwrap_or(0);
        let is_new = |n: &lc::Inst| {
            n.op == LOp::Store
                && o.same_place(lc::PlaceId(n.a), p)
                // Another variable keeps it until then.
                && matches!(lc::Operand::of_bits(n.b).view(), View::Value(_) | View::Const(_))
        };
        let new = match next.filter(is_new) {
            Some(n) => {
                let e = self.s_operand(o, lc::Operand::of_bits(n.b))?;
                Some(match e.v() {
                    V::M(p, off) | V::L(p, off) => (p, off),
                    _ => {
                        let d = self.memlocal(ty);
                        self.put(d, e);
                        (d.p, 0)
                    }
                })
            }
            None => None,
        };
        let (mut above, mut n, mut found) = (vec![], at, false);
        while n != 0 && !found {
            let d = o.fun.drops[n as usize - 1];
            n = d.next.map_or(0, |n| n.0 + 1);
            found = o.same_place(d.place, p);
            if !found {
                above.push(d);
            }
        }
        let mut top;
        if found {
            top = self.node_at(o, n)?;
            if let Some((q, off)) = new {
                top = self.push_node(ty, q, off, Left::All, top);
            }
            for d in above.into_iter().rev() {
                let t = self.type_at(o, d.place)?;
                if let (true, Some(left)) = (self.nd(t), self.left_at(o, d.place, d.state, d.parts)?) {
                    let V::L(q, off) = self.place_of(o, d.place)?.v() else { return no("what is due is in no memory") };
                    top = self.push_node(t, q, off, left, top);
                }
            }
        } else {
            top = self.node_at(o, at)?;
            if let (Some((q, off)), V::L(p, to)) = (new, self.place_of(o, p)?.v()) {
                self.b.nodes.push(Node { ty, p, off: to, x: N_TO, b: NONE, up: top });
                let up = self.b.nodes.len() as u32 - 1;
                self.b.nodes.push(Node { ty, p: q, off, x: N_FROM, b: NONE, up });
                top = up + 1;
            }
        }
        self.set_top(top);
        o.own.now = None;
        self.one_drop(o, p, s, parts)
    }
    /// At the end of a closure that is called once: what is left of its captures. Others are dropped by who called them.
    pub(super) fn drop_env(&mut self, o: &mut Of) -> Res<()> {
        let Some((p, ty)) = o.env else { return Ok(()) };
        if o.fun.kind != Some(lc::ClosureKind::FnOnce) || !self.nd(ty) {
            return Ok(());
        }
        let q = self.env_path(o);
        let told = self.captures_told(o, q);
        if let Some(left) = self.left_of(o, q, Is::Live, &told) {
            self.set_top(NONE);
            o.own.now = None;
            self.drop_left(ty, p, 0, left);
        }
        Ok(())
    }
}
impl Fx<'_> {
    /// A closure is called by value: who calls it drops it, unless it does so itself.
    pub(super) fn owe_called(&mut self, o: &mut Of, ty: Ty, p: Ref) {
        let up = self.d.table_top;
        self.b.nodes.push(Node { up, ..Node::of_callee(ty, p) });
        let top = self.b.nodes.len() as u32 - 1;
        self.set_top(top);
        o.own.now = None;
    }
    pub(super) fn owed_called(&mut self, o: &mut Of) {
        let up = self.b.nodes[self.d.table_top as usize].up;
        self.set_top(up);
        o.own.now = None;
    }
}
