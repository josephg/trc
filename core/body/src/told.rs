//! What a borrow checker has to know beside the instructions: how long each variable and temporary lives, which scopes
//! a jump leaves, and which places are looked at though nothing is done with them. It is noted only if somebody wants
//! it (`Worker::tell`), and the instructions are the same with it and without.
//!
//! `FnCode::told` is a list in the order in which the code runs. Each entry has the number of instructions that run
//! before it, counted along `FnCode::order`.
//!
//! - **Scopes** are open from `Open` to `Close`, one within the other. A jump that goes to a label leaves all scopes
//!   that
//!   are open at the jump and not at the label (`Label` says where that is); a `Return` or a panic leaves all.
//! - **A local** belongs to the scope that its last `Begin` names. When that ends, so do its locals, the last one
//!   first,
//!   each right after its drop, if it has one. On the straight way `End` says so for each. For a jump it follows from
//!   the
//!   scopes. An end of something that did not begin on this way, or has ended, says nothing.
//! - **`Taken`:** the value of a block is written as the place that it lies in, and used only when the variables of the
//!   block have ended. It has to be read as if a temporary of its own had taken it at this point, and the operand with
//!   this place, which no other operand has but copies of a guard, used that temporary.

use crate::check::Check;
use crate::code::{CalleeId, LabelId, LocalId, Operand, Place, PlaceId};
use crate::door::Door;
use crate::drops::{in_order, Piece};
use crate::emit::{FnCx, Is, Pl, Position, ScopeNo, Val, What};
use crate::items::Generics;
use crate::pat::PatId;
use crate::ty_parse::Takes;
use crate::types::Ty;
use derust_traits::term::Settled;
use rustc_hash::FxHashMap;

/// In a written type: the placeholders from here on are lifetimes that are left out, each with a number of its own in
/// that type. They mean something new for each type. A closure binds those of its parameters.
pub const LEFT_OUT: u32 = 1 << 25;
/// The same for the lifetimes of objects, as in `Arc<dyn A>`, which no closure binds: the body tells what they are.
pub const FOUND_OUT: u32 = 1 << 26;
/// The same for an object right behind a lifetime that is left out, as in `&dyn A`, with the number of that one: a
/// closure binds them as one, but elsewhere the body tells what each is.
pub const BESIDE: u32 = 3 << 25;

id!(
    /// A scope of variables or temporaries, numbered within its function or closure. A copied guard has the same
    /// scopes.
    LiveScope,
    TellId,
);

/// How much a body tells.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Tells {
    #[default]
    Nothing,
    /// Scopes, and what is looked at: enough to know whether each value is there.
    Scopes,
    /// Also types with the lifetimes that are written, for which their tokens are read once more.
    All,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tell<T = Settled> {
    Open(LiveScope),
    Close(LiveScope),
    /// It may have been written before: the place in which arms meet begins behind them.
    Begin(LocalId, LiveScope),
    End(LocalId),
    Taken(PlaceId),
    Label(LabelId),
    /// A `match` or a pattern is about this place, so it has to be there. Nothing need be read of it. With the place in
    /// the text at which its value begins. In a closure also of a variable around it, which it need not capture for
    /// this.
    Look(Place, u32),
    /// `let _ = place;`: it is named, and may be gone.
    Mention(Place),
    /// `place;`, of a type that is `Copy`: it is read, for nothing.
    Read(Place),
    /// `let name: T;`, or the parameter of a closure: with its lifetimes, the type is this one. So it is for all types
    /// from here on: `Erased` is a lifetime that is left out, and associated types are not replaced.
    Typed(LocalId, T),
    /// The same of a value: `let _: T = value;`, `value as T`.
    Valued(Operand, T),
    /// The same of the value that lies in a place now, and is read or looked at next.
    ValuedAt(Place, T),
    /// `let _: T;`: the type has to make sense.
    Stated(T),
    /// `|..| -> T`
    Result(T),
    /// A type or lifetime that a path names, for what the path leads to.
    Named(PathTo, PathPart, T),
}

