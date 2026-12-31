//! What a body does that hardly anybody means: comparisons that always come out the same, a `*` of a null pointer, and
//! fns that cannot return without calling themselves. Seen in one pass over the code that core/body wrote.
//!
//! rustc: `rustc_lint::{types, builtin}` and `rustc_mir_build::lints`.
use super::std_calls::Place;
use super::*;
use crate::fx::denied::found;
use crate::lint::l;
use derust_traits::term::Settled;
use derust_body::code::{BinOp, Borrow, Callee, Code, Const, ConstIx, FnCode, Inst, Op, Operand, Proj, View};

impl G {
    /// `f`: whose body it is, if it is one of a fn.
    pub fn look_at_habits(&self, code: &Code, f: Option<FnId>, here: &Place) {
        for (n, own) in code.fns.iter().enumerate() {
            let mut nulls = vec![];
            for (inst, at) in own.insts.iter().zip(&own.at) {
                match inst.op {
                    Op::Bin if inst.n != <Inst>::BY_PATTERN => self.look_at_comparison(code, inst, (here.place)(*at)),
                    Op::Store if self.is_null(code, own, Operand::of_bits(inst.b)) => {
                        // Only where it is followed at once, as rustc has it.
                        let local = code.places[inst.a as usize].local;
                        if code.locals[local.index()].name.is_none() {
                            nulls.push(local)
                        }
                    }
                    _ => {}
                }
                if !nulls.is_empty() && self.reads_from(code, inst).is_some_and(|local| nulls.contains(&local)) {
                    found(self, (here.place)(*at), l::deref_nullptr, "dereferencing a null pointer")
                }
            }
            if let Some(f) = f.filter(|_| n == 0 && self.lint.wants(l::unconditional_recursion)) {
                self.look_at_recursion(code, own, f)
            }
        }
    }

    fn look_at_comparison(&self, code: &Code, inst: &Inst, at: u32) {
        use BinOp::{Eq, Ge, Gt, Le, Lt, Ne};
        let Some(op @ (Eq | Ne | Lt | Le | Gt | Ge)) = BinOp::of_byte(inst.flags) else { return };
        let known = |bits: u32| match Operand::of_bits(bits).view() {
            View::Const(at) => Some(at),
            _ => None,
        };
        let (at_left, at_right) = (known(inst.a), known(inst.b));
        if [at_left, at_right].into_iter().flatten().any(|of| self.is_nan(code, of)) {
            let msg = match op {
                Eq | Ne => "incorrect NaN comparison, NaN cannot be directly compared to itself",
                _ => "incorrect NaN comparison, NaN is not orderable",
            };
            return found(self, at, l::invalid_nan_comparisons, msg);
        }
        let (number, op) = match (at_left, at_right) {
            (None, Some(right)) => (right, op),
            // `5 < x` is `x > 5`.
            (Some(left), None) => {
                let turned = match op {
                    Lt => Gt,
                    Le => Ge,
                    Gt => Lt,
                    Ge => Le,
                    same => same,
                };
                (left, turned)
            }
            _ => return,
        };
        let (ty, Const::Int(n)) = &code.consts[number.index()] else { return };
        let Some((least, most)) = self.ends_of(ty.term()) else { return };
        let n = *n as i128;
        let may_differ = match op {
            Lt => n > least && n <= most,
            Le | Gt => n >= least && n < most,
            Ge => n > least && n <= most,
            _ => n >= least && n <= most,
        };
        if !may_differ {
            found(self, at, l::unused_comparisons, "comparison is useless due to type limits")
        }
    }
    /// The smallest and the largest number of an integer type, as far as an `i128` has them.
    fn ends_of(&self, ty: Term) -> Option<(i128, i128)> {
        let ty = crate::door::erased::Eraser::new(self).of(ty, &mut |ty| ty).ok()?;
        if !is_int(ty) {
            return None;
        }
        let bits = 8 * self.layout(ty).size;
        Some(match (is_signed(ty), bits) {
            (_, 128) => return None,
            (true, bits) => (-(1 << (bits - 1)), (1 << (bits - 1)) - 1),
            (false, bits) => (0, (1 << bits) - 1),
        })
    }
    /// `f32::NAN`
    fn is_nan(&self, code: &Code, at: ConstIx) -> bool {
        let Const::Item(id, _) = code.consts[at.index()].1 else { return false };
        let c = ConstId::at(id.0);
        c < self.base.consts && self.name(self.consts[c].name) == "NAN" && self.in_core(self.consts[c].module)
    }

