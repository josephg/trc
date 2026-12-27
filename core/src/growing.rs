//! Types that hold themselves with ever larger arguments, as `struct S<T>(Option<Box<S<Option<T>>>>)`: what the drop of
//! a value does has no end. When code is made, the limit for instances finds that; here it is found without code.
use crate::{
    fx::Fx,
    glob::*,
    lex::{k, Token},
};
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
            let Tk::App(b, s, n) = g.tys[t] else { return };
            if b < g.base.adts {
                return;
            }
            let args = g.tylist.slice(s as usize, n as usize);
            *grows |= args
                .iter()
                .any(|x| g.hasp(*x) && !(mods(*x) == 0 && matches!(g.tys[*x], Tk::Param(_))));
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

/// Does what is dropped with a `t` go on beyond the limit? As in rustc also if no value can be there.
fn is_endless(g: &G, t: Ty, depth: u32, seen: &mut HashSet<Ty>) -> bool {
    if mods(t) != 0 || t.is_prim() || !seen.insert(t) {
        return false;
    }
    if depth > g.limit() {
        return true;
    }
    let mut goes_on = |t: Ty| is_endless(g, t, depth + 1, seen);
    match g.tys[t] {
        Tk::Array(of, _) | Tk::Slice(of) => goes_on(of),
        Tk::App(a, ..) if g.is_lang(a, La::MANUALLY) => false,
        // Behind the pointer of a box or a vector.
        Tk::App(a, s, _) if g.is_lang(a, La::PHANTOM) => goes_on(g.tylist.slice(s as usize, 1)[0]),
        _ => g.parts(t, |_| true).into_iter().any(|x| goes_on(x.2)),
    }
}

impl Fx<'_> {
    /// Fails if this body, whose `{` is at `body`, has a value whose drop has no end. Only if `occur`.
    #[cold]
    pub fn endless_drops(&mut self, body: u32) {
        let g = self.g;
        let mut wrong = self.endless_params();
        for (i, local) in self.b.locals.iter().enumerate() {
            let t = self.norm(local.ty, true);
            if t != Ty::NONE && !t.is_local() && self.nd(t) && is_endless(g, t, 0, &mut HashSet::new()) {
                wrong.push((self.name_of_local(i).unwrap_or(body), t));
            }
        }
        // A parameter may have no local, if nobody uses it. Nothing tells the place of a temporary: what has a name says it better.
        wrong.sort_by_key(|x| (x.0 == body, x.0));
        if let Some((at, t)) = wrong.first() {
            CompileError::new(*at, format!("overflow while adding drop-check rules for `{}`", self.tn(*t)))
                .with_code(320)
                .raise();
        }
    }
    /// The parameters of this fn that are such values: where each is, and its type.
    fn endless_params(&mut self) -> Vec<(u32, Ty)> {
        let g = self.g;
        let Some(fun) = self.cur.map(|f| &g.fns[f]) else {
            return vec![];
        };
        let (mut at, mut found) = (fun.sig + 1, vec![]);
        if g.tok(fun.sig).kind() != k::LP {
            return found;
        }
        let end = fun.sig + g.tok(fun.sig).payload();
        for t in g.tylist.slice(fun.params as usize, fun.nparams as usize) {
            at = g.present(at, end, |q| g.skip_field(q, end));
            if self.nd(*t) && is_endless(g, *t, 0, &mut HashSet::new()) {
                found.push((at, *t));
            }
            at = g.skip_field(at, end);
        }
        found
    }
}
