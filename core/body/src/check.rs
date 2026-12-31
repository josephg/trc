//! One body while it is checked.

use crate::code::open::{Code, FnCode};
use crate::code::*;
use crate::door::Door;
use crate::emit::*;
use crate::facts::{Facts, Span};
use crate::guards::GuardCopy;
use crate::index::Tape;
use crate::items::*;
use crate::nodes::NodeId;
use crate::pat::{PatId, PatOf, Pats};
use crate::paths::{PathId, Paths};
use crate::problem::{Missing, Problem, Wrong};
use crate::solve::Solver;
use crate::token::{Kind, Literal, Mark, Symbol, Text, Tok, Toks};
use crate::told::{PathPart, Written};
use crate::ty_parse::TyParser;
use crate::types::{AssocId, Ty, Tys};
use crate::walk::Cx;
use crate::write::ListAt;
use derust_traits::items::CoroutineKind;
use derust_traits::term::Kind as TermKind;
use rustc_hash::FxHashMap;
use std::ops::Range;

/// What needs no `unsafe` although it names a place that otherwise does. rustc: `UnsafetyVisitor::visit_expr`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lent {
    /// The left side of `=`: a field of a union, down to the first `*` or index.
    Assigned,
    /// `&raw const` of a `static mut`, of what is behind a raw pointer, or of a field of a union.
    Raw,
    /// What a field is taken of for a raw pointer: at most a field of a union needs nothing.
    RawField,
}

/// What the surroundings know of an expression's type. rustc: `Expectation`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Want {
    None,
    Is(Ty),
    Cast(Ty),
    Unsized(Ty),
}

/// What was written with a choice open.
pub enum Late {
    Copy(LateCopy),
    Cast(LateCast),
    Un(LateUn),
    Bin(LateBin),
    Assign(LateAssign),
    Call(LateCall),
    Borrow(LateBorrow),
}

/// Instruction `Use` that moves, if the type is not `Copy`.
pub struct LateCopy {
    pub f: ClosureId,
    pub inst: InstId,
    pub ty: Ty,
}
pub struct LateCast {
    pub f: ClosureId,
    pub inst: Option<InstId>,
    pub val: Val,
    pub to: Ty,
    pub tok: u32,
}
/// A call of `not` or `neg` that is built in if this is a number or `bool`.
pub struct LateUn {
    pub f: ClosureId,
    pub call: InstId,
    pub not: bool,
    pub ty: Ty,
    pub callee: CalleeId,
    pub fact: Option<CallFact>,
}
/// A call that is built in if both are numbers.
pub struct LateBin {
    pub f: ClosureId,
    pub call: InstId,
    pub op: BinOp,
    pub lhs: Ty,
    pub rhs: Ty,
    pub callee: CalleeId,
    pub fact: Option<CallFact>,
    pub sides: [Fact; 2],
}
/// The same for `op=`: built in, the right side runs first, and the instruction behind the call stores.
pub struct LateAssign {
    pub f: ClosureId,
    pub borrow: InstId,
    pub call: InstId,
    pub op: BinOp,
    pub lhs: Ty,
    pub rhs: Ty,
    pub place: PlaceId,
    pub callee: CalleeId,
    pub fact: Option<CallFact>,
    pub side: Fact,
    pub order: Sides,
}
/// Where the code of both sides of an assignment stands.
#[derive(Clone, Copy)]
pub struct Sides {
    pub lhs: Position,
    pub rhs: Position,
    pub end: Position,
}
/// `&` of a temporary with the value of a constant, which is lent in its place if the type then says that it may be.
pub struct LateBorrow {
    pub f: ClosureId,
    pub borrow: InstId,
    pub of: ConstIx,
}
/// A call of a closure whose kind is not known.
pub struct LateCall {
    pub f: ClosureId,
    pub borrow: InstId,
    pub callee: CalleeId,
    pub ty: Ty,
    pub fact: Option<CallFact>,
    pub expr: Fact,
    /// The calls on the way to what is called.
    pub over: Option<OverId>,
}

/// One pair of a name and what it stands for.
struct Name {
    sym: Symbol,
    mark: Mark,
    local: LocalId,
    /// The token at which it is declared.
    at: u32,
    before: u32,
}

/// A `match` or pattern whose arms are looked at when its types are known.
pub struct Exhaust {
    pub pats: Vec<PatId>,
    /// Of a `match`, all of them, with whether a guard follows.
    pub arms: Vec<(PatId, bool)>,
    pub ty: Ty,
    /// The value is there for sure: it is no place behind a pointer, nor in a union.
    pub is_there: bool,
    pub tok: u32,
    pub wrong: Wrong,
}

/// A value that is repeated and must be `Copy` if there is more than one.
pub struct Repeated {
    pub ty: Ty,
    pub len: Ty,
    pub tok: u32,
}

