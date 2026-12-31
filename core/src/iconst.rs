//! `const { .. }` in a body: read with it, since their types are inferred together, but into a `Body` of its own, which
//! the evaluator runs.
use super::*;
use crate::door::params::{lifetimes_among, own_params};
use derust_traits::items::ParamKind;

pub struct IConst {
    pub c: ConstId,
    pub ty: Ty,
    pub tok: u32,
    pub body: Body,
    /// Nothing gets there: it need not have a value.
    pub off: bool,
    /// See `Fx::cmut`.
    pub cmut: bool,
}

impl Fx<'_> {
    /// Types are known now. Those outside of generic fns get their values, the others are kept for the instances.
    #[cold]
    #[inline(never)]
    pub(super) fn finish_consts(&mut self) {
        let g = self.g;
        for mut c in std::mem::take(&mut self.iconsts) {
            std::mem::swap(&mut self.b, &mut c.body);
            self.b.ltres = std::mem::take(&mut c.body.ltres);
            self.p = c.tok;
            let k = &g.consts[c.c];
            k.ty.set(c.ty);
            if k.is_generic() {
                self.b.settle(g);
            }
            c.body.ltres = std::mem::take(&mut self.b.ltres);
            if k.is_generic() {
                g.kbodies.row(c.c).set(self.b.keep(g));
            }
            std::mem::swap(&mut self.b, &mut c.body);
            if !k.is_generic() && !c.off {
                c.body.ltres.clone_from(&self.b.ltres);
                crate::ceval::settle_value(g, c.c, &mut c.body, c.cmut, self.opqs);
            }
            k.state.set(ValueIs::Known);
            self.pool.push(c.body);
        }
        crate::ceval::later(g);
    }
    /// A constant without a name, at `tok`. It gets its value in `finish_consts`.
    fn new_unnamed(&self, tok: u32, is_promoted: bool, params: &[ParamKind]) -> ConstId {
        self.g.new_const(Konst {
            name: if is_promoted { s::REF } else { s::UNDERSCORE },
            module: self.module,
            self_ty: Ty::NONE,
            tok,
            ty: Told::new(Ty::NONE),
            state: Told::new(ValueIs::Evaluating),
            kind: ConstKind::Const,
            unsaf: false,
            val: Told::new(0),
            obj: Told::new(0),
            scalar: Told::new(false),
            over: Told::new(false),
            holds: Told::new(Holds::NOTHING),
            import: ExternalBits::NONE,
            igt: 0,
            home: HomeBits::OWN,
            np: params.len() as u32,
            nl: lifetimes_among(params),
            b0: BoundId::default(),
            nb: 0,
            vis: Told::new(ModId::TOP),
            imp: Maybe::NONE,
            tls: false,
        })
    }
    /// A promoted constant of type `ty` with the instructions that `write` makes, within an item with parameters of these kinds;
    /// and the arguments that it has here. As those that are read here it gets its value in `finish_consts`: if the
    /// body is given to the other reader after all, nothing that the value names must have been asked for.
    pub(super) fn const_of_lowered(&mut self, params: &[ParamKind], ty: Ty, write: impl FnOnce(&mut Body)) -> (ConstId, Ty) {
        let tok = self.p;
        let c = self.new_unnamed(tok, true, params);
        let mut body = self.pool.pop().unwrap_or_default();
        body.clear();
        body.lib = self.b.lib;
        write(&mut body);
        self.iconsts.push(IConst { c, ty, tok, body, off: false, cmut: false });
        let is_generic = params.iter().any(|kind| *kind != ParamKind::Lifetime);
        (c, if is_generic { self.g.intern_tuple(&own_params(params)) } else { t::UNIT })
    }
}
