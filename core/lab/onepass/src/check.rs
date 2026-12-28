//! One body while it is checked.

use crate::emit::*;
use crate::index::Tape;
use crate::infer::Prepared;
use crate::pat::PatNode;
use crate::infer::TypeState;
use crate::solve::{SolveState, Solver};
use common::code::*;
use common::facts::{Facts, Span};
use common::token::{Kind, Mark, Symbol, Tok};
use common::types::{AssocId, MakeTy, Ty, TyKind, Tys};
use common::ty_parse::TyParser;
use common::world::*;

/// What the surroundings know of an expression's type. rustc: `Expectation`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Want { None, Is(Ty), Cast(Ty), Unsized(Ty) }

/// What was written with a choice open (remedy C).
pub enum Late {
    /// Instruction `Use` that moves, if the type is not `Copy`.
    Copy { f: u32, inst: u32, ty: Ty },
    Cast { f: u32, inst: u32, val: Val, to: Ty, tok: u32 },
    /// A call that is built in if both are numbers. For a comparison, the two borrows.
    Bin { f: u32, call: u32, op: BinOp, lhs: Ty, rhs: Ty, borrows: Option<(u32, u32)>, callee: u32, fact: u32, sides: [Fact; 2] },
    /// The same for `op=`: built in, the right side runs first, and the instruction behind the call stores.
    Assign { f: u32, borrow: u32, call: u32, op: BinOp, lhs: Ty, rhs: Ty, place: PlaceId, callee: u32, fact: u32, side: Fact, order: Option<((u32, u32), (u32, u32), (u32, u32), Option<DropId>)> },
    /// A call of a closure whose kind is not known.
    Call { f: u32, borrow: u32, callee: u32, ty: Ty, fact: u32, expr: Fact },
}

/// One pair of a name and what it stands for.
struct Name { sym: Symbol, mark: Mark, local: LocalId, before: u32 }

/// A function that is written; what is still needed of it at the end.

/// A `match` or pattern whose arms are looked at when its types are known.
pub struct Exhaust { pub pats: Vec<u32>, pub ty: Ty, pub tok: u32, pub code: u16 }

/// All that is noted of one body. It stays with the worker, which lends it to one body after the other; `clear` empties
/// it, so that nothing of one can be seen by the next.
#[derive(Default)]
pub struct BodyState {
    pub tape: Tape,
    /// By symbol: the place of its last name in `names`, plus one.
    latest: Vec<u32>,
    names: Vec<Name>,
    /// Scopes of blocks that have items, with the number of names when each began.
    pub scopes: Vec<(ScopeId, u32)>,
    pub out: Code,
    /// By local: its path, if it is dropped; and whether it is the place of a join.
    pub path: Vec<u32>,
    pub loose: Vec<bool>,
    pub paths: Vec<Path>,
    pub f: FnCx,
    pub outer: Vec<FnCx>,
    pub done: Vec<Option<FnCx>>,
    /// Emptied, for the next functions: their lists keep their memory.
    spare: Vec<FnCx>,
    /// Closures in the order in which they end.
    pub ended: Vec<u32>,
    pub overs: Vec<Over>,
    pub late: Vec<Late>,
    /// Values that are repeated and must be `Copy`, with the token.
    pub repeats: Vec<(Ty, u32)>,
    pub pats: Vec<PatNode>,
    pub pat_lists: Vec<u32>,
    pub exhaust: Vec<Exhaust>,
    /// During a guard: what a name of the pattern stands for.
    pub alias: Vec<(LocalId, Val)>,
    /// Code, and the place in the text.
    pub errors: Vec<(u16, u32)>,
    /// Errors that rustc finds only when integers have fallen back.
    pub bad_casts: Vec<(u16, u32)>,
    /// Expressions whose type was said to be wrong.
    pub mismatches: Vec<(u32, u32)>,
    /// Of closures whose parameters are read: what is expected of them.
    pub expected: Vec<(Option<Tys>, Option<Ty>)>,
    /// How many names there were when each closure began.
    pub closure_names: Vec<u32>,
    pub nodes: crate::tree::Nodes,
}

