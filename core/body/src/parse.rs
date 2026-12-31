//! Reads an expression into a tree. The names in it are looked up when the walk comes to them, as only then all
//! variables are there; types and patterns are read at once.

use crate::check::*;
use crate::code::BinOp;
use crate::door::Door;
use crate::index::assign_op;
use crate::nodes::*;
use crate::problem::{Missing, Wrong};
use crate::token::Kind;
use crate::told::Written;
use derust_traits::items::CoroutineKind;

/// How tight an operator binds.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tight {
    /// `=`, `+=`
    Assign,
    Range,
    Or,
    And,
    Compare,
    BitOr,
    BitXor,
    BitAnd,
    Shift,
    Add,
    Multiply,
    As,
    /// More than any operator with two sides.
    Prefix,
}

impl Tight {
    /// Whatever an operator is, it belongs to the expression.
    pub const ANY: Tight = Tight::Assign;

    /// The next one: what the right side of an operator that groups from the left has to be.
    fn above(self) -> Tight {
        use Tight::*;
        match self {
            Assign => Range,
            Range => Or,
            Or => And,
            And => Compare,
            Compare => BitOr,
            BitOr => BitXor,
            BitXor => BitAnd,
            BitAnd => Shift,
            Shift => Add,
            Add => Multiply,
            Multiply => As,
            As | Prefix => Prefix,
        }
    }
}

fn binary_op(kind: Kind) -> Option<(BinOp, Tight)> {
    use BinOp::*;
    Some(match kind {
        Kind::EqEq => (Eq, Tight::Compare),
        Kind::Ne => (Ne, Tight::Compare),
        Kind::Lt => (Lt, Tight::Compare),
        Kind::Le => (Le, Tight::Compare),
        Kind::Gt => (Gt, Tight::Compare),
        Kind::Ge => (Ge, Tight::Compare),
        Kind::Or => (BitOr, Tight::BitOr),
        Kind::Caret => (BitXor, Tight::BitXor),
        Kind::And => (BitAnd, Tight::BitAnd),
        Kind::Shl => (Shl, Tight::Shift),
        Kind::Shr => (Shr, Tight::Shift),
        Kind::Plus => (Add, Tight::Add),
        Kind::Minus => (Sub, Tight::Add),
        Kind::Star => (Mul, Tight::Multiply),
        Kind::Slash => (Div, Tight::Multiply),
        Kind::Percent => (Rem, Tight::Multiply),
        _ => return None,
    })
}

/// An expression that ends with its block, so that a statement needs no `;` behind it.
pub fn ends_with_block(kind: Kind) -> bool {
    matches!(kind, Kind::OpenBrace | Kind::Unsafe | Kind::If | Kind::Match | Kind::Loop | Kind::While | Kind::For)
}

impl<W: Door> Check<'_, '_, W> {
    /// A node from token `first` to the one before the cursor.
    fn add(&mut self, node: Node, first: u32) -> NodeId {
        self.s.nodes.add(node, first, self.at - 1)
    }

    /// `min`: operators that bind less tight belong to the surroundings.
    pub fn parse_expr(&mut self, min: Tight) -> NodeId {
        let lhs = self.parse_prefix();
        self.parse_infix(lhs, min)
    }
    fn parse_if_there(&mut self, min: Tight) -> Option<NodeId> {
        self.starts_expr().then(|| self.parse_expr(min))
    }

    /// What follows `lhs`.
    pub fn parse_infix(&mut self, mut lhs: NodeId, min: Tight) -> NodeId {
        let first = self.s.nodes[lhs].first;
        loop {
            let (kind, sign) = (self.peek(), self.at);
            let node = if let Some((op, tight)) = binary_op(kind) {
                if tight < min {
                    return lhs;
                }
                self.next();
                let rhs = self.parse_expr(tight.above());
                Node::Binary { op, sign, lhs, rhs }
            } else {
                match kind {
                    Kind::As if Tight::As >= min => {
                        self.next();
                        let start = self.at;
                        let to = self.read_ty();
                        self.keep_written(Written::Cast(sign), start, false);
                        Node::Cast { of: lhs, to, sign }
                    }
                    Kind::AndAnd | Kind::OrOr => {
                        let and = kind == Kind::AndAnd;
                        let tight = if and { Tight::And } else { Tight::Or };
                        if tight < min || self.peek_at(1) == Kind::Let {
                            return lhs;
                        }
                        self.next();
                        let rhs = self.parse_expr(tight.above());
                        Node::Logic { and, lhs, rhs }
                    }
                    Kind::DotDot | Kind::DotDotEq if Tight::Range >= min => {
                        self.next();
                        let to = self.parse_range_end(kind);
                        Node::Range { from: Some(lhs), to, closed: kind == Kind::DotDotEq }
                    }
                    _ => {
                        let Some(op) = assign_op(kind) else { return lhs };
                        if min > Tight::Assign {
                            return lhs;
                        }
                        self.next();
                        let rhs = self.parse_expr(Tight::ANY);
                        return self.add(Node::Assign { op, sign, lhs, rhs }, first);
                    }
                }
            };
            lhs = self.add(node, first);
        }
    }

