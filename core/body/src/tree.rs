//! Walks the tree of a statement: gives types, writes code. What each construct means is in `sem.rs` and `flow.rs`;
//! here is what order its parts are taken in, and what is wanted of each.

use crate::check::*;
use crate::code::*;
use crate::door::Door;
use crate::emit::*;
use crate::flow::Cond;
use crate::items::*;
use crate::nodes::*;
use crate::parse::Tight;
use crate::pat::PatId;
use crate::path::{Path0, PathArgs};
use crate::problem::Wrong;
use crate::sem::{Call, To};
use crate::token::Kind;
use crate::told::Written;
use crate::types::{Ty, TyKind};
use crate::walk::Cx;

/// A closure among arguments that is walked after the others.
struct LateArg {
    n: u32,
    arg: NodeId,
    closure: ClosureId,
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
        if is_value {
            // Between the two is the scope of the block.
            self.pass_temps_on(2, start)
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
        let val = self.ready(node, cx);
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

    fn node(&self, id: NodeId) -> Node {
        self.s.nodes[id].node
    }
    fn first(&self, id: NodeId) -> u32 {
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
        tok.map(|at| LoopName { sym: self.s.tape.tok(at).sym, mark: self.s.tape.tok(at).mark, at })
    }

    /// Walks an expression where pieces of code may be put in another order.
    fn ready(&mut self, id: NodeId, cx: Cx) -> Val {
        if let Node::Assign { op, lhs, rhs, .. } = self.node(id) {
            if op.is_none() && self.is_pattern(lhs) || self.s.tape.kind(self.first(lhs)) == Kind::Underscore {
                return self.take_apart(id, lhs, rhs);
            }
            self.flush_waits();
            self.end_label();
        }
        self.walk(id, cx)
    }

    fn walk(&mut self, id: NodeId, cx: Cx) -> Val {
        // Asked now, as nodes within it may be all of scopes of their own.
        let own = self.own_scope.take() == Some(id);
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
            Node::Assign { op, sign, lhs, rhs } => self.walk_assign(id, op, sign, lhs, rhs),
            Node::Cast { of, to, sign } => self.walk_cast(id, of, to, sign, cx),
            Node::Question(of) => self.walk_question(id, of),
            Node::Index { of, index } => self.walk_index(id, of, index, cx),
            Node::Field { of, name } => self.walk_field(id, of, name, cx),
            Node::Method { receiver, name, args } => self.walk_method(id, receiver, name, args, cx, own),
            Node::Call { callee, args } => self.walk_call(id, callee, args, cx, own),
            Node::Closure(closure) => self.walk_new_closure(id, closure, cx),
            Node::Struct { fields, base } => self.walk_struct(id, fields, base, cx, own),
            Node::Return(of) => self.walk_return(id, of),
            Node::Break { name, of } => self.walk_break(id, name, of),
            Node::Continue { name } => self.walk_continue(id, name),
            Node::If(branches) => self.walk_if(id, branches, cx),
            Node::Match { of, arms } => self.walk_match(id, of, arms, cx),
            Node::Loop { name, block } => self.walk_loop(id, name, block, cx),
            Node::While { name, conds, block } => self.walk_while(id, name, conds, block),
            Node::For { name, pat, of, block } => self.walk_for(id, name, pat, of, block),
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
        let val = self.block(cx.want, cx.extend);
        Val { first, last, ..val }
    }
    fn walk_group(&mut self, id: NodeId, of: NodeId, cx: Cx, own: bool) -> Val {
        let NodeAt { first, last, .. } = self.s.nodes[id];
        self.own_scope = own.then_some(of);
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
        let of = self.item_wanted(cx.want);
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
        let path = self.read_path();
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
        let val = self.walk(of, Cx { hold: cx.hold, ..Cx::NONE });
        self.go(id);
        let val = self.deref_of(val, self.first(id), cx.hold);
        self.node_done(id, val)
    }
    fn walk_borrow(&mut self, id: NodeId, of: NodeId, mutable: bool, double: bool, cx: Cx) -> Val {
        let mut want = Want::None;
        if !double
            && let Some(ty) = self.wanted(cx.want)
            && let TyKind::Ref { to, .. } = self.sol.ty.kind(ty)
        {
            let to = self.sol.ty.shallow(to);
            let is_place = matches!(
                self.node(of),
                Node::Path | Node::SelfValue | Node::Deref(_) | Node::Field { .. } | Node::Index { .. }
            );
            want = if is_place { Want::Is(to) } else { self.hint(to) };
        }
        // What `&` is taken of lives as long as this value has to: `&*&&a()`. That goes for the operand itself, and
        // for what is within it only if no `*` is between: in `&*&Some(&a())` the inner temporary ends early.
        let hold = cx.extend.or(cx.hold);
        let val = self.walk(of, Cx { want, extend: cx.extend, hold });
        self.go(id);
        self.addr_of(val, mutable, double, hold, self.first(id))
    }
    fn walk_raw_borrow(&mut self, id: NodeId, of: NodeId, mutable: bool) -> Val {
        let val = self.walk(of, Cx::NONE);
        self.go(id);
        let val = self.borrow(val, if mutable { Borrow::RawMut } else { Borrow::RawConst }, None);
        self.node_done(id, val)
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
        let of = match self.wanted(cx.want).map(|ty| self.sol.ty.kind(ty)) {
            Some(TyKind::Adt(_, args)) if args.len == 1 => Want::Is(self.sol.ty.item(args, 0)),
            _ => Want::None,
        };
        let from = from.map(|from| {
            let val = self.walk(from, Cx::want(of));
            self.range_from(val)
        });
        let want = from.map_or(Want::None, |val| Want::Is(val.ty));
        let to = to.map(|to| self.walk(to, Cx::want(want)));
        self.go(id);
        let val = self.range(from, to, closed, self.first(id));
        self.node_done(id, val)
    }
    fn walk_assign(&mut self, id: NodeId, op: Option<BinOp>, sign: u32, lhs: NodeId, rhs: NodeId) -> Val {
        let begin = self.position();
        let lhs = self.walk(lhs, Cx::NONE);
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
    fn walk_question(&mut self, id: NodeId, of: NodeId) -> Val {
        let val = self.walk(of, Cx::NONE);
        self.go(id);
        let val = self.question(val);
        // rustc has two expressions here: the `match`, and what comes out of it.
        self.node_done(id, val);
        self.node_done(id, val)
    }
    fn walk_index(&mut self, id: NodeId, of: NodeId, index: NodeId, cx: Cx) -> Val {
        let val = self.walk(of, Cx { hold: cx.hold, ..Cx::NONE });
        self.jump(self.first(index));
        let base = self.index(val, cx.hold);
        let index = self.walk(index, Cx::NONE);
        self.go(id);
        let val = self.index_done(base, index, cx.hold);
        self.node_done(id, val)
    }
    fn walk_field(&mut self, id: NodeId, of: NodeId, name: u32, cx: Cx) -> Val {
        let val = self.walk(of, Cx { hold: cx.hold, ..Cx::NONE });
        self.go(id);
        let val = self.field(val, self.s.tape.tok(name), name, cx.hold);
        self.node_done(id, val)
    }

    // Calls.

    fn walk_method(&mut self, id: NodeId, receiver: NodeId, name: u32, args: NodeList, cx: Cx, own: bool) -> Val {
        let NodeAt { first, last, .. } = self.s.nodes[id];
        let val = self.walk(receiver, Cx::NONE);
        self.jump(name + 1);
        let ty_args = self.pass_args();
        let val = Val { first, ..val };
        let val = match self.call_method(val, self.s.tape.tok(name), ty_args, cx.want, name, last, own) {
            Some(call) => self.walk_args(call, args, None, id, own),
            None => self.args_of_nothing(args),
        };
        self.go(id);
        self.done(val, first)
    }
    fn walk_call(&mut self, id: NodeId, callee: NodeId, args: NodeList, cx: Cx, own: bool) -> Val {
        let NodeAt { first, last, .. } = self.s.nodes[id];
        let val = if matches!(self.node(callee), Node::Path) {
            let NodeAt { first: at, last: end, .. } = self.s.nodes[callee];
            let path = self.path_of_node(callee);
            if self.names_function(&path) {
                let wrong = self.s.errors.len();
                let Some((function, ty_args)) = self.path_fn(&path, end) else {
                    if self.s.errors.len() == wrong && !matches!(path, Path0::Member { .. }) {
                        self.error(Wrong::NotCallable, first)
                    }
                    return self.args_of_nothing(args);
                };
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
        let call = self.call_value(val, args.len(), last);
        let val = self.walk_args(call, args, None, id, own);
        self.done(val, first)
    }
    /// A path that is called, and is no value that can be.
    fn names_function(&self, path: &Path0) -> bool {
        let is_value = matches!(
            path,
            Path0::Local(_) | Path0::Missing | Path0::Error | Path0::Def(Def::Const(_) | Def::ConstParam(_), _)
        );
        !is_value && !self.is_const_member(path)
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
        for n in 0..args.len() {
            let arg = nth(self, n);
            let is_closure = self.closure_in(arg).is_some();
            if is_closure && last_other.is_some_and(|last| last > n) {
                self.jump(self.first(arg));
                let (closure, val) = self.reserve_closure();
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
        let (closure, made) = self.reserve_closure();
        let val = self.walk_closure(closure, id, node, cx.want);
        self.node_done(id, Val { ty: val.ty, ..made })
    }
    fn walk_closure(&mut self, closure: ClosureId, id: NodeId, node: ClosureNode, want: Want) -> Val {
        let first = self.first(id);
        self.jump(first);
        self.begin_closure(closure, first, node.is_move, want);
        let (pats, tys): (Vec<PatId>, Vec<Option<Ty>>) = self.s.nodes.params(node.params).iter().copied().unzip();
        let want = self.closure_params(closure, &pats, &tys, node.ret);
        let written = self.s.written.remove(&Written::Result(first));
        self.tell_result(written);
        self.own_scope = Some(node.body);
        let val = self.ready(node.body, Cx::want(want));
        self.go(id);
        let val = self.end_closure(closure, val);
        self.closure_fact(closure, first);
        val
    }

    // Ways out.

    fn walk_return(&mut self, id: NodeId, of: Option<NodeId>) -> Val {
        let first = self.first(id);
        let want = self.s.f.ret.map_or(Want::None, |ty| self.hint(ty));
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
        self.walk_conds(&mut cond, conds);
        self.loop_body(block);
        let val = self.end_while(cond, outer);
        self.loop_done(id, val)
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
    fn loop_done(&mut self, id: NodeId, val: Val) -> Val {
        let NodeAt { first, last, .. } = self.s.nodes[id];
        self.go(id);
        if self.sol.ty.kind(val.ty) == TyKind::Never {
            self.s.f.diverges = true
        }
        Val { first, last, ..val }
    }

    // Branches.

    fn walk_conds(&mut self, cond: &mut Cond, conds: NodeList) {
        for i in 0..conds.len() {
            let id = self.s.nodes.nth(conds, i);
            if let Node::Let { pat, of } = self.node(id) {
                let val = self.walk(of, Cx::NONE);
                self.cond_let(cond, pat, val);
            } else {
                self.open_scope();
                self.own_scope = Some(id);
                let val = self.walk(id, Cx::want(Want::Is(self.sol.ty.plain.bool)));
                self.cond_bool(cond, val);
            }
            if i > 0 {
                self.go(id);
                self.cond_fact(self.first(self.s.nodes.nth(conds, 0)));
            }
        }
    }
    fn walk_if(&mut self, id: NodeId, branches: NodeList, cx: Cx) -> Val {
        let first = self.first(id);
        let (mut merge, want) = self.arms(cx.want);
        // By branch: whether its condition and its block never end.
        let mut diverges = Vec::new();
        let outer = self.s.f.diverges;
        let mut end = merge.end;
        let mut ends = Vec::new();
        for i in 0..branches.len() {
            let NodeAt { node, first: open, .. } = self.s.nodes[self.s.nodes.nth(branches, i)];
            let Node::Branch { conds, block } = node else {
                self.jump(open);
                let val = self.block_apart(want, cx.extend);
                self.merge_value(&mut merge, val);
                break;
            };
            // What stands behind `else` has temporaries of its own, which end on both ways.
            if i > 0 && self.is_before_2024(first) {
                self.open_scope();
                end = self.label();
                ends.push(end);
            }
            let mut cond = self.open_cond();
            self.pass_temps_on(1, first);
            self.s.f.diverges = false;
            self.walk_conds(&mut cond, conds);
            let cond_diverges = std::mem::replace(&mut self.s.f.diverges, false);
            self.jump(block);
            let val = self.block_apart(want, cx.extend);
            self.merge_value(&mut merge, val);
            diverges.push((cond_diverges, self.s.f.diverges));
            self.close_cond(cond, end);
            self.s.f.diverges = false;
            if i + 1 == branches.len() {
                self.no_else(&mut merge, first)
            }
        }
        for end in ends.into_iter().rev() {
            self.put(end);
            self.close_scope();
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

    fn arm_node(&self, arms: NodeList, i: u32) -> (PatId, Option<NodeId>, NodeId) {
        match self.node(self.s.nodes.nth(arms, i)) {
            Node::Arm { pat, guard, body } => (pat, guard, body),
            _ => unreachable!("a match has only arms"),
        }
    }
    fn walk_match(&mut self, id: NodeId, of: NodeId, arms: NodeList, cx: Cx) -> Val {
        let first = self.first(id);
        let of = self.walk(of, Cx::NONE);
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
            let mut arm = self.arm_begin(&mut m, pat, guard.is_some());
            if let Some(guard) = guard {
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

    /// On the left of a `=`: something that takes a value apart.
    fn is_pattern(&mut self, id: NodeId) -> bool {
        match self.node(id) {
            Node::Tuple(_) | Node::Array(_) | Node::Group(_) | Node::Unit | Node::Struct { .. } => true,
            Node::Call { callee, .. } => {
                let NodeAt { node, first, last } = self.s.nodes[callee];
                matches!(node, Node::Path) && self.is_ctor(first, last + 1)
            }
            _ => false,
        }
    }
    fn take_apart(&mut self, id: NodeId, lhs: NodeId, rhs: NodeId) -> Val {
        let rhs = self.walk(rhs, Cx::NONE);
        let pl = self.place(rhs, None);
        self.give(lhs, pl, rhs);
        self.go(id);
        let val = self.unit_val();
        self.node_done(id, val)
    }
    /// Where a `..` stands among these.
    fn rest_among(&self, list: NodeList) -> Option<u32> {
        (0..list.len()).find(|i| {
            matches!(self.node(self.s.nodes.nth(list, *i)), Node::Range { from: None, to: None, closed: false })
        })
    }
    /// Gives the value `val`, which is at `pl`, to what stands on the left.
    fn give(&mut self, id: NodeId, pl: Pl, val: Val) {
        let val = Val { ty: self.settle_if_open(val.ty), is: Is::Place(pl), ..val };
        match self.node(id) {
            Node::Path if self.s.tape.kind(self.first(id)) == Kind::Underscore => {}
            Node::Group(of) => self.give(of, pl, val),
            Node::Struct { fields, .. } => self.give_fields(id, fields, true, pl, val),
            Node::Call { args, .. } if self.is_pattern(id) => self.give_fields(id, args, false, pl, val),
            Node::Unit => self.give_items(id, NodeList::default(), true, pl, val),
            Node::Tuple(list) => self.give_items(id, list, true, pl, val),
            Node::Array(list) => self.give_items(id, list, false, pl, val),
            _ => {
                let lhs = self.walk(id, Cx::NONE);
                self.go(id);
                self.give_place(lhs, val, self.first(id));
            }
        }
    }
    /// To the fields of a struct or variant.
    fn give_fields(&mut self, id: NodeId, list: NodeList, named: bool, pl: Pl, val: Val) {
        self.jump(self.first(id));
        let Some((adt, variant, parts)) = self.ctor_given(val.ty) else {
            return;
        };
        let count = list.len() as usize;
        let rest = self.rest_among(list);
        if !named && count != parts.len() && (rest.is_none() || count > parts.len() + 1) {
            return self.error(Wrong::PatternCount, self.first(id));
        }
        for i in (0..list.len()).filter(|i| rest != Some(*i)) {
            let item = self.s.nodes.nth(list, i);
            let (n, of) = match self.node(item) {
                Node::Init { name, of } => {
                    self.jump(name);
                    (self.field_given(adt, variant), of.ok_or(name))
                }
                _ if rest.is_some_and(|rest| i > rest) => (Some(i as usize + parts.len() - count), Ok(item)),
                _ => (Some(i as usize), Ok(item)),
            };
            let Some(n) = n else { continue };
            let part = self.project(pl, Proj::Field { variant, field: n as u32 });
            let val = self.val(parts[n], Is::Place(part));
            match of {
                Ok(of) => self.give(of, part, val),
                // `S { name } = ..`
                Err(name) => {
                    let lhs = self.field_by_name(self.s.tape.tok(name), name);
                    self.give_place(lhs, val, name);
                }
            }
        }
    }
    /// To the items of a tuple or array.
    fn give_items(&mut self, id: NodeId, list: NodeList, is_tuple: bool, pl: Pl, val: Val) {
        let count = list.len() as usize;
        let rest = self.rest_among(list).map(|rest| rest as usize);
        let Some(parts) = self.parts_given(val.ty, is_tuple, count, rest.is_some()) else {
            return self.mismatch(Val { first: self.first(id), ..val });
        };
        for i in (0..count).filter(|i| rest != Some(*i)) {
            let part = self.part_given(pl, &parts, is_tuple, i, count, rest);
            let Is::Place(at) = part.is else {
                unreachable!("a part of a place is one")
            };
            self.give(self.s.nodes.nth(list, i as u32), at, part);
        }
    }
}
