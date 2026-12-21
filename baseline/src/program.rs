//! The crate's definitions, and the queries on them: signatures, constants, layouts.
//! Signatures and constants are computed on demand, because array lengths make them depend on each other.
use crate::ast::{self, CtorKind, SelfKind, TypeKind};
use crate::lexer::sym;
use crate::typeck::{Body, FnCx};
use crate::types::*;
use crate::util::*;
use std::rc::Rc;

/// What a name can refer to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Def {
    Mod(u32),
    Adt(u32),
    Alias(u32),
    Prim(Ty),
    Fn(u32),
    Const(u32),
    Static(u32),
    Variant(u32, u32),
    /// The constructor of a tuple or unit struct.
    Ctor(u32),
    SizeOf,
    /// `MIN` or `MAX` of an integer type.
    IntLimit(IntTy, bool),
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ns {
    Type,
    Value,
}
/// The module subtree in which a name is visible.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VisScope {
    Public,
    Within(u32),
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Item,
    Use,
    /// Index of the glob import that brought the name in.
    Glob(u32),
}
#[derive(Clone, Copy)]
pub struct Binding {
    pub def: Def,
    pub vis: VisScope,
    pub origin: Origin,
    pub ambiguous: bool,
}
#[derive(Default)]
pub struct Module {
    pub parent: Option<u32>,
    pub types: FxMap<Symbol, Binding>,
    pub values: FxMap<Symbol, Binding>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    Todo,
    Active,
    Done,
}
pub struct FnDef<'a> {
    pub ast: &'a ast::Fn,
    pub pos: u32,
    pub module: u32,
    pub self_ty: Option<Ty>,
    /// Including the receiver.
    pub params: Rc<[Ty]>,
    pub ret: Ty,
}
pub struct Variant {
    pub ctor: CtorKind,
    pub fields: Vec<(Symbol, Ty)>,
}
/// A struct (with one variant) or an enum.
pub struct Adt<'a> {
    pub name: Symbol,
    pub pos: u32,
    pub module: u32,
    pub ast: AdtAst<'a>,
    pub variants: Vec<Variant>,
    pub fields_state: State,
    pub layout_state: State,
}
#[derive(Clone, Copy)]
pub enum AdtAst<'a> {
    Struct(&'a ast::Struct),
    Enum(&'a ast::Enum),
}
impl Adt<'_> {
    pub fn is_enum(&self) -> bool {
        matches!(self.ast, AdtAst::Enum(_))
    }
    pub fn is_unit_enum(&self) -> bool {
        matches!(self.ast, AdtAst::Enum(e) if e.variants.iter().all(|v| v.ctor == CtorKind::Unit))
    }
}
pub struct ConstDef<'a> {
    pub ast: &'a ast::Const,
    pub pos: u32,
    pub module: u32,
    pub self_ty: Option<Ty>,
    pub ty: Option<Ty>,
    pub state: State,
    pub value: Option<ConstVal>,
}
pub struct Alias<'a> {
    pub ast: &'a ast::Type,
    pub module: u32,
    pub state: State,
    pub ty: Ty,
}

/// The value of a constant expression; its type comes from context.
#[derive(Clone, Debug)]
pub enum ConstVal {
    /// Integers, `bool` and `char`.
    Int(i128),
    /// Tuples, structs and arrays.
    Agg(Rc<[ConstVal]>),
    Repeat(Rc<ConstVal>, u64),
    Variant(u32, Rc<[ConstVal]>),
    /// A string literal, as `&str`.
    Str(u32),
    /// A byte string literal, as `&[u8; N]` or `&[u8]`.
    Bytes(u32),
    /// Reference to an anonymous static of the given type; with a length once coerced to a slice.
    Ref(Rc<ConstVal>, Ty, Option<u64>),
}

#[derive(Default, Debug)]
pub struct Layout {
    pub size: u64,
    pub align: u64,
    /// For enums: how the tag at offset 0 is stored.
    pub tag: Option<Scalar>,
    /// Field offsets, per variant.
    pub offsets: Vec<Vec<u32>>,
    pub discrs: Vec<i64>,
}

pub struct Program<'a> {
    pub names: Interner<'a>,
    pub strs: Vec<Vec<u8>>,
    pub types: Types,
    pub modules: Vec<Module>,
    pub fns: Vec<FnDef<'a>>,
    pub adts: Vec<Adt<'a>>,
    pub consts: Vec<ConstDef<'a>>,
    pub statics: Vec<ConstDef<'a>>,
    pub aliases: Vec<Alias<'a>>,
    /// Enum variants by name.
    pub variants: FxMap<(u32, Symbol), u32>,
    /// Inherent associated fns and consts.
    pub assoc: FxMap<(u32, Symbol), Def>,
    pub builtin_types: FxMap<Symbol, Def>,
    /// Indexed by type.
    pub layouts: Vec<Option<Rc<Layout>>>,
    pub min_max: [Symbol; 2],
}

