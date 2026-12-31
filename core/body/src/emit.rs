//! Writing instructions: values, places, scopes, labels, and what is noted for later.

use crate::check::{Check, Late, LateBorrow, LateCopy, Sides};
use crate::code::open::{Const, FnCode, Inst, Local};
use crate::code::*;
use crate::coerce::Adj;
use crate::coroutine::Resting;
use crate::door::Door;
use crate::drops::Piece;
use crate::facts::Adjust;
use crate::items::{Def, Qualities, TraitId};
use crate::paths::PathId;
use crate::problem::Wrong;
use crate::solve::Tri;
use crate::told::{Level, TellId, Telling};
use crate::types::{Ty, TyKind, Tys};
use crate::write::ListAt;
use derust_traits::term::{Flags, FnHeader, Kind as TermKind, Primitive};

id_or_none!(
    /// A scope that is open, counted from the outermost one of the function.
    ScopeNo,
    /// An entry of `Facts::exprs`.
    ExprFact,
    /// An entry of `Facts::calls`.
    CallFact,
    /// A call of `deref` or `index` on the way to a place.
    OverId,
);

/// What reading an expression gives.
#[derive(Clone, Copy, Debug)]
pub struct Val {
    pub ty: Ty,
    pub is: Is,
    /// Its entry in the facts, if there are facts.
    pub fact: Option<ExprFact>,
    /// Its tokens.
    pub first: u32,
    pub last: u32,
    /// It is written as a place, so it may be assigned to, even if it is wrong.
    pub place: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Is {
    Op(Operand),
    /// Nothing is written until its use is known.
    Place(Pl),
    /// What this reference or raw pointer leads to, and its type.
    Behind(Operand, Ty),
}

/// A place while it is read. Its projections are at the end of the list or shared with a longer one.
#[derive(Clone, Copy, Debug)]
pub struct Pl {
    pub local: LocalId,
    pub from: u32,
    pub len: u32,
    /// The last call on the way that is `deref` or `deref_mut`, `index` or `index_mut`, by the use of the place.
    pub over: Option<OverId>,
}

/// Such a call: written for reading, changed in place if the use is to write.
pub struct Over {
    f: ClosureId,
    borrow: Option<InstId>,
    call: Option<InstId>,
    callee: CalleeId,
    temp: LocalId,
    index: bool,
    /// The one before it on the way.
    before: Option<OverId>,
    fact: Fact,
    /// The fact of what is borrowed for it, for an index.
    borrowed: Fact,
    mutable: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Fact {
    None,
    Adjust(ExprFact, u32),
    Call(CallFact),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How {
    Read,
    Mut,
    /// By value; the type says whether that moves.
    Value(Ty),
    /// Called, a closure or the like: as its kind says.
    Call(Ty),
    /// Captured by a closure within this one: as that one does.
    Capture(By),
}

/// A use of a variable of a function around the closure.
#[derive(Clone, Copy, Debug)]
pub struct Use {
    pub place: PlaceId,
    pub how: How,
}

/// `own`: of an expression that is all of its scope, as the last one of a block.
pub struct Wait {
    pub op: Operand,
    pub ty: Ty,
    pub done: bool,
    own: bool,
}

#[derive(Clone, Copy)]
/// `operand`: it waits for others, so it goes before the temporaries of the statement, also those that come later.
pub struct Sched {
    pub local: LocalId,
    operand: bool,
}

/// Something that changes what is there, or what looks at it. `depth`: how many scopes are around that scope.
#[derive(Clone, Copy, Debug)]
pub enum What {
    /// The value of a path is there now, or gone.
    Full(PathId),
    Empty(PathId),
    /// This instruction may panic, or leaves the scope or the function.
    Look(InstId),
    /// This instruction drops the path; `stored`: the next one puts another value there.
    Drop {
        path: PathId,
        inst: InstId,
        stored: bool,
    },
    /// The scope at `depth` drops the path when it ends, before all that it had before.
    Enter {
        path: PathId,
        depth: u32,
    },
    /// No scope drops it any longer.
    Leave(PathId),
    /// The closure is made, and takes what it captures.
    Capture(ClosureId),
    /// The path is called; gone if this closure, which it is, is `FnOnce`.
    Call(PathId, ClosureId),
    /// The state that counts for the label begins.
    Open {
        label: LabelId,
        depth: u32,
    },
    /// The same: it is that of another label.
    Like {
        label: LabelId,
        like: LabelId,
    },
    /// Control goes to the label.
    Edge(LabelId),
    /// The label is here; `from_above`: control also comes from what stands before it.
    Place {
        label: LabelId,
        from_above: bool,
    },
    /// The label is here, and control will come back.
    Loop {
        label: LabelId,
        depth: u32,
    },
    /// Nothing about drops: see `told.rs`.
    Told(TellId),
}

/// How much was written of a function.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Position {
    pub inst: u32,
    pub event: u32,
}

/// Instructions that run elsewhere than they stand, and the events that belong to them.
#[derive(Clone, Copy)]
pub struct Moved {
    pub insts: Piece,
    pub events: Piece,
}

impl Moved {
    /// Where it runs, and where it stands from and to.
    pub fn positions(&self) -> [Position; 3] {
        let Moved { insts, events } = self;
        [(insts.at, events.at), (insts.from, events.from), (insts.to, events.to)]
            .map(|(inst, event)| Position { inst, event })
    }
    /// What stands at `from..to` runs at `at`.
    pub fn new(at: Position, from: Position, to: Position) -> Moved {
        Moved {
            insts: Piece { at: at.inst, from: from.inst, to: to.inst },
            events: Piece { at: at.event, from: from.event, to: to.event },
        }
    }
}

#[derive(Clone, Copy)]
pub struct LabelInfo {
    pub used: bool,
}

/// `'a` before a loop or block, or behind `break`.
#[derive(Clone, Copy)]
pub struct LoopName {
    pub sym: crate::token::Symbol,
    pub mark: crate::token::Mark,
    /// Its token.
    pub at: u32,
}
/// What a `Breakable` is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Leaves {
    Loop,
    /// One with a label.
    Block,
    /// `try { .. }`, by `?`.
    Try,
}
/// Where `break` and `continue` go.
pub struct Breakable {
    pub name: Option<LoopName>,
    pub end: LabelId,
    pub next: Option<LabelId>,
    pub merge: Option<Merge>,
    pub what: Leaves,
    pub broken: bool,
    /// Of a `while`, as long as its condition is read.
    pub in_condition: bool,
    /// Of a `for`: where it goes when there is no next one, and how much was scheduled there.
    pub way_out: Option<(LabelId, Level)>,
}

/// Several values that become one: arms, `break`, `return`. rustc: `CoerceMany`.
pub struct Merge {
    pub want: Ty,
    pub now: Option<Ty>,
    pub pushed: u32,
    /// No earlier value was changed in a way that cannot be changed again.
    pub plain: bool,
    pub join: Option<JoinId>,
    pub local: LocalId,
    /// The value, while only one goes to the join. What comes of a single arm is a constant if that value is.
    only: Option<Operand>,
    pub end: LabelId,
    /// Earlier values that a later one made into something that `Join::changes` cannot say.
    pub levels: Vec<(LabelId, LocalId, Ty, Adj)>,
    pub failed: bool,
    /// The facts of the values, if there are facts.
    pub facts: Vec<ExprFact>,
}

/// How a closure takes the variables around it that it names.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Takes {
    #[default]
    AsUsed,
    /// `move`
    ByValue,
    /// Of the block that is all of an `async move` closure: by value if it uses up one of them. Else it refers to what
    /// the closure holds.
    ByValueIfAny,
}
impl Takes {
    pub fn of(is_move: bool) -> Takes {
        if is_move {
            Takes::ByValue
        } else {
            Takes::AsUsed
        }
    }
}

/// The function or closure that is written now.
#[derive(Default)]
pub struct FnCx {
    pub id: ClosureId,
    /// The function around it.
    pub parent: ClosureId,
    pub code: FnCode,
    pub live: bool,
    /// rustc's `Diverges`: what came before never ends, so a block without a value has type `!`.
    pub diverges: bool,
    /// The same when the last expression was done, but for what this gives itself.
    pub parts_diverge: bool,
    /// It was told that something behind that is never reached.
    pub told_unreached: bool,
    pub waits: Vec<Wait>,
    /// Which of them are moves out of a place, not written yet.
    pub moves: Vec<u32>,
    pub flushed: usize,
    pub flushed_drops: usize,
    pub moving: bool,
    pub sched: Vec<Sched>,
    pub marks: Vec<Level>,
    /// Scopes whose temporaries live as long as those of another one.
    pub passed_on: Vec<(ScopeNo, ScopeNo)>,
    pub telling: Telling,
    pub labels: Vec<LabelInfo>,
    /// The number of instructions when the last label was put.
    pub last_label: u32,
    pub breaks: Vec<Breakable>,
    pub ret: Option<Ty>,
    pub ret_merge: Option<Merge>,
    pub events: Vec<What>,
    pub moved: Vec<Moved>,
    pub uses: Vec<Use>,
    /// Where `borrow_for_call` has lent a constant for ever, and the temporary that it lies in as well.
    pub of_constants: Vec<(InstId, PlaceId)>,
    /// Of a constant or static: the scope whose temporaries are never dropped, as its value may refer to them.
    pub forever: Option<ScopeNo>,
    /// What the values have that it gives. Only of a constant.
    pub has: Qualities,
    pub mentions: Vec<LocalId>,
    /// What a closure of an edition before 2021 takes though it does nothing with it, as in `let _ = x;`.
    pub named: Vec<LocalId>,
    pub outer_paths: Vec<(LocalId, PathId)>,
    pub takes: Takes,
    /// What it takes by value whatever is done with it: the parameters of an `async` fn or closure.
    pub params: Vec<LocalId>,
    /// If it is a coroutine.
    pub resting: Option<Resting>,
}