/// All that is noted of one body. It stays with the worker, which lends it to one body after the other; `clear` empties
/// it, so that nothing of one can be seen by the next.
#[derive(Default)]
pub struct BodyState {
    pub tape: Tape,
    /// The patterns of the parameters, each with an `END` behind it.
    params: Toks,
    /// By symbol: the place of its last name in `names`, plus one.
    pub latest: Vec<u32>,
    names: Vec<Name>,
    /// Scopes of blocks that have items, with the number of names when each began.
    pub scopes: Vec<(ScopeId, u32)>,
    /// See `Checked::has`.
    pub has: Qualities,
    pub out: Code,
    /// The code when all types are known: see `Check::finish`.
    pub settled: crate::code::Code,
    /// By local: its path, if it is dropped; and whether it is the place of a join.
    pub path: Vec<Option<PathId>>,
    pub loose: Vec<bool>,
    pub guard_copies: Vec<GuardCopy>,
    pub sig_of_async: Option<crate::flow::SigOfAsync>,
    /// Of each local: if it is a temporary, the value that was stored there.
    pub holds: Vec<Operand>,
    pub paths: Paths,
    pub f: Box<FnCx>,
    pub outer: Vec<Box<FnCx>>,
    pub done: Vec<Option<Box<FnCx>>>,
    /// Emptied, for the next functions: their lists keep their memory.
    spare: Vec<Box<FnCx>>,
    /// The same for the code of functions that has gone out.
    spare_code: Vec<FnCode>,
    /// Closures in the order in which they end.
    pub ended: Vec<ClosureId>,
    pub wholes: Vec<crate::coroutine::WholeForm>,
    pub overs: Vec<Over>,
    pub late: Vec<Late>,
    pub repeats: Vec<Repeated>,
    /// Types whose `Drop::drop` is called by name, with the token. Nobody may, but for the trait's own functions.
    pub destroyed: Vec<(Ty, u32)>,
    /// Arguments that a C function takes behind its parameters, with the token.
    pub variadic: Vec<(Ty, u32)>,
    pub lints: crate::lints::Lints,
    pub pats: Pats,
    pub exhaust: Vec<Exhaust>,
    /// During a guard: what a name of the pattern stands for.
    pub alias: Vec<(LocalId, Val)>,
    /// With the place in the text.
    pub errors: Vec<(Problem, u32)>,
    /// Errors that rustc finds only when integers have fallen back.
    pub bad_casts: Vec<(Wrong, u32)>,
    /// Expressions whose type was said to be wrong.
    pub mismatches: Vec<(u32, u32)>,
    /// Of closures whose parameters are read: what is expected of them.
    pub expected: Vec<crate::flow::Expected>,
    /// How many names there were when each closure began.
    pub closure_names: Vec<u32>,
    pub nodes: crate::nodes::Nodes,
    /// What was left out in the type that was read last.
    pub holes_of_type: Vec<Ty>,
    /// Types as they are written, until somebody comes to where they are used.
    pub written: FxHashMap<Written, Ty>,
    /// The same of the path that is read, by where each stands in it.
    pub path_types: Vec<(PathPart, Ty)>,
    /// Why the last path that means nothing does so, and at which token.
    pub unnamed: crate::path::NoName,
    /// Whether `FnCode::told` is wanted.
    pub tells: crate::told::Tells,
    /// Emptied before each use.
    pub walk: crate::drops::Walk,
}

impl BodyState {
    pub fn clear(&mut self) {
        // All fields by name: a new one cannot be forgotten.
        let BodyState {
            tape,
            params,
            latest,
            names,
            scopes,
            has,
            out,
            settled,
            path,
            loose,
            guard_copies,
            sig_of_async,
            holds,
            paths,
            f,
            outer,
            done,
            spare,
            spare_code,
            ended,
            wholes,
            overs,
            late,
            repeats,
            destroyed,
            variadic,
            lints,
            pats,
            exhaust,
            alias,
            errors,
            bad_casts,
            mismatches,
            expected,
            closure_names,
            nodes,
            holes_of_type,
            written,
            path_types,
            unnamed,
            tells,
            walk: _,
        } = self;
        for name in names.drain(..) {
            latest[name.sym.index()] = 0
        }
        tape.clear();
        params.clear();
        scopes.clear();
        *has = Qualities::default();
        // The lists of what went out, or of what somebody gave for that, serve once more.
        let mut old = std::mem::take(settled);
        let nothing = &mut |_| unreachable!("the lists are empty");
        spare_code.extend(old.fns.drain(..).map(|mut code| {
            code.clear();
            code.with(nothing)
        }));
        spare_code.extend(out.fns.drain(..).map(|mut code| {
            code.clear();
            code
        }));
        if out.locals.capacity() == 0 {
            clear_code(&mut old);
            *out = old.with(nothing)
        } else {
            clear_code(out)
        }
        path.clear();
        loose.clear();
        guard_copies.clear();
        *sig_of_async = None;
        holds.clear();
        paths.clear();
        for mut f in outer.drain(..).chain(done.drain(..).flatten()) {
            f.clear();
            spare.push(f);
        }
        f.clear();
        f.live = true;
        f.telling.clear(*tells);
        done.push(None);
        ended.clear();
        wholes.clear();
        overs.clear();
        late.clear();
        repeats.clear();
        destroyed.clear();
        variadic.clear();
        lints.clear();
        pats.clear();
        exhaust.clear();
        alias.clear();
        errors.clear();
        bad_casts.clear();
        mismatches.clear();
        expected.clear();
        closure_names.clear();
        nodes.clear();
        holes_of_type.clear();
        written.clear();
        path_types.clear();
        *unnamed = Default::default();
        lend_lists(f, spare_code);
    }
}

impl BodyState {
    pub fn new_fn(&mut self, id: ClosureId) -> Box<FnCx> {
        let mut f = self.spare.pop().unwrap_or_default();
        lend_lists(&mut f, &mut self.spare_code);
        (f.id, f.live) = (id, true);
        f.telling.clear(self.tells);
        f
    }
    pub fn give_back(&mut self, mut f: Box<FnCx>) {
        f.clear();
        self.spare.push(f);
    }
}

