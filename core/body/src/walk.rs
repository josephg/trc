//! The pass itself: one walk over the tokens, which reads, types and writes at the same moment. What an expression
//! means is in `sem.rs`; here is only the grammar, and where the order of rustc is not that of the text.

use crate::check::*;
use crate::code::Const;
use crate::code::*;
use crate::door::Door;
use crate::emit::*;
use crate::flow::Struct;
use crate::items::*;
use crate::pat::Pat;
use crate::path::Path0;
use crate::problem::{Missing, Wrong};
use crate::sem::Call;
use crate::solve::Tri;
use crate::token::{Kind, Tok};
use crate::told::{Level, Tell};
use crate::types::{IntTy, Ty, TyKind};
use derust_traits::term::Kind as TermKind;
use std::ops::Range;

/// What the surroundings of an expression say of it.
#[derive(Clone, Copy)]
pub struct Cx {
    pub want: Want,
    /// The scope to which temporaries live that `&` in it makes: that of the block, for `let x = &..`.
    pub extend: Option<ScopeNo>,
    /// The same for a temporary that the value itself becomes.
    pub hold: Option<ScopeNo>,
}
impl Cx {
    pub const NONE: Cx = Cx { want: Want::None, extend: None, hold: None };
    pub fn want(want: Want) -> Cx {
        Cx { want, ..Cx::NONE }
    }
}

impl<W: Door> Check<'_, '_, W> {
    /// The whole value of a function, a constant or a closure, from the cursor on.
    pub fn read_whole(&mut self, want: Want) -> Val {
        self.tree_expr(Cx::want(want))
    }
    pub fn at_end_of_value(&self) -> bool {
        self.s.f.id != ClosureId(0) || self.peek() == Kind::End
    }

    /// Is the path `from..to` a struct or variant?
    pub fn is_ctor(&mut self, from: u32, to: u32) -> bool {
        let first = self.s.tape.tok(from);
        if from + 1 < to {
            // The last name tells: a variant or struct begins with a capital letter, a function does not.
            let last = self.s.tape.tok(to - 1);
            return first.kind == Kind::SelfType || self.sol.door.text(last.sym).starts_with(char::is_uppercase);
        }
        if self.local_named(first).is_some() {
            return false;
        }
        match (self.item_named(Space::Types, first.sym), self.item_named(Space::Values, first.sym)) {
            (Some(Def::Adt(_) | Def::Alias(_) | Def::Type(_)), _) | (_, Some(Def::Variant(..) | Def::Adt(_))) => true,
            // A name that means nothing is the error, not what it stands in.
            (None, None) => true,
            _ => false,
        }
    }
    /// The struct or variant at the cursor, for a value of type `ty`: its variant, and the types of its fields.
    pub fn ctor_given(&mut self, ty: Ty) -> Option<(AdtId, u32, Vec<Ty>)> {
        let start = self.at;
        let path = self.inside(|this| this.read_path());
        let Path0::Def(def, args) = path else { return None };
        let (adt, variant) = match def {
            Def::Adt(adt) => (adt, 0),
            Def::Variant(adt, n) => (adt, n),
            _ => return None,
        };
        let (whole, tys) = self.struct_type(adt, args.of_type, Want::None);
        if !self.sol.ty.try_unify(whole, ty) {
            self.error(Wrong::Mismatch, start);
            return None;
        }
        let fields = &self.sol.adt(adt).variants[variant as usize].fields;
        let parts = fields.iter().map(|f| self.sol.inst(f.ty.erased, tys)).collect();
        self.flush();
        Some((adt, variant, parts))
    }

    /// The name of a field and its `:`; `S { a }` is `S { a: a }`.
    pub fn field_given(&mut self, adt: AdtId, variant: u32) -> Option<usize> {
        let name = self.tok();
        let n = self.sol.adt(adt).variants[variant as usize]
            .fields
            .iter()
            .position(|f| f.name == name.sym);
        if n.is_none() {
            self.error(Wrong::NoSuchFieldInPattern, self.at)
        }
        if self.peek_at(1) == Kind::Colon {
            self.next();
            self.next();
        }
        n
    }

