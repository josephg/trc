//! Walks the tree of a statement: gives types, writes code. What each construct means is in `sem.rs` and `flow.rs`;
//! here is what order its parts are taken in, and what is wanted of each.

use crate::check::*;
use crate::code::*;
use crate::coroutine::Ways;
use crate::door::Door;
use crate::emit::*;
use crate::flow::Cond;
use crate::items::*;
use crate::nodes::*;
use crate::parse::Tight;
use crate::pat::{PatId, PatOf};
use crate::path::{Path0, PathArgs};
use crate::problem::Wrong;
use crate::sem::{Call, To};
use crate::token::Kind;
use crate::told::Written;
use crate::types::{Ty, TyKind};
use crate::walk::Cx;
use derust_traits::items::CoroutineKind;

/// A closure among arguments that is walked after the others.
struct LateArg {
    n: u32,
    arg: NodeId,
    closure: ClosureId,
}

/// What gets a part of the value in `(a, b) = ..`.
enum Taker {
    Place(NodeId),
    /// The variable `name` of `S { name } = ..`, by its token.
    Field(u32),
}

impl<W: Door> Check<'_, '_, W> {
    /// Reads an expression, and walks it.
    pub fn tree_expr(&mut self, cx: Cx) -> Val {
        let mark = self.s.nodes.mark();
        let node = self.parse_expr(Tight::ANY);
        let end = self.at;
        self.own_scope = None;
        let val = self.ready(node, cx);
        self.s.nodes.truncate(mark);
        self.jump(end);
        val
    }

    /// Reads a statement of the block that ends at `close`, and walks it. `Some`: it was the value of the block.
    pub fn tree_statement(&mut self, close: u32, want: Want, extend: Option<ScopeNo>) -> Option<Val> {
        let mark = self.s.nodes.mark();
        let start = self.at;
        let (node, ends) = self.parse_statement();
        let end = self.at;
        let is_value = end == close;
        let semi = self.peek() == Kind::Semi;
        // Without a `;` its value is `()`.
        let is_whole = ends && !semi;
        self.open_scope();
        // The temporaries in the head of a `for` end with it.
        if is_value && !matches!(self.node(node), Node::For { .. }) {
            // Between the two is the scope of the block.
            self.pass_temps_on(2, close)
        }
        let unit = self.sol.ty.plain.unit;
        self.own_scope = is_value.then_some(node);
        let cx = if is_value {
            Cx { want, extend, ..Cx::NONE }
        } else if is_whole {
            Cx::want(Want::Is(unit))
        } else {
            Cx::NONE
        };
        if !is_value {
            self.warn_unreached(start, "statement")
        }
        let val = self.ready(node, cx);
        if !is_value && !is_whole {
            self.look_at_statement(node, &val, start)
        }
        self.s.nodes.truncate(mark);
        self.jump(end);
        if is_value {
            return Some(self.tail_value(val, want, start));
        }
        if is_whole {
            self.fit(val, unit, false);
        } else {
            self.discard(val)
        }
        self.close_scope();
        if self.at < close && !ends && !semi {
            self.skip_statement(close)
        }
        None
    }

    /// Does a statement leave something that should be used?
    fn look_at_statement(&mut self, node: NodeId, val: &Val, start: u32) {
        use BinOp::{Add, Div, Eq, Ge, Gt, Le, Lt, Mul, Ne, Rem, Sub};
        let of_operator = match self.node(node) {
            Node::Path | Node::SelfValue => return self.note_path(val, start),
            Node::Binary { op: Eq | Ne | Lt | Le | Gt | Ge, .. } => Some("comparison"),
            Node::Binary { op: Add | Sub | Mul | Div | Rem, .. } => Some("arithmetic operation"),
            Node::Binary { .. } => Some("bitwise operation"),
            // `a && b();` is an `if`.
            Node::Negate(_) | Node::Not(_) => Some("unary operation"),
            Node::Borrow { .. } => Some("borrow"),
            _ => None,
        };
        self.note_dropped(val, of_operator, start)
    }
    pub fn node(&self, id: NodeId) -> Node {
        self.s.nodes[id].node
    }
    pub fn first(&self, id: NodeId) -> u32 {
        self.s.nodes[id].first
    }
    /// Puts the cursor behind the text of a node.
    fn go(&mut self, id: NodeId) {
        self.jump(self.s.nodes[id].last + 1)
    }
    /// The value of a node whose parts are walked.
    fn node_done(&mut self, id: NodeId, val: Val) -> Val {
        self.done(val, self.first(id))
    }
    fn name_at(&self, tok: Option<u32>) -> Option<LoopName> {
        tok.map(|at| LoopName { sym: self.s.tape.sym(at), mark: self.s.tape.tok(at).mark, at })
    }

    /// Walks an expression where pieces of code may be put in another order.
    fn ready(&mut self, id: NodeId, cx: Cx) -> Val {
        if let Node::Assign { op, lhs, .. } = self.node(id) {
            if op.is_some() || !self.is_pattern(lhs) {
                self.flush_waits();
                self.end_label();
            }
        }
        self.walk(id, cx)
    }

