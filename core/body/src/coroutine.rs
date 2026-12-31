//! Coroutines: what can rest and be called again. An `async` block is read like a closure without parameters; what it
//! gives at each call, as `Poll::Pending`, is written here, so nobody behind has to know one kind from the other.

use crate::check::{Check, Want};
use crate::code::open::{Const, Inst};
use crate::code::*;
use crate::door::Door;
use crate::emit::*;
use crate::items::Qualities;
use crate::pat::{PatId, PatOf};
use crate::problem::Wrong;
use crate::solve::{ClosureSig, OfAsync, Tri, Whole};
use crate::types::{ClosureItem, IntTy, Ty, TyKind};

use derust_traits::items::CoroutineKind;
use derust_traits::solve::Own;
use derust_traits::term::Kind as TermKind;

/// The types of what goes in and out of a coroutine.
#[derive(Clone, Copy)]
pub struct Ways {
    pub kind: CoroutineKind,
    pub is_movable: bool,
    pub resume: Ty,
    pub yields: Ty,
    pub returns: Ty,
}
/// What is known of the coroutine that is read now.
#[derive(Clone, Copy)]
pub struct Resting {
    ways: Ways,
    /// What it gives at each call: `Poll<T>` and the like.
    gives: Ty,
    /// The variable with what the last call has brought.
    brought: Option<LocalId>,
}

/// How the second form of an `async` closure differs from the first.
pub struct WholeForm {
    closure: ClosureId,
    block: ClosureId,
    /// What the coroutine takes.
    takes: Vec<Capture>,
    lends: bool,
}
impl FnCx {
    /// The same instructions once more.
    fn twin(&self) -> Box<FnCx> {
        Box::new(FnCx {
            id: self.id,
            parent: self.parent,
            code: self.code.clone(),
            labels: self.labels.clone(),
            events: self.events.clone(),
            moved: self.moved.clone(),
            outer_paths: self.outer_paths.clone(),
            telling: self.telling.twin(),
            ..FnCx::default()
        })
    }
    /// It makes another coroutine now, of this type.
    fn gives(&mut self, old: ClosureId, new: ClosureId, ty: Ty) {
        for inst in &mut self.code.insts {
            if inst.op == Op::Closure && inst.a == old.0 {
                (inst.a, inst.ty) = (new.0, ty)
            }
        }
        for event in &mut self.events {
            if let What::Capture(of) = event
                && *of == old
            {
                *of = new
            }
        }
        *self.code.signature.last_mut().expect("its result") = ty
    }
}

// The variants of `Poll`, `Option` and `CoroutineState`.
const READY: u32 = 0;
const PENDING: u32 = 1;
const NONE: u32 = 0;
const SOME: u32 = 1;
const YIELDED: u32 = 0;
const COMPLETE: u32 = 1;