impl BodyState {
    pub fn clear(&mut self) {
        // All fields by name: a new one cannot be forgotten.
        let BodyState {
            tape, latest, names, scopes, out, path, loose, paths, f, outer, done, spare, ended, overs, late, repeats, pats, pat_lists, exhaust, alias, errors, bad_casts, mismatches,
            expected, closure_names, nodes,
        } = self;
        for name in names.drain(..) { latest[name.sym.index()] = 0 }
        tape.clear();
        scopes.clear();
        clear_code(out);
        path.clear();
        loose.clear();
        paths.clear();
        spare.extend(outer.drain(..).chain(done.drain(..).flatten()).map(FnCx::emptied));
        f.clear();
        f.live = true;
        done.push(None);
        ended.clear();
        overs.clear();
        late.clear();
        repeats.clear();
        pats.clear();
        pat_lists.clear();
        exhaust.clear();
        alias.clear();
        errors.clear();
        bad_casts.clear();
        mismatches.clear();
        expected.clear();
        closure_names.clear();
        nodes.clear();
    }
}

impl BodyState {
    pub fn new_fn(&mut self, id: u32) -> FnCx { FnCx { id, live: true, ..self.spare.pop().unwrap_or_default() } }
    pub fn give_back(&mut self, f: FnCx) { self.spare.push(f.emptied()) }
}

fn clear_code(code: &mut Code) {
    let Code { fns, locals, places, projs, consts, callees, joins, lists, cases, types } = code;
    fns.clear();
    locals.clear();
    places.clear();
    projs.clear();
    consts.clear();
    callees.clear();
    joins.clear();
    lists.clear();
    cases.clear();
    types.kinds.clear();
    types.lists.clear();
}

/// What a worker keeps.
#[derive(Default)]
pub struct Kept { types: TypeState, solve: SolveState, body: BodyState }

pub struct Check<'w, 's> {
    pub world: &'w World,
    pub body: BodyId,
    pub sol: Solver<'w, 's>,
    pub s: &'s mut BodyState,
    pub facts: Option<&'s mut Facts>,
    /// The next token.
    pub at: u32,
    /// The token of the body that instructions come from now.
    pub src: u32,
    /// So many tokens are the body's own.
    own: u32,
    /// For the next of `overs`: the fact of what it borrows.
    pub over_base: Fact,
    /// Where temporaries live that `&` makes in the arguments of a constructor.
    pub extending: u32,
    /// Where an expression begins that is all of its scope: a token in build (a), a node in (b).
    pub own_at: u32,
    /// What waits next is an operand of such an expression.
    pub owns: bool,
    /// No struct literal may begin here, as in the condition of an `if`.
    pub no_struct: bool,
    /// The type arguments of the body itself: its parameters.
    pub own_args: Tys,
    marks: u32,
    pub jumps: u32,
    pub skipped: u32,
    /// Build (b): a tree for each statement.
    pub tree: bool,
}

impl<'w, 's> Check<'w, 's> {
    pub fn new(world: &'w World, prepared: &'w Prepared, kept: &'s mut Kept, body: BodyId, facts: Option<&'s mut Facts>, tree: bool) -> Self {
        let Kept { types, solve, body: s } = kept;
        types.clear();
        solve.clear();
        s.clear();
        let item = world.body(body);
        s.tape.load(world.toks(&item.toks));
        s.scopes.push((item.scope, 0));
        let own = s.tape.toks.len() as u32 - 1;
        let mut sol = Solver::new(world, prepared, types, solve);
        sol.ask(Question::Bounds(item.scope));
        sol.bounds = world.bounds(item.scope);
        let own_args = sol.ty.make_list(&[]);
        let mut check = Check { world, body, sol, s, facts, at: 0, src: 0, own, over_base: Fact::None, extending: NONE, own_at: NONE, owns: false, no_struct: false, own_args, marks: 0, jumps: 0, skipped: 0, tree };
        check.grow_symbols(0);
        check
    }

    pub fn run(mut self) -> (Checked, Counts) {
        self.whole();
        self.finish()
    }

