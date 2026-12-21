//! Recursive descent parser: tokens -> AST for the whole file.
use crate::ast::*;
use crate::lexer::{describe, sym, Lexed, Token, T};
use crate::util::{bail, Interner, Res, Symbol};

pub struct Parser<'a, 'n> {
    tokens: Vec<Token>,
    i: usize,
    ints: Vec<u64>,
    names: &'n mut Interner<'a>,
    next_id: NodeId,
    /// In the head of `if`, `while`, `match`, `for`: `path {` is not a struct literal.
    no_struct: bool,
}

/// Parses the crate; also returns the string literal table.
pub fn parse(lexed: Lexed, names: &mut Interner) -> Res<(Vec<Item>, Vec<Vec<u8>>)> {
    let mut p = Parser { tokens: lexed.tokens, i: 0, ints: lexed.ints, names, next_id: 0, no_struct: false };
    let items = p.items(T::Eof)?;
    Ok((items, lexed.strs))
}

fn binop(t: T) -> Option<(BinOp, u8)> {
    Some(match t {
        T::OrOr => (BinOp::OrOr, 1),
        T::AndAnd => (BinOp::AndAnd, 2),
        T::EqEq => (BinOp::Eq, 3),
        T::Ne => (BinOp::Ne, 3),
        T::Lt => (BinOp::Lt, 3),
        T::Gt => (BinOp::Gt, 3),
        T::Le => (BinOp::Le, 3),
        T::Ge => (BinOp::Ge, 3),
        T::Or => (BinOp::Or, 4),
        T::Caret => (BinOp::Xor, 5),
        T::And => (BinOp::And, 6),
        T::Shl => (BinOp::Shl, 7),
        T::Shr => (BinOp::Shr, 7),
        T::Plus => (BinOp::Add, 8),
        T::Minus => (BinOp::Sub, 8),
        T::Star => (BinOp::Mul, 9),
        T::Slash => (BinOp::Div, 9),
        T::Percent => (BinOp::Rem, 9),
        _ => return None,
    })
}
fn assign_op(t: T) -> Option<BinOp> {
    Some(match t {
        T::PlusEq => BinOp::Add,
        T::MinusEq => BinOp::Sub,
        T::StarEq => BinOp::Mul,
        T::SlashEq => BinOp::Div,
        T::PercentEq => BinOp::Rem,
        T::CaretEq => BinOp::Xor,
        T::AndEq => BinOp::And,
        T::OrEq => BinOp::Or,
        T::ShlEq => BinOp::Shl,
        T::ShrEq => BinOp::Shr,
        _ => return None,
    })
}
fn is_block_like(e: &Expr) -> bool {
    use ExprKind::*;
    matches!(e.kind, Block(..) | If(..) | Match(..) | While(..) | Loop(..) | For(..))
}

