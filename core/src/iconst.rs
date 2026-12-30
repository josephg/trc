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
}