    fn parse_prefix(&mut self) -> NodeId {
        let first = self.at;
        let kind = self.peek();
        let node = match kind {
            Kind::Minus => {
                self.next();
                Node::Negate(self.parse_prefix())
            }
            Kind::Not => {
                self.next();
                Node::Not(self.parse_prefix())
            }
            Kind::Star => {
                self.next();
                Node::Deref(self.parse_prefix())
            }
            Kind::And | Kind::AndAnd => {
                let double = kind == Kind::AndAnd;
                self.next();
                if !double && self.is_raw_borrow() {
                    let mutable = self.peek_at(1) == Kind::Mut;
                    self.jump(self.at + 2);
                    Node::RawBorrow { mutable, of: self.parse_prefix() }
                } else {
                    let mutable = self.eat(Kind::Mut);
                    Node::Borrow { mutable, double, of: self.parse_prefix() }
                }
            }
            Kind::DotDot | Kind::DotDotEq => {
                self.next();
                let to = self.parse_range_end(kind);
                Node::Range { from: None, to, closed: kind == Kind::DotDotEq }
            }
            _ => {
                let of = self.parse_primary();
                return self.parse_postfix(of);
            }
        };
        self.add(node, first)
    }

    pub fn parse_postfix(&mut self, mut of: NodeId) -> NodeId {
        let first = self.s.nodes[of].first;
        loop {
            let node = match self.peek() {
                Kind::Question => {
                    self.next();
                    Node::Question(of)
                }
                Kind::OpenBracket => {
                    let close = self.s.tape.close(self.at);
                    self.next();
                    let index = self.inside(|this| this.parse_expr(Tight::ANY));
                    self.close(close);
                    Node::Index { of, index }
                }
                Kind::OpenParen => {
                    let (args, _) = self.parse_list();
                    Node::Call { callee: of, args }
                }
                Kind::Dot => self.parse_member(of),
                _ => return of,
            };
            of = self.add(node, first);
        }
    }
    /// `.name`, `.0`, `.name(..)`, `.name::<..>(..)`
    fn parse_member(&mut self, of: NodeId) -> Node {
        let name = self.at + 1;
        self.next();
        self.next();
        match self.s.tape.kind(name) {
            Kind::Ident if matches!(self.peek(), Kind::OpenParen | Kind::PathSep) => {}
            Kind::Await => return Node::Await { of, name },
            Kind::Yield => return Node::Yield(Some(of)),
            Kind::Match => {
                self.error(Missing::PostfixMatch, name);
                return Node::Field { of, name };
            }
            _ => return Node::Field { of, name },
        }
        if self.peek() == Kind::PathSep {
            self.jump(self.s.tape.angle_end(self.at + 1))
        }
        let (args, _) = self.parse_list();
        Node::Method { receiver: of, name, args }
    }

    /// `(a, b)` or `[a, b]`; and whether a comma stands at the end.
    fn parse_list(&mut self) -> (NodeList, bool) {
        let close = self.s.tape.close(self.at);
        self.next();
        let list = self.s.nodes.begin_list();
        let mut comma = false;
        self.inside(|this| {
            while this.at < close {
                let node = this.parse_expr(Tight::ANY);
                this.s.nodes.put_in_list(node);
                comma = this.eat(Kind::Comma);
                if !comma {
                    break;
                }
            }
        });
        self.close(close);
        (self.s.nodes.end_list(list), comma)
    }