    fn walk(&mut self, id: NodeId, cx: Cx) -> Val {
        let mut at = match self.node(id) {
            Node::Method { name, .. } | Node::Await { name, .. } => name,
            _ => self.first(id),
        };
        while self.s.tape.kind(at) == Kind::OpenNone {
            at += 1
        }
        let around = std::mem::replace(&mut self.told_at, at);
        let val = self.walk_reached(id, cx);
        self.told_at = around;
        if !matches!(self.node(id), Node::Block { .. } | Node::Group(_)) {
            self.value_at = at
        }
        val
    }
    /// Tells if the expression is not reached, because something before it or within it never ends. That what stands
    /// before it does so means nothing to what is within it. rustc: `check_expr_with_expectation_and_args`.
    fn walk_reached(&mut self, id: NodeId, cx: Cx) -> Val {
        let first = self.first(id);
        let within = match self.node(id) {
            Node::Group(_) => return self.walk_node(id, cx),
            // `(a, b) = c` is a `let` and two assignments.
            Node::Assign { op: None, lhs, .. } if self.is_pattern(lhs) => None,
            Node::Block
            | Node::Labeled { .. }
            | Node::Try { .. }
            | Node::ConstBlock(_)
            | Node::If(_)
            | Node::Match { .. }
            | Node::Loop { .. }
            | Node::While { .. }
            | Node::For { .. }
            | Node::Question(_)
            | Node::Await { .. }
            | Node::Macro
            // `return as u32` may be what the types ask for.
            | Node::Cast { .. }
            | Node::Error => None,
            Node::Call { .. } => Some((first, "call")),
            Node::Method { name, .. } => Some((name, "call")),
            _ => Some((first, "expression")),
        };
        self.warn_unreached(first, "expression");
        let before = (
            std::mem::take(&mut self.s.f.diverges),
            std::mem::take(&mut self.s.f.told_unreached),
        );
        let val = self.walk_node(id, cx);
        // That its own value never comes is said of what stands behind it.
        if let Some((at, what)) = within
            && self.s.f.parts_diverge
        {
            self.warn_unreached(at, what)
        }
        self.s.f.diverges |= before.0;
        self.s.f.told_unreached |= before.1;
        val
    }
    fn walk_node(&mut self, id: NodeId, cx: Cx) -> Val {
        // Asked now, as nodes within it may be all of scopes of their own.
        let own = self.own_scope.take() == Some(id);
        self.lent.take_if(|(of, _)| *of != id);
        match self.node(id) {
            Node::Error => self.error_val(),
            Node::Literal => self.walk_literal(id, cx),
            Node::SelfValue => self.walk_self(id),
            Node::Macro => self.walk_macro(id, cx),
            Node::Path => self.walk_path(id),
            Node::Block => self.walk_block(id, cx),
            Node::Group(of) => self.walk_group(id, of, cx, own),
            Node::Unit => {
                self.go(id);
                let val = self.unit_val();
                self.node_done(id, val)
            }
            Node::Tuple(list) => self.walk_tuple(id, list, cx, own),
            Node::Array(list) => self.walk_array(id, list, cx, own),
            Node::Repeat { of, len } => self.walk_repeat(id, of, len, cx),
            Node::Negate(of) => self.walk_sign(id, of, false, cx),
            Node::Not(of) => self.walk_sign(id, of, true, cx),
            Node::Deref(of) => self.walk_deref(id, of, cx),
            Node::Borrow { mutable, double, of } => self.walk_borrow(id, of, mutable, double, cx),
            Node::RawBorrow { mutable, of } => self.walk_raw_borrow(id, of, mutable),
            Node::Binary { op, sign, lhs, rhs } => self.walk_binary(id, op, sign, lhs, rhs),
            Node::Logic { and, lhs, rhs } => self.walk_logic(id, and, lhs, rhs),
            Node::Range { from, to, closed } => self.walk_range(id, from, to, closed, cx),
            Node::Assign { op: None, lhs, rhs, .. } if self.is_pattern(lhs) => self.take_apart(id, lhs, rhs),
            Node::Assign { op, sign, lhs, rhs } => self.walk_assign(id, op, sign, lhs, rhs),
            Node::Cast { of, to, sign } => self.walk_cast(id, of, to, sign, cx),
            Node::Ascribe { of, to } => {
                let outer = self.s.f.diverges;
                let val = self.walk(of, Cx { want: Want::Is(to), ..cx });
                // Whether it is read is for what is around to say.
                self.is_unread_never(&val, outer);
                self.go(id);
                // Nothing is coerced, so a place stays one.
                if !self.sol.ty.try_unify(val.ty, to) {
                    self.error(Wrong::Mismatch, val.first);
                    return self.error_val();
                }
                self.node_done(id, val)
            }
            Node::Question(of) => self.walk_question(id, of, cx),
            Node::Index { of, index } => self.walk_index(id, of, index, cx),
            Node::Field { of, name } => self.walk_field(id, of, name, cx),
            Node::Method { receiver, name, args } => self.walk_method(id, receiver, name, args, cx, own),
            Node::Call { callee, args } => self.walk_call(id, callee, args, cx, own),
            Node::Closure(closure) => self.walk_new_closure(id, closure, cx),
            Node::Async { kind, is_move, block } => self.walk_async(id, kind, is_move, block),
            Node::Coroutine { of, is_static } => self.walk_coroutine(id, of, is_static),
            Node::Yield(of) => {
                let want = self.wanted_of_yield();
                let val = of.map(|of| self.walk(of, Cx::want(want)));
                self.go(id);
                let val = self.yield_(val, self.first(id));
                self.node_done(id, val)
            }
            Node::Await { of, name } => {
                let val = self.walk(of, Cx::NONE);
                self.jump(name);
                let val = self.await_(val, name);
                self.go(id);
                self.node_done(id, val)
            }
            Node::ConstBlock(block) => self.walk_const_block(id, block, cx.want),
            Node::Struct { fields, base } => self.walk_struct(id, fields, base, cx, own),
            Node::Return(of) => self.walk_return(id, of),
            Node::Break { name, of } => self.walk_break(id, name, of),
            Node::Continue { name } => self.walk_continue(id, name),
            Node::If(branches) => self.walk_if(id, branches, cx),
            Node::Match { of, arms } => self.walk_match(id, of, arms, cx),
            Node::Loop { name, block } => self.walk_loop(id, name, block, cx),
            Node::While { name, conds, block } => self.walk_while(id, name, conds, block),
            Node::For { name, pat, of, block } => self.walk_for(id, name, pat, of, block),
            Node::Try { block } => self.walk_try(id, block, cx),
            Node::Labeled { name, block } => self.walk_labeled(id, name, block, cx),
            Node::Branch { .. } | Node::Let { .. } | Node::Arm { .. } | Node::Init { .. } => {
                unreachable!("walked with what is around them")
            }
        }
    }

    // Names and what stands for itself.

    fn walk_literal(&mut self, id: NodeId, cx: Cx) -> Val {
        self.jump(self.first(id));
        let tok = self.tok();
        self.next();
        let val = self.literal(tok, cx.want);
        self.node_done(id, val)
    }
    fn walk_macro(&mut self, id: NodeId, cx: Cx) -> Val {
        let first = self.first(id);
        self.jump(first);
        let val = self.builtin_macro(first, cx.extend);
        self.done(val, first)
    }
    fn walk_self(&mut self, id: NodeId) -> Val {
        let first = self.first(id);
        self.jump(first);
        let tok = self.tok();
        self.next();
        let Some(local) = self.local_named(tok) else {
            self.error(Wrong::NoSelf, first);
            return self.error_val();
        };
        let val = Val { place: true, ..self.local_val(local) };
        self.done(val, first)
    }
    /// The path that a node is; the cursor is behind it afterwards.
    fn path_of_node(&mut self, id: NodeId) -> Path0 {
        self.jump(self.first(id));
        // A `{` behind it is not of a literal: that would be another node.
        let before = std::mem::replace(&mut self.no_struct, true);
        let path = self.read_path();
        self.no_struct = before;
        self.go(id);
        path
    }
    fn walk_path(&mut self, id: NodeId) -> Val {
        let first = self.first(id);
        if self.s.tape.kind(first) == Kind::Underscore {
            self.jump(first);
            self.no_rust(first);
            self.next();
            return self.error_val();
        }
        let path = self.path_of_node(id);
        let val = self.path_val(path, first);
        self.done(val, first)
    }
    fn walk_block(&mut self, id: NodeId, cx: Cx) -> Val {
        let NodeAt { first, last, .. } = self.s.nodes[id];
        self.jump(if self.s.tape.kind(first) == Kind::Unsafe {
            first + 1
        } else {
            first
        });
        let in_unsafe = self.in_unsafe || self.s.tape.kind(first) == Kind::Unsafe;
        let block = self.s.lints.block;
        if self.s.tape.kind(first) == Kind::Unsafe {
            let at = self.place_of(first);
            self.s.lints.begin_unsafe(at);
        }
        let around = std::mem::replace(&mut self.in_unsafe, in_unsafe);
        let val = self.block(cx.want, cx.extend);
        self.in_unsafe = around;
        self.s.lints.block = block;
        Val { first, last, ..val }
    }
    fn walk_group(&mut self, id: NodeId, of: NodeId, cx: Cx, own: bool) -> Val {
        let NodeAt { first, last, .. } = self.s.nodes[id];
        self.own_scope = own.then_some(of);
        self.lent = self.lent.map(|(_, how)| (of, how));
        let val = self.ready(of, cx);
        self.go(id);
        if self.s.tape.kind(first) == Kind::OpenNone {
            return Val { first, last, ..val };
        }
        self.wider(val, first, last)
    }

    // What is built from parts.