    fn whole(&mut self) {
        let item = self.world.body(self.body);
        let ret = match item.owner {
            Owner::Const(id) => {
                let ty = self.sol.const_(id).ty;
                self.sol.inst(ty, self.own_args)
            }
            Owner::Fn(id) => {
                let func = self.sol.func(id);
                self.take_params(func);
                let ret = self.sol.inst(func.ret, self.own_args);
                self.s.f.code.params = func.params.len() as u32;
                self.open_scope();
                let mut taken = Vec::new();
                for param in &func.params {
                    let ty = self.sol.inst(param.ty, self.own_args);
                    let toks = self.world.toks(&param.pattern);
                    let name = match toks {
                        [name] | [_, name] if matches!(name.kind, Kind::SelfValue | Kind::Ident) && (toks.len() == 1 || toks[0].kind == Kind::Mut) && !self.names_item(name.sym) => Some(*name),
                        _ => None,
                    };
                    let local = self.new_local(ty, name.map(|t| t.sym));
                    // `&self` is no pattern, but `self` is one.
                    let by_ref = param.pattern.start > 0 && matches!(self.world.toks(&(param.pattern.start - 1..param.pattern.start))[0].kind, Kind::And | Kind::Mut | Kind::Lifetime);
                    if let Some(name) = name && !(name.kind == Kind::SelfValue && by_ref) { self.fact_bind(name, ty) }
                    taken.push((local, ty, name, toks));
                }
                for (local, ty, name, toks) in taken {
                    if self.sol.drops(ty) != crate::solve::Tri::No { self.schedule(local, true, NONE) }
                    match name {
                        Some(name) => self.declare(name, local),
                        None => self.param_pattern(toks, local, ty),
                    }
                }
                ret
            }
        };
        self.flush();
        self.s.f.ret = Some(ret);
        if self.s.f.marks.is_empty() { self.open_scope() }
        self.at = 0;
        self.body_value(ret);
        self.s.f.marks.pop();
        // What is scheduled is dropped by the `Return`.
        while let Some(last) = self.s.f.sched.pop() {
            let event = Event { kind: EventKind::Leave, a: self.s.path[last.local.index()], b: last.node.0, seq: self.s.f.seq };
            self.s.f.events.push(event);
        }
        let next = self.s.new_fn(0);
        self.s.done[0] = Some(std::mem::replace(&mut self.s.f, next));
    }

    /// The body's own type parameters, as arguments of the types that it names.
    pub fn take_params(&mut self, func: &Func) {
        let params: Vec<Ty> = (0..func.generics.names.len()).map(|n| self.sol.ty.make(TyKind::Param(n as u32))).collect();
        self.own_args = self.sol.ty.make_list(&params);
    }

    /// Reads the whole value of a function, and returns it.
    pub fn body_value(&mut self, ret: Ty) {
        self.open_scope();
        let val = self.read_whole(Want::Is(ret));
        if !self.at_end_of_value() { self.error(0, self.at) }
        let val = self.fit(val, ret, false);
        let op = self.use_val(val);
        // The scope of temporaries ends with the function.
        self.ret(op);
        self.close_scope();
    }

    /// A pattern of a parameter, whose tokens are not those of the body.
    fn param_pattern(&mut self, toks: &[Tok], local: LocalId, ty: Ty) {
        let size = self.s.tape.len();
        let from = self.s.tape.toks.len() as u32;
        self.s.tape.toks.extend_from_slice(toks);
        self.grow_symbols(from as usize);
        self.s.tape.index(from as usize);
        let back = std::mem::replace(&mut self.at, from);
        let pat = self.read_pattern();
        let val = self.val(ty, Is::Place(Pl::of(local)));
        self.bind_sure(pat, val);
        self.at = back;
        self.s.tape.truncate(size);
    }
    fn grow_symbols(&mut self, from: usize) {
        if let Some(most) = self.s.tape.toks[from..].iter().map(|t| t.sym.index()).max() && self.s.latest.len() <= most { self.s.latest.resize(most + 1, 0) }
    }

    // The cursor.

    #[inline]
    pub fn peek(&self) -> Kind { self.s.tape.toks[self.at as usize].kind }
    pub fn peek_at(&self, ahead: u32) -> Kind { self.s.tape.kind(self.at + ahead) }
    pub fn tok(&self) -> Tok { self.s.tape.tok(self.at) }
    #[inline]
    pub fn next(&mut self) {
        self.at += 1;
        if self.at < self.own { self.src = self.at }
    }
    pub fn jump(&mut self, to: u32) {
        self.at = to;
        if to < self.own { self.src = to }
    }
    pub fn eat(&mut self, kind: Kind) -> bool {
        let is = self.peek() == kind;
        if is { self.next() }
        is
    }
    pub fn expect(&mut self, kind: Kind) {
        if !self.eat(kind) { self.error(0, self.at) }
    }
    pub fn is_own(&self, at: u32) -> bool { at < self.own }

