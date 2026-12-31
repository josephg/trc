//! Goes over the steps of one function: which point each has, what is alive there and what is done with places.
use super::conflicts::{Access, Event, Lent, Loan};
use super::graph::Graph;
use super::regions::{Outside, Point, Region, Regions, VarId, Why};
use super::scopes::{Alive, Scopes};
use super::{behind, Seen, Shared};
use crate::steps::{self, Endless, How, Spot, Step};
use derust_body::code::*;
use derust_body::door::Door;
use derust_body::items::{Body, Owner, Said};
use derust_body::told::{LiveScope, PathPart, PathTo, Tell};
use derust_traits::items::{Items, Variance};
use derust_traits::term::{Flags, Kind, Mutability, Term};
use rustc_hash::FxHashMap;

/// A variable for the solver, twice: a drop may need less than a use does.
#[derive(Clone, Copy)]
pub struct Vars {
    pub used: VarId,
    dropped: Option<VarId>,
}
/// What there is to drop on the way out.
#[derive(Clone, Copy)]
pub struct Leaves {
    pub chain: Option<DropId>,
    pub count: usize,
}

pub struct Walk<'a, 'w, W: Door> {
    pub door: &'w W,
    row: &'a Body,
    said: Option<Said<'w>>,
    pub code: &'a Code,
    pub f: &'a FnCode,
    pub id: ClosureId,
    pub r: &'a mut Regions<'w, W>,
    pub shared: &'a mut Shared,
    pub erased: Term,

    vars: FxHashMap<LocalId, Vars>,
    pub results: FxHashMap<InstId, (Term, VarId)>,
    /// The values that are made right in a place, where they are stored later: the temporary that they go to.
    pub stored: FxHashMap<InstId, LocalId>,
    /// The values of blocks, which are taken before they are used.
    pub taken: FxHashMap<PlaceId, (Term, VarId)>,
    /// What was written about a value, a callee, the name of a function; values by the bits of their operand.
    pub valued: FxHashMap<u32, Vec<Term>>,
    pub valued_places: Vec<(Place, Term)>,
    pub named: FxHashMap<CalleeId, Vec<(PathPart, Term)>>,
    pub named_values: FxHashMap<u32, Vec<(PathPart, Term)>>,

    graph: Graph,
    scopes: Scopes,
    alive: Alive,
    pub at: Point,
    /// The steps that come belong to an instruction, which has its point.
    is_inside: bool,
    /// Set by `Op::Drop`: whether a new value comes. None: there is nothing to drop.
    pub drops: Option<bool>,
    pub leaves: Option<Leaves>,
    /// The operands of the instruction at hand that were taken before it.
    were_taken: Vec<PlaceId>,
    /// What the instruction at hand stores was made in that very place.
    pub was_there: bool,
    /// The instruction at hand asks a slice or array for its length, or compares an index with that.
    asks_length: bool,
    /// The function returns.
    is_over: bool,
    /// It never does.
    never_returns: bool,

    pub loans: Vec<Loan>,
    /// The loans that this instruction makes, whose steps are still to come.
    pub made: Vec<usize>,
    pub reserved: FxHashMap<InstId, usize>,
    events: Vec<Event>,
    known: Vec<(Region, Region)>,
    unnamable: Vec<Region>,

    /// What is returned goes there, as the signature says it.
    pub result_type: Option<Term>,
    /// The same with what is behind an `impl Trait`.
    pub hidden: Option<Term>,
    pub yields: Option<Term>,
    /// Of a closure: how long it is borrowed for a call.
    itself: Option<Term>,
}