impl<T> Tell<T> {
    /// The same with other types.
    #[inline]
    pub fn with<U>(self, f: &mut impl FnMut(T) -> U) -> Tell<U> {
        match self {
            Tell::Open(scope) => Tell::Open(scope),
            Tell::Close(scope) => Tell::Close(scope),
            Tell::Begin(local, scope) => Tell::Begin(local, scope),
            Tell::End(local) => Tell::End(local),
            Tell::Taken(place) => Tell::Taken(place),
            Tell::Label(label) => Tell::Label(label),
            Tell::Look(place, at) => Tell::Look(place, at),
            Tell::Mention(place) => Tell::Mention(place),
            Tell::Read(place) => Tell::Read(place),
            Tell::Typed(local, ty) => Tell::Typed(local, f(ty)),
            Tell::Valued(op, ty) => Tell::Valued(op, f(ty)),
            Tell::ValuedAt(place, ty) => Tell::ValuedAt(place, f(ty)),
            Tell::Stated(ty) => Tell::Stated(f(ty)),
            Tell::Result(ty) => Tell::Result(f(ty)),
            Tell::Named(to, part, ty) => Tell::Named(to, part, f(ty)),
        }
    }
}

/// What a path has led to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PathTo {
    Callee(CalleeId),
    /// The name of a function, or a constant.
    Value(Operand),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PathPart {
    /// `T::name`, `<T as Trait>::name`
    SelfType,
    /// An argument of the trait, by its number among the trait's own parameters; `Self` is 0.
    OfTrait(u32),
    /// An argument behind the last name, by its number among all parameters of the item.
    Own(u32),
}

/// Whose type it is that was read before its place in the code is there.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Written {
    /// By the token `as`.
    Cast(u32),
    Param(PatId),
    /// Of the closure that begins with this token.
    Result(u32),
}

/// How much there was at some moment: values that are dropped, and variables that end.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Level {
    pub sched: u32,
    pub lives: u32,
}
impl Level {
    /// How much more this is than what there was before. What goes into a scope further out, as a temporary that lives
    /// longer, comes below both, so only the difference stays right.
    pub fn since(self, before: Level) -> Level {
        Level { sched: self.sched - before.sched, lives: self.lives - before.lives }
    }
    /// The level that is so much above this one.
    pub fn plus(self, more: Level) -> Level {
        Level { sched: self.sched + more.sched, lives: self.lives + more.lives }
    }
}

/// What is noted while a function is read.
#[derive(Default)]
pub struct Telling {
    on: bool,
    types: bool,
    /// The scopes that are open.
    scopes: Vec<LiveScope>,
    count: u32,
    /// All locals that live, in the order in which they will end, the last one first.
    lives: Vec<LocalId>,
    taken: Option<PlaceId>,
    /// With the number of instructions that stand before it.
    pub list: Vec<(u32, Tell<Ty>)>,
}

impl Telling {
    /// With the same list, which nobody adds to.
    pub fn twin(&self) -> Telling {
        Telling { list: self.list.clone(), ..Telling::default() }
    }
    pub fn clear(&mut self, tells: Tells) {
        let Telling { on, types, scopes, count, lives, taken, list } = self;
        scopes.clear();
        lives.clear();
        list.clear();
        (*on, *types) = (tells != Tells::Nothing, tells == Tells::All);
        (*count, *taken) = (0, None);
    }
}

impl<W: Door> Check<'_, '_, W> {
    fn tell(&mut self, tell: Tell<Ty>) {
        let f = &mut *self.s.f;
        let id = TellId::new(f.telling.list.len());
        f.telling.list.push((f.code.insts.len() as u32, tell));
        f.events.push(What::Told(id));
    }
    /// Does somebody want to know of written types, and is this ever reached?
    pub fn tells_here(&self) -> bool {
        self.s.f.telling.types && self.s.f.live
    }
    /// A variable has this type as it is written.
    pub fn tell_type(&mut self, local: LocalId, ty: Option<Ty>) {
        if let Some(ty) = ty.filter(|_| self.tells_here()) {
            self.tell(Tell::Typed(local, ty))
        }
    }
    /// The same of any value.
    pub fn tell_value(&mut self, val: &Val, ty: Option<Ty>) {
        let Some(ty) = ty.filter(|_| self.tells_here()) else {
            return;
        };
        match val.is {
            Is::Op(op) => self.tell(Tell::Valued(op, ty)),
            Is::Place(Pl { local, from, len, .. }) => self.tell(Tell::ValuedAt(Place { local, from, len }, ty)),
            // What a reference leads to that has no place of its own.
            Is::Behind(..) => {}
        }
    }
    pub fn tell_stated(&mut self, ty: Option<Ty>) {
        if let Some(ty) = ty.filter(|_| self.tells_here()) {
            self.tell(Tell::Stated(ty))
        }
    }
    pub fn tell_result(&mut self, ty: Option<Ty>) {
        if let Some(ty) = ty.filter(|_| self.tells_here()) {
            self.tell(Tell::Result(ty))
        }
    }
    /// The arguments that were just read from `start` on, for the parameters from `from` on.
    pub fn tell_args(&mut self, start: u32, part: fn(u32) -> PathPart, generics: &Generics, from: usize) {
        if self.tells_here()
            && let Some(args) = self.as_written(start, |p| p.generic_args(generics, from, Takes::OfTrait))
        {
            let args = (from as u32..).zip(args).map(|(n, ty)| (part(n), ty));
            self.s.path_types.extend(args)
        }
    }
    /// The path that was read last leads there.
    pub fn tell_path(&mut self, to: PathTo) {
        if self.tells_here() {
            let named: Vec<_> = self.s.path_types.drain(..).collect();
            for (part, ty) in named {
                self.tell(Tell::Named(to, part, ty))
            }
        }
    }