    /// The types of what a tuple or array is taken apart into; `None` if it does not fit.
    pub fn parts_given(&self, ty: Ty, is_tuple: bool, count: usize, rest: bool) -> Option<Vec<Ty>> {
        let parts = match self.sol.ty.kind(ty) {
            TyKind::Tuple(tys) if is_tuple => self.sol.ty.list(tys).to_vec(),
            TyKind::Array(of, len) if !is_tuple => vec![of; self.sol.ty.len_of(len).unwrap_or(0) as usize],
            _ => Vec::new(),
        };
        (parts.len() == count || rest && parts.len() + 1 >= count).then_some(parts)
    }
    pub fn part_given(
        &mut self,
        pl: Pl,
        parts: &[Ty],
        is_tuple: bool,
        i: usize,
        count: usize,
        rest: Option<usize>,
    ) -> Val {
        let n = if rest.is_some_and(|rest| i > rest) {
            i + parts.len() - count
        } else {
            i
        };
        let proj = if is_tuple {
            Proj::Field { variant: 0, field: n as u32 }
        } else {
            Proj::At { index: n as u32, from_end: false }
        };
        let part = self.project(pl, proj);
        self.val(parts[n], Is::Place(part))
    }
    /// A place on the left gets its part.
    pub fn give_place(&mut self, lhs: Val, val: Val, start: u32) {
        if !self.is_place(&lhs) {
            return self.error(Wrong::AssignToNoPlace, start);
        }
        let to = self.place(lhs, None);
        self.for_writing(to.over);
        let val = self.fit(Val { first: start, ..val }, lhs.ty, false);
        let mut op = self.use_val(val);
        if matches!(op.view(), View::Move(_)) {
            op = self.emit_use(val.ty, op)
        }
        let place = self.place_id(to);
        self.note_use(to, place, How::Mut);
        self.drop_old(to, place, lhs.ty);
        self.emit_store(lhs.ty, place, op);
        self.now_full(to, lhs.ty);
        let unit = self.unit_val();
        self.done(unit, start);
    }

    pub fn starts_expr(&self) -> bool {
        match self.peek() {
            Kind::OpenBrace => !self.no_struct,
            kind => {
                !(kind.is_close()
                    || matches!(kind, Kind::Comma | Kind::Semi | Kind::FatArrow | Kind::End | Kind::Eq | Kind::Dot))
            }
        }
    }

    /// `lhs && rhs`, `lhs || rhs`. `chain`: where the value of the whole chain lies, and its end; none at its first
    /// link. Before the last link the value is that of the right side alone.
    pub fn logic(
        &mut self,
        lhs: Val,
        and: bool,
        level: Level,
        chain: &mut Option<(PlaceId, LabelId)>,
        is_last: bool,
        rhs: impl FnOnce(&mut Self) -> Val,
    ) -> Val {
        let bool = self.sol.ty.plain.bool;
        let lhs = self.fit(lhs, bool, false);
        let mut op = self.use_val(lhs);
        if chain.is_none() && self.s.f.sched.len() > level.sched as usize {
            if let View::Copy(_) = op.view() {
                op = self.emit_use(bool, op)
            }
            // The temporaries of the left side end with it.
            self.drop_since(level);
        }
        let is_first = chain.is_none();
        let (place, end) = *chain.get_or_insert_with(|| {
            let local = self.new_local(bool, None);
            self.begin_life(local, None);
            (self.place_id(Pl::of(local)), self.label())
        });
        if and {
            if is_first {
                let no = self.constant(bool, Const::Int(0));
                self.emit_store(bool, place, no);
            }
            self.unless(op, end);
        } else {
            let on = self.label();
            self.unless(op, on);
            let yes = self.constant(bool, Const::Int(1));
            self.emit_store(bool, place, yes);
            self.goto(end);
            self.put(on);
        }
        let diverges = self.s.f.diverges;
        self.open_scope();
        let rhs = rhs(self);
        let rhs = self.fit(rhs, bool, false);
        let mut op = self.use_val(rhs);
        if is_last {
            self.emit_store(bool, place, op);
        } else if let View::Copy(_) | View::Move(_) = op.view() {
            op = self.emit_use(bool, op)
        }
        self.close_scope();
        self.s.f.diverges = diverges;
        if !is_last {
            return self.val(bool, Is::Op(op));
        }
        self.put(end);
        self.val(bool, Is::Op(Operand::copy(place)))
    }

