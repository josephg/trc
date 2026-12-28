//! TRIAL 0h: a `Target` that tells how long its answers take: terms, types, fields and variants, fns, all else.
use derust_lower::ir::Ty;
use derust_lower::*;
use derust_run_world::body::code::{ClosureId, Code};
use derust_run_world::body::items::{ConstId, FnId};
use derust_run_world::body::token::Symbol;
use derust_run_world::body::types::Ty as Term;
use derust_run_world::solver::items::ParamKind;
use std::time::Instant;

pub struct Timed<'t, T> {
    pub target: T,
    /// How many, and ns.
    pub tally: &'t mut [(u64, u64); 5],
}
impl<T> Timed<'_, T> {
    fn timed<X>(&mut self, kind: usize, ask: impl FnOnce(&mut T) -> X) -> X {
        let start = Instant::now();
        let answer = ask(&mut self.target);
        let took = start.elapsed().as_nanos() as u64;
        self.tally[kind].0 += 1;
        // Less than what the clock itself takes.
        self.tally[kind].1 += took.saturating_sub(20);
        answer
    }
}
impl<T: Target> Target for Timed<'_, T> {
    type Shape = T::Shape;
    fn known(&self) -> Known {
        self.target.known()
    }
    fn ty(&mut self, term: Term, params: &[ParamKind]) -> Result<Option<Ty>, Refused> {
        self.timed(0, |t| t.ty(term, params))
    }
    fn row(&mut self, ty: Ty) -> Result<Row, Refused> {
        self.timed(1, |t| t.row(ty))
    }
    fn inner(&mut self, ty: Ty) -> Result<Ty, Refused> {
        self.timed(1, |t| t.inner(ty))
    }
    fn fields(&mut self, ty: Ty, variant: u32, out: &mut Vec<Field>) -> Result<(), Refused> {
        self.timed(2, |t| t.fields(ty, variant, out))
    }
    fn variants(&mut self, ty: Ty) -> Result<Vec<Variant>, Refused> {
        self.timed(2, |t| t.variants(ty))
    }
    fn callee(&mut self, id: FnId) -> Result<Callee, Refused> {
        self.timed(3, |t| t.callee(id))
    }
    fn call_by(&mut self, method: FnId) -> CallBy {
        self.timed(4, |t| t.call_by(method))
    }
    fn is_mut(&mut self, pointer: Ty) -> bool {
        self.timed(4, |t| t.is_mut(pointer))
    }
    fn fn_named(&mut self, ty: Ty) -> Result<(Callee, Vec<Ty>), Refused> {
        self.timed(4, |t| t.fn_named(ty))
    }
    fn constant(&mut self, id: ConstId, args: &[Ty], ty: Ty) -> Result<Constants, Refused> {
        self.timed(4, |t| t.constant(id, args, ty))
    }
    fn evaluate(&mut self, ty: Ty, body: &mut ir::Body<T::Shape>) -> Result<Constants, Refused> {
        self.timed(4, |t| t.evaluate(ty, body))
    }
    fn float(&mut self, text: Symbol, ty: Ty) -> Result<i64, Refused> {
        self.timed(4, |t| t.float(text, ty))
    }
    fn text(&mut self, text: Symbol) -> Result<(u32, Option<u32>), Refused> {
        self.timed(4, |t| t.text(text))
    }
    fn object(&mut self, ty: Ty, bytes: Vec<u8>, addresses: Vec<(u32, u32)>) -> u32 {
        self.timed(4, |t| t.object(ty, bytes, addresses))
    }
    fn size(&mut self, ty: Ty) -> u32 {
        self.timed(4, |t| t.size(ty))
    }
    fn array(&mut self, of: Ty, count: u32) -> Ty {
        self.timed(4, |t| t.array(of, count))
    }
    fn tuple(&mut self, of: &[Ty]) -> Ty {
        self.timed(4, |t| t.tuple(of))
    }
    fn format(&mut self, text: Symbol, args: &[Ty]) -> Result<(u32, Result<Vec<FormatArg>, u32>), Refused> {
        self.timed(4, |t| t.format(text, args))
    }
    fn format_args(&mut self, count: u32) -> Ty {
        self.timed(4, |t| t.format_args(count))
    }
    fn closures(&mut self, code: &Code, params: &[ParamKind]) -> Result<(), Refused> {
        self.timed(4, |t| t.closures(code, params))
    }
    fn closure(&mut self, id: ClosureId) -> Ty {
        self.timed(4, |t| t.closure(id))
    }
}