    fn walk_tuple(&mut self, id: NodeId, list: NodeList, cx: Cx, own: bool) -> Val {
        let wants = match self.wanted(cx.want).map(|ty| self.sol.ty.kind(ty)) {
            Some(TyKind::Tuple(tys)) => Some(tys),
            _ => None,
        };
        let mut tys = Vec::new();
        for i in 0..list.len() {
            let want = wants.filter(|w| i < w.len).map(|w| self.sol.ty.item(w, i));
            let hint = want.map_or(Want::None, |ty| self.hint(ty));
            let val = self.walk(self.s.nodes.nth(list, i), Cx { want: hint, extend: cx.extend, ..Cx::NONE });
            let val = match want {
                Some(ty) => self.fit(val, ty, false),
                // What a `!` becomes here shows later, as at every place that asks for a value.
                None if self.sol.ty.kind(val.ty) == TyKind::Never => {
                    let ty = self.sol.ty.var();
                    self.fit(val, ty, false)
                }
                None => val,
            };
            tys.push(val.ty);
            self.hold_for(val, own);
        }
        self.go(id);
        let ty = self.sol.ty.make_tuple(&tys);
        let val = self.make(ty, 0, list.len());
        self.node_done(id, val)
    }

    /// The type of the elements, if an array or slice is wanted.
    fn item_wanted(&mut self, want: Want) -> Option<Ty> {
        match self.any_wanted(want).map(|ty| self.sol.ty.kind(ty)) {
            Some(TyKind::Array(of, _) | TyKind::Slice(of)) => Some(of),
            _ => None,
        }
    }
    fn walk_array(&mut self, id: NodeId, list: NodeList, cx: Cx, own: bool) -> Val {
        // The first element must not decide alone what an open type is: two fns become a pointer.
        let of = self.item_wanted(cx.want).filter(|of| !self.sol.ty.is_open(*of));
        let mut elements = self.elements(of);
        elements.own = own;
        for i in 0..list.len() {
            let want = elements.want(self);
            let val = self.walk(self.s.nodes.nth(list, i), Cx { want, extend: cx.extend, ..Cx::NONE });
            self.element(&mut elements, val);
        }
        self.go(id);
        let val = self.elements_done(elements);
        self.node_done(id, val)
    }
    fn walk_repeat(&mut self, id: NodeId, of: NodeId, len: u32, cx: Cx) -> Val {
        let item = match cx.want {
            Want::Is(_) => self.item_wanted(cx.want),
            _ => None,
        };
        let hint = item.map_or(Want::None, |ty| self.hint(ty));
        let val = self.walk(of, Cx::want(hint));
        let val = match item {
            Some(ty) => self.fit(val, ty, false),
            None => val,
        };
        self.jump(len);
        let count = self.array_len();
        self.go(id);
        let val = self.repeat(val, count);
        self.node_done(id, val)
    }

    fn walk_struct(&mut self, id: NodeId, fields: NodeList, base: Option<NodeId>, cx: Cx, own: bool) -> Val {
        let first = self.first(id);
        self.jump(first);
        let path = self.inside(|this| this.read_path());
        let mut made = self.struct_of(path, cx.want, first);
        for i in 0..fields.len() {
            let Node::Init { name, of } = self.node(self.s.nodes.nth(fields, i)) else {
                unreachable!("a struct has only these")
            };
            let name_tok = self.s.tape.tok(name);
            self.jump(name + 1);
            let field = made.as_mut().and_then(|made| self.struct_field(made, name_tok, name));
            let want = field.map_or(Want::None, |ty| self.hint(ty));
            let val = match of {
                Some(of) => self.walk(of, Cx { want, extend: cx.extend, ..Cx::NONE }),
                None => self.field_by_name(name_tok, name),
            };
            match field {
                Some(ty) => {
                    let val = self.fit(val, ty, false);
                    self.hold_for(val, own)
                }
                None => {
                    self.use_val(val);
                }
            }
        }
        let ty = made.as_ref().map(|made| made.ty);
        if let Some(base) = base
            && let Some(TyKind::Adt(adt, _)) = ty.map(|ty| self.sol.ty.kind(ty))
            && self.sol.adt(adt).is_enum
        {
            self.error(Wrong::VariantWithBase, self.first(base))
        }
        let base = base.and_then(|base| {
            let val = self.walk(base, Cx::want(ty.map_or(Want::None, Want::Is)));
            ty.map(|ty| self.fit(val, ty, false))
        });
        self.go(id);
        let val = match made {
            Some(made) => self.struct_end(made, base, first),
            None => self.error_val(),
        };
        self.done(val, first)
    }

    // Operators.