    /// Where a struct literal has to stand in brackets, as its `{` would begin a block.
    fn parse_before_block(&mut self) -> NodeId {
        let before = std::mem::replace(&mut self.no_struct, true);
        let node = self.parse_expr(Tight::ANY);
        self.no_struct = before;
        node
    }
    /// `a && let P = b && c`
    fn parse_conds(&mut self) -> NodeList {
        let before = std::mem::replace(&mut self.no_struct, true);
        let begin = self.at;
        let list = self.parse_conds_here();
        // The guard of an arm may have them in all editions.
        let mut conds = (0..list.len()).map(|n| self.s.nodes.nth(list, n));
        let has_let = conds.any(|cond| matches!(self.s.nodes[cond].node, Node::Let { .. }));
        if has_let && list.len() > 1 && self.sol.door.edition_at(self.s.tape.tok(begin).at) < 2024 {
            self.error(Wrong::ChainBefore2024, begin)
        }
        self.no_struct = before;
        list
    }
    fn parse_conds_here(&mut self) -> NodeList {
        let list = self.s.nodes.begin_list();
        loop {
            let first = self.at;
            let node = if self.eat(Kind::Let) {
                let pat = self.inside(|this| this.read_pattern());
                self.expect(Kind::Eq);
                let of = self.parse_expr(Tight::And.above());
                self.add(Node::Let { pat, of }, first)
            } else {
                let node = self.parse_expr(Tight::ANY);
                let is_in_parentheses = || self.s.tape.close(first) + 1 == self.at;
                if self.peek() == Kind::AndAnd
                    && matches!(self.s.nodes[node].node, Node::Logic { and: false, .. })
                    && !(self.s.tape.kind(first) == Kind::OpenParen && is_in_parentheses())
                {
                    self.error(Wrong::OrInChain, first)
                }
                node
            };
            self.s.nodes.put_in_list(node);
            if !self.eat(Kind::AndAnd) {
                break;
            }
        }
        self.s.nodes.end_list(list)
    }
    /// Passes over a block. Gives its first token.
    fn parse_block(&mut self) -> u32 {
        let open = self.at;
        if self.peek() == Kind::OpenBrace {
            self.jump(self.s.tape.close(open) + 1)
        } else {
            self.no_rust(open)
        }
        open
    }
    /// The label behind `break` and `continue`.
    fn parse_label(&mut self) -> Option<u32> {
        if self.peek() != Kind::Lifetime || self.peek_at(1) == Kind::Colon {
            return None;
        }
        self.next();
        self.check_label(self.at - 1);
        Some(self.at - 1)
    }
    /// A label may not be named like a keyword.
    fn check_label(&mut self, tok: u32) {
        let name = self.sol.door.text(self.s.tape.tok(tok).sym);
        if crate::token::is_keyword(name.trim_start_matches('\'')) && !name.starts_with("'r#") {
            self.error(Wrong::Syntax, tok)
        }
    }