impl<'a, 'w, W: Door> Walk<'a, 'w, W> {
    pub fn new(
        door: &'w W,
        row: &'a Body,
        said: Option<Said<'w>>,
        code: &'a Code,
        id: ClosureId,
        r: &'a mut Regions<'w, W>,
        shared: &'a mut Shared,
    ) -> Self {
        let f = &code.fns[id.index()];
        let erased = door.terms().erased();
        Walk {
            door,
            row,
            said,
            code,
            f,
            id,
            r,
            shared,
            erased,
            vars: FxHashMap::default(),
            results: FxHashMap::default(),
            taken: FxHashMap::default(),
            valued: FxHashMap::default(),
            valued_places: vec![],
            stored: FxHashMap::default(),
            named: FxHashMap::default(),
            named_values: FxHashMap::default(),
            graph: Graph::new(f.labels.len()),
            scopes: Scopes::new(f.labels.len()),
            alive: Alive::default(),
            at: Point(0),
            is_inside: false,
            drops: None,
            leaves: None,
            were_taken: vec![],
            is_over: false,
            asks_length: false,
            never_returns: !f.insts.iter().any(|inst| inst.op == Op::Return),
            was_there: false,
            loans: vec![],
            made: vec![],
            reserved: FxHashMap::default(),
            events: vec![],
            known: vec![],
            unnamable: vec![],
            result_type: None,
            hidden: None,
            yields: None,
            itself: None,
        }
    }
    pub fn go(mut self, endless: Endless) -> Seen {
        steps::each(endless, self.code, self.f, |step, _| self.scopes.learn(step));
        self.find_stored();
        self.enter();
        let (code, f) = (self.code, self.f);
        steps::each(endless, code, f, |step, spot| self.step(step, spot));
        let params: Vec<LocalId> = self.own_locals().take(f.params as usize).collect();
        let spots = self.graph.write(&mut self.r.log);
        let vars = &self.vars;
        let var = |local: LocalId| Some((vars.get(&local)?.dropped?, params.contains(&local)));
        super::moved::cut_ways(&self.events, &mut self.r.log, var);
        let late = self.said.map(|said| said.kinds.len() as u32).filter(|_| self.id.index() == 0);
        let is_fn_mut = self.f.kind == Some(ClosureKind::FnMut);
        let itself = self.itself.filter(|_| is_fn_mut).and_then(|itself| self.r.region(itself));
        let (loans, events, known, unnamable) = (self.loans, self.events, self.known, self.unnamable);
        Seen { loans, events, spots, known, unnamable, late, is_fn: self.said.is_some(), itself }
    }

    /// rustc has no value between the instruction that makes it and its place, which nobody may ask for later.
    fn find_stored(&mut self) {
        let mut others = vec![];
        for inst in &self.f.insts {
            let place = match inst.op {
                Op::Store => Some(PlaceId(inst.a)),
                Op::Join => Some(self.code.joins[inst.a as usize].place),
                _ => None,
            };
            let place = place.map(|place| self.code.places[place.index()]);
            let is_temporary = |place: &Place| {
                let local = &self.code.locals[place.local.index()];
                place.len == 0 && local.owner == self.id && local.name.is_none()
            };
            match (place.filter(is_temporary), Operand::of_bits(inst.b).inst()) {
                (Some(place), Some(value)) => drop(self.stored.insert(value, place.local)),
                _ => self.code.each_operand(inst, |op| others.extend(op.inst())),
            }
        }
        self.stored.retain(|value, _| !others.contains(value))
    }

    // ---- what comes from outside