    /// `-x`, `!x`
    fn walk_sign(&mut self, id: NodeId, of: NodeId, not: bool, cx: Cx) -> Val {
        let val = self.walk(of, Cx::want(cx.want));
        self.go(id);
        let val = self.negate(val, not, self.first(id));
        self.node_done(id, val)
    }
    fn walk_deref(&mut self, id: NodeId, of: NodeId, cx: Cx) -> Val {
        let lent = self.lent.take();
        let callees = self.s.out.callees.len();
        let val = self.walk(of, Cx { hold: cx.hold, ..Cx::NONE });
        self.go(id);
        if self.sol.ty.is_raw_pointer(val.ty) {
            if lent != Some((id, Lent::Raw)) {
                self.look_at_pointer(of, val.ty, callees, self.first(id))
            }
            self.lent = lent;
            self.place_needs_unsafe(self.first(id));
        }
        let val = self.deref_of(val, self.first(id), cx.hold);
        self.node_done(id, val)
    }
    fn walk_borrow(&mut self, id: NodeId, of: NodeId, mutable: bool, double: bool, cx: Cx) -> Val {
        let mut want = Want::None;
        let behind = |this: &Self, ty: Ty| match this.sol.ty.kind(ty) {
            TyKind::Ref { to, .. } => Some(this.sol.ty.shallow(to)),
            _ => None,
        };
        // In `&[1] as &[u8]` the cast says it, too.
        let wanted = match cx.want {
            Want::Cast(ty) => Want::Is(ty),
            want => want,
        };
        let to = self.wanted(wanted).and_then(|ty| behind(self, ty));
        if let Some(to) = if double { to.and_then(|to| behind(self, to)) } else { to } {
            let is_place = matches!(
                self.node(of),
                Node::Path | Node::SelfValue | Node::Deref(_) | Node::Field { .. } | Node::Index { .. }
            );
            want = if is_place { Want::Is(to) } else { self.hint(to) };
        }
        // What `&` is taken of lives as long as this value has to: `&*&&a()`. That goes for the operand itself, and
        // for what is within it only if no `*` is between: in `&*&Some(&a())` the inner temporary ends early.
        let hold = cx.extend.or(cx.hold);
        let outer = self.s.f.diverges;
        let val = self.walk(of, Cx { want, extend: cx.extend, hold });
        self.is_unread_never(&val, outer);
        self.look_at_lent(&val, mutable, self.first(id));
        self.go(id);
        self.addr_of(val, mutable, double, hold, self.first(id))
    }
    fn walk_raw_borrow(&mut self, id: NodeId, of: NodeId, mutable: bool) -> Val {
        self.lent = Some((of, Lent::Raw));
        let outer = self.s.f.diverges;
        let val = self.walk(of, Cx::NONE);
        self.is_unread_never(&val, outer);
        (self.lent, self.spared) = (None, None);
        self.go(id);
        // Assembly names fns so.
        let is_fn = matches!(self.sol.ty.kind(val.ty), TyKind::FnDef(..));
        if !self.has_name(&val) && !is_fn && !self.sol.ty.has_error(val.ty) {
            self.error(Wrong::TemporaryRaw, self.first(of))
        }
        let val = self.borrow(val, if mutable { Borrow::RawMut } else { Borrow::RawConst }, None);
        self.node_done(id, val)
    }
    /// Is it a variable, a static or what a pointer leads to, or a part of these, and no temporary?
    fn has_name(&self, val: &Val) -> bool {
        match val.is {
            Is::Op(_) => false,
            Is::Behind(..) => true,
            Is::Place(pl) => {
                let projs = &self.s.out.projs[pl.from as usize..][..pl.len as usize];
                self.s.out.locals[pl.local.index()].name.is_some() || projs.contains(&Proj::Deref)
            }
        }
    }
    fn walk_binary(&mut self, id: NodeId, op: BinOp, sign: u32, lhs: NodeId, rhs: NodeId) -> Val {
        let lhs = self.walk(lhs, Cx::NONE);
        let b = self.binary(op, lhs, sign);
        let is_number = matches!(self.node(rhs), Node::Literal) && self.s.tape.kind(self.first(rhs)) == Kind::Int;
        let want = self.want_right(&b, is_number);
        let rhs = self.walk(rhs, Cx::want(want));
        self.go(id);
        let val = self.binary_done(b, rhs);
        self.node_done(id, val)
    }
    /// `a && b && c` is one chain: once `a` does not hold, nothing asks for `c`. rustc sees that, too, and tells what
    /// has a value then.
    fn walk_logic(&mut self, id: NodeId, and: bool, lhs: NodeId, rhs: NodeId) -> Val {
        let bool = Want::Is(self.sol.ty.plain.bool);
        let mut links = vec![(id, rhs)];
        let mut first = lhs;
        while let Node::Logic { and: other, lhs, rhs } = self.node(first)
            && other == and
        {
            links.push((first, rhs));
            first = lhs
        }
        links.reverse();
        let level = self.level();
        let mut val = self.keeping_temps(|this| this.walk(first, Cx::want(bool)));
        let mut chain = None;
        for (n, (id, rhs)) in links.iter().enumerate() {
            let is_last = n + 1 == links.len();
            let link = |this: &mut Self| {
                this.own_scope = Some(*rhs);
                this.walk(*rhs, Cx::want(bool))
            };
            val = self.logic(val, and, level, &mut chain, is_last, link);
            self.go(*id);
            val = self.node_done(*id, val)
        }
        val
    }
    fn walk_range(&mut self, id: NodeId, from: Option<NodeId>, to: Option<NodeId>, closed: bool, cx: Cx) -> Val {
        // As with the literal of a struct: if just this type is wanted, it says what the bounds have to become.
        let adt = self.range_type(from.is_some(), to.is_some(), closed);
        let bound = match self.wanted(cx.want).map(|ty| self.sol.ty.kind(ty)) {
            Some(TyKind::Adt(id, args)) if id == adt && args.len == 1 => Some(self.sol.ty.item(args, 0)),
            _ => None,
        };
        let from = from.map(|from| {
            let val = self.walk(from, Cx::want(bound.map_or(Want::None, Want::Is)));
            self.range_from(val, bound)
        });
        let want = from.map(|val| val.ty).or(bound).map_or(Want::None, Want::Is);
        let to = to.map(|to| self.walk(to, Cx::want(want)));
        self.go(id);
        let val = self.range(from, to, closed, self.first(id));
        self.node_done(id, val)
    }
    fn walk_assign(&mut self, id: NodeId, op: Option<BinOp>, sign: u32, lhs: NodeId, rhs: NodeId) -> Val {
        let begin = (self.position(), self.level_within());
        self.lent = op.is_none().then_some((lhs, Lent::Assigned));
        let is_name = matches!(self.node(lhs), Node::Path);
        let outer = self.s.f.diverges;
        let lhs = self.walk(lhs, Cx::NONE);
        if op.is_none() {
            self.is_unread_never(&lhs, outer);
        }
        if is_name
            && let Is::Place(Pl { local, len: 0, .. }) = lhs.is
            && (op.is_none() || self.is_scalar(lhs.ty))
        {
            self.s.lints.only_assigns(local)
        }
        (self.lent, self.spared) = (None, None);
        let (to, want) = self.assign(lhs, op, begin, sign);
        let rhs = self.walk(rhs, Cx::want(want));
        self.go(id);
        self.assign_done(to, rhs, self.first(id));
        let val = self.unit_val();
        self.node_done(id, val)
    }
    fn walk_cast(&mut self, id: NodeId, of: NodeId, to: Ty, sign: u32, cx: Cx) -> Val {
        let val = self.walk(of, Cx { extend: cx.extend, ..Cx::want(Want::Cast(to)) });
        self.go(id);
        let val = self.cast(val, to, sign);
        let written = self.s.written.remove(&Written::Cast(sign));
        self.tell_value(&val, written);
        self.node_done(id, val)
    }
    fn walk_question(&mut self, id: NodeId, of: NodeId, cx: Cx) -> Val {
        let val = self.walk(of, Cx::NONE);
        self.go(id);
        let is_place = !matches!(val.is, Is::Op(_));
        let mut val = self.question(val);
        // It is what an arm of a `match` gives, which becomes what is wanted.
        if self.sol.ty.is_open(val.ty)
            && let Some(ty) = self.wanted(cx.want)
        {
            val = self.fit(val, ty, false)
        }
        // It is a value, moved out of what was asked. That shows if this is a variable, and if the value lives longer
        // than the statement.
        if (is_place || cx.hold.or(cx.extend).is_some()) && matches!(val.is, Is::Place(_)) {
            val.is = Is::Op(self.use_val(val));
        }
        // rustc has two expressions here: the `match`, and what comes out of it.
        self.node_done(id, val);
        self.node_done(id, val)
    }
    fn walk_index(&mut self, id: NodeId, of: NodeId, index: NodeId, cx: Cx) -> Val {
        let val = self.walk(of, Cx { hold: cx.hold, ..Cx::NONE });
        self.jump(self.first(index));
        let is_plain = matches!(self.node(index), Node::Path | Node::Literal);
        let bracket = self.s.nodes[of].last + 1;
        let base = self.index(val, cx.hold, is_plain);
        let index = self.walk(index, Cx::NONE);
        self.go(id);
        let val = self.index_done(base, index, bracket, cx.hold);
        self.node_done(id, val)
    }
    fn walk_field(&mut self, id: NodeId, of: NodeId, name: u32, cx: Cx) -> Val {
        let lent = self.lent.take().map(|(_, how)| how);
        self.lent = lent.map(|how| (of, if how == Lent::Raw { Lent::RawField } else { how }));
        let val = self.walk(of, Cx { hold: cx.hold, ..Cx::NONE });
        self.lent = None;
        let spared = self.spared.take();
        self.go(id);
        // `r.field` goes behind references by itself.
        let mut within = self.sol.ty.shallow(val.ty);
        while let TyKind::Ref { to, .. } = self.sol.ty.kind(within) {
            within = self.sol.ty.shallow(to)
        }
        let (is_union, is_behind) = (self.is_union(within), within != self.sol.ty.shallow(val.ty));
        match (spared, lent) {
            // What is assigned is behind the field, which is read for that.
            (Some(at), Some(Lent::Assigned)) if is_behind => self.need_unsafe(at),
            (Some(at), Some(Lent::Assigned)) => self.spared = Some(at),
            (Some(at), _) if !is_union => self.need_unsafe(at),
            _ => {}
        }
        if is_union {
            match lent {
                None => self.need_unsafe(name),
                Some(Lent::Raw) => {}
                Some(Lent::Assigned | Lent::RawField) => self.spared = Some(name),
            }
        }
        let val = self.field(val, self.s.tape.tok(name), name, cx.hold);
        self.node_done(id, val)
    }

    // Calls.

