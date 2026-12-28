//! Writing instructions: values, places, scopes, labels, and what is noted for later.

use crate::check::{Check, Late};
use crate::code::*;
use crate::coerce::Adj;
use crate::door::Door;
use crate::facts::Adjust;
use crate::items::{Def, TraitId};
use crate::problem::Wrong;
use crate::solve::Tri;
use crate::types::{Ty, TyKind, Tys, D};
use traits::term::K;

pub const NONE: u32 = u32::MAX;
/// The number of an instruction in code that is never reached: it was not written.
pub const DEAD: u32 = (1 << 30) - 1;

/// What reading an expression gives.
#[derive(Clone, Copy, Debug)]
pub struct Val {
    pub ty: Ty,
    pub is: Is,
    /// Its entry in the facts, if there are facts.
    pub fact: u32,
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
    /// What this reference leads to.
    Behind(Operand),
}

/// A place while it is read. Its projections are at the end of the list or shared with a longer one.
#[derive(Clone, Copy, Debug)]
pub struct Pl {
    pub local: LocalId,
    pub from: u32,
    pub len: u32,
    /// The last call on the way that is `deref` or `deref_mut`, `index` or `index_mut`, by the use of the place.
    pub over: u32,
}

/// Such a call: written for reading, changed in place if the use is to write.
pub struct Over {
    borrow: u32,
    call: u32,
    callee: u32,
    temp: LocalId,
    index: bool,
    /// The one before it on the way.
    before: u32,
    fact: Fact,
    /// The fact of what is borrowed for it, for an index.
    borrowed: Fact,
    mutable: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Fact {
    None,
    Adjust(u32, u32),
    Call(u32),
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
    done: bool,
    own: bool,
}

#[derive(Clone, Copy)]
/// `operand`: it waits for others, so it goes before the temporaries of the statement, also those that come later.
pub struct Sched {
    pub node: DropId,
    pub local: LocalId,
    operand: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum EventKind {
    /// The value of a path is there now, or gone.
    Full,
    Empty,
    /// Instruction `b` drops the path.
    Drop,
    /// Only a flag can tell, whatever is seen.
    Flagged,
    /// Node `b` of the chains stands for the path, from here on or no longer.
    Enter,
    Leave,
    /// A closure takes what it captures: `a` is its number.
    Capture,
    /// The path is called; gone if closure `b` is `FnOnce`.
    Call,
    /// Labels: the state that counts for `a` begins; control goes there; it is here (`b`: control also comes from
    /// above); it is here and control will come back.
    Open,
    Edge,
    Place,
    Loop,
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub kind: EventKind,
    pub a: u32,
    pub b: u32,
    /// How many instructions before it may panic or leave the function.
    pub seq: u32,
}

/// Instructions `from..to` run at `at`, though they stand later.
#[derive(Clone, Copy, Debug)]
pub struct Moved {
    pub at: u32,
    pub from: u32,
    pub to: u32,
    pub event_at: u32,
    pub event_from: u32,
    pub event_to: u32,
}

#[derive(Clone, Copy)]
pub struct LabelInfo {
    pub used: bool,
    tracked: bool,
}

/// Where `break` and `continue` go.
pub struct Breakable {
    pub name: Option<crate::token::Symbol>,
    pub end: LabelId,
    pub next: Option<LabelId>,
    pub merge: Option<Merge>,
    pub is_loop: bool,
    pub broken: bool,
    /// Of a `for`: where it goes when there is no next one, and how much was scheduled there.
    pub way_out: Option<(LabelId, u32)>,
}

/// Several values that become one: arms, `break`, `return`. rustc: `CoerceMany`.
pub struct Merge {
    pub want: Ty,
    pub now: Option<Ty>,
    pub pushed: u32,
    /// No earlier value was changed in a way that cannot be changed again.
    pub plain: bool,
    pub join: u32,
    pub local: LocalId,
    pub end: LabelId,
    /// Earlier values that a later one made into something that `Join::changes` cannot say.
    pub levels: Vec<(LabelId, LocalId, Ty, Adj)>,
    pub failed: bool,
    /// The facts of the values, if there are facts.
    pub facts: Vec<u32>,
}

/// The function or closure that is written now.
#[derive(Default)]
pub struct FnCx {
    pub id: u32,
    /// The function around it.
    pub parent: u32,
    pub code: FnCode,
    pub live: bool,
    /// rustc's `Diverges`: what came before never ends, so a block without a value has type `!`.
    pub diverges: bool,
    pub waits: Vec<Wait>,
    /// Which of them are moves out of a place, not written yet.
    pub moves: Vec<u32>,
    pub flushed: usize,
    pub flushed_drops: usize,
    pub moving: bool,
    pub sched: Vec<Sched>,
    pub marks: Vec<u32>,
    /// By scope: how many nodes and labels there were when it began.
    pub since: Vec<(u32, u32)>,
    pub labels: Vec<LabelInfo>,
    /// The number of instructions when the last label was put.
    pub last_label: u32,
    pub breaks: Vec<Breakable>,
    pub ret: Option<Ty>,
    pub ret_merge: Option<Merge>,
    pub events: Vec<Event>,
    pub seq: u32,
    pub moved: Vec<Moved>,
    pub uses: Vec<Use>,
    pub mentions: Vec<LocalId>,
    pub outer_paths: Vec<(LocalId, u32)>,
    pub is_move: bool,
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
            waits,
            moves,
            flushed,
            flushed_drops,
            moving,
            sched,
            marks,
            since,
            labels,
            last_label,
            breaks,
            ret,
            ret_merge,
            events,
            seq,
            moved,
            uses,
            mentions,
            outer_paths,
            is_move,
        } = self;
        let FnCode {
            insts,
            at,
            order,
            labels: places,
            drops,
            parts,
            unwind,
            params,
            kind,
            captures,
            signature,
        } = code;
        insts.clear();
        at.clear();
        order.clear();
        places.clear();
        drops.clear();
        parts.clear();
        unwind.clear();
        captures.clear();
        signature.clear();
        (*params, *kind) = (0, None);
        waits.clear();
        moves.clear();
        sched.clear();
        marks.clear();
        since.clear();
        labels.clear();
        breaks.clear();
        events.clear();
        moved.clear();
        uses.clear();
        mentions.clear();
        outer_paths.clear();
        (*id, *parent, *live, *diverges, *moving, *is_move) = (0, 0, false, false, false, false);
        (*flushed, *flushed_drops, *last_label, *seq) = (0, 0, 0, 0);
        (*ret, *ret_merge) = (None, None);
    }
}