/// The lists of a function whose code went out are with that, and are given to the next one.
fn lend_lists(f: &mut FnCx, spare: &mut Vec<FnCode>) {
    if f.code.insts.capacity() == 0
        && let Some(code) = spare.pop()
    {
        f.code = code
    }
}
fn clear_code<T>(code: &mut crate::code::Code<T>) {
    let crate::code::Code {
        fns,
        locals,
        places,
        projs,
        consts,
        callees,
        joins,
        lists,
        cases,
        tys,
        ways,
        steps,
        spots,
        hidden,
    } = code;
    fns.clear();
    locals.clear();
    places.clear();
    projs.clear();
    consts.clear();
    callees.clear();
    joins.clear();
    lists.clear();
    cases.clear();
    tys.clear();
    ways.clear();
    steps.clear();
    spots.clear();
    hidden.clear();
}

/// What a worker keeps.
pub struct Kept<'w, W> {
    sol: Solver<'w, W>,
    body: BodyState,
}
impl<'w, W: Door> Kept<'w, W> {
    pub fn new(door: &'w W) -> Self {
        Kept { sol: Solver::new(door), body: BodyState::default() }
    }
    /// What a body came to and what it has relied on. `refused`: see `Check::finish`.
    pub fn checked(&mut self, refused: Option<Verdict<'static>>) -> Checked<'_> {
        Checked {
            verdict: refused.unwrap_or(Verdict::Code(&self.body.settled)),
            reads: self.sol.ty.a.take_reads(),
            asked: self.sol.door.list(),
            unstable: &self.sol.s.unstable,
            later: &self.sol.s.later,
            lints: &self.body.lints.found,
            has: self.body.has,
        }
    }
    pub fn tell(&mut self, tells: crate::told::Tells) {
        self.body.tells = tells
    }
    /// The code of the body that was read last, for as long as somebody wants it. The lists of `spare`, which nobody
    /// reads any more, serve for the next one.
    pub fn take_code(&mut self, spare: crate::code::Code) -> crate::code::Code {
        std::mem::replace(&mut self.body.settled, spare)
    }
    pub fn note_nothing(&mut self) {
        self.sol.note(false)
    }
    pub fn place(&self, token: u32) -> u32 {
        self.body.tape.place(token)
    }
}

pub struct Check<'w, 's, W> {
    pub body: BodyId,
    pub sol: &'s mut Solver<'w, W>,
    pub s: &'s mut BodyState,
    pub facts: Option<&'s mut Facts>,
    /// The next token.
    pub at: u32,
    /// The token of the body that instructions come from now.
    pub src: u32,
    /// Where the expression begins that instructions are written for; of a method call, the name of the method, and of
    /// a call of `index`, the `[`. A panic in them tells this place.
    pub told_at: u32,
    /// The same of the expression that gave the last value, within the blocks and brackets around it.
    pub value_at: u32,
    /// So many tokens are the body's own.
    own: u32,
    /// For the next of `overs`: the fact of what it borrows.
    pub over_base: Fact,
    /// The node that is all of its scope.
    pub own_scope: Option<NodeId>,
    /// Among the arguments of a call, but for what a `let` in there has.
    pub in_args: bool,
    /// What a method is looked up for next is a value that only this statement has.
    pub from_temporary: bool,
    /// The method that was called last gave a copy of the `&T` that it was called for: which, where, and that type.
    pub copied: Option<(FnId, u32, Ty)>,
    /// Within `unsafe { .. }`, or in an `unsafe fn`.
    pub in_unsafe: bool,
    /// The place that is walked next and is only assigned or gets a raw pointer, see `Lent`.
    pub lent: Option<(NodeId, Lent)>,
    /// The field of a union that needs `unsafe` unless its own field is taken as one of a union, too.
    pub spared: Option<u32>,
    /// What waits next is an operand of such an expression.
    pub owns: bool,
    /// No struct literal may begin here, as in the condition of an `if`.
    pub no_struct: bool,
    /// Whose pattern gets its types.
    pub pat_of: PatOf,
}

impl<'w, 's, W: Door> Check<'w, 's, W> {
    pub fn new(kept: &'s mut Kept<'w, W>, body: BodyId, text: &mut Text, facts: Option<&'s mut Facts>) -> Self {
        let Kept { sol, body: s } = kept;
        s.clear();
        let item = sol.door.body(body);
        sol.begin(item.scope, item.env, item.own_trait);
        sol.body = Some(body);
        sol.ty.a.own.extend_from_slice(&item.own);
        sol.ty.a.sees = Some(sol.door.sees_from(body));
        std::mem::swap(&mut s.tape.toks, &mut text.toks);
        std::mem::swap(&mut s.params, &mut text.params);
        std::mem::swap(&mut s.tape.expansions, &mut text.expansions);
        std::mem::swap(&mut s.tape.scopes, &mut text.scopes);
        s.tape.index(0);
        s.scopes.push((item.scope, 0));
        let own = s.tape.toks.len() as u32 - 1;
        let mut check = Check {
            body,
            sol,
            s,
            facts,
            at: 0,
            src: 0,
            told_at: 0,
            value_at: 0,
            own,
            over_base: Fact::None,
            own_scope: None,
            in_args: false,
            from_temporary: false,
            copied: None,
            in_unsafe: item.is_unsafe,
            lent: None,
            spared: None,
            owns: false,
            no_struct: false,
            pat_of: PatOf::Other,
        };
        check.grow_symbols();
        check
    }

    pub fn run(mut self) -> Option<Verdict<'static>> {
        self.whole();
        self.finish()
    }