    fn walk_method(&mut self, id: NodeId, receiver: NodeId, name: u32, args: NodeList, cx: Cx, own: bool) -> Val {
        let NodeAt { first, last, .. } = self.s.nodes[id];
        self.copied = None;
        let val = self.walk(receiver, Cx::NONE);
        self.copied = self.copied.filter(|_| matches!(self.node(receiver), Node::Method { .. }));
        self.jump(name + 1);
        let ty_args = self.pass_args();
        let val = Val { first, ..val };
        let is_made = |node| {
            use Node::*;
            matches!(node, Call { .. } | Method { .. } | Block | If(_) | Match { .. } | Loop { .. } | Struct { .. } | Binary { .. })
        };
        let mut made = receiver;
        // What a macro makes is within brackets that nobody sees.
        while let Node::Group(of) = self.node(made) {
            made = of
        }
        self.from_temporary = !self.in_args && is_made(self.node(made));
        let val = match self.call_method(val, self.s.tape.tok(name), ty_args, cx.want, name, last, own) {
            Some(call) => self.walk_args(call, args, None, id, own),
            None => self.args_of_nothing(args),
        };
        self.go(id);
        self.done(val, first)
    }
    fn walk_call(&mut self, id: NodeId, callee: NodeId, args: NodeList, cx: Cx, own: bool) -> Val {
        let NodeAt { first, last, .. } = self.s.nodes[id];
        // `(Some)(&x)` is `Some(&x)`.
        let within = self.without_parentheses(callee);
        let NodeAt { node, first: from, last: to } = self.s.nodes[within];
        let callee = if within != callee && matches!(node, Node::Path) && self.is_ctor(from, to + 1) {
            within
        } else {
            callee
        };
        let val = if matches!(self.node(callee), Node::Path) {
            let NodeAt { first: at, last: end, .. } = self.s.nodes[callee];
            let path = self.path_of_node(callee);
            if self.names_function(&path) {
                let wrong = self.s.errors.len();
                let named = match path {
                    // The value of a constant is called.
                    Path0::Member { self_ty, of, name, own: own_args } => match self.member(self_ty, of, name, end) {
                        Some((Member::Const(constant), source, known)) => {
                            let ty_args = self.const_args(constant, source, known);
                            let val = self.const_val(constant, ty_args);
                            let val = self.done(val, at);
                            return self.walk_call_of(val, args, id, own);
                        }
                        Some((Member::Fn(function), source, known)) => {
                            Some((function, self.fn_args(function, source, known, own_args, end)))
                        }
                        None => None,
                    },
                    _ => self.path_fn(&path, end),
                };
                let Some((function, ty_args)) = named else {
                    if self.s.errors.len() == wrong && !matches!(path, Path0::Member { .. }) {
                        self.error(Wrong::NotCallable, first)
                    }
                    return self.args_of_nothing(args);
                };
                let args = self.without_constants(function, ty_args, args);
                let call = self.call_fn(function, ty_args, cx.want, first, (first, last));
                // rustc: only what is named as a constructor makes temporaries live longer.
                let extend = cx
                    .extend
                    .filter(|_| !matches!(path, Path0::Def(_, PathArgs { by_type: true, .. })));
                let val = self.walk_args(call, args, extend, id, own);
                return self.done(val, first);
            }
            let val = self.path_val(path, at);
            self.done(val, at)
        } else {
            self.walk(callee, Cx::NONE)
        };
        self.walk_call_of(val, args, id, own)
    }
    /// The call `id` of a value.
    fn walk_call_of(&mut self, val: Val, args: NodeList, id: NodeId, own: bool) -> Val {
        let NodeAt { first, last, .. } = self.s.nodes[id];
        let call = self.call_value(val, args.len(), last);
        let val = self.walk_args(call, args, None, id, own);
        self.done(val, first)
    }
    /// `f(a, 4)` for `f::<4>(a)`: takes the constants out of the arguments.
    fn without_constants(&mut self, id: FnId, ty_args: crate::types::Tys, args: NodeList) -> NodeList {
        let func = self.sol.func(id);
        let places = &func.consts_as_args;
        if places.is_empty() || args.len() as usize != func.params.len() + places.len() {
            return args;
        }
        let kinds = func.generics.kinds.iter().enumerate();
        let params: Vec<usize> = kinds.filter(|(_, kind)| **kind == ParamKind::Const).map(|(n, _)| n).collect();
        let back = self.at;
        let list = self.s.nodes.begin_list();
        for n in 0..args.len() {
            let arg = self.s.nodes.nth(args, n);
            let param = places.iter().position(|place| *place == n).and_then(|place| params.get(place));
            let Some(&param) = param else {
                self.s.nodes.put_in_list(arg);
                continue;
            };
            let NodeAt { first, last, .. } = self.s.nodes[arg];
            self.jump(first);
            let of = func.generics.const_type(param);
            let value = self.with_types_to(Some(last + 1), |types| types.constant_up_to(of, last as usize + 1));
            let is = self.sol.ty.item(ty_args, param as u32);
            self.sol.ty.unify(is, value);
        }
        self.jump(back);
        self.s.nodes.end_list(list)
    }
    fn without_parentheses(&self, mut id: NodeId) -> NodeId {
        while let Node::Group(of) = self.node(id) {
            id = of
        }
        id
    }
    /// A unit struct or variant. It is no function, but its value may be called by its impl of `Fn`.
    fn is_whole_value(&mut self, path: &Path0) -> bool {
        let (adt, variant) = match path {
            Path0::Def(Def::Adt(adt), _) => (*adt, 0),
            Path0::Def(Def::Variant(adt, variant), _) => (*adt, *variant),
            _ => return false,
        };
        let item = self.sol.adt(adt);
        item.variants
            .get(variant as usize)
            .is_some_and(|variant| variant.shape == Shape::Unit)
    }
    /// A path that is called, and is no value that can be.
    fn names_function(&mut self, path: &Path0) -> bool {
        let is_value = matches!(
            path,
            Path0::Local(_) | Path0::Missing | Path0::Error | Path0::Def(Def::Const(_) | Def::ConstParam(_), _)
        );
        !is_value && !self.is_whole_value(path)
    }

    /// The closure that an argument is, in brackets or not.
    fn closure_in(&self, id: NodeId) -> Option<(NodeId, ClosureNode)> {
        match self.node(id) {
            Node::Closure(closure) => Some((id, closure)),
            Node::Group(of) => self.closure_in(of),
            _ => None,
        }
    }
    /// Arguments that are no closures come first, as in rustc.
    fn walk_args(&mut self, mut call: Call, args: NodeList, extend: Option<ScopeNo>, id: NodeId, own: bool) -> Val {
        call.own = own;
        let extend = extend.filter(|_| matches!(call.to, To::Make { .. }));
        let nth = |this: &Self, n: u32| this.s.nodes.nth(args, n);
        let last_other = (0..args.len()).rev().find(|n| self.closure_in(nth(self, *n)).is_none());
        let mut later = Vec::new();
        let mut settled = false;
        let in_args = std::mem::replace(&mut self.in_args, true);
        for n in 0..args.len() {
            let arg = nth(self, n);
            let is_closure = self.closure_in(arg).is_some();
            if is_closure && last_other.is_some_and(|last| last > n) {
                self.jump(self.first(arg));
                let is_async = self.closure_in(arg).is_some_and(|(_, node)| node.is_async);
                let (closure, val) = self.reserve_closure(is_async);
                self.hold(val);
                call.given += 1;
                later.push(LateArg { n, arg, closure });
                continue;
            }
            if is_closure && !settled {
                self.sol.settle();
                settled = true;
            }
            let want = self.arg_want(&call, n);
            let val = self.walk(arg, Cx { want, extend, ..Cx::NONE });
            self.arg(&mut call, n, val);
        }
        self.walk_late_args(&mut call, later);
        self.in_args = in_args;
        self.go(id);
        self.call_done(call)
    }
    fn walk_late_args(&mut self, call: &mut Call, later: Vec<LateArg>) {
        if later.is_empty() {
            return;
        }
        self.sol.settle();
        let base = self.s.f.waits.len() - call.given as usize;
        for LateArg { n, arg, closure } in later {
            let want = self.arg_want(call, n);
            let (id, node) = self.closure_in(arg).expect("it was one before");
            let val = self.walk_closure(closure, id, node, want);
            self.go(arg);
            let val = self.node_done(arg, val);
            self.late_closure(call, n, base + n as usize, val);
        }
    }
    /// The arguments of a call that is wrong.
    fn args_of_nothing(&mut self, args: NodeList) -> Val {
        for i in 0..args.len() {
            let val = self.walk(self.s.nodes.nth(args, i), Cx::NONE);
            self.use_val(val);
        }
        self.error_val()
    }