    /// The error is at the text of this token; within a macro, where its text is.
    pub fn error(&mut self, code: u16, tok: u32) {
        let at = self.place_of(tok);
        self.error_at(code, at);
    }
    /// Where a token is in the text; of what a macro wrote itself, where the macro is called.
    pub fn place_of(&self, tok: u32) -> u32 {
        let tok = self.s.tape.tok(tok);
        if tok.mark == common::token::NO_MARK { tok.at } else { self.s.tape.tok(self.src).at }
    }
    pub fn error_at(&mut self, code: u16, at: u32) {
        // After another error, a type that nothing tells is no news.
        if matches!(code, 282 | 283 | 284 | 790) && (!self.s.errors.is_empty() || !self.sol.s.errors.is_empty()) { return }
        if !self.s.errors.contains(&(code, at)) { self.s.errors.push((code, at)) }
    }

    // Names.

    pub fn declare(&mut self, tok: Tok, local: LocalId) {
        if self.s.latest.len() <= tok.sym.index() { self.s.latest.resize(tok.sym.index() + 1, 0) }
        let before = std::mem::replace(&mut self.s.latest[tok.sym.index()], self.s.names.len() as u32 + 1);
        self.s.names.push(Name { sym: tok.sym, mark: tok.mark, local, before });
    }
    pub fn names_len(&self) -> u32 { self.s.names.len() as u32 }
    pub fn forget_names(&mut self, len: u32) {
        while self.s.names.len() as u32 > len {
            let name = self.s.names.pop().expect("longer");
            self.s.latest[name.sym.index()] = name.before;
        }
    }
    /// The variable that a name means, if no item of a block further in has that name.
    pub fn local_named(&mut self, tok: Tok) -> Option<LocalId> {
        let mut n = self.s.latest[tok.sym.index()];
        while n > 0 && self.s.names[n as usize - 1].mark != tok.mark { n = self.s.names[n as usize - 1].before }
        if n == 0 { return None }
        for i in (1..self.s.scopes.len()).rev() {
            let (scope, names) = self.s.scopes[i];
            if names < n { break }
            self.sol.ask(Question::Name(scope, Space::Values, tok.sym));
            if self.world.name_in(scope, Space::Values, tok.sym).is_some() { return None }
        }
        Some(self.s.names[n as usize - 1].local)
    }
    pub fn scope_id(&self) -> ScopeId { self.s.scopes.last().expect("the body has one").0 }
    pub fn item_named(&mut self, space: Space, sym: Symbol) -> Option<Def> {
        let scope = self.scope_id();
        self.sol.ask(Question::Name(scope, space, sym));
        self.world.name(scope, space, sym)
    }
    /// In a pattern, does this name mean an item?
    pub fn names_item(&mut self, sym: Symbol) -> bool { self.item_named(Space::Values, sym).is_some_and(|def| self.is_unit_def(def)) }

    /// The same, or a constructor with fields, which no variable may be called.
    pub fn names_ctor(&mut self, sym: Symbol) -> bool {
        matches!(self.item_named(Space::Values, sym), Some(Def::Const(_) | Def::Variant(..) | Def::Adt(_)))
    }

    /// A variable as a value.
    pub fn local_val(&mut self, local: LocalId) -> Val {
        if let Some((_, val)) = self.s.alias.iter().find(|(l, _)| *l == local) {
            let val = *val;
            return Val { first: self.at, last: self.at, ..val };
        }
        if self.s.out.locals[local.index()].owner.0 != self.s.f.id && !self.s.f.mentions.contains(&local) { self.s.f.mentions.push(local) }
        self.val(self.s.out.locals[local.index()].ty, Is::Place(Pl::of(local)))
    }

    // Macros.

