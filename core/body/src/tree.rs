//! Expressions. Each statement is read into a small tree first, in a buffer that is used again, and then walked. Blocks
//! within it are left as they are: their statements get trees of their own when the walk comes to them.

use crate::check::*;
use crate::code::*;
use crate::door::Door;
use crate::emit::*;
use crate::flow::Cond;
use crate::index::assign_op;
use crate::items::*;
use crate::path::Path0;
use crate::problem::{Missing, Wrong};
use crate::sem::{Call, To};
use crate::token::Kind;
use crate::types::{Ty, TyKind};
use crate::walk::{binary_op, prec, Cx};

type N = u32;
/// Start and length in `kids`.
type L = (u32, u32);

#[derive(Clone, Copy)]
pub enum Node {
    Error,
    Lit,
    SelfValue,
    Path,
    Macro,
    Block,
    Group(N),
    Unit,
    Tuple(L),
    Array(L),
    /// The token of the length.
    Repeat(N, u32),
    Unary {
        not: bool,
        of: N,
    },
    Deref(N),
    Addr {
        mutable: bool,
        double: bool,
        of: N,
    },
    RawAddr {
        mutable: bool,
        of: N,
    },
    Binary {
        op: BinOp,
        sign: u32,
        l: N,
        r: N,
    },
    Logic {
        and: bool,
        l: N,
        r: N,
    },
    Range {
        from: N,
        to: N,
        closed: bool,
    },
    Assign {
        op: Option<BinOp>,
        sign: u32,
        l: N,
        r: N,
    },
    Cast {
        of: N,
        to: Ty,
        sign: u32,
    },
    Question(N),
    Index(N, N),
    Call(N, L),
    /// The token of the name; type arguments may follow it.
    Method {
        recv: N,
        name: u32,
        args: L,
    },
    Field(N, u32),
    /// Branches, and a block if there is an `else`.
    If(L),
    Branch {
        conds: L,
        block: u32,
    },
    Let {
        pat: u32,
        of: N,
    },
    Match {
        of: N,
        arms: L,
    },
    Arm {
        pat: u32,
        guard: N,
        body: N,
    },
    /// `name`: the token of the label, or `NONE`.
    Loop {
        name: u32,
        block: u32,
    },
    While {
        name: u32,
        conds: L,
        block: u32,
    },
    For {
        name: u32,
        pat: u32,
        of: N,
        block: u32,
    },
    Labeled {
        name: u32,
        block: u32,
    },
    Return(N),
    Break {
        name: u32,
        of: N,
    },
    Continue(u32),
    /// Pairs of a pattern and a type (plus one, or 0) in `kids`; the type of the result likewise.
    Closure {
        is_move: bool,
        params: L,
        ret: u32,
        body: N,
    },
    /// `..base` or `NONE`.
    Struct {
        fields: L,
        base: N,
    },
    /// Token of the name; `NONE` for `S { name }`.
    Init(u32, N),
}

#[derive(Default)]
pub struct Nodes {
    all: Vec<(Node, u32, u32)>,
    kids: Vec<u32>,
}

impl Nodes {
    pub fn clear(&mut self) {
        self.all.clear();
        self.kids.clear();
    }
}

impl<W: Door> Check<'_, '_, W> {
    /// Reads an expression, and walks it.
    pub fn tree_expr(&mut self, cx: Cx) -> Val {
        let size = (self.s.nodes.all.len(), self.s.nodes.kids.len());
        let own = self.own_at == self.at;
        let n = self.p_expr(cx.min);
        let end = self.at;
        self.own_at = if own { n } else { NONE };
        let val = self.ready(n, cx);
        self.s.nodes.all.truncate(size.0);
        self.s.nodes.kids.truncate(size.1);
        self.jump(end);
        val
    }

