//! `const { .. }` in a body: read with it, since their types are inferred together, but into a `Body` of its own, which
//! the evaluator runs.
use super::*;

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
    /// A constant without a name, at `tok`. It gets its value in `finish_consts`.
    fn new_unnamed(&self, tok: u32, is_promoted: bool, np: u32) -> ConstId {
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
            np,
            b0: BoundId::default(),
            nb: 0,
            vis: Told::new(ModId::TOP),
            tls: false,
        })
    }
    /// A promoted constant of type `ty` with the instructions that `write` makes, within an item with `np` parameters;
    /// and the arguments that it has here. As those that are read here it gets its value in `finish_consts`: if the
    /// body is given to the other reader after all, nothing that the value names must have been asked for.
    pub(super) fn const_of_lowered(&mut self, np: u32, ty: Ty, write: impl FnOnce(&mut Body)) -> (ConstId, Ty) {
        let tok = self.p;
        let c = self.new_unnamed(tok, true, np);
        let mut body = self.pool.pop().unwrap_or_default();
        body.clear();
        body.lib = self.b.lib;
        write(&mut body);
        self.iconsts.push(IConst { c, ty, tok, body, off: false, cmut: false });
        let args: Vec<Ty> = (0..np).map(Ty::param).collect();
        (c, self.intern_tuple(&args))
    }
    /// An operator on numbers that are known overflows, in a constant.
    #[cold]
    #[inline(never)]
    pub(super) fn fails(&mut self, why: impl FnOnce(&Self) -> String) {
        if !self.prom {
            let m = why(self);
            self.err(m);
        }
        self.over = true;
    }
    /// Types are known now. Those outside of generic fns get their values, the others are kept for the instances.
    #[cold]
    #[inline(never)]
    pub(super) fn finish_consts(&mut self) {
        let g = self.g;
        for mut c in std::mem::take(&mut self.iconsts) {
            let ty = self.norm(c.ty, true);
            if ty.is_local() {
                fail(c.tok, "type annotations needed");
            }
            std::mem::swap(&mut self.b, &mut c.body);
            self.b.ltres = std::mem::take(&mut c.body.ltres);
            self.p = c.tok;
            self.unsolved();
            self.settle_calls();
            let k = &g.consts[c.c];
            k.ty.set(ty);
            if k.np != 0 {
                self.b.settle(g);
            }
            c.body.ltres = std::mem::take(&mut self.b.ltres);
            if k.np != 0 {
                g.kbodies.row(c.c).set(self.b.keep(g));
            }
            std::mem::swap(&mut self.b, &mut c.body);
            if k.np == 0 && !c.off {
                c.body.ltres.clone_from(&self.b.ltres);
                crate::ceval::settle_value(g, c.c, &mut c.body, c.cmut, self.opqs);
            }
            k.state.set(ValueIs::Known);
            self.pool.push(c.body);
        }
        crate::ceval::later(g);
    }
}