const MAX_SIZE: u64 = 1 << 30;

impl<'a> Program<'a> {
    // ---- names ----
    pub fn module_lookup(&self, module: u32, name: Symbol, ns: Ns, pos: u32) -> Res<Option<Def>> {
        let m = &self.modules[module as usize];
        let table = if ns == Ns::Type { &m.types } else { &m.values };
        match table.get(&name) {
            Some(b) if b.ambiguous => bail!(pos, "`{}` is ambiguous", self.names.name(name)),
            Some(b) => Ok(Some(b.def)),
            None if ns == Ns::Type => Ok(self.builtin_types.get(&name).copied()),
            None => Ok(None),
        }
    }
    pub fn adt_ty(&mut self, adt: u32) -> Ty {
        self.types.mk(TyKind::Adt(adt))
    }
    /// Resolves a path whose `Self` type and module are given.
    pub fn resolve_path(&mut self, segs: &[Symbol], ns: Ns, module: u32, self_ty: Option<Ty>, pos: u32) -> Res<Def> {
        let mut cur: Option<Def> = None;
        let last = segs.len() - 1;
        for (i, &seg) in segs.iter().enumerate() {
            let ns = if i == last { ns } else { Ns::Type };
            let next = match (seg, cur) {
                (sym::CRATE, None) => Some(Def::Mod(0)),
                (sym::SELF, None) => Some(Def::Mod(module)),
                (sym::SUPER, None | Some(Def::Mod(_))) => {
                    let from = if let Some(Def::Mod(m)) = cur { m } else { module };
                    self.modules[from as usize].parent.map(Def::Mod)
                }
                (sym::SELF_TY, None) => match self_ty.map(|t| self.types.kind(t).clone()) {
                    Some(TyKind::Adt(a)) if ns == Ns::Type => Some(Def::Adt(a)),
                    Some(TyKind::Adt(a)) if !self.adts[a as usize].is_enum() => Some(Def::Ctor(a)),
                    _ => bail!(pos, "`Self` is not available here"),
                },
                (_, None) => self.module_lookup(module, seg, ns, pos)?,
                (_, Some(def)) => self.member(def, seg, ns, pos)?,
            };
            let Some(next) = next else { bail!(pos, "cannot find `{}`", self.names.name(seg)) };
            cur = Some(next);
        }
        Ok(cur.unwrap())
    }
    /// Looks up `name` inside a module or type.
    fn member(&mut self, of: Def, name: Symbol, ns: Ns, pos: u32) -> Res<Option<Def>> {
        Ok(match of {
            Def::Mod(m) => {
                let builtin = self.builtin_types.contains_key(&name);
                match self.module_lookup(m, name, ns, pos)? {
                    // Primitive names are not members of modules.
                    Some(Def::Prim(_) | Def::Mod(_)) if builtin && !self.modules[m as usize].types.contains_key(&name) => None,
                    d => d,
                }
            }
            Def::Adt(a) => match self.variants.get(&(a, name)) {
                Some(&v) => Some(Def::Variant(a, v)),
                None => self.assoc.get(&(a, name)).copied().filter(|_| ns == Ns::Value),
            },
            Def::Alias(id) => {
                let ty = self.alias_ty(id, pos)?;
                match self.types.kind(ty) {
                    TyKind::Adt(a) => self.member(Def::Adt(*a), name, ns, pos)?,
                    TyKind::Int(_) => self.member(Def::Prim(ty), name, ns, pos)?,
                    _ => None,
                }
            }
            Def::Prim(t) => match t.as_int() {
                Some(i) if name == self.min_max[0] => Some(Def::IntLimit(i, false)),
                Some(i) if name == self.min_max[1] => Some(Def::IntLimit(i, true)),
                _ => None,
            },
            _ => None,
        })
    }