    /// Writes what a macro call stands for behind the tokens. `at` is at the name; it goes behind the call.
    /// Gives where the cursor has to come back to, and the size of the tape before.
    pub fn enter_macro(&mut self) -> Option<(u32, (usize, usize))> {
        let name = self.tok();
        let open = self.at + 2;
        let close = self.s.tape.close(open);
        let Some(Def::Macro(id)) = self.item_named(Space::Macros, name.sym) else {
            self.error(0, self.at);
            self.jump(close + 1);
            return None;
        };
        self.sol.ask(Question::Macro(id));
        self.marks += 1;
        let size = self.s.tape.len();
        let mut out = Vec::new();
        let args = &self.s.tape.toks[open as usize + 1..close as usize];
        if self.world.macro_(id).expand(args, Mark(self.marks), &mut out).is_none() {
            self.error(0, self.at);
            self.jump(close + 1);
            return None;
        }
        self.s.tape.toks.append(&mut out);
        self.grow_symbols(size.0);
        self.s.tape.index(size.0);
        self.at = size.0 as u32;
        Some((close + 1, size))
    }
    pub fn leave_macro(&mut self, (back, size): (u32, (usize, usize))) {
        self.s.tape.truncate(size);
        self.jump(back);
    }
    /// The place of the next token in the text. Obligations and variables keep it, as tokens of macros go.
    pub fn here(&self) -> u32 { self.place_of(self.at) }
    /// Registers what came up while a type was made.
    pub fn flush(&mut self) {
        let here = self.here();
        self.sol.flush(here);
        self.sol.ty.s.tok = here;
    }

    // Types.

    /// Reads a type.
    pub fn read_ty(&mut self) -> Ty {
        self.with_types(|p| p.ty())
    }
    pub fn with_types<T: TyLike>(&mut self, read: impl FnOnce(&mut TyParser<'_, InBody<'_, 'w, 's>>) -> Result<T, String>) -> T {
        let start = self.at;
        let scope = self.scope_id();
        let mut make = InBody { sol: &mut self.sol };
        let mut parser = TyParser { world: self.world, scope, toks: &self.s.tape.toks, at: start as usize, half: false, make: &mut make };
        let result = read(&mut parser);
        let at = parser.at as u32;
        // Every name in it is a question; which one the parser put is seen from the tokens.
        for i in start..at {
            let tok = self.s.tape.tok(i);
            if tok.kind == Kind::Ident { self.sol.ask(Question::Name(scope, Space::Types, tok.sym)) }
        }
        match result {
            Ok(value) => {
                self.flush();
                self.jump(at);
                value
            }
            Err(what) => {
                self.sol.s.fresh.clear();
                let bad = self.s.tape.tok(at.max(1) - 1);
                let known = what.starts_with("no type") && (self.local_named(bad).is_some() || self.item_named(Space::Values, bad.sym).is_some() || self.item_named(Space::Macros, bad.sym).is_some()) || what.ends_with("is not a type");
                let code = if known { 573 } else if what.starts_with("no type") { 425 } else if what.starts_with("no trait") { 405 } else if what.starts_with("too many") { 107 } else { 0 };
                let tok = if matches!(code, 425 | 573) { at - 1 } else { at.min(self.s.tape.toks.len() as u32 - 1) };
                self.error(code, tok.max(start));
                let end = self.s.tape.type_end(start);
                self.jump(if matches!(code, 425 | 573 | 107) { end.max(at) } else { at });
                T::wrong(&mut self.sol)
            }
        }
    }

    // Facts.

