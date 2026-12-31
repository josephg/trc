//! What a panic drops.
use super::*;

impl<I> Cg<I>
where
    Cg<I>: Emit,
{
    /// From here on node or step `d` is due.
    pub fn row(&mut self, d: u32) {
        if self.rows.last().map_or(NONE, |r| r.1) != d {
            self.rows.push((self.code.n as u32, d));
        }
    }
    /// A new step on top of `up`; its number.
    pub(super) fn step(&mut self, what: Do, at: Seat, flag: Option<i32>, only: Only, up: u32) -> u32 {
        self.steps.push(Act { what, at, flag, only, up });
        self.steps.len() as u32 - 1
    }
    pub(super) fn wrote(&mut self, g: &G, k: u8, at: u32) {
        if self.unw.due(g.target.os == "freebsd", k, at, &self.rows, &self.steps) {
            g.ask_unwind();
        }
    }
    /// The step for a node.
    pub(super) fn node(&mut self, g: &G, b: &Ir, i: u32) -> u32 {
        // From the lowest one up that has no step yet.
        let (mut l, mut i, mut up) = (vec![], i, NONE);
        while i != NONE {
            if self.nodes[i as usize] != NONE - 1 {
                up = self.nodes[i as usize];
                break;
            }
            l.push(i);
            i = b.nodes[i as usize].up;
        }
        for i in l.into_iter().rev() {
            let n = b.nodes[i as usize];
            let t = res(g, b.ltres, n.ty);
            if n.x & N_STATE != 0 {
                self.fut = t;
                let at = self.spot(g, b, &n);
                up = self.step(Do::Store(at.clone(), 0), at, None, vec![], up);
            } else if g.needs_drop(t) && n.x & N_TO == 0 && !(n.is_of_callee() && g.consumed(t)) {
                let (at, x) = (self.spot(g, b, &n), n.x & 255);
                if x == N_FROM {
                    let to = self.spot(g, b, &b.nodes[n.up as usize]);
                    let z = g.layout(t).size;
                    if z != 0 {
                        up = self.step(Do::Store(to, z), at, None, vec![], up);
                    }
                } else if x == N_REST {
                    let n = self.spot(g, b, &b.nodes[n.up as usize]);
                    let (f, o) = g.drop_target(t, self.depth + 1);
                    up = self.step(Do::Rest(n, g.layout(t).size, f), at.at(o as i32), None, vec![], up);
                } else if let Left::Parts(at_parts) = n.left() {
                    let st = parts_left(b.extra, at_parts);
                    let mut l = vec![];
                    self.pieces(g, b, &st, 0, t, at, u8::MAX, &vec![], &mut l);
                    for (what, at, flag, only) in l.into_iter().rev() {
                        up = self.step(what, at, flag, only, up);
                    }
                } else {
                    let (f, o) = g.drop_target(t, self.depth + 1);
                    let flag = match n.left() {
                        Left::IfFlag(flag) => Some(self.home[flag as usize].in_frame()),
                        _ => None,
                    };
                    up = self.step(Do::Drop(f), at.at(o as i32), flag, vec![], up);
                }
            }
            self.nodes[i as usize] = up;
        }
        up
    }
    /// Before `open`: if one of the pieces panics, those behind it are due, then the rest.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apart(&mut self, g: &G, b: &Ir, st: &[(u32, u32)], t: Ty, slot: Option<i32>, off: i32, al: u8) {
        self.left.clear();
        if !g.unwind {
            return;
        }
        let at = Seat { r: NONE, off: slot.into_iter().chain([off]).collect() };
        let mut l = vec![];
        self.pieces(g, b, st, 0, t, at, al, &vec![], &mut l);
        let mut up = self.now;
        for (what, at, flag, only) in l.into_iter().rev() {
            self.left.push(up);
            up = self.step(what, at, flag, only, up);
        }
    }
    /// The next piece is about to be dropped.
    pub(super) fn next_piece(&mut self) {
        if let Some(d) = self.left.pop() {
            self.row(d);
        }
    }
    /// Where `p + off` is while something is being called, see `Fx::findable`.
    pub(super) fn held(&self, b: &Ir, p: Ref, off: i32) -> Seat {
        let l = match rk(p) {
            ADDR => return Seat { r: NONE, off: vec![self.home[ri(p)].in_frame() + off] },
            LOC => ri(p),
            TMP => cross(b, ri(p)),
            _ => crate::fail::internal("a panic does not find what to drop"),
        };
        match self.home[l].get() {
            Lives::Frame(at) => Seat { r: NONE, off: vec![at, off] },
            Lives::Register(r) if Self::CALLEE >> r & 1 != 0 => Seat { r, off: vec![off] },
            _ => crate::fail::internal("a panic does not find what to drop"),
        }
    }
    /// Where the value of a node is.
    pub(super) fn spot(&self, g: &G, b: &Ir, n: &Node) -> Seat {
        if n.x & N_AT != 0 {
            return self.held(b, n.p, 0).to(n.off as i32);
        }
        if n.x & N_ENV == 0 {
            return self.held(b, n.p, n.off as i32);
        }
        let at = self.held(b, mk(LOC, 0), g.field_off(self.fut, n.x >> 16) as i32);
        if n.x & N_VIA != 0 {
            at.to(n.off as i32)
        } else {
            at.at(n.off as i32)
        }
    }
    /// What `open` drops, in this order.
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    pub(super) fn pieces(
        &self,
        g: &G,
        b: &Ir,
        st: &[(u32, u32)],
        q: usize,
        t: Ty,
        at: Seat,
        al: u8,
        only: &Only,
        out: &mut Vec<(Do, Seat, Option<i32>, Only)>,
    ) {
        let own = st[q].1;
        if !g.needs_drop(t) {
            return;
        }
        let kids = b.parts_of(st, q);
        let flag = (own != ST_LIVE && own != ST_DEAD).then(|| self.home[own as usize].in_frame());
        if kids.is_empty() {
            if own != ST_DEAD {
                let (f, o) = g.drop_at(t, al, self.depth + 1);
                out.push((Do::Drop(f), at.at(o as i32), flag, only.clone()));
            }
            return;
        }
        if g.is_box(t) {
            if own == ST_DEAD {
                return;
            }
            self.pieces(g, b, st, q + 1, g.boxed(t), at.at(g.box_ptr(t)).to(0), u8::MAX, only, out);
            out.push((Do::Drop(g.own_drop(g.adt(t).unwrap(), t, self.depth + 1)), at.clone(), flag, only.clone()));
            if let Some((off, a)) = g.box_alloc(t) {
                let (f, o) = g.drop_at(a, u8::MAX, self.depth + 1);
                out.push((Do::Drop(f), at.at(off + o as i32), flag, only.clone()));
            }
            return;
        }
        let al = al.min(g.packed_to(t));
        let kid = |i: u32| kids.binary_search_by_key(&i, |x| x.0).ok().map(|k| kids[k].1);
        for f in g.open_fields(t, |i| kid(i).is_some()).chunk_by(|x, y| x.0 == y.0) {
            if own == ST_DEAD && f.iter().all(|x| kid(x.1).is_none()) {
                continue;
            }
            let Some(only) = Self::variant(g, t, f[0].0, &at, only) else {
                continue;
            };
            for &(_, i, ty) in f {
                let at = at.at(g.field_off(t, i) as i32);
                match kid(i) {
                    Some(k) => self.pieces(g, b, st, k, ty, at, al, &only, out),
                    None => self.pieces(g, b, &[(NONE, own)], 0, ty, at, al, &only, out),
                }
            }
        }
    }
    /// `only`, and that the value at `at` is of variant `v`; `None` if it never is.
    pub(super) fn variant(g: &G, t: Ty, v: Option<VariantId>, at: &Seat, only: &Only) -> Option<Only> {
        let mut l = only.clone();
        if let Some(v) = v {
            match g.is_variant(t, v) {
                Is::Never => return None,
                Is::Always => {}
                Is::In(o, k, v, n) => l.push((at.at(o as i32), k, v, n, false)),
                Is::Out(o, k, v, n) => l.push((at.at(o as i32), k, v, n, true)),
            }
        }
        Some(l)
    }
}