impl FnCx {
    /// As new, but the lists keep their memory.
    pub fn clear(&mut self) {
        // All fields by name: a new one cannot be forgotten.
        let FnCx {
            id,
            parent,
            code,
            live,
            diverges,
            parts_diverge,
            told_unreached,
            waits,
            moves,
            flushed,
            flushed_drops,
            moving,
            sched,
            marks,
            passed_on,
            telling,
            labels,
            last_label,
            breaks,
            ret,
            ret_merge,
            events,
            moved,
            uses,
            of_constants,
            forever,
            has,
            mentions,
            named,
            outer_paths,
            takes,
            params,
            resting,
        } = self;
        code.clear();
        waits.clear();
        moves.clear();
        sched.clear();
        marks.clear();
        passed_on.clear();
        telling.clear(crate::told::Tells::Nothing);
        labels.clear();
        breaks.clear();
        events.clear();
        moved.clear();
        uses.clear();
        of_constants.clear();
        (*forever, *has) = (None, Qualities::default());
        mentions.clear();
        named.clear();
        outer_paths.clear();
        params.clear();
        (*id, *parent, *live, *diverges, *moving) = (ClosureId(0), ClosureId(0), false, false, false);
        (*parts_diverge, *told_unreached) = (false, false);
        *takes = Takes::AsUsed;
        (*flushed, *flushed_drops, *last_label) = (0, 0, 0);
        (*ret, *ret_merge, *resting) = (None, None, None);
    }
}