    fn walk_new_closure(&mut self, id: NodeId, node: ClosureNode, cx: Cx) -> Val {
        self.jump(self.first(id));
        let (closure, made) = self.reserve_closure(node.is_async);
        let val = self.walk_closure(closure, id, node, cx.want);
        self.node_done(id, Val { ty: val.ty, ..made })
    }
    fn walk_closure(&mut self, closure: ClosureId, id: NodeId, node: ClosureNode, want: Want) -> Val {
        let first = self.first(id);
        self.jump(first);
        self.begin_closure(closure, first, node.is_move, want);
        let (pats, tys): (Vec<PatId>, Vec<Option<Ty>>) = self.s.nodes.params(node.params).iter().copied().unzip();
        self.names_differ(&pats);
        let outer = LocalId::new(self.s.out.locals.len());
        let ret = if node.is_async { None } else { node.ret };
        let mut want = self.closure_params(closure, &pats, &tys, ret, !node.is_async);
        let block = node.is_async.then(|| {
            let returns = self.returns_of_async(closure, node.ret);
            let ways = self.async_block(returns);
            let block = self.reserve_coroutine(first, &ways);
            self.gives_async(closure, block.0);
            self.sig_of_async(closure, block.1.ty);
            let takes = if node.is_move {
                Takes::ByValueIfAny
            } else {
                Takes::AsUsed
            };
            want = self.begin_coroutine(block.0, first, takes, ways);
            self.take_closure_params(outer, &pats);
            block
        });
        let written = self.s.written.remove(&Written::Result(first));
        self.tell_result(written);
        self.own_scope = Some(node.body);
        let mut val = self.ready(node.body, Cx::want(want));
        self.go(id);
        if let Some((block, made)) = block {
            self.end_closure(block, val);
            val = made
        }
        let val = self.end_closure(closure, val);
        self.closure_fact(closure, first);
        val
    }

    fn walk_coroutine(&mut self, id: NodeId, node: ClosureNode, is_static: bool) -> Val {
        let first = self.first(id);
        self.jump(first);
        let params = self.s.nodes.params(node.params).to_vec();
        if params.len() > 1 {
            self.error(Wrong::CoroutineParams, first)
        }
        let resume = match params.first() {
            Some((_, Some(ty))) => *ty,
            Some((_, None)) => self.sol.ty.var(),
            None => self.sol.ty.plain.unit,
        };
        let ways = Ways {
            kind: CoroutineKind::Coroutine,
            is_movable: !is_static,
            resume,
            yields: self.sol.ty.var(),
            returns: node.ret.unwrap_or_else(|| self.sol.ty.var()),
        };
        let (closure, made) = self.reserve_coroutine(first, &ways);
        let want = self.begin_coroutine(closure, first, Takes::of(node.is_move), ways);
        if let (Some((pat, _)), Some(brought)) = (params.first(), self.first_brought()) {
            self.take_closure_params(brought, &[*pat]);
        }
        self.own_scope = Some(node.body);
        let val = self.ready(node.body, Cx::want(want));
        self.go(id);
        self.end_closure(closure, val);
        self.node_done(id, made)
    }
    fn walk_async(&mut self, id: NodeId, kind: CoroutineKind, is_move: bool, block: u32) -> Val {
        let first = self.first(id);
        self.jump(first);
        let ty = self.sol.ty.var();
        let ways = match kind {
            CoroutineKind::Async => self.async_block(ty),
            _ => self.gen_block(kind, ty),
        };
        let (closure, made) = self.reserve_coroutine(first, &ways);
        let want = self.begin_coroutine(closure, first, Takes::of(is_move), ways);
        self.jump(block);
        let val = self.block(want, None);
        self.go(id);
        self.end_closure(closure, val);
        self.node_done(id, made)
    }

    fn walk_const_block(&mut self, id: NodeId, block: NodeId, want: Want) -> Val {
        let first = self.first(id);
        self.jump(first);
        let constant = self.begin_const_block(first);
        self.go(block);
        let val = self.ready(block, Cx { extend: self.s.f.forever, ..Cx::want(want) });
        self.go(id);
        let val = self.end_const_block(constant, val);
        self.node_done(id, val)
    }

    // Ways out.

    fn walk_return(&mut self, id: NodeId, of: Option<NodeId>) -> Val {
        let first = self.first(id);
        let want = self.return_want();
        let val = of.map(|of| self.walk(of, Cx::want(want)));
        self.return_(val, first);
        self.go(id);
        self.never(first)
    }
    fn walk_break(&mut self, id: NodeId, name: Option<u32>, of: Option<NodeId>) -> Val {
        let first = self.first(id);
        self.jump(first + 1);
        let target = self.break_target(self.name_at(name), first);
        let val = of.map(|of| {
            let want = target.map_or(Want::None, |n| self.break_want(n));
            self.walk(of, Cx::want(want))
        });
        self.break_to(target, val, first);
        self.go(id);
        self.never(first)
    }
    fn walk_continue(&mut self, id: NodeId, name: Option<u32>) -> Val {
        let first = self.first(id);
        self.go(id);
        self.continue_(self.name_at(name), first);
        self.never(first)
    }

    // Loops.

    fn walk_loop(&mut self, id: NodeId, name: Option<u32>, block: u32, cx: Cx) -> Val {
        let outer = self.s.f.diverges;
        self.jump(block);
        self.begin_loop(self.name_at(name), Some(cx.want));
        self.loop_body(block);
        let val = self.end_loop(outer);
        self.loop_done(id, val)
    }
    fn walk_while(&mut self, id: NodeId, name: Option<u32>, conds: NodeList, block: u32) -> Val {
        let outer = self.s.f.diverges;
        self.begin_loop(self.name_at(name), None);
        let mut cond = self.open_cond();
        self.in_condition(true);
        self.walk_conds(&mut cond, conds, "`while let` pattern");
        self.in_condition(false);
        self.warn_unreached(block, "block in `if` or `while` expression");
        self.loop_body(block);
        let val = self.end_while(cond, outer);
        self.loop_done(id, val)
    }
    fn in_condition(&mut self, is: bool) {
        self.s.f.breaks.last_mut().expect("the loop has begun").in_condition = is
    }
    fn walk_for(&mut self, id: NodeId, name: Option<u32>, pat: PatId, of: NodeId, block: u32) -> Val {
        let outer = self.s.f.diverges;
        let val = self.walk(of, Cx::NONE);
        let names = self.names_len();
        self.jump(block);
        self.begin_for(self.name_at(name), pat, val);
        self.loop_body(block);
        self.forget_names(names);
        let val = self.end_for(outer);
        self.loop_done(id, val)
    }
    fn walk_labeled(&mut self, id: NodeId, name: u32, block: u32, cx: Cx) -> Val {
        let outer = self.s.f.diverges;
        self.jump(block);
        self.begin_labeled(self.name_at(Some(name)), cx.want);
        let val = self.block(cx.want, cx.extend);
        let val = self.end_labeled(val, outer);
        self.loop_done(id, val)
    }
    /// `{ let v = { .. }; Try::from_output(v) }`, which a `?` within leaves.
    fn walk_try(&mut self, id: NodeId, block: u32, cx: Cx) -> Val {
        let outer = self.s.f.diverges;
        self.jump(block);
        let ty = match self.any_wanted(cx.want) {
            Some(ty) => ty,
            None => self.sol.ty.var(),
        };
        let of = self.sol.lang.try_;
        let output = self.sol.trait_assoc(of, 0);
        let args = self.sol.ty.make_list(&[ty]);
        let output = self.sol.norm(output, args);
        self.flush();
        self.begin_try(ty);
        let val = self.block(Want::Is(output), cx.extend);
        let val = self.fit(val, output, false);
        self.hold(val);
        let val = self.call_lang(of, 0, &[ty], 1, ty);
        let val = self.end_labeled(val, outer);
        self.loop_done(id, val)
    }
    fn loop_done(&mut self, id: NodeId, val: Val) -> Val {
        let NodeAt { first, last, .. } = self.s.nodes[id];
        self.go(id);
        if self.sol.ty.kind(val.ty) == TyKind::Never {
            self.s.f.diverges = true
        }
        Val { first, last, ..val }
    }