    /// An expression without what may stand before and behind it.
    pub fn parse_primary(&mut self) -> NodeId {
        let first = self.at;
        let mut name = None;
        if self.peek() == Kind::Lifetime && self.peek_at(1) == Kind::Colon {
            name = Some(first);
            self.check_label(first);
            self.jump(first + 2);
            if !matches!(self.peek(), Kind::OpenBrace | Kind::Loop | Kind::While | Kind::For) {
                self.no_rust(self.at)
            }
        }
        let kind = self.peek();
        let node = match kind {
            _ if kind.is_literal() => {
                self.next();
                Node::Literal
            }
            Kind::OpenNone | Kind::OpenParen => self.parse_group(),
            Kind::OpenBracket => self.parse_array(),
            Kind::Unsafe if self.peek_at(1) == Kind::OpenBrace => {
                self.next();
                self.parse_block();
                Node::Block
            }
            Kind::Const if self.peek_at(1) == Kind::OpenBrace => {
                self.next();
                let first = self.at;
                self.parse_block();
                let block = self.add(Node::Block, first);
                Node::ConstBlock(block)
            }
            Kind::OpenBrace => {
                let block = self.parse_block();
                name.map_or(Node::Block, |name| Node::Labeled { name, block })
            }
            Kind::If => self.parse_if(),
            Kind::Match => self.parse_match(),
            Kind::Loop => {
                self.next();
                Node::Loop { name, block: self.parse_block() }
            }
            Kind::While => {
                self.next();
                let conds = self.parse_conds();
                Node::While { name, conds, block: self.parse_block() }
            }
            Kind::For if self.peek_at(1) == Kind::Lt && matches!(self.peek_at(2), Kind::Lifetime | Kind::Gt) => {
                self.no_rust(first);
                self.jump(self.s.tape.angle_end(first + 1));
                Node::Error
            }
            Kind::For => {
                self.next();
                let pat = self.read_pattern();
                self.expect(Kind::In);
                let of = self.parse_before_block();
                Node::For { name, pat, of, block: self.parse_block() }
            }
            Kind::Return => {
                self.next();
                // In a condition, too, it may be a struct.
                Node::Return(self.inside(|this| this.parse_if_there(Tight::ANY)))
            }
            Kind::Break => {
                self.next();
                let name = self.parse_label();
                Node::Break {
                    name,
                    of: self.starts_expr().then(|| self.inside(|this| this.parse_expr(Tight::ANY))),
                }
            }
            Kind::Continue => {
                self.next();
                Node::Continue { name: self.parse_label() }
            }
            _ if let Some(kind) = self.begins_coroutine() => {
                while matches!(self.peek(), Kind::Async | Kind::Ident | Kind::Reserved) {
                    self.next()
                }
                let is_move = self.eat(Kind::Move);
                Node::Async { kind, is_move, block: self.parse_block() }
            }
            Kind::CoroutineMark => {
                self.next();
                let is_static = self.eat(Kind::Static);
                if !matches!(self.peek(), Kind::Or | Kind::OrOr | Kind::Move) {
                    self.error(Missing::AttributeInBody, first)
                }
                match self.parse_closure(false) {
                    Node::Closure(of) => Node::Coroutine { of, is_static },
                    other => other,
                }
            }
            Kind::Yield => {
                self.next();
                Node::Yield(self.starts_expr().then(|| self.inside(|this| this.parse_expr(Tight::ANY))))
            }
            Kind::Async if self.closure_follows() => {
                self.next();
                self.parse_closure(true)
            }
            Kind::Or | Kind::OrOr | Kind::Move => self.parse_closure(false),
            // Whether it may be called in a constant is asked where that is done.
            Kind::Const if matches!(self.peek_at(1), Kind::Or | Kind::OrOr | Kind::Move) => {
                self.next();
                self.parse_closure(false)
            }
            _ => self.parse_named(),
        };
        self.add(node, first)
    }