/// A value that may have to be dropped, or a part of one.
#[derive(Clone, Copy, Debug)]
pub struct Path {
    pub local: LocalId,
    pub parent: u32,
    pub key: Proj,
    pub child: u32,
    pub next: u32,
    /// Of an enum or array: `parts` cannot name it, as it may not be there.
    pub coarse: bool,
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

    fn write(&mut self, op: Op, flags: u8, n: u16, ty: Ty, a: u32, b: u32) -> u32 {
        let f = &mut self.s.f;
        f.code.insts.push(Inst { op, flags, n, ty, a, b });
        f.code.at.push(self.src);
        f.code.insts.len() as u32 - 1
    }

    pub fn emit(&mut self, op: Op, flags: u8, n: u16, ty: Ty, a: u32, b: u32) -> u32 {
        if !self.s.f.live {
            return DEAD;
        }
        let panics = match op {
            Op::Call | Op::Exit | Op::Return => true,
            Op::Bounds => true,
            Op::Bin => flags < BinOp::BitAnd as u8 || flags == BinOp::Shl as u8 || flags == BinOp::Shr as u8,
            Op::Un => flags == 0,
            _ => false,
        };
        // A move that waits comes before whatever is written next, and what waited before it comes first: else a use of
        // what was moved could seem to come before the move.
        let changes = !self.s.f.moves.is_empty()
            || match op {
                // From here on, only the borrow may be used: what was read before must be read before.
                Op::Borrow => flags != Borrow::Shared as u8,
                Op::Call
                | Op::Exit
                | Op::Return
                | Op::Store
                | Op::Join
                | Op::Drop
                | Op::Jump
                | Op::Unless
                | Op::Switch
                | Op::Closure => true,
                Op::Format => true,
                Op::Make | Op::Use | Op::Coerce | Op::Cast | Op::Repeat => self.s.f.moving,
                _ => false,
            };
        if changes {
            self.flush_waits()
        } else if panics {
            self.flush_drops()
        }
        self.s.f.moving = false;
        if panics {
            self.s.f.seq += 1
        }
        self.write(op, flags, n, ty, a, b)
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
    fn flush_drops(&mut self) {
        while self.s.f.flushed_drops < self.s.f.waits.len() {
            let i = self.s.f.flushed_drops;
            if !matches!(self.s.f.waits[i].op.view(), View::Copy(_) | View::Const(_)) {
                self.write_out(i)
            }
            self.s.f.flushed_drops += 1;
        }
    }
    fn write_out(&mut self, i: usize) {
        let Wait { op, ty, done, own } = self.s.f.waits[i];
        if done || !self.s.f.live {
            return;
        }
        let new = match op.view() {
            View::Const(_) => op,
            View::Copy(_) => Operand::value(self.write(Op::Use, 0, 0, ty, op.bits(), 0) as usize),
            View::Value(_) if self.sol.drops(ty) == Tri::No => op,
            view => {
                if let View::Move(place) = view
                    && self.is_loose(place)
                {
                    // The place of a join: it stays there.
                    self.schedule(self.s.out.places[place.index()].local, true, NONE);
                    self.mark_operand(own);
                    self.s.f.waits[i].done = true;
                    return;
                }
                let local = self.new_local(ty, None);
                let place = self.place_id(Pl::of(local));
                self.write(Op::Store, 0, 0, ty, place.0, op.bits());
                self.schedule(local, true, NONE);
                self.mark_operand(own);
                Operand::moved(place)
            }
        };
        // BACK: an operand that waits is written out before something can change it; until then nothing was.
        self.s.f.waits[i] = Wait { op: new, ty, done: true, own };
    }
    /// The place of a join that nothing drops yet.
    fn is_loose(&self, place: PlaceId) -> bool {
        let Place { local, len, .. } = self.s.out.places[place.index()];
        len == 0 && self.s.loose[local.index()] && self.s.path[local.index()] == NONE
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
    pub fn unwait_list(&mut self, count: usize) -> u32 {
        let from = self.end_wait(count);
        let at = self.s.out.lists.len() as u32;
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
        let path = self.s.path[local.index()];
        if path == NONE {
            return;
        }
        self.event(EventKind::Empty, path, 0);
        // Nothing came after it in this scope: it need not be known any longer.
        let mark = self.s.f.marks.last().copied().unwrap_or(0);
        if self.s.f.sched.len() as u32 > mark
            && let Some(last) = self.s.f.sched.last()
            && last.local == local
        {
            self.unschedule()
        }
    }
    pub fn list(&mut self, ops: &[Operand]) -> u32 {
        self.s.out.lists.extend_from_slice(ops);
        (self.s.out.lists.len() - ops.len()) as u32
    }

    // Locals and places.

    pub fn new_local(&mut self, ty: Ty, name: Option<crate::token::Symbol>) -> LocalId {
        self.s.out.locals.push(Local { ty, owner: ClosureId(self.s.f.id), name });
        self.s.path.push(NONE);
        self.s.loose.push(false);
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
                    Some(field) => self.sol.inst(field.ty, tys),
                    None => self.sol.ty.error(),
                }
            }
            (TyKind::Array(of, _) | TyKind::Slice(of), Proj::Index(_) | Proj::At { .. }) => of,
            _ => ty,
        }
    }

    /// The path of a place that this function owns; `None` for what is behind a reference, or needs no drop.
    pub fn path_of(&mut self, pl: Pl) -> Option<u32> {
        let local = pl.local;
        let mut path = if self.s.out.locals[local.index()].owner.0 == self.s.f.id {
            self.s.path[local.index()]
        } else {
            match self.s.f.outer_paths.iter().find(|(l, _)| *l == local) {
                Some((_, path)) => *path,
                None => {
                    let path = self.new_path(local, NONE, Proj::Deref, false);
                    self.s.f.outer_paths.push((local, path));
                    path
                }
            }
        };
        if path == NONE {
            return None;
        }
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
            ty = self.proj_ty(ty, proj);
            let mut child = self.s.paths[path as usize].child;
            while child != NONE && self.s.paths[child as usize].key != proj {
                child = self.s.paths[child as usize].next
            }
            path = if child != NONE {
                child
            } else {
                self.new_path(local, path, proj, coarse)
            };
        }
        self.sol.s.fresh.clear();
        Some(path)
    }
    fn new_path(&mut self, local: LocalId, parent: u32, key: Proj, coarse: bool) -> u32 {
        let n = self.s.paths.len() as u32;
        let mut next = NONE;
        if parent != NONE {
            next = std::mem::replace(&mut self.s.paths[parent as usize].child, n)
        }
        self.s.paths.push(Path { local, parent, key, child: NONE, next, coarse });
        n
    }

    pub fn event(&mut self, kind: EventKind, a: u32, b: u32) {
        if self.s.f.live {
            self.s.f.events.push(Event { kind, a, b, seq: self.s.f.seq })
        }
    }

    /// Notes that a closure uses a variable of a function around it.
    pub fn note_use(&mut self, pl: Pl, place: PlaceId, how: How) {
        if self.s.out.locals[pl.local.index()].owner.0 != self.s.f.id {
            self.s.f.uses.push(Use { place, how })
        }
    }

    // Values.

    pub fn val(&self, ty: Ty, is: Is) -> Val {
        Val { ty, is, fact: NONE, first: self.at, last: self.at, place: false }
    }
    pub fn unit_val(&mut self) -> Val {
        let op = self.unit();
        self.val(self.sol.ty.plain.unit, Is::Op(op))
    }
    pub fn error_val(&mut self) -> Val {
        let ty = self.sol.ty.error();
        self.val(ty, Is::Op(Operand::value(DEAD as usize)))
    }
    pub fn value(&self, ty: Ty, inst: u32) -> Val {
        self.val(ty, Is::Op(Operand::value(inst as usize)))
    }

    /// The value itself, moved or copied.
    pub fn use_val(&mut self, val: Val) -> Operand {
        let pl = match val.is {
            Is::Op(op) => return op,
            Is::Behind(_) => self.place(val, NONE),
            Is::Place(pl) => pl,
        };
        let place = self.place_id(pl);
        self.note_use(pl, place, How::Value(val.ty));
        match self.sol.is_copy(val.ty) {
            Tri::Yes => Operand::copy(place),
            is => {
                self.s.f.moving = true;
                if let Some(path) = self.path_of(pl) {
                    self.event(EventKind::Empty, path, 0);
                }
                if is == Tri::No {
                    return Operand::moved(place);
                }
                // Copy or move is told later: the operand is where it can be changed.
                let inst = self.emit(Op::Use, 0, 0, val.ty, Operand::moved(place).bits(), 0);
                // BACK: copy or move, of a type not yet known.
                if inst != DEAD {
                    self.s.late.push(Late::Copy { f: self.s.f.id, inst, ty: val.ty })
                }
                Operand::value(inst as usize)
            }
        }
    }

    /// Makes a place of a value. A temporary lives in scope `hold`, or in the innermost one.
    pub fn place(&mut self, val: Val, hold: u32) -> Pl {
        match val.is {
            Is::Place(pl) => pl,
            Is::Op(op) => {
                if let View::Move(place) = op.view()
                    && self.is_loose(place)
                {
                    // The place of a join will do.
                    let local = self.s.out.places[place.index()].local;
                    self.s.f.moving = false;
                    if self.sol.drops(val.ty) != Tri::No {
                        self.schedule_temp(local, hold)
                    }
                    return Pl::of(local);
                }
                let local = self.new_local(val.ty, None);
                let pl = Pl::of(local);
                let place = self.place_id(pl);
                self.emit(Op::Store, 0, 0, val.ty, place.0, op.bits());
                if self.sol.drops(val.ty) != Tri::No {
                    self.schedule_temp(local, hold)
                }
                pl
            }
            Is::Behind(op) => {
                let ty = self.sol.ty.make_ref(false, val.ty);
                let local = self.new_local(ty, None);
                let place = self.place_id(Pl::of(local));
                self.emit(Op::Store, 0, 0, ty, place.0, op.bits());
                self.project(Pl::of(local), Proj::Deref)
            }
        }
    }

    /// `&place`, `&mut place`.
    pub fn borrow(&mut self, val: Val, kind: Borrow, hold: u32) -> Val {
        let mutable = !matches!(kind, Borrow::Shared | Borrow::RawConst);
        let raw = matches!(kind, Borrow::RawConst | Borrow::RawMut);
        let ty = if raw {
            self.sol.ty.make(TyKind::Ptr { mutable, to: val.ty })
        } else {
            self.sol.ty.make_ref(mutable, val.ty)
        };
        let is = match val.is {
            Is::Behind(op) if !raw => Is::Op(op),
            // A constant lives for ever; of `&mut`, only the empty array does.
            Is::Op(op)
                if let View::Const(at) = op.view()
                    && (!mutable
                        || matches!(self.sol.ty.kind(val.ty), TyKind::Array(_, len)
                            if self.sol.ty.len_of(len) == Some(0)))
                    && self.sol.drops(val.ty) == Tri::No =>
            {
                Is::Op(self.constant(ty, Const::Ref(at)))
            }
            _ => {
                let pl = self.place(val, hold);
                if mutable {
                    self.for_writing(pl.over)
                }
                let place = self.place_id(pl);
                self.note_use(pl, place, if mutable { How::Mut } else { How::Read });
                Is::Op(Operand::value(self.emit(Op::Borrow, kind as u8, 0, ty, place.0, 0) as usize))
            }
        };
        Val { ty, is, ..val }
    }

    /// The calls on the way to a place were `deref` and `index`; now they are `deref_mut` and `index_mut`.
    pub fn for_writing(&mut self, mut over: u32) {
        while over != NONE {
            let Over { borrow, call, callee, temp, index, before, fact, borrowed, mutable } =
                self.s.overs[over as usize];
            if mutable {
                return;
            }
            // BACK: calls of `deref` and `index` that were written become `deref_mut` and `index_mut`, when the use of
            // the place is seen.
            self.s.overs[over as usize].mutable = true;
            let lang = self.sol.lang;
            let of = if index { lang.index_mut } else { lang.deref_mut };
            let id = self.sol.trait_fn(of, 0);
            if let Callee::Fn { id: was, args, .. } = self.s.out.callees[callee as usize] {
                self.s.out.callees[callee as usize] = Callee::Fn { id, args, by: None };
                debug_assert_ne!(was, id);
                self.sol.s.callees.retain(|(_, c)| *c != callee);
                // rustc says nothing here if there is no such impl: that is an error of the borrow checker.
                if self.sol.holds(of, args) != Tri::No {
                    self.need_trait(of, args, Some(callee))
                }
            }
            if borrow != DEAD {
                let insts = &mut self.s.f.code.insts;
                insts[borrow as usize].flags = Borrow::Mut as u8;
                let was = insts[borrow as usize].ty;
                let TyKind::Ref { to, .. } = self.sol.ty.kind(was) else {
                    unreachable!("a borrow gives a reference")
                };
                self.s.f.code.insts[borrow as usize].ty = self.sol.ty.make_ref(true, to);
                let base = PlaceId(self.s.f.code.insts[borrow as usize].a);
                if let Some(at) = self.s.f.uses.iter().rposition(|u| u.place == base) {
                    self.s.f.uses[at].how = How::Mut
                }
            }
            let TyKind::Ref { to, .. } = self.sol.ty.kind(self.s.out.locals[temp.index()].ty) else {
                unreachable!("it holds a reference")
            };
            let ty = self.sol.ty.make_ref(true, to);
            self.s.out.locals[temp.index()].ty = ty;
            if call != DEAD {
                self.s.f.code.insts[call as usize].ty = ty
            }
            if let Some(facts) = &mut self.facts {
                match fact {
                    Fact::None => {}
                    Fact::Adjust(fact, n) => {
                        facts.exprs[fact as usize].2[n as usize] = Adjust::Overloaded { mutable: true }
                    }
                    Fact::Call(n) => facts.calls[n as usize].1 = id,
                }
                if let Fact::Adjust(fact, n) = borrowed {
                    facts.exprs[fact as usize].2[n as usize] = Adjust::RefMut
                }
            }
            over = before;
        }
    }

    /// `*Deref::deref(&val)` or `*Index::index(&val, index)`; the operands of the index wait already.
    /// `borrowed`: what `&val` is, if it was written before.
    pub fn over_call(
        &mut self,
        val: Val,
        index: Option<Ty>,
        borrowed: Option<(u32, u32, Fact)>,
        to: Ty,
        fact: Fact,
        hold: u32,
    ) -> Val {
        let lang = self.sol.lang;
        let of = if index.is_some() { lang.index } else { lang.deref };
        let (borrow, before, base) = match borrowed {
            Some(done) => done,
            None => {
                let pl = self.place(val, hold);
                // It may turn out to be `&mut`.
                self.flush_waits();
                let by_ref = self.borrow(Val { is: Is::Place(pl), ..val }, Borrow::Shared, hold);
                let Is::Op(op) = by_ref.is else {
                    unreachable!("a borrow is a value")
                };
                let View::Value(inst) = op.view() else {
                    unreachable!("a borrow of a place")
                };
                (inst, pl.over, std::mem::replace(&mut self.over_base, Fact::None))
            }
        };
        let mut ops = vec![Operand::value(borrow as usize)];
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
        let call = self.emit(Op::Call, 0, ops.len() as u16, ty, list, callee);
        let temp = self.new_local(ty, None);
        let place = self.place_id(Pl::of(temp));
        self.emit(Op::Store, 0, 0, ty, place.0, Operand::value(call as usize).bits());
        self.s.overs.push(Over {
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
        let pl = Pl { over: self.s.overs.len() as u32 - 1, ..Pl::of(temp) };
        let pl = self.project(pl, Proj::Deref);
        Val { ty: to, is: Is::Place(pl), ..val }
    }
    pub fn need(&mut self, goal: Ty, callee: Option<u32>) {
        let here = self.here();
        self.sol.register(goal, here, callee);
    }
    pub fn need_trait(&mut self, of: TraitId, args: Tys, callee: Option<u32>) {
        let goal = self.sol.goal(of, args);
        self.need(goal, callee);
    }
    pub fn new_callee(&mut self, callee: Callee) -> u32 {
        self.s.out.callees.push(callee);
        self.s.out.callees.len() as u32 - 1
    }

    /// `*val`, if its type allows that.
    pub fn deref(&mut self, val: Val, fact: Fact, hold: u32) -> Option<Val> {
        let (to, over) = self.sol.deref(val.ty)?;
        self.flush();
        if over {
            return Some(self.over_call(val, None, None, to, fact, hold));
        }
        let is = match val.is {
            Is::Op(op) if matches!(self.sol.ty.kind(val.ty), TyKind::Ref { .. } | TyKind::Ptr { .. }) => Is::Behind(op),
            _ => {
                let pl = self.place(val, hold);
                Is::Place(self.project(pl, Proj::Deref))
            }
        };
        Some(Val { ty: to, is, ..val })
    }

    /// Does to a value what a coercion or a method call said.
    pub fn adjust(&mut self, val: Val, adj: Adj, to: Ty, two_phase: bool, hold: u32) -> Val {
        let fact = val.fact;
        if adj == Adj::default() {
            return Val { ty: if self.sol.ty.is_open(val.ty) { to } else { val.ty }, ..val };
        }
        if adj.never {
            if self.sol.ty.kind(to) != TyKind::Never {
                self.fact_adjust(fact, Adjust::Never);
            }
            return Val { ty: to, is: Is::Op(Operand::value(DEAD as usize)), ..val };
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
            now = Val { ty: to, ..by_ref };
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
            let same = coercion == Coercion::Unsize && self.is_dyn_behind(now.ty);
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
            // From `dyn T` to `dyn T`, nothing changes.
            now = if same {
                Val { ty: to, ..now }
            } else {
                self.convert(now, coercion, to)
            };
        }
        now
    }
    fn is_dyn_behind(&self, ty: Ty) -> bool {
        match self.sol.ty.kind(ty) {
            TyKind::Ref { to, .. } => matches!(self.sol.ty.kind(to), TyKind::Dyn(..)),
            TyKind::Adt(_, tys) if tys.len > 0 => matches!(self.sol.ty.kind(self.sol.ty.item(tys, 0)), TyKind::Dyn(..)),
            _ => false,
        }
    }
    /// It is of a variable of a function around this one: how it is used tells what is captured.
    fn is_captured(&self, val: &Val) -> bool {
        matches!(val.is, Is::Place(pl) if self.s.out.locals[pl.local.index()].owner.0 != self.s.f.id)
    }
    pub fn convert(&mut self, val: Val, coercion: Coercion, to: Ty) -> Val {
        let op = self.use_val(val);
        let inst = self.emit(Op::Coerce, coercion as u8, 0, to, op.bits(), 0);
        Val { ty: to, is: Is::Op(Operand::value(inst as usize)), ..val }
    }
    /// `*` of it is part of the language.
    pub fn is_built_in_deref(&self, ty: Ty) -> bool {
        matches!(self.sol.ty.kind(ty), TyKind::Ref { .. } | TyKind::Ptr { .. }) || self.is_box(ty)
    }
    pub fn is_box(&self, ty: Ty) -> bool {
        matches!(self.sol.ty.kind(ty), TyKind::Adt(adt, _) if adt == self.sol.lang.box_)
    }
    /// The facts of an adjustment whose code is written in another way.
    fn fact_adjusts(&mut self, fact: u32, adj: Adj, from: Ty) {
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
    pub fn fact_adjust(&mut self, fact: u32, adjust: Adjust) -> Fact {
        let Some(facts) = &mut self.facts else {
            return Fact::None;
        };
        let Some(entry) = facts.exprs.get_mut(fact as usize) else {
            return Fact::None;
        };
        entry.2.push(adjust);
        Fact::Adjust(fact, entry.2.len() as u32 - 1)
    }

    // Scopes.

    fn head(&self) -> Option<DropId> {
        self.s.f.sched.last().map(|s| s.node)
    }
    fn set_unwind(&mut self) {
        let (at, head) = (self.s.f.code.insts.len() as u32, self.head());
        let unwind = &mut self.s.f.code.unwind;
        if let Some(last) = unwind.last_mut()
            && last.0 == at
        {
            last.1 = head;
        } else if unwind.last().map_or(None, |last| last.1) != head {
            unwind.push((at, head));
        }
    }
    pub fn open_scope(&mut self) {
        self.flush_waits();
        self.s.f.marks.push(self.s.f.sched.len() as u32);
        self.s.f.since.truncate(self.s.f.marks.len() - 1);
        self.s
            .f
            .since
            .push((self.s.f.code.drops.len() as u32, self.s.f.code.labels.len() as u32));
    }
    pub fn scope(&self) -> u32 {
        self.s.f.marks.len() as u32 - 1
    }

    /// From here on, the local is dropped at the end of scope `scope`, or of the innermost one.
    pub fn schedule(&mut self, local: LocalId, full: bool, scope: u32) {
        if !self.s.f.live {
            return;
        }
        let mut path = self.s.path[local.index()];
        if path == NONE {
            path = self.new_path(local, NONE, Proj::Deref, false);
            self.s.path[local.index()] = path;
        }
        self.event(if full { EventKind::Full } else { EventKind::Empty }, path, 0);
        match self.s.f.marks.get((scope as usize).wrapping_add(1)) {
            Some(&mark) if scope != NONE => self.enter_below(local, path, scope as usize + 1, mark),
            _ => self.enter(local, path),
        }
        self.set_unwind();
    }
    /// Puts a local under what was scheduled since `mark`: it lives longer, as it belongs to a scope further out.
    fn enter_below(&mut self, local: LocalId, path: u32, inner: usize, mark: u32) {
        let below = if mark == 0 {
            None
        } else {
            Some(self.s.f.sched[mark as usize - 1].node)
        };
        let node = DropId::new(self.s.f.code.drops.len());
        let place = self.place_id(Pl::of(local));
        // BACK: what was written since that scope leads past the new one. Its value may not have been there then, or it
        // is made in one branch only: a flag tells.
        let (nodes, labels) = self.s.f.since[inner];
        let mut passed = false;
        for drop in &mut self.s.f.code.drops[nodes as usize..] {
            if drop.next == below {
                (drop.next, passed) = (Some(node), true)
            }
        }
        for label in &mut self.s.f.code.labels[labels as usize..] {
            if label.chain == below {
                (label.chain, passed) = (Some(node), true)
            }
        }
        self.s
            .f
            .code
            .drops
            .push(DropNode { next: below, place, state: DropState::Empty, parts: (0, 0) });
        self.s.f.sched.insert(mark as usize, Sched { node, local, operand: false });
        for mark in &mut self.s.f.marks[inner..] {
            *mark += 1
        }
        self.event(EventKind::Enter, path, node.0);
        if passed {
            self.event(EventKind::Flagged, path, 0)
        }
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
    fn schedule_temp(&mut self, local: LocalId, hold: u32) {
        let mark = self.s.f.marks.last().copied().unwrap_or(0) as usize;
        if hold != NONE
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
        self.schedule(local, true, NONE);
        self.enter_again(above);
        self.set_unwind();
    }
    /// The last one of the list first.
    fn enter_again(&mut self, list: Vec<(LocalId, bool)>) {
        for (local, operand) in list.into_iter().rev() {
            self.enter(local, self.s.path[local.index()]);
            self.s.f.sched.last_mut().expect("entered").operand = operand;
        }
    }
    fn enter(&mut self, local: LocalId, path: u32) {
        let node = DropId::new(self.s.f.code.drops.len());
        let place = self.place_id(Pl::of(local));
        let next = self.head();
        self.s
            .f
            .code
            .drops
            .push(DropNode { next, place, state: DropState::Empty, parts: (0, 0) });
        self.s.f.sched.push(Sched { node, local, operand: false });
        self.event(EventKind::Enter, path, node.0);
    }
    pub fn unschedule(&mut self) {
        let last = self.s.f.sched.pop().expect("something is scheduled");
        // Also in code that is never reached: the scope ends for what was reached before.
        self.s.f.events.push(Event {
            kind: EventKind::Leave,
            a: self.s.path[last.local.index()],
            b: last.node.0,
            seq: self.s.f.seq,
        });
        self.set_unwind();
    }
    /// Drops what was scheduled since there were `len`. If `stay`, another way out will need it still.
    pub fn drop_to(&mut self, len: u32, stay: bool) {
        let mut i = self.s.f.sched.len() as u32;
        while i > len {
            i -= 1;
            let Sched { local, node, .. } = self.s.f.sched[i as usize];
            let place = self.s.f.code.drops[node.index()].place;
            let inst = self.emit(Op::Drop, DropState::Empty as u8, 0, self.sol.ty.plain.unit, place.0, 0);
            if inst != DEAD {
                self.event(EventKind::Drop, self.s.path[local.index()], inst)
            }
            if !stay {
                self.unschedule()
            }
        }
    }
    /// Drops what was scheduled since there were `len`, but for operands that wait.
    pub fn drop_since(&mut self, len: usize) {
        let mut kept = Vec::new();
        while self.s.f.sched.len() > len {
            let Sched { local, operand, .. } = self.s.f.sched[self.s.f.sched.len() - 1];
            if self
                .s
                .f
                .waits
                .iter()
                .any(|w| matches!(w.op.view(), View::Move(place) if self.s.out.places[place.index()].local == local))
            {
                self.unschedule();
                kept.push((local, operand));
            } else {
                self.drop_to(self.s.f.sched.len() as u32 - 1, false)
            }
        }
        if self.s.f.live {
            self.enter_again(kept);
            self.set_unwind();
        }
    }
    pub fn close_scope(&mut self) {
        let mark = self.s.f.marks.pop().expect("a scope is open");
        self.drop_to(mark, false);
    }
    /// Drops what is at a place that is written next. `None`: there is nothing to do.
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
        let inst = self.emit(Op::Drop, state as u8, 0, self.sol.ty.plain.unit, place.0, 0);
        if inst != DEAD
            && let Some(path) = path
        {
            self.event(EventKind::Drop, path, inst)
        }
    }
    pub fn now_full(&mut self, pl: Pl, ty: Ty) {
        if self.sol.drops(ty) != Tri::No
            && let Some(path) = self.path_of(pl)
        {
            self.event(EventKind::Full, path, 0)
        }
    }
    pub fn called(&mut self, pl: Pl, closure: u32) {
        if let Some(path) = self.path_of(pl) {
            self.event(EventKind::Call, path, closure)
        }
    }

    // Labels.

    /// A label for later. What is alive now is alive there.
    pub fn label(&mut self) -> LabelId {
        // Operands that wait get their place now, so that it is there also on the way over the label.
        self.flush_waits();
        let label = LabelId::new(self.s.f.code.labels.len());
        let chain = self.head();
        self.s.f.code.labels.push(Label { at: 0, chain });
        let tracked = !self.s.f.sched.is_empty() || !self.s.f.outer_paths.is_empty() || self.s.f.id > 0;
        self.s.f.labels.push(LabelInfo { used: false, tracked });
        if tracked {
            self.event(EventKind::Open, label.0, NONE)
        }
        label
    }
    fn edge(&mut self, label: LabelId) {
        self.s.f.labels[label.index()].used = true;
        if self.s.f.labels[label.index()].tracked {
            self.event(EventKind::Edge, label.0, 0)
        }
    }
    /// Goes there from the same scope, or out of scopes, whose values are dropped on the way.
    pub fn goto(&mut self, label: LabelId) {
        if !self.s.f.live {
            return;
        }
        let (head, chain) = (self.head(), self.s.f.code.labels[label.index()].chain);
        let ty = self.sol.ty.plain.never;
        if head == chain {
            self.emit(Op::Jump, 0, 0, ty, label.0, 0);
        } else {
            self.emit(Op::Exit, 0, 0, ty, head.map_or(0, |id| id.0 + 1), label.0);
        }
        self.edge(label);
        self.s.f.live = false;
    }
    pub fn unless(&mut self, op: Operand, label: LabelId) {
        if !self.s.f.live {
            return;
        }
        self.emit(Op::Unless, 0, 0, self.sol.ty.plain.unit, op.bits(), label.0);
        self.edge(label);
    }
    pub fn switch(&mut self, op: Operand, cases: &[(u128, LabelId)]) {
        if !self.s.f.live {
            return;
        }
        let from = self.s.out.cases.len() as u32;
        self.s.out.cases.extend_from_slice(cases);
        self.emit(Op::Switch, 0, cases.len() as u16, self.sol.ty.plain.unit, op.bits(), from);
        for (_, label) in cases {
            self.edge(*label)
        }
    }
    pub fn put(&mut self, label: LabelId) {
        self.flush_waits();
        let at = self.s.f.code.insts.len() as u32;
        self.s.f.code.labels[label.index()].at = at;
        let LabelInfo { used, tracked } = self.s.f.labels[label.index()];
        let before = self.s.f.live;
        self.s.f.live |= used;
        if tracked {
            self.event(EventKind::Place, label.0, before.into())
        }
        self.s.f.last_label = at;
    }
    /// A label here, to which later code goes back.
    pub fn loop_head(&mut self) -> LabelId {
        self.flush_waits();
        let label = LabelId::new(self.s.f.code.labels.len());
        let at = self.s.f.code.insts.len() as u32;
        let chain = self.head();
        self.s.f.code.labels.push(Label { at, chain });
        let tracked = !self.s.f.sched.is_empty() || self.s.f.id > 0;
        self.s.f.labels.push(LabelInfo { used: true, tracked });
        if tracked {
            self.event(EventKind::Loop, label.0, 0)
        }
        self.s.f.last_label = at;
        label
    }
    /// A label that was put just here would belong to what comes next. Instructions may be put between.
    pub fn end_label(&mut self) {
        if self.s.f.live && self.s.f.last_label == self.s.f.code.insts.len() as u32 {
            self.write(Op::Nop, 0, 0, self.sol.ty.plain.unit, 0, 0);
        }
    }
    pub fn position(&self) -> (u32, u32) {
        (self.s.f.code.insts.len() as u32, self.s.f.events.len() as u32)
    }
    /// What was written since `from` runs at `at`.
    pub fn move_code(&mut self, at: (u32, u32), from: (u32, u32)) {
        self.end_label();
        let to = self.position();
        if at.0 == from.0 || from.0 == to.0 {
            return;
        }
        let head = self.head();
        swap(&mut self.s.f.code, &mut self.s.f.moved, at, from, to, head);
    }

    /// The same for a piece that leaves nothing behind.
    pub fn move_late(&mut self, at: (u32, u32), from: (u32, u32)) {
        self.end_label();
        let to = self.position();
        if at.0 == from.0 || from.0 == to.0 {
            return;
        }
        // BACK: a change of an earlier element of an array runs where the element was made.
        self.s.f.moved.push(Moved {
            at: at.0,
            from: from.0,
            to: to.0,
            event_at: at.1,
            event_from: from.1,
            event_to: to.1,
        });
    }

    pub fn ret(&mut self, op: Operand) {
        if !self.s.f.live {
            return;
        }
        let head = self.head().map_or(0, |id| id.0 + 1);
        self.emit(Op::Return, 0, 0, self.sol.ty.plain.never, op.bits(), head);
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
            join: NONE,
            local: LocalId(0),
            end,
            levels: Vec::new(),
            failed: false,
            facts: Vec::new(),
        }
    }

    /// Takes one more value. It is in the join's place afterwards.
    pub fn merge_value(&mut self, m: &mut Merge, val: Val) {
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
                    return self.mismatch(val);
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
                        self.fact_adjusts(m.facts[i], adj, before)
                    }
                    // Changed again after this, it would not be itself any longer.
                    m.plain = false;
                    let is_ref = matches!(self.sol.ty.kind(before), TyKind::Ref { .. });
                    match adj {
                        _ if m.join == NONE => {}
                        // BACK: a later value changes the type of earlier ones: one entry for all of them.
                        Adj { last: Some(change), derefs, .. } if derefs <= 1 => {
                            self.s.out.joins[m.join as usize].changes.push((inst, change))
                        }
                        Adj { derefs: 1, last: None, .. } if is_ref => {}
                        _ => {
                            // BACK: the same, but a call is needed: they get a label of their own, and the change is
                            // written behind the arms.
                            m.levels.push((m.end, m.local, before, adj));
                            m.end = self.label_like(m.end);
                            m.join = NONE;
                        }
                    }
                    m.now = Some(ty);
                    if m.join != NONE {
                        self.s.out.locals[m.local.index()].ty = ty
                    }
                    val
                }
                None => {
                    m.failed = true;
                    // Nothing more is said of the others.
                    m.now = Some(self.sol.ty.error());
                    return self.mismatch(val);
                }
            },
        };
        m.pushed += 1;
        if self.facts.is_some() && val.fact != NONE {
            m.facts.push(val.fact)
        }
        let ty = m.now.expect("set above");
        if !self.s.f.live {
            return;
        }
        let op = self.use_val(val);
        if self.sol.ty.shallow(ty) == self.sol.ty.plain.unit {
            return;
        }
        if m.join == NONE {
            m.local = self.new_local(ty, None);
            self.s.loose[m.local.index()] = true;
            let place = self.place_id(Pl::of(m.local));
            self.s.out.joins.push(Join { place, changes: Vec::new() });
            m.join = self.s.out.joins.len() as u32 - 1;
        }
        self.emit(Op::Join, 0, 0, ty, m.join, op.bits());
    }
    fn label_like(&mut self, label: LabelId) -> LabelId {
        // The state that counts for the first one began earlier; it counts for both.
        let new = LabelId::new(self.s.f.code.labels.len());
        let chain = self.s.f.code.labels[label.index()].chain;
        self.s.f.code.labels.push(Label { at: 0, chain });
        let tracked = self.s.f.labels[label.index()].tracked;
        self.s.f.labels.push(LabelInfo { used: false, tracked });
        if tracked {
            self.s
                .f
                .events
                .push(Event { kind: EventKind::Open, a: new.0, b: label.0, seq: self.s.f.seq })
        }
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
            let to = m.levels.get(i + 1).map_or(m.local, |level| level.1);
            let val = self.val(from, Is::Place(Pl::of(local)));
            let val = self.adjust(val, adj, self.s.out.locals[to.index()].ty, false, NONE);
            let op = self.use_val(val);
            let place = self.place_id(Pl::of(to));
            self.emit(Op::Store, 0, 0, val.ty, place.0, op.bits());
        }
        self.put(m.end);
        if m.join == NONE || self.sol.ty.shallow(ty) == self.sol.ty.plain.unit {
            let unit = self.unit();
            let is = if self.s.f.live {
                Is::Op(unit)
            } else {
                Is::Op(Operand::value(DEAD as usize))
            };
            return self.val(ty, is);
        }
        // It is read once, so it can be moved also if it could be copied.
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
                (TyKind::FnDef(p, _), TyKind::FnDef(q, _)) if p == q => None,
                (TyKind::FnDef(..), TyKind::FnDef(..) | TyKind::Closure(..))
                | (TyKind::Closure(..), TyKind::FnDef(..) | TyKind::Closure(..)) => self.sig_pointer(before),
                _ => None,
            };
            if let Some(pointer) = sig {
                let trial = self.sol.trial();
                if let (Some(old), Some(new)) = (self.sol.coerce(before, pointer), self.sol.coerce(ty, pointer))
                    && plain
                {
                    self.sol.keep(trial);
                    let val = self.adjust(val, new, pointer, false, NONE);
                    return Some(Widen::Old(old, pointer, val));
                }
                self.sol.undo(trial);
                return None;
            }
        }
        if let Some((val, adj)) = self.coerce_to(val, before, false) {
            return Some(Widen::New(val, adj));
        }
        // Earlier values that were changed already cannot change again.
        if !plain {
            return None;
        }
        let adj = self.sol.coerce(before, ty)?;
        self.flush();
        Some(Widen::Old(adj, ty, val))
    }
    /// The function pointer that a function or closure can become.
    fn sig_pointer(&mut self, ty: Ty) -> Option<Ty> {
        match self.sol.ty.kind(ty) {
            TyKind::FnDef(id, tys) => {
                let sig = self.sol.door.solver().fns[&D(id.0)].sig.e;
                Some(self.sol.inst(sig, tys))
            }
            TyKind::Closure(d, _) => {
                let sig = self.sol.closure(d)?.sig_var;
                let sig = self.sol.ty.resolve(sig);
                let K::FnPtr(_, count) = self.sol.ty.a.ts.k(sig) else {
                    return None;
                };
                let (params, ret) = (self.sol.ty.a.ts.kid(sig, 0), self.sol.ty.a.ts.kid(sig, 1));
                let mut all = self.sol.ty.a.ts.kids(params).to_vec();
                all.push(ret);
                let how = self.sol.door.global().text("1,0,Rust");
                Some(self.sol.ty.mk(K::FnPtr(how, count), &all))
            }
            _ => None,
        }
    }

    /// Is nothing done to a value of this type that is to have this very type? A reference is borrowed again, `!`
    /// becomes anything, and rustc notes for a `Box<dyn T>` that it becomes one.
    fn stays(&self, ty: Ty) -> bool {
        match self.sol.ty.raw(ty) {
            TyKind::Int(_) | TyKind::Float(_) | TyKind::Bool | TyKind::Char | TyKind::Param(_) => true,
            TyKind::Adt(adt, _) => adt != self.sol.lang.box_,
            // Not told yet: then it is the same whatever it will be. One that was told may be a reference by now.
            TyKind::Var(_) => self.sol.ty.open_var(ty).is_some(),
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
        Some((self.adjust(val, adj, to, two_phase, NONE), adj))
    }
    /// Coerces a value, or says that it does not fit.
    pub fn fit(&mut self, val: Val, to: Ty, two_phase: bool) -> Val {
        match self.coerce_to(val, to, two_phase) {
            Some((val, _)) => val,
            None => {
                self.mismatch(val);
                Val { ty: to, is: Is::Op(Operand::value(DEAD as usize)), ..val }
            }
        }
    }
    pub fn mismatch(&mut self, val: Val) {
        if self.sol.ty.has_error(val.ty) {
            return;
        }
        // `a && b` begins where `a` does, but each may have a wrong type.
        let span = (self.place_of(val.first), self.s.tape.tok(val.last).at);
        if self.s.mismatches.contains(&span) {
            return;
        }
        self.s.mismatches.push(span);
        self.s.errors.push((Wrong::Mismatch.into(), span.0));
    }

    /// If something of a type is open, lets waiting obligations tell what they can.
    pub fn settle_if_open(&mut self, ty: Ty) -> Ty {
        if self.sol.has_news() && self.sol.ty.has_open(ty) {
            self.sol.settle()
        }
        self.sol.ty.shallow(ty)
    }

    /// The closure that a type is, by its number.
    pub fn closure_of(&self, ty: Ty) -> Option<u32> {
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
        Pl { local, from: 0, len: 0, over: NONE }
    }
}