    fn whole(&mut self) {
        let item = self.sol.door.body(self.body);
        // Types of the item itself speak of its own parameters, but its associated types may be known here.
        let ret = self.sol.normal(item.ret.erased);
        let ret = self.sol.open_opaques(ret);
        let given = self.sol.ty.a.hidden.len();
        for alias in &item.aliases {
            self.sol.open_opaques(*alias);
        }
        self.sol.s.aliases = given..self.sol.ty.a.hidden.len();
        self.s.f.ret = Some(ret);
        let mut whole = None;
        if item.owner == Owner::Fn {
            self.s.f.code.params = item.params.len() as u32;
            self.open_scope();
            let first_name = self.names_len() as usize;
            let mut taken = Vec::new();
            // The names of an `async` fn's parameters belong to the block that is all of it.
            let of_block = item.coroutine.is_some();
            let params = std::mem::take(&mut self.s.params);
            let mut ends = (0..params.len()).filter(|at| params.kind(*at) == Kind::End);
            let mut begins = 0;
            for param in &item.params {
                let ty = self.sol.normal(param.ty.erased);
                let end = ends.next().expect("one for each parameter");
                let pattern = std::mem::replace(&mut begins, end + 1)..end;
                // `self` in any of its forms, a name, or `mut` and a name.
                let is_mut = params.kind(pattern.start) == Kind::Mut;
                let last = pattern.clone().last().map(|at| params.tok(at));
                let is_one = pattern.len() == 1 + usize::from(is_mut);
                let name = last.filter(|name| match name.kind {
                    Kind::SelfValue => true,
                    Kind::Ident => is_one && !self.names_item(*name),
                    _ => false,
                });
                let local = self.new_local(ty, name.map(|t| t.sym));
                if let Some(name) = name {
                    let of = &mut self.s.out.locals[local.index()];
                    (of.mutable, of.at) = (is_mut, name.at)
                }
                if let Some(name) = name {
                    self.fact_bind(name, ty)
                }
                taken.push((local, ty, name, pattern));
            }
            for (local, ty, name, pattern) in taken.iter().cloned() {
                self.begin_life(local, None);
                if self.sol.drops(ty) != crate::solve::Tri::No {
                    self.schedule(local, true, None)
                }
                match name {
                    _ if of_block => {}
                    Some(name) => self.declare(name, local),
                    None => self.param_pattern(&params, pattern, local, ty),
                }
            }
            if let Some((kind, ty)) = item.coroutine {
                let ty = self.sol.normal(ty.erased);
                let ty = self.sol.open_opaques(ty);
                self.flush();
                let ways = match kind {
                    CoroutineKind::Async => self.async_block(ty),
                    _ => self.gen_block(kind, ty),
                };
                let all = self.reserve_coroutine(0, &ways);
                self.begin_coroutine(all.0, 0, Takes::AsUsed, ways);
                for (outer, ty, name, pattern) in taken {
                    let (mutable, at) = {
                        let outer = &self.s.out.locals[outer.index()];
                        (outer.mutable, outer.at)
                    };
                    let local = self.new_local(ty, name.map(|name| name.sym));
                    let own = &mut self.s.out.locals[local.index()];
                    (own.mutable, own.at) = (mutable, at);
                    self.take_param(outer, local);
                    match name {
                        Some(name) => self.declare(name, local),
                        None => self.param_pattern(&params, pattern, local, ty),
                    }
                }
                whole = Some(all);
            }
            let names = &self.s.names[first_name..];
            let twice = names.iter().enumerate().find(|(n, name)| {
                names[..*n]
                    .iter()
                    .any(|before| (before.sym, before.mark) == (name.sym, name.mark))
            });
            if let Some((_, name)) = twice {
                self.error_at(Wrong::NameTwiceInPattern, name.at)
            }
            self.s.params = params;
        }
        self.flush();
        if self.s.f.marks.is_empty() {
            self.open_scope()
        }
        self.at = 0;
        match whole {
            Some((all, made)) => self.async_value(all, made, ret),
            None => self.body_value(ret),
        }
        self.s.f.marks.pop();
        // What is scheduled is dropped by the `Return`.
        while let Some(last) = self.s.f.sched.pop() {
            let path = self.s.path[last.local.index()].expect("it is scheduled");
            self.s.f.events.push(What::Leave(path));
        }
        self.s.has = self.s.f.has;
        let next = self.s.new_fn(ClosureId(0));
        let mut body = std::mem::replace(&mut self.s.f, next);
        body.code.signature.push(ret);
        self.s.done[0] = Some(body);
    }

    /// The same for an `async` fn, which only makes a future of it: `all`, whose parameters are read.
    fn async_value(&mut self, all: ClosureId, made: Val, ret: Ty) {
        let returns = self.s.f.ret.expect("it was begun");
        let want = self.hint(returns);
        let val = self.tree_expr(Cx::want(want));
        if !self.at_end_of_value() {
            self.no_rust(self.at)
        }
        self.end_closure(all, val);
        let val = self.fit(made, ret, false);
        let op = self.use_val(val);
        self.ret(op);
    }

    /// Reads the whole value of a function, and returns it.
    pub fn body_value(&mut self, ret: Ty) {
        self.open_scope();
        // What `&` in the value of a constant or static refers to lives as long as that, for ever.
        let is_constant = self.s.f.id == ClosureId(0) && self.sol.door.body(self.body).owner == Owner::Const;
        self.s.f.forever = is_constant.then(|| self.scope());
        let val = self.tree_expr(Cx { extend: self.s.f.forever, ..Cx::want(Want::Is(ret)) });
        if !self.at_end_of_value() {
            self.no_rust(self.at)
        }
        let val = self.fit(val, ret, false);
        let op = self.use_val(val);
        // The scope of temporaries ends with the function.
        self.ret(op);
        self.close_scope();
    }