impl<W: Door> Check<'_, '_, W> {
    /// What goes in and out of an `async` block whose value has this type.
    pub fn async_block(&mut self, returns: Ty) -> Ways {
        let unit = self.sol.ty.plain.unit;
        Ways {
            kind: CoroutineKind::Async,
            is_movable: false,
            resume: unit,
            yields: unit,
            returns,
        }
    }
    /// The same of a `gen` block that gives such values, or an `async gen` one.
    pub fn gen_block(&mut self, kind: CoroutineKind, yields: Ty) -> Ways {
        let unit = self.sol.ty.plain.unit;
        Ways {
            kind,
            is_movable: kind == CoroutineKind::Gen,
            resume: unit,
            yields,
            returns: unit,
        }
    }
    /// The type of what it takes with each call, if it takes anything.
    fn brought_type(&mut self, of: &Ways) -> Option<Ty> {
        match of.kind {
            CoroutineKind::Async | CoroutineKind::AsyncGen => {
                let context = self.lang_type(self.sol.lang.context, &[]);
                Some(self.sol.ty.make_ref(true, context))
            }
            CoroutineKind::Gen => None,
            CoroutineKind::Coroutine => Some(of.resume),
        }
    }
    /// The type of what each call gives.
    fn given_type(&mut self, of: &Ways) -> Ty {
        let lang = self.sol.lang;
        match of.kind {
            CoroutineKind::Async => self.lang_type(lang.poll, &[of.returns]),
            CoroutineKind::Gen => self.lang_type(lang.option, &[of.yields]),
            CoroutineKind::AsyncGen => {
                let next = self.lang_type(lang.option, &[of.yields]);
                self.lang_type(lang.poll, &[next])
            }
            CoroutineKind::Coroutine => self.lang_type(lang.coroutine_state, &[of.yields, of.returns]),
        }
    }
    /// The instruction that makes a coroutine, before its text is read. `at`: its token.
    pub fn reserve_coroutine(&mut self, at: u32, of: &Ways) -> (ClosureId, Val) {
        let id = self.next_closure();
        let unit = self.sol.ty.plain.unit;
        let holds_var = self.sol.ty.var();
        let (item, ty) = self.new_coroutine(of, holds_var);
        let brought = self.brought_type(of);
        let params = self.sol.ty.make_tuple(brought.as_slice());
        let ret = self.given_type(of);
        self.sol.s.closures.push(ClosureSig {
            item,
            ty,
            kind_var: unit,
            sig_var: unit,
            holds_var,
            params,
            ret,
            // Whatever it has taken goes with it.
            kind: Some(ClosureKind::FnOnce),
            mentions: true,
            tok: self.place_of(at),
            has: Qualities::default(),
            of_async: None,
        });
        self.s.done.push(None);
        let inst = self.emit_closure(ty, id);
        self.event(What::Capture(id));
        (id, self.value(ty, inst))
    }
    /// The type of a coroutine that is not there yet.
    fn new_coroutine(&mut self, of: &Ways, holds: Ty) -> (ClosureItem, Ty) {
        let item = self.sol.door.new_coroutine(derust_traits::items::Coroutine {
            kind: of.kind,
            is_movable: of.is_movable,
            hidden: Vec::new(),
        });
        self.sol.ty.a.own.push(Own::Coroutine(item));
        let unit = self.sol.ty.plain.unit;
        let mut args = self.args_around();
        args.extend([unit, of.resume, of.yields, of.returns, holds]);
        (ClosureItem(item.0), self.sol.ty.mk(TermKind::Coroutine(item), &args))
    }
    /// What an `async` closure is, before its text is read.
    pub fn of_async(&mut self) -> OfAsync {
        let (returns, kind, holds) = (self.sol.ty.var(), self.sol.ty.var(), self.sol.ty.var());
        let block = self.async_block(returns);
        let (gives, gives_type) = self.new_coroutine(&block, holds);
        let item = self.sol.door.closure_at(self.body, self.here()).unwrap_or(ClosureItem(0));
        OfAsync { returns, gives: None, whole: Whole { item, kind, gives, gives_type, holds } }
    }
    /// The type of the value of an `async` closure, for which `written` stands behind its `->`.
    pub fn returns_of_async(&mut self, id: ClosureId, written: Option<Ty>) -> Ty {
        let returns = self.sol.s.closures[id.index()].of_async.expect("it is one").returns;
        if let Some(written) = written
            && !self.sol.ty.try_unify(returns, written)
        {
            self.error_at(Wrong::Mismatch, self.sol.s.closures[id.index()].tok)
        }
        returns
    }
    pub fn gives_async(&mut self, id: ClosureId, block: ClosureId) {
        self.sol.s.closures[id.index()].of_async.as_mut().expect("it is one").gives = Some(block)
    }

