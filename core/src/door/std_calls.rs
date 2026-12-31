//! Calls of fns of the library that rustc knows something about: orderings that an atomic operation can't have, null
//! where a pointer has to lead somewhere, and `drop` of what is not dropped by that.
use super::*;
use crate::fx::denied::found;
use crate::lex::Token as _;
use crate::lint::l;
use derust_body::code::{Callee, Code, Const, Inst, Op, Operand, View};
use derust_traits::known::Verdict;
use derust_traits::term::Settled;

/// What there is to know of a fn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Known {
    Load,
    Store,
    Fence,
    /// The ordering for the case that nothing was exchanged stands at this place.
    Exchange(usize),
    Drop,
    Forget,
    DropInPlace,
    Discriminant,
    /// Its first arguments, so many, may not be null.
    Pointers(usize),
    /// `null()`
    Null,
}

/// The bounds in a body, and the numbers of its parameters.
pub struct Place<'a> {
    pub env: ids::EnvId,
    /// Leads from the tokens that code has to the text.
    pub place: &'a dyn Fn(u32) -> u32,
}

impl G {
    pub fn look_at_std_calls(&self, code: &Code, here: &Place) {
        let known = |callee: &Callee| match callee {
            Callee::Fn { id, .. } => match self.fn_row(*id) {
                FnRow::Fn(f) if f < self.base.fns => self.known_fn(f),
                _ => None,
            },
            _ => None,
        };
        if !code.callees.iter().any(|callee| known(callee).is_some()) {
            return;
        }
        for f in &code.fns {
            for (inst, at) in f.insts.iter().zip(&f.at).filter(|(inst, _)| inst.op == Op::Call) {
                let callee = &code.callees[inst.b as usize];
                if let (Some(is), Callee::Fn { id, args, .. }) = (known(callee), callee) {
                    // These are free fns, whose lifetimes come first.
                    let types = code.types(*args);
                    let is_lifetime = |term: &Settled| self.terms.kind(term.term()).is_lifetime();
                    let first = types.iter().take_while(|term| is_lifetime(term)).count();
                    let call = Call { code, insts: &f.insts, inst, types: &types[first..], at: (here.place)(*at) };
                    self.look_at_call(is, *id, &call, here, &known)
                }
            }
        }
    }
    fn look_at_call(
        &self,
        is: Known,
        id: ids::FnId,
        call: &Call,
        here: &Place,
        known: &dyn Fn(&Callee) -> Option<Known>,
    ) {
        let name = || match self.fn_row(id) {
            FnRow::Fn(f) => self.name(self.fns[f].name).to_string(),
            FnRow::Constructor(..) => String::new(),
        };
        let at = call.at;
        let order = |msg: String| found(self, at, l::invalid_atomic_ordering, msg);
        let w = &self.terms;
        match is {
            Known::Load if matches!(self.ordering(call, 1), Some("Release" | "AcqRel")) => {
                order("atomic loads cannot have `Release` or `AcqRel` ordering".into())
            }
            Known::Store if matches!(self.ordering(call, 2), Some("Acquire" | "AcqRel")) => {
                order("atomic stores cannot have `Acquire` or `AcqRel` ordering".into())
            }
            Known::Fence if self.ordering(call, 0) == Some("Relaxed") => {
                order("memory fences cannot have `Relaxed` ordering".into())
            }
            Known::Exchange(n) if matches!(self.ordering(call, n), Some("Release" | "AcqRel")) => {
                let name = name();
                order(format!(
                    "`{name}`'s failure ordering may not be `Release` or `AcqRel`, since a failed `{name}` does not \
                     result in a write"
                ))
            }
            Known::Drop | Known::Forget => {
                let [ty] = *call.types else { return };
                let (path, refs, copies) = if is == Known::Drop {
                    ("std::mem::drop", l::dropping_references, l::dropping_copy_types)
                } else {
                    ("std::mem::forget", l::forgetting_references, l::forgetting_copy_types)
                };
                if self.is_arm_alone(at) {
                    return;
                }
                if matches!(w.kind(ty.term()), Kind::Ref(_)) {
                    let msg = format!("calls to `{path}` with a reference instead of an owned value does nothing");
                    found(self, at, refs, msg)
                } else if is == Known::Drop && self.is_manually_drop(ty.term()) {
                    let msg = "calls to `std::mem::drop` with `std::mem::ManuallyDrop` instead of the inner value \
                        does nothing";
                    found(self, at, l::undropped_manually_drops, msg)
                } else if self.is_copy_term(ty.term(), here.env) {
                    let msg = format!("calls to `{path}` with a value that implements `Copy` does nothing");
                    found(self, at, copies, msg)
                }
            }
            Known::DropInPlace if call.types.first().is_some_and(|ty| self.is_manually_drop(ty.term())) => {
                let msg = "calls to `drop_in_place` with a pointer to a `std::mem::ManuallyDrop` instead of the inner \
                           value does nothing";
                found(self, at, l::undropped_manually_drops, msg)
            }
            Known::Discriminant => {
                let [ty] = *call.types else { return };
                let is_open = matches!(w.kind(ty.term()), Kind::Param(_) | Kind::Assoc(_) | Kind::Opaque(_));
                let is_enum = matches!(w.kind(ty.term()), Kind::Adt(id) if self.adts[AdtId::at(id.0)].is_enum());
                if !is_open && !is_enum {
                    let msg = "the return value of `mem::discriminant` is unspecified when called with a non-enum type";
                    found(self, at, l::enum_intrinsics_non_enums, msg)
                }
            }
            Known::Pointers(count) => {
                let is_null = |n: usize| call.arg(n).is_some_and(|arg| call.is_null(arg, known));
                // Of what has no size nothing is read.
                let is_nothing = call.types.first().is_some_and(|ty| self.takes_no_room(ty.term()));
                if !is_nothing && (0..count).any(is_null) {
                    let msg = "calling this function with a null pointer is undefined behavior, even if the result of \
                               the function is unused";
                    found(self, at, l::invalid_null_arguments, msg)
                }
            }
            _ => {}
        }
    }
    /// `let _ = lock.lock();` lets go of the lock at once.
    pub fn look_at_let_nothing(&self, ty: Term, at: u32) {
        let w = &self.terms;
        let mut held = None;
        if ty.is_local() {
            return;
        }
        Terms::new(w).visit(ty, &mut |part| {
            if let Kind::Adt(id) = w.kind(part) {
                let a = AdtId::at(id.0);
                held = held.or(match self.name(self.adts[a].name) {
                    _ if a >= self.base.adts => None,
                    "MutexGuard" | "RwLockReadGuard" | "RwLockWriteGuard" => {
                        Some((l::let_underscore_lock, "a synchronization lock"))
                    }
                    "DropGuard" if part == ty => Some((l::let_underscore_drop_guard, "a `DropGuard`")),
                    _ => None,
                });
            }
            held.is_none()
        });
        if let Some((lint, what)) = held {
            found(self, at, lint, format!("non-binding let on {what}"))
        }
    }
    /// `0 => drop(x),` is how one says that an arm does nothing with its value.
    fn is_arm_alone(&self, at: u32) -> bool {
        let mut first = at;
        while matches!(self.tok(first - 1).kind(), k::PATH | k::IDENT) {
            first -= 1
        }
        self.tok(first - 1) == k::FATARROW
    }
    fn is_manually_drop(&self, ty: Term) -> bool {
        !ty.is_local()
            && matches!(self.terms.kind(ty), Kind::Adt(id) if self.is_lang(AdtId::at(id.0), La::MANUALLY))
    }
    fn is_copy_term(&self, ty: Term, env: ids::EnvId) -> bool {
        let goal = self.terms.make(Kind::Trait(ids::TraitId(COPY.bits())), &[ty]);
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        asker.try_all(vec![Pending::new(goal, env)]).verdict == Verdict::Yes
    }
    /// The name of the ordering that is given as argument `n`, if that is known.
    fn ordering(&self, call: &Call, n: usize) -> Option<&str> {
        let View::Const(c) = call.arg(n)?.view() else {
            return None;
        };
        let (ty, Const::Tree { variant, .. }) = &call.code.consts[c.index()] else {
            return None;
        };
        let Kind::Adt(id) = self.terms.kind(ty.term()) else {
            return None;
        };
        let a = &self.adts[AdtId::at(id.0)];
        a.is_enum().then(|| self.name(self.variants[a.variants.nth(*variant)].name))
    }
    /// Is it known that values of this type have no bytes?
    pub fn takes_no_room(&self, ty: Term) -> bool {
        let ty = crate::door::erased::Eraser::new(self).of(ty, &mut |ty| ty);
        ty.is_ok_and(|ty| self.plain(ty) && self.layout(ty).size == 0)
    }
    /// `null` or `null_mut`
    pub fn gives_null(&self, by: ids::FnId) -> bool {
        matches!(self.fn_row(by), FnRow::Fn(f) if f < self.base.fns && self.known_fn(f) == Some(Known::Null))
    }
    fn known_fn(&self, f: FnId) -> Option<Known> {
        *self.answers().std_fns.get(f.bits(), || {
            let fun = &self.fns[f];
            let is_atomic = || self.adt(fun.self_ty).is_some_and(|a| self.name(a.name).starts_with("Atomic"));
            match self.name(fun.name) {
                "load" if fun.has_self && is_atomic() => return Some(Known::Load),
                "store" if fun.has_self && is_atomic() => return Some(Known::Store),
                "compare_exchange" | "compare_exchange_weak" if fun.has_self && is_atomic() => {
                    return Some(Known::Exchange(4));
                }
                "fetch_update" | "try_update" if fun.has_self && is_atomic() => return Some(Known::Exchange(2)),
                "update" if fun.has_self && is_atomic() => return Some(Known::Exchange(2)),
                _ => {}
            }
            let attribute = crate::stability::fn_attr(self, f, "rustc_diagnostic_item")?;
            let token = (attribute.0..attribute.1).find(|q| self.tok(*q).kind() == k::STR)?;
            let item = crate::lex::str_bytes(self.lit(self.tok(token).payload()), 0);
            Some(match &item[..] {
                b"fence" | b"compiler_fence" => Known::Fence,
                b"mem_drop" => Known::Drop,
                b"mem_forget" => Known::Forget,
                b"ptr_drop_in_place" => Known::DropInPlace,
                b"mem_discriminant" => Known::Discriminant,
                b"ptr_null" | b"ptr_null_mut" => Known::Null,
                b"ptr_copy" | b"ptr_copy_nonoverlapping" | b"ptr_swap" | b"ptr_swap_nonoverlapping" => Known::Pointers(2),
                b"ptr_read" | b"ptr_read_unaligned" | b"ptr_read_volatile" | b"ptr_replace" | b"ptr_write"
                | b"ptr_write_volatile" | b"ptr_write_unaligned" | b"ptr_write_bytes" | b"slice_from_raw_parts"
                | b"slice_from_raw_parts_mut" => Known::Pointers(1),
                _ => return None,
            })
        })
    }
}

struct Call<'a> {
    code: &'a Code,
    insts: &'a [Inst],
    inst: &'a Inst,
    types: &'a [Settled],
    at: u32,
}
impl Call<'_> {
    fn arg(&self, n: usize) -> Option<Operand> {
        let args = &self.code.lists[self.inst.a as usize..][..self.inst.n.into()];
        args.get(n).copied()
    }
    fn is_null(&self, arg: Operand, known: &dyn Fn(&Callee) -> Option<Known>) -> bool {
        match arg.view() {
            View::Value(id) => {
                let inst = &self.insts[id.index()];
                match inst.op {
                    Op::Call => known(&self.code.callees[inst.b as usize]) == Some(Known::Null),
                    Op::Cast | Op::Coerce => self.is_null(Operand::of_bits(inst.a), known),
                    _ => false,
                }
            }
            View::Const(c) => self.is_zero(c),
            _ => false,
        }
    }
    fn is_zero(&self, c: derust_body::code::ConstIx) -> bool {
        match &self.code.consts[c.index()].1 {
            Const::Int(n) => *n == 0,
            Const::Cast(of) => self.is_zero(*of),
            _ => false,
        }
    }
}