    pub fn span(&self, val: &Val) -> Span { Span { first: self.s.tape.tok(val.first), last: self.s.tape.tok(val.last) } }
    /// Notes an expression, from token `first` to the one before the cursor.
    pub fn done(&mut self, val: Val, first: u32) -> Val { self.done_to(val, first, self.at - 1) }
    pub fn done_to(&mut self, val: Val, first: u32, last: u32) -> Val {
        let mut val = Val { first, last, fact: NONE, ..val };
        if val.ty == self.sol.ty.plain.never || self.sol.ty.kind(val.ty) == TyKind::Never { self.s.f.diverges = true }
        if self.facts.is_some() {
            let span = self.span(&val);
            let ty = val.ty;
            if let Some(facts) = &mut self.facts {
                facts.exprs.push((span, ty, Vec::new()));
                val.fact = facts.exprs.len() as u32 - 1;
            }
        }
        val
    }
    /// The text of an expression grows by the brackets around it.
    pub fn wider(&mut self, mut val: Val, first: u32, last: u32) -> Val {
        let before = self.span(&val);
        (val.first, val.last) = (first, last);
        let span = self.span(&val);
        if let Some(facts) = &mut self.facts && let Some(entry) = facts.exprs.get_mut(val.fact as usize) { entry.0 = span }
        // The call that it is, too.
        if let Some(facts) = &mut self.facts && let Some(call) = facts.calls.iter_mut().rev().find(|call| call.0 == before) { call.0 = span }
        if let Some(facts) = &mut self.facts && let Some(closure) = facts.closures.iter_mut().rev().find(|closure| closure.0 == before) { closure.0 = span }
        val
    }
    pub fn fact_bind(&mut self, tok: Tok, ty: Ty) {
        if let Some(facts) = &mut self.facts { facts.binds.push((tok, ty)) }
    }
    /// Notes what a call goes to. The span is filled in when the call is read.
    pub fn fact_call(&mut self, id: FnId, args: Tys, first: u32, last: u32) -> u32 {
        if self.facts.is_none() { return NONE }
        let span = Span { first: self.s.tape.tok(first), last: self.s.tape.tok(last) };
        let args = self.sol.ty.list(args).to_vec();
        let Some(facts) = &mut self.facts else { return NONE };
        facts.calls.push((span, id, args));
        facts.calls.len() as u32 - 1
    }
}

/// Numbers for `notes`.
#[derive(Clone, Copy, Default, Debug)]
pub struct Counts { pub bodies: u64, pub tokens: u64, pub insts: u64, pub late: u64, pub events: u64, pub woken: u64, pub obligations: u64, pub jumps: u64, pub skipped: u64, pub moved: u64, pub open_types: u64, pub own_types: u64, pub drops: u64, pub flags: u64 }

/// Makes the types that a body writes.
pub struct InBody<'a, 'w, 's> { sol: &'a mut Solver<'w, 's> }

impl MakeTy for InBody<'_, '_, '_> {
    fn make(&mut self, kind: TyKind) -> Ty { self.sol.ty.make(kind) }
    fn make_list(&mut self, tys: &[Ty]) -> Tys { self.sol.ty.make_list(tys) }
    fn hole(&mut self) -> Option<Ty> { Some(self.sol.ty.var()) }
    fn assoc(&mut self, _: &World, assoc: AssocId, args: Tys) -> Ty { self.sol.norm(assoc, args) }
}

/// What there is instead of something that could not be read.
pub trait TyLike { fn wrong(sol: &mut Solver<'_, '_>) -> Self; }
impl TyLike for Ty { fn wrong(sol: &mut Solver<'_, '_>) -> Ty { sol.ty.error() } }
impl TyLike for Vec<Ty> { fn wrong(_: &mut Solver<'_, '_>) -> Vec<Ty> { Vec::new() } }
impl TyLike for (TraitId, Vec<Ty>, Vec<(AssocId, Ty)>) { fn wrong(sol: &mut Solver<'_, '_>) -> Self { (TraitId(0), vec![sol.ty.error()], Vec::new()) } }

impl Counts {
    pub fn add(&mut self, mut other: Counts) {
        let (mut a, b) = (self.array(), other.array());
        for (a, b) in a.iter_mut().zip(b) { **a += *b }
    }
    fn array(&mut self) -> [&mut u64; 14] {
        [&mut self.bodies, &mut self.tokens, &mut self.insts, &mut self.late, &mut self.events, &mut self.woken, &mut self.obligations, &mut self.jumps, &mut self.skipped, &mut self.moved, &mut self.open_types, &mut self.own_types, &mut self.drops, &mut self.flags]
    }
    pub fn list(mut self) -> Vec<(String, f64)> {
        let names = ["bodies", "tokens", "instructions", "open choices", "events", "woken obligations", "obligations", "jumps", "tokens skipped", "pieces in another order", "variables", "own types", "drops", "flags"];
        names.iter().zip(self.array()).map(|(name, n)| (name.to_string(), *n as f64)).collect()
    }
}