impl<'w, W: Door> Check<'w, '_, W> {
    // Instructions.

    pub fn unit(&mut self) -> Operand {
        self.constant(self.sol.ty.plain.unit, Const::Empty)
    }
    pub fn constant(&mut self, ty: Ty, value: Const) -> Operand {
        self.s.out.consts.push((ty, value));
        Operand::constant(ConstIx::new(self.s.out.consts.len() - 1))
    }

    /// Writes out operands that wait, before something can change them.
    pub fn flush_waits(&mut self) {
        while self.s.f.flushed < self.s.f.waits.len() {
            self.write_out(self.s.f.flushed);
            self.s.f.flushed += 1;
        }
        self.s.f.flushed_drops = self.s.f.flushed;
        self.s.f.moves.clear();
    }
    /// The same only for what must be dropped if a panic comes.
    pub fn flush_drops(&mut self) {
        while self.s.f.flushed_drops < self.s.f.waits.len() {
            let i = self.s.f.flushed_drops;
            let Wait { op, ty, .. } = self.s.f.waits[i];
            let may_drop = match op.view() {
                View::Copy(_) => false,
                View::Const(_) => self.constant_drops(op, ty),
                View::Value(_) | View::Move(_) => true,
            };
            if may_drop {
                self.write_out(i)
            }
            self.s.f.flushed_drops += 1;
        }
    }
    /// Has a constant something to drop? `None` has not, whatever its type is.
    fn constant_drops(&mut self, op: Operand, ty: Ty) -> bool {
        self.sol.drops(ty) != Tri::No && self.value_has(op).drops
    }
    fn write_out(&mut self, i: usize) {
        let Wait { op, ty, done, own } = self.s.f.waits[i];
        if done || !self.s.f.live {
            return;
        }
        let new = match op.view() {
            View::Const(_) if !self.constant_drops(op, ty) => op,
            View::Copy(_) => Operand::result(Some(self.write(Inst { a: op.bits(), ..Inst::of(Op::Use, ty) }))),
            View::Value(_) if self.sol.drops(ty) == Tri::No => op,
            view => {
                if let View::Move(place) = view
                    && self.is_loose(place)
                {
                    // The place of a join: it stays there.
                    self.begin_life(self.s.out.places[place.index()].local, None);
                    self.schedule(self.s.out.places[place.index()].local, true, None);
                    self.mark_operand(own);
                    self.s.f.waits[i].done = true;
                    return;
                }
                // One without a size can't be anywhere else: it stays until it is moved.
                if matches!(view, View::Move(_)) && self.lacks_size(ty) {
                    return;
                }
                let local = self.new_local(ty, None);
                let place = self.place_id(Pl::of(local));
                self.begin_life(local, None);
                self.write(Inst { a: place.0, b: op.bits(), ..Inst::of(Op::Store, ty) });
                self.schedule(local, true, None);
                self.mark_operand(own);
                Operand::moved(place)
            }
        };
        // BACK: an operand that waits is written out before something can change it; until then nothing was.
        self.s.f.waits[i] = Wait { op: new, ty, done: true, own };
    }
    pub fn lacks_size(&mut self, ty: Ty) -> bool {
        let ty = self.sol.ty.resolve(ty);
        !self.sol.ty.a.terms.has(ty, Flags::VAR.or(Flags::ERROR))
            && !self.sol.ty.a.is_plainly_sized(ty, self.sol.env)
            && self.sol.has(ty, self.sol.lang.sized) == Tri::No
    }
    /// The place of a join that nothing drops yet.
    fn is_loose(&self, place: PlaceId) -> bool {
        let Place { local, len, .. } = self.s.out.places[place.index()];
        len == 0 && self.s.loose[local.index()] && self.s.path[local.index()].is_none()
    }
    /// Puts an operand on the stack of those that wait for others to be read.
    pub fn wait(&mut self, op: Operand, ty: Ty) {
        if let View::Move(place) = op.view()
            && !self.is_loose(place)
        {
            self.s.f.moves.push(self.s.f.waits.len() as u32)
        }
        self.s.f.waits.push(Wait { op, ty, done: false, own: self.owns });
    }
    pub fn unwait(&mut self) -> Operand {
        let from = self.end_wait(1);
        let op = self.s.f.waits[from].op;
        self.s.f.waits.truncate(from);
        op
    }
    /// The last `count` operands, in order.
    pub fn unwait_many(&mut self, count: usize) -> Vec<Operand> {
        let from = self.end_wait(count);
        self.s.f.waits.drain(from..).map(|wait| wait.op).collect()
    }
    /// The same as a list of operands.
    pub fn unwait_list(&mut self, count: usize) -> ListAt {
        let from = self.end_wait(count);
        let at = ListAt(self.s.out.lists.len() as u32);
        self.s.out.lists.extend(self.s.f.waits.drain(from..).map(|wait| wait.op));
        at
    }
    /// The last `count` operands need not be held any longer. Says where they stand.
    fn end_wait(&mut self, count: usize) -> usize {
        let from = self.s.f.waits.len() - count;
        self.s.f.flushed = self.s.f.flushed.min(from);
        while self.s.f.moves.last().is_some_and(|i| *i as usize >= from) {
            self.s.f.moves.pop();
        }
        self.s.f.flushed_drops = self.s.f.flushed_drops.min(from);
        for i in (from..from + count).rev() {
            let Wait { op, done, .. } = self.s.f.waits[i];
            if let View::Move(place) = op.view() {
                self.s.f.moving = true;
                if done {
                    self.leave_temp(self.s.out.places[place.index()].local)
                }
            }
        }
        from
    }
    /// A temporary that held an operand gives it away.
    fn leave_temp(&mut self, local: LocalId) {
        let Some(path) = self.s.path[local.index()] else {
            return;
        };
        self.event(What::Empty(path));
        // Nothing came after it in this scope: it need not be known any longer.
        if self.s.f.sched.len() as u32 > self.scope_level().sched
            && let Some(last) = self.s.f.sched.last()
            && last.local == local
        {
            self.unschedule()
        }
    }
    pub fn list(&mut self, ops: &[Operand]) -> ListAt {
        let at = ListAt(self.s.out.lists.len() as u32);
        self.s.out.lists.extend_from_slice(ops);
        at
    }

    // Locals and places.

    pub fn new_local(&mut self, ty: Ty, name: Option<crate::token::Symbol>) -> LocalId {
        self.s
            .out
            .locals
            .push(Local { ty, owner: self.s.f.id, name, mutable: false, at: 0 });
        self.s.path.push(None);
        self.s.loose.push(false);
        self.s.holds.push(Operand::NOTHING);
        LocalId::new(self.s.out.locals.len() - 1)
    }
    pub fn place_id(&mut self, pl: Pl) -> PlaceId {
        self.s.out.places.push(Place { local: pl.local, from: pl.from, len: pl.len });
        PlaceId::new(self.s.out.places.len() - 1)
    }
    pub fn project(&mut self, pl: Pl, proj: Proj) -> Pl {
        let projs = &mut self.s.out.projs;
        let mut from = pl.from;
        if pl.len == 0 {
            from = projs.len() as u32
        } else if (pl.from + pl.len) as usize != projs.len() {
            from = projs.len() as u32;
            projs.extend_from_within(pl.from as usize..(pl.from + pl.len) as usize);
        }
        projs.push(proj);
        Pl { from, len: pl.len + 1, ..pl }
    }
    pub fn proj_ty(&mut self, ty: Ty, proj: Proj) -> Ty {
        match (self.sol.ty.kind(ty), proj) {
            (TyKind::Ref { to, .. } | TyKind::Ptr { to, .. }, Proj::Deref) => to,
            (TyKind::Adt(_, tys), Proj::Deref) => self.sol.ty.item(tys, 0),
            (TyKind::Tuple(tys), Proj::Field { field, .. }) if field < tys.len => self.sol.ty.item(tys, field),
            (TyKind::Adt(adt, tys), Proj::Field { variant, field }) => {
                match self
                    .sol
                    .adt(adt)
                    .variants
                    .get(variant as usize)
                    .and_then(|v| v.fields.get(field as usize))
                {
                    Some(field) => self.sol.inst(field.ty.erased, tys),
                    None => self.sol.ty.error(),
                }
            }
            (TyKind::Array(of, _) | TyKind::Slice(of), Proj::Index(_) | Proj::At { .. }) => of,
            _ => ty,
        }
    }

    /// The path of a place that this function owns; `None` for what is behind a reference, or needs no drop.
    pub fn path_of(&mut self, pl: Pl) -> Option<PathId> {
        let local = pl.local;
        let mut path = if self.s.out.locals[local.index()].owner == self.s.f.id {
            self.s.path[local.index()]?
        } else {
            match self.s.f.outer_paths.iter().find(|(l, _)| *l == local) {
                Some((_, path)) => *path,
                None => {
                    let path = self.s.paths.add_root(local);
                    self.s.f.outer_paths.push((local, path));
                    path
                }
            }
        };
        let mut ty = self.s.out.locals[local.index()].ty;
        for i in pl.from..pl.from + pl.len {
            let proj = self.s.out.projs[i as usize];
            let kind = self.sol.ty.kind(ty);
            let coarse = match (kind, proj) {
                (TyKind::Ref { .. } | TyKind::Ptr { .. }, _) | (_, Proj::Index(_)) => return None,
                (TyKind::Adt(adt, _), Proj::Field { .. }) => self.sol.adt(adt).is_enum,
                (_, Proj::At { .. } | Proj::Sub { .. }) => true,
                _ => false,
            };
            let of = ty;
            ty = self.proj_ty(ty, proj);
            let known = self.s.paths.len();
            path = self.s.paths.part(path, proj, coarse);
            if self.s.paths.len() > known
                && let Proj::Field { variant, .. } = proj
                && self.sol.drops(ty) != Tri::No
            {
                self.s.paths[path].fields = self.fields_that_drop(of, variant)
            }
        }
        self.sol.s.fresh.clear();
        Some(path)
    }
    fn fields_that_drop(&mut self, of: Ty, variant: u32) -> u32 {
        let tys: Vec<Ty> = match self.sol.ty.kind(of) {
            TyKind::Adt(adt, args) if !self.is_box(of) => {
                let fields = &self.sol.adt(adt).variants[variant as usize].fields;
                fields.iter().map(|field| self.sol.inst_only(field.ty.erased, args)).collect()
            }
            TyKind::Tuple(tys) => self.sol.ty.list(tys).to_vec(),
            _ => Vec::new(),
        };
        tys.into_iter().map(|ty| u32::from(self.sol.drops(ty) != Tri::No)).sum()
    }
    pub fn event(&mut self, what: What) {
        if self.s.f.live {
            self.s.f.events.push(what)
        }
    }

    /// Notes that a closure uses a variable of a function around it.
    pub fn note_use(&mut self, pl: Pl, place: PlaceId, how: How) {
        if self.s.out.locals[pl.local.index()].owner != self.s.f.id {
            self.s.f.uses.push(Use { place, how })
        }
    }

    // Values.

    pub fn val(&self, ty: Ty, is: Is) -> Val {
        Val { ty, is, fact: None, first: self.at, last: self.at, place: false }
    }
    pub fn unit_val(&mut self) -> Val {
        let op = self.unit();
        self.val(self.sol.ty.plain.unit, Is::Op(op))
    }
    pub fn error_val(&mut self) -> Val {
        let ty = self.sol.ty.error();
        self.val(ty, Is::Op(Operand::NOTHING))
    }
    pub fn value(&self, ty: Ty, op: Operand) -> Val {
        self.val(ty, Is::Op(op))
    }

    /// The value itself, moved or copied.
    pub fn use_val(&mut self, val: Val) -> Operand {
        let pl = match val.is {
            Is::Op(op) => return op,
            Is::Behind(..) => self.place(val, None),
            Is::Place(pl) => pl,
        };
        let place = self.place_id(pl);
        self.tell_spot(place, val.first);
        self.note_use(pl, place, How::Value(val.ty));
        match self.sol.is_copy(val.ty) {
            Tri::Yes => {
                // It is read now, though the instruction that uses it may come behind others.
                if self.tells_here() && self.s.out.projs[pl.from as usize..][..pl.len as usize].contains(&Proj::Deref) {
                    self.tell_taken(place)
                }
                Operand::copy(place)
            }
            is => {
                self.s.f.moving = true;
                if let Some(path) = self.path_of(pl) {
                    self.event(What::Empty(path));
                }
                if is == Tri::No {
                    return Operand::moved(place);
                }
                // Copy or move is told later: the operand is where it can be changed. If it moves, parts of it must
                // have been read before: `S { count: self.count, of: self }`.
                self.flush_waits();
                let op = self.emit_use(val.ty, Operand::moved(place));
                // BACK: copy or move, of a type not yet known.
                if let Some(inst) = op.inst() {
                    self.s.late.push(Late::Copy(LateCopy { f: self.s.f.id, inst, ty: val.ty }))
                }
                op
            }
        }
    }

    /// Makes a place of a value. A temporary lives in scope `hold`, or in the innermost one.
    pub fn place(&mut self, val: Val, hold: Option<ScopeNo>) -> Pl {
        let hold = hold.or_else(|| self.temps_of(self.scope()));
        match val.is {
            Is::Place(pl) => pl,
            Is::Op(op) => {
                if let View::Move(place) = op.view()
                    && self.is_loose(place)
                {
                    // The place of a join will do.
                    let local = self.s.out.places[place.index()].local;
                    self.s.f.moving = false;
                    self.begin_life(local, hold);
                    if self.sol.drops(val.ty) != Tri::No {
                        self.schedule_temp(local, hold)
                    }
                    return Pl::of(local);
                }
                let local = self.new_local(val.ty, None);
                self.begin_life(local, hold);
                let pl = Pl::of(local);
                let place = self.place_id(pl);
                self.emit_store(val.ty, place, op);
                self.s.holds[local.index()] = op;
                if self.sol.drops(val.ty) != Tri::No {
                    self.schedule_temp(local, hold)
                }
                pl
            }
            Is::Behind(op, ty) => {
                let local = self.new_local(ty, None);
                self.begin_life(local, hold);
                let place = self.place_id(Pl::of(local));
                self.emit_store(ty, place, op);
                self.s.holds[local.index()] = op;
                self.project(Pl::of(local), Proj::Deref)
            }
        }
    }

    /// `&place`, `&mut place`.
    pub fn borrow(&mut self, val: Val, kind: Borrow, hold: Option<ScopeNo>) -> Val {
        let mutable = !matches!(kind, Borrow::Shared | Borrow::RawConst);
        let raw = matches!(kind, Borrow::RawConst | Borrow::RawMut);
        let ty = if raw {
            self.sol.ty.make(TyKind::Ptr { mutable, to: val.ty })
        } else {
            self.sol.ty.make_ref(mutable, val.ty)
        };
        let is = match val.is {
            // `&*p` of a raw pointer stays a borrow: whether the pointer is a good one may be checked there.
            Is::Behind(op, from)
                if !raw
                    && !matches!(self.sol.ty.kind(from), TyKind::Ptr { .. })
                    && (!mutable || self.leads_to_mut(op, from)) =>
            {
                Is::Op(op)
            }
            // Of `&mut`, only the empty array lives for ever.
            Is::Op(op)
                if (!mutable
                    || matches!(self.sol.ty.kind(val.ty), TyKind::Array(_, len)
                        if self.sol.ty.len_of(len) == Some(0)))
                    && let Some(at) = self.constant_behind(op, val.first) =>
            {
                Is::Op(self.constant(ty, Const::Ref(at)))
            }
            Is::Place(pl) if !mutable && let Some((at, left)) = self.constant_field(pl, val.first) => {
                if left == 0 {
                    Is::Op(self.constant(ty, Const::Ref(at)))
                } else {
                    let whole = self.s.out.consts[at.index()].0;
                    let to_whole = self.sol.ty.make_ref(false, whole);
                    let op = self.constant(to_whole, Const::Ref(at));
                    let mut within = self.place(Val { ty: whole, is: Is::Behind(op, to_whole), ..val }, hold);
                    for i in pl.from + pl.len - left..pl.from + pl.len {
                        within = self.project(within, self.s.out.projs[i as usize])
                    }
                    let place = self.place_id(within);
                    Is::Op(Operand::result(self.emit_borrow(kind, ty, place)))
                }
            }
            _ => {
                let first = val.first;
                let perhaps = match val.is {
                    Is::Op(op) if !mutable => self.constant_perhaps(op, val.ty),
                    _ => None,
                };
                let pl = self.place(val, hold);
                if mutable {
                    self.for_writing(pl.over)
                }
                let place = self.place_id(pl);
                self.tell_spot(place, first);
                self.note_use(pl, place, if mutable { How::Mut } else { How::Read });
                let borrow = self.emit_borrow(kind, ty, place);
                if let Some((of, borrow)) = perhaps.zip(borrow) {
                    self.s.late.push(Late::Borrow(LateBorrow { f: self.s.f.id, borrow, of }))
                }
                Is::Op(Operand::result(borrow))
            }
        };
        Val { ty, is, ..val }
    }
    /// Whether what this pointer leads to may be changed. If not, that is an error of the borrow checker.
    fn leads_to_mut(&mut self, op: Operand, ty: Ty) -> bool {
        match (op.view(), self.sol.ty.kind(ty)) {
            (View::Const(at), _) if let Some(mutable) = self.static_at(at) => mutable,
            (_, TyKind::Ref { mutable, .. } | TyKind::Ptr { mutable, .. }) => mutable,
            _ => true,
        }
    }
    /// The calls on the way to a place were `deref` and `index`; now they are `deref_mut` and `index_mut`.
    pub fn for_writing(&mut self, mut over: Option<OverId>) {
        while let Some(id) = over {
            let Over { f, borrow, call, callee, temp, index, before, fact, borrowed, mutable } =
                self.s.overs[id.index()];
            if mutable {
                return;
            }
            let lang = self.sol.lang;
            let of = if index { lang.index_mut } else { lang.deref_mut };
            if let Callee::Fn { args, .. } = self.s.out.callees[callee.index()]
                && self.sol.holds(of, args) == Tri::No
            {
                // rustc says nothing here: it is an error of the borrow checker that `&` leads there.
                return;
            }
            // BACK: calls of `deref` and `index` that were written become `deref_mut` and `index_mut`, when the use of
            // the place is seen.
            self.s.overs[id.index()].mutable = true;
            let id = self.sol.trait_fn(of, 0);
            if let Callee::Fn { id: was, args, .. } = self.s.out.callees[callee.index()] {
                self.s.out.callees[callee.index()] = Callee::Fn { id, args, by: None };
                debug_assert_ne!(was, id);
                self.sol.s.callees.retain(|(_, c)| *c != callee);
                self.need_trait(of, args, Some(callee))
            }
            if let Some(borrow) = borrow {
                let is_now = !self.has_ended(f);
                let of_constants = is_now.then_some(&self.s.f.of_constants);
                let of_constant = of_constants.and_then(|all| all.iter().find(|(inst, _)| *inst == borrow).copied());
                let inst = self.inst_of(f, borrow);
                if let Some((_, place)) = of_constant {
                    *inst = Inst { a: place.0, b: 0, ..Inst::of(Op::Borrow, inst.ty) }
                }
                inst.flags = Borrow::Mut as u8;
                let was = inst.ty;
                let TyKind::Ref { to, .. } = self.sol.ty.kind(was) else {
                    unreachable!("a borrow gives a reference")
                };
                let by_ref = self.sol.ty.make_ref(true, to);
                let inst = self.inst_of(f, borrow);
                inst.ty = by_ref;
                let base = PlaceId(inst.a);
                if is_now && let Some(at) = self.s.f.uses.iter().rposition(|u| u.place == base) {
                    self.s.f.uses[at].how = How::Mut
                }
            }
            let TyKind::Ref { to, .. } = self.sol.ty.kind(self.s.out.locals[temp.index()].ty) else {
                unreachable!("it holds a reference")
            };
            let ty = self.sol.ty.make_ref(true, to);
            self.s.out.locals[temp.index()].ty = ty;
            if let Some(call) = call {
                self.inst_of(f, call).ty = ty
            }
            if let Some(facts) = &mut self.facts {
                match fact {
                    Fact::None => {}
                    Fact::Adjust(fact, n) => {
                        facts.exprs[fact.index()].2[n as usize] = Adjust::Overloaded { mutable: true }
                    }
                    Fact::Call(n) => facts.calls[n.index()].1 = id,
                }
                if let Fact::Adjust(fact, n) = borrowed {
                    facts.exprs[fact.index()].2[n as usize] = Adjust::RefMut
                }
            }
            over = before;
        }
    }

    fn has_ended(&self, f: ClosureId) -> bool {
        self.s.done.get(f.index()).is_some_and(Option::is_some)
    }
    /// An instruction of a function that may have ended.
    fn inst_of(&mut self, f: ClosureId, inst: InstId) -> &mut Inst {
        if self.has_ended(f) {
            self.inst(f, inst)
        } else {
            debug_assert!(self.s.f.id == f);
            &mut self.s.f.code.insts[inst.index()]
        }
    }
    /// What is behind these calls is called, a closure of type `ty`: whether they are of `deref` or `deref_mut` hangs
    /// on its kind.
    pub fn note_call_behind(&mut self, mut over: Option<OverId>, ty: Ty) {
        while let Some(id) = over {
            let Over { f, borrow, before, .. } = self.s.overs[id.index()];
            if let Some(borrow) = borrow {
                let base = PlaceId(self.inst_of(f, borrow).a);
                if let Some(at) = self.s.f.uses.iter().rposition(|u| u.place == base) {
                    self.s.f.uses[at].how = How::Call(ty)
                }
            }
            over = before
        }
    }

    /// `&val` for a call of `deref` or `index`, which may turn out to be `&mut val`. Of a constant the `&` lives for
    /// ever, but the `&mut` is of the temporary `pl` that the constant was put in: see `for_writing`. In code that is
    /// never reached there is no instruction.
    pub fn borrow_for_call(&mut self, val: Val, pl: Pl, hold: Option<ScopeNo>) -> (Option<InstId>, Val) {
        self.flush_waits();
        let by_ref = self.borrow(val, Borrow::Shared, hold);
        let Is::Op(op) = by_ref.is else {
            unreachable!("a borrow is a value")
        };
        let own = |this: &Self, inst: InstId| {
            let place = this.s.out.places[this.s.f.code.insts[inst.index()].a as usize];
            place.local == pl.local
        };
        if !self.s.f.live {
            return (None, by_ref);
        }
        if let Some(inst) = op.inst()
            && own(self, inst)
        {
            return (Some(inst), by_ref);
        }
        let op = self.emit_use(by_ref.ty, op);
        let inst = op.inst().expect("this is reached");
        let place = self.place_id(pl);
        self.tell_spot(place, val.first);
        self.s.f.of_constants.push((inst, place));
        (Some(inst), Val { is: Is::Op(op), ..by_ref })
    }
    /// `*Deref::deref(&val)` or `*Index::index(&val, index)`; the operands of the index wait already.
    /// `borrowed`: what `&val` is, if it was written before.
    pub fn over_call(
        &mut self,
        val: Val,
        index: Option<Ty>,
        borrowed: Option<(Option<InstId>, Option<OverId>, Fact)>,
        to: Ty,
        fact: Fact,
        hold: Option<ScopeNo>,
    ) -> Val {
        let lang = self.sol.lang;
        let of = if index.is_some() { lang.index } else { lang.deref };
        let (borrow, before, base) = match borrowed {
            Some(done) => done,
            None => {
                let pl = self.place(val, hold);
                let (inst, _) = self.borrow_for_call(Val { is: Is::Place(pl), ..val }, pl, hold);
                (inst, pl.over, std::mem::replace(&mut self.over_base, Fact::None))
            }
        };
        let mut ops = vec![Operand::result(borrow)];
        let mut args = vec![val.ty];
        if let Some(index) = index {
            ops.push(self.unwait());
            if borrowed.is_some() {
                ops[0] = self.unwait()
            }
            args.push(index);
        }
        let args = self.sol.ty.make_list(&args);
        let id = self.sol.trait_fn(of, 0);
        let callee = self.new_callee(Callee::Fn { id, args, by: None });
        self.need_trait(of, args, Some(callee));
        let ty = self.sol.ty.make_ref(false, to);
        let list = self.list(&ops);
        let call = self.emit_call(ty, callee, list, ops.len() as u32);
        let temp = self.new_local(ty, None);
        self.begin_life(temp, hold.or_else(|| self.temps_of(self.scope())));
        let place = self.place_id(Pl::of(temp));
        self.emit_store(ty, place, Operand::result(call));
        self.s.overs.push(Over {
            f: self.s.f.id,
            borrow,
            call,
            callee,
            temp,
            index: index.is_some(),
            before,
            fact,
            borrowed: base,
            mutable: false,
        });
        let pl = Pl { over: Some(OverId::new(self.s.overs.len() - 1)), ..Pl::of(temp) };
        let pl = self.project(pl, Proj::Deref);
        Val { ty: to, is: Is::Place(pl), ..val }
    }
    pub fn need(&mut self, goal: Ty, callee: Option<CalleeId>) {
        let here = self.here();
        self.sol.register(goal, here, callee);
    }
    pub fn need_trait(&mut self, of: TraitId, args: Tys, callee: Option<CalleeId>) {
        let goal = self.sol.goal(of, args);
        self.need(goal, callee);
    }
    pub fn new_callee(&mut self, callee: Callee) -> CalleeId {
        self.s.out.callees.push(callee);
        CalleeId::new(self.s.out.callees.len() - 1)
    }

    /// `*val`, if its type allows that.
    pub fn deref(&mut self, val: Val, fact: Fact, hold: Option<ScopeNo>) -> Option<Val> {
        let (to, over) = self.sol.deref(val.ty)?;
        self.flush();
        if over {
            return Some(self.over_call(val, None, None, to, fact, hold));
        }
        let is = match val.is {
            Is::Op(op) if matches!(self.sol.ty.kind(val.ty), TyKind::Ref { .. } | TyKind::Ptr { .. }) => {
                Is::Behind(op, val.ty)
            }
            _ => {
                let pl = self.place(val, hold);
                Is::Place(self.project(pl, Proj::Deref))
            }
        };
        Some(Val { ty: to, is, ..val })
    }

    /// Does to a value what a coercion or a method call said.
    pub fn adjust(&mut self, val: Val, adj: Adj, to: Ty, two_phase: bool, hold: Option<ScopeNo>) -> Val {
        let fact = val.fact;
        if adj == Adj::default() {
            return Val { ty: if self.sol.ty.is_open(val.ty) { to } else { val.ty }, ..val };
        }
        if adj.never {
            if self.sol.ty.kind(to) != TyKind::Never {
                self.fact_adjust(fact, Adjust::Never);
            }
            // Where there is a value of this type, as behind a `&!`, nobody gets.
            if self.s.f.live && matches!(val.is, Is::Place(_) | Is::Behind(..)) {
                self.emit_unreachable();
                self.s.f.live = false;
            }
            return Val { ty: to, is: Is::Op(Operand::NOTHING), ..val };
        }
        let mut now = val;
        if adj.derefs == 1
            && adj.auto == Some(false)
            && !adj.raw
            && adj.last.is_none()
            && matches!(self.sol.ty.kind(val.ty), TyKind::Ref { mutable: false, .. })
            && !self.is_captured(&val)
        {
            // `&*x` is `x`.
            self.fact_adjust(fact, Adjust::Deref);
            self.fact_adjust(fact, Adjust::Ref);
            return val;
        }
        for _ in 0..adj.derefs {
            let over = !self.is_built_in_deref(now.ty);
            let n = self.fact_adjust(
                fact,
                if over {
                    Adjust::Overloaded { mutable: false }
                } else {
                    Adjust::Deref
                },
            );
            let Some(next) = self.deref(now, n, hold) else {
                return self.error_val();
            };
            now = next;
        }
        if adj.raw {
            let mutable = adj.auto == Some(true);
            self.fact_adjust(fact, Adjust::RawPointer);
            let by_ref = self.borrow(now, if mutable { Borrow::RawMut } else { Borrow::RawConst }, hold);
            // What it leads to may still lose its size.
            now = if adj.last.is_none() {
                Val { ty: to, ..by_ref }
            } else {
                by_ref
            };
        } else if let Some(mutable) = adj.auto {
            let kind = match (mutable, two_phase && adj.last.is_none()) {
                (false, _) => Borrow::Shared,
                (true, false) => Borrow::Mut,
                (true, true) => Borrow::TwoPhase,
            };
            self.fact_adjust(
                fact,
                match kind {
                    Borrow::Shared => Adjust::Ref,
                    Borrow::Mut => Adjust::RefMut,
                    Borrow::TwoPhase => Adjust::RefTwoPhase,
                    Borrow::RawConst | Borrow::RawMut => Adjust::RawPointer,
                },
            );
            now = self.borrow(now, kind, hold);
        }
        if let Some(coercion) = adj.last {
            let same = coercion == Coercion::Unsize
                && self.object_behind(now.ty).is_some_and(|of| self.object_behind(to) == Some(of));
            self.fact_adjust(
                fact,
                match coercion {
                    Coercion::Unsize => Adjust::Unsize,
                    Coercion::FnPointer => Adjust::FnPointer,
                    Coercion::ClosurePointer => Adjust::ClosurePointer,
                    Coercion::ConstPointer => Adjust::ConstPointer,
                    Coercion::UnsafePointer => Adjust::UnsafePointer,
                },
            );
            // From `dyn T + Send` to `dyn T`, nothing changes.
            now = if same {
                Val { ty: to, ..now }
            } else {
                self.convert(now, coercion, to)
            };
        }
        now
    }
    /// The trait of the object that this pointer or box leads to. `Some(None)`: an object with none but auto traits.
    fn object_behind(&self, ty: Ty) -> Option<Option<TraitId>> {
        let behind = match self.sol.ty.kind(ty) {
            TyKind::Ref { to, .. } | TyKind::Ptr { to, .. } => to,
            TyKind::Adt(_, tys) if tys.len > 0 => self.sol.ty.item(tys, 0),
            _ => return None,
        };
        match self.sol.ty.kind(behind) {
            TyKind::Dyn(of, _) => Some(of),
            _ => None,
        }
    }
    /// It is of a variable of a function around this one: how it is used tells what is captured.
    fn is_captured(&self, val: &Val) -> bool {
        matches!(val.is, Is::Place(pl) if self.s.out.locals[pl.local.index()].owner != self.s.f.id)
    }
    pub fn convert(&mut self, val: Val, coercion: Coercion, to: Ty) -> Val {
        let op = self.use_val(val);
        let inst = self.emit_coerce(coercion, to, op);
        Val { ty: to, is: Is::Op(inst), ..val }
    }
    /// `*` of it is part of the language.
    pub fn is_built_in_deref(&self, ty: Ty) -> bool {
        matches!(self.sol.ty.kind(ty), TyKind::Ref { .. } | TyKind::Ptr { .. }) || self.is_box(ty)
    }
    pub fn is_box(&self, ty: Ty) -> bool {
        matches!(self.sol.ty.kind(ty), TyKind::Adt(adt, _) if Some(adt) == self.sol.lang.box_)
    }
    /// The facts of an adjustment whose code is written in another way.
    fn fact_adjusts(&mut self, fact: Option<ExprFact>, adj: Adj, from: Ty) {
        let mut ty = from;
        for _ in 0..adj.derefs {
            let Some((to, over)) = self.sol.deref(ty) else { break };
            self.fact_adjust(
                fact,
                if over {
                    Adjust::Overloaded { mutable: false }
                } else {
                    Adjust::Deref
                },
            );
            ty = to;
        }
        self.sol.s.fresh.clear();
        if let Some(mutable) = adj.auto {
            self.fact_adjust(fact, if mutable { Adjust::RefMut } else { Adjust::Ref });
        }
        match adj.last {
            Some(Coercion::Unsize) => {
                self.fact_adjust(fact, Adjust::Unsize);
            }
            Some(Coercion::FnPointer) => {
                self.fact_adjust(fact, Adjust::FnPointer);
            }
            Some(Coercion::ClosurePointer) => {
                self.fact_adjust(fact, Adjust::ClosurePointer);
            }
            Some(Coercion::ConstPointer) => {
                self.fact_adjust(fact, Adjust::ConstPointer);
            }
            Some(Coercion::UnsafePointer) => {
                self.fact_adjust(fact, Adjust::UnsafePointer);
            }
            None => {}
        }
    }
    pub fn fact_adjust(&mut self, fact: Option<ExprFact>, adjust: Adjust) -> Fact {
        let (Some(facts), Some(fact)) = (&mut self.facts, fact) else {
            return Fact::None;
        };
        let entry = &mut facts.exprs[fact.index()];
        entry.2.push(adjust);
        Fact::Adjust(fact, entry.2.len() as u32 - 1)
    }

    // Scopes.

    pub fn open_scope(&mut self) {
        self.flush_waits();
        self.s.f.marks.push(self.level());
        self.tell_open();
    }
    pub fn scope(&self) -> ScopeNo {
        ScopeNo::new(self.s.f.marks.len() - 1)
    }
    fn depth(&self) -> u32 {
        self.s.f.marks.len().saturating_sub(1) as u32
    }

    /// From here on, the local is dropped at the end of scope `scope`, or of the innermost one.
    pub fn schedule(&mut self, local: LocalId, full: bool, scope: Option<ScopeNo>) {
        if !self.s.f.live || scope.is_some() && scope == self.s.f.forever {
            return;
        }
        let known = self.s.path[local.index()];
        let path = known.unwrap_or_else(|| self.s.paths.add_root(local));
        self.s.path[local.index()] = Some(path);
        self.event(if full { What::Full(path) } else { What::Empty(path) });
        // The scope that begins within it, if there is one.
        let inner = scope.map_or(self.s.f.marks.len(), |scope| scope.index() + 1);
        let Some(&mark) = self.s.f.marks.get(inner) else {
            self.enter(local, path);
            return;
        };
        // It goes under what was scheduled since: it lives longer.
        self.s.f.sched.insert(mark.sched as usize, Sched { local, operand: false });
        for mark in &mut self.s.f.marks[inner..] {
            mark.sched += 1
        }
        self.event(What::Enter { path, depth: inner as u32 - 1 })
    }
    /// Before edition 2024, temporaries of a block's value, and of what a `let` in a condition looks at, live as long
    /// as those of the expression around it. The innermost scope is that of such an expression, and `within` so many
    /// scopes out is that around it. `tok`: one that says of which edition it is: where the
    /// expression begins, or the end of the block.
    pub fn pass_temps_on(&mut self, within: usize, tok: u32) {
        if self.is_before_2024(tok)
            && let Some(outer) = self.scope().index().checked_sub(within)
        {
            let outer = ScopeNo::new(outer);
            let to = self.temps_of(outer).unwrap_or(outer);
            self.s.f.passed_on.push((self.scope(), to));
        }
    }
    /// Reads what has temporaries that end with it, though no scope begins: they are not passed on.
    pub fn keeping_temps<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let scope = self.scope();
        self.s.f.passed_on.push((scope, scope));
        let read = read(self);
        self.s.f.passed_on.pop();
        read
    }
    /// Is what begins at this token written in an older edition?
    pub fn is_before_2024(&self, mut tok: u32) -> bool {
        while self.s.tape.kind(tok) == crate::token::Kind::OpenNone {
            tok += 1
        }
        self.sol.door.edition_at(self.place_of(tok)) < 2024
    }
    /// Where the temporaries of this scope go, if not there.
    pub fn temps_of(&self, scope: ScopeNo) -> Option<ScopeNo> {
        let all = self.s.f.passed_on.iter().rev();
        all.take_while(|(from, _)| *from >= scope)
            .find(|(from, _)| *from == scope)
            .map(|(_, to)| *to)
            .filter(|to| *to != scope)
    }
    /// The last one scheduled is an operand that waits.
    fn mark_operand(&mut self, own: bool) {
        if self.s.f.live
            && !own
            && let Some(last) = self.s.f.sched.last_mut()
        {
            last.operand = true
        }
    }
    /// A temporary of a statement. Operands that wait are dropped before it, in rustc's order: they belong to the
    /// expression that takes them, which is within the statement.
    fn schedule_temp(&mut self, local: LocalId, hold: Option<ScopeNo>) {
        let mark = self.scope_level().sched as usize;
        if hold.is_some()
            || !self.s.f.live
            || self.s.f.sched.len() == mark
            || !self.s.f.sched[self.s.f.sched.len() - 1].operand
        {
            return self.schedule(local, true, hold);
        }
        // BACK: they are scheduled again above it.
        let mut above = Vec::new();
        while self.s.f.sched.len() > mark
            && let Some(&Sched { local, operand: true, .. }) = self.s.f.sched.last()
        {
            self.unschedule();
            above.push((local, true));
        }
        self.schedule(local, true, None);
        let others: Vec<LocalId> = above.iter().map(|(local, _)| *local).collect();
        self.end_life_after(local, &others);
        self.enter_again(above);
    }
    /// The last one of the list first.
    fn enter_again(&mut self, list: Vec<(LocalId, bool)>) {
        for (local, operand) in list.into_iter().rev() {
            self.enter(local, self.s.path[local.index()].expect("it was scheduled"));
            self.s.f.sched.last_mut().expect("entered").operand = operand;
        }
    }
    fn enter(&mut self, local: LocalId, path: PathId) {
        self.s.f.sched.push(Sched { local, operand: false });
        self.event(What::Enter { path, depth: self.depth() })
    }
    pub fn unschedule(&mut self) {
        let last = self.s.f.sched.pop().expect("something is scheduled");
        // Also in code that is never reached: the scope ends for what was reached before.
        let path = self.s.path[last.local.index()].expect("it is scheduled");
        self.s.f.events.push(What::Leave(path))
    }
    /// Drops what was scheduled since there were `len`. If `stay`, another way out will need it still.
    pub fn drop_to(&mut self, level: Level, stay: bool) {
        let mut i = self.s.f.sched.len() as u32;
        let mut lives = self.level().lives as usize;
        while i > level.sched {
            i -= 1;
            let Sched { local, .. } = self.s.f.sched[i as usize];
            lives = self.end_lives(lives, Some(local), level);
            // It is out of the way before it is dropped.
            if !stay {
                self.unschedule()
            }
            let path = self.s.path[local.index()].expect("it is scheduled");
            if !self.s.f.live {
                continue;
            }
            let place = match self.s.paths[path].place {
                Some(place) => place,
                None => {
                    let place = self.place_id(Pl::of(local));
                    *self.s.paths[path].place.insert(place)
                }
            };
            if let Some(inst) = self.emit_drop(DropState::Empty, place) {
                self.event(What::Drop { path, inst, stored: false })
            }
        }
        self.end_lives(lives, None, level);
    }
    /// Drops what was scheduled since there were `len`, but for operands that wait.
    pub fn drop_since(&mut self, level: Level) {
        let waits = &self.s.f.waits;
        let is_waiting = |local: LocalId| {
            waits
                .iter()
                .any(|w| matches!(w.op.view(), View::Move(place) if self.s.out.places[place.index()].local == local))
        };
        let since = &self.s.f.sched[level.sched as usize..];
        let kept: Vec<_> = since
            .iter()
            .filter(|s| is_waiting(s.local))
            .map(|s| (s.local, s.operand))
            .collect();
        let is_kept = |local: LocalId| kept.iter().any(|(is, _)| *is == local);
        if kept.is_empty() {
            self.drop_to(level, false);
            return self.forget_lives(level, is_kept);
        }
        while let Some(&Sched { local, .. }) = self.s.f.sched[level.sched as usize..].last() {
            if is_kept(local) {
                self.unschedule()
            } else {
                self.drop_to(Level { sched: self.s.f.sched.len() as u32 - 1, ..self.level() }, false)
            }
        }
        self.forget_lives(level, is_kept);
        if self.s.f.live {
            self.enter_again(kept.iter().rev().copied().collect())
        }
    }
    pub fn close_scope(&mut self) {
        self.s.f.passed_on.pop_if(|(from, _)| from.index() + 1 == self.s.f.marks.len());
        let level = self.s.f.marks.pop().expect("a scope is open");
        self.drop_to(level, false);
        self.tell_close(level);
    }
    /// Drops what is at a place. The `Store` of the new value has to be written next.
    pub fn drop_old(&mut self, pl: Pl, place: PlaceId, ty: Ty) {
        if self.sol.drops(ty) == Tri::No {
            return;
        }
        let path = self.path_of(pl);
        let state = if path.is_some() {
            DropState::Empty
        } else {
            DropState::Full
        };
        let inst = self.emit_drop(state, place);
        match (inst, path) {
            (Some(inst), Some(path)) => self.event(What::Drop { path, inst, stored: true }),
            (Some(inst), None) => self.event(What::Look(inst)),
            (None, _) => {}
        }
    }
    pub fn now_full(&mut self, pl: Pl, ty: Ty) {
        if self.sol.drops(ty) != Tri::No
            && let Some(path) = self.path_of(pl)
        {
            self.event(What::Full(path))
        }
    }
    pub fn called(&mut self, pl: Pl, closure: ClosureId) {
        if let Some(path) = self.path_of(pl) {
            self.event(What::Call(path, closure))
        }
    }

    // Labels.

    /// A label for later. What is alive now is alive there.
    pub fn label(&mut self) -> LabelId {
        // Operands that wait get their place now, so that it is there also on the way over the label.
        self.flush_waits();
        let label = LabelId::new(self.s.f.code.labels.len());
        self.s.f.code.labels.push(Label { at: 0 });
        self.s.f.labels.push(LabelInfo { used: false });
        self.event(What::Open { label, depth: self.depth() });
        label
    }
    fn edge(&mut self, label: LabelId) {
        self.s.f.labels[label.index()].used = true;
        self.event(What::Edge(label))
    }
    /// The instruction that was just written goes to a label that is in the same scope.
    pub fn goes_to(&mut self, label: LabelId) {
        if self.s.f.live {
            self.edge(label)
        }
    }
    /// Goes there from the same scope, or out of scopes, whose values are dropped on the way.
    pub fn goto(&mut self, label: LabelId) {
        if !self.s.f.live {
            return;
        }
        let ty = self.sol.ty.plain.never;
        // Operands that wait are dropped on the way, too.
        self.flush_waits();
        if self.s.f.sched.is_empty() {
            self.emit(Inst { a: label.0, ..Inst::of(Op::Jump, ty) });
        } else {
            // What there is to drop on the way is told by the walk over the events; mostly nothing.
            self.emit(Inst { b: label.0, ..Inst::of(Op::Exit, ty) });
        }
        self.edge(label);
        self.s.f.live = false;
    }
    pub fn unless(&mut self, op: Operand, label: LabelId) {
        if !self.s.f.live {
            return;
        }
        self.emit(Inst { a: op.bits(), b: label.0, ..Inst::of(Op::Unless, self.sol.ty.plain.unit) });
        self.edge(label);
    }
    pub fn switch(&mut self, op: Operand, cases: &[(u128, LabelId)]) {
        if !self.s.f.live {
            return;
        }
        let unit = self.sol.ty.plain.unit;
        // If none of the first fits, it goes on to the next ones.
        for cases in cases.chunks(u16::MAX.into()) {
            let from = self.s.out.cases.len() as u32;
            self.s.out.cases.extend_from_slice(cases);
            let n = u16::try_from(cases.len()).expect("so long is a chunk");
            self.emit(Inst { n, a: op.bits(), b: from, ..Inst::of(Op::Switch, unit) });
        }
        for (_, label) in cases {
            self.edge(*label)
        }
    }
    pub fn put(&mut self, label: LabelId) {
        self.flush_waits();
        let at = self.s.f.code.insts.len() as u32;
        self.s.f.code.labels[label.index()].at = at;
        let before = self.s.f.live;
        self.s.f.live |= self.s.f.labels[label.index()].used;
        self.event(What::Place { label, from_above: before });
        self.tell_label(label);
        self.s.f.last_label = at;
    }
    /// A label here, to which later code goes back.
    pub fn loop_head(&mut self) -> LabelId {
        self.flush_waits();
        let label = LabelId::new(self.s.f.code.labels.len());
        let at = self.s.f.code.insts.len() as u32;
        self.s.f.code.labels.push(Label { at });
        self.s.f.labels.push(LabelInfo { used: true });
        self.event(What::Loop { label, depth: self.depth() });
        self.tell_label(label);
        self.s.f.last_label = at;
        label
    }
    /// A label that was put just here would belong to what comes next. Instructions may be put between.
    pub fn end_label(&mut self) {
        if self.s.f.live && self.s.f.last_label == self.s.f.code.insts.len() as u32 {
            self.write(Inst::of(Op::Nop, self.sol.ty.plain.unit));
        }
    }
    pub fn position(&self) -> Position {
        Position { inst: self.s.f.code.insts.len() as u32, event: self.s.f.events.len() as u32 }
    }
    /// What was written since `from` runs at `at`.
    pub fn move_code(&mut self, at: Position, from: Position) {
        self.end_label();
        // BACK: the right side of an assignment runs before the left, which was written first.
        let sides = Sides { lhs: at, rhs: from, end: self.position() };
        swap(&mut self.s.f.moved, sides)
    }

    /// The same for a piece that leaves nothing behind.
    pub fn move_late(&mut self, at: Position, from: Position) {
        self.end_label();
        let to = self.position();
        if at.inst == from.inst || from.inst == to.inst {
            return;
        }
        // BACK: a change of an earlier element of an array runs where the element was made.
        self.s.f.moved.push(Moved::new(at, from, to));
    }

    pub fn ret(&mut self, op: Operand) {
        if !self.s.f.live {
            return;
        }
        if self.s.f.forever.is_some() {
            let has = self.value_has(op);
            self.s.f.has = self.s.f.has.and(has);
        }
        let op = self.completed(op);
        let inst = Inst { a: op.bits(), b: 0, ..Inst::of(Op::Return, self.sol.ty.plain.never) };
        self.emit(inst);
        self.s.f.live = false;
    }

    // Values that become one.

    pub fn merge(&mut self, want: Ty) -> Merge {
        let end = self.label();
        Merge {
            want,
            now: None,
            pushed: 0,
            plain: true,
            join: None,
            local: LocalId(0),
            only: None,
            end,
            levels: Vec::new(),
            failed: false,
            facts: Vec::new(),
        }
    }

    /// Takes one more value. It is in the join's place afterwards.
    pub fn merge_value(&mut self, m: &mut Merge, val: Val) {
        if let Err(val) = self.try_merge(m, val) {
            m.failed = true;
            // Nothing more is said of the others.
            m.now = Some(self.sol.ty.error());
            self.mismatch(val)
        }
    }
    /// The same, and gives a value back that does not go with the earlier ones.
    pub fn try_merge(&mut self, m: &mut Merge, val: Val) -> Result<(), Val> {
        let val = match m.now {
            None => match self.coerce_to(val, m.want, false) {
                Some((val, adj)) => {
                    m.plain &= adj.is_plain();
                    m.now = Some(m.want);
                    val
                }
                None => {
                    m.failed = true;
                    m.now = Some(m.want);
                    self.mismatch(val);
                    return Ok(());
                }
            },
            Some(before) => match self.widen(m.plain, before, val) {
                Some(Widen::New(val, adj)) => {
                    m.plain &= adj.is_plain();
                    val
                }
                Some(Widen::Old(adj, ty, val)) => {
                    let inst = self.s.f.code.insts.len() as u32;
                    for i in 0..m.facts.len() {
                        self.fact_adjusts(Some(m.facts[i]), adj, before)
                    }
                    // Changed again after this, it would not be itself any longer.
                    m.plain = false;
                    let is_ref = matches!(self.sol.ty.kind(before), TyKind::Ref { .. });
                    match adj {
                        _ if m.join.is_none() => {}
                        // BACK: a later value changes the type of earlier ones: one entry for all of them.
                        Adj { last: Some(change), derefs, .. } if derefs <= 1 => self.s.out.joins
                            [m.join.expect("seen above").index()]
                        .changes
                        .push((inst, change)),
                        Adj { derefs: 1, last: None, .. } if is_ref => {
                            // BACK: a `&mut` that becomes a `&` is lent on and not moved: its place may be behind a
                            // reference.
                            let join = m.join.expect("seen above").0;
                            for at in &mut self.s.f.code.insts {
                                if at.op == Op::Join
                                    && at.a == join
                                    && let View::Move(place) = Operand::of_bits(at.b).view()
                                {
                                    at.b = Operand::copy(place).bits()
                                }
                            }
                        }
                        _ => {
                            // BACK: the same, but a call is needed: they get a label of their own, and the change is
                            // written behind the arms.
                            m.levels.push((m.end, m.local, before, adj));
                            m.end = self.label_like(m.end);
                            m.join = None;
                        }
                    }
                    m.now = Some(ty);
                    if m.join.is_some() {
                        self.s.out.locals[m.local.index()].ty = ty
                    }
                    val
                }
                None => return Err(val),
            },
        };
        m.pushed += 1;
        m.facts.extend(val.fact);
        let ty = m.now.expect("set above");
        // Noted also where it is never reached: a closure takes it all the same.
        let op = self.use_val(val);
        // Nobody gets here; but where this value changes the type, the earlier ones need a place of the new one.
        let is_reached = self.s.f.live;
        if !is_reached && (m.levels.is_empty() || m.join.is_some()) {
            return Ok(());
        }
        if self.sol.ty.shallow(ty) == self.sol.ty.plain.unit {
            return Ok(());
        }
        let is_first = m.join.is_none() && m.levels.is_empty();
        m.only = is_first.then_some(op);
        let join = match m.join {
            Some(join) => join,
            None => {
                m.local = self.new_local(ty, None);
                self.s.loose[m.local.index()] = true;
                let place = self.place_id(Pl::of(m.local));
                self.s.out.joins.push(Join { place, changes: Vec::new() });
                *m.join.insert(JoinId::new(self.s.out.joins.len() - 1))
            }
        };
        if is_reached {
            self.emit_join(ty, join, op);
        }
        Ok(())
    }
    fn label_like(&mut self, label: LabelId) -> LabelId {
        // The state that counts for the first one began earlier; it counts for both.
        let new = LabelId::new(self.s.f.code.labels.len());
        self.s.f.code.labels.push(Label { at: 0 });
        self.s.f.labels.push(LabelInfo { used: false });
        self.s.f.events.push(What::Like { label: new, like: label });
        new
    }

    /// Nothing more comes: puts the end, and gives the value.
    pub fn merge_done(&mut self, m: Merge) -> Val {
        let ty = match m.now {
            Some(ty) => ty,
            None => self.sol.ty.plain.never,
        };
        if !m.levels.is_empty() {
            self.goto(m.end)
        }
        for (i, &(label, local, from, adj)) in m.levels.iter().enumerate() {
            self.put(label);
            self.begin_life(local, None);
            let to = m.levels.get(i + 1).map_or(m.local, |level| level.1);
            let val = self.val(from, Is::Place(Pl::of(local)));
            let val = self.adjust(val, adj, self.s.out.locals[to.index()].ty, false, None);
            let op = self.use_val(val);
            let place = self.place_id(Pl::of(to));
            self.emit_store(val.ty, place, op);
        }
        self.put(m.end);
        if m.join.is_none() || self.sol.ty.shallow(ty) == self.sol.ty.plain.unit {
            let unit = self.unit();
            let is = if self.s.f.live {
                Is::Op(unit)
            } else {
                Is::Op(Operand::NOTHING)
            };
            return self.val(ty, is);
        }
        // It is read once, so it can be moved also if it could be copied.
        self.begin_life(m.local, None);
        if let Some(op) = m.only {
            self.s.holds[m.local.index()] = op
        }
        let place = self.place_id(Pl::of(m.local));
        self.val(ty, Is::Op(Operand::moved(place)))
    }

    /// Two types that have to become one. rustc: `try_find_coercion_lub`.
    pub fn widen(&mut self, plain: bool, before: Ty, val: Val) -> Option<Widen> {
        self.settle_if_open(before);
        let ty = self.settle_if_open(val.ty);
        let before = self.sol.ty.shallow(before);
        let (kb, kv) = (self.sol.ty.kind(before), self.sol.ty.kind(ty));
        if before != ty {
            let sig = match (kb, kv) {
                // One function with other arguments is another type.
                (TyKind::FnDef(p, _), TyKind::FnDef(q, _)) if p == q && self.sol.ty.try_unify(before, ty) => None,
                (TyKind::FnDef(..), TyKind::FnDef(..) | TyKind::Closure(..))
                | (TyKind::Closure(..), TyKind::FnDef(..) | TyKind::Closure(..)) => self.common_pointer(before, ty),
                _ => None,
            };
            if let Some(pointer) = sig {
                let (old, new) = self.sol.trying_to(|sol| {
                    let both = sol.coerce(before, pointer).zip(sol.coerce(ty, pointer));
                    both.filter(|_| plain)
                })?;
                let val = self.adjust(val, new, pointer, false, None);
                return Some(Widen::Old(old, pointer, val));
            }
        }
        if let Some((val, adj)) = self.coerce_to(val, before, false) {
            return Some(Widen::New(val, adj));
        }
        // Earlier values that were changed already cannot change again; and rustc does not try it with function
        // pointers of one kind, of which only the earlier ones are general enough.
        let headers = [before, ty].map(|ty| match self.sol.ty.a.terms.kind(ty) {
            TermKind::FnPointer(header, _) => Some(header),
            _ => None,
        });
        if !plain || headers[0].is_some() && headers[0] == headers[1] {
            return None;
        }
        let adj = self.sol.coerce(before, ty)?;
        self.flush();
        Some(Widen::Old(adj, ty, val))
    }
    /// The function pointer that both of these functions or closures become: an unsafe one if one of them is.
    fn common_pointer(&mut self, a: Ty, b: Ty) -> Option<Ty> {
        let (a, b) = (self.sig_pointer(a)?, self.sig_pointer(b)?);
        let is_unsafe = |ty| matches!(self.sol.ty.a.terms.kind(ty), TermKind::FnPointer(header, _) if !header.safe);
        Some(if is_unsafe(b) && !is_unsafe(a) {
            self.with_safety(a, false)
        } else {
            a
        })
    }
    fn with_safety(&mut self, pointer: Ty, safe: bool) -> Ty {
        let TermKind::FnPointer(header, count) = self.sol.ty.a.terms.kind(pointer) else {
            return pointer;
        };
        let parts = self.sol.ty.a.terms.children(pointer).to_vec();
        self.sol
            .ty
            .mk(TermKind::FnPointer(FnHeader { safe, ..header }, count), &parts)
    }
    /// The function pointer that a function or closure can become.
    fn sig_pointer(&mut self, ty: Ty) -> Option<Ty> {
        match self.sol.ty.kind(ty) {
            TyKind::FnDef(id, tys) => {
                let sig = self.sol.door.signature(id)?.signature.erased;
                let pointer = self.sol.inst(sig, tys);
                // One that asks for features of the processor is safe where these are there.
                let func = self.sol.func(id);
                let is_safe = func.has_features && !func.is_unsafe && !self.sol.door.lacks_features_of(self.body, id);
                Some(if is_safe { self.with_safety(pointer, true) } else { pointer })
            }
            TyKind::Closure(d, _) => {
                let sig = self.sol.closure(d)?.sig_var;
                let sig = self.sol.ty.resolve(sig);
                let TermKind::FnPointer(_, count) = self.sol.ty.a.terms.kind(sig) else {
                    return None;
                };
                let (params, ret) = (self.sol.ty.a.terms.child(sig, 0), self.sol.ty.a.terms.child(sig, 1));
                let mut all = self.sol.ty.a.terms.children(params).to_vec();
                all.push(ret);
                let rust_fn = self.sol.ty.plain.rust_fn;
                Some(self.sol.ty.mk(TermKind::FnPointer(rust_fn, count), &all))
            }
            _ => None,
        }
    }

    /// Is nothing done to a value of this type that is to have this very type? A reference is borrowed again, `!`
    /// becomes anything, and rustc notes for a `Box<dyn T>` that it becomes one.
    fn stays(&self, ty: Ty) -> bool {
        match self.sol.ty.a.terms.kind(ty) {
            TermKind::Primitive(p) => !matches!(p, Primitive::Str | Primitive::Never),
            TermKind::Param(_) => true,
            TermKind::Adt(adt) => Some(adt) != self.sol.lang.box_,
            // Not told yet: then it is the same whatever it will be. One that was told may be a reference by now.
            TermKind::TypeVar(_) | TermKind::IntVar(_) => self.sol.ty.open_var(ty).is_some(),
            _ => false,
        }
    }
    /// Coerces a value. `None`: it does not fit, and nothing was said of that.
    pub fn coerce_to(&mut self, val: Val, to: Ty, two_phase: bool) -> Option<(Val, Adj)> {
        if val.ty == to && self.stays(to) {
            return Some((val, Adj::default()));
        }
        let from = self.settle_if_open(val.ty);
        let to = self.settle_if_open(to);
        let adj = self.sol.coerce(from, to)?;
        self.flush();
        let mut val = self.adjust(val, adj, to, two_phase, None);
        // In the body that hides a type, a value of the opaque type fits what is behind that, and is it from here on.
        if !self.sol.ty.a.hidden.is_empty() {
            val.ty = to
        }
        Some((val, adj))
    }
    /// Coerces a value, or says that it does not fit.
    pub fn fit(&mut self, val: Val, to: Ty, two_phase: bool) -> Val {
        match self.coerce_to(val, to, two_phase) {
            Some((val, _)) => val,
            None => {
                self.mismatch(val);
                Val { ty: to, is: Is::Op(Operand::NOTHING), ..val }
            }
        }
    }
    pub fn mismatch(&mut self, val: Val) {
        if self.sol.ty.has_error(val.ty) {
            return;
        }
        // `a && b` begins where `a` does, but each may have a wrong type.
        let span = (self.place_of(val.first), self.s.tape.place(val.last));
        if self.s.mismatches.contains(&span) {
            return;
        }
        self.s.mismatches.push(span);
        self.s.errors.push((Wrong::Mismatch.into(), span.0));
    }

    /// If something of a type is open, lets waiting obligations tell what they can.
    #[inline]
    pub fn settle_if_open(&mut self, ty: Ty) -> Ty {
        // Only a type of the body can be open.
        if ty.is_local() {
            self.settle_open(ty)
        } else {
            ty
        }
    }
    fn settle_open(&mut self, ty: Ty) -> Ty {
        if self.sol.has_news() && self.sol.ty.has_open(ty) {
            self.sol.settle()
        }
        self.sol.ty.shallow(ty)
    }

    /// The closure that a type is, by its number.
    pub fn closure_of(&self, ty: Ty) -> Option<ClosureId> {
        self.sol.closure_id(ty)
    }
    pub fn is_unit_def(&mut self, def: Def) -> bool {
        match def {
            Def::Const(_) => true,
            Def::Variant(..) => true,
            Def::Adt(id) => !self.sol.adt(id).is_enum,
            _ => false,
        }
    }
}

pub enum Widen {
    /// The new value fits after a change.
    New(Val, Adj),
    /// The earlier ones have to change, to this type.
    Old(Adj, Ty, Val),
}

impl Pl {
    pub fn of(local: LocalId) -> Pl {
        Pl { local, from: 0, len: 0, over: None }
    }
}

/// The right side runs before the left one.
pub fn swap(moved: &mut Vec<Moved>, sides: Sides) {
    let Sides { lhs, rhs, end } = sides;
    if lhs.inst != rhs.inst && rhs.inst != end.inst {
        moved.push(Moved::new(lhs, rhs, end))
    }
}
