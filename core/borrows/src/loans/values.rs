//! What an instruction does with the types of its operands: each value goes somewhere, and its type has to fit there
//! but for what may vary. rustc: `type_check`.
use super::conflicts::{Lent, Loan};
use super::regions::{Point, Region, VarId, Why};
use super::walk::{Leaves, Walk};
use super::{behind, Need};
use crate::steps::Spot;
use derust_body::code::*;
use derust_body::door::Door;
use derust_body::items::{ParamKind, Said};
use derust_body::told::PathPart;
use derust_traits::ids::{AsyncClosureId, FnId};
use derust_traits::items::{CoroutineKind, Items, Scheme, Variance};
use derust_traits::term::{Kind, Mutability, Term};
use derust_traits::terms::Terms;

impl<'w, W: Door> Walk<'_, 'w, W> {
    /// `at`: the point at which it runs. What it does with places comes with its steps.
    pub fn runs(&mut self, id: InstId, at: Point, spot: Spot) {
        let inst = self.f.insts[id.index()];
        let Inst { op, flags, n, a, b, .. } = inst;
        let now = Some(at);
        self.active_at(&inst, at, spot);
        match op {
            Op::Nop | Op::Jump | Op::Unreachable | Op::Unless | Op::Switch | Op::Bounds => {}
            Op::Bin | Op::Un | Op::Cast | Op::Variant | Op::Len => {
                self.result(id, at);
            }
            Op::Use => {
                let from = self.operand(Operand::of_bits(a));
                let to = self.result(id, at);
                self.r.flows(from, to, now, Why::Passed)
            }
            Op::Coerce => {
                let from = self.operand(Operand::of_bits(a));
                let to = self.result(id, at);
                let how = Coercion::of_byte(flags).expect("a kind of coercion");
                self.coerce(from, to, how, at, Why::Unsized)
            }
            Op::Borrow => {
                let how = Borrow::of_byte(flags).expect("a kind of borrow");
                let to = self.result(id, at);
                self.lend(PlaceId(a), how, to, id, at, spot)
            }
            Op::Make => {
                let to = self.result(id, at);
                let operands: Vec<_> = self.code.lists[a as usize..][..b as usize].to_vec();
                for (field, op) in operands.into_iter().enumerate() {
                    let from = self.operand(op);
                    if let Some(wanted) = self.field_type(to, u32::from(n), field as u32) {
                        self.r.flows(from, wanted, now, Why::Moved)
                    }
                }
                self.demands_of_type(to, at)
            }
            Op::Repeat => {
                let from = self.operand(Operand::of_bits(a));
                let to = self.result(id, at);
                let of = self.r.asker.terms.child(to, 0);
                self.r.flows(from, of, now, Why::Moved);
                if b > 1 && self.r.has_lifetimes(from) {
                    self.r.is_copy(from, at)
                }
            }
            Op::Closure => {
                let of = ClosureId::new(a as usize);
                self.closure(of, id, at, Spot::Text(self.code.fns[of.index()].begins))
            }
            Op::Call => self.call(id, &inst, at),
            Op::Store | Op::Join => {
                let place = if op == Op::Store {
                    PlaceId(a)
                } else {
                    self.code.joins[a as usize].place
                };
                let value = Operand::of_bits(b);
                self.was_there = value.inst().is_some_and(|value| self.stored.contains_key(&value));
                let from = self.operand(value);
                let to = self.place_type(self.code.places[place.index()]);
                let change = match op {
                    Op::Join => self.change_of(&self.code.joins[a as usize], value),
                    _ => None,
                };
                match change {
                    Some(how) => self.coerce(from, to, how, at, Why::Unsized),
                    None => self.r.flows(from, to, now, self.why_stored(place)),
                }
            }
            Op::Format => {
                let operands: Vec<_> = self.code.lists[a as usize..][..n as usize].to_vec();
                let to = self.result(id, at);
                let to = self.r.regions_in(to);
                for op in operands {
                    let from = self.operand(op);
                    for from in self.r.regions_in(from) {
                        to.iter().for_each(|to| self.r.edge(from, *to, now, Why::Moved))
                    }
                }
            }
            Op::Drop => {
                let is_empty = DropState::of_byte(flags) == Some(DropState::Empty);
                self.drops = if is_empty {
                    None
                } else {
                    Some(self.f.replacement(id).is_some())
                }
            }
            Op::Exit => {
                self.leaves = Some(Leaves { chain: chain_of(a), count: n.into() });
            }
            Op::Return => {
                let from = self.operand(Operand::of_bits(a));
                let from = self.value_of_future(from);
                if let Some(to) = self.result_type {
                    self.r.flows(from, to, now, Why::Returned)
                }
                if let Some(hidden) = self.hidden {
                    self.r.flows(from, hidden, now, Why::Returned)
                }
                self.leaves = Some(Leaves { chain: chain_of(b), count: usize::MAX });
            }
            Op::Yield => {
                self.rests(&self.f.rests[b as usize]);
                let from = self.operand(Operand::of_bits(a));
                if let Some(to) = self.yields {
                    self.r.flows(from, to, now, Why::Returned)
                }
            }
        }
    }
    /// An `async` coroutine gives `Poll<T>` each time, but the value that its type speaks of is `T`.
    fn value_of_future(&self, given: Term) -> Term {
        let is_async = self.f.coroutine.is_some_and(|of| of.kind == CoroutineKind::Async);
        let inner = behind(&self.r.asker.terms, given).filter(|_| is_async && self.id.index() > 0);
        inner.unwrap_or(given)
    }
    fn why_stored(&self, place: PlaceId) -> Why {
        let place = self.code.places[place.index()];
        let is_temporary = place.len == 0 && self.code.locals[place.local.index()].name.is_none();
        if is_temporary {
            Why::Passed
        } else {
            Why::Assigned
        }
    }
    /// What arms that came before get when they meet others.
    fn change_of(&self, join: &Join, value: Operand) -> Option<Coercion> {
        let from = value.inst()?.index() as u32;
        join.changes.iter().find(|(before, _)| from < *before).map(|(_, how)| *how)
    }

    // ---- operands

    /// Its type, and it is used here. Uses of places come as steps.
    fn operand(&mut self, op: Operand) -> Term {
        match op.view() {
            _ if op == Operand::NOTHING => self.erased,
            View::Value(inst) => match self.results.get(&inst) {
                Some((ty, var)) => {
                    let (ty, var) = (*ty, *var);
                    if !self.stored.contains_key(&inst) {
                        self.mention(var, false)
                    }
                    self.typed(op, ty)
                }
                // From code that is never reached.
                None => self.erased,
            },
            View::Copy(place) | View::Move(place) => match self.taken.get(&place) {
                Some((ty, var)) => {
                    let (ty, var) = (*ty, *var);
                    self.mention(var, false);
                    ty
                }
                None => {
                    let place = self.code.places[place.index()];
                    let ty = self.place_type(place);
                    let ty = self.typed_place(place, ty);
                    self.typed(op, ty)
                }
            },
            View::Const(at) => {
                let ty = self.code.consts[at.0 as usize].0;
                let ty = self.r.renew(ty.term());
                self.name_arguments(op, ty);
                ty
            }
        }
    }
    /// The type that was written for it, if one was: `value as T`.
    pub fn typed(&mut self, op: Operand, ty: Term) -> Term {
        let wanted = self.valued.get(&op.bits()).cloned().unwrap_or_default();
        self.typed_so(ty, &wanted)
    }
    /// The same of what lies in a place.
    pub fn typed_place(&mut self, place: Place, ty: Term) -> Term {
        if self.valued_places.is_empty() {
            return ty;
        }
        let code = self.code;
        let way = |place: Place| &code.projs[place.from as usize..][..place.len as usize];
        let is_it = |known: &Place| known.local == place.local && way(*known) == way(place);
        let mut wanted = vec![];
        self.valued_places.retain(|(known, ty)| {
            if is_it(known) {
                wanted.push(*ty)
            }
            !is_it(known)
        });
        self.typed_so(ty, &wanted)
    }
    /// `value as T as U`
    fn typed_so(&mut self, mut ty: Term, wanted: &[Term]) -> Term {
        for wanted in wanted {
            self.fits_written(ty, *wanted);
            ty = *wanted
        }
        ty
    }
    /// What a pointer leads to may be said to live as long as anybody wants.
    pub fn fits_written(&mut self, from: Term, wanted: Term) {
        if !matches!(self.r.asker.terms.kind(wanted), Kind::Pointer(_)) {
            self.r.flows(from, wanted, Some(self.at), Why::Written)
        }
    }
    /// What the path to the name of a function said of its arguments.
    fn name_arguments(&mut self, op: Operand, ty: Term) {
        let Kind::Function(id) = self.r.asker.terms.kind(ty) else {
            return;
        };
        let args = self.r.asker.terms.children(ty).to_vec();
        let named = self.named_values.get(&op.bits()).cloned().unwrap_or_default();
        for (part, wanted) in named {
            self.name_argument(&args, part, wanted)
        }
        // What it demands holds wherever it is named, also if nobody calls it here.
        if self.r.has_lifetimes(ty) {
            self.signature(id, &args, Some(self.at));
        }
    }
    fn name_argument(&mut self, args: &[Term], part: PathPart, wanted: Term) {
        let given = match part {
            PathPart::Own(n) | PathPart::OfTrait(n) => args.get(n as usize),
            // TODO of an impl without a trait: its own type has the arguments.
            PathPart::SelfType => return,
        };
        if let Some(given) = given {
            let wanted = self.written_type(wanted);
            self.r.relate(*given, wanted, Variance::Invariant, None, Why::Written)
        }
    }
    fn result(&mut self, id: InstId, at: Point) -> Term {
        let ty = self.r.renew(self.f.insts[id.index()].ty.term());
        self.has_result(id, ty, at)
    }
    fn has_result(&mut self, id: InstId, ty: Term, at: Point) -> Term {
        let var = match self.stored.get(&id).copied() {
            Some(local) => {
                let vars = self.vars(local).expect("it is one of this function");
                self.r.has_type(vars.used, ty);
                self.is_gone(local);
                vars.used
            }
            None => {
                let var = self.r.new_var(ty, Some(at));
                self.mention(var, true);
                var
            }
        };
        self.results.insert(id, (ty, var));
        ty
    }
    fn mention(&mut self, var: VarId, gone: bool) {
        self.r.log.mention(var.0, self.at.0, gone)
    }

    // ---- loans

    /// `to`: the type of the reference.
    fn lend(&mut self, place: PlaceId, how: Borrow, to: Term, id: InstId, at: Point, spot: Spot) {
        let of = self.place_type(self.code.places[place.index()]);
        let Some(inner) = behind(&self.r.asker.terms, to) else {
            return;
        };
        let is_mut = !matches!(how, Borrow::Shared | Borrow::RawConst);
        let variance = if is_mut {
            Variance::Invariant
        } else {
            Variance::Covariant
        };
        self.r.relate(of, inner, variance, Some(at), Why::Moved);
        let Some(lent) = Lent::of(how) else { return };
        let lifetime = self.r.asker.terms.child(to, 0);
        let two_phase = (how == Borrow::TwoPhase).then_some(id);
        self.add_loan(place, lent, lifetime, two_phase, at, spot);
    }
    fn add_loan(&mut self, id: PlaceId, how: Lent, lifetime: Term, two_phase: Option<InstId>, at: Point, spot: Spot) {
        let Some(region) = self.r.region(lifetime) else { return };
        let place = self.code.places[id.index()];
        let way: Box<[Within]> = self.way_of(id, place).into();
        self.reached_through(place, &way, lifetime, at);
        // What lies behind a `&` or a pointer nobody can lend twice in a wrong way: `may` has seen to that.
        let is_free = |from: &Within| matches!(from, Within::Shared | Within::Raw { .. } | Within::Static { .. });
        let projs = &self.code.projs[place.from as usize..][..place.len as usize];
        let is_watched = !projs
            .iter()
            .zip(&*way)
            .any(|(proj, from)| *proj == Proj::Deref && is_free(from));
        // `&[x; 0]` lasts for ever, whatever `x` is.
        let is_empty = |ty| self.r.is_empty_array(ty);
        if !is_watched || self.captured_shared(place) || is_empty(self.code.locals[place.local.index()].ty.term()) {
            return;
        }
        let spot = match spot {
            Spot::Token(tok) => Spot::Place(id, tok),
            known => known,
        };
        self.made.push(self.loans.len());
        if let Some(inst) = two_phase {
            self.reserved.insert(inst, self.loans.len());
        }
        let by_closure = matches!(spot, Spot::Text(_));
        let lens = self.lengths(place);
        self.loans
            .push(Loan { place, way, lens, how, region, at, active: None, spot, by_closure })
    }
    /// A loan of what a reference leads to lasts at most as long as that. rustc: `add_reborrow_constraint`.
    fn reached_through(&mut self, place: Place, way: &[Within], lifetime: Term, at: Point) {
        let projs = self.code.projs[place.from as usize..][..place.len as usize].to_vec();
        for (n, proj) in projs.iter().enumerate().rev() {
            if *proj != Proj::Deref {
                continue;
            }
            match way.get(n) {
                Some(Within::Shared | Within::Unique) => {
                    let of = self.place_type(Place { len: n as u32, ..place });
                    if let Kind::Ref(_) = self.r.asker.terms.kind(of) {
                        let longer = self.r.asker.terms.child(of, 0);
                        self.r.relate(longer, lifetime, Variance::Covariant, Some(at), Why::Reached)
                    }
                    if way[n] == Within::Shared {
                        return;
                    }
                }
                Some(Within::Raw { .. } | Within::Static { .. }) => return,
                _ => {}
            }
        }
        self.reached_through_capture(place, lifetime, at)
    }
    /// The loans that wait until somebody uses them begin in earnest.
    fn active_at(&mut self, inst: &Inst, at: Point, spot: Spot) {
        if self.reserved.is_empty() {
            return;
        }
        let mut ready = vec![];
        self.code.each_operand(inst, |op| {
            if let Some(from) = op.inst()
                && let Some(loan) = self.reserved.remove(&from)
            {
                ready.push(loan)
            }
        });
        for loan in ready {
            self.loans[loan].active = Some(at);
            self.activated(loan, at, spot)
        }
    }

    fn closure(&mut self, of: ClosureId, id: InstId, at: Point, spot: Spot) {
        let ty = self.closure_type(of);
        self.has_result(id, ty, at);
        let captures = self.capture_types(ty);
        let f = &self.code.fns[of.index()];
        for (n, capture) in f.captures.iter().enumerate() {
            let place = self.code.places[capture.place.index()];
            let from = self.place_type(place);
            let Some(to) = captures.get(n).copied() else { continue };
            if capture.by == By::Move {
                self.r.flows(from, to, Some(at), Why::Captured);
                continue;
            }
            let Kind::Ref(_) = self.r.asker.terms.kind(to) else {
                continue;
            };
            let (lifetime, inner) = (self.r.asker.terms.child(to, 0), self.r.asker.terms.child(to, 1));
            let mut is_unique = || {
                let way = self.way_of(capture.place, place);
                let projs = &self.code.projs[place.from as usize..][..place.len as usize];
                projs
                    .iter()
                    .zip(way)
                    .any(|(proj, from)| *proj == Proj::Deref && from == Within::Unique)
            };
            let (how, variance) = match capture.by {
                By::Mut if is_unique() => (Lent::Unique, Variance::Invariant),
                By::Mut => (Lent::Mut, Variance::Invariant),
                _ => (Lent::Shared, Variance::Covariant),
            };
            self.r.relate(from, inner, variance, Some(at), Why::Captured);
            self.add_loan(capture.place, how, lifetime, None, at, spot);
        }
        for Need { longer, shorter, why, spot } in self.shared.needs[of.index()].clone() {
            if let (Some(longer), Some(shorter)) = (self.r.region(longer), self.r.region(shorter)) {
                self.r.needs(longer, shorter, why, spot)
            }
        }
    }

    // ---- calls

    fn call(&mut self, id: InstId, inst: &Inst, at: Point) {
        let now = Some(at);
        let operands: Vec<_> = self.code.lists[inst.a as usize..][..inst.n as usize].to_vec();
        let mut given: Vec<Term> = operands.into_iter().map(|op| self.operand(op)).collect();
        let result = self.result(id, at);
        let callee = CalleeId(inst.b);
        let wanted = match self.code.callees[callee.index()] {
            Callee::Fn { id: of, args, .. } => {
                let args: Vec<_> = self.code.types(args).iter().map(|ty| self.r.renew(ty.term())).collect();
                let named = self.named.get(&callee).cloned().unwrap_or_default();
                for (part, wanted) in named {
                    self.name_argument(&args, part, wanted)
                }
                self.signature(of, &args, now)
            }
            Callee::Value => {
                let of = given.remove(0);
                match self.r.asker.terms.kind(of) {
                    Kind::Function(id) => {
                        let args = self.r.asker.terms.children(of).to_vec();
                        self.signature(id, &args, now)
                    }
                    Kind::FnPointer(..) => Some(self.r.called(of)),
                    _ => None,
                }
            }
            Callee::Closure { of, args } => {
                let args: Vec<_> = self.code.types(args).iter().map(|ty| self.r.renew(ty.term())).collect();
                let wanted = self.signature(of, &args, now);
                wanted.map(|wanted| {
                    let tuple = self.r.asker.terms.children(wanted[1]).to_vec();
                    [&wanted[..1], &tuple, &wanted[2..]].concat()
                })
            }
        };
        let Some((gives, takes)) = wanted.as_deref().and_then(|all| all.split_last()) else {
            return;
        };
        for (from, to) in given.iter().zip(takes) {
            self.r.flows(*from, *to, now, Why::Called)
        }
        let callee = given.first().map(|of| behind(&self.r.asker.terms, *of).unwrap_or(*of));
        let Some((callee, Kind::AsyncClosure(item))) = callee.map(|of| (of, self.r.asker.terms.kind(of))) else {
            return self.r.flows(*gives, result, now, Why::Moved);
        };
        // The future refers to all that the arguments do and to what it takes of the closure, but not the other way.
        let of_closure = self.lent_to_future(callee, item).unwrap_or_else(|| self.r.regions_in(given[0]));
        let of_arguments = given[1..].iter().flat_map(|ty| self.r.regions_in(*ty));
        let from: Vec<_> = of_closure.into_iter().chain(of_arguments).collect();
        let to = self.r.regions_in(result);
        for from in from {
            to.iter().for_each(|to| self.r.edge(from, *to, now, Why::Called))
        }
    }
    /// The lifetimes that the future of an `async` closure of this type depends on, if it needs nothing that lies in
    /// the closure itself. What it reaches through a `&` is there as long as that, whatever holds the `&`.
    fn lent_to_future(&mut self, closure: Term, item: AsyncClosureId) -> Option<Vec<Region>> {
        let code = self.code;
        let f = code
            .fns
            .iter()
            .find(|f| f.whole.is_some() && f.closure.is_some_and(|of| of.0 == item.0))?;
        if f.whole.is_some_and(|whole| whole.lends) {
            return None;
        }
        let made = f
            .insts
            .iter()
            .filter(|inst| inst.op == Op::Closure)
            .map(|inst| &code.fns[inst.a as usize]);
        let future = made.last().filter(|of| of.coroutine.is_some())?;
        let held = self.capture_types(closure);
        let way = |place: Place| &code.projs[place.from as usize..][..place.len as usize];
        let mut found = vec![];
        for capture in &future.captures {
            let place = code.places[capture.place.index()];
            let is_part = |holds: &Capture| {
                let holds = code.places[holds.place.index()];
                holds.local == place.local && way(place).starts_with(way(holds))
            };
            // Else it is of a parameter.
            let Some(n) = f.captures.iter().position(is_part) else {
                continue;
            };
            let mut ty = *held.get(n)?;
            // Those of the references on the way, behind the last `&`.
            let mut through = vec![];
            let mut passes = |terms: &Terms, ty: Term| {
                if let Kind::Ref(mutability) = terms.kind(ty) {
                    if mutability == Mutability::Not {
                        through.clear()
                    }
                    through.push(terms.child(ty, 0))
                }
            };
            if f.captures[n].by != By::Move {
                passes(&self.r.asker.terms, ty);
                ty = behind(&self.r.asker.terms, ty)?
            }
            for step in &way(place)[code.places[f.captures[n].place.index()].len as usize..] {
                ty = match *step {
                    Proj::Deref => {
                        passes(&self.r.asker.terms, ty);
                        behind(&self.r.asker.terms, ty)?
                    }
                    Proj::Field { variant, field } => self.field_type(ty, variant, field)?,
                    _ => return None,
                }
            }
            found.extend(self.r.regions_in(ty));
            if capture.by != By::Move {
                found.extend(through.into_iter().filter_map(|lifetime| self.r.region(lifetime)))
            }
        }
        Some(found)
    }
    /// What a function takes and gives with these arguments, and all that it demands of them.
    fn signature(&mut self, id: FnId, args: &[Term], at: Option<Point>) -> Option<Vec<Term>> {
        if let Some(said) = self.door.said(id) {
            return Some(self.signature_as_said(said, args, at));
        }
        let row = Items::signature(self.door, id)?;
        for clause in &row.clauses {
            let goal = self.r.asker.written_with(*clause, args);
            self.r.demand(goal, at, Why::Demanded)
        }
        let pointer = self.r.asker.written_with(row.signature, args);
        let all = self.r.called(pointer);
        Some(all.into_iter().map(|ty| self.r.normal(ty, at, Why::Demanded)).collect())
    }
    fn signature_as_said(&mut self, said: Said, args: &[Term], at: Option<Point>) -> Vec<Term> {
        let args = self.all_arguments(&said, args);
        for clause in said.clauses {
            let goal = self.r.asker.written_with(Scheme { erased: *clause, written: *clause }, &args);
            self.r.demand(goal, at, Why::Demanded)
        }
        // A fn of a trait is there for whoever has the trait, with the lifetimes that it has it for.
        if let Some(of) = said.of
            && self.r.asker.terms.child(of, 0) == Term::param(0)
        {
            let goal = self.r.asker.written_with(Scheme { erased: of, written: of }, &args);
            self.r.demand(goal, at, Why::Demanded)
        }
        let pointer = Scheme { erased: said.pointer, written: said.pointer };
        let pointer = self.r.asker.written_with(pointer, &args);
        let all = self.r.called(pointer);
        all.into_iter().map(|ty| self.r.normal(ty, at, Why::Demanded)).collect()
    }
    fn pointer_to(&mut self, id: FnId, args: &[Term]) -> Option<Term> {
        if let Some(said) = self.door.said(id) {
            let args = self.all_arguments(&said, args);
            let pointer = Scheme { erased: said.pointer, written: said.pointer };
            return Some(self.r.asker.written_with(pointer, &args));
        }
        let row = Items::signature(self.door, id)?;
        Some(self.r.asker.written_with(row.signature, args))
    }
    /// With a new lifetime for each parameter that is one, unless the arguments say which.
    fn all_arguments(&mut self, said: &Said, args: &[Term]) -> Vec<Term> {
        let mut args = args.iter().copied().peekable();
        let mut all = vec![];
        for kind in said.kinds {
            let given = match kind {
                ParamKind::Lifetime => args.next_if(|arg| self.r.asker.terms.kind(*arg).is_lifetime()),
                _ => args.next(),
            };
            all.push(match given {
                None if *kind != ParamKind::Lifetime => self.erased,
                Some(given) if given != self.erased => given,
                _ => self.r.new_lifetime(),
            })
        }
        all
    }
    fn demands_of_type(&mut self, ty: Term, at: Point) {
        let Kind::Adt(id) = self.r.asker.terms.kind(ty) else {
            return;
        };
        if !self.r.has_lifetimes(ty) {
            return;
        }
        let args = self.r.asker.terms.children(ty).to_vec();
        for clause in Items::adt(self.door, id).map_or(vec![], |row| row.clauses.clone()) {
            let goal = self.r.asker.written_with(clause, &args);
            self.r.demand(goal, Some(at), Why::Demanded)
        }
    }
    fn coerce(&mut self, from: Term, to: Term, how: Coercion, at: Point, why: Why) {
        let now = Some(at);
        match how {
            Coercion::Unsize => {
                let of = Door::lang(self.door).coerce_unsized;
                let goal = self.r.asker.terms.make(Kind::Trait(of), &[from, to]);
                self.r.demand(goal, now, why)
            }
            Coercion::FnPointer => {
                if let Kind::Function(id) = self.r.asker.terms.kind(from) {
                    let args = self.r.asker.terms.children(from).to_vec();
                    if let Some(pointer) = self.pointer_to(id, &args) {
                        self.r.flows(pointer, to, now, why)
                    }
                }
            }
            Coercion::ClosurePointer => {
                let Kind::Closure(_) = self.r.asker.terms.kind(from) else {
                    return;
                };
                let children = self.r.asker.terms.children(from).to_vec();
                let own = self.r.called(children[children.len() - 2]);
                let wanted = self.r.called(to);
                let [tuple, gives] = own[..] else { return };
                let takes = self.r.asker.terms.children(tuple).to_vec();
                for (own, wanted) in takes.iter().chain([&gives]).zip(&wanted) {
                    self.r.relate(*own, *wanted, Variance::Invariant, now, why)
                }
            }
            Coercion::ConstPointer => {
                if let (Some(from), Some(to)) = (behind(&self.r.asker.terms, from), behind(&self.r.asker.terms, to)) {
                    self.r.flows(from, to, now, why)
                }
            }
            Coercion::UnsafePointer => self.r.flows(from, to, now, why),
        }
    }
}