    /// What stands behind `..` or `..=`; only the first may have nothing there.
    fn parse_range_end(&mut self, sign: Kind) -> Option<NodeId> {
        let to = self.parse_if_there(Tight::Range.above());
        if to.is_none() && sign == Kind::DotDotEq {
            self.error(Wrong::Syntax, self.at - 1)
        }
        to
    }
    /// What begins with a name.
    fn parse_named(&mut self) -> Node {
        let first = self.at;
        match self.peek() {
            // In edition 2015 it is a name: `match try { .. }`.
            Kind::Ident | Kind::Reserved
                if self.peek_at(1) == Kind::OpenBrace
                    && self.text_here() == "try"
                    && self.sol.door.edition_at(self.s.tape.tok(first).at) >= 2018 =>
            {
                self.next();
                Node::Try { block: self.parse_block() }
            }
            Kind::Ident | Kind::PathSep | Kind::Crate if self.at_macro() => {
                while self.peek() != Kind::Not {
                    self.next()
                }
                let close = self.s.tape.close(self.at + 1);
                if self.sol.door.text(self.s.tape.tok(self.at - 1).sym) == "type_ascribe" {
                    self.next();
                    self.expect(Kind::OpenParen);
                    let of = self.parse_expr(Tight::Assign);
                    self.expect(Kind::Comma);
                    let to = self.read_ty();
                    self.eat(Kind::Comma);
                    self.jump(close + 1);
                    return Node::Ascribe { of, to };
                }
                self.jump(close + 1);
                Node::Macro
            }
            Kind::SelfValue if self.peek_at(1) != Kind::PathSep => {
                self.next();
                Node::SelfValue
            }
            Kind::Underscore => {
                self.next();
                Node::Path
            }
            kind if kind.begins_path() => {
                self.pass_path();
                if self.peek() == Kind::OpenBrace && !self.no_struct && self.is_struct_literal() {
                    self.parse_struct()
                } else {
                    Node::Path
                }
            }
            kind => {
                self.no_rust(first);
                if !kind.is_close() && kind != Kind::End {
                    self.next()
                }
                Node::Error
            }
        }
    }
    pub fn pass_path(&mut self) {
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
    /// The fields of a struct; the cursor is at the `{`.
    fn parse_struct(&mut self) -> Node {
        let close = self.s.tape.close(self.at);
        self.next();
        let list = self.s.nodes.begin_list();
        let mut base = None;
        self.inside(|this| {
            while this.at < close {
                if this.eat(Kind::DotDot) {
                    // `S { a, .. } = s` takes a value apart.
                    base = (this.at < close).then(|| this.parse_expr(Tight::ANY));
                    break;
                }
                let name = this.at;
                this.next();
                let of = this.eat(Kind::Colon).then(|| this.parse_expr(Tight::ANY));
                let node = this.add(Node::Init { name, of }, name);
                this.s.nodes.put_in_list(node);
                if !this.eat(Kind::Comma) {
                    break;
                }
            }
        });
        self.close(close);
        Node::Struct { fields: self.s.nodes.end_list(list), base }
    }

    /// `()`, `(a)`, `(a, b)`
    fn parse_group(&mut self) -> Node {
        if self.s.tape.close(self.at) == self.at + 1 {
            self.jump(self.at + 2);
            return Node::Unit;
        }
        match self.parse_list() {
            (list, false) if list.len() == 1 => Node::Group(self.s.nodes.nth(list, 0)),
            (list, _) => Node::Tuple(list),
        }
    }
    /// `[a, b]`, `[a; n]`
    fn parse_array(&mut self) -> Node {
        let close = self.s.tape.close(self.at);
        self.next();
        let list = self.s.nodes.begin_list();
        let mut len = None;
        self.inside(|this| {
            while this.at < close {
                let node = this.parse_expr(Tight::ANY);
                this.s.nodes.put_in_list(node);
                if this.eat(Kind::Semi) {
                    len = Some(this.at);
                    this.jump(close);
                }
                if !this.eat(Kind::Comma) {
                    break;
                }
            }
        });
        self.close(close);
        let list = self.s.nodes.end_list(list);
        match len {
            Some(len) => Node::Repeat { of: self.s.nodes.nth(list, 0), len },
            None => Node::Array(list),
        }
    }

    fn parse_if(&mut self) -> Node {
        let list = self.s.nodes.begin_list();
        loop {
            let first = self.at;
            self.next();
            let conds = self.parse_conds();
            let block = self.parse_block();
            let node = self.add(Node::Branch { conds, block }, first);
            self.s.nodes.put_in_list(node);
            if !self.eat(Kind::Else) {
                break;
            }
            if self.peek() == Kind::If {
                continue;
            }
            let first = self.at;
            self.parse_block();
            let node = self.add(Node::Block, first);
            self.s.nodes.put_in_list(node);
            break;
        }
        Node::If(self.s.nodes.end_list(list))
    }
    fn parse_match(&mut self) -> Node {
        self.next();
        let of = self.parse_before_block();
        let close = self.s.tape.close(self.at);
        self.next();
        let list = self.s.nodes.begin_list();
        self.inside(|this| {
            while this.at < close {
                let (arm, ends) = this.parse_arm();
                this.s.nodes.put_in_list(arm);
                if !this.eat(Kind::Comma) && !ends && this.at < close {
                    this.no_rust(this.at);
                    break;
                }
            }
        });
        self.jump(close + 1);
        Node::Match { of, arms: self.s.nodes.end_list(list) }
    }
    /// An arm of a `match`; and whether it ends without a comma.
    fn parse_arm(&mut self) -> (NodeId, bool) {
        let first = self.at;
        let pat = self.read_pattern();
        let guard = if self.eat(Kind::If) {
            self.parse_guard()
        } else {
            Guard::None
        };
        self.expect(Kind::FatArrow);
        let (body, ends) = self.parse_statement();
        (self.add(Node::Arm { pat, guard, body }, first), ends)
    }
    fn parse_guard(&mut self) -> Guard {
        let conds = self.parse_conds_here();
        let first = self.s.nodes.nth(conds, 0);
        match self.s.nodes[first].node {
            Node::Let { .. } => Guard::Conds(conds),
            _ if conds.len() > 1 => Guard::Conds(conds),
            _ => Guard::Value(first),
        }
    }
    /// An expression that is a statement or an arm: one that ends with its block goes on only by `.` or `?`. Gives
    /// whether it ended so.
    pub fn parse_statement(&mut self) -> (NodeId, bool) {
        let labeled = self.peek() == Kind::Lifetime;
        let is_const_block = self.peek() == Kind::Const && self.peek_at(1) == Kind::OpenBrace;
        if !ends_with_block(self.peek()) && !labeled && !is_const_block && !self.at_macro_block() {
            return (self.parse_expr(Tight::ANY), false);
        }
        let node = self.parse_primary();
        if !matches!(self.peek(), Kind::Dot | Kind::Question) {
            return (node, true);
        }
        let node = self.parse_postfix(node);
        (self.parse_infix(node, Tight::ANY), false)
    }

    /// `m! { .. }`
    fn at_macro_block(&self) -> bool {
        let mut at = self.at;
        while matches!(self.s.tape.kind(at), Kind::Ident | Kind::PathSep | Kind::Crate) {
            at += 1
        }
        at > self.at && self.s.tape.kind(at) == Kind::Not && self.s.tape.kind(at + 1) == Kind::OpenBrace
    }
    /// The type that was just read, as it is written: for a borrow checker, or if it `counts` for the reader itself, as
    /// a lifetime with a name is not bound by a closure.
    fn keep_written(&mut self, whose: Written, start: u32, counts: bool) {
        let mut toks = start..self.at;
        let names_one = counts && toks.any(|at| self.s.tape.kind(at) == Kind::Lifetime);
        if (names_one || self.tells_here())
            && let Some(ty) = self.as_written(start, |p| p.ty())
        {
            self.s.written.insert(whose, ty);
        }
    }
    /// `async {`, `gen move {`, `async gen {`
    fn begins_coroutine(&self) -> Option<CoroutineKind> {
        let is_async = self.peek() == Kind::Async;
        let gen_at = u32::from(is_async);
        let tok = self.s.tape.tok(self.at + gen_at);
        let is_gen = matches!(tok.kind, Kind::Ident | Kind::Reserved) && self.sol.door.text(tok.sym) == "gen";
        let ahead = gen_at + u32::from(is_gen);
        if ahead == 0 {
            return None;
        }
        let is_move = self.peek_at(ahead) == Kind::Move;
        if self.peek_at(ahead + u32::from(is_move)) != Kind::OpenBrace {
            return None;
        }
        // Until edition 2021 it is a name.
        let is_gen = is_gen && (is_async || is_move || self.sol.door.edition_at(tok.at) >= 2024);
        match (is_async, is_gen) {
            (true, true) => Some(CoroutineKind::AsyncGen),
            (true, false) => Some(CoroutineKind::Async),
            (false, true) => Some(CoroutineKind::Gen),
            (false, false) => None,
        }
    }
    /// `async |`, `async move |`
    fn closure_follows(&self) -> bool {
        let ahead = 1 + u32::from(self.peek_at(1) == Kind::Move);
        matches!(self.peek_at(ahead), Kind::Or | Kind::OrOr)
    }
    /// `move |a, b: T| -> U ..`
    fn parse_closure(&mut self, is_async: bool) -> Node {
        let start = self.at;
        let is_move = self.eat(Kind::Move);
        if self.peek() == Kind::OpenParen {
            self.no_rust(self.at);
            self.jump(self.s.tape.close(self.at) + 1);
            return Node::Error;
        }
        let mut params = Vec::new();
        if !self.eat(Kind::OrOr) {
            self.next();
            while !matches!(self.peek(), Kind::Or | Kind::OrOr | Kind::End) {
                let pat = self.read_param_pattern();
                let ty = self.eat(Kind::Colon).then(|| {
                    let start = self.at;
                    let ty = self.read_ty();
                    self.keep_written(Written::Param(pat), start, true);
                    ty
                });
                params.push((pat, ty));
                if !self.eat(Kind::Comma) {
                    break;
                }
            }
            // `|a||b| ..`: the second half begins another closure.
            if self.peek() == Kind::OrOr {
                self.s.tape.halve(self.at)
            } else {
                self.expect(Kind::Or)
            }
        }
        let ret = self.eat(Kind::Arrow).then(|| {
            let from = self.at;
            let ty = self.read_ty();
            self.keep_written(Written::Result(start), from, false);
            ty
        });
        // With a result it has a block, and `|| -> T { .. }()` calls the closure itself.
        let body = if ret.is_some() && self.peek() == Kind::OpenBrace {
            self.parse_primary()
        } else {
            self.parse_expr(Tight::ANY)
        };
        let params = self.s.nodes.add_params(&params);
        Node::Closure(ClosureNode { is_async, is_move, params, ret, body })
    }
}
