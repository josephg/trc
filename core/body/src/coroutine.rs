//! Coroutines: what can rest and be called again. An `async` block is read like a closure without parameters; what it
//! gives at each call, as `Poll::Pending`, is written here, so nobody behind has to know one kind from the other.

use crate::check::{Check, Want};
use crate::code::*;
use crate::door::Door;
use crate::emit::*;
use crate::items::Qualities;
use crate::pat::{PatId, PatOf};
use crate::problem::Wrong;
use crate::solve::{ClosureSig, Tri};
use crate::types::{ClosureItem, IntTy, Ty};

use derust_traits::items::CoroutineKind;
use derust_traits::solve::Own;
use derust_traits::term::Kind as TermKind;

/// What is known of the coroutine that is read now.
#[derive(Clone, Copy)]
pub struct Resting {
    kind: CoroutineKind,
    /// What it gives at each call: `Poll<T>` and the like.
    gives: Ty,
    /// The variable with what the last call has brought.
    brought: Option<LocalId>,
}

/// `Poll::Ready` and `Poll::Pending`.
const READY: u32 = 0;
const PENDING: u32 = 1;

impl<W: Door> Check<'_, '_, W> {
    /// The instruction that makes an `async` block, before its text is read. `at`: its token. `returns`: the type of
    /// its value.
    pub fn reserve_async(&mut self, at: u32, returns: Ty) -> (ClosureId, Val) {
        let id = self.next_closure();
        let (kind, unit) = (CoroutineKind::Async, self.sol.ty.plain.unit);
        let item = self.sol.door.new_coroutine(derust_traits::items::Coroutine {
            kind,
            is_movable: false,
            hidden: Vec::new(),
        });
        self.sol.ty.a.own.push(Own::Coroutine(item));
        let lang = self.sol.lang;
        let context = self.lang_type(lang.context, &[]);
        let context = self.sol.ty.make_ref(true, context);
        let gives = self.lang_type(lang.poll, &[returns]);
        let holds_var = self.sol.ty.var();
        let mut args = self.args_around();
        args.extend([unit, unit, unit, returns, holds_var]);
        let ty = self.sol.ty.mk(TermKind::Coroutine(item), &args);
        let params = self.sol.ty.make_tuple(&[context]);
        self.sol.s.closures.push(ClosureSig {
            item: ClosureItem(item.0),
            ty,
            kind_var: unit,
            sig_var: unit,
            holds_var,
            params,
            ret: gives,
            // Whatever it has taken goes with it.
            kind: Some(ClosureKind::FnOnce),
            mentions: true,
            tok: self.place_of(at),
            has: Qualities::default(),
        });
        self.s.done.push(None);
        let inst = self.emit_closure(ty, id);
        self.event(What::Capture(id));
        (id, self.value(ty, inst))
    }
    /// A type of core with these arguments behind its lifetimes.
    fn lang_type(&mut self, adt: crate::items::AdtId, types: &[Ty]) -> Ty {
        let lives = self.sol.adt(adt).generics.kinds.len() - types.len();
        let mut args = vec![self.sol.ty.plain.erased; lives];
        args.extend_from_slice(types);
        self.sol.ty.mk(TermKind::Adt(adt), &args)
    }

    /// Its text begins. Gives what is wanted of its value.
    pub fn begin_async(&mut self, id: ClosureId, first: u32, takes: Takes, returns: Ty) -> Want {
        let sig = &self.sol.s.closures[id.index()];
        let (params, gives) = (sig.params, sig.ret);
        let kind = CoroutineKind::Async;
        self.begin_own(id, first, takes);
        let context = match self.sol.ty.kind(params) {
            crate::types::TyKind::Tuple(tys) => self.sol.ty.item(tys, 0),
            _ => unreachable!("made with it"),
        };
        let brought = self.new_local(context, None);
        self.begin_life(brought, None);
        self.s.f.code.params = 1;
        self.s.f.code.coroutine = Some(Coroutine { kind, is_movable: false });
        self.s.f.resting = Some(Resting { kind, gives, brought: Some(brought) });
        self.begin_value(returns)
    }

