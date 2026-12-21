//! The abstract syntax tree. Positions are byte offsets.
//!
//! Every expression, pattern, field initialiser and field pattern has a `NodeId`, dense within its body (a fn
//! body, or a constant expression). The type checker's annotations are stored in a table indexed by it.
use crate::types::IntTy;
use crate::util::Symbol;

pub type NodeId = u32;

pub struct Path {
    pub pos: u32,
    pub segs: Vec<Symbol>,
    /// The `T` of `size_of::<T>`.
    pub turbofish: Option<Box<Type>>,
}

pub struct Type {
    pub pos: u32,
    pub kind: TypeKind,
}
pub enum TypeKind {
    Path(Path),
    Ref(bool, Box<Type>),
    Ptr(bool, Box<Type>),
    Array(Box<Type>, Box<AnonConst>),
    Slice(Box<Type>),
    Tuple(Vec<Type>),
    Never,
}

/// A constant expression that is a body of its own.
pub struct AnonConst {
    pub expr: Expr,
    pub nodes: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BinOp {
    Add, Sub, Mul, Div, Rem, And, Or, Xor, Shl, Shr, Eq, Ne, Lt, Le, Gt, Ge, AndAnd, OrOr,
}
impl BinOp {
    pub fn is_cmp(self) -> bool {
        matches!(self, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
    }
    pub fn is_shift(self) -> bool {
        matches!(self, BinOp::Shl | BinOp::Shr)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnOp {
    Neg, Not, Deref,
}

pub struct Expr {
    pub id: NodeId,
    pub pos: u32,
    pub kind: ExprKind,
}
#[derive(Clone, Copy)]
pub enum FieldName {
    Named(Symbol),
    Index(u32),
}
pub enum ExprKind {
    Int(u64, Option<IntTy>),
    Bool(bool),
    Char(u32),
    Byte(u8),
    Str(u32),
    ByteStr(u32),
    /// A path of one segment, by far the most common kind.
    Ident(Symbol),
    Path(Box<Path>),
    Struct(Box<StructLit>),
    Tuple(Vec<Expr>),
    Array(Vec<Expr>),
    Repeat(Box<Expr>, Box<AnonConst>),
    Block(Box<Block>),
    If(Box<Cond>, Box<Expr>, Option<Box<Expr>>),
    Match(Box<Expr>, Vec<Arm>),
    While(Option<Symbol>, Box<Cond>, Box<Expr>),
    Loop(Option<Symbol>, Box<Expr>),
    For(Box<For>),
    Return(Option<Box<Expr>>),
    Break(Option<Symbol>, Option<Box<Expr>>),
    Continue(Option<Symbol>),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Assign(Box<Expr>, Box<Expr>),
    AssignOp(BinOp, Box<Expr>, Box<Expr>),
    AddrOf(bool, Box<Expr>),
    Cast(Box<Expr>, Box<Type>),
    Field(Box<Expr>, FieldName),
    MethodCall(Box<Expr>, Symbol, Vec<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    RangeIndex(Box<Expr>, Box<RangeArgs>),
}
pub struct RangeArgs {
    pub start: Option<Expr>,
    pub end: Option<Expr>,
    pub inclusive: bool,
}
pub struct StructLit {
    pub path: Path,
    pub fields: Vec<FieldInit>,
    pub base: Option<Expr>,
}
pub struct FieldInit {
    pub id: NodeId,
    pub name: FieldName,
    pub expr: Expr,
}
pub enum Cond {
    Expr(Expr),
    Let(Pat, Expr),
}
pub struct Arm {
    pub pat: Pat,
    pub guard: Option<Expr>,
    pub body: Expr,
}
pub struct For {
    pub label: Option<Symbol>,
    pub pat: Pat,
    pub start: Expr,
    pub end: Expr,
    pub inclusive: bool,
    pub body: Expr,
}
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub tail: Option<Expr>,
}
pub enum Stmt {
    Let { pat: Pat, ty: Option<Type>, init: Option<Expr> },
    /// `semi` is false for a block-like statement, whose type must then be `()`.
    Expr { expr: Expr, semi: bool },
}

pub struct Pat {
    pub id: NodeId,
    pub pos: u32,
    pub kind: PatKind,
}
pub enum PatKind {
    Wild,
    /// `neg` negates the value.
    Int { neg: bool, value: u64, suffix: Option<IntTy> },
    Bool(bool),
    Char(u32),
    Byte(u8),
    /// Ends are literal or path patterns.
    Range(Box<Pat>, Box<Pat>),
    Ident { by_ref: Option<bool>, mutable: bool, name: Symbol, sub: Option<Box<Pat>> },
    Path(Box<Path>),
    TupleStruct { path: Box<Path>, pats: Vec<Pat>, rest: bool },
    Struct { path: Box<Path>, fields: Vec<FieldPat>, rest: bool },
    Tuple { pats: Vec<Pat>, rest: bool },
    Ref(Box<Pat>),
    Or(Vec<Pat>),
}
pub struct FieldPat {
    pub id: NodeId,
    pub name: Symbol,
    pub pat: Pat,
}

pub enum Vis {
    Private,
    Public,
    Crate,
    In(Path),
}
pub struct Item {
    pub pos: u32,
    pub vis: Vis,
    pub kind: ItemKind,
}
pub enum ItemKind {
    Mod(Symbol, Vec<Item>),
    Use(UseTree),
    Fn(Fn),
    Struct(Struct),
    Enum(Enum),
    Impl(Type, Vec<Item>),
    Const(Const),
    Static(Const),
    Alias(Symbol, Type),
    Extern(Vec<Item>),
}
pub struct UseTree {
    pub pos: u32,
    pub prefix: Vec<Symbol>,
    pub kind: UseKind,
}
pub enum UseKind {
    Simple(Option<Symbol>),
    Glob,
    Group(Vec<UseTree>),
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SelfKind {
    Value,
    Ref,
    RefMut,
}
pub struct Fn {
    pub name: Symbol,
    pub self_param: Option<(SelfKind, NodeId)>,
    pub params: Vec<(Pat, Type)>,
    pub ret: Option<Type>,
    /// `None` for foreign fns.
    pub body: Option<Expr>,
    pub nodes: u32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CtorKind {
    Unit,
    Tuple,
    Named,
}
pub struct Struct {
    pub name: Symbol,
    pub ctor: CtorKind,
    pub fields: Vec<(Symbol, Type)>,
}
pub struct Enum {
    pub name: Symbol,
    pub variants: Vec<Variant>,
}
pub struct Variant {
    pub pos: u32,
    pub name: Symbol,
    pub ctor: CtorKind,
    pub fields: Vec<(Symbol, Type)>,
    pub discr: Option<AnonConst>,
}
pub struct Const {
    pub name: Symbol,
    pub mutable: bool,
    pub ty: Type,
    pub init: AnonConst,
}
