//! TRIAL: which of today's rows the items are that a finished body names: those with the same numbers, see today.rs.
use super::slice_types::Items;
use super::*;
use derust_run_world::body::items as li;
use derust_run_world::solver::ids;
use std::collections::HashMap;

pub type Res<T> = super::slice_types::Res<T>;

/// Whether bodies go the new way: `DERUST_CORE=1`.
pub fn is_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("DERUST_CORE").is_some())
}
/// What the translation asks of the compiler while it is in one body.
pub struct Here<'a, 'g> {
    pub fx: &'a mut Fx<'g>,
    /// The closures of the body.
    pub clos: &'a HashMap<ids::ClosureId, Ty>,
}
impl Here<'_, '_> {
    pub fn fn_row(&mut self, id: ids::FnId) -> Res<FnId> {
        let g = self.fx.g;
        Ok(match g.today().constructor(g, id) {
            Some(x) => g.ctor_fn(x),
            None => FnId::at(id.0),
        })
    }
    pub fn const_row(&mut self, id: ids::ConstId) -> Res<ConstId> {
        Ok(ConstId::at(id.0))
    }
}
impl Items for Here<'_, '_> {
    fn g(&self) -> &G {
        self.fx.g
    }
    fn adt(&mut self, id: ids::AdtId) -> Res<AdtId> {
        Ok(AdtId::at(id.0))
    }
    fn func(&mut self, id: ids::FnId, args: Vec<Ty>) -> Res<(FnId, Vec<Ty>)> {
        let f = self.fn_row(id)?;
        Ok((f, args))
    }
    fn closure(&mut self, id: ids::ClosureId) -> Res<Ty> {
        self.clos.get(&id).copied().ok_or_else(|| "a closure that no instruction makes".into())
    }
    fn assoc(&mut self, id: ids::AssocId, args: &[Ty]) -> Res<Ty> {
        let g = self.fx.g;
        let it = ATyId::at(id.0);
        let n = g.traits[g.trait_of(it)].np as usize;
        let (of, own) = args.split_at(n);
        let mut of = if n == 1 { of[0] } else { g.intern_tuple(of) };
        if g.atys[it].np != 0 {
            of = g.intern_tuple(&[of, g.intern_tuple(own)]);
        }
        let ty = g.intern(Tk::Proj(it, of));
        let ty = self.fx.nz(ty);
        if ty.is_local() { Err("an associated type that stays open".into()) } else { Ok(ty) }
    }
    fn opaque(&mut self, id: ids::OpaqueId, args: &[Ty]) -> Res<Ty> {
        // What it is, is known when the fn that defines it is read: until then this body is like a generic one.
        (self.fx.opqs, self.fx.gener) = (true, true);
        let args = super::slice_types::tuple(self.fx.g, args);
        Ok(self.fx.g.intern(Tk::Proj(ATyId::at(id.0), args)))
    }
    fn dyn_(&mut self, term: derust_run_world::solver::term::Term) -> Res<Ty> {
        self.fx.g.today().dyn_type(term).ok_or_else(|| "dyn: a type that no declaration has".into())
    }
}
impl<'g> Fx<'g> {
    /// The body of fn `f` for the reader, with what this one has found out before.
    pub(super) fn s_body_of(&mut self, f: FnId, ptys: &[Ty]) -> Res<li::BodyId> {
        let g = self.g;
        let fun = &g.fns[f];
        if fun.opaques.is_some() {
            return Err("impl Trait in its result".into());
        }
        if fun.asyn {
            return Err("async fn".into());
        }
        if fun.cabi || fun.vari {
            return Err("a C fn".into());
        }
        let names: Vec<(u32, u32, Option<Ty>)> =
            self.psc.iter().map(|x| (x.0, x.1.param_number(), (x.2 != cgen::NO_CONST).then_some(x.2))).collect();
        let env: Vec<Bound> = self.env.iter().copied().filter(|b| !b.args.is_local()).collect();
        g.enter_body(f, &names, &env, ptys, self.ret, self.self_ty).ok_or_else(|| "its text is not found".into())
    }
}