    fn enter(&mut self) {
        let params: Vec<_> = self.own_locals().take(self.f.params as usize).collect();
        let row = self.row;
        if self.id.index() == 0 {
            let start = Some(Point(0));
            let said = self.said_from_outside();
            if let Some(Said { me: Some(me), .. }) = self.said {
                self.is_formed(me);
                let me = self.normal_by_caller(me);
                self.is_formed(me)
            }
            if let Some(Said { of: Some(of), .. }) = self.said {
                for arg in self.r.asker.terms.children(of).to_vec() {
                    self.is_formed(arg);
                    let arg = self.normal_by_caller(arg);
                    self.is_formed(arg)
                }
            }
            for (n, (local, param)) in params.into_iter().zip(&row.params).enumerate() {
                let ty = said.get(n).copied().unwrap_or(param.ty.written);
                let ty = self.from_outside(ty);
                let of_it = self.r.regions_in(ty);
                let is_self = n == 0
                    && self.code.locals[local.index()]
                        .name
                        .is_some_and(|name| self.door.text(name) == "self");
                if is_self {
                    self.unnamable.extend(of_it)
                }
                self.is_formed(ty);
                let ty = self.normal_by_caller(ty);
                self.is_formed(ty);
                let own = self.shared.locals[local.index()];
                self.r.relate(ty, own, Variance::Invariant, start, Why::Other)
            }
            let ret = said.last().copied().unwrap_or(row.ret.written);
            let ret = self.from_outside(ret);
            self.is_formed(ret);
            let of_it = self.r.regions_in(ret);
            self.unnamable.extend(of_it);
            let ret = self.normal_by_caller(ret);
            // Also those that its associated types brought with them: the caller has what is in them.
            for region in self.r.regions_in(ret) {
                self.r.stays_alive(region)
            }
            self.result_type = Some(ret);
            if self.r.asker.terms.has(row.ret.erased, Flags::OPAQUE)
                && let Some(hidden) = self.f.signature.last()
            {
                let hidden = self.r.renew(hidden.term());
                for region in self.r.regions_in(hidden) {
                    self.r.stays_alive(region)
                }
                self.hidden = Some(hidden)
            }
            return;
        }
        let ty = self.closure_type(self.id);
        let children = self.r.asker.terms.children(ty).to_vec();
        for child in children {
            self.are_around(child)
        }
        if self.f.kind != Some(ClosureKind::FnOnce)
            && self.f.coroutine.is_none()
            && self.f.whole.is_none()
            && !self.f.is_constant
        {
            self.itself = Some(self.r.of_caller())
        }
        let children = self.r.asker.terms.children(ty).to_vec();
        let (takes, gives) = match (self.r.asker.terms.kind(ty), &children[..]) {
            (Kind::Closure(_), [.., signature, _]) | (Kind::AsyncClosure(_), [.., signature, _, _]) => {
                match self.r.asker.terms.kind(*signature) {
                    Kind::FnPointer(..) => {
                        let opened = self.r.for_caller(*signature);
                        let [tuple, gives] = opened[..] else { return };
                        (self.r.asker.terms.children(tuple).to_vec(), gives)
                    }
                    _ => return,
                }
            }
            (Kind::Coroutine(_), [.., resume, yields, returns, _]) => {
                self.yields = Some(*yields);
                (vec![*resume], *returns)
            }
            _ => return,
        };
        for ty in takes.iter().chain([&gives]) {
            self.is_formed(*ty)
        }
        // The future that an `async` closure gives may refer to all that the closure and its parameters do: whoever
        // calls it sees to that.
        let gives = Some(gives).filter(|_| self.f.whole.is_none());
        for (local, ty) in params.into_iter().zip(takes) {
            let own = self.shared.locals[local.index()];
            self.r.relate(ty, own, Variance::Invariant, Some(Point(0)), Why::Other)
        }
        self.result_type = gives
    }
    /// The types of the signature as the body has its parameters, and what is known of its lifetimes.
    fn said_from_outside(&mut self) -> Vec<Term> {
        let Some(said) = self.said else { return vec![] };
        for clause in said.clauses {
            self.is_known_with_all_above(*clause)
        }
        let first = said.kinds.len() as u32;
        let with: Vec<Term> = (first..)
            .zip(said.late)
            .map(|(n, name)| match name {
                None => self.r.of_caller(),
                Some(_) => self.r.asker.terms.make(Kind::Named(n), &[]),
            })
            .collect();
        self.r.opened(said.pointer, &with)
    }
    /// Also what traits demand of whatever has them: `trait A: 'static`.
    fn is_known_with_all_above(&mut self, clause: Term) {
        let clause = self.r.for_static(clause);
        self.is_known(clause);
        if !matches!(self.r.asker.terms.kind(clause), Kind::Trait(_)) {
            return;
        }
        for goal in self.r.with_all_above(clause) {
            let Kind::Trait(id) = self.r.asker.terms.kind(goal) else {
                continue;
            };
            let args = self.r.asker.terms.children(goal).to_vec();
            for above in Items::trait_(self.door, id).map_or(vec![], |row| row.supers.clone()) {
                let above = self.r.asker.written_with(above, &args);
                self.is_known(above)
            }
        }
    }
    fn own_locals(&self) -> impl Iterator<Item = LocalId> + '_ {
        let of_it = self.code.locals.iter().enumerate().filter(|(_, local)| local.owner == self.id);
        of_it.map(|(n, _)| LocalId::new(n))
    }
    /// A type of the signature with its associated types replaced. What that takes the caller has seen to.
    fn normal_by_caller(&mut self, ty: Term) -> Term {
        let before = self.r.edges.len();
        let ty = self.r.normal(ty, None, Why::Other);
        self.known
            .extend(self.r.edges[before..].iter().map(|edge| (edge.longer, edge.shorter)));
        ty
    }
    /// Lifetimes without a name in what the caller gives: each is one of its own.
    fn from_outside(&mut self, ty: Term) -> Term {
        let ty = self.r.renew(ty);
        for part in self.r.lifetimes_in(ty) {
            if let Kind::LifetimeVar(_) = self.r.asker.terms.kind(part) {
                self.r.is_outside(part, Outside::Any)
            }
        }
        ty
    }
    fn are_around(&mut self, ty: Term) {
        for part in self.r.lifetimes_in(ty) {
            if let Kind::LifetimeVar(_) = self.r.asker.terms.kind(part) {
                self.r.is_outside(part, Outside::Around)
            }
        }
    }
    fn is_known(&mut self, demand: Term) {
        let terms = &self.r.asker.terms;
        if let Kind::Outlives | Kind::TypeOutlives = terms.kind(demand) {
            let (longer, shorter) = (terms.child(demand, 0), terms.child(demand, 1));
            let longer = self.normal_by_caller(longer);
            let Some(shorter) = self.r.region(shorter) else { return };
            for part in self.r.asker.parts_that_outlive(longer) {
                if let Some(longer) = self.r.region(part) {
                    self.known.push((longer, shorter))
                }
            }
        }
    }
    /// The type makes sense, so what that takes is known: in `&'a &'b T` the one behind lives longer.
    fn is_formed(&mut self, ty: Term) {
        for [longer, shorter] in self.r.formed(ty) {
            self.known.push((longer, shorter))
        }
    }
    pub fn closure_type(&mut self, of: ClosureId) -> Term {
        if let Some(known) = self.shared.closures[of.index()] {
            return known;
        }
        // The function that makes it knows its type.
        let made = self.code.fns.iter().flat_map(|f| &f.insts);
        let made = made
            .into_iter()
            .find(|inst| inst.op == Op::Closure && inst.a == of.index() as u32);
        let ty = made.map_or(self.erased, |inst| self.r.renew(inst.ty.term()));
        self.shared.closures[of.index()] = Some(ty);
        ty
    }
    pub fn capture_types(&self, ty: Term) -> Vec<Term> {
        let terms = &self.r.asker.terms;
        let children = terms.children(ty);
        let captures = match terms.kind(ty) {
            Kind::Closure(_) | Kind::Coroutine(_) => children.last(),
            Kind::AsyncClosure(_) => children.len().checked_sub(2).map(|n| &children[n]),
            _ => None,
        };
        captures.map_or(vec![], |all| terms.children(*all).to_vec())
    }

    // ---- places

    /// Which capture has it.
    fn capture_of(&self, place: Place) -> Option<usize> {
        if self.code.locals[place.local.index()].owner == self.id {
            return None;
        }
        let way = |place: Place| &self.code.projs[place.from as usize..][..place.len as usize];
        self.f.captures.iter().position(|capture| {
            let of = self.code.places[capture.place.index()];
            of.local == place.local && way(place).starts_with(way(of))
        })
    }
    pub fn captured_shared(&self, place: Place) -> bool {
        // Within a closure that is `Fn` all lies behind a `&`.
        let lies_behind = |n: usize| self.f.captures[n].by == By::Ref || self.f.kind == Some(ClosureKind::Fn);
        self.capture_of(place).is_some_and(lies_behind)
    }
    pub fn reached_through_capture(&mut self, place: Place, lifetime: Term, at: Point) {
        let Some(n) = self.capture_of(place) else { return };
        let ty = self.closure_type(self.id);
        let mut through = vec![];
        let by = self.f.captures[n].by;
        if by != By::Move
            && let Some(capture) = self.capture_types(ty).get(n)
            && let Kind::Ref(_) = self.r.asker.terms.kind(*capture)
        {
            through.push(self.r.asker.terms.child(*capture, 0))
        }
        if by != By::Ref {
            through.extend(self.itself)
        }
        for longer in through {
            self.r.flows(longer, lifetime, Some(at), Why::Reached)
        }
    }
    pub fn way_of(&mut self, id: PlaceId, place: Place) -> Vec<Within> {
        let steps = self.code.way(id);
        if steps.is_empty() {
            return self.starts(place);
        }
        steps.iter().map(|step| step.from).collect()
    }
    /// What each step of a way starts from, by the types.
    fn starts(&mut self, place: Place) -> Vec<Within> {
        (0..place.len).map(|len| self.start(Place { len, ..place })).collect()
    }
    fn start(&mut self, place: Place) -> Within {
        let ty = self.place_type(place);
        match self.r.asker.terms.kind(ty) {
            Kind::Ref(Mutability::Not) => Within::Shared,
            Kind::Ref(Mutability::Mut) => Within::Unique,
            Kind::Pointer(of) => Within::Raw { mutable: of == Mutability::Mut },
            Kind::Array => Within::Array,
            Kind::Slice => Within::Slice,
            Kind::Adt(id) if Door::adt(self.door, id).is_union => Within::Union,
            Kind::Adt(id) if Some(id) == Door::lang(self.door).box_ => Within::Box,
            Kind::Adt(id) if self.r.has_drop(id) => Within::HasDrop,
            _ => Within::Plain,
        }
    }
    pub fn place_type(&mut self, place: Place) -> Term {
        let mut ty = self.shared.locals[place.local.index()];
        let mut from = 0;
        if let Some(n) = self.capture_of(place) {
            let capture = self.f.captures[n];
            let of = self.closure_type(self.id);
            if let Some(known) = self.capture_types(of).get(n) {
                from = self.code.places[capture.place.index()].len as usize;
                ty = match self.r.asker.terms.kind(*known) {
                    Kind::Ref(_) if capture.by != By::Move => self.r.asker.terms.child(*known, 1),
                    _ => *known,
                }
            }
        }
        for n in from..place.len as usize {
            let inner = match self.code.projs[place.from as usize + n] {
                Proj::Deref => behind(&self.r.asker.terms, ty),
                Proj::Field { variant, field } => self.field_type(ty, variant, field),
                Proj::Index(_) | Proj::At { .. } => self.r.asker.terms.children(ty).first().copied(),
                Proj::Sub { .. } => {
                    let of = self.r.asker.terms.children(ty).first().copied();
                    of.map(|of| self.r.asker.terms.make(Kind::Slice, &[of]))
                }
            };
            match inner {
                Some(inner) => ty = inner,
                None => return self.erased,
            }
        }
        ty
    }
    /// For steps to elements of an array: how many it has.
    pub fn lengths(&mut self, place: Place) -> Box<[Option<u64>]> {
        let projs = &self.code.projs[place.from as usize..][..place.len as usize];
        if !projs.iter().any(|proj| matches!(proj, Proj::At { .. } | Proj::Sub { .. })) {
            return Box::default();
        }
        let of = |len: u32| {
            let ty = self.place_type(Place { len, ..place });
            let terms = &self.r.asker.terms;
            (terms.kind(ty) == Kind::Array)
                .then(|| derust_body::types::length_of(self.door.terms(), terms.child(ty, 1)))
                .flatten()
        };
        (0..place.len).map(of).collect()
    }
    pub fn field_type(&mut self, ty: Term, variant: u32, field: u32) -> Option<Term> {
        let children = self.r.asker.terms.children(ty).to_vec();
        match self.r.asker.terms.kind(ty) {
            Kind::Tuple => children.get(field as usize).copied(),
            Kind::Array => children.first().copied(),
            Kind::Adt(id) => {
                let of = Door::adt(self.door, id)
                    .variants
                    .get(variant as usize)?
                    .fields
                    .get(field as usize)?
                    .ty;
                let of = self.r.asker.written_with(of, &children);
                Some(self.r.normal(of, None, Why::Other))
            }
            _ => None,
        }
    }
    /// A type of the text: lifetimes that are left out in it are new ones.
    pub fn written_type(&mut self, ty: Term) -> Term {
        let ty = self.r.with_numbered(ty);
        let ty = self.r.renew(ty);
        self.r.normal(ty, None, Why::Written)
    }

    // ---- steps

    fn point(&mut self, spot: Spot) -> Point {
        self.at = self.graph.point(spot);
        self.at
    }
    fn step(&mut self, step: Step, spot: Spot) {
        if !matches!(step, Step::Do { .. } | Step::Jump(_) | Step::Stop) {
            self.is_inside = false;
            self.made.clear()
        }
        match step {
            Step::Runs(id) => {
                self.asks_length = false;
                self.takes_first(id, spot);
                let inst = &self.f.insts[id.index()];
                // The value that is given back, where it is no more than a place.
                let spot = if matches!(inst.op, Op::Return | Op::Coerce | Op::Use) {
                    self.spot_of(Operand::of_bits(inst.a), spot)
                } else {
                    spot
                };
                let at = self.point(spot);
                self.is_inside = true;
                self.asks_length = matches!(inst.op, Op::Bounds | Op::Len);
                self.drops = Some(false);
                self.runs(id, at, spot);
                self.made.reverse()
            }
            // It was done before.
            Step::Do { way: Some(id), how: How::Read | How::Move, .. } if self.were_taken.contains(&id) => {}
            Step::Do { how, place, way } => {
                if self.is_inside {
                    self.does(how, place, spot)
                } else {
                    self.point(spot);
                    self.does(how, place, spot);
                    if let Some(id) = way {
                        self.takes(Operand::NOTHING, id, place)
                    }
                }
            }
            // It must be there, and nobody may be changing it.
            Step::Look(place, _) => {
                self.point(spot);
                self.is_used(place.local)
            }
            Step::Open(_) | Step::Close | Step::Apart => {}
            Step::Begin(local, scope) => self.begins(local, scope),
            Step::End(local) => {
                self.point(spot);
                self.ends(local, spot);
                self.alive.end(local)
            }
            Step::Label(label) => {
                self.at = self.graph.label(label, spot);
                self.alive.at_label(&self.scopes, label)
            }
            Step::Jump(label) => {
                if self.never_returns && self.graph.is_known(label) {
                    self.is_torn_down(spot)
                }
                let leaves = self.leaves.take();
                let ends = self.alive.left(&self.scopes, label);
                if leaves.is_none() && ends.is_empty() {
                    return self.graph.jump(label);
                }
                let way = self.graph.open_way();
                self.leave(leaves, ends, spot);
                self.graph.close_way(way, label)
            }
            Step::Stop => {
                if let Some(leaves) = self.leaves.take() {
                    let ends = self.alive.all();
                    self.is_over = true;
                    self.leave(Some(leaves), ends, spot);
                    self.captures_end(spot);
                    self.is_over = false
                } else if self.never_returns {
                    self.is_torn_down(spot)
                }
                self.graph.stop()
            }
            Step::Type(tell) => self.type_(tell),
        }
    }
    /// Where the expression begins that gives this value, if that is known.
    fn spot_of(&self, op: Operand, or: Spot) -> Spot {
        match op.view() {
            _ if op == Operand::NOTHING => or,
            View::Copy(place) | View::Move(place) => Spot::Place(place, token_of(or)),
            View::Value(id) => match self.f.insts[id.index()].op {
                Op::Return | Op::Coerce | Op::Use => self.spot_of(Operand::of_bits(self.f.insts[id.index()].a), or),
                _ => Spot::Token(self.f.at[id.index()]),
            },
            View::Const(_) => or,
        }
    }
    /// Operands are taken one after the other, also those that lie in a place, and before a store writes: with each a
    /// loan may end.
    fn takes_first(&mut self, id: InstId, spot: Spot) {
        let inst = &self.f.insts[id.index()];
        // Only for that instruction: a guard is written once for each alternative, with the same places.
        for place in std::mem::take(&mut self.were_taken) {
            self.taken.remove(&place);
        }
        let (mut count, mut places) = (0, vec![]);
        self.code.each_operand(inst, |op| {
            count += 1;
            match op.view() {
                _ if op == Operand::NOTHING => {}
                View::Copy(place) => places.push((op, place, How::Read)),
                View::Move(place) => places.push((op, place, How::Move)),
                View::Value(_) | View::Const(_) => {}
            }
        });
        if count < 2 && !matches!(inst.op, Op::Store | Op::Join) {
            return;
        }
        for (op, place, how) in places {
            if self.taken.contains_key(&place) {
                continue;
            }
            let spot = Spot::Place(place, token_of(spot));
            self.point(spot);
            let of = self.code.places[place.index()];
            self.does(how, of, spot);
            self.takes(op, place, of);
            self.were_taken.push(place)
        }
    }
    /// The value of the place lies in a temporary from here on.
    fn takes(&mut self, op: Operand, id: PlaceId, place: Place) {
        let from = self.place_type(place);
        let from = self.typed_place(place, from);
        let from = self.typed(op, from);
        let erased = self.r.asker.terms.erase(from);
        let ty = self.r.renew(erased);
        self.r.flows(from, ty, Some(self.at), Why::Passed);
        let var = self.r.new_var(ty, Some(self.at));
        self.r.log.mention(var.0, self.at.0, true);
        self.taken.insert(id, (ty, var));
    }
    fn type_(&mut self, tell: Tell) {
        match tell {
            Tell::Typed(local, ty) => {
                let ty = self.written_type(ty.term());
                let own = self.shared.locals[local.index()];
                self.r.relate(own, ty, Variance::Invariant, None, Why::Written)
            }
            Tell::Valued(op, ty) => {
                let ty = self.written_type(ty.term());
                self.valued.entry(op.bits()).or_default().push(ty)
            }
            Tell::ValuedAt(place, ty) => {
                let ty = self.written_type(ty.term());
                self.valued_places.push((place, ty))
            }
            Tell::Mention(place) => {
                self.point(Spot::Token(0));
                self.is_used(place.local)
            }
            Tell::Named(PathTo::Callee(id), part, ty) => self.named.entry(id).or_default().push((part, ty.term())),
            Tell::Named(PathTo::Value(op), part, ty) => {
                self.named_values.entry(op.bits()).or_default().push((part, ty.term()))
            }
            _ => {}
        }
    }
    fn begins(&mut self, local: LocalId, scope: LiveScope) {
        self.alive.begin(local, scope)
    }
    pub fn vars(&mut self, local: LocalId) -> Option<Vars> {
        if self.code.locals[local.index()].owner != self.id {
            return None;
        }
        if let Some(known) = self.vars.get(&local) {
            return Some(*known);
        }
        let ty = self.shared.locals[local.index()];
        let used = self.r.new_var(ty, None);
        let mut dropped = None;
        let needed = self.r.needed_by_drop(ty);
        if !needed.is_empty() {
            let nothing = self.r.asker.terms.make(Kind::Tuple, &[]);
            let var = self.r.new_var(nothing, None);
            for region in needed.into_iter().flat_map(|term| self.r.regions_in(term)).collect::<Vec<_>>() {
                self.r.belongs(region, var)
            }
            dropped = Some(var)
        }
        let vars = Vars { used, dropped };
        self.vars.insert(local, vars);
        Some(vars)
    }
    fn is_used(&mut self, local: LocalId) {
        if let Some(vars) = self.vars(local) {
            self.r.log.mention(vars.used.0, self.at.0, false)
        }
    }
    /// Whatever was in it, nobody asks for that any more.
    pub fn is_gone(&mut self, local: LocalId) {
        if let Some(vars) = self.vars(local) {
            for var in [Some(vars.used), vars.dropped].into_iter().flatten() {
                self.r.log.mention(var.0, self.at.0, true)
            }
        }
    }
    fn is_dropped(&mut self, place: Place) {
        if let Some(Vars { dropped: Some(var), .. }) = self.vars(place.local) {
            self.r.log.mention(var.0, self.at.0, false)
        }
    }
    /// What a constant leaves behind lasts for ever, and so does the value of a call there: rustc makes that a constant
    /// of its own. If it must not, as it has something to drop, that is an error of another kind.
    // TODO not behind an `if`: there rustc says E0716.
    fn lasts(&self, local: LocalId) -> bool {
        // In a `const { .. }`: what is still there at its end, and not what a statement in it has left behind.
        if self.f.is_constant && self.id.index() > 0 {
            return self.is_over;
        }
        let is_constant = self.row.owner == Owner::Const && self.id.index() == 0;
        is_constant && (self.is_over || self.code.locals[local.index()].name.is_none())
    }
    fn event(&mut self, access: Access, place: Place, spot: Spot, own: Option<usize>) {
        if access == Access::Dropped && self.lasts(place.local) {
            return;
        }
        let at = self.at;
        let lens = self.lengths(place);
        self.events.push(Event { access, place, lens, at, spot, own })
    }
    pub fn activated(&mut self, loan: usize, at: Point, _: Spot) {
        let Loan { place, spot, .. } = self.loans[loan];
        debug_assert_eq!(at, self.at);
        self.event(Access::Activated, place, spot, Some(loan))
    }
    fn does(&mut self, how: How, place: Place, spot: Spot) {
        // How many elements there are is no part of them.
        if self.asks_length && how == How::Read {
            return self.is_used(place.local);
        }
        let access = match how {
            How::Read => Access::Copied,
            How::Move => Access::Moved,
            How::Lend(Borrow::Shared | Borrow::RawConst) | How::Capture(By::Ref) => Access::LentShared,
            How::Lend(Borrow::TwoPhase) => Access::Reserved,
            How::Lend(Borrow::Mut | Borrow::RawMut) => Access::LentMut,
            How::Capture(_) => match self.made.last().map(|loan| self.loans[*loan].how) {
                Some(Lent::Unique) => Access::LentUnique,
                _ => Access::LentMut,
            },
            How::Write => {
                self.event(Access::Assigned, place, spot, None);
                if std::mem::take(&mut self.was_there) {
                    return;
                }
                if place.len == 0 {
                    self.is_gone(place.local)
                } else if self.leads_away(place) {
                    self.is_used(place.local)
                }
                return self.indexes(place);
            }
            How::Drop => {
                if let Some(is_replaced) = self.drops {
                    self.event(if is_replaced { Access::Replaced } else { Access::Dropped }, place, spot, None);
                    self.is_dropped(place)
                }
                return;
            }
        };
        let own = match how {
            How::Lend(_) | How::Capture(_) => self.made.pop(),
            _ => None,
        };
        self.event(access, place, spot, own);
        self.is_used(place.local);
        if how == How::Read {
            self.must_be_copy(place)
        }
        self.indexes(place)
    }
    /// `impl Copy for A<'static>`: what is copied may have to live longer.
    fn must_be_copy(&mut self, place: Place) {
        let ty = self.place_type(place);
        if self.r.has_lifetimes(ty) && !matches!(self.r.asker.terms.kind(ty), Kind::Ref(_)) {
            self.r.is_copy(ty, self.at)
        }
    }
    /// To write there, the way has to be read.
    fn leads_away(&self, place: Place) -> bool {
        self.code.projs[place.from as usize..][..place.len as usize].contains(&Proj::Deref)
    }
    fn indexes(&mut self, place: Place) {
        for n in 0..place.len as usize {
            if let Proj::Index(op) = self.code.projs[place.from as usize + n]
                && let View::Copy(index) = op.view()
            {
                let index = self.code.places[index.index()];
                self.is_used(index.local)
            }
        }
    }
    fn ends(&mut self, local: LocalId, spot: Spot) {
        if self.lasts(local) {
            return;
        }
        self.event(Access::Ended, Place { local, from: 0, len: 0 }, spot, None);
        self.is_gone(local)
    }
    /// Nothing comes behind this but a panic, by which all variables end, or a loop that has no other end. What is lent
    /// for longer than the function is wrong even so. rustc has edges to such an end everywhere.
    fn is_torn_down(&mut self, spot: Spot) {
        let way = self.graph.open_way();
        self.point(spot);
        for local in self.alive.all() {
            self.event(Access::Ended, Place { local, from: 0, len: 0 }, spot, None)
        }
        self.graph.end_way(way)
    }
    /// Notes whether there would be something to drop if nobody called it again, but for what it was given.
    pub fn rests(&mut self, rest: &Rest) {
        let ty = self.closure_type(self.id);
        let Kind::Coroutine(id) = self.r.asker.terms.kind(ty) else {
            return;
        };
        let drops = &self.f.drops;
        let mut chain =
            std::iter::successors(rest.drops, |id| drops[id.0 as usize].next).map(|id| drops[id.0 as usize]);
        let is_own = |node: DropNode| {
            let local = self.code.places[node.place.index()].local;
            node.state != DropState::Empty && self.code.locals[local.index()].owner == self.id
        };
        if chain.any(is_own) && !self.r.resting.contains(&id) {
            self.r.resting.push(id)
        }
    }
    /// What was moved into a coroutine, or into a closure that is called once, ends with it.
    fn captures_end(&mut self, spot: Spot) {
        let is_once = self.f.kind == Some(ClosureKind::FnOnce) || self.f.coroutine.is_some();
        if !is_once || self.f.whole.is_some() || self.id.index() == 0 {
            return;
        }
        for capture in self.f.captures.iter().filter(|capture| capture.by == By::Move) {
            self.point(spot);
            let place = self.code.places[capture.place.index()];
            self.event(Access::Ended, place, spot, None)
        }
    }
    /// Drops the first ones of the chain, and each variable ends right after its drop.
    fn leave(&mut self, leaves: Option<Leaves>, ends: Vec<LocalId>, spot: Spot) {
        self.point(spot);
        let mut ends = ends.into_iter().peekable();
        let Leaves { chain, count } = leaves.unwrap_or(Leaves { chain: None, count: 0 });
        let drops = &self.f.drops;
        let chain = std::iter::successors(chain, |id| drops[id.0 as usize].next).take(count);
        for node in chain.map(|id| drops[id.0 as usize]).collect::<Vec<_>>() {
            let place = self.code.places[node.place.index()];
            if ends.clone().any(|local| local == place.local) {
                while let Some(before) = ends.next_if(|local| *local != place.local) {
                    self.point(spot);
                    self.ends(before, spot)
                }
            }
            // The future of an `async` closure takes along what that holds.
            let is_taken = self.f.whole.is_some() && self.capture_of(place).is_some();
            if node.state != DropState::Empty && !is_taken {
                self.point(spot);
                self.event(Access::Dropped, place, spot, None);
                self.is_dropped(place)
            }
        }
        for local in ends {
            self.point(spot);
            self.ends(local, spot)
        }
    }
}

fn token_of(spot: Spot) -> u32 {
    match spot {
        Spot::Token(tok) | Spot::Place(_, tok) => tok,
        Spot::Text(_) => 0,
    }
}
