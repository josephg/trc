//! Types that hold themselves with ever larger arguments, as `struct S<T>(Option<Box<S<Option<T>>>>)`: what the drop of
//! a value does has no end. When code is made, the limit for instances finds that; here it is found without code.
use crate::fail::CompileError;
use crate::glob::*;
use crate::La;
use std::collections::HashSet;

/// Does this crate declare any? Seldom, so that bodies have nothing to do for it.
#[cold]
pub fn occur(g: &G) -> bool {
    g.own_adts().filter(|a| g.adts[*a].is_generic()).any(|a| {
        let (mut held, mut grows) = (HashSet::new(), false);
        gather(g, a, &mut held, &mut grows);
        grows && held.contains(&a)
    })
}
/// Adds the types of this crate that `a` holds, also behind others. `grows`: is any argument of these made of a
/// parameter, and not one itself?
fn gather(g: &G, a: AdtId, held: &mut HashSet<AdtId>, grows: &mut bool) {
    let whole = g.own_type(a);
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
    for t in g.children(t) {
        each(g, *t, f);
    }
}

/// Does what is dropped with a `t` go on beyond the limit? As in rustc also if no value can be there.
fn is_endless(g: &G, t: Ty, depth: u32, seen: &mut HashSet<Ty>) -> bool {
    if mods(t) != 0 || t.is_prim() || !seen.insert(t) {
        return false;
    }
    if depth > g.limit() {
        return true;
    }
    let mut goes_on = |t: Ty| is_endless(g, t, depth + 1, seen);
    match g.look(t) {
        Tk::Array(of, _) | Tk::Slice(of) => goes_on(of),
        Tk::App(a, ..) if g.is_lang(a, La::MANUALLY) => false,
        // Behind the pointer of a box or a vector.
        Tk::App(a, of) if g.is_lang(a, La::PHANTOM) => goes_on(g.list(of)[0]),
        _ => g.parts(t, |_| true).into_iter().any(|x| goes_on(x.2)),
    }
}

/// A variable of a body whose drop has no end; one without a name is told at `otherwise`. Only if some type of this crate grows: see `occur`.
#[cold]
pub fn endless_drops(
    g: &G,
    code: &derust_body::code::Code,
    otherwise: u32,
    with_items: &mut dyn FnMut(Ty) -> Ty,
) -> Option<CompileError> {
    let mut types = crate::door::erased::Eraser::new(g);
    let wrong = code.locals.iter().filter_map(|local| {
        let ty = types.of(local.ty.term(), &mut |ty| with_items(ty)).ok()?;
        let is_wrong = g.nd(ty) != Answer::No && is_endless(g, ty, 0, &mut HashSet::new());
        let msg = || format!("overflow while adding drop-check rules for `{}`", g.tyname(ty));
        let at = if local.at != 0 { local.at } else { otherwise };
        is_wrong.then(|| CompileError::new(at, msg()).with_code(320))
    });
    // rustc stops at the first of a body.
    wrong.min_by_key(|error| error.tok)
}