    // Branches.

    /// `what`: what a `let` is that is all of the condition.
    fn walk_conds(&mut self, cond: &mut Cond, conds: NodeList, what: &'static str) {
        for i in 0..conds.len() {
            let id = self.s.nodes.nth(conds, i);
            if let Node::Let { pat, of } = self.node(id) {
                let outer = self.s.f.diverges;
                let mut val = self.walk(of, Cx::NONE);
                if self.surely_reads(pat) || !self.is_unread_never(&val, outer) {
                    val = self.of_any(val)
                }
                self.cond_let(cond, pat, val);
                if conds.len() == 1 && self.takes_all(pat) {
                    self.note_lint(crate::lints::Lint::Irrefutable(what), self.first(id))
                }
            } else {
                self.walk_cond(cond, id, true);
            }
            if i > 0 {
                self.go(id);
                self.cond_fact(self.first(self.s.nodes.nth(conds, 0)));
            }
        }
    }
    /// Goes on if the condition is as `wanted`, else to where `cond` fails. `!`, `&&` and `||` are no values here but
    /// ways, so that in `if !(a && { x = 3; true }) { return } x` it is known that `x` has a value. rustc:
    /// `then_else_break`.
    fn walk_cond(&mut self, cond: &mut Cond, id: NodeId, wanted: bool) {
        let mut inner = id;
        while let Node::Group(of) = self.node(inner) {
            inner = of
        }
        let is_way = |this: &Self, mut of: NodeId| loop {
            match this.node(of) {
                Node::Group(inner) | Node::Not(inner) => of = inner,
                node => return matches!(node, Node::Logic { .. }),
            }
        };
        match self.node(inner) {
            Node::Not(of) if is_way(self, of) => self.walk_cond(cond, of, !wanted),
            Node::Logic { and, lhs, rhs } if and == wanted => {
                self.walk_cond(cond, lhs, wanted);
                let diverges = self.s.f.diverges;
                self.walk_cond(cond, rhs, wanted);
                self.s.f.diverges = diverges
            }
            Node::Logic { lhs, rhs, .. } => {
                // The left side alone may decide that it is as wanted.
                let mut left = cond.part();
                self.walk_cond(&mut left, lhs, !wanted);
                let diverges = self.s.f.diverges;
                self.walk_cond(cond, rhs, wanted);
                self.s.f.diverges = diverges;
                self.part_fails_here(left)
            }
            _ => {
                self.open_scope();
                self.own_scope = Some(id);
                let val = self.walk(id, Cx::want(Want::Is(self.sol.ty.plain.bool)));
                return self.cond_bool(cond, val, wanted);
            }
        }
        self.go(id);
        let val = self.value(self.sol.ty.plain.bool, Operand::NOTHING);
        self.node_done(id, val);
    }
    fn walk_if(&mut self, id: NodeId, branches: NodeList, cx: Cx) -> Val {
        let first = self.first(id);
        let (mut merge, want) = self.arms(cx.want);
        // By branch: whether its condition and its block never end.
        let mut diverges = Vec::new();
        let outer = self.s.f.diverges;
        let mut end = merge.end;
        // Of each scope that an `else` opened, where its end is, if that is not the end of its values.
        let mut ends: Vec<Option<LabelId>> = Vec::new();
        // rustc finds one type for `if b {..} else {..}` first and then for that and `a` in `if a {..} else if b ..`.
        // Here the values come from the left; one that does not go with those before it waits for the rest. Before 2024
        // each `else` leaves a scope, so there all wait.
        let mut apart: Vec<(usize, Merge)> = Vec::new();
        for i in 0..branches.len() {
            let NodeAt { node, first: open, .. } = self.s.nodes[self.s.nodes.nth(branches, i)];
            let Node::Branch { conds, block } = node else {
                self.jump(open);
                let val = self.block_apart(want, cx.extend);
                self.merge_value(apart.last_mut().map_or(&mut merge, |(_, rest)| rest), val);
                break;
            };
            // What stands behind `else` has temporaries of its own, which end on both ways.
            let is_before_2024 = self.is_before_2024(first);
            if i > 0 && is_before_2024 {
                self.open_scope();
                if !matches!(want, Want::Is(_)) {
                    let of_rest = self.sol.ty.var();
                    let rest = self.merge(of_rest);
                    end = rest.end;
                    ends.push(None);
                    apart.push((ends.len(), rest));
                } else {
                    end = self.label();
                    ends.push(Some(end));
                }
            }
            let mut cond = self.open_cond();
            self.pass_temps_on(1, first);
            self.s.f.diverges = false;
            self.walk_conds(&mut cond, conds, "`if let` pattern");
            self.warn_unreached(block, "block in `if` or `while` expression");
            let cond_diverges = std::mem::replace(&mut self.s.f.diverges, false);
            self.s.f.told_unreached = false;
            self.jump(block);
            let val = self.block_apart(want, cx.extend);
            let now = apart.last_mut().map_or(&mut merge, |(_, rest)| rest);
            if i == 0 || i + 1 == branches.len() || is_before_2024 {
                self.merge_value(now, val)
            } else if let Err(val) = self.try_merge(now, val) {
                let of_rest = self.sol.ty.var();
                let mut rest = self.merge(of_rest);
                self.merge_value(&mut rest, val);
                apart.push((0, rest));
            }
            if !is_before_2024 || !matches!(want, Want::Is(_)) {
                end = apart.last().map_or(&merge, |(_, rest)| rest).end
            }
            diverges.push((cond_diverges, self.s.f.diverges));
            self.close_cond(cond, end);
            self.s.f.diverges = false;
            if i + 1 == branches.len() {
                self.no_else(apart.last_mut().map_or(&mut merge, |(_, rest)| rest), first)
            }
        }
        // The rest ends with the scope of the `else` that it began in.
        for depth in (0..=ends.len()).rev() {
            if let Some(Some(end)) = depth.checked_sub(1).map(|i| ends[i]) {
                self.put(end)
            }
            while let Some((_, rest)) = apart.pop_if(|(began, _)| *began == depth) {
                let val = self.merge_done(rest);
                self.merge_value(apart.last_mut().map_or(&mut merge, |(_, rest)| rest), val);
            }
            if depth > 0 {
                self.close_scope()
            }
        }
        let last = self.s.f.diverges;
        let all = diverges.iter().rev().fold(last, |rest, (cond, then)| *cond || *then && rest);
        self.go(id);
        let val = self.merge_done(merge);
        // Each `if` behind an `else` is an expression, too.
        for i in 1..branches.len() {
            let branch = self.s.nodes.nth(branches, i);
            if matches!(self.node(branch), Node::Branch { .. }) {
                self.node_done(branch, val);
            }
        }
        self.s.f.diverges = outer || all;
        self.done(val, first)
    }