impl Parser<'_, '_> {
    // ---- token helpers ----
    fn tok(&self) -> T {
        self.tokens[self.i].kind
    }
    fn peek(&self, n: usize) -> T {
        self.tokens.get(self.i + n).map_or(T::Eof, |t| t.kind)
    }
    fn pos(&self) -> u32 {
        self.tokens[self.i].pos
    }
    fn bump(&mut self) -> Token {
        let t = self.tokens[self.i];
        if t.kind != T::Eof {
            self.i += 1;
        }
        t
    }
    fn eat(&mut self, t: T) -> bool {
        let hit = self.tok() == t;
        if hit {
            self.i += 1;
        }
        hit
    }
    fn unexpected<R>(&self, wanted: &str) -> Res<R> {
        bail!(self.pos(), "expected {wanted}, found `{}`", describe(self.tok()))
    }
    fn expect(&mut self, t: T) -> Res<()> {
        if self.eat(t) {
            Ok(())
        } else {
            self.unexpected(&format!("`{}`", describe(t)))
        }
    }
    fn ident(&mut self) -> Res<Symbol> {
        if self.tok() == T::Ident {
            Ok(Symbol(self.bump().val))
        } else {
            self.unexpected("identifier")
        }
    }
    fn lifetime(&mut self) -> Option<Symbol> {
        (self.tok() == T::Lifetime).then(|| Symbol(self.bump().val))
    }
    /// Replaces the current two-character token by its second half.
    fn split(&mut self, rest: T) {
        let t = &mut self.tokens[self.i];
        t.kind = rest;
        t.pos += 1;
    }
    /// Eats one `&`, splitting `&&`.
    fn eat_and(&mut self) -> bool {
        if self.tok() == T::AndAnd {
            self.split(T::And);
            return true;
        }
        self.eat(T::And)
    }
    fn expect_gt(&mut self) -> Res<()> {
        match self.tok() {
            T::Shr => self.split(T::Gt),
            T::Ge => self.split(T::Eq),
            T::ShrEq => self.split(T::Ge),
            _ => return self.expect(T::Gt),
        }
        Ok(())
    }
    /// Comma-separated list up to and including `close`; the opening token has been eaten.
    fn list<R>(&mut self, close: T, mut f: impl FnMut(&mut Self) -> Res<R>) -> Res<Vec<R>> {
        let mut v = Vec::new();
        while self.tok() != close {
            v.push(f(self)?);
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(close)?;
        Ok(v)
    }
    fn new_id(&mut self) -> NodeId {
        self.next_id += 1;
        self.next_id - 1
    }
    fn mk(&mut self, pos: u32, kind: ExprKind) -> Expr {
        Expr { id: self.new_id(), pos, kind }
    }
    fn mk_pat(&mut self, pos: u32, kind: PatKind) -> Pat {
        Pat { id: self.new_id(), pos, kind }
    }
    /// Runs `f` with node ids starting from zero; returns the number of ids used.
    fn body<R>(&mut self, f: impl FnOnce(&mut Self) -> Res<R>) -> Res<(R, u32)> {
        let saved = (std::mem::take(&mut self.next_id), std::mem::take(&mut self.no_struct));
        let r = f(self)?;
        let n = self.next_id;
        (self.next_id, self.no_struct) = saved;
        Ok((r, n))
    }
    fn anon_const(&mut self) -> Res<AnonConst> {
        let (expr, nodes) = self.body(|p| p.expr())?;
        Ok(AnonConst { expr, nodes })
    }

    // ---- items ----
    fn items(&mut self, close: T) -> Res<Vec<Item>> {
        while self.tok() == T::Hash && self.peek(1) == T::Not {
            self.i += 2;
            self.attr_body()?;
        }
        let mut v = Vec::new();
        while self.tok() != close {
            v.push(self.item()?);
        }
        self.expect(close)?;
        Ok(v)
    }
    fn outer_attrs(&mut self) -> Res<()> {
        while self.eat(T::Hash) {
            self.attr_body()?;
        }
        Ok(())
    }
    /// `[name ...]`: accepts the harmless attributes of the spec and rejects the rest.
    fn attr_body(&mut self) -> Res<()> {
        self.expect(T::LBracket)?;
        let pos = self.pos();
        let name = self.ident()?;
        let name = self.names.name(name);
        let derive = name == "derive";
        if !derive && !["allow", "warn", "deny", "expect", "inline", "cold", "must_use", "repr", "doc"].contains(&name) {
            bail!(pos, "unsupported attribute `{name}`");
        }
        let mut depth = 0;
        loop {
            match self.tok() {
                T::Eof => return self.unexpected("`]`"),
                T::RBracket if depth == 0 => break,
                T::LParen | T::LBracket | T::LBrace => depth += 1,
                T::RParen | T::RBracket | T::RBrace => depth -= 1,
                T::Ident if derive => {
                    let d = self.names.name(Symbol(self.tokens[self.i].val));
                    if d != "Clone" && d != "Copy" {
                        bail!(self.pos(), "cannot derive `{d}`");
                    }
                }
                _ => {}
            }
            self.i += 1;
        }
        self.expect(T::RBracket)
    }
    fn vis(&mut self) -> Res<Vis> {
        if !self.eat(T::Pub) {
            return Ok(Vis::Private);
        }
        // `pub (T)` in a tuple struct is not a restriction.
        if self.tok() != T::LParen || !matches!(self.peek(1), T::Crate | T::SelfLower | T::Super | T::In)
            || (self.peek(1) != T::In && self.peek(2) != T::RParen)
        {
            return Ok(Vis::Public);
        }
        self.i += 1;
        let vis = if self.eat(T::Crate) {
            Vis::Crate
        } else {
            self.eat(T::In);
            Vis::In(self.simple_path()?)
        };
        self.expect(T::RParen)?;
        Ok(vis)
    }
    fn item(&mut self) -> Res<Item> {
        self.outer_attrs()?;
        let pos = self.pos();
        let vis = self.vis()?;
        let kind = match self.tok() {
            T::Mod => {
                self.i += 1;
                let name = self.ident()?;
                self.expect(T::LBrace)?;
                ItemKind::Mod(name, self.items(T::RBrace)?)
            }
            T::Use => {
                self.i += 1;
                let tree = self.use_tree()?;
                self.expect(T::Semi)?;
                ItemKind::Use(tree)
            }
            T::Unsafe if self.peek(1) == T::Extern => {
                self.i += 1;
                self.extern_block()?
            }
            T::Extern => self.extern_block()?,
            T::Fn | T::Unsafe => ItemKind::Fn(self.function(false)?),
            T::Struct => ItemKind::Struct(self.structure()?),
            T::Enum => ItemKind::Enum(self.enumeration()?),
            T::Impl => {
                self.i += 1;
                self.generics()?;
                let ty = self.ty()?;
                if self.tok() == T::For {
                    bail!(self.pos(), "trait impls are not supported");
                }
                self.expect(T::LBrace)?;
                let mut items = Vec::new();
                while !self.eat(T::RBrace) {
                    self.outer_attrs()?;
                    let pos = self.pos();
                    let vis = self.vis()?;
                    let kind = match self.tok() {
                        T::Const => self.constant()?,
                        T::Fn | T::Unsafe => ItemKind::Fn(self.function(true)?),
                        _ => return self.unexpected("associated item"),
                    };
                    items.push(Item { pos, vis, kind });
                }
                ItemKind::Impl(ty, items)
            }
            T::Const | T::Static => self.constant()?,
            T::Type => {
                self.i += 1;
                let name = self.ident()?;
                self.generics()?;
                self.expect(T::Eq)?;
                let ty = self.ty()?;
                self.expect(T::Semi)?;
                ItemKind::Alias(name, ty)
            }
            T::Trait => bail!(pos, "traits are not supported"),
            _ => return self.unexpected("item"),
        };
        Ok(Item { pos, vis, kind })
    }
    fn use_tree(&mut self) -> Res<UseTree> {
        let pos = self.pos();
        let mut prefix = Vec::new();
        let kind = loop {
            match self.tok() {
                T::Star => {
                    self.i += 1;
                    break UseKind::Glob;
                }
                T::LBrace => {
                    self.i += 1;
                    break UseKind::Group(self.list(T::RBrace, |p| p.use_tree())?);
                }
                _ => prefix.push(self.path_seg(false)?),
            }
            if !self.eat(T::ColonColon) {
                break UseKind::Simple(if self.eat(T::As) { Some(self.ident()?) } else { None });
            }
        };
        Ok(UseTree { pos, prefix, kind })
    }
    fn path_seg(&mut self, allow_self_ty: bool) -> Res<Symbol> {
        match self.tok() {
            T::Ident | T::Crate | T::SelfLower | T::Super => Ok(Symbol(self.bump().val)),
            T::SelfUpper if allow_self_ty => Ok(Symbol(self.bump().val)),
            _ => self.unexpected("path"),
        }
    }
    fn simple_path(&mut self) -> Res<Path> {
        let pos = self.pos();
        let mut segs = vec![self.path_seg(false)?];
        while self.eat(T::ColonColon) {
            segs.push(self.path_seg(false)?);
        }
        Ok(Path { pos, segs, turbofish: None })
    }
    /// `<'a, 'b>` or nothing.
    fn generics(&mut self) -> Res<()> {
        if self.eat(T::Lt) {
            while self.tok() == T::Lifetime {
                self.i += 1;
                if !self.eat(T::Comma) {
                    break;
                }
            }
            self.expect_gt()?;
        }
        Ok(())
    }
    fn extern_block(&mut self) -> Res<ItemKind> {
        self.expect(T::Extern)?;
        self.expect(T::Str)?;
        self.expect(T::LBrace)?;
        let mut items = Vec::new();
        while !self.eat(T::RBrace) {
            self.outer_attrs()?;
            let pos = self.pos();
            let vis = self.vis()?;
            self.expect(T::Fn)?;
            let name = self.ident()?;
            self.expect(T::LParen)?;
            let (params, nodes) = self.body(|p| p.list(T::RParen, |p| p.param()))?;
            let ret = self.ret_type()?;
            self.expect(T::Semi)?;
            let f = Fn { name, self_param: None, params, ret, body: None, nodes };
            items.push(Item { pos, vis, kind: ItemKind::Fn(f) });
        }
        Ok(ItemKind::Extern(items))
    }
    fn param(&mut self) -> Res<(Pat, Type)> {
        let pat = self.pat_no_alt()?;
        self.expect(T::Colon)?;
        Ok((pat, self.ty()?))
    }
    fn ret_type(&mut self) -> Res<Option<Type>> {
        if !self.eat(T::Arrow) {
            return Ok(None);
        }
        let pos = self.pos();
        if self.eat(T::Not) {
            return Ok(Some(Type { pos, kind: TypeKind::Never }));
        }
        self.ty().map(Some)
    }
    fn function(&mut self, assoc: bool) -> Res<Fn> {
        self.eat(T::Unsafe);
        self.expect(T::Fn)?;
        let name = self.ident()?;
        self.generics()?;
        self.expect(T::LParen)?;
        let (mut f, nodes) = self.body(|p| {
            let self_param = p.self_param(assoc)?;
            let params = if self_param.is_some() && !p.eat(T::Comma) {
                p.expect(T::RParen)?;
                Vec::new()
            } else {
                p.list(T::RParen, |p| p.param())?
            };
            let ret = p.ret_type()?;
            let body = Some(p.block_expr()?);
            Ok(Fn { name, self_param, params, ret, body, nodes: 0 })
        })?;
        f.nodes = nodes;
        Ok(f)
    }
    fn self_param(&mut self, assoc: bool) -> Res<Option<(SelfKind, NodeId)>> {
        let (kind, len) = match (self.tok(), self.peek(1), self.peek(2), self.peek(3)) {
            (T::SelfLower, ..) => (SelfKind::Value, 1),
            (T::Mut, T::SelfLower, ..) => (SelfKind::Value, 2),
            (T::And, T::SelfLower, ..) => (SelfKind::Ref, 2),
            (T::And, T::Lifetime, T::SelfLower, _) => (SelfKind::Ref, 3),
            (T::And, T::Mut, T::SelfLower, _) => (SelfKind::RefMut, 3),
            (T::And, T::Lifetime, T::Mut, T::SelfLower) => (SelfKind::RefMut, 4),
            _ => return Ok(None),
        };
        if !assoc {
            bail!(self.pos(), "`self` parameter outside an impl");
        }
        self.i += len;
        Ok(Some((kind, self.new_id())))
    }
    fn named_fields(&mut self) -> Res<Vec<(Symbol, Type)>> {
        self.expect(T::LBrace)?;
        self.list(T::RBrace, |p| {
            p.outer_attrs()?;
            p.vis()?;
            let name = p.ident()?;
            p.expect(T::Colon)?;
            Ok((name, p.ty()?))
        })
    }
    fn tuple_fields(&mut self) -> Res<Vec<(Symbol, Type)>> {
        self.expect(T::LParen)?;
        self.list(T::RParen, |p| {
            p.outer_attrs()?;
            p.vis()?;
            Ok((sym::SELF, p.ty()?))
        })
    }
    fn structure(&mut self) -> Res<Struct> {
        self.expect(T::Struct)?;
        let name = self.ident()?;
        self.generics()?;
        let (ctor, fields) = match self.tok() {
            T::LBrace => (CtorKind::Named, self.named_fields()?),
            T::LParen => {
                let f = self.tuple_fields()?;
                self.expect(T::Semi)?;
                (CtorKind::Tuple, f)
            }
            _ => {
                self.expect(T::Semi)?;
                (CtorKind::Unit, Vec::new())
            }
        };
        Ok(Struct { name, ctor, fields })
    }
    fn enumeration(&mut self) -> Res<Enum> {
        self.expect(T::Enum)?;
        let name = self.ident()?;
        self.generics()?;
        self.expect(T::LBrace)?;
        let variants = self.list(T::RBrace, |p| {
            p.outer_attrs()?;
            let pos = p.pos();
            let name = p.ident()?;
            let (ctor, fields) = match p.tok() {
                T::LBrace => (CtorKind::Named, p.named_fields()?),
                T::LParen => (CtorKind::Tuple, p.tuple_fields()?),
                _ => (CtorKind::Unit, Vec::new()),
            };
            let discr = if p.eat(T::Eq) { Some(p.anon_const()?) } else { None };
            Ok(Variant { pos, name, ctor, fields, discr })
        })?;
        Ok(Enum { name, variants })
    }
    /// `const` and `static` items.
    fn constant(&mut self) -> Res<ItemKind> {
        let is_static = self.bump().kind == T::Static;
        let mutable = is_static && self.eat(T::Mut);
        let name = self.ident()?;
        self.expect(T::Colon)?;
        let ty = self.ty()?;
        self.expect(T::Eq)?;
        let init = self.anon_const()?;
        self.expect(T::Semi)?;
        let c = Const { name, mutable, ty, init };
        Ok(if is_static { ItemKind::Static(c) } else { ItemKind::Const(c) })
    }

    // ---- types ----
    fn ty(&mut self) -> Res<Type> {
        let pos = self.pos();
        let kind = match self.tok() {
            T::And | T::AndAnd => {
                self.eat_and();
                self.lifetime();
                let m = self.eat(T::Mut);
                TypeKind::Ref(m, Box::new(self.ty()?))
            }
            T::Star => {
                self.i += 1;
                let m = self.eat(T::Mut);
                if !m {
                    self.expect(T::Const)?;
                }
                TypeKind::Ptr(m, Box::new(self.ty()?))
            }
            T::LBracket => {
                self.i += 1;
                let elem = Box::new(self.ty()?);
                let kind = if self.eat(T::Semi) {
                    TypeKind::Array(elem, Box::new(self.anon_const()?))
                } else {
                    TypeKind::Slice(elem)
                };
                self.expect(T::RBracket)?;
                kind
            }
            T::LParen => {
                self.i += 1;
                let mut v = self.list(T::RParen, |p| p.ty())?;
                if v.len() == 1 && self.tokens[self.i - 2].kind != T::Comma {
                    return Ok(v.pop().unwrap());
                }
                TypeKind::Tuple(v)
            }
            _ => {
                let mut segs = vec![self.path_seg(true)?];
                self.generics()?;
                while self.eat(T::ColonColon) {
                    segs.push(self.path_seg(false)?);
                    self.generics()?;
                }
                TypeKind::Path(Path { pos, segs, turbofish: None })
            }
        };
        Ok(Type { pos, kind })
    }

    // ---- patterns ----
    fn pattern(&mut self) -> Res<Pat> {
        let pos = self.pos();
        self.eat(T::Or);
        let first = self.pat_no_alt()?;
        if self.tok() != T::Or {
            return Ok(first);
        }
        let mut alts = vec![first];
        while self.eat(T::Or) {
            alts.push(self.pat_no_alt()?);
        }
        Ok(self.mk_pat(pos, PatKind::Or(alts)))
    }
    /// Patterns up to `close`, with an optional final `..`.
    fn pat_list(&mut self, close: T) -> Res<(Vec<Pat>, bool)> {
        let mut v = Vec::new();
        let mut rest = false;
        while self.tok() != close {
            if self.eat(T::DotDot) {
                rest = true;
                break;
            }
            v.push(self.pattern()?);
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(close)?;
        Ok((v, rest))
    }
    fn pat_no_alt(&mut self) -> Res<Pat> {
        let pos = self.pos();
        let kind = match self.tok() {
            T::Underscore => {
                self.i += 1;
                PatKind::Wild
            }
            T::And | T::AndAnd => {
                self.eat_and();
                self.eat(T::Mut); // the pattern matches a `&mut`; it does not bind mutably
                PatKind::Ref(Box::new(self.pat_no_alt()?))
            }
            T::LParen => {
                self.i += 1;
                let (mut pats, rest) = self.pat_list(T::RParen)?;
                if pats.len() == 1 && !rest && self.tokens[self.i - 2].kind != T::Comma {
                    return Ok(pats.pop().unwrap());
                }
                PatKind::Tuple { pats, rest }
            }
            T::Ref | T::Mut => self.binding()?,
            T::Ident if !matches!(self.peek(1), T::ColonColon | T::LParen | T::LBrace | T::DotDotEq) => self.binding()?,
            T::Minus | T::Int | T::Char | T::Byte | T::True | T::False => {
                let lo = self.pat_atom()?;
                return self.pat_range(lo);
            }
            _ => {
                let path = Box::new(self.expr_path()?);
                match self.tok() {
                    T::LParen => {
                        self.i += 1;
                        let (pats, rest) = self.pat_list(T::RParen)?;
                        PatKind::TupleStruct { path, pats, rest }
                    }
                    T::LBrace => {
                        self.i += 1;
                        let (fields, rest) = self.field_pats()?;
                        PatKind::Struct { path, fields, rest }
                    }
                    _ => {
                        let lo = self.mk_pat(pos, PatKind::Path(path));
                        return self.pat_range(lo);
                    }
                }
            }
        };
        Ok(self.mk_pat(pos, kind))
    }
    fn binding(&mut self) -> Res<PatKind> {
        let r = self.eat(T::Ref);
        let m = self.eat(T::Mut);
        let name = self.ident()?;
        let sub = if self.eat(T::At) { Some(Box::new(self.pat_no_alt()?)) } else { None };
        Ok(PatKind::Ident { by_ref: r.then_some(m), mutable: m && !r, name, sub })
    }
    /// A literal or path: an end of a range pattern.
    fn pat_atom(&mut self) -> Res<Pat> {
        let pos = self.pos();
        let neg = self.eat(T::Minus);
        let kind = match self.tok() {
            T::Int => {
                let t = self.bump();
                PatKind::Int { neg, value: self.ints[t.val as usize], suffix: t.suffix }
            }
            _ if neg => return self.unexpected("integer"),
            T::Char => PatKind::Char(self.bump().val),
            T::Byte => PatKind::Byte(self.bump().val as u8),
            T::True | T::False => PatKind::Bool(self.bump().kind == T::True),
            _ => PatKind::Path(Box::new(self.expr_path()?)),
        };
        Ok(self.mk_pat(pos, kind))
    }
    fn pat_range(&mut self, lo: Pat) -> Res<Pat> {
        if !self.eat(T::DotDotEq) {
            return Ok(lo);
        }
        let hi = self.pat_atom()?;
        Ok(self.mk_pat(lo.pos, PatKind::Range(Box::new(lo), Box::new(hi))))
    }
    fn field_pats(&mut self) -> Res<(Vec<FieldPat>, bool)> {
        let mut v = Vec::new();
        let mut rest = false;
        while self.tok() != T::RBrace {
            if self.eat(T::DotDot) {
                rest = true;
                break;
            }
            let id = self.new_id();
            let pos = self.pos();
            if self.tok() == T::Ident && self.peek(1) == T::Colon {
                let name = self.ident()?;
                self.i += 1;
                v.push(FieldPat { id, name, pat: self.pattern()? });
            } else {
                let r = self.eat(T::Ref);
                let m = self.eat(T::Mut);
                let name = self.ident()?;
                let kind = PatKind::Ident { by_ref: r.then_some(m), mutable: m && !r, name, sub: None };
                let pat = self.mk_pat(pos, kind);
                v.push(FieldPat { id, name, pat });
            }
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(T::RBrace)?;
        Ok((v, rest))
    }

    // ---- statements ----
    fn block_expr(&mut self) -> Res<Expr> {
        let pos = self.pos();
        self.expect(T::LBrace)?;
        let saved = std::mem::replace(&mut self.no_struct, false);
        let mut stmts = Vec::new();
        let mut tail = None;
        while !self.eat(T::RBrace) {
            if self.eat(T::Semi) {
                continue;
            }
            if self.eat(T::Let) {
                let pat = self.pat_no_alt()?;
                let ty = if self.eat(T::Colon) { Some(self.ty()?) } else { None };
                let init = if self.eat(T::Eq) { Some(self.expr()?) } else { None };
                self.expect(T::Semi)?;
                stmts.push(Stmt::Let { pat, ty, init });
                continue;
            }
            let expr = if self.at_block_like() {
                let e = self.block_like_stmt()?;
                if is_block_like(&e) && self.tok() != T::RBrace {
                    let semi = self.eat(T::Semi);
                    stmts.push(Stmt::Expr { expr: e, semi });
                    continue;
                }
                e
            } else {
                self.expr()?
            };
            if self.eat(T::RBrace) {
                tail = Some(expr);
                break;
            }
            self.expect(T::Semi)?;
            stmts.push(Stmt::Expr { expr, semi: true });
        }
        self.no_struct = saved;
        Ok(self.mk(pos, ExprKind::Block(Box::new(Block { stmts, tail }))))
    }
    /// A block-like expression where a statement or arm body starts. It ends the expression, unless a method
    /// call or field access follows.
    fn block_like_stmt(&mut self) -> Res<Expr> {
        let e = self.block_like()?;
        if self.tok() != T::Dot {
            return Ok(e);
        }
        let e = self.postfix_from(e)?;
        let e = self.cast_from(e)?;
        let e = self.binary_from(e, 0)?;
        self.assign_from(e)
    }
    fn at_block_like(&self) -> bool {
        use T::*;
        matches!(self.tok(), LBrace | Unsafe | If | Match | While | Loop | For | Lifetime)
    }
    fn block_like(&mut self) -> Res<Expr> {
        let pos = self.pos();
        let label = self.lifetime();
        if label.is_some() {
            self.expect(T::Colon)?;
            if !matches!(self.tok(), T::While | T::Loop | T::For) {
                return self.unexpected("loop after label");
            }
        }
        let kind = match self.tok() {
            T::LBrace => return self.block_expr(),
            T::Unsafe => {
                self.i += 1;
                return self.block_expr();
            }
            T::If => {
                self.i += 1;
                let cond = Box::new(self.cond()?);
                let then = Box::new(self.block_expr()?);
                let els = if !self.eat(T::Else) {
                    None
                } else if self.tok() == T::If {
                    Some(Box::new(self.block_like()?))
                } else {
                    Some(Box::new(self.block_expr()?))
                };
                ExprKind::If(cond, then, els)
            }
            T::Match => {
                self.i += 1;
                let scrutinee = Box::new(self.expr_ns()?);
                ExprKind::Match(scrutinee, self.arms()?)
            }
            T::While => {
                self.i += 1;
                let cond = Box::new(self.cond()?);
                ExprKind::While(label, cond, Box::new(self.block_expr()?))
            }
            T::Loop => {
                self.i += 1;
                ExprKind::Loop(label, Box::new(self.block_expr()?))
            }
            T::For => {
                self.i += 1;
                let pat = self.pat_no_alt()?;
                self.expect(T::In)?;
                let paren = self.tok() == T::LParen && self.paren_ends_head();
                if paren {
                    self.i += 1;
                }
                let start = if paren { self.nested(|p| p.expr())? } else { self.expr_ns()? };
                let inclusive = self.eat(T::DotDotEq);
                if !inclusive {
                    self.expect(T::DotDot)?;
                }
                let end = if paren { self.nested(|p| p.expr())? } else { self.expr_ns()? };
                if paren {
                    self.expect(T::RParen)?;
                }
                let body = self.block_expr()?;
                ExprKind::For(Box::new(For { label, pat, start, end, inclusive, body }))
            }
            _ => return self.unexpected("block"),
        };
        Ok(self.mk(pos, kind))
    }
    /// At `(` in a `for` head: is the matching `)` directly followed by the loop body?
    fn paren_ends_head(&self) -> bool {
        let (mut depth, mut j) = (0, self.i);
        loop {
            match self.tokens[j].kind {
                T::LParen => depth += 1,
                T::RParen => depth -= 1,
                T::Eof => return false,
                _ => {}
            }
            j += 1;
            if depth == 0 {
                return self.tokens[j].kind == T::LBrace;
            }
        }
    }
    fn cond(&mut self) -> Res<Cond> {
        if self.eat(T::Let) {
            let pat = self.pattern()?;
            self.expect(T::Eq)?;
            let e = self.expr_ns()?;
            if let ExprKind::Binary(BinOp::AndAnd | BinOp::OrOr, ..) = e.kind {
                if self.tokens[self.i - 1].kind != T::RParen {
                    bail!(e.pos, "let chains are not supported");
                }
            }
            return Ok(Cond::Let(pat, e));
        }
        Ok(Cond::Expr(self.expr_ns()?))
    }
    fn arms(&mut self) -> Res<Vec<Arm>> {
        self.expect(T::LBrace)?;
        while self.tok() == T::Hash && self.peek(1) == T::Not {
            self.i += 2;
            self.attr_body()?;
        }
        self.nested(|p| {
            let mut arms = Vec::new();
            while !p.eat(T::RBrace) {
                let pat = p.pattern()?;
                let guard = if p.eat(T::If) { Some(p.expr()?) } else { None };
                p.expect(T::FatArrow)?;
                let body = if p.at_block_like() { p.block_like_stmt()? } else { p.expr()? };
                if !p.eat(T::Comma) && p.tok() != T::RBrace && !is_block_like(&body) {
                    return p.unexpected("`,` or `}`");
                }
                arms.push(Arm { pat, guard, body });
            }
            Ok(arms)
        })
    }

    // ---- expressions ----
    /// Lifts the no-struct restriction inside delimiters.
    fn nested<R>(&mut self, f: impl FnOnce(&mut Self) -> Res<R>) -> Res<R> {
        let saved = std::mem::replace(&mut self.no_struct, false);
        let r = f(self);
        self.no_struct = saved;
        r
    }
    fn expr_ns(&mut self) -> Res<Expr> {
        let saved = std::mem::replace(&mut self.no_struct, true);
        let r = self.expr();
        self.no_struct = saved;
        r
    }
    fn expr(&mut self) -> Res<Expr> {
        let lhs = self.binary(0)?;
        self.assign_from(lhs)
    }
    fn assign_from(&mut self, lhs: Expr) -> Res<Expr> {
        let pos = self.pos();
        if self.eat(T::Eq) {
            let rhs = self.expr()?;
            return Ok(self.mk(pos, ExprKind::Assign(Box::new(lhs), Box::new(rhs))));
        }
        if let Some(op) = assign_op(self.tok()) {
            self.i += 1;
            let rhs = self.expr()?;
            return Ok(self.mk(pos, ExprKind::AssignOp(op, Box::new(lhs), Box::new(rhs))));
        }
        Ok(lhs)
    }
    fn binary(&mut self, min: u8) -> Res<Expr> {
        let e = self.unary()?;
        let e = self.cast_from(e)?;
        self.binary_from(e, min)
    }
    /// Precedence climbing: extends `lhs` with operators binding tighter than `min`.
    fn binary_from(&mut self, mut lhs: Expr, min: u8) -> Res<Expr> {
        while let Some((op, prec)) = binop(self.tok()) {
            if prec <= min {
                break;
            }
            let pos = self.bump().pos;
            let rhs = self.binary(prec)?;
            if op.is_cmp() && matches!(binop(self.tok()), Some((next, _)) if next.is_cmp()) {
                bail!(self.pos(), "comparison operators cannot be chained");
            }
            lhs = self.mk(pos, ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)));
        }
        Ok(lhs)
    }
    fn cast_from(&mut self, mut e: Expr) -> Res<Expr> {
        while self.tok() == T::As {
            let pos = self.bump().pos;
            let ty = Box::new(self.ty()?);
            e = self.mk(pos, ExprKind::Cast(Box::new(e), ty));
        }
        Ok(e)
    }
    fn unary(&mut self) -> Res<Expr> {
        let pos = self.pos();
        let op = match self.tok() {
            T::Minus => UnOp::Neg,
            T::Not => UnOp::Not,
            T::Star => UnOp::Deref,
            T::And | T::AndAnd => {
                self.eat_and();
                let m = self.eat(T::Mut);
                let e = Box::new(self.unary()?);
                return Ok(self.mk(pos, ExprKind::AddrOf(m, e)));
            }
            _ => {
                let e = self.primary()?;
                return self.postfix_from(e);
            }
        };
        self.i += 1;
        let e = Box::new(self.unary()?);
        Ok(self.mk(pos, ExprKind::Unary(op, e)))
    }
    fn postfix_from(&mut self, mut e: Expr) -> Res<Expr> {
        loop {
            let pos = self.pos();
            let base = match self.tok() {
                T::Dot | T::LParen | T::LBracket => Box::new(e),
                _ => return Ok(e),
            };
            let kind = match self.bump().kind {
                T::Dot => {
                    if self.tok() == T::Int {
                        let t = self.bump();
                        ExprKind::Field(base, FieldName::Index(self.ints[t.val as usize].min(u32::MAX as u64) as u32))
                    } else {
                        let name = self.ident()?;
                        if self.eat(T::LParen) {
                            let args = self.nested(|p| p.list(T::RParen, |p| p.expr()))?;
                            ExprKind::MethodCall(base, name, args)
                        } else {
                            ExprKind::Field(base, FieldName::Named(name))
                        }
                    }
                }
                T::LParen => ExprKind::Call(base, self.nested(|p| p.list(T::RParen, |p| p.expr()))?),
                _ => {
                    let kind = self.nested(|p| p.index(base))?;
                    self.expect(T::RBracket)?;
                    kind
                }
            };
            e = self.mk(pos, kind);
        }
    }
    fn index(&mut self, base: Box<Expr>) -> Res<ExprKind> {
        let start = if matches!(self.tok(), T::DotDot | T::DotDotEq) { None } else { Some(self.expr()?) };
        let inclusive = match self.tok() {
            T::DotDot => false,
            T::DotDotEq => true,
            _ => return Ok(ExprKind::Index(base, Box::new(start.unwrap()))),
        };
        self.i += 1;
        let end = if self.tok() == T::RBracket && !inclusive { None } else { Some(self.expr()?) };
        Ok(ExprKind::RangeIndex(base, Box::new(RangeArgs { start, end, inclusive })))
    }
    /// A path in expression or pattern position.
    fn expr_path(&mut self) -> Res<Path> {
        let pos = self.pos();
        let mut path = Path { pos, segs: vec![self.path_seg(true)?], turbofish: None };
        while self.eat(T::ColonColon) {
            if self.eat(T::Lt) {
                path.turbofish = Some(Box::new(self.ty()?));
                self.expect_gt()?;
                break;
            }
            path.segs.push(self.path_seg(false)?);
        }
        Ok(path)
    }
    fn expr_starts(&self) -> bool {
        use T::*;
        match self.tok() {
            Semi | RBrace | RParen | RBracket | Comma | FatArrow | Eof => false,
            LBrace => !self.no_struct,
            _ => true,
        }
    }
    fn primary(&mut self) -> Res<Expr> {
        if self.at_block_like() {
            return self.block_like();
        }
        let pos = self.pos();
        let kind = match self.tok() {
            T::Int => {
                let t = self.bump();
                ExprKind::Int(self.ints[t.val as usize], t.suffix)
            }
            T::Char => ExprKind::Char(self.bump().val),
            T::Byte => ExprKind::Byte(self.bump().val as u8),
            T::Str => ExprKind::Str(self.bump().val),
            T::ByteStr => ExprKind::ByteStr(self.bump().val),
            T::True | T::False => ExprKind::Bool(self.bump().kind == T::True),
            T::LParen => {
                self.i += 1;
                let mut v = self.nested(|p| p.list(T::RParen, |p| p.expr()))?;
                if v.len() == 1 && self.tokens[self.i - 2].kind != T::Comma {
                    return Ok(v.pop().unwrap());
                }
                ExprKind::Tuple(v)
            }
            T::LBracket => {
                self.i += 1;
                self.nested(|p| {
                    if p.eat(T::RBracket) {
                        return Ok(ExprKind::Array(Vec::new()));
                    }
                    let first = p.expr()?;
                    if p.eat(T::Semi) {
                        let n = Box::new(p.anon_const()?);
                        p.expect(T::RBracket)?;
                        return Ok(ExprKind::Repeat(Box::new(first), n));
                    }
                    let mut v = vec![first];
                    if p.eat(T::Comma) {
                        v.extend(p.list(T::RBracket, |p| p.expr())?);
                    } else {
                        p.expect(T::RBracket)?;
                    }
                    Ok(ExprKind::Array(v))
                })?
            }
            T::Return => {
                self.i += 1;
                ExprKind::Return(if self.expr_starts() { Some(Box::new(self.expr()?)) } else { None })
            }
            T::Break => {
                self.i += 1;
                let label = self.lifetime();
                ExprKind::Break(label, if self.expr_starts() { Some(Box::new(self.expr()?)) } else { None })
            }
            T::Continue => {
                self.i += 1;
                ExprKind::Continue(self.lifetime())
            }
            T::Ident if self.peek(1) != T::ColonColon && (self.no_struct || self.peek(1) != T::LBrace) => {
                ExprKind::Ident(Symbol(self.bump().val))
            }
            T::Ident | T::Crate | T::SelfLower | T::SelfUpper | T::Super => {
                let path = self.expr_path()?;
                if self.tok() == T::LBrace && !self.no_struct {
                    self.i += 1;
                    ExprKind::Struct(Box::new(self.nested(|p| p.struct_body(path))?))
                } else if path.segs.len() == 1 && path.turbofish.is_none() {
                    ExprKind::Ident(path.segs[0])
                } else {
                    ExprKind::Path(Box::new(path))
                }
            }
            _ => return self.unexpected("expression"),
        };
        Ok(self.mk(pos, kind))
    }
    fn struct_body(&mut self, path: Path) -> Res<StructLit> {
        let mut fields = Vec::new();
        let mut base = None;
        while self.tok() != T::RBrace {
            if self.eat(T::DotDot) {
                base = Some(self.expr()?);
                break;
            }
            let id = self.new_id();
            let pos = self.pos();
            if self.tok() == T::Int {
                let t = self.bump();
                self.expect(T::Colon)?;
                let name = FieldName::Index(self.ints[t.val as usize].min(u32::MAX as u64) as u32);
                fields.push(FieldInit { id, name, expr: self.expr()? });
            } else {
                let name = self.ident()?;
                let expr = if self.eat(T::Colon) { self.expr()? } else { self.mk(pos, ExprKind::Ident(name)) };
                fields.push(FieldInit { id, name: FieldName::Named(name), expr });
            }
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(T::RBrace)?;
        Ok(StructLit { path, fields, base })
    }
}