    /// How much there is now.
    pub fn level(&self) -> Level {
        Level { sched: self.s.f.sched.len() as u32, lives: self.s.f.telling.lives.len() as u32 }
    }
    /// How much of it belongs to the innermost scope.
    pub fn level_within(&self) -> Level {
        self.level().since(self.scope_level())
    }
    /// What the code between two levels has scheduled ends before what came since: it ran after that.
    pub fn end_later(&mut self, levels: [Level; 2]) {
        let base = self.scope_level();
        let [from, to] = levels.map(|level| base.plus(level));
        let turn = |from: u32, to: u32| (from as usize, (to - from) as usize);
        let (at, count) = turn(from.sched, to.sched);
        self.s.f.sched[at..].rotate_left(count);
        let (at, count) = turn(from.lives, to.lives);
        self.s.f.telling.lives[at..].rotate_left(count);
    }
    /// How much there was when the innermost scope began.
    pub fn scope_level(&self) -> Level {
        self.s.f.marks.last().copied().unwrap_or_default()
    }

    pub fn tell_open(&mut self) {
        if self.s.f.telling.on {
            let scope = LiveScope(self.s.f.telling.count);
            self.s.f.telling.count += 1;
            self.s.f.telling.scopes.push(scope);
            self.tell(Tell::Open(scope))
        }
    }
    /// All that is left in the scope has ended; `to`: how much there was when it began.
    pub fn tell_close(&mut self, to: Level) {
        if self.s.f.telling.on {
            self.s.f.telling.lives.truncate(to.lives as usize);
            let scope = self.s.f.telling.scopes.pop().expect("a scope is open");
            self.tell(Tell::Close(scope))
        }
    }
    /// The local lives from here on, up to the end of `scope` or of the innermost one.
    pub fn begin_life(&mut self, local: LocalId, scope: Option<ScopeNo>) {
        if !self.s.f.telling.on {
            return;
        }
        let f = &mut *self.s.f;
        let lives = &mut f.telling.lives;
        // One that is known goes to another scope, or above what has begun since.
        let known = lives.iter().rposition(|is| *is == local);
        if let Some(at) = known {
            lives.remove(at);
            for mark in &mut f.marks {
                mark.lives -= u32::from(mark.lives as usize > at)
            }
        }
        // The scope that begins within it, if there is one.
        let inner = scope.map_or(f.marks.len(), |scope| scope.index() + 1);
        let at = f.marks.get(inner).map_or(lives.len(), |mark| mark.lives as usize);
        lives.insert(at, local);
        for mark in &mut f.marks[inner..] {
            mark.lives += 1
        }
        let scope = f.telling.scopes[inner - 1];
        self.tell(Tell::Begin(local, scope))
    }
    /// It ends after these, though it began later: operands that wait are dropped before the temporaries of the
    /// statement.
    pub fn end_life_after(&mut self, local: LocalId, others: &[LocalId]) {
        let lives = &mut self.s.f.telling.lives;
        let Some(at) = lives.iter().rposition(|is| *is == local) else {
            return;
        };
        if let Some(lowest) = lives
            .iter()
            .rposition(|is| others.last() == Some(is))
            .filter(|lowest| *lowest < at)
        {
            lives.remove(at);
            lives.insert(lowest, local)
        }
    }
    /// How many of those that live are above this one, or since `to`, if it is `None`.
    fn lives_above(&self, local: Option<LocalId>, to: Level) -> usize {
        let lives = &self.s.f.telling.lives;
        let known = local.and_then(|local| lives.iter().rposition(|is| *is == local));
        known.map_or(to.lives as usize, |at| at + 1)
    }
    /// Says that all end that live since `from`, down to this one, which is dropped next, or down to `to`. Gives how
    /// many are left.
    pub fn end_lives(&mut self, from: usize, local: Option<LocalId>, to: Level) -> usize {
        if !self.s.f.telling.on {
            return 0;
        }
        let down = self.lives_above(local, to).min(from);
        if self.s.f.live {
            for i in (down..from).rev() {
                self.tell(Tell::End(self.s.f.telling.lives[i]))
            }
        }
        down
    }