    fn arm_node(&self, arms: NodeList, i: u32) -> (PatId, Guard, NodeId) {
        match self.node(self.s.nodes.nth(arms, i)) {
            Node::Arm { pat, guard, body } => (pat, guard, body),
            _ => unreachable!("a match has only arms"),
        }
    }
    fn walk_match(&mut self, id: NodeId, of: NodeId, arms: NodeList, cx: Cx) -> Val {
        let first = self.first(id);
        let outer = self.s.f.diverges;
        let mut of = self.walk(of, Cx::NONE);
        let is_unread = !(0..arms.len()).all(|i| self.surely_reads(self.arm_node(arms, i).0)) && self.is_unread_never(&of, outer);
        if !is_unread && arms.len() > 0 && !(0..arms.len()).any(|i| self.binds_by_ref(self.arm_node(arms, i).0)) {
            of = self.of_any(of)
        }
        let Some(mut m) = self.match_begin(of, cx.want, arms.len() == 0) else {
            self.go(id);
            return self.never(first);
        };
        // The patterns may tell a type that is open: then all of them are looked at before the first arm.
        let open = self.sol.ty.has_open(m.ty);
        let names = self.names_len();
        if open {
            for i in 0..arms.len() {
                let (pat, ..) = self.arm_node(arms, i);
                self.arm_pattern(&mut m, pat);
                self.forget_names(names);
            }
        }
        for i in 0..arms.len() {
            let (pat, guard, body) = self.arm_node(arms, i);
            self.jump(self.first(self.s.nodes.nth(arms, i)));
            if open {
                self.declare_names(pat)
            } else {
                self.arm_pattern(&mut m, pat)
            }
            let mut arm = self.arm_begin(&mut m, pat, !matches!(guard, Guard::None));
            if let Guard::Conds(conds) = guard {
                let mut cond = self.conds_begin(&mut arm);
                self.walk_conds(&mut cond, conds, "`if let` guard pattern");
                self.conds_hold(&m, &mut arm);
                let val = self.ready(body, Cx { want: m.want, extend: cx.extend, ..Cx::NONE });
                self.guarded_arm_end(&mut m, arm, cond, val);
                self.forget_names(names);
                continue;
            }
            if let Guard::Value(guard) = guard {
                self.guard_begin(&mut arm);
                self.own_scope = Some(guard);
                let val = self.walk(guard, Cx::want(Want::Is(self.sol.ty.plain.bool)));
                self.guard_end(&m, &mut arm, val);
            }
            self.arm_body(&m, &mut arm);
            let val = self.ready(body, Cx { want: m.want, extend: cx.extend, ..Cx::NONE });
            self.arm_end(&mut m, val);
            self.forget_names(names);
        }
        self.go(id);
        let val = self.match_done(m);
        self.done(val, first)
    }

    // `(a, b) = ..`

    /// On the left of a `=`: something that takes a value apart, and no place.
    fn is_pattern(&mut self, id: NodeId) -> bool {
        let NodeAt { node, first, last } = self.s.nodes[id];
        match node {
            Node::Tuple(_) | Node::Array(_) | Node::Unit | Node::Struct { .. } => true,
            Node::Path => self.s.tape.kind(first) == Kind::Underscore || self.is_unit_ctor(first, last + 1),
            Node::Group(of) => self.is_dots(of) || self.is_pattern(of),
            Node::Call { callee, .. } => {
                let NodeAt { node, first, last } = self.s.nodes[callee];
                matches!(node, Node::Path) && self.is_ctor(first, last + 1)
            }
            _ => false,
        }
    }
    /// `..`
    fn is_dots(&self, id: NodeId) -> bool {
        matches!(self.node(id), Node::Range { from: None, to: None, closed: false })
    }
    /// `(a, b.c) = value` is `{ let (x, y) = value; a = x; b.c = y; }`: all of the value is taken apart before anything
    /// is written, and the rest of it is dropped before that, too.
    fn take_apart(&mut self, id: NodeId, lhs: NodeId, rhs: NodeId) -> Val {
        let mut places = Vec::new();
        let pat = self.pattern_of(lhs, &mut places);
        let names = self.names_len();
        self.open_scope();
        let block = self.scope();
        self.open_scope();
        let rhs = self.walk(rhs, Cx { extend: Some(block), ..Cx::NONE });
        let rhs = self.init_of_any(rhs);
        let home = ScopeNo::new(self.scope().index() - 1);
        self.let_value(pat, rhs, None, PatOf::Assign, home);
        self.forget_names(names);
        let locals = self.pattern_names(pat);
        for (place, (_, local)) in places.into_iter().zip(locals) {
            self.open_scope();
            let (lhs, start) = match place {
                Taker::Place(node) => {
                    let lhs = self.walk(node, Cx::NONE);
                    self.go(node);
                    (lhs, self.first(node))
                }
                Taker::Field(name) => (self.field_by_name(self.s.tape.tok(name), name), name),
            };
            let val = self.local_val(local);
            self.give_place(lhs, val, start);
            self.close_scope();
        }
        self.close_scope();
        self.go(id);
        let val = self.unit_val();
        self.node_done(id, val)
    }
    /// The pattern that the left side is. `places`: what stands where the pattern has names, in order.
    fn pattern_of(&mut self, id: NodeId, places: &mut Vec<Taker>) -> PatId {
        let NodeAt { node, first, last } = self.s.nodes[id];
        match node {
            Node::Range { from: None, to: None, closed: false } => self.pattern_word(true, first),
            Node::Path if self.s.tape.kind(first) == Kind::Underscore => self.pattern_word(false, first),
            Node::Group(of) if self.is_dots(of) => {
                let rest = self.pattern_word(true, first);
                self.pattern_items(true, &[rest], first)
            }
            Node::Group(of) if self.is_pattern(of) => self.pattern_of(of, places),
            Node::Unit => self.pattern_items(true, &[], first),
            Node::Tuple(list) | Node::Array(list) => {
                let items = self.patterns_of(list, places);
                self.pattern_items(matches!(node, Node::Tuple(_)), &items, first)
            }
            Node::Path if self.is_unit_ctor(first, last + 1) => {
                let path = self.path_of_node(id);
                self.pattern_ctor(path, None, first)
            }
            Node::Call { callee, args } if self.is_pattern(id) => {
                let items = self.patterns_of(args, places);
                let path = self.path_of_node(callee);
                self.pattern_ctor(path, Some(&items), first)
            }
            Node::Struct { fields, base } => {
                if let Some(base) = base {
                    self.error(Wrong::Syntax, self.first(base))
                }
                let mut items = Vec::new();
                for i in 0..fields.len() {
                    let Node::Init { name, of } = self.node(self.s.nodes.nth(fields, i)) else {
                        unreachable!("a struct has only these")
                    };
                    let item = match of {
                        Some(of) => self.pattern_of(of, places),
                        None => {
                            places.push(Taker::Field(name));
                            self.pattern_place(places.len(), name)
                        }
                    };
                    items.push((self.s.tape.tok(name), item));
                }
                self.jump(first);
                let path = self.inside(|this| this.read_path());
                let rest = self.s.tape.kind(last - 1) == Kind::DotDot;
                self.pattern_struct(path, &items, rest, first)
            }
            _ => {
                places.push(Taker::Place(id));
                self.pattern_place(places.len(), first)
            }
        }
    }
    fn patterns_of(&mut self, list: NodeList, places: &mut Vec<Taker>) -> Vec<PatId> {
        (0..list.len())
            .map(|i| self.pattern_of(self.s.nodes.nth(list, i), places))
            .collect()
    }
}