/// The instructions `from..to` run before those of `at..from`. `head`: what is scheduled after both.
pub fn swap(
    code: &mut FnCode,
    moved: &mut Vec<Moved>,
    at: (u32, u32),
    from: (u32, u32),
    to: (u32, u32),
    head: Option<DropId>,
) {
    if at.0 == from.0 || from.0 == to.0 {
        return;
    }
    // BACK: the right side of an assignment runs before the left, which was written first; so do its ways out have to
    // be changed.
    moved.push(Moved {
        at: at.0,
        from: from.0,
        to: to.0,
        event_at: at.1,
        event_from: from.1,
        event_to: to.1,
    });
    // A panic or a way out in the piece that runs last finds the values of the other.
    let unwind = &mut code.unwind;
    let last = unwind.partition_point(|(i, _)| *i < from.0);
    let there = unwind[..last].last().map_or(None, |(_, chain)| *chain);
    if unwind.get(last).is_none_or(|(i, _)| *i > from.0) {
        unwind.insert(last, (from.0, there))
    }
    let first = unwind.partition_point(|(i, _)| *i < at.0);
    for entry in &mut unwind[first..last] {
        entry.1 = head
    }
    if unwind[first].0 > at.0 {
        unwind.insert(first, (at.0, head))
    }
    for inst in &mut code.insts[at.0 as usize..from.0 as usize] {
        match inst.op {
            Op::Exit => inst.a = head.map_or(0, |id| id.0 + 1),
            Op::Return => inst.b = head.map_or(0, |id| id.0 + 1),
            _ => {}
        }
    }
}