    // ---- types ----
    pub fn alias_ty(&mut self, id: u32, pos: u32) -> Res<Ty> {
        let a = &mut self.aliases[id as usize];
        match a.state {
            State::Done => return Ok(a.ty),
            State::Active => bail!(pos, "cyclic type alias"),
            State::Todo => a.state = State::Active,
        }
        let (ast, module) = (a.ast, a.module);
        let ty = self.resolve_ty(ast, module, None)?;
        let a = &mut self.aliases[id as usize];
        (a.ty, a.state) = (ty, State::Done);
        Ok(ty)
    }
    pub fn resolve_ty(&mut self, t: &'a ast::Type, module: u32, self_ty: Option<Ty>) -> Res<Ty> {
        let ty = self.resolve_ty_unsized(t, module, self_ty)?;
        if self.types.is_unsized(ty) {
            bail!(t.pos, "unsized type `{}` is only allowed behind a reference", self.ty_name(ty));
        }
        Ok(ty)
    }
    fn resolve_ty_unsized(&mut self, t: &'a ast::Type, module: u32, self_ty: Option<Ty>) -> Res<Ty> {
        let kind = match &t.kind {
            TypeKind::Path(p) => {
                return match self.resolve_path(&p.segs, Ns::Type, module, self_ty, p.pos)? {
                    Def::Adt(a) => Ok(self.adt_ty(a)),
                    Def::Prim(t) => Ok(t),
                    Def::Alias(id) => self.alias_ty(id, p.pos),
                    _ => bail!(p.pos, "expected a type"),
                };
            }
            TypeKind::Ref(m, inner) => TyKind::Ref(self.resolve_ty_unsized(inner, module, self_ty)?, *m),
            TypeKind::Ptr(m, inner) => TyKind::Ptr(self.resolve_ty(inner, module, self_ty)?, *m),
            TypeKind::Slice(e) => TyKind::Slice(self.resolve_ty(e, module, self_ty)?),
            TypeKind::Array(e, n) => {
                let elem = self.resolve_ty(e, module, self_ty)?;
                TyKind::Array(elem, self.array_len(n, module, self_ty)?)
            }
            TypeKind::Tuple(ts) => {
                let ts: Res<Vec<Ty>> = ts.iter().map(|t| self.resolve_ty(t, module, self_ty)).collect();
                TyKind::Tuple(ts?.into())
            }
            TypeKind::Never => return Ok(Ty::NEVER),
        };
        Ok(self.types.mk(kind))
    }
    pub fn array_len(&mut self, n: &'a ast::AnonConst, module: u32, self_ty: Option<Ty>) -> Res<u64> {
        match self.eval_const_expr(n, Ty::USIZE, module, self_ty)? {
            ConstVal::Int(v) => Ok(v as u64),
            _ => unreachable!("array length has type usize"),
        }
    }
    pub fn ty_name(&self, t: Ty) -> String {
        if t.as_var().is_some() {
            return "_".into();
        }
        match self.types.kind(t) {
            TyKind::Int(i) => i.name().into(),
            TyKind::Bool => "bool".into(),
            TyKind::Char => "char".into(),
            TyKind::Str => "str".into(),
            TyKind::Never => "!".into(),
            TyKind::Tuple(ts) => {
                let names: Vec<String> = ts.iter().map(|&t| self.ty_name(t)).collect();
                format!("({})", names.join(", "))
            }
            TyKind::Array(e, n) => format!("[{}; {n}]", self.ty_name(*e)),
            TyKind::Slice(e) => format!("[{}]", self.ty_name(*e)),
            TyKind::Ref(t, m) => format!("&{}{}", if *m { "mut " } else { "" }, self.ty_name(*t)),
            TyKind::Ptr(t, m) => format!("*{} {}", if *m { "mut" } else { "const" }, self.ty_name(*t)),
            TyKind::Adt(a) => self.names.name(self.adts[*a as usize].name).into(),
        }
    }

