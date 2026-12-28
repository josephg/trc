//! What can be read off a type alone: that it is `Sized` and makes sense whenever its parameters are `Sized`, which a
//! set of bounds knows of itself. Worked out once for each type and kept in it. These are over half of all questions.
use crate::{
    env::*,
    solve::*,
    table::V,
    term::{flag::*, *},
    world::*,
};
use std::sync::atomic::Ordering::Relaxed;

/// Two bits each: 0 not worked out, else whether it holds.
#[derive(Clone, Copy)]
enum Mark {
    Sized = 0,
    Formed = 2,
}
const YES: u8 = 1;
const ASK: u8 = 2;

impl<'w> Asker<'w> {
    /// Whether the type of a goal `T: Sized` or "T makes sense" surely has it. `false`: it must be asked in the common
    /// way.
    pub fn plainly(&mut self, goal: T, env: EnvId) -> bool {
        let n = self.ts.node(goal);
        let mark = match n.k {
            K::Trait(d)
                if self
                    .w
                    .traits
                    .get(&d)
                    .is_some_and(|t| matches!(t.lang, Lang::Sized | Lang::MetaSized)) =>
            {
                Mark::Sized
            }
            K::Wf => Mark::Formed,
            _ => return false,
        };
        if self.explicit
            || self.lives
            || self.mode == Mode::Overlap
            || self.note_reads
            || !n.params.within(self.w.envs.get(env).sized)
        {
            return false;
        }
        let t = n.kids[0];
        let yes = self.marked(t, mark, 0);
        self.n.bits += yes as u64;
        yes
    }
    /// Whether a type is `Sized` by what it is itself and the bounds in scope. `false`: it must be asked in the common
    /// way.
    pub fn plainly_sized(&mut self, t: T, env: EnvId) -> bool {
        !(self.explicit || self.lives || self.mode == Mode::Overlap || self.note_reads)
            && self.ts.node(t).params.within(self.w.envs.get(env).sized)
            && self.marked(t, Mark::Sized, 0)
    }
    /// Whether a bound of an impl is only that one of its arguments is `Sized`, and that surely holds.
    pub fn sized_clause(&mut self, clause: Sch, args: &[T], env: EnvId) -> bool {
        let n = self.ts.node(clause.e);
        if self.explicit
            || self.lives
            || self.mode == Mode::Overlap
            || self.note_reads
            || !matches!(n.k, K::Trait(d) if Some(d) == self.w.envs.sized)
        {
            return false;
        }
        let K::Param(i) = self.ts.k(n.kids[0]) else {
            return false;
        };
        let t = self.shallow(args[i as usize]);
        let yes = self.ts.node(t).params.within(self.w.envs.get(env).sized) && self.marked(t, Mark::Sized, 0);
        self.n.bits += yes as u64;
        yes
    }
    fn marked(&mut self, t: T, mark: Mark, depth: u32) -> bool {
        let n = self.ts.node(t);
        // associated and opaque types stand for something else
        if n.flags & (ALIAS | OPAQUE | ERR | PLACE | SLOT) != 0 {
            return false;
        }
        match n.marks.load(Relaxed) >> mark as u8 & 3 {
            0 => {}
            m => return m == YES,
        }
        let yes = depth < 64
            && match mark {
                Mark::Sized => self.sized_by_itself(t, depth),
                Mark::Formed => self.formed_by_itself(t, depth),
            };
        self.ts
            .node(t)
            .marks
            .fetch_or(if yes { YES } else { ASK } << mark as u8, Relaxed);
        yes
    }
    fn sized_by_itself(&mut self, t: T, depth: u32) -> bool {
        let n = self.ts.node(t);
        match n.k {
            K::Prim(prim::STR) | K::Slice | K::Dyn | K::Foreign(_) | K::Free(_) | K::Var(_) => false,
            K::Tuple => n.kids.last().copied().is_none_or(|l| self.marked(l, Mark::Sized, depth + 1)),
            K::Pat(_) => {
                let of = n.kids[0];
                self.marked(of, Mark::Sized, depth + 1)
            }
            K::Adt(d) => match self.w.adts.get(&d).and_then(|a| a.sized[0]) {
                Some(rest) => {
                    let args = n.kids.clone();
                    let rest = self.inst(rest, &args);
                    self.marked(rest, Mark::Sized, depth + 1)
                }
                None => true,
            },
            _ => true,
        }
    }
    /// The same demands as `well_formed` makes, as far as each is about `Sized` or a lifetime.
    fn formed_by_itself(&mut self, t: T, depth: u32) -> bool {
        let n = self.ts.node(t);
        if n.flags & VAR != 0 {
            return false;
        }
        let (k, kids, w) = (n.k, n.kids.clone(), self.w);
        let sized = |s: &mut Self, t: T| s.ts.node(t).outer > 0 || s.marked(t, Mark::Sized, depth + 1);
        let clauses: &[Sch] = match k {
            K::Adt(d) => w.adts.get(&d).map_or(&[], |a| &a.clauses),
            K::FnDef(d) => w.fns.get(&d).map_or(&[], |f| &f.clauses),
            _ => &[],
        };
        for c in clauses {
            let ok = match self.ts.k(c.e) {
                K::Outlives | K::TypeOutlives => true,
                K::Trait(d) if w.traits.get(&d).is_some_and(|t| t.lang == Lang::Sized) => {
                    let of = Sch { e: self.ts.kid(c.e, 0), ..*c };
                    let of = self.inst(of, &kids);
                    sized(self, of)
                }
                _ => false,
            };
            if !ok {
                return false;
            }
        }
        match k {
            K::Array | K::Slice | K::Pat(_) => sized(self, kids[0]) && self.formed(&kids, depth),
            K::Tuple => {
                kids.split_last().is_none_or(|(_, first)| first.iter().all(|&t| sized(self, t)))
                    && self.formed(&kids, depth)
            }
            K::Closure(_) => self.marked(kids[kids.len() - 1], Mark::Formed, depth + 1),
            K::CoClosure(_) => self.marked(kids[kids.len() - 2], Mark::Formed, depth + 1),
            K::Dyn => {
                kids[1..]
                    .iter()
                    .all(|&q| !matches!(self.ts.k(q), K::DynTrait(d, _) if w.traits.get(&d).is_some_and(|t| !t.dyn_ok)))
                    && self.formed(&kids, depth)
            }
            _ => self.formed(&kids, depth),
        }
    }
    fn formed(&mut self, kids: &[T], depth: u32) -> bool {
        kids.iter().all(|&t| self.marked(t, Mark::Formed, depth + 1))
    }