    /// What an `async` closure and its coroutine take is known: what the second ones do. See `OfAsync`.
    pub fn settle_whole(&mut self, id: ClosureId) {
        let sig = self.sol.s.closures[id.index()];
        let Some(OfAsync { gives: Some(block), whole, .. }) = sig.of_async else {
            return;
        };
        let captures = |this: &Self, id: ClosureId| {
            let done = this.s.done[id.index()].as_ref().expect("it has ended");
            (done.code.captures.clone(), done.params.clone())
        };
        let (own, _) = captures(self, id);
        let (taken, params) = captures(self, block);
        // rustc: `should_reborrow_from_env_of_parent_coroutine_closure`.
        let mut lends = false;
        for refers in &taken {
            lends |= match refers.by {
                By::Move => false,
                // Only one future at a time may have it.
                By::Mut => own.iter().any(|holds| self.is_part(refers.place, holds.place)),
                By::Ref => {
                    let is_in = |holds: &Capture| holds.by == By::Move && self.is_part(refers.place, holds.place);
                    own.iter().any(is_in) && !self.is_behind_shared(refers.place)
                }
            }
        }
        let takes = if lends {
            let is_param = |capture: &&Capture| params.contains(&self.s.out.places[capture.place.index()].local);
            taken.iter().filter(is_param).chain(&own).copied().collect()
        } else {
            taken
        };
        let kind = sig.kind.expect("it was just told");
        self.write_kind(whole.kind, if lends { ClosureKind::FnOnce } else { kind });
        let mut holds = Vec::new();
        for capture in &takes {
            holds.push(self.capture_type(capture))
        }
        let tuple = self.sol.ty.make_tuple(&holds);
        self.sol.ty.unify(whole.holds, tuple);
        self.s.wholes.push(WholeForm { closure: id, block, takes, lends })
    }
    /// Does the way to this place go through a `&`?
    fn is_behind_shared(&mut self, place: PlaceId) -> bool {
        let place = self.s.out.places[place.index()];
        let types = self.place_types(place);
        let steps = place.from as usize..(place.from + place.len) as usize;
        steps.zip(types).any(|(step, ty)| {
            self.s.out.projs[step] == Proj::Deref && matches!(self.sol.ty.kind(ty), TyKind::Ref { mutable: false, .. })
        })
    }
    fn is_part(&self, part: PlaceId, of: PlaceId) -> bool {
        let [part, of] = [part, of].map(|place| self.s.out.places[place.index()]);
        let way = |place: Place| &self.s.out.projs[place.from as usize..][..place.len as usize];
        part.local == of.local && way(part).starts_with(way(of))
    }
    /// The second closures have the instructions of the first; only what the coroutine takes is another, and so what
    /// is dropped.
    pub fn add_wholes(&mut self) {
        for WholeForm { closure, block, takes, lends } in std::mem::take(&mut self.s.wholes) {
            let sig = self.sol.s.closures[closure.index()];
            let whole = sig.of_async.expect("it is one").whole;
            let [new_block, new] = [0, 1].map(|n| ClosureId::new(self.s.done.len() + n));
            for (id, item) in [(block, whole.gives), (closure, whole.item)] {
                let mut done = self.s.done[id.index()].as_ref().expect("it has ended").twin();
                done.code.like = Some(id);
                let mut sig = ClosureSig { item, of_async: None, ..self.sol.s.closures[id.index()] };
                if id == block {
                    done.code.captures.clone_from(&takes);
                    sig.ty = whole.gives_type
                } else {
                    sig.ty = self.type_of_whole(closure, item, whole.kind, whole.gives_type);
                    done.gives(block, new_block, whole.gives_type);
                    if lends {
                        (sig.kind, done.code.kind) = (Some(ClosureKind::FnOnce), Some(ClosureKind::FnOnce))
                    }
                }
                self.sol.s.closures.push(sig);
                self.s.done.push(Some(done))
            }
            let done = self.s.done[closure.index()].as_mut().expect("it has ended");
            done.code.whole = Some(WholeOf { closure: new, lends })
        }
    }

    /// The type of the second closure: that of the first, but for how it is called and what it gives.
    fn type_of_whole(&mut self, first: ClosureId, item: ClosureItem, kind: Ty, gives: Ty) -> Ty {
        let sig = self.sol.s.closures[first.index()];
        let first = self.sol.ty.shallow(sig.ty);
        let mut args = self.sol.ty.a.terms.children(first).to_vec();
        // Behind those of what is around it: kind, signature, what it holds, and how it is called as a whole.
        let around = args.len() - 4;
        let holds = args[around + 2];
        args.truncate(around);
        let header = self.sol.ty.plain.closure_fn;
        let signature = self.sol.ty.mk(TermKind::FnPointer(header, 0), &[sig.params, gives]);
        args.extend([kind, signature, holds]);
        self.sol.ty.mk(TermKind::Closure(derust_traits::ids::ClosureId(item.0)), &args)
    }
    /// A type of core with these arguments behind its lifetimes.
    pub fn lang_type(&mut self, adt: crate::items::AdtId, types: &[Ty]) -> Ty {
        let lives = self.sol.adt(adt).generics.kinds.len() - types.len();
        let mut args = vec![self.sol.ty.plain.erased; lives];
        args.extend_from_slice(types);
        self.sol.ty.mk(TermKind::Adt(adt), &args)
    }

