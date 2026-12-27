//! Drops of values, also of such of which something is moved away. As `Cg::open`.
use super::translate::{behind, there, Home, Res, Translator};
use crate::{cg::*, glob::*, ir::*};
use derust_opt::func::{Compare, Place, Value};

impl<I: Send + Sync> Translator<'_, I>
where
    Cg<I>: Emit,
{
    /// Is drop flag `l` set? `None`: there is none, the value is there.
    fn flag(&mut self, l: u32) -> Option<Value> {
        let Home::Variable(x, t) = self.homes[l as usize] else {
            return None;
        };
        let (v, zero) = (self.to.read(self.at, x), self.number(t, 0));
        Some(self.compare(Compare::NotEqual, v, zero))
    }
    /// Does what `f` does only if `c`, or in any case.
    fn perhaps(&mut self, c: Option<Value>, f: impl FnOnce(&mut Self) -> Res<()>) -> Res<()> {
        match c {
            Some(c) => self.only_if(c, f),
            None => f(self),
        }
    }
    fn call_drop(&mut self, t: Ty, p: Place, align: u8) {
        let (target, at) = self.g.drop_at(t, align, self.cg.depth + 1);
        self.call_glue(target, behind(p, at as i32));
    }
    pub fn drop_value(&mut self, ins: Inst) -> Res<()> {
        let (g, b) = (self.g, self.b);
        let t = res(g, b.ltres, ins.ty);
        if !g.needs_drop(t) || ins.x & DF_ONCE != 0 && g.consumed(t) {
            return Ok(());
        }
        let align = if ins.x & DF_PACK != 0 { 0 } else { u8::MAX };
        let p = self.place(ins.a);
        if ins.x & DF_OPEN != 0 {
            let x = ins.b as usize;
            let l = &b.extra[x + 1..x + 1 + 2 * b.extra[x] as usize];
            let states: Vec<(u32, u32)> = l.chunks(2).map(|c| (c[0], c[1])).collect();
            return self.open(&states, 0, t, p, align);
        }
        let c = if ins.x & DF_FLAG != 0 { self.flag(ins.b) } else { None };
        self.perhaps(c, |s| {
            s.call_drop(t, p, align);
            Ok(())
        })
    }
    /// The parts of the value at `p` that are still there, as `states` says: `q` is the number of the value itself there.
    fn open(&mut self, states: &[(u32, u32)], q: usize, t: Ty, p: Place, align: u8) -> Res<()> {
        let g = self.g;
        let own = states[q].1;
        if !g.needs_drop(t) {
            return Ok(());
        }
        let parts = self.b.parts_of(states, q);
        if parts.is_empty() {
            if own == ST_DEAD {
                return Ok(());
            }
            let c = if own != ST_LIVE { self.flag(own) } else { None };
            return self.perhaps(c, |s| {
                s.call_drop(t, p, align);
                Ok(())
            });
        }
        if g.is_box(t) {
            if own == ST_DEAD {
                return Ok(());
            }
            let inside = self.load(KPTR, behind(p, g.box_ptr(t)));
            self.open(states, q + 1, g.boxed(t), there(inside), u8::MAX)?;
            let c = if own != ST_LIVE { self.flag(own) } else { None };
            return self.perhaps(c, |s| {
                let depth = s.cg.depth + 1;
                let target = g.own_drop(g.adt(t).expect("a box is a struct"), t, depth);
                s.call_glue(target, p);
                if let Some((at, allocator)) = g.box_alloc(t) {
                    s.call_drop(allocator, behind(p, at), u8::MAX);
                }
                Ok(())
            });
        }
        let align = align.min(g.packed_to(t));
        let part = |i: u32| parts.binary_search_by_key(&i, |x| x.0).ok().map(|k| parts[k].1);
        let fields = g.open_fields(t, |i| part(i).is_some());
        for l in fields.chunk_by(|x, y| x.0 == y.0) {
            if own == ST_DEAD && l.iter().all(|x| part(x.1).is_none()) {
                continue;
            }
            let mut c = None;
            if l[0].0 != NONE {
                let v = self.is_variant(t, l[0].0, p);
                match self.to.f.constant(v) {
                    Some(0) => continue,
                    Some(_) => {}
                    None => c = Some(v),
                }
            }
            self.perhaps(c, |s| {
                for &(_, i, ty) in l {
                    let at = behind(p, g.field_off(t, i) as i32);
                    match part(i) {
                        Some(k) => s.open(states, k, ty, at, align)?,
                        None => s.open(&[(NONE, own)], 0, ty, at, align)?,
                    }
                }
                Ok(())
            })?;
        }
        Ok(())
    }
}