    /// The variable with a pointer that this instruction follows first of all, if it reads or lends something there.
    fn reads_from(&self, code: &Code, inst: &Inst) -> Option<derust_body::code::LocalId> {
        let place = match inst.op {
            Op::Use => match Operand::of_bits(inst.a).view() {
                View::Copy(place) | View::Move(place) => place.index(),
                _ => return None,
            },
            Op::Borrow if !matches!(Borrow::of_byte(inst.flags), Some(Borrow::RawConst | Borrow::RawMut)) => inst.a as usize,
            Op::Store => inst.a as usize,
            _ => return None,
        };
        let place = code.places[place];
        let begins = place.len > 0 && code.projs[place.from as usize] == Proj::Deref;
        begins.then_some(place.local)
    }
    /// `null()`, or `0 as *const T`.
    fn is_null(&self, code: &Code, own: &FnCode, of: Operand) -> bool {
        let is_zero = |mut at: ConstIx| loop {
            match &code.consts[at.index()].1 {
                Const::Int(n) => return *n == 0,
                Const::Cast(of) => at = *of,
                _ => return false,
            }
        };
        match of.view() {
            View::Const(at) => is_zero(at) && matches!(self.terms.kind(code.consts[at.index()].0.term()), Kind::Pointer(_)),
            View::Value(id) if of != Operand::NOTHING => {
                let inst = &own.insts[id.index()];
                match inst.op {
                    Op::Call => self.gives_null(&code.callees[inst.b as usize]),
                    Op::Cast => match Operand::of_bits(inst.a).view() {
                        View::Const(at) => is_zero(at),
                        _ => self.is_null(code, own, Operand::of_bits(inst.a)),
                    },
                    Op::Coerce => self.is_null(code, own, Operand::of_bits(inst.a)),
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// Does every way through this body come to a call of `f`, which it is of? One that ends otherwise or goes round
    /// and round does not.
    fn look_at_recursion(&self, code: &Code, own: &FnCode, f: FnId) {
        let is_own = |inst: &Inst| inst.op == Op::Call && self.calls(&code.callees[inst.b as usize], code, f);
        if !own.order.is_empty() || !own.insts.iter().any(is_own) {
            return;
        }
        let mut seen = vec![false; own.insts.len()];
        let mut todo = vec![0];
        let place = |label: usize| own.labels[label].at as usize;
        while let Some(mut at) = todo.pop() {
            loop {
                let Some(inst) = own.insts.get(at) else { return };
                if std::mem::replace(&mut seen[at], true) {
                    break;
                }
                match inst.op {
                    Op::Return | Op::Yield => return,
                    Op::Jump => at = place(inst.a as usize),
                    Op::Exit => at = place(inst.b as usize),
                    Op::Unreachable => break,
                    _ if is_own(inst) => break,
                    Op::Unless => {
                        todo.push(place(inst.b as usize));
                        at += 1
                    }
                    Op::Switch => {
                        let cases = &code.cases[inst.b as usize..][..inst.n.into()];
                        todo.extend(cases.iter().map(|case| place(case.1.index())));
                        at += 1
                    }
                    _ => at += 1,
                }
            }
        }
        let head = crate::lint::head(self, self.fns[f].sig);
        found(self, head, l::unconditional_recursion, "function cannot return without recursing")
    }
    /// Does this call mean `f` itself?
    fn calls(&self, callee: &Callee, code: &Code, f: FnId) -> bool {
        let Callee::Fn { id, args, by } = callee else { return false };
        let numbers::FnRow::Fn(of) = self.fn_row(*id) else { return false };
        match self.fns[f].home.get() {
            // Of its trait: for the same types.
            Home::Trait(tr) => {
                let count = self.traits[tr].np as usize;
                let is_own = |(n, ty): (usize, &Settled)| self.terms.kind(ty.term()) == Kind::Param(n as u32);
                of == f && code.types(*args).iter().take(count).enumerate().all(is_own)
            }
            Home::Impl(im) => {
                let is_this = |by: &ids::ImplId| matches!(numbers::impl_row(*by), ImplRow::OfTrait(row) if row == im);
                of == f || by.as_ref().is_some_and(is_this) && self.fns[of].name == self.fns[f].name
            }
            Home::Own => of == f,
        }
    }
}