    /// Its text begins. Gives what is wanted of its value.
    pub fn begin_coroutine(&mut self, id: ClosureId, first: u32, takes: Takes, of: Ways) -> Want {
        let gives = self.sol.s.closures[id.index()].ret;
        let brought = self.brought_type(&of);
        self.begin_own(id, first, takes);
        let brought = brought.map(|ty| self.new_local(ty, None));
        if let Some(brought) = brought {
            self.begin_life(brought, None);
        }
        self.s.f.code.params = brought.is_some().into();
        let none = |this: &mut Self, ty| this.constant(ty, Const::Tree { variant: NONE, parts: Vec::new() });
        let ended = match of.kind {
            CoroutineKind::Async | CoroutineKind::Coroutine => None,
            CoroutineKind::Gen => Some(none(self, gives)),
            CoroutineKind::AsyncGen => {
                let next = self.lang_type(self.sol.lang.option, &[of.yields]);
                let next = none(self, next);
                Some(self.ready_with(gives, next))
            }
        };
        self.s.f.code.coroutine = Some(Coroutine { kind: of.kind, is_movable: of.is_movable, ended });
        self.s.f.resting = Some(Resting { ways: of, gives, brought });
        self.begin_value(of.returns)
    }
    /// What the first call has brought, of a coroutine that has a parameter for it.
    pub fn first_brought(&self) -> Option<LocalId> {
        self.s.f.resting.and_then(|resting| resting.brought)
    }
    /// `Poll::Ready` of a constant.
    fn ready_with(&mut self, ty: Ty, of: Operand) -> Operand {
        let View::Const(of) = of.view() else {
            unreachable!("it was just made");
        };
        self.constant(ty, Const::Tree { variant: READY, parts: vec![of] })
    }
    fn variant_of(&mut self, ty: Ty, variant: u32, op: Operand) -> Operand {
        let list = self.list(&[op]);
        self.emit_make(ty, variant, list, 1)
    }

    /// Moves a parameter of the fn or closure around into the coroutine that is all of it, to `local`.
    pub fn take_param(&mut self, outer: LocalId, local: LocalId) {
        self.s.f.params.push(outer);
        let ty = self.s.out.locals[outer.index()].ty;
        let val = self.local_val(outer);
        // The one in the coroutine is what the body names.
        self.s.out.locals[outer.index()].at = 0;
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
        let Some(Resting { ways, gives, .. }) = self.s.f.resting else {
            return op;
        };
        match ways.kind {
            CoroutineKind::Async => self.variant_of(gives, READY, op),
            CoroutineKind::Coroutine => self.variant_of(gives, COMPLETE, op),
            CoroutineKind::Gen | CoroutineKind::AsyncGen => {
                self.s.f.code.coroutine.and_then(|of| of.ended).expect("they have one")
            }
        }
    }
    pub fn wanted_of_yield(&mut self) -> Want {
        match self.s.f.resting {
            Some(resting) => self.hint(resting.ways.yields),
            None => Want::None,
        }
    }
    /// `yield val`, whose value is what the next call brings.
    pub fn yield_(&mut self, val: Option<Val>, at: u32) -> Val {
        let resting = self.s.f.resting.filter(|resting| resting.ways.kind != CoroutineKind::Async);
        let Some(Resting { ways, gives, brought }) = resting else {
            self.error(Wrong::YieldOutside, at);
            return self.error_val();
        };
        let val = match val {
            Some(val) => val,
            None => self.unit_val(),
        };
        let val = self.fit(val, ways.yields, false);
        let op = self.use_val(val);
        let op = match ways.kind {
            CoroutineKind::AsyncGen => {
                let next = self.lang_type(self.sol.lang.option, &[ways.yields]);
                let next = self.variant_of(next, SOME, op);
                self.variant_of(gives, READY, next)
            }
            CoroutineKind::Gen => self.variant_of(gives, SOME, op),
            _ => self.variant_of(gives, YIELDED, op),
        };
        self.wait(op, gives);
        let behind = self.label();
        let op = self.unwait();
        if ways.kind != CoroutineKind::Coroutine {
            self.rest(op, behind, brought);
            self.put(behind);
            return self.unit_val();
        }
        let got = self.new_local(ways.resume, None);
        self.s.loose[got.index()] = true;
        self.rest(op, behind, Some(got));
        self.put(behind);
        self.begin_life(got, None);
        let place = self.place_id(Pl::of(got));
        self.value(ways.resume, Operand::moved(place))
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

    /// `val.await`: `match IntoFuture::into_future(val) { mut future => loop { match Future::poll(Pin::new(&mut
    /// future), context) { Ready(value) => break value, Pending => yield } } }`.
    pub fn await_(&mut self, val: Val, at: u32) -> Val {
        let has_context = |of: &Resting| matches!(of.ways.kind, CoroutineKind::Async | CoroutineKind::AsyncGen);
        let resting = self.s.f.resting.filter(has_context);
        let Some(Resting { gives, brought: Some(brought), .. }) = resting else {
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