    /// Those that live since `level` have ended for good, but for some.
    pub fn forget_lives(&mut self, level: Level, is_kept: impl Fn(LocalId) -> bool) {
        if !self.s.f.telling.on {
            return;
        }
        for i in (level.lives as usize..self.s.f.telling.lives.len()).rev() {
            let local = self.s.f.telling.lives[i];
            if !is_kept(local) {
                self.s.f.telling.lives.remove(i);
                if self.s.f.live {
                    self.tell(Tell::End(local))
                }
            }
        }
    }

    /// The operand is used behind the end of the scope that it comes from.
    pub fn tell_taken(&mut self, place: PlaceId) {
        if self.s.f.telling.on && self.s.f.live && self.s.f.telling.taken != Some(place) {
            self.s.f.telling.taken = Some(place);
            self.tell(Tell::Taken(place))
        }
    }
    pub fn tell_label(&mut self, label: LabelId) {
        if self.s.f.telling.on {
            self.tell(Tell::Label(label))
        }
    }
    /// The expression that begins with this token is used by this place.
    pub fn tell_spot(&mut self, place: PlaceId, first: u32) {
        if self.s.f.telling.on {
            let first = self.place_of(first);
            self.tell_spot_at(place, first)
        }
    }
    /// The same by the place in the text.
    pub fn tell_spot_at(&mut self, place: PlaceId, first: u32) {
        if self.s.f.telling.on {
            debug_assert!(self.s.out.spots.last().is_none_or(|last| last.0 < place));
            self.s.out.spots.push((place, first))
        }
    }
    /// The value that a pattern is about lies there now.
    pub fn tell_look(&mut self, first: u32, pl: Pl) {
        if self.s.f.telling.on && self.s.f.live {
            let first = self.place_of(first);
            self.tell(Tell::Look(Place { local: pl.local, from: pl.from, len: pl.len }, first))
        }
    }
    /// The value is a place, and nothing is done with it. Not told of a variable outside of the closure: that would
    /// have to be captured for it, which it is not.
    pub fn tell_place(&mut self, val: &Val, tell: impl FnOnce(Place) -> Tell<Ty>) {
        if self.s.f.telling.on
            && self.s.f.live
            && let Is::Place(pl) = val.is
            && self.s.out.locals[pl.local.index()].owner == self.s.f.id
        {
            // No number is given to the place, as the instructions must not know of it.
            self.tell(tell(Place { local: pl.local, from: pl.from, len: pl.len }))
        }
    }
}

/// What was told, in the order in which the code runs.
pub fn in_running_order(f: &FnCx, settle: &mut impl FnMut(Ty) -> Settled) -> Vec<(u32, Tell)> {
    if f.telling.list.is_empty() {
        return Vec::new();
    }
    if f.moved.is_empty() {
        return f.telling.list.iter().map(|(at, tell)| (*at, tell.with(settle))).collect();
    }
    // Instructions and events are counted together, so that pieces of code take along what was told in them.
    let whole = Position { inst: f.code.insts.len() as u32, event: f.events.len() as u32 };
    let start = Position { inst: 0, event: 0 };
    let sum = |position: Position| position.inst + position.event;
    let mut known: FxHashMap<u32, Position> =
        [start, whole].map(|position| (sum(position), position)).into_iter().collect();
    let mut pieces = Vec::with_capacity(f.moved.len());
    for moved in &f.moved {
        let [at, from, to] = moved.positions();
        known.extend([at, from, to].map(|position| (sum(position), position)));
        pieces.push(Piece { at: sum(at), from: sum(from), to: sum(to) })
    }
    let mut order = in_order(sum(whole), &pieces);
    if order.is_empty() {
        order.push((0, sum(whole)))
    }
    let mut told = Vec::with_capacity(f.telling.list.len());
    let mut ran = 0;
    for (from, to) in order {
        let (from, to) = (known[&from], known[&to]);
        for event in &f.events[from.event as usize..to.event as usize] {
            if let What::Told(id) = event {
                let (inst, tell) = f.telling.list[id.index()];
                told.push((ran + inst - from.inst, tell.with(settle)))
            }
        }
        ran += to.inst - from.inst
    }
    told
}