    /// Reads a statement of the block that ends at `close`, and walks it. `Some`: it was the value of the block.
    pub fn tree_statement(&mut self, close: u32, want: Want, extend: u32) -> Option<Val> {
        let size = (self.s.nodes.all.len(), self.s.nodes.kids.len());
        let start = self.at;
        let block_like = matches!(
            self.peek(),
            Kind::OpenBrace | Kind::Unsafe | Kind::If | Kind::Match | Kind::Loop | Kind::While | Kind::For
        ) || self.peek() == Kind::Lifetime;
        let mut n = if block_like { self.p_primary() } else { self.p_expr(0) };
        let mut ends = block_like;
        if block_like && matches!(self.peek(), Kind::Dot | Kind::Question) {
            n = self.p_postfix(n);
            n = self.p_infix(n, 0);
            ends = false;
        }
        let end = self.at;
        let is_tail = end == close;
        let semi = self.peek() == Kind::Semi;
        self.open_scope();
        let unit = self.sol.ty.plain.unit;
        self.own_at = if is_tail { n } else { NONE };
        let cx = if is_tail {
            Cx { want, extend, ..Cx::NONE }
        } else if ends && !semi {
            Cx::want(Want::Is(unit))
        } else {
            Cx::NONE
        };
        let val = self.ready(n, cx);
        self.s.nodes.all.truncate(size.0);
        self.s.nodes.kids.truncate(size.1);
        self.jump(end);
        if is_tail {
            return Some(self.tail_value(val, want, start));
        }
        if ends && !semi {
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

    // Reading.

    fn add(&mut self, node: Node, first: u32) -> N {
        self.s.nodes.all.push((node, first, self.at - 1));
        self.s.nodes.all.len() as u32 - 1
    }
    fn kids(&mut self, list: &[u32]) -> L {
        self.s.nodes.kids.extend_from_slice(list);
        ((self.s.nodes.kids.len() - list.len()) as u32, list.len() as u32)
    }
    fn kid(&self, list: L, i: u32) -> u32 {
        self.s.nodes.kids[(list.0 + i) as usize]
    }
    fn first(&self, n: N) -> u32 {
        self.s.nodes.all[n as usize].1
    }

    fn p_expr(&mut self, min: u8) -> N {
        let lhs = self.p_prefix();
        self.p_infix(lhs, min)
    }
    fn p_infix(&mut self, mut lhs: N, min: u8) -> N {
        let first = self.first(lhs);
        loop {
            let kind = self.peek();
            let sign = self.at;
            if let Some((op, p)) = binary_op(kind) {
                if p < min {
                    return lhs;
                }
                self.next();
                let r = self.p_expr(p + 1);
                lhs = self.add(Node::Binary { op, sign, l: lhs, r }, first);
                continue;
            }
            match kind {
                Kind::As if prec::AS >= min => {
                    self.next();
                    let to = self.read_ty();
                    lhs = self.add(Node::Cast { of: lhs, to, sign }, first);
                }
                Kind::AndAnd | Kind::OrOr => {
                    let and = kind == Kind::AndAnd;
                    let p = if and { prec::AND } else { prec::OR };
                    if p < min || self.peek_at(1) == Kind::Let {
                        return lhs;
                    }
                    self.next();
                    let r = self.p_expr(p + 1);
                    lhs = self.add(Node::Logic { and, l: lhs, r }, first);
                }
                Kind::DotDot | Kind::DotDotEq if prec::RANGE >= min => {
                    self.next();
                    let to = if self.starts_expr() {
                        self.p_expr(prec::RANGE + 1)
                    } else {
                        NONE
                    };
                    lhs = self.add(Node::Range { from: lhs, to, closed: kind == Kind::DotDotEq }, first);
                }
                _ => {
                    let Some(op) = assign_op(kind) else { return lhs };
                    if min > prec::ASSIGN {
                        return lhs;
                    }
                    self.next();
                    let r = self.p_expr(0);
                    return self.add(Node::Assign { op, sign, l: lhs, r }, first);
                }
            }
        }
    }
    fn p_prefix(&mut self) -> N {
        let first = self.at;
        match self.peek() {
            Kind::Minus | Kind::Not => {
                let not = self.peek() == Kind::Not;
                self.next();
                let of = self.p_prefix();
                self.add(Node::Unary { not, of }, first)
            }
            Kind::Star => {
                self.next();
                let of = self.p_prefix();
                self.add(Node::Deref(of), first)
            }
            Kind::And | Kind::AndAnd => {
                let double = self.peek() == Kind::AndAnd;
                self.next();
                if !double && self.is_raw_borrow() {
                    let mutable = self.peek_at(1) == Kind::Mut;
                    self.jump(self.at + 2);
                    let of = self.p_prefix();
                    return self.add(Node::RawAddr { mutable, of }, first);
                }
                let mutable = self.eat(Kind::Mut);
                let of = self.p_prefix();
                self.add(Node::Addr { mutable, double, of }, first)
            }
            Kind::DotDot | Kind::DotDotEq => {
                let closed = self.peek() == Kind::DotDotEq;
                self.next();
                let to = if self.starts_expr() {
                    self.p_expr(prec::RANGE + 1)
                } else {
                    NONE
                };
                self.add(Node::Range { from: NONE, to, closed }, first)
            }
            _ => {
                let of = self.p_primary();
                self.p_postfix(of)
            }
        }
    }
    fn p_postfix(&mut self, mut of: N) -> N {
        let first = self.first(of);
        loop {
            match self.peek() {
                Kind::Question => {
                    self.next();
                    of = self.add(Node::Question(of), first);
                }
                Kind::OpenBracket => {
                    let close = self.s.tape.close(self.at);
                    self.next();
                    let index = self.inside(|this| this.p_expr(0));
                    self.close(close);
                    of = self.add(Node::Index(of, index), first);
                }
                Kind::OpenParen => {
                    let args = self.p_list();
                    of = self.add(Node::Call(of, args), first);
                }
                Kind::Dot => {
                    let name = self.at + 1;
                    if self.s.tape.kind(name) == Kind::Await {
                        self.error(Missing::Await, name)
                    }
                    self.next();
                    self.next();
                    if self.s.tape.kind(name) != Kind::Ident || !matches!(self.peek(), Kind::OpenParen | Kind::PathSep)
                    {
                        of = self.add(Node::Field(of, name), first);
                        continue;
                    }
                    if self.peek() == Kind::PathSep {
                        self.jump(self.s.tape.angle_end(self.at + 1))
                    }
                    let args = self.p_list();
                    of = self.add(Node::Method { recv: of, name, args }, first);
                }
                _ => return of,
            }
        }
    }
    /// `(a, b)` or `[a, b]`.
    fn p_list(&mut self) -> L {
        let close = self.s.tape.close(self.at);
        self.next();
        let mut list = Vec::new();
        self.inside(|this| {
            while this.at < close {
                let n = this.p_expr(0);
                list.push(n);
                if !this.eat(Kind::Comma) {
                    break;
                }
            }
        });
        self.close(close);
        self.kids(&list)
    }
    fn p_conds(&mut self) -> L {
        let before = std::mem::replace(&mut self.no_struct, true);
        let mut list = Vec::new();
        loop {
            let first = self.at;
            let n = if self.eat(Kind::Let) {
                let pat = self.inside(|this| this.read_pattern());
                self.expect(Kind::Eq);
                let of = self.p_expr(prec::AND + 1);
                self.add(Node::Let { pat, of }, first)
            } else {
                self.p_expr(0)
            };
            list.push(n);
            if !self.eat(Kind::AndAnd) {
                break;
            }
        }
        self.no_struct = before;
        self.kids(&list)
    }
    fn p_block(&mut self) -> u32 {
        let open = self.at;
        if self.peek() == Kind::OpenBrace {
            self.jump(self.s.tape.close(open) + 1)
        } else {
            self.no_rust(open)
        }
        open
    }
    fn p_label(&mut self) -> u32 {
        if self.peek() != Kind::Lifetime || self.peek_at(1) == Kind::Colon {
            return NONE;
        }
        self.next();
        self.at - 1
    }

    fn p_primary(&mut self) -> N {
        let first = self.at;
        let mut name = NONE;
        if self.peek() == Kind::Lifetime && self.peek_at(1) == Kind::Colon {
            name = first;
            self.next();
            self.next();
        }
        let kind = self.peek();
        let node = match kind {
            _ if kind.is_literal() => {
                self.next();
                Node::Lit
            }
            Kind::OpenNone | Kind::OpenParen => {
                let close = self.s.tape.close(first);
                self.next();
                if self.at == close {
                    self.next();
                    return self.add(Node::Unit, first);
                }
                let mut list = Vec::new();
                let mut comma = false;
                self.inside(|this| {
                    while this.at < close {
                        let n = this.p_expr(0);
                        list.push(n);
                        comma = this.eat(Kind::Comma);
                        if !comma {
                            break;
                        }
                    }
                });
                self.close(close);
                if list.len() == 1 && !comma {
                    Node::Group(list[0])
                } else {
                    Node::Tuple(self.kids(&list))
                }
            }
            Kind::OpenBracket => {
                let close = self.s.tape.close(first);
                self.next();
                let mut list = Vec::new();
                let mut len = NONE;
                self.inside(|this| {
                    while this.at < close {
                        let n = this.p_expr(0);
                        list.push(n);
                        if this.eat(Kind::Semi) {
                            len = this.at;
                            this.jump(close);
                        }
                        if !this.eat(Kind::Comma) {
                            break;
                        }
                    }
                });
                self.close(close);
                if len != NONE {
                    Node::Repeat(list[0], len)
                } else {
                    Node::Array(self.kids(&list))
                }
            }
            Kind::Unsafe if self.peek_at(1) == Kind::OpenBrace => {
                self.next();
                self.p_block();
                Node::Block
            }
            Kind::OpenBrace => {
                let block = self.p_block();
                if name != NONE {
                    Node::Labeled { name, block }
                } else {
                    Node::Block
                }
            }
            Kind::If => {
                let mut list = Vec::new();
                loop {
                    let first = self.at;
                    self.next();
                    let conds = self.p_conds();
                    let block = self.p_block();
                    list.push(self.add(Node::Branch { conds, block }, first));
                    if !self.eat(Kind::Else) {
                        break;
                    }
                    if self.peek() == Kind::If {
                        continue;
                    }
                    let first = self.at;
                    self.p_block();
                    list.push(self.add(Node::Block, first));
                    break;
                }
                Node::If(self.kids(&list))
            }
            Kind::Match => {
                self.next();
                let before = std::mem::replace(&mut self.no_struct, true);
                let of = self.p_expr(0);
                self.no_struct = before;
                let close = self.s.tape.close(self.at);
                self.next();
                let mut list = Vec::new();
                self.inside(|this| {
                    while this.at < close {
                        let first = this.at;
                        let pat = this.read_pattern();
                        let guard = if this.eat(Kind::If) { this.p_expr(0) } else { NONE };
                        this.expect(Kind::FatArrow);
                        let block_like = matches!(
                            this.peek(),
                            Kind::OpenBrace
                                | Kind::Unsafe
                                | Kind::If
                                | Kind::Match
                                | Kind::Loop
                                | Kind::While
                                | Kind::For
                        );
                        let mut body = if block_like { this.p_primary() } else { this.p_expr(0) };
                        let more = block_like && matches!(this.peek(), Kind::Dot | Kind::Question);
                        if more {
                            body = this.p_postfix(body);
                            body = this.p_infix(body, 0);
                        }
                        list.push(this.add(Node::Arm { pat, guard, body }, first));
                        if !this.eat(Kind::Comma) && (!block_like || more) && this.at < close {
                            this.no_rust(this.at);
                            break;
                        }
                    }
                });
                self.jump(close + 1);
                Node::Match { of, arms: self.kids(&list) }
            }
            Kind::Loop => {
                self.next();
                Node::Loop { name, block: self.p_block() }
            }
            Kind::While => {
                self.next();
                let conds = self.p_conds();
                Node::While { name, conds, block: self.p_block() }
            }
            Kind::For => {
                self.next();
                let pat = self.read_pattern();
                self.expect(Kind::In);
                let before = std::mem::replace(&mut self.no_struct, true);
                let of = self.p_expr(0);
                self.no_struct = before;
                Node::For { name, pat, of, block: self.p_block() }
            }
            Kind::Return => {
                self.next();
                Node::Return(if self.starts_expr() { self.p_expr(0) } else { NONE })
            }
            Kind::Break => {
                self.next();
                let name = self.p_label();
                Node::Break { name, of: if self.starts_expr() { self.p_expr(0) } else { NONE } }
            }
            Kind::Continue => {
                self.next();
                Node::Continue(self.p_label())
            }
            Kind::Or | Kind::OrOr | Kind::Move => {
                let is_move = self.eat(Kind::Move);
                let mut params = Vec::new();
                if !self.eat(Kind::OrOr) {
                    self.next();
                    while self.peek() != Kind::Or && self.peek() != Kind::End {
                        params.push(self.read_param_pattern());
                        params.push(if self.eat(Kind::Colon) { self.read_ty().0 + 1 } else { 0 });
                        if !self.eat(Kind::Comma) {
                            break;
                        }
                    }
                    self.expect(Kind::Or);
                }
                let ret = if self.eat(Kind::Arrow) { self.read_ty().0 + 1 } else { 0 };
                let body = self.p_expr(0);
                let params = self.kids(&params);
                Node::Closure { is_move, params, ret, body }
            }
            Kind::Ident if self.peek_at(1) == Kind::OpenBrace && !self.no_struct && self.text_here() == "try" => {
                self.error(Missing::TryBlock, first);
                self.next();
                self.p_block();
                Node::Error
            }
            Kind::Ident | Kind::PathSep | Kind::Crate if self.at_macro() => {
                while self.peek() != Kind::Not {
                    self.next()
                }
                self.jump(self.s.tape.close(self.at + 1) + 1);
                Node::Macro
            }
            Kind::SelfValue if self.peek_at(1) != Kind::PathSep => {
                self.next();
                Node::SelfValue
            }
            Kind::Ident
            | Kind::SelfType
            | Kind::Lt
            | Kind::Shl
            | Kind::PathSep
            | Kind::Crate
            | Kind::Super
            | Kind::SelfValue => {
                // Its names are looked up when the walk comes here, as only then all variables are there.
                self.p_path();
                if self.peek() == Kind::OpenBrace && !self.no_struct && self.is_struct_literal() {
                    return self.p_struct(first);
                }
                Node::Path
            }
            Kind::Underscore => {
                self.next();
                Node::Path
            }
            _ => {
                self.no_rust(first);
                if !kind.is_close() && kind != Kind::End {
                    self.next()
                }
                Node::Error
            }
        };
        self.add(node, first)
    }
    fn p_path(&mut self) {
        if matches!(self.peek(), Kind::Lt | Kind::Shl) {
            self.jump(self.s.tape.angle_end(self.at))
        } else if self.peek() != Kind::PathSep {
            self.next()
        }
        while self.peek() == Kind::PathSep {
            self.next();
            match self.peek() {
                Kind::Lt | Kind::Shl => self.jump(self.s.tape.angle_end(self.at)),
                Kind::OpenParen => self.jump(self.s.tape.close(self.at) + 1),
                _ => self.next(),
            }
        }
    }
    fn p_struct(&mut self, first: u32) -> N {
        let close = self.s.tape.close(self.at);
        self.next();
        let mut list = Vec::new();
        let mut base = NONE;
        self.inside(|this| {
            while this.at < close {
                if this.eat(Kind::DotDot) {
                    // `S { a, .. } = s` takes a value apart.
                    if this.at < close {
                        base = this.p_expr(0)
                    }
                    break;
                }
                let name = this.at;
                this.next();
                let of = if this.eat(Kind::Colon) { this.p_expr(0) } else { NONE };
                list.push(this.add(Node::Init(name, of), name));
                if !this.eat(Kind::Comma) {
                    break;
                }
            }
        });
        self.close(close);
        let fields = self.kids(&list);
        self.add(Node::Struct { fields, base }, first)
    }

    // Walking.

    /// Puts the cursor behind the text of a node.
    fn go(&mut self, n: N) {
        self.jump(self.s.nodes.all[n as usize].2 + 1)
    }

    /// An expression where pieces of code may be put in another order.
    fn ready(&mut self, n: N, cx: Cx) -> Val {
        if let Node::Assign { op, l, r, .. } = self.s.nodes.all[n as usize].0 {
            if op.is_none() && self.t_is_pattern(l) || self.s.tape.kind(self.first(l)) == Kind::Underscore {
                return self.t_take_apart(n, l, r);
            }
            self.flush_waits();
            self.end_label();
        }
        self.node(n, cx)
    }

    /// On the left of a `=`: something that takes a value apart.
    fn t_is_pattern(&mut self, n: N) -> bool {
        match self.s.nodes.all[n as usize].0 {
            Node::Tuple(_) | Node::Array(_) | Node::Group(_) | Node::Unit | Node::Struct { .. } => true,
            Node::Call(f, _) => {
                let (node, first, last) = self.s.nodes.all[f as usize];
                matches!(node, Node::Path) && self.is_ctor(first, last + 1)
            }
            _ => false,
        }
    }

    fn node(&mut self, n: N, cx: Cx) -> Val {
        let (node, first, last) = self.s.nodes.all[n as usize];
        // Asked now, as nodes within it may be all of scopes of their own.
        let own = std::mem::replace(&mut self.own_at, NONE) == n;
        let plain = self.sol.ty.plain;
        match node {
            Node::Error => self.error_val(),
            Node::Lit => {
                self.jump(first);
                let tok = self.tok();
                self.next();
                let val = self.literal(tok, cx.want);
                self.done(val, first)
            }
            Node::SelfValue => {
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
            Node::Macro => {
                self.jump(first);
                let val = self.builtin_macro(first);
                self.done(val, first)
            }
            Node::Path => {
                self.jump(first);
                if self.peek() == Kind::Underscore {
                    self.no_rust(first);
                    self.next();
                    return self.error_val();
                }
                // A `{` behind it is not of a literal: that would be another node.
                let before = std::mem::replace(&mut self.no_struct, true);
                let path = self.read_path();
                self.no_struct = before;
                self.jump(last + 1);
                let val = self.path_val(path, first);
                self.done(val, first)
            }
            Node::Block => {
                self.jump(if self.s.tape.kind(first) == Kind::Unsafe {
                    first + 1
                } else {
                    first
                });
                let val = self.block(cx.want, cx.extend);
                Val { first, last, ..val }
            }
            Node::Group(of) => {
                if own {
                    self.own_at = of
                }
                let val = if matches!(self.s.nodes.all[of as usize].0, Node::Assign { .. }) {
                    self.ready(of, cx)
                } else {
                    self.node(of, cx)
                };
                self.go(n);
                if self.s.tape.kind(first) == Kind::OpenNone {
                    return Val { first, last, ..val };
                }
                self.wider(val, first, last)
            }
            Node::Unit => {
                self.go(n);
                let val = self.unit_val();
                self.done(val, first)
            }
            Node::Tuple(list) => {
                let wants = match self.wanted(cx.want).map(|ty| self.sol.ty.kind(ty)) {
                    Some(TyKind::Tuple(tys)) => Some(tys),
                    _ => None,
                };
                let mut tys = Vec::new();
                for i in 0..list.1 {
                    let want = wants.filter(|w| i < w.len).map(|w| self.sol.ty.item(w, i));
                    let hint = want.map_or(Want::None, |ty| self.hint(ty));
                    let val = self.node(self.kid(list, i), Cx { want: hint, extend: cx.extend, ..Cx::NONE });
                    let val = match want {
                        Some(ty) => self.fit(val, ty, false),
                        None => val,
                    };
                    tys.push(val.ty);
                    self.hold_for(val, own);
                }
                self.go(n);
                let ty = self.sol.ty.make_tuple(&tys);
                let val = self.make(ty, 0, list.1);
                self.done(val, first)
            }
            Node::Array(list) => {
                let of = self.item_wanted(cx.want);
                let mut elements = self.elements(of);
                elements.own = own;
                for i in 0..list.1 {
                    let hint = elements.want(self);
                    let begin = self.position();
                    let val = self.node(self.kid(list, i), Cx { want: hint, extend: cx.extend, ..Cx::NONE });
                    self.element(&mut elements, val, begin);
                }
                self.go(n);
                let val = self.elements_done(elements);
                self.done(val, first)
            }
            Node::Repeat(of, len) => {
                let item = match cx.want {
                    Want::Is(_) => self.item_wanted(cx.want),
                    _ => None,
                };
                let hint = item.map_or(Want::None, |ty| self.hint(ty));
                let val = self.node(of, Cx::want(hint));
                let val = match item {
                    Some(ty) => self.fit(val, ty, false),
                    None => val,
                };
                self.jump(len);
                let count = self.array_len();
                self.go(n);
                let val = self.repeat(val, count);
                self.done(val, first)
            }
            Node::Unary { not, of } => {
                let val = self.node(of, Cx::want(cx.want));
                self.go(n);
                let val = self.negate(val, not, first);
                self.done(val, first)
            }
            Node::Deref(of) => {
                let val = self.node(of, Cx { hold: cx.hold, ..Cx::NONE });
                self.go(n);
                let val = self.deref_of(val, first, cx.hold);
                self.done(val, first)
            }
            Node::Addr { mutable, double, of } => {
                let mut want = Want::None;
                if !double
                    && let Some(ty) = self.wanted(cx.want)
                    && let TyKind::Ref { to, .. } = self.sol.ty.kind(ty)
                {
                    let to = self.sol.ty.shallow(to);
                    let is_place = matches!(
                        self.s.nodes.all[of as usize].0,
                        Node::Path | Node::SelfValue | Node::Deref(_) | Node::Field(..) | Node::Index(..)
                    );
                    want = if is_place { Want::Is(to) } else { self.hint(to) };
                }
                let val = self.node(of, Cx { want, extend: cx.extend, hold: cx.extend, min: 0 });
                self.go(n);
                self.addr_of(val, mutable, double, cx.extend, first)
            }
            Node::RawAddr { mutable, of } => {
                let val = self.node(of, Cx::NONE);
                self.go(n);
                let val = self.borrow(val, if mutable { Borrow::RawMut } else { Borrow::RawConst }, NONE);
                self.done(val, first)
            }
            Node::Binary { op, sign, l, r } => {
                let lhs = self.node(l, Cx::NONE);
                let b = self.binary(op, lhs, sign);
                let number =
                    matches!(self.s.nodes.all[r as usize].0, Node::Lit) && self.s.tape.kind(self.first(r)) == Kind::Int;
                let want = self.want_right(&b, number);
                let rhs = self.node(r, Cx::want(want));
                self.go(n);
                let val = self.binary_done(b, rhs);
                self.done(val, first)
            }
            Node::Logic { and, l, r } => {
                let sched = self.s.f.sched.len();
                let lhs = self.node(l, Cx::want(Want::Is(plain.bool)));
                let val = self.logic(lhs, and, sched, |this| {
                    this.own_at = r;
                    this.node(r, Cx::want(Want::Is(plain.bool)))
                });
                self.go(n);
                self.done(val, first)
            }
            Node::Range { from, to, closed } => {
                let of = match self.wanted(cx.want).map(|ty| self.sol.ty.kind(ty)) {
                    Some(TyKind::Adt(_, args)) if args.len == 1 => Want::Is(self.sol.ty.item(args, 0)),
                    _ => Want::None,
                };
                let from = if from == NONE {
                    None
                } else {
                    let val = self.node(from, Cx::want(of));
                    Some(self.range_from(val))
                };
                let want = from.map_or(Want::None, |val| Want::Is(val.ty));
                let to = if to == NONE {
                    None
                } else {
                    Some(self.node(to, Cx::want(want)))
                };
                self.go(n);
                let val = self.range(from, to, closed, first);
                self.done(val, first)
            }
            Node::Assign { op, sign, l, r } => {
                let begin = self.position();
                let lhs = self.node(l, Cx::NONE);
                let (to, want) = self.assign(lhs, op, begin, sign);
                let rhs = self.node(r, Cx::want(want));
                self.go(n);
                self.assign_done(to, rhs, first);
                let val = self.unit_val();
                self.done(val, first)
            }
            Node::Cast { of, to, sign } => {
                let val = self.node(of, Cx::want(Want::Cast(to)));
                self.go(n);
                let val = self.cast(val, to, sign);
                self.done(val, first)
            }
            Node::Question(of) => {
                let val = self.node(of, Cx::NONE);
                self.go(n);
                let val = self.question(val);
                self.done(val, first);
                self.done(val, first)
            }
            Node::Index(of, index) => {
                let val = self.node(of, Cx { hold: cx.hold, ..Cx::NONE });
                self.jump(self.first(index));
                let base = self.index(val, cx.hold);
                let index = self.node(index, Cx::NONE);
                self.go(n);
                let val = self.index_done(base, index, cx.hold);
                self.done(val, first)
            }
            Node::Field(of, name) => {
                let val = self.node(of, Cx { hold: cx.hold, ..Cx::NONE });
                self.go(n);
                let name_tok = self.s.tape.tok(name);
                let val = self.field(val, name_tok, name, cx.hold);
                self.done(val, first)
            }
            Node::Method { recv, name, args } => {
                let val = self.node(recv, Cx::NONE);
                self.jump(name + 1);
                let ty_args = self.pass_args();
                let name_tok = self.s.tape.tok(name);
                let val = Val { first, ..val };
                let val = match self.call_method(val, name_tok, ty_args, cx.want, name, last, own) {
                    Some(call) => self.t_args(call, args, NONE, n, own),
                    None => self.t_nothing(args),
                };
                self.go(n);
                self.done(val, first)
            }
            Node::Call(f, args) => {
                if matches!(self.s.nodes.all[f as usize].0, Node::Path) {
                    let (_, at, end) = self.s.nodes.all[f as usize];
                    self.jump(at);
                    let path = self.read_path();
                    self.jump(end + 1);
                    if !matches!(
                        path,
                        Path0::Local(_)
                            | Path0::Missing
                            | Path0::Error
                            | Path0::Def(Def::Const(_) | Def::ConstParam(_), _)
                    ) && !self.is_const_member(&path)
                    {
                        let wrong = self.s.errors.len();
                        let Some((id, ty_args)) = self.path_fn(&path, end) else {
                            if self.s.errors.len() == wrong && !matches!(path, Path0::Member { .. }) {
                                self.error(Wrong::NotCallable, first)
                            }
                            return self.t_nothing(args);
                        };
                        let call = self.call_fn(id, ty_args, cx.want, first, (first, last));
                        let val = self.t_args(call, args, cx.extend, n, own);
                        return self.done(val, first);
                    }
                    let val = self.path_val(path, at);
                    let val = self.done(val, at);
                    let call = self.call_value(val, args.1, last);
                    let val = self.t_args(call, args, NONE, n, own);
                    return self.done(val, first);
                }
                let val = self.node(f, Cx::NONE);
                let call = self.call_value(val, args.1, last);
                let val = self.t_args(call, args, NONE, n, own);
                self.done(val, first)
            }
            Node::Closure { is_move, params, ret, body } => {
                self.jump(first);
                let (id, made) = self.reserve_closure();
                let val = self.t_closure(id, n, is_move, params, ret, body, cx.want);
                self.done(Val { ty: val.ty, ..made }, first)
            }
            Node::Struct { fields, base } => {
                self.jump(first);
                let path = self.read_path();
                let mut s = self.struct_of(path, cx.want, first);
                for i in 0..fields.1 {
                    let (Node::Init(name, of), ..) = self.s.nodes.all[self.kid(fields, i) as usize] else {
                        unreachable!("made so")
                    };
                    let name_tok = self.s.tape.tok(name);
                    self.jump(name + 1);
                    let field = s.as_mut().and_then(|s| self.struct_field(s, name_tok, name));
                    let want = field.map_or(Want::None, |ty| self.hint(ty));
                    let val = if of != NONE {
                        self.node(of, Cx { want, extend: cx.extend, ..Cx::NONE })
                    } else {
                        self.field_by_name(name_tok, name)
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
                let base = if base == NONE {
                    None
                } else {
                    let want = s.as_ref().map_or(Want::None, |s| Want::Is(s.ty));
                    let val = self.node(base, Cx::want(want));
                    s.as_ref().map(|s| s.ty).map(|ty| self.fit(val, ty, false))
                };
                self.go(n);
                let val = match s {
                    Some(s) => self.struct_end(s, base, first),
                    None => self.error_val(),
                };
                self.done(val, first)
            }
            Node::Return(of) => {
                let want = self.s.f.ret.map_or(Want::None, |ty| self.hint(ty));
                let val = if of == NONE {
                    None
                } else {
                    Some(self.node(of, Cx::want(want)))
                };
                self.return_(val, first);
                self.go(n);
                self.never(first)
            }
            Node::Break { name, of } => {
                self.jump(first + 1);
                let name = self.t_name(name);
                let target = self.break_target(name, first);
                let val = if of == NONE {
                    None
                } else {
                    let want = target.map_or(Want::None, |n| self.break_want(n));
                    Some(self.node(of, Cx::want(want)))
                };
                self.break_to(target, val, first);
                self.go(n);
                self.never(first)
            }
            Node::Continue(name) => {
                self.go(n);
                let name = self.t_name(name);
                self.continue_(name, first);
                self.never(first)
            }
            Node::If(list) => self.t_if(n, list, cx),
            Node::Match { of, arms } => self.t_match(n, of, arms, cx),
            Node::Loop { name, block } => {
                let outer = self.s.f.diverges;
                let name = self.t_name(name);
                self.jump(block);
                self.begin_loop(name, Some(cx.want));
                self.loop_body(block);
                let val = self.end_loop(outer);
                self.t_loop_done(n, val)
            }
            Node::While { name, conds, block } => {
                let outer = self.s.f.diverges;
                let name = self.t_name(name);
                self.begin_loop(name, None);
                let mut c = self.open_cond();
                self.t_conds(&mut c, conds);
                self.loop_body(block);
                let val = self.end_while(c, outer);
                self.t_loop_done(n, val)
            }
            Node::For { name, pat, of, block } => {
                let outer = self.s.f.diverges;
                let val = self.node(of, Cx::NONE);
                let names = self.names_len();
                let name = self.t_name(name);
                self.jump(block);
                self.begin_for(name, pat, val);
                self.loop_body(block);
                self.forget_names(names);
                let val = self.end_for(outer);
                self.t_loop_done(n, val)
            }
            Node::Labeled { name, block } => {
                let outer = self.s.f.diverges;
                let name = self.t_name(name);
                self.jump(block);
                self.begin_labeled(name, cx.want);
                let val = self.block(cx.want, NONE);
                let val = self.end_labeled(val, outer);
                self.t_loop_done(n, val)
            }
            Node::Branch { .. } | Node::Let { .. } | Node::Arm { .. } | Node::Init(..) => {
                unreachable!("within others only")
            }
        }
    }
    fn item_wanted(&mut self, want: Want) -> Option<Ty> {
        self.any_wanted(want).and_then(|ty| match self.sol.ty.kind(ty) {
            TyKind::Array(of, _) | TyKind::Slice(of) => Some(of),
            _ => None,
        })
    }
    fn t_name(&self, at: u32) -> Option<crate::token::Symbol> {
        (at != NONE).then(|| self.s.tape.tok(at).sym)
    }
    fn t_loop_done(&mut self, n: N, val: Val) -> Val {
        let (_, first, last) = self.s.nodes.all[n as usize];
        self.go(n);
        if self.sol.ty.kind(val.ty) == TyKind::Never {
            self.s.f.diverges = true
        }
        Val { first, last, ..val }
    }

    fn t_is_closure(&self, n: N) -> bool {
        match self.s.nodes.all[n as usize].0 {
            Node::Closure { .. } => true,
            Node::Group(of) => self.t_is_closure(of),
            _ => false,
        }
    }
    /// Arguments that are no closures come first, as in rustc. No text is passed over for that: the tree has it all.
    fn t_args(&mut self, mut call: Call, args: L, extend: u32, n: N, own: bool) -> Val {
        call.own = own;
        let extend = if matches!(call.to, To::Make { .. }) {
            extend
        } else {
            NONE
        };
        let last_other = (0..args.1).rev().find(|i| !self.t_is_closure(self.kid(args, *i)));
        let mut later = Vec::new();
        let mut settled = false;
        for i in 0..args.1 {
            let arg = self.kid(args, i);
            let is_closure = self.t_is_closure(arg);
            if is_closure && last_other.is_some_and(|last| last > i) {
                self.jump(self.first(arg));
                let (closure, val) = self.reserve_closure();
                self.hold(val);
                call.given += 1;
                later.push((i, arg, closure));
                continue;
            }
            if is_closure && !settled {
                self.sol.settle();
                settled = true;
            }
            let want = self.arg_want(&call, i);
            let val = self.node(arg, Cx { want, extend, ..Cx::NONE });
            self.arg(&mut call, i, val);
        }
        if !later.is_empty() {
            self.sol.settle()
        }
        let base = self.s.f.waits.len() - call.given as usize;
        for (i, arg, id) in later {
            let want = self.arg_want(&call, i);
            let mut of = arg;
            while let Node::Group(inner) = self.s.nodes.all[of as usize].0 {
                of = inner
            }
            let (Node::Closure { is_move, params, ret, body }, ..) = self.s.nodes.all[of as usize] else {
                unreachable!("seen")
            };
            let val = self.t_closure(id, of, is_move, params, ret, body, want);
            self.go(arg);
            let val = self.done(val, self.first(arg));
            self.late_closure(&mut call, i, base + i as usize, val);
        }
        self.go(n);
        self.call_done(call)
    }
    fn t_nothing(&mut self, args: L) -> Val {
        for i in 0..args.1 {
            let val = self.node(self.kid(args, i), Cx::NONE);
            self.use_val(val);
        }
        self.error_val()
    }

    #[allow(clippy::too_many_arguments)]
    fn t_closure(&mut self, id: u32, n: N, is_move: bool, params: L, ret: u32, body: N, want: Want) -> Val {
        let (_, first, _) = self.s.nodes.all[n as usize];
        self.jump(first);
        self.begin_closure(id, is_move, want);
        let pats: Vec<u32> = (0..params.1 / 2).map(|i| self.kid(params, i * 2)).collect();
        let ty = |n: u32| n.checked_sub(1).map(Ty);
        let tys: Vec<Option<Ty>> = (0..params.1 / 2).map(|i| ty(self.kid(params, i * 2 + 1))).collect();
        let want = self.closure_params(id, &pats, &tys, ty(ret));
        self.own_at = body;
        let val = self.ready(body, Cx::want(want));
        self.go(n);
        let val = self.end_closure(id, val);
        self.closure_fact(id, first);
        val
    }

    fn t_conds(&mut self, c: &mut Cond, conds: L) {
        for i in 0..conds.1 {
            let n = self.kid(conds, i);
            if let Node::Let { pat, of } = self.s.nodes.all[n as usize].0 {
                let val = self.node(of, Cx::NONE);
                self.cond_let(c, pat, val);
            } else {
                self.open_scope();
                self.own_at = n;
                let val = self.node(n, Cx::want(Want::Is(self.sol.ty.plain.bool)));
                self.cond_bool(c, val);
            }
            if i > 0 {
                self.go(n);
                self.cond_fact(self.first(self.kid(conds, 0)));
            }
        }
    }
    fn t_if(&mut self, n: N, list: L, cx: Cx) -> Val {
        let (_, first, _) = self.s.nodes.all[n as usize];
        let (mut m, want) = self.arms(cx.want);
        let mut diverges = Vec::new();
        let outer = self.s.f.diverges;
        for i in 0..list.1 {
            let branch = self.kid(list, i);
            let (node, open, _) = self.s.nodes.all[branch as usize];
            let Node::Branch { conds, block } = node else {
                self.jump(open);
                let val = self.block(want, cx.extend);
                self.merge_value(&mut m, val);
                break;
            };
            let mut c = self.open_cond();
            self.s.f.diverges = false;
            self.t_conds(&mut c, conds);
            let cond_diverges = std::mem::replace(&mut self.s.f.diverges, false);
            self.jump(block);
            let val = self.block(want, cx.extend);
            self.merge_value(&mut m, val);
            diverges.push((cond_diverges, self.s.f.diverges));
            self.close_cond(c, m.end);
            self.s.f.diverges = false;
            if i + 1 == list.1 {
                self.no_else(&mut m, first)
            }
        }
        let mut all = self.s.f.diverges;
        for (cond, then) in diverges.into_iter().rev() {
            all = cond || then && all
        }
        self.go(n);
        let val = self.merge_done(m);
        for i in 1..list.1 {
            let branch = self.kid(list, i);
            if matches!(self.s.nodes.all[branch as usize].0, Node::Branch { .. }) {
                self.done(val, self.first(branch));
            }
        }
        self.s.f.diverges = outer || all;
        self.done(val, first)
    }

    fn t_match(&mut self, n: N, of: N, arms: L, cx: Cx) -> Val {
        let (_, first, _) = self.s.nodes.all[n as usize];
        let scrut = self.node(of, Cx::NONE);
        let Some(mut m) = self.match_begin(scrut, cx.want, arms.1 == 0) else {
            self.go(n);
            return self.never(first);
        };
        let open = self.sol.ty.has_open(m.ty);
        let names = self.names_len();
        if open {
            for i in 0..arms.1 {
                let (Node::Arm { pat, .. }, ..) = self.s.nodes.all[self.kid(arms, i) as usize] else {
                    unreachable!("made so")
                };
                self.arm_pattern(&mut m, pat);
                self.forget_names(names);
            }
        }
        for i in 0..arms.1 {
            let (Node::Arm { pat, guard, body }, at, _) = self.s.nodes.all[self.kid(arms, i) as usize] else {
                unreachable!("made so")
            };
            self.jump(at);
            if open {
                self.declare_names(pat)
            } else {
                self.arm_pattern(&mut m, pat)
            }
            let mut a = self.arm_begin(&mut m, pat, guard != NONE);
            if guard != NONE {
                self.guard_begin(&mut a);
                self.own_at = guard;
                let val = self.node(guard, Cx::want(Want::Is(self.sol.ty.plain.bool)));
                self.guard_end(&mut a, val);
            }
            self.arm_body(&m, &mut a);
            let val = self.ready(body, Cx { want: m.want, extend: cx.extend, ..Cx::NONE });
            self.arm_end(&mut m, a, val);
            self.forget_names(names);
        }
        self.go(n);
        let val = self.match_done(m);
        self.done(val, first)
    }

    /// `(a, b) = ..`
    fn t_take_apart(&mut self, n: N, l: N, r: N) -> Val {
        let (_, first, _) = self.s.nodes.all[n as usize];
        let rhs = self.node(r, Cx::NONE);
        let pl = self.place(rhs, NONE);
        self.t_give(l, Val { is: Is::Place(pl), ..rhs });
        self.go(n);
        let val = self.unit_val();
        self.done(val, first)
    }
    fn t_give(&mut self, n: N, val: Val) {
        let (node, first, _) = self.s.nodes.all[n as usize];
        let Is::Place(pl) = val.is else {
            unreachable!("it is a place")
        };
        let ty = self.settle_if_open(val.ty);
        match node {
            Node::Path if self.s.tape.kind(first) == Kind::Underscore => {}
            Node::Group(of) => self.t_give(of, val),
            Node::Struct { fields: list, .. } | Node::Call(_, list) if self.t_is_pattern(n) => {
                self.jump(first);
                let named = !matches!(node, Node::Call(..));
                let Some((adt, variant, parts)) = self.ctor_given(ty) else {
                    return;
                };
                let is_rest = |this: &Self, i: u32| {
                    matches!(
                        this.s.nodes.all[this.kid(list, i) as usize].0,
                        Node::Range { from: NONE, to: NONE, closed: false }
                    )
                };
                let rest = (0..list.1).find(|i| is_rest(self, *i));
                if !named && (list.1 as usize != parts.len()) && (rest.is_none() || list.1 as usize > parts.len() + 1) {
                    return self.error(Wrong::PatternCount, first);
                }
                for i in 0..list.1 {
                    if rest == Some(i) {
                        continue;
                    }
                    let kid = self.kid(list, i);
                    let (at, of) = match self.s.nodes.all[kid as usize].0 {
                        Node::Init(name, of) => (Some(name), of),
                        _ => (None, kid),
                    };
                    let n = match at {
                        Some(name) => {
                            self.jump(name);
                            self.field_given(adt, variant)
                        }
                        None => Some(if rest.is_some_and(|rest| i > rest) {
                            i as usize + parts.len() - list.1 as usize
                        } else {
                            i as usize
                        }),
                    };
                    let Some(n) = n else { continue };
                    let part = self.project(pl, Proj::Field { variant, field: n as u32 });
                    let part = self.val(parts[n], Is::Place(part));
                    if of == NONE {
                        let name = at.expect("a field");
                        let tok = self.s.tape.tok(name);
                        let lhs = self.field_by_name(tok, name);
                        self.give_place(lhs, part, name);
                    } else {
                        self.t_give(of, part)
                    }
                }
            }
            Node::Unit | Node::Tuple(_) | Node::Array(_) => {
                let list = match node {
                    Node::Tuple(list) | Node::Array(list) => list,
                    _ => (0, 0),
                };
                let is_rest = |this: &Self, i: u32| {
                    matches!(
                        this.s.nodes.all[this.kid(list, i) as usize].0,
                        Node::Range { from: NONE, to: NONE, closed: false }
                    )
                };
                let rest = (0..list.1).find(|i| is_rest(self, *i));
                let is_tuple = !matches!(node, Node::Array(_));
                let Some(parts) = self.parts_given(ty, is_tuple, list.1 as usize, rest.is_some()) else {
                    return self.mismatch(Val { first, ..val });
                };
                for i in 0..list.1 {
                    if rest == Some(i) {
                        continue;
                    }
                    let part =
                        self.part_given(pl, &parts, is_tuple, i as usize, list.1 as usize, rest.map(|r| r as usize));
                    self.t_give(self.kid(list, i), part);
                }
            }
            _ => {
                let lhs = self.node(n, Cx::NONE);
                self.go(n);
                self.give_place(lhs, Val { ty, ..val }, first);
            }
        }
    }
}