    /// A pattern of a parameter, whose tokens are not those of the body.
    fn param_pattern(&mut self, params: &Toks, of: Range<usize>, local: LocalId, ty: Ty) {
        let size = self.s.tape.len();
        let from = self.s.tape.toks.len() as u32;
        self.s.tape.toks.extend_from(params, of);
        self.s.tape.index(from as usize);
        self.grow_symbols();
        let back = std::mem::replace(&mut self.at, from);
        let pat = self.read_pattern();
        let val = self.val(ty, Is::Place(Pl::of(local)));
        self.bind_sure(pat, val, PatOf::Other);
        self.at = back;
        self.s.tape.truncate(size);
    }
    /// Makes room in `latest` for the names of all tokens that are indexed.
    fn grow_symbols(&mut self) {
        if self.s.latest.len() > self.s.tape.last_name {
            return;
        }
        let more = (self.s.tape.last_name + 1).next_power_of_two();
        if self.s.names.is_empty() {
            // All in it is 0. As a new list, only pages with names that occur are touched.
            self.s.latest = vec![0; more]
        } else {
            self.s.latest.resize(more, 0)
        }
    }

    // The cursor.

    #[inline]
    pub fn peek(&self) -> Kind {
        self.s.tape.kind(self.at)
    }
    pub fn peek_at(&self, ahead: u32) -> Kind {
        self.s.tape.kind(self.at + ahead)
    }
    pub fn tok(&self) -> Tok {
        self.s.tape.tok(self.at)
    }
    /// The spelling of the next token.
    pub fn text_here(&self) -> &'w str {
        self.sol.door.text(self.s.tape.sym(self.at))
    }
    #[inline]
    pub fn next(&mut self) {
        // Nothing is behind the end: a text that breaks off stays there.
        if self.at as usize + 1 < self.s.tape.toks.len() {
            self.at += 1
        }
        if self.at < self.own {
            self.src = self.at
        }
    }
    pub fn jump(&mut self, to: u32) {
        self.at = to;
        if to < self.own {
            self.src = to
        }
    }
    pub fn eat(&mut self, kind: Kind) -> bool {
        let is = self.peek() == kind;
        if is {
            self.next()
        }
        is
    }
    pub fn expect(&mut self, kind: Kind) {
        if !self.eat(kind) {
            self.no_rust(self.at)
        }
    }

    /// The text can't go on with this token: a mistake, or something that the reader does not know.
    pub fn no_rust(&mut self, tok: u32) {
        match self.unknown_construct(tok) {
            Some(missing) => self.error(missing, tok),
            None => self.error(Wrong::Syntax, tok),
        }
    }
    fn unknown_construct(&self, tok: u32) -> Option<Missing> {
        let word_at = |at: u32| match self.s.tape.tok(at) {
            Tok { kind: Kind::Ident | Kind::Reserved, sym, .. } => self.sol.door.text(sym),
            _ => "",
        };
        let before = self.s.tape.kind(tok.saturating_sub(1));
        let word = word_at(tok.saturating_sub(1));
        let after = self.s.tape.kind(tok + 1);
        let closure = matches!(after, Kind::Or | Kind::OrOr | Kind::Move);
        Some(match self.s.tape.kind(tok) {
            Kind::Const => Missing::ConstClosure,
            Kind::Static if closure => Missing::StaticClosure,
            Kind::Use if closure => Missing::UseClosure,
            Kind::For if after == Kind::Lt => Missing::ClosureBinder,
            Kind::Async => Missing::AsyncClosure,
            Kind::Await if before == Kind::For => Missing::ForAwait,
            Kind::Match if before == Kind::Dot => Missing::PostfixMatch,
            Kind::OpenParen if before == Kind::Move => Missing::MoveExpression,
            Kind::Pound => Missing::AttributeInBody,
            Kind::Not if before == Kind::Ident => Missing::Macro,
            Kind::Lt if before == Kind::Unsafe => Missing::UnsafeBinder,
            Kind::Impl => Missing::ImplInBody,
            Kind::Dyn => Missing::DynAsName,
            _ if word_at(tok) == "yeet" || word == "yeet" => Missing::Yeet,
            _ => match word {
                "try" | "bikeshed" => Missing::TryBlock,
                "become" => Missing::Become,
                "reuse" => Missing::Delegation,
                "pin" => Missing::Pinned,
                _ => return None,
            },
        })
    }

    /// The error is at the text of this token; within a macro, where its text is.
    pub fn error(&mut self, problem: impl Into<Problem>, tok: u32) {
        let at = self.place_of(tok);
        self.error_at(problem, at);
    }
    pub fn place_of(&self, tok: u32) -> u32 {
        self.s.tape.place(tok)
    }
    pub fn error_at(&mut self, problem: impl Into<Problem>, at: u32) {
        let problem = problem.into();
        // After another error, a type that nothing tells is no news.
        if matches!(problem, Problem::Wrong(Wrong::TypeNotKnown | Wrong::ImplNotKnown | Wrong::AssocNotKnown))
            && (!self.s.errors.is_empty() || !self.sol.s.errors.is_empty())
        {
            return;
        }
        if !self.s.errors.contains(&(problem, at)) {
            self.s.errors.push((problem, at))
        }
    }

    // Names.

    pub fn declare(&mut self, tok: Tok, local: LocalId) {
        if self.s.latest.len() <= tok.sym.index() {
            self.s.latest.resize(tok.sym.index() + 1, 0)
        }
        let before = std::mem::replace(&mut self.s.latest[tok.sym.index()], self.s.names.len() as u32 + 1);
        self.s
            .names
            .push(Name { sym: tok.sym, mark: tok.mark, local, at: self.src, before });
    }
    pub fn names_len(&self) -> u32 {
        self.s.names.len() as u32
    }
    pub fn forget_names(&mut self, len: u32) {
        while self.s.names.len() as u32 > len {
            let name = self.s.names.pop().expect("longer");
            self.s.latest[name.sym.index()] = name.before;
        }
    }
    /// The variable that a name means.
    pub fn local_named(&mut self, tok: Tok) -> Option<LocalId> {
        let latest = self.s.latest.get(tok.sym.index()).copied().unwrap_or(0);
        let numbers = std::iter::successors(Some(latest), |number| self.name(*number).map(|name| name.before));
        let names = numbers.map_while(|number| Some((number, self.name(number)?)));
        let (number, local) = self.s.tape.seen_from(tok.mark).find_map(|(mark, before)| {
            let (number, name) = names.clone().find(|(_, name)| name.mark == mark && name.at < before)?;
            Some((number, name.local))
        })?;
        (!self.is_hidden(number, tok)).then_some(local)
    }
    /// `let f = ..; { fn f() {} f() }`: an item in a block hides the variable around that, wherever it stands there.
    /// `number`: that of the variable among the names.
    fn is_hidden(&mut self, number: u32, tok: Tok) -> bool {
        for inner in (1..self.s.scopes.len()).rev() {
            let (scope, names) = self.s.scopes[inner];
            if names < number {
                return false;
            }
            let around = self.s.scopes[inner - 1].0;
            let here = self.sol.door.name(scope, Space::Values, tok.sym);
            if here.is_some() && here != self.sol.door.name(around, Space::Values, tok.sym) {
                return true;
            }
        }
        false
    }
    fn name(&self, number: u32) -> Option<&Name> {
        Some(&self.s.names[(number as usize).checked_sub(1)?])
    }
    pub fn scope_id(&self) -> ScopeId {
        self.s.scopes.last().expect("the body has one").0
    }
    pub fn item_named(&mut self, space: Space, name: Tok) -> Option<Def> {
        let of_macro = self.s.tape.scope_of(name.mark);
        of_macro
            .and_then(|scope| self.sol.door.name(scope, space, name.sym))
            .or_else(|| self.sol.door.name(self.scope_id(), space, name.sym))
    }
    /// In a pattern, does this name mean an item?
    pub fn names_item(&mut self, name: Tok) -> bool {
        self.item_named(Space::Values, name).is_some_and(|def| self.is_unit_def(def))
    }

    /// The same, or a constructor with fields, which no variable may be called.
    pub fn names_ctor(&mut self, name: Tok) -> bool {
        let named = self.item_named(Space::Values, name);
        matches!(named, Some(Def::Const(_) | Def::Variant(..) | Def::Adt(_) | Def::ConstParam(_)))
    }

    /// A variable as a value.
    pub fn local_val(&mut self, local: LocalId) -> Val {
        self.s.lints.reads(local);
        if let Some((_, val)) = self.s.alias.iter().find(|(l, _)| *l == local) {
            let val = *val;
            return Val { first: self.at, last: self.at, ..val };
        }
        if self.s.out.locals[local.index()].owner != self.s.f.id && !self.s.f.mentions.contains(&local) {
            self.s.f.mentions.push(local)
        }
        self.val(self.s.out.locals[local.index()].ty, Is::Place(Pl::of(local)))
    }

    // Macros.

    /// `format_args!(..)` and `offset_of!(..)`, which are all that is left when macros are expanded. The cursor is at
    /// the name. `extend`: how long what the arguments refer to has to live, if longer than the statement.
    pub fn builtin_macro(&mut self, start: u32, extend: Option<ScopeNo>) -> Val {
        while self.peek() != Kind::Not && self.peek() != Kind::End {
            self.next()
        }
        let name = self.s.tape.tok(self.at - 1);
        self.next();
        let open = self.at;
        let close = self.s.tape.close(open);
        self.next();
        if self.sol.door.text(name.sym) == "offset_of" {
            let val = self.offset_of(close);
            self.jump(close + 1);
            return val;
        }
        if self.sol.door.text(name.sym) != "format_args" {
            self.error(Missing::Macro, start);
            self.jump(close + 1);
            return self.error_val();
        }
        let text = match self.sol.door.literal(self.s.tape.sym(self.at)).as_deref() {
            Some(Literal::Str(text)) if self.peek() == Kind::Str => text.clone(),
            _ => "".into(),
        };
        let sym = self.s.tape.sym(self.at);
        self.next();
        let (mut vals, mut refs) = (Vec::new(), Vec::new());
        self.inside(|this| {
            while this.eat(Kind::Comma) && this.at < close {
                let val = this.tree_expr(Cx { extend, hold: extend, ..Cx::NONE });
                let by_ref = this.borrow(val, Borrow::Shared, extend);
                vals.push(val.ty);
                refs.push(by_ref.ty);
                this.hold(by_ref);
            }
        });
        self.jump(close + 1);
        let size = self.sol.ty.int(crate::types::IntTy::Usize);
        for shows in shows(&text, self.sol.lang) {
            let (Shows::By(n, _) | Shows::Count(n)) = shows;
            let Some(&ty) = vals.get(n) else { continue };
            match shows {
                Shows::By(_, of) => {
                    let args = self.sol.ty.make_list(&[ty]);
                    self.need_trait(of, args, None);
                }
                Shows::Count(_) if self.sol.ty.unify(ty, size) => {}
                Shows::Count(_) => self.error_at(Wrong::Mismatch, start),
            }
        }
        let list = self.unwait_list(vals.len());
        let (list, count, room) = if self.s.f.resting.is_some() && !vals.is_empty() {
            let list = self.with_room(list, &refs, shows(&text, self.sol.lang).len(), extend);
            (list, vals.len() + 1, FormatRoom::Given)
        } else {
            (list, vals.len(), FormatRoom::Own)
        };
        let lives = self.sol.adt(self.sol.lang.arguments).generics.kinds.len();
        let ty = self
            .sol
            .ty
            .mk(TermKind::Adt(self.sol.lang.arguments), &vec![self.sol.ty.plain.erased; lives]);
        let inst = self.emit_format(ty, list, count, sym, room);
        self.value(ty, inst)
    }
    /// The operands of a `format_args!` in a coroutine, and behind them the address of a temporary for what the
    /// `Arguments` refer to: so many `Argument`s, and the references that these show. It may be there over an `await`,
    /// so it has to be a variable like others.
    fn with_room(&mut self, list: ListAt, refs: &[Ty], shown: usize, extend: Option<ScopeNo>) -> ListAt {
        let mut ops = self.s.out.lists[list.0 as usize..][..refs.len()].to_vec();
        let argument = self.lang_type(self.sol.lang.argument, &[]);
        let arguments = self.sol.ty.make_array(argument, shown as u64);
        let refs = self.sol.ty.make_tuple(refs);
        let ty = self.sol.ty.make_tuple(&[arguments, refs]);
        let local = self.new_local(ty, None);
        let hold = extend.or_else(|| self.temps_of(self.scope()));
        self.begin_life(local, hold);
        let place = self.val(ty, Is::Place(Pl::of(local)));
        let room = self.borrow(place, Borrow::Mut, None);
        ops.push(self.use_val(room));
        self.list(&ops)
    }
    /// The place of the next token in the text. Obligations and variables keep it, as tokens of macros go.
    pub fn here(&self) -> u32 {
        self.place_of(self.at)
    }
    /// Registers what came up while a type was made.
    pub fn flush(&mut self) {
        let here = self.here();
        self.sol.flush(here);
        self.sol.ty.tok = here;
    }

    // Types.

    /// Reads a type.
    pub fn read_ty(&mut self) -> Ty {
        self.with_types(|p| p.ty())
    }
    /// The type once more, as it is written: see `TyParser::written`. It begins at `start` and has just been read.
    pub fn as_written<T>(
        &mut self,
        start: u32,
        read: impl FnOnce(&mut TyParser<'_, 'w, W>) -> Result<T, Problem>,
    ) -> Option<T> {
        let scope = self.scope_id();
        let holes = self.s.holes_of_type.clone();
        read(&mut TyParser::new(self.sol, scope, &self.s.tape, start).written(holes)).ok()
    }
    /// The same for a borrow checker: if one wants to know.
    pub fn told_type(&mut self, start: u32) -> Option<Ty> {
        self.tells_here().then(|| self.as_written(start, |p| p.ty())).flatten()
    }
    pub fn with_types<T: TyLike>(&mut self, read: impl FnOnce(&mut TyParser<'_, 'w, W>) -> Result<T, Problem>) -> T {
        self.with_types_to(None, read)
    }
    /// `end`: where to go on if there is something wrong; else behind the type, as far as brackets and names tell.
    pub fn with_types_to<T: TyLike>(
        &mut self,
        end: Option<u32>,
        read: impl FnOnce(&mut TyParser<'_, 'w, W>) -> Result<T, Problem>,
    ) -> T {
        let start = self.at;
        let scope = self.scope_id();
        let mut parser = TyParser::new(self.sol, scope, &self.s.tape, start);
        let result = read(&mut parser);
        let at = parser.at as u32;
        match result {
            Ok(value) => {
                self.s.holes_of_type = parser.holes;
                self.flush();
                let mut written = Vec::new();
                value.each(&mut |ty| written.push(ty));
                for ty in written {
                    self.sol.must_make_sense(ty, self.s.tape.place(start))
                }
                self.jump(at);
                value
            }
            Err(problem) => {
                self.sol.s.fresh.clear();
                let tok = at.min(self.s.tape.toks.len() as u32 - 1).max(start);
                match self.unknown_construct(tok) {
                    Some(missing) if matches!(problem, Problem::Wrong(_)) => self.error(missing, tok),
                    _ => self.error(problem, tok),
                }
                let end = end.unwrap_or_else(|| self.s.tape.type_end(start));
                self.jump(end.max(at));
                T::wrong(self.sol)
            }
        }
    }

    // Facts.

    pub fn span(&self, val: &Val) -> Span {
        Span { first: self.s.tape.tok(val.first), last: self.s.tape.tok(val.last) }
    }
    /// Notes an expression, from token `first` to the one before the cursor.
    pub fn done(&mut self, val: Val, first: u32) -> Val {
        self.done_to(val, first, self.at - 1)
    }
    pub fn done_to(&mut self, val: Val, first: u32, last: u32) -> Val {
        let mut val = Val { first, last, fact: None, ..val };
        self.s.f.parts_diverge = self.s.f.diverges;
        if self.sol.ty.shallow(val.ty) == self.sol.ty.plain.never {
            self.s.f.diverges = true;
            // A constant of this type has no value: to need it is an error, so nobody gets behind it.
            if self.s.f.live
                && let Is::Op(op) = val.is
                && matches!(op.view(), View::Const(_))
            {
                self.emit_unreachable();
                self.s.f.live = false
            }
        }
        if self.facts.is_some() {
            let span = self.span(&val);
            let ty = val.ty;
            if let Some(facts) = &mut self.facts {
                facts.exprs.push((span, ty, Vec::new()));
                val.fact = Some(ExprFact::new(facts.exprs.len() - 1));
            }
        }
        val
    }
    /// The text of an expression grows by the brackets around it.
    pub fn wider(&mut self, mut val: Val, first: u32, last: u32) -> Val {
        let before = self.span(&val);
        (val.first, val.last) = (first, last);
        let span = self.span(&val);
        if let Some(facts) = &mut self.facts
            && let Some(fact) = val.fact
        {
            facts.exprs[fact.index()].0 = span
        }
        // The call that it is, too.
        if let Some(facts) = &mut self.facts
            && let Some(call) = facts.calls.iter_mut().rev().find(|call| call.0 == before)
        {
            call.0 = span
        }
        if let Some(facts) = &mut self.facts
            && let Some(closure) = facts.closures.iter_mut().rev().find(|closure| closure.0 == before)
        {
            closure.0 = span
        }
        val
    }
    pub fn fact_bind(&mut self, tok: Tok, ty: Ty) {
        if let Some(facts) = &mut self.facts {
            facts.binds.push((tok, ty))
        }
    }
    /// Notes what a call goes to. The span is filled in when the call is read.
    pub fn fact_call(&mut self, id: FnId, args: Tys, first: u32, last: u32) -> Option<CallFact> {
        if self.facts.is_none() {
            return None;
        }
        let span = Span { first: self.s.tape.tok(first), last: self.s.tape.tok(last) };
        let args = self.sol.ty.list(args).to_vec();
        let Some(facts) = &mut self.facts else { return None };
        facts.calls.push((span, id, args));
        Some(CallFact::new(facts.calls.len() - 1))
    }
}