    /// `&raw const x`: the cursor is behind the `&`.
    pub fn is_raw_borrow(&self) -> bool {
        self.peek() == Kind::Ident
            && matches!(self.peek_at(1), Kind::Const | Kind::Mut)
            && self.sol.door.text(self.tok().sym) == "raw"
    }
    /// `&val`, `&mut val`, `&&val`.
    pub fn addr_of(&mut self, val: Val, mutable: bool, double: bool, extend: Option<ScopeNo>, start: u32) -> Val {
        let one = self.borrow(val, if mutable { Borrow::Mut } else { Borrow::Shared }, extend);
        let one = self.done(one, start);
        if !double {
            return one;
        }
        // Its text begins with the second half of the `&&`.
        if let Some(facts) = &mut self.facts
            && let Some(fact) = one.fact
        {
            facts.exprs[fact.index()].0.first.at += 1
        }
        let two = self.borrow(one, Borrow::Shared, extend);
        self.done(two, start)
    }

    /// Within brackets a struct literal may stand again.
    pub fn inside<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let before = std::mem::replace(&mut self.no_struct, false);
        let value = read(self);
        self.no_struct = before;
        value
    }
    pub fn close(&mut self, close: u32) {
        if self.at != close {
            self.no_rust(self.at)
        }
        self.jump(close + 1);
    }

    /// A closure that was read after other arguments: its operand waits in `slot` since before them.
    pub fn late_closure(&mut self, call: &mut Call, n: u32, slot: usize, val: Val) {
        let before = val.ty;
        let op = self.s.f.waits[slot].op;
        let val = self.arg_fit(call, n, Val { is: Is::Op(op), ..val });
        if self.sol.ty.shallow(val.ty) != self.sol.ty.shallow(before)
            && let Is::Op(op) = val.is
        {
            // BACK: the operand of a closure that was read late waits below others.
            self.s.f.waits[slot].op = op;
            self.s.f.waits[slot].ty = val.ty;
        }
    }

    /// `name!(..)` or `path::name!(..)`.
    pub fn at_macro(&self) -> bool {
        let mut at = self.at;
        while matches!(self.s.tape.kind(at), Kind::Ident | Kind::PathSep | Kind::Crate) {
            at += 1
        }
        self.s.tape.kind(at) == Kind::Not && self.s.tape.kind(at + 1).is_open()
    }
    /// `T::NAME(..)` calls what the constant is.
    pub fn is_const_member(&self, path: &Path0) -> bool {
        matches!(path, Path0::Member { name, .. } if self.sol.door.text(name.sym).chars().all(|c| !c.is_lowercase())
            && self.sol.door.text(name.sym).len() > 1)
    }
    /// Is there a value of this name, where something else is looked for?
    pub fn is_value(&mut self, at: u32) -> bool {
        let tok = self.s.tape.tok(at);
        self.local_named(tok).is_some() || self.item_named(Space::Values, tok.sym).is_some()
    }
    pub fn never(&mut self, start: u32) -> Val {
        let ty = self.sol.ty.plain.never;
        let val = self.val(ty, Is::Op(Operand::NOTHING));
        self.done(val, start)
    }
    /// `{` behind a path: a struct literal, not a block. Seen from the first two tokens.
    pub fn is_struct_literal(&self) -> bool {
        matches!(
            (self.peek_at(1), self.peek_at(2)),
            (Kind::CloseBrace, _)
                | (Kind::Ident | Kind::Int, Kind::Colon | Kind::Comma | Kind::CloseBrace)
                | (Kind::DotDot, _)
        )
    }

    /// The length in `[x; 3]`, at the cursor.
    pub fn array_len(&mut self) -> Ty {
        let usize_ty = self.sol.ty.int(IntTy::Usize);
        self.with_types(|p| p.constant(Some(usize_ty)))
    }

    /// The struct or variant that a literal is of.
    pub fn struct_of(&mut self, path: Path0, want: Want, start: u32) -> Option<Struct> {
        let found = match path {
            Path0::Def(Def::Adt(adt), args) if !self.sol.adt(adt).is_enum => Some((adt, 0, args)),
            Path0::Def(Def::Variant(adt, n), args) => Some((adt, n, args)),
            Path0::Error => None,
            Path0::Missing => {
                let known = self.is_value(start);
                self.error(if known { Wrong::NotAStruct } else { Wrong::NoSuchStruct }, start);
                None
            }
            _ => {
                self.error(Wrong::NotAStruct, start);
                None
            }
        };
        found.map(|(adt, variant, args)| {
            let generics = &self.sol.adt(adt).generics;
            let of_type = args.of_type.or_else(|| args.own.map(|own| self.args_at(own, generics, 0)));
            self.struct_begin(adt, variant, of_type, want)
        })
    }
    /// `S { name }`
    pub fn field_by_name(&mut self, name: Tok, at: u32) -> Val {
        let val = match self.local_named(name) {
            Some(local) => self.local_val(local),
            None => {
                let def = self.item_named(Space::Values, name.sym);
                let path = self.last_of_path(def, at);
                self.path_val(path, at)
            }
        };
        self.done(val, at)
    }

    // Blocks.

    /// `{ .. }`, with the brackets.
    pub fn block(&mut self, want: Want, extend: Option<ScopeNo>) -> Val {
        let open = self.at;
        let close = self.s.tape.close(open);
        let names = self.names_len();
        let scopes = self.s.scopes.len();
        let diverges = std::mem::replace(&mut self.s.f.diverges, false);
        self.open_scope();
        self.next();
        let level = self.level();
        let tail = self.inside(|this| this.statements(close, want, extend, names));
        let val = self.block_value(tail, want, level, open);
        self.close_scope();
        self.close(close);
        self.forget_names(names);
        self.s.scopes.truncate(scopes);
        self.s.f.diverges |= diverges;
        val
    }
    /// The same for one that is a branch or the body of a loop: its temporaries end with it.
    pub fn block_apart(&mut self, want: Want, extend: Option<ScopeNo>) -> Val {
        if self.sol.door.edition() >= 2024 && !self.is_before_2024(self.at) {
            return self.block(want, extend);
        }
        let start = self.at;
        self.open_scope();
        let level = self.level();
        let val = self.block(want, extend);
        let val = self.block_value(Some(val), Want::None, level, start);
        self.close_scope();
        val
    }
    /// The value of a block, taken out of what is dropped when it ends.
    pub fn block_value(&mut self, tail: Option<Val>, want: Want, level: Level, open: u32) -> Val {
        match tail {
            Some(val) => {
                let op = self.use_val(val);
                let op = match op.view() {
                    View::Move(_) | View::Copy(_) if self.s.f.sched.len() > level.sched as usize => {
                        self.emit_use(val.ty, op)
                    }
                    View::Move(place) | View::Copy(place) => {
                        self.tell_taken(place);
                        op
                    }
                    _ => op,
                };
                Val { is: Is::Op(op), ..val }
            }
            None if self.s.f.diverges => self.val(self.sol.ty.plain.never, Is::Op(Operand::NOTHING)),
            None => {
                let val = self.unit_val();
                let val = Val { first: open, last: open, ..val };
                if let Some(ty) = self.wanted(want)
                    && self.coerce_to(val, ty, false).is_none()
                {
                    self.mismatch(val);
                    return Val { ty, ..self.error_val() };
                }
                val
            }
        }
    }

    /// Statements up to `close`. `extend`: where temporaries of its value live.
    /// `outer`: how many variables there were when the block began.
    fn statements(&mut self, close: u32, want: Want, extend: Option<ScopeNo>, outer: u32) -> Option<Val> {
        while self.at < close {
            if self.eat(Kind::Semi) {
                continue;
            }
            if self.skip_item(close, outer) {
                continue;
            }
            if self.peek() == Kind::Super && self.peek_at(1) == Kind::Let {
                self.error(Missing::SuperLet, self.at);
                self.next();
            }
            if self.peek() == Kind::Let {
                self.let_();
                continue;
            }
            if let Some(val) = self.tree_statement(close, want, extend) {
                return Some(val);
            }
        }
        None
    }
    /// It does not end where it should: goes on behind the next `;`, or at the end.
    pub fn skip_statement(&mut self, close: u32) {
        self.no_rust(self.at);
        while self.at < close && self.peek() != Kind::Semi {
            let to = if self.peek().is_open() {
                self.s.tape.close(self.at) + 1
            } else {
                self.at + 1
            };
            self.jump(to);
        }
    }
    /// The value of a block, whose temporaries end before the variables of the block. Their scope is closed here.
    pub fn tail_value(&mut self, val: Val, want: Want, start: u32) -> Val {
        // It is coerced here, not where the block ends.
        let val = match want {
            Want::Is(ty) => self.fit(val, ty, false),
            _ if self.sol.ty.kind(val.ty) == TyKind::Never => {
                let any = self.sol.ty.var();
                self.fit(val, any, false)
            }
            _ => val,
        };
        // What is done to the block's value later is not done to this expression.
        let val = Val { fact: None, ..val };
        let (own, block) = (self.scope_level(), self.block_level());
        let level = if own.sched < block.sched { own } else { block };
        let val = self.block_value(Some(val), want, level, start);
        self.close_scope();
        val
    }
    /// What was scheduled when the block around the innermost scope began.
    fn block_level(&self) -> Level {
        self.s.f.marks.iter().rev().nth(1).copied().unwrap_or_default()
    }

    /// The value of a statement: nothing takes it.
    pub fn discard(&mut self, val: Val) {
        if !self.s.f.live {
            return;
        }
        if let Is::Op(op) = val.is
            && !matches!(op.view(), View::Move(_))
            && self.sol.drops(val.ty) == Tri::No
        {
            return;
        }
        if let Is::Place(pl) = val.is
            && self.sol.is_copy(val.ty) == Tri::Yes
        {
            let place = self.place_id(pl);
            self.note_use(pl, place, How::Value(val.ty));
            self.tell_place(&val, Tell::Read);
            return;
        }
        if matches!(val.is, Is::Behind(..)) && self.sol.is_copy(val.ty) == Tri::Yes {
            return;
        }
        let op = self.use_val(val);
        self.place(Val { is: Is::Op(op), ..val }, None);
    }

    /// Items are in the tables: goes behind one, if one starts here.
    fn skip_item(&mut self, close: u32, outer: u32) -> bool {
        let kind = self.peek();
        if kind == Kind::Ident && self.peek_at(1) == Kind::Not && self.sol.door.text(self.tok().sym) == "macro_rules" {
            self.jump(self.s.tape.close(self.at + 3) + 1);
            return true;
        }
        // `unsafe { .. }`, `const { .. }` and the like are expressions.
        let next = self.peek_at(1);
        let is_item = match kind {
            Kind::Fn
            | Kind::Struct
            | Kind::Enum
            | Kind::Impl
            | Kind::Trait
            | Kind::Use
            | Kind::Mod
            | Kind::Type
            | Kind::Static
            | Kind::Pub => !matches!(next, Kind::Or | Kind::OrOr),
            Kind::Const | Kind::Unsafe => !matches!(next, Kind::OpenBrace | Kind::Or | Kind::OrOr | Kind::Move),
            Kind::Extern => true,
            Kind::Async => next == Kind::Fn,
            Kind::Ident => {
                let word = self.text_here();
                next == Kind::Ident && matches!(word, "union" | "macro")
                    || next == Kind::Trait && word == "auto"
                    || next == Kind::Fn && word == "gen"
            }
            _ => false,
        };
        if !is_item {
            return false;
        }
        let to_semi = matches!(kind, Kind::Const | Kind::Use | Kind::Type | Kind::Static)
            && next != Kind::Fn
            && next != Kind::Unsafe
            && next != Kind::Extern;
        let mut at = self.at;
        while at < close {
            match self.s.tape.kind(at) {
                Kind::Semi => {
                    at += 1;
                    break;
                }
                Kind::OpenBrace if !to_semi => {
                    at = self.s.tape.close(at) + 1;
                    break;
                }
                kind if kind.is_open() => at = self.s.tape.close(at) + 1,
                // `S<{ N }>` in what stands before the body.
                Kind::Lt | Kind::Shl if !to_semi => at = self.s.tape.angle_end(at),
                _ => at += 1,
            }
        }
        if self.item_hides(self.at..at, outer) {
            self.error(Missing::ItemHidesVariable, self.at)
        }
        self.jump(at);
        true
    }
    /// Does this item have the name of a variable from outside of its block? Items count in all of the
    /// block, so such a name means the item, which is not in the tables of the body yet.
    fn item_hides(&self, Range { start: from, end: to }: Range<u32>, outer: u32) -> bool {
        let kind = |at: u32| self.s.tape.kind(at);
        let hides =
            |at: u32| kind(at) == Kind::Ident && (1..=outer).contains(&self.s.latest[self.s.tape.tok(at).sym.index()]);
        // What stands in an `impl` and the like is no name of the block.
        let is_item = |at: &u32| {
            let named = matches!(kind(*at), Kind::Fn | Kind::Const | Kind::Static | Kind::Struct | Kind::Use);
            named || matches!(kind(*at), Kind::Impl | Kind::Trait | Kind::Mod | Kind::Enum | Kind::Type)
        };
        let Some(at) = (from..to).find(is_item) else {
            return false;
        };
        if matches!(kind(at), Kind::Impl | Kind::Trait | Kind::Mod | Kind::Enum | Kind::Type) {
            return false;
        }
        if kind(at) == Kind::Use {
            let is_end = |at: u32| matches!(kind(at), Kind::Comma | Kind::Semi | Kind::CloseBrace);
            return (at + 1..to).any(|at| hides(at) && is_end(at + 1));
        }
        (at + 1..to).find(|at| kind(*at) == Kind::Ident).is_some_and(hides)
    }

    fn let_(&mut self) {
        self.next();
        let pat = self.read_pattern();
        let mut written = None;
        let declared = if self.eat(Kind::Colon) {
            let start = self.at;
            let ty = self.read_ty();
            written = self.told_type(start);
            Some(ty)
        } else {
            None
        };
        if !self.eat(Kind::Eq) {
            self.let_nothing(pat, declared);
            match self.s.pats[pat].pat {
                Pat::Bind { local, .. } => self.tell_type(local, written),
                _ => self.tell_stated(written),
            }
            return;
        }
        let block = self.scope();
        self.open_scope();
        let hold = if self.binds_by_ref(pat) { Some(block) } else { None };
        let want = declared.map_or(Want::None, |ty| self.hint(ty));
        let cx = Cx { want, extend: Some(block), hold };
        let val = self.tree_expr(cx);
        let has_else = self.peek() == Kind::Else;
        let val = match declared {
            Some(ty) if hold.is_none() => self.fit(val, ty, false),
            Some(ty) => {
                self.sol.ty.try_unify(ty, val.ty);
                val
            }
            None if hold.is_none() => Val { ty: self.sol.supertype(val.ty), ..val },
            None => val,
        };
        self.tell_value(&val, written);
        if !has_else {
            self.let_value(pat, val, hold);
            return;
        }
        let l = self.let_test(pat, val, hold);
        self.next();
        let diverges = std::mem::replace(&mut self.s.f.diverges, false);
        let start = self.at;
        let never = self.sol.ty.plain.never;
        let val = self.block_apart(Want::Is(never), None);
        self.s.f.diverges = diverges;
        if !self.sol.ty.try_unify(val.ty, self.sol.ty.plain.never) {
            self.mismatch(Val { first: start, ..val })
        }
        self.let_bind(l);
    }

    // Branches.

    /// The value of arms, and what is wanted of each. rustc: `adjust_for_branches`.
    pub fn arms(&mut self, want: Want) -> (Merge, Want) {
        let want = match self.wanted(want) {
            Some(ty) => Want::Is(ty),
            None => Want::None,
        };
        let to = match want {
            Want::Is(ty) => ty,
            _ => self.sol.ty.var(),
        };
        (self.merge(to), want)
    }

    /// `a && let P = b` up to here is an expression, too.
    pub fn cond_fact(&mut self, start: u32) {
        let diverges = self.s.f.diverges;
        let val = self.val(self.sol.ty.plain.bool, Is::Op(Operand::NOTHING));
        self.done(val, start);
        self.s.f.diverges = diverges;
    }

    /// The block of a loop, at `block`.
    pub fn loop_body(&mut self, block: u32) {
        self.jump(block);
        let unit = self.sol.ty.plain.unit;
        let val = self.block_apart(Want::Is(unit), None);
        self.fit(val, unit, false);
    }

    /// `val?`: a branch, and a way out with the error, converted.
    pub fn question(&mut self, val: Val) -> Val {
        let ty = self.settle_if_open(val.ty);
        if self.sol.ty.has_error(ty) {
            return self.error_val();
        }
        let lang = self.sol.lang;
        let (is_option, args) = match self.sol.ty.kind(ty) {
            TyKind::Adt(adt, args) if adt == lang.option => (true, args),
            TyKind::Adt(adt, args) if adt == lang.result => (false, args),
            _ if self.sol.ty.is_open(ty) => {
                self.error(Wrong::TypeNotKnown, val.first);
                return self.error_val();
            }
            _ => return self.question_by_trait(Val { ty, ..val }),
        };
        let of = self.sol.ty.item(args, 0);
        // What is returned is made from the error, whatever is wanted of the function's result.
        let ret = self.s.f.ret.map(|ty| self.settle_if_open(ty));
        let Some(ret) = ret else { return self.error_val() };
        let to = match self.sol.ty.kind(ret) {
            TyKind::Adt(adt, args) if adt == (if is_option { lang.option } else { lang.result }) => Some(args),
            TyKind::Error => None,
            _ if self.sol.ty.is_open(ret) => {
                // A closure's result: it is told by what it returns.
                let vars = self.sol.ty.vars_for(&[ParamKind::Type; 2][..if is_option { 1 } else { 2 }]);
                let is = self
                    .sol
                    .ty
                    .make(TyKind::Adt(if is_option { lang.option } else { lang.result }, vars));
                self.sol.ty.unify(ret, is);
                Some(vars)
            }
            _ => return self.question_by_trait(Val { ty, ..val }),
        };
        let pl = self.place(Val { ty, ..val }, None);
        let place = self.place_id(pl);
        self.note_use(pl, place, How::Read);
        let u32_ty = self.sol.ty.int(crate::types::IntTy::U32);
        let bool = self.sol.ty.plain.bool;
        let good = u32::from(is_option);
        let variant = self.emit_variant(place);
        let value = self.constant(u32_ty, Const::Int(good.into()));
        let is = self.emit_bin(BinOp::Ne, bool, variant, value);
        let on = self.label();
        self.unless(is, on);
        if let Some(to) = to {
            let error = if is_option {
                let op = self.constant(ret, Const::Tree { variant: 0, parts: Vec::new() });
                self.val(ret, Is::Op(op))
            } else {
                let from = self.sol.ty.item(args, 1);
                let error = self.project(pl, Proj::Field { variant: 1, field: 0 });
                let error = self.val(from, Is::Place(error));
                self.hold(error);
                let want = self.sol.ty.item(to, 1);
                let converted = self.call_lang(self.sol.lang.from, 0, &[want, from], 1, want);
                self.hold(converted);
                self.make(ret, 1, 1)
            };
            self.return_question(error);
        } else {
            self.s.f.live = false
        }
        self.put(on);
        let part = self.project(pl, Proj::Field { variant: good, field: 0 });
        self.val(of, Is::Place(part))
    }
    /// The same for any other type, as the library says it: `match Try::branch(val) { Continue(c) => c, Break(b) =>
    /// return FromResidual::from_residual(b) }`.
    fn question_by_trait(&mut self, val: Val) -> Val {
        let lang = self.sol.lang;
        let args = self.sol.ty.make_list(&[val.ty]);
        let (output, residual) = (self.sol.trait_assoc(lang.try_, 0), self.sol.trait_assoc(lang.try_, 1));
        let of = self.sol.norm(output, args);
        let rest = self.sol.norm(residual, args);
        self.flush();
        let Some(ret) = self.s.f.ret else {
            return self.error_val();
        };
        let ret = self.settle_if_open(ret);
        self.hold(val);
        let flow = self.sol.lang.control_flow;
        let flow = self.sol.ty.mk(TermKind::Adt(flow), &[rest, of]);
        let branch = self.call_lang(lang.try_, 1, &[val.ty], 1, flow);
        let pl = self.place(branch, None);
        let place = self.place_id(pl);
        let u32_ty = self.sol.ty.int(crate::types::IntTy::U32);
        let variant = self.emit_variant(place);
        let zero = self.constant(u32_ty, Const::Int(1));
        let is = self.emit_bin(BinOp::Eq, self.sol.ty.plain.bool, variant, zero);
        let on = self.label();
        self.unless(is, on);
        let part = self.project(pl, Proj::Field { variant: 1, field: 0 });
        let part = self.val(rest, Is::Place(part));
        self.hold(part);
        let back = self.call_lang(lang.from_residual, 0, &[ret, rest], 1, ret);
        self.return_question(back);
        self.put(on);
        let part = self.project(pl, Proj::Field { variant: 0, field: 0 });
        self.val(of, Is::Place(part))
    }
}
