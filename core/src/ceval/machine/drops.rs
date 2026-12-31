//! Drops. Only values that need none may go in a constant: `None`, or what is left after a move; or those with a `const
//! Drop`.
use super::*;
use std::sync::atomic::Ordering::Relaxed;

/// Values that are to be dropped, each with its type, the last one first.
type Todo = Vec<(Ty, Value)>;

impl Machine<'_> {
    /// `DROP` of a value of type `ty`.
    pub fn drop_value(&mut self, f: &Frame, i: &Inst, ty: Ty) {
        let p = self.get(f, i.a);
        let mut todo = match i.left() {
            Left::All => vec![(ty, p)],
            Left::IfFlag(flag) if is_left(f, flag) => vec![(ty, p)],
            Left::IfFlag(_) => vec![],
            Left::Parts(at) => self.parts_left(f, at, ty, p),
        };
        while let Some((ty, p)) = todo.pop() {
            self.drop_one(ty, p, &mut todo);
        }
    }
    /// What is left of the value of type `ty` at `p`, of which some parts have flags of their own: see `parts_left`.
    fn parts_left(&self, f: &Frame, at: u32, ty: Ty, p: Value) -> Todo {
        let g = self.g;
        let parts = parts_left(f.b.extra, at);
        let path = |i: usize| &f.b.paths[parts[i].0 as usize];
        let mut todo = vec![];
        let mut open = vec![(0, ty, p)];
        while let Some((i, ty, p)) = open.pop() {
            let kids: Vec<usize> = (i + 1..parts.len()).filter(|kid| path(*kid).par == parts[i].0).collect();
            let is_there = is_left(f, parts[i].1);
            if kids.is_empty() || g.is_box(ty) {
                if is_there {
                    todo.push((ty, p));
                }
                continue;
            }
            let is = self.variant_if_enum(p, ty);
            let kid_of = |field: u32| kids.iter().copied().find(|kid| path(*kid).fld == field);
            for (variant, field, of) in g.open_fields(ty, |field| kid_of(field).is_some()) {
                if variant.is_some() && variant != is {
                    continue;
                }
                let p = p.moved(g.field_off(ty, field) as i64);
                match kid_of(field) {
                    Some(kid) => open.push((kid, of, p)),
                    None if is_there => todo.push((of, p)),
                    None => {}
                }
            }
        }
        todo
    }
    fn variant_if_enum(&self, p: Value, ty: Ty) -> Option<VariantId> {
        let is_enum = self.g.adt(ty).is_some_and(|a| a.is_enum());
        is_enum.then(|| self.variant(p, ty))
    }
    /// Drops the value of type `ty` at `p`. Its fields or elements go to `todo`.
    fn drop_one(&mut self, ty: Ty, p: Value, todo: &mut Todo) {
        let g = self.g;
        if !g.needs_drop(ty) {
            return;
        }
        if let Some(Tk::Array(el, n)) = g.itself(ty) {
            let size = g.layout(el).size as i64;
            let elements = (0..n.number().unwrap_or(0) as i64).rev();
            return todo.extend(elements.map(|k| (el, p.moved(k * size))));
        }
        if crate::inside() {
            return;
        }
        if let Some((adt, im)) = g.adt(ty).and_then(|a| Some((a, a.drop.get()?))) {
            self.run_drop(ty, adt, &g.timpls[im], p);
        }
        let is = self.variant_if_enum(p, ty);
        for (variant, field, of) in g.drop_fields(ty).into_iter().rev() {
            if variant.is_none() || variant == is {
                todo.push((of, p.moved(g.field_off(ty, field) as i64)));
            }
        }
    }
    /// Calls `Drop::drop` of `im`, for the value at `p`.
    fn run_drop(&mut self, ty: Ty, adt: &Adt, im: &TImpl, p: Value) {
        let g = self.g;
        if !im.konst {
            self.bad(format!("destructor of `{}` cannot be evaluated at compile-time", g.tyname(ty)));
        }
        let f = FnId::of(g.iitems[im.items as usize].def());
        let args = if !g.fns[f].is_generic() {
            Ty::NONE
        } else {
            let Some(found) = g.select(DROP, ty, 0) else {
                fail(adt.tok, "`Drop` is not implemented for all types of this kind")
            };
            found.iargs
        };
        self.step();
        self.run_fn(f.into(), args, &[p], Value::default(), g.mac.limit.load(Relaxed));
    }
}
/// Is a value there, by its state (`ST_*`) or its flag?
fn is_left(f: &Frame, state: u32) -> bool {
    state == ST_LIVE || state != ST_DEAD && f.flag(state)
}