/// What a format string does with its arguments, in order: shows one by a trait, or takes one as a width or precision.
enum Shows {
    By(usize, TraitId),
    Count(usize),
}
/// All arguments stand in `text` as numbers.
fn shows(text: &str, lang: &Lang) -> Vec<Shows> {
    let mut out = Vec::new();
    let mut places = 0;
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix('{') {
            rest = after;
            continue;
        }
        // A `}` may be what a place is filled up with.
        let first = rest.find([':', '}']).unwrap_or(rest.len());
        let (number, how) = rest.split_at(first);
        let how = how.strip_prefix(':').unwrap_or(how);
        let is_align = |c: Option<char>| matches!(c, Some('<' | '^' | '>'));
        let mut chars = how.chars();
        let fill = chars.next().map_or(0, char::len_utf8);
        let how = if is_align(chars.next()) { &how[fill + 1..] } else { how };
        let Some(end) = how.find('}') else { break };
        rest = &how[end + 1..];
        let mut how = &how[..end];
        for part in how.split_inclusive('$').filter_map(|part| part.strip_suffix('$')) {
            let digits = part.trim_end_matches(|c: char| c.is_ascii_digit()).len();
            out.extend(part[digits..].parse().ok().map(Shows::Count));
        }
        how = how.trim_start_matches(|c: char| !c.is_ascii_alphabetic());
        let of = match how {
            "x" => lang.lower_hex,
            "X" => lang.upper_hex,
            "o" => lang.octal,
            "b" => lang.binary,
            "p" => lang.pointer,
            "e" => lang.lower_exp,
            "E" => lang.upper_exp,
            _ if text[..text.len() - rest.len()].ends_with("?}") => lang.debug,
            _ => lang.display,
        };
        out.push(Shows::By(number.parse().unwrap_or(places), of));
        places += 1;
    }
    out
}

