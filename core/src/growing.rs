//! Types that hold themselves with ever larger arguments, as `struct S<T>(Option<Box<S<Option<T>>>>)`: what the drop of
//! a value does has no end. When code is made, the limit for instances finds that; here it is found without code.
use crate::{fx::Fx, glob::*};
use std::collections::HashSet;

/// Does this crate declare any? Seldom, so that bodies have nothing to do for it.
#[cold]
pub fn occur(g: &G) -> bool {
    g.own_adts().filter(|a| g.adts[*a].np != 0).any(|a| {
        let (mut held, mut grows) = (HashSet::new(), false);
        gather(g, a, &mut held, &mut grows);
        grows && held.contains(&a)
    })
}
/// Adds the types of this crate that `a` holds, also behind others. `grows`: is any argument of these made of a
/// parameter, and not one itself?
fn gather(g: &G, a: AdtId, held: &mut HashSet<AdtId>, grows: &mut bool) {
    let whole = g.intern_app(a, &params(g.adts[a].np));
    for (_, _, field) in g.parts(whole, |_| true) {
        each(g, field, &mut |t| {
            let Some(Tk::App(b, args)) = g.itself(t) else { return };
            if b < g.base.adts {
                return;
            }
            *grows |= g
                .list(args)
                .iter()
                .any(|x| g.hasp(*x) && !matches!(g.itself(*x), Some(Tk::Param(_))));
            if held.insert(b) {
                gather(g, b, held, grows);
            }
        });
    }
}
/// `f` with `t` and all types in it, but for what is behind a pointer.
fn each(g: &G, t: Ty, f: &mut impl FnMut(Ty)) {
    if t == Ty::NONE || t.is_local() || mods(t) != 0 || t.is_prim() {
        return;
    }
    f(t);
    for t in g.opened(t).parts {
        each(g, t, f);
    }
}