    /// Whether a type with variables makes sense, as far as they are known: `Some(false)` if that hangs on variables
    /// only, `None` if there is more to ask.
    pub fn formed_so_far(&mut self, t: T, env: EnvId) -> Option<bool> {
        if self.explicit
            || self.lives
            || self.note_reads
            || self.mode != Mode::Check
            || self.rules == Rules::New
            || !self.ts.node(t).params.within(self.w.envs.get(env).sized)
        {
            return None;
        }
        self.formed_in(t, env, 0)
    }
    fn formed_in(&mut self, t: T, env: EnvId, depth: u32) -> Option<bool> {
        let n = self.ts.node(t);
        let named = n.flags & ALIAS != 0;
        if n.flags & VAR == 0 {
            return (self.marked(t, Mark::Formed, 0)
                || named && {
                    let goal = self.ts.mk(K::Wf, &[t]);
                    self.surely(goal, env)
                })
            .then_some(true);
        }
        if n.flags & (ERR | PLACE | SLOT) != 0 || depth > 8 || n.outer > 0 {
            return None;
        }
        let (k, kids, w) = (n.k, n.kids.clone(), self.w);
        let mut all = true;
        let mut sized = |s: &mut Self, t: T| {
            if matches!(s.ts.k(t), K::Var(_)) {
                all = false;
                true
            } else {
                s.marked(t, Mark::Sized, 0)
                    || s.ts.has(t, ALIAS) && !s.ts.has(t, VAR) && {
                        let goal = s.sized(t);
                        s.surely(goal, env)
                    }
            }
        };
        // any other bound of the declaration, if its answer is known or hangs on a variable
        let holds = |s: &mut Self, c: Sch, waits: &mut bool| {
            let goal = s.inst(c, &kids);
            if s.on_variable(goal).is_some() {
                *waits = true;
                return true;
            }
            matches!(s.known(goal, env, 1), Some((V::Yes, _)))
        };
        let mut waits = false;
        let ok = match k {
            K::Var(_) | K::ConstVar(_) => return Some(false),
            K::IntVar(_) | K::FloatVar(_) => return Some(true),
            K::Adt(d) => w.adts.get(&d).is_none_or(|a| {
                a.clauses.iter().all(|c| match self.ts.k(c.e) {
                    K::Outlives | K::TypeOutlives => true,
                    K::Trait(d) if Some(d) == w.envs.sized => {
                        matches!(self.ts.k(self.ts.kid(c.e, 0)), K::Param(i) if sized(self, kids[i as usize]))
                    }
                    K::Trait(_) => holds(self, *c, &mut waits),
                    _ => false,
                })
            }),
            K::Array | K::Slice => sized(self, kids[0]),
            K::Tuple => kids[..kids.len() - 1].iter().all(|&t| sized(self, t)),
            K::Ref(_) | K::Ptr(_) | K::FnPtr(..) => true,
            _ => false,
        };
        if !ok {
            return None;
        }
        all &= !waits;
        for &c in kids.iter() {
            all &= self.formed_in(c, env, depth + 1)?
        }
        Some(all)
    }
    /// Whether a goal without variables, but with associated types that must be looked at, holds.
    fn surely(&mut self, goal: T, env: EnvId) -> bool {
        self.probe(Pend { depth: 1, ..Asker::pend(goal, env) }) == V::Yes
    }
}