    /// Moves a parameter of the fn or closure around into the coroutine that is all of it, to `local`.
    pub fn take_param(&mut self, outer: LocalId, local: LocalId) {
        self.s.f.params.push(outer);
        let ty = self.s.out.locals[outer.index()].ty;
        let val = self.local_val(outer);
        let op = self.use_val(val);
        self.begin_life(local, None);
        let place = self.place_id(Pl::of(local));
        self.emit_store(ty, place, op);
        if self.sol.drops(ty) != Tri::No {
            self.schedule(local, true, None)
        }
    }
    /// The same for the parameters of an `async` closure, the first of which is `outer`, with their patterns.
    pub fn take_closure_params(&mut self, outer: LocalId, pats: &[PatId]) {
        for (n, &pat) in pats.iter().enumerate() {
            let outer = LocalId::new(outer.index() + n);
            let ty = self.s.out.locals[outer.index()].ty;
            if let Some(local) = self.plain_param(pat, ty) {
                self.take_param(outer, local);
                continue;
            }
            let local = self.new_local(ty, None);
            self.take_param(outer, local);
            let val = self.val(ty, Is::Place(Pl::of(local)));
            self.bind_sure(pat, val, PatOf::Other);
        }
    }

    /// What the last call gives, of the value of the whole.
    pub fn completed(&mut self, op: Operand) -> Operand {
        let Some(Resting { kind, gives, .. }) = self.s.f.resting else {
            return op;
        };
        debug_assert_eq!(kind, CoroutineKind::Async, "no other is read yet");
        let list = self.list(&[op]);
        self.emit_make(gives, READY, list, 1)
    }

    /// Gives `op`, rests, and goes on at `to`.
    fn rest(&mut self, op: Operand, to: LabelId, takes: Option<LocalId>) {
        if !self.s.f.live {
            return;
        }
        let takes = takes.map(|local| self.place_id(Pl::of(local)));
        let unit = self.sol.ty.plain.unit;
        let rests = &mut self.s.f.code.rests;
        rests.push(Rest { to, takes, drops: None });
        let b = rests.len() as u32 - 1;
        self.emit(Inst { a: op.bits(), b, ..Inst::of(Op::Yield, unit) });
        self.goes_to(to);
        self.s.f.live = false;
    }

    /// `val.await`: `match IntoFuture::into_future(val) { mut future => loop { match Future::poll(Pin::new(&mut future),
    /// context) { Ready(value) => break value, Pending => yield } } }`.
    pub fn await_(&mut self, val: Val, at: u32) -> Val {
        let Some(Resting { kind: CoroutineKind::Async, gives, brought: Some(brought) }) = self.s.f.resting else {
            self.error(Wrong::AwaitOutsideAsync, at);
            return self.error_val();
        };
        let lang = self.sol.lang;
        let of = self.sol.ty.make_list(&[val.ty]);
        let future = self.sol.trait_assoc(lang.into_future, 1);
        let future = self.sol.norm(future, of);
        let output = self.sol.trait_assoc(lang.future, 0);
        let of = self.sol.ty.make_list(&[future]);
        let output = self.sol.norm(output, of);
        self.flush();
        self.hold(val);
        let made = self.call_lang(lang.into_future, 0, &[val.ty], 1, future);
        let mut values = self.merge(output);
        self.open_scope();
        let temp = self.place(made, None);

        let poll = self.loop_head();
        let temp = self.val(future, Is::Place(temp));
        let lent = self.borrow(temp, Borrow::Mut, None);
        self.hold(lent);
        let pin = self.lang_type(lang.pin, &[lent.ty]);
        let pin = self.make(pin, 0, 1);
        self.hold(pin);
        let context = self.local_val(brought);
        let context_ty = context.ty;
        let context = self.deref(context, Fact::None, None).expect("it is a reference");
        let context = self.borrow(context, Borrow::Mut, None);
        debug_assert_eq!(context.ty, context_ty);
        self.hold(context);
        let polled = self.lang_type(lang.poll, &[output]);
        let answer = self.call_lang(lang.future, 0, &[future], 2, polled);
        // Nothing drops it: its value goes on, or it has none.
        let op = self.use_val(answer);
        let local = self.new_local(polled, None);
        self.begin_life(local, None);
        let place = self.place_id(Pl::of(local));
        self.emit_store(polled, place, op);
        let variant = self.emit_variant(place);
        let ready = self.sol.ty.int(IntTy::U32);
        let ready = self.constant(ready, Const::Int(READY.into()));
        let is_ready = self.emit_bin(BinOp::Eq, self.sol.ty.plain.bool, variant, ready);
        let pending = self.label();
        self.unless(is_ready, pending);
        let value = self.project(Pl::of(local), Proj::Field { variant: READY, field: 0 });
        let value = self.val(output, Is::Place(value));
        self.merge_value(&mut values, value);
        self.goto(values.end);

        self.put(pending);
        let op = self.constant(gives, Const::Tree { variant: PENDING, parts: Vec::new() });
        self.rest(op, poll, Some(brought));
        self.close_scope();
        self.merge_done(values)
    }
}