    // ---- signatures ----
    /// Resolves every signature, constant and layout, so that later passes need no error handling for them.
    pub fn check_signatures(&mut self) -> Res<()> {
        for id in 0..self.aliases.len() as u32 {
            self.alias_ty(id, self.aliases[id as usize].ast.pos)?;
        }
        for id in 0..self.adts.len() as u32 {
            self.adt_fields(id)?;
        }
        for id in 0..self.adts.len() as u32 {
            let ty = self.adt_ty(id);
            self.layout(ty, self.adts[id as usize].pos)?;
        }
        for id in 0..self.fns.len() {
            let f = &self.fns[id];
            let (ast, pos, module, self_ty) = (f.ast, f.pos, f.module, f.self_ty);
            let mut params = Vec::with_capacity(ast.params.len() + 1);
            if let Some((kind, _)) = ast.self_param {
                let t = self_ty.unwrap();
                params.push(match kind {
                    SelfKind::Value => t,
                    SelfKind::Ref => self.types.mk_ref(t, false),
                    SelfKind::RefMut => self.types.mk_ref(t, true),
                });
            }
            for (_, t) in &ast.params {
                params.push(self.resolve_ty(t, module, self_ty)?);
            }
            let ret = match &ast.ret {
                Some(t) => self.resolve_ty(t, module, self_ty)?,
                None => Ty::UNIT,
            };
            if ast.body.is_none() {
                for &t in params.iter().chain([&ret]) {
                    let ok = matches!(self.types.kind(t), TyKind::Int(_) | TyKind::Bool | TyKind::Ptr(..));
                    if !ok && t != Ty::UNIT && t != Ty::NEVER {
                        bail!(pos, "type `{}` is not supported in foreign fns", self.ty_name(t));
                    }
                }
            }
            let f = &mut self.fns[id];
            (f.params, f.ret) = (params.into(), ret);
        }
        for id in 0..self.consts.len() as u32 {
            self.const_value(id, self.consts[id as usize].pos)?;
        }
        for id in 0..self.statics.len() as u32 {
            let ty = self.static_ty(id)?;
            let s = &self.statics[id as usize];
            let v = self.eval_const_expr(&s.ast.init, ty, s.module, None)?;
            self.statics[id as usize].value = Some(v);
        }
        Ok(())
    }
    pub fn adt_fields(&mut self, id: u32) -> Res<()> {
        let adt = &mut self.adts[id as usize];
        match adt.fields_state {
            State::Done => return Ok(()),
            State::Active => bail!(adt.pos, "cycle in the definition of `{}`", self.names.name(adt.name)),
            State::Todo => adt.fields_state = State::Active,
        }
        let (ast, module, pos) = (adt.ast, adt.module, adt.pos);
        let self_ty = Some(self.adt_ty(id));
        let mut seen = FxSet::default();
        let mut variant = |p: &mut Self, ctor, fields: &'a [(Symbol, ast::Type)]| -> Res<Variant> {
            seen.clear();
            let mut out = Vec::with_capacity(fields.len());
            for (name, ty) in fields {
                if ctor == CtorKind::Named && !seen.insert(*name) {
                    bail!(ty.pos, "field `{}` is declared twice", p.names.name(*name));
                }
                out.push((*name, p.resolve_ty(ty, module, self_ty)?));
            }
            Ok(Variant { ctor, fields: out })
        };
        let mut variants = Vec::new();
        match ast {
            AdtAst::Struct(s) => variants.push(variant(self, s.ctor, &s.fields)?),
            AdtAst::Enum(e) => {
                for v in &e.variants {
                    variants.push(variant(self, v.ctor, &v.fields)?);
                }
            }
        }
        let unit_enum = self.adts[id as usize].is_unit_enum();
        if matches!(ast, AdtAst::Enum(e) if !unit_enum && e.variants.iter().any(|v| v.discr.is_some())) {
            bail!(pos, "explicit discriminants need an enum with only unit variants");
        }
        let adt = &mut self.adts[id as usize];
        (adt.variants, adt.fields_state) = (variants, State::Done);
        Ok(())
    }
    pub fn static_ty(&mut self, id: u32) -> Res<Ty> {
        let s = &self.statics[id as usize];
        if let Some(t) = s.ty {
            return Ok(t);
        }
        let ty = self.resolve_ty(&s.ast.ty, s.module, None)?;
        self.statics[id as usize].ty = Some(ty);
        Ok(ty)
    }
    pub fn const_ty(&mut self, id: u32) -> Res<Ty> {
        let c = &self.consts[id as usize];
        if let Some(t) = c.ty {
            return Ok(t);
        }
        let ty = self.resolve_ty(&c.ast.ty, c.module, c.self_ty)?;
        self.consts[id as usize].ty = Some(ty);
        Ok(ty)
    }
    pub fn const_value(&mut self, id: u32, pos: u32) -> Res<ConstVal> {
        let c = &mut self.consts[id as usize];
        match c.state {
            State::Done => return Ok(c.value.clone().unwrap()),
            State::Active => bail!(pos, "constant `{}` depends on itself", self.names.name(c.ast.name)),
            State::Todo => c.state = State::Active,
        }
        let (ast, module, self_ty) = (c.ast, c.module, c.self_ty);
        let ty = self.const_ty(id)?;
        let v = self.eval_const_expr(&ast.init, ty, module, self_ty)?;
        let c = &mut self.consts[id as usize];
        (c.value, c.state) = (Some(v.clone()), State::Done);
        Ok(v)
    }
    /// Type-checks and evaluates a constant expression.
    pub fn eval_const_expr(&mut self, c: &'a ast::AnonConst, ty: Ty, module: u32, self_ty: Option<Ty>) -> Res<ConstVal> {
        if let (ast::ExprKind::Int(v, None), Ty::USIZE) = (&c.expr.kind, ty) {
            return Ok(ConstVal::Int(*v as i128)); // most array lengths
        }
        let body: Body = FnCx::check_const(self, c, ty, module, self_ty)?;
        crate::consteval::eval(self, &body, &c.expr)
    }

    // ---- layout ----
    /// Declaration order with C alignment; enums are a tag followed by the union of the payloads.
    pub fn layout(&mut self, ty: Ty, pos: u32) -> Res<Rc<Layout>> {
        let i = ty.0 as usize;
        if let Some(Some(l)) = self.layouts.get(i) {
            return Ok(l.clone());
        }
        let scalar = |size| Layout { size, align: size, ..Layout::default() };
        let layout = match self.types.kind(ty).clone() {
            TyKind::Int(t) => scalar(t.size() as u64),
            TyKind::Bool => scalar(1),
            TyKind::Char => scalar(4),
            TyKind::Ptr(..) => scalar(8),
            TyKind::Ref(t, _) if self.types.is_unsized(t) => Layout { size: 16, align: 8, ..Layout::default() },
            TyKind::Ref(..) => scalar(8),
            TyKind::Never | TyKind::Str | TyKind::Slice(_) => Layout { align: 1, ..Layout::default() },
            TyKind::Array(e, n) => {
                let e = self.layout(e, pos)?;
                match e.size.checked_mul(n) {
                    Some(size) if size < MAX_SIZE => Layout { size, align: e.align, ..Layout::default() },
                    _ => bail!(pos, "type `{}` is too large", self.ty_name(ty)),
                }
            }
            TyKind::Tuple(ts) => {
                let mut l = Layout { align: 1, ..Layout::default() };
                self.place_fields(&mut l, 0, &ts, pos)?;
                l.size = align_up(l.size, l.align);
                l
            }
            TyKind::Adt(id) => self.adt_layout(id)?,
        };
        if layout.size >= MAX_SIZE {
            bail!(pos, "type `{}` is too large", self.ty_name(ty));
        }
        if self.layouts.len() <= i {
            self.layouts.resize(i + 1, None);
        }
        let layout = Rc::new(layout);
        self.layouts[i] = Some(layout.clone());
        Ok(layout)
    }
    fn place_fields(&mut self, l: &mut Layout, start: u64, fields: &[Ty], pos: u32) -> Res<()> {
        let mut off = start;
        let mut offsets = Vec::with_capacity(fields.len());
        for &t in fields {
            let f = self.layout(t, pos)?;
            off = align_up(off, f.align);
            offsets.push(off as u32);
            off += f.size;
            l.align = l.align.max(f.align);
        }
        l.size = l.size.max(off);
        l.offsets.push(offsets);
        Ok(())
    }
    fn adt_layout(&mut self, id: u32) -> Res<Layout> {
        self.adt_fields(id)?;
        let adt = &mut self.adts[id as usize];
        let (ast, module, pos) = (adt.ast, adt.module, adt.pos);
        if adt.layout_state == State::Active {
            bail!(pos, "type `{}` contains itself", self.names.name(adt.name));
        }
        adt.layout_state = State::Active;
        let mut l = Layout { align: 1, ..Layout::default() };
        let mut start = 0;
        if let AdtAst::Enum(e) = ast {
            let mut next = 0i128;
            let mut seen = FxSet::default();
            for v in &e.variants {
                if let Some(d) = &v.discr {
                    let isize_ty = Ty::int(IntTy::Isize);
                    let ConstVal::Int(d) = self.eval_const_expr(d, isize_ty, module, None)? else { unreachable!() };
                    next = d;
                }
                if !seen.insert(next as i64) {
                    bail!(v.pos, "discriminant {next} is used twice");
                }
                l.discrs.push(next as i64);
                next += 1;
            }
            let fits = |t: IntTy| l.discrs.iter().all(|&d| t.min() <= d as i128 && d as i128 <= t.max());
            let tag = [IntTy::I8, IntTy::I16, IntTy::I32, IntTy::I64].into_iter().find(|&t| fits(t)).unwrap().scalar();
            l.tag = Some(tag);
            start = tag.size as u64;
            (l.size, l.align) = (start, start);
        }
        for v in 0..self.adts[id as usize].variants.len() {
            let fields: Vec<Ty> = self.adts[id as usize].variants[v].fields.iter().map(|f| f.1).collect();
            self.place_fields(&mut l, start, &fields, pos)?;
        }
        l.size = align_up(l.size, l.align);
        self.adts[id as usize].layout_state = State::Done;
        Ok(l)
    }
}