/// What there is instead of something that could not be read.
pub trait TyLike {
    fn wrong<W: Door>(sol: &mut Solver<'_, W>) -> Self;
    /// The types that are written there.
    fn each(&self, f: &mut dyn FnMut(Ty));
}
impl TyLike for Ty {
    fn wrong<W: Door>(sol: &mut Solver<'_, W>) -> Ty {
        sol.ty.error()
    }
    fn each(&self, f: &mut dyn FnMut(Ty)) {
        f(*self)
    }
}
impl TyLike for Option<Ty> {
    fn wrong<W: Door>(sol: &mut Solver<'_, W>) -> Self {
        Some(sol.ty.error())
    }
    fn each(&self, f: &mut dyn FnMut(Ty)) {
        self.iter().for_each(|ty| f(*ty))
    }
}
impl TyLike for (Ty, Option<(TraitId, Vec<Ty>)>) {
    fn wrong<W: Door>(sol: &mut Solver<'_, W>) -> Self {
        (sol.ty.error(), None)
    }
    fn each(&self, f: &mut dyn FnMut(Ty)) {
        f(self.0);
        self.1.iter().flat_map(|(_, args)| args).for_each(|ty| f(*ty))
    }
}
impl TyLike for Vec<Ty> {
    fn wrong<W: Door>(_: &mut Solver<'_, W>) -> Vec<Ty> {
        Vec::new()
    }
    fn each(&self, f: &mut dyn FnMut(Ty)) {
        self.iter().for_each(|ty| f(*ty))
    }
}
impl TyLike for (TraitId, Vec<Ty>, Vec<(AssocId, Vec<Ty>, Ty)>) {
    fn wrong<W: Door>(sol: &mut Solver<'_, W>) -> Self {
        (TraitId(0), vec![sol.ty.error()], Vec::new())
    }
    fn each(&self, f: &mut dyn FnMut(Ty)) {
        self.1.iter().for_each(|ty| f(*ty))
    }
}
