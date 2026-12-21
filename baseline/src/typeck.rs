//! Type checking of one body: unification-based inference with expected types pushed down.
//! The result is a table of annotations indexed by node id.
use crate::ast::*;
use crate::lexer::sym;
use crate::program::{Def, Ns, Program};
use crate::types::*;
use crate::util::*;

/// Builtin methods.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Builtin {
    /// `len` of an array or slice.
    Len,
    StrLen,
    AsBytes,
    WrappingAdd,
    WrappingSub,
    WrappingMul,
    WrappingNeg,
    IsNull,
    PtrAdd,
}

/// What a path, field name or method name resolved to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    None,
    Local(u32),
    Def(Def),
    Field(u32),
    Builtin(Builtin),
    /// A constant computed by the checker (`size_of`).
    Int(i64),
}

/// Annotations of one node.
#[derive(Clone, Copy)]
pub struct Node {
    /// Expressions: the type before coercion. Patterns: the type of the matched value after stripping references.
    pub ty: Ty,
    pub target: Target,
    /// Fields, indexing, methods: automatic derefs of the base. Patterns: references stripped.
    pub derefs: u8,
    /// Methods: the receiver's address is taken (`Some(mut)`). Bindings: bound by reference.
    pub autoref: Option<bool>,
    /// The value is coerced from array reference to slice reference.
    pub unsize: bool,
}

/// A checked body.
pub struct Body {
    pub nodes: Vec<Node>,
    pub locals: Vec<Ty>,
}

/// What the context knows about an expression's type.
#[derive(Clone, Copy)]
enum Expect {
    None,
    /// The operand of a cast to this type: only literals care.
    Cast(Ty),
    /// The type must be this.
    Has(Ty),
    /// The value will be coerced to this.
    Coerce(Ty),
}
impl Expect {
    fn ty(self) -> Option<Ty> {
        match self {
            Expect::Has(t) | Expect::Coerce(t) => Some(t),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
enum Var {
    /// General variable; `true` if it came from a diverging expression and falls back to `()`.
    General(bool),
    Int,
    Bound(Ty),
}

/// The common type of several arms.
#[derive(Clone, Copy)]
struct Merge {
    expect: Expect,
    ty: Option<Ty>,
}
struct LoopCx {
    label: Option<Symbol>,
    /// `None` for `while` and `for`, whose breaks carry no value.
    merge: Option<Merge>,
    has_break: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Move,
    Ref,
    RefMut,
}

pub struct FnCx<'c, 'a> {
    p: &'c mut Program<'a>,
    module: u32,
    self_ty: Option<Ty>,
    ret: Option<Ty>,
    vars: Vec<Var>,
    nodes: Vec<Node>,
    locals: Vec<Ty>,
    /// Visible bindings, innermost last.
    scope: Vec<(Symbol, u32)>,
    /// Names bound by the pattern being checked.
    pat_names: Vec<(Symbol, u32)>,
    /// In later alternatives of an or-pattern: the bindings of the first.
    or_names: Option<Vec<(Symbol, u32)>>,
    loops: Vec<LoopCx>,
    diverges: bool,
    casts: Vec<(u32, Ty, Ty)>,
    negations: Vec<(u32, Ty)>,
}

const NO_NODE: Node = Node { ty: Ty::UNIT, target: Target::None, derefs: 0, autoref: None, unsize: false };

impl<'c, 'a> FnCx<'c, 'a> {
    fn new(p: &'c mut Program<'a>, nodes: u32, module: u32, self_ty: Option<Ty>, ret: Option<Ty>) -> Self {
        FnCx {
            p, module, self_ty, ret, vars: Vec::new(), nodes: vec![NO_NODE; nodes as usize], locals: Vec::new(),
            scope: Vec::new(), pat_names: Vec::new(), or_names: None, loops: Vec::new(), diverges: false,
            casts: Vec::new(), negations: Vec::new(),
        }
    }
    pub fn check_fn(p: &'c mut Program<'a>, id: u32) -> Res<Body> {
        let f = &p.fns[id as usize];
        let (ast, module, self_ty, params, ret) = (f.ast, f.module, f.self_ty, f.params.clone(), f.ret);
        let mut cx = FnCx::new(p, ast.nodes, module, self_ty, Some(ret));
        let mut types = params.iter();
        if let Some((_, node)) = ast.self_param {
            let ty = *types.next().unwrap();
            let local = cx.new_local(ty);
            cx.nodes[node as usize] = Node { ty, target: Target::Local(local), ..NO_NODE };
            cx.pat_names.push((sym::SELF, local));
        }
        for ((pat, _), &ty) in ast.params.iter().zip(types) {
            cx.check_pat(pat, ty, Mode::Move)?;
        }
        cx.commit_pat_names();
        cx.check_coerce(ast.body.as_ref().unwrap(), ret)?;
        cx.finish(f_pos(ast))
    }
    pub fn check_const(p: &'c mut Program<'a>, c: &'a AnonConst, ty: Ty, module: u32, self_ty: Option<Ty>) -> Res<Body> {
        let mut cx = FnCx::new(p, c.nodes, module, self_ty, None);
        cx.check_coerce(&c.expr, ty)?;
        cx.finish(c.expr.pos)
    }

    /// Replaces inference variables by their solutions and runs the deferred checks.
    fn finish(mut self, pos: u32) -> Res<Body> {
        for i in 0..self.nodes.len() {
            let t = self.nodes[i].ty;
            if self.p.types.has_var(t) {
                self.nodes[i].ty = self.solve(t, pos)?;
            }
        }
        for i in 0..self.locals.len() {
            self.locals[i] = self.solve(self.locals[i], pos)?;
        }
        for (pos, t) in std::mem::take(&mut self.negations) {
            let t = self.solve(t, pos)?;
            if !t.as_int().is_some_and(|i| i.signed()) {
                bail!(pos, "cannot negate a value of type `{}`", self.p.ty_name(t));
            }
        }
        for (pos, from, to) in std::mem::take(&mut self.casts) {
            let (from, to) = (self.solve(from, pos)?, self.solve(to, pos)?);
            self.check_cast(from, to, pos)?;
        }
        Ok(Body { nodes: self.nodes, locals: self.locals })
    }
    fn check_cast(&self, from: Ty, to: Ty, pos: u32) -> Res<()> {
        use TyKind::*;
        let unit_enum = |a: u32| self.p.adts[a as usize].is_unit_enum();
        let ok = from == to && !matches!(self.p.types.kind(from), Adt(_) | Tuple(_) | Array(..))
            || match (self.p.types.kind(from), self.p.types.kind(to)) {
                (Never, _) => true,
                (Int(_) | Bool | Char, Int(_)) => true,
                (Adt(a), Int(_)) => unit_enum(*a),
                (Int(IntTy::U8), Char) => true,
                (Int(_), Ptr(..)) | (Ptr(..), Int(_)) | (Ptr(..), Ptr(..)) => true,
                (Ref(a, m), Ptr(b, n)) => a == b && (*m || !*n),
                _ => false,
            };
        if !ok {
            bail!(pos, "invalid cast from `{}` to `{}`", self.p.ty_name(from), self.p.ty_name(to));
        }
        Ok(())
    }

    // ---- unification ----
    fn new_var(&mut self, v: Var) -> Ty {
        self.vars.push(v);
        Ty::var(self.vars.len() - 1)
    }
    /// Follows variable bindings at the head of the type.
    fn shallow(&mut self, t: Ty) -> Ty {
        let Some(mut v) = t.as_var() else { return t };
        let mut root = t;
        while let Var::Bound(next) = self.vars[v] {
            root = next;
            let Some(n) = next.as_var() else { break };
            v = n;
        }
        // Path compression.
        let mut cur = t;
        while let Some(v) = cur.as_var() {
            let Var::Bound(next) = self.vars[v] else { break };
            self.vars[v] = Var::Bound(root);
            cur = next;
        }
        root
    }
    fn is_int_var(&self, t: Ty) -> bool {
        t.as_var().is_some_and(|v| matches!(self.vars[v], Var::Int))
    }
    /// The kind of a type that must be known by now.
    fn known(&mut self, t: Ty, pos: u32) -> Res<TyKind> {
        let t = self.shallow(t);
        if t.as_var().is_some() {
            bail!(pos, "type annotations needed: the type must be known at this point");
        }
        Ok(self.p.types.kind(t).clone())
    }
    /// The final type, with fallbacks for unbound variables.
    fn solve(&mut self, t: Ty, pos: u32) -> Res<Ty> {
        if !self.p.types.has_var(t) {
            return Ok(t);
        }
        let t = self.shallow(t);
        if let Some(v) = t.as_var() {
            return match self.vars[v] {
                Var::Int => Ok(Ty::int(IntTy::I32)),
                Var::General(true) => Ok(Ty::UNIT),
                _ => bail!(pos, "type annotations needed in this body"),
            };
        }
        if !self.p.types.has_var(t) {
            return Ok(t);
        }
        let kind = match self.p.types.kind(t).clone() {
            TyKind::Tuple(ts) => {
                let ts: Res<Vec<Ty>> = ts.iter().map(|&t| self.solve(t, pos)).collect();
                TyKind::Tuple(ts?.into())
            }
            TyKind::Array(e, n) => TyKind::Array(self.solve(e, pos)?, n),
            TyKind::Slice(e) => TyKind::Slice(self.solve(e, pos)?),
            TyKind::Ref(t, m) => TyKind::Ref(self.solve(t, pos)?, m),
            TyKind::Ptr(t, m) => TyKind::Ptr(self.solve(t, pos)?, m),
            k => k,
        };
        Ok(self.p.types.mk(kind))
    }
    fn occurs(&mut self, var: Ty, t: Ty) -> bool {
        if !self.p.types.has_var(t) {
            return false;
        }
        let t = self.shallow(t);
        if t.as_var().is_some() {
            return t == var;
        }
        match self.p.types.kind(t).clone() {
            TyKind::Tuple(ts) => ts.iter().any(|&t| self.occurs(var, t)),
            TyKind::Array(t, _) | TyKind::Slice(t) | TyKind::Ref(t, _) | TyKind::Ptr(t, _) => self.occurs(var, t),
            _ => false,
        }
    }
    fn try_unify(&mut self, a: Ty, b: Ty) -> bool {
        let (a, b) = (self.shallow(a), self.shallow(b));
        if a == b {
            return true;
        }
        match (a.as_var(), b.as_var()) {
            (Some(x), Some(y)) => {
                match (self.vars[x], self.vars[y]) {
                    (Var::General(true), Var::General(false)) => self.vars[y] = Var::Bound(a),
                    (Var::General(_), _) => self.vars[x] = Var::Bound(b),
                    _ => self.vars[y] = Var::Bound(a),
                }
                true
            }
            (Some(x), None) | (None, Some(x)) => {
                let (var, t) = if a.as_var().is_some() { (a, b) } else { (b, a) };
                if matches!(self.vars[x], Var::Int) && t.as_int().is_none() || self.occurs(var, t) {
                    return false;
                }
                self.vars[x] = Var::Bound(t);
                true
            }
            (None, None) => {
                if !self.p.types.has_var(a) && !self.p.types.has_var(b) {
                    return false; // interned, and different
                }
                use TyKind::*;
                match (self.p.types.kind(a).clone(), self.p.types.kind(b).clone()) {
                    (Tuple(x), Tuple(y)) => x.len() == y.len() && x.iter().zip(y.iter()).all(|(&x, &y)| self.try_unify(x, y)),
                    (Array(x, n), Array(y, m)) => n == m && self.try_unify(x, y),
                    (Slice(x), Slice(y)) => self.try_unify(x, y),
                    (Ref(x, m), Ref(y, n)) | (Ptr(x, m), Ptr(y, n)) => m == n && self.try_unify(x, y),
                    _ => false,
                }
            }
        }
    }
    fn mismatch<R>(&mut self, expected: Ty, found: Ty, pos: u32) -> Res<R> {
        let (expected, found) = (self.shallow(expected), self.shallow(found));
        bail!(pos, "mismatched types: expected `{}`, found `{}`", self.p.ty_name(expected), self.p.ty_name(found))
    }
    fn unify(&mut self, expected: Ty, found: Ty, pos: u32) -> Res<()> {
        if self.try_unify(expected, found) { Ok(()) } else { self.mismatch(expected, found, pos) }
    }
    /// Makes the value of node `id`, of type `from`, usable as `to`.
    fn coerce(&mut self, id: NodeId, from: Ty, to: Ty, pos: u32) -> Res<()> {
        let (from, to) = (self.shallow(from), self.shallow(to));
        if from == to {
            return Ok(());
        }
        if from == Ty::NEVER {
            if let Some(v) = to.as_var() {
                if let Var::General(d) = &mut self.vars[v] {
                    *d = true;
                }
            }
            return Ok(());
        }
        if from.as_var().is_some() || to.as_var().is_some() {
            return self.unify(to, from, pos);
        }
        use TyKind::*;
        let (from_kind, to_kind) = (self.p.types.kind(from).clone(), self.p.types.kind(to).clone());
        let ok = match (from_kind, to_kind) {
            (Ref(a, m), Ref(b, n)) => {
                let (a, b) = (self.shallow(a), self.shallow(b));
                let elems = match (a.as_var(), b.as_var()) {
                    (None, None) => match (self.p.types.kind(a), self.p.types.kind(b)) {
                        (Array(x, _), Slice(y)) => Some((*x, *y)),
                        _ => None,
                    },
                    _ => None,
                };
                self.nodes[id as usize].unsize = elems.is_some();
                let (a, b) = elems.unwrap_or((a, b));
                (m || !n) && self.try_unify(b, a)
            }
            (Ref(a, m) | Ptr(a, m), Ptr(b, n)) => (m || !n) && self.try_unify(b, a),
            _ => self.try_unify(to, from),
        };
        if ok { Ok(()) } else { self.mismatch(to, from, pos) }
    }

    // ---- names ----
    fn new_local(&mut self, ty: Ty) -> u32 {
        self.locals.push(ty);
        self.locals.len() as u32 - 1
    }
    fn commit_pat_names(&mut self) {
        self.scope.append(&mut self.pat_names);
    }
    fn local(&self, name: Symbol) -> Option<u32> {
        self.scope.iter().rev().find(|(n, _)| *n == name).map(|(_, l)| *l)
    }
    /// Resolves an expression path. Single names look at locals first.
    fn resolve_expr_path(&mut self, segs: &[Symbol], pos: u32) -> Res<Target> {
        if let [name] = segs {
            if let Some(l) = self.local(*name) {
                return Ok(Target::Local(l));
            }
        }
        if segs == [sym::SELF] {
            bail!(pos, "`self` is not available here");
        }
        Ok(Target::Def(self.p.resolve_path(segs, Ns::Value, self.module, self.self_ty, pos)?))
    }
    /// Resolves the path of a struct literal or pattern to (type, adt, variant).
    fn resolve_struct_path(&mut self, path: &Path) -> Res<(Ty, u32, u32)> {
        let def = self.p.resolve_path(&path.segs, Ns::Type, self.module, self.self_ty, path.pos)?;
        let (adt, variant) = match def {
            Def::Adt(a) if !self.p.adts[a as usize].is_enum() => (a, 0),
            Def::Variant(a, v) => (a, v),
            Def::Alias(id) => {
                let ty = self.p.alias_ty(id, path.pos)?;
                match *self.p.types.kind(ty) {
                    TyKind::Adt(a) if !self.p.adts[a as usize].is_enum() => (a, 0),
                    _ => bail!(path.pos, "expected a struct"),
                }
            }
            _ => bail!(path.pos, "expected a struct or variant"),
        };
        self.p.adt_fields(adt)?;
        Ok((self.p.adt_ty(adt), adt, variant))
    }
    fn find_field(&self, adt: u32, variant: u32, name: FieldName) -> Option<(u32, Ty)> {
        let v = &self.p.adts[adt as usize].variants[variant as usize];
        let i = match name {
            FieldName::Named(n) => {
                if v.ctor != CtorKind::Named {
                    return None;
                }
                v.fields.iter().position(|f| f.0 == n)?
            }
            FieldName::Index(i) => {
                if v.ctor != CtorKind::Tuple {
                    return None;
                }
                i as usize
            }
        };
        v.fields.get(i).map(|f| (i as u32, f.1))
    }
    fn field_name(&self, name: FieldName) -> String {
        match name {
            FieldName::Named(n) => self.p.names.name(n).into(),
            FieldName::Index(i) => i.to_string(),
        }
    }

    // ---- expressions ----
    fn check_expr(&mut self, e: &'a Expr, exp: Expect) -> Res<Ty> {
        let ty = self.check_kind(e, exp)?;
        self.nodes[e.id as usize].ty = ty;
        if ty == Ty::NEVER {
            self.diverges = true;
        }
        Ok(ty)
    }
    fn check_coerce(&mut self, e: &'a Expr, to: Ty) -> Res<()> {
        let t = self.check_expr(e, Expect::Coerce(to))?;
        self.coerce(e.id, t, to, e.pos)
    }
    /// Checks a value whose type must be exactly `ty`.
    fn check_has(&mut self, e: &'a Expr, ty: Ty) -> Res<()> {
        let t = self.check_expr(e, Expect::Has(ty))?;
        if t == Ty::NEVER { Ok(()) } else { self.unify(ty, t, e.pos) }
    }
    fn check_all(&mut self, es: &'a [Expr], types: &[Ty], pos: u32) -> Res<()> {
        if es.len() != types.len() {
            bail!(pos, "expected {} arguments, found {}", types.len(), es.len());
        }
        es.iter().zip(types).try_for_each(|(e, &t)| self.check_coerce(e, t))
    }

    fn check_kind(&mut self, e: &'a Expr, exp: Expect) -> Res<Ty> {
        let pos = e.pos;
        // As in rustc, a cast's target type does not reach into the arms of its operand.
        let exp = match (&e.kind, exp) {
            (ExprKind::If(..) | ExprKind::Match(..) | ExprKind::Loop(..), Expect::Cast(_)) => Expect::None,
            _ => exp,
        };
        Ok(match &e.kind {
            ExprKind::Int(_, Some(suffix)) => Ty::int(*suffix),
            ExprKind::Int(_, None) => self.int_literal(exp),
            ExprKind::Bool(_) => Ty::BOOL,
            ExprKind::Char(_) => Ty::CHAR,
            ExprKind::Byte(_) => Ty::U8,
            ExprKind::Str(_) => self.p.types.mk_ref(Ty::STR, false),
            ExprKind::ByteStr(s) => {
                let n = self.p.strs[*s as usize].len() as u64;
                let t = self.p.types.mk(TyKind::Array(Ty::U8, n));
                self.p.types.mk_ref(t, false)
            }
            ExprKind::Ident(name) => self.check_path(e.id, &[*name], None, pos)?,
            ExprKind::Path(p) => self.check_path(e.id, &p.segs, p.turbofish.as_deref(), pos)?,
            ExprKind::Struct(lit) => self.check_struct_lit(e.id, lit, pos)?,
            ExprKind::Tuple(es) => {
                let hints = match exp.ty().map(|t| self.shallow(t)).filter(|t| t.as_var().is_none()) {
                    Some(t) => match self.p.types.kind(t) {
                        TyKind::Tuple(ts) if ts.len() == es.len() => Some(ts.clone()),
                        _ => None,
                    },
                    None => None,
                };
                if let Some(ts) = hints {
                    self.check_all(es, &ts, pos)?;
                    self.p.types.mk(TyKind::Tuple(ts))
                } else {
                    let ts: Res<Vec<Ty>> = es.iter().map(|e| self.check_value(e, Expect::None)).collect();
                    self.p.types.mk(TyKind::Tuple(ts?.into()))
                }
            }
            ExprKind::Array(es) => {
                let mut m = Merge { expect: self.elem_hint(exp), ty: None };
                for e in es {
                    self.check_arm(e, &mut m)?;
                }
                let elem = match m.ty {
                    Some(t) => t,
                    None => self.new_var(Var::General(!es.is_empty())),
                };
                self.p.types.mk(TyKind::Array(elem, es.len() as u64))
            }
            ExprKind::Repeat(elem, n) => {
                let hint = self.elem_hint(exp);
                let mut m = Merge { expect: hint, ty: None };
                self.check_arm(elem, &mut m)?;
                let elem = m.ty.unwrap_or(Ty::UNIT);
                let n = self.p.array_len(n, self.module, self.self_ty)?;
                self.p.types.mk(TyKind::Array(elem, n))
            }
            ExprKind::Block(b) => return self.check_block(b, exp),
            ExprKind::If(cond, then, els) => {
                let scope = self.scope.len();
                self.check_cond(cond)?;
                let after_cond = self.diverges;
                let ty = match els {
                    None => {
                        self.check_coerce(then, Ty::UNIT)?;
                        self.scope.truncate(scope);
                        self.diverges = after_cond;
                        Ty::UNIT
                    }
                    Some(els) => {
                        let mut m = Merge { expect: exp, ty: None };
                        self.check_arm(then, &mut m)?;
                        self.scope.truncate(scope);
                        let then_diverges = std::mem::replace(&mut self.diverges, after_cond);
                        self.check_arm(els, &mut m)?;
                        self.diverges &= then_diverges;
                        m.ty.unwrap_or(Ty::NEVER)
                    }
                };
                self.diverges |= after_cond;
                ty
            }
            ExprKind::Match(scrutinee, arms) => {
                let ty = self.check_value(scrutinee, Expect::None)?;
                let before = self.diverges;
                let mut all = true;
                let mut m = Merge { expect: exp, ty: None };
                for arm in arms {
                    self.diverges = false;
                    let scope = self.scope.len();
                    self.check_pat(&arm.pat, ty, Mode::Move)?;
                    self.commit_pat_names();
                    if let Some(g) = &arm.guard {
                        self.check_has(g, Ty::BOOL)?;
                        self.diverges = false;
                    }
                    self.check_arm(&arm.body, &mut m)?;
                    self.scope.truncate(scope);
                    all &= self.diverges;
                }
                self.diverges = before || all;
                m.ty.unwrap_or(Ty::NEVER)
            }
            ExprKind::While(label, cond, body) => {
                let scope = self.scope.len();
                self.check_cond(cond)?;
                let diverges = self.diverges;
                self.loops.push(LoopCx { label: *label, merge: None, has_break: false });
                self.check_coerce(body, Ty::UNIT)?;
                self.loops.pop();
                self.scope.truncate(scope);
                self.diverges = diverges;
                Ty::UNIT
            }
            ExprKind::Loop(label, body) => {
                let diverges = self.diverges;
                let merge = Some(Merge { expect: exp, ty: None });
                self.loops.push(LoopCx { label: *label, merge, has_break: false });
                self.check_coerce(body, Ty::UNIT)?;
                self.diverges = diverges;
                let l = self.loops.pop().unwrap();
                if l.has_break { l.merge.unwrap().ty.unwrap_or(Ty::UNIT) } else { Ty::NEVER }
            }
            ExprKind::For(f) => {
                let t = self.check_value(&f.start, Expect::None)?;
                self.check_has(&f.end, t)?;
                let s = self.shallow(t);
                if !self.is_int_var(s) && s.as_int().is_none() {
                    bail!(f.start.pos, "`for` ranges must be over integers");
                }
                let (scope, diverges) = (self.scope.len(), self.diverges);
                self.check_pat(&f.pat, t, Mode::Move)?;
                self.commit_pat_names();
                self.loops.push(LoopCx { label: f.label, merge: None, has_break: false });
                self.check_coerce(&f.body, Ty::UNIT)?;
                self.loops.pop();
                self.scope.truncate(scope);
                self.diverges = diverges;
                Ty::UNIT
            }
            ExprKind::Return(value) => {
                let Some(ret) = self.ret else { bail!(pos, "`return` outside a fn") };
                match value {
                    Some(v) => self.check_coerce(v, ret)?,
                    None => self.unify(ret, Ty::UNIT, pos)?,
                }
                Ty::NEVER
            }
            ExprKind::Break(label, value) => {
                let i = self.find_loop(*label, pos)?;
                self.loops[i].has_break = true;
                match (value, self.loops[i].merge) {
                    (Some(v), Some(mut m)) => {
                        self.check_arm(v, &mut m)?;
                        self.loops[i].merge = Some(m);
                    }
                    (Some(_), None) => bail!(pos, "`break` with a value outside `loop`"),
                    (None, Some(mut m)) => {
                        let want = m.expect.ty().or(m.ty).unwrap_or(Ty::UNIT);
                        self.unify(want, Ty::UNIT, pos)?;
                        m.ty = Some(Ty::UNIT);
                        self.loops[i].merge = Some(m);
                    }
                    (None, None) => {}
                }
                Ty::NEVER
            }
            ExprKind::Continue(label) => {
                self.find_loop(*label, pos)?;
                Ty::NEVER
            }
            ExprKind::Unary(UnOp::Deref, inner) => {
                let t = self.check_expr(inner, Expect::None)?;
                match self.known(t, pos)? {
                    TyKind::Ref(t, _) | TyKind::Ptr(t, _) => t,
                    _ => bail!(pos, "type `{}` cannot be dereferenced", self.p.ty_name(t)),
                }
            }
            ExprKind::Unary(op, inner) => {
                let exp = match exp {
                    Expect::Coerce(t) => Expect::Has(t),
                    e => e,
                };
                let t = self.check_expr(inner, exp)?;
                let s = self.shallow(t);
                let is_int = self.is_int_var(s) || s.as_int().is_some();
                if s != Ty::NEVER && !is_int && !(*op == UnOp::Not && s == Ty::BOOL) {
                    bail!(pos, "cannot apply unary operator to type `{}`", self.p.ty_name(s));
                }
                if *op == UnOp::Neg && s != Ty::NEVER && !s.as_int().is_some_and(|i| i.signed()) {
                    self.negations.push((pos, s));
                }
                t
            }
            ExprKind::Binary(op, a, b) => self.check_binary(*op, a, b, pos)?,
            ExprKind::Assign(place, value) => {
                self.check_place(place)?;
                let t = self.check_expr(place, Expect::None)?;
                self.check_coerce(value, t)?;
                Ty::UNIT
            }
            ExprKind::AssignOp(op, place, value) => {
                self.check_place(place)?;
                self.check_binary(*op, place, value, pos)?;
                Ty::UNIT
            }
            ExprKind::AddrOf(m, inner) => {
                let hint = match exp.ty().map(|t| self.shallow(t)).filter(|t| t.as_var().is_none()) {
                    Some(t) => match *self.p.types.kind(t) {
                        TyKind::Ref(t, _) | TyKind::Ptr(t, _) => {
                            // An array literal can use the element type of an expected slice.
                            let array = matches!(inner.kind, ExprKind::Array(_) | ExprKind::Repeat(..));
                            if !array && self.p.types.is_unsized(t) { Expect::None } else { Expect::Has(t) }
                        }
                        _ => Expect::None,
                    },
                    None => Expect::None,
                };
                let t = self.check_expr(inner, hint)?;
                self.p.types.mk_ref(t, *m)
            }
            ExprKind::Cast(inner, ty) => {
                let to = self.p.resolve_ty(ty, self.module, self.self_ty)?;
                let from = self.check_expr(inner, Expect::Cast(to))?;
                let from = self.shallow(from);
                let is_ref = from.as_var().is_none() && matches!(self.p.types.kind(from), TyKind::Ref(..));
                if is_ref && matches!(self.p.types.kind(to), TyKind::Ptr(..)) {
                    self.coerce(inner.id, from, to, pos)?;
                } else {
                    self.casts.push((pos, from, to));
                }
                to
            }
            ExprKind::Field(base, name) => {
                let t = self.check_expr(base, Expect::None)?;
                let (t, derefs) = self.autoderef(t, pos)?;
                let found = match self.p.types.kind(t) {
                    TyKind::Adt(a) if !self.p.adts[*a as usize].is_enum() => {
                        let a = *a;
                        self.p.adt_fields(a)?;
                        self.find_field(a, 0, *name)
                    }
                    TyKind::Tuple(ts) => match name {
                        FieldName::Index(i) => ts.get(*i as usize).map(|&t| (*i, t)),
                        _ => None,
                    },
                    _ => None,
                };
                let Some((i, field_ty)) = found else {
                    bail!(pos, "no field `{}` on type `{}`", self.field_name(*name), self.p.ty_name(t));
                };
                let n = &mut self.nodes[e.id as usize];
                (n.derefs, n.target) = (derefs, Target::Field(i));
                field_ty
            }
            ExprKind::Index(base, index) => {
                let elem = self.check_index_base(e.id, base, pos)?;
                self.check_has(index, Ty::USIZE)?;
                elem
            }
            ExprKind::RangeIndex(base, args) => {
                let elem = self.check_index_base(e.id, base, pos)?;
                for e in [&args.start, &args.end].into_iter().flatten() {
                    self.check_has(e, Ty::USIZE)?;
                }
                self.p.types.mk(TyKind::Slice(elem))
            }
            ExprKind::Call(callee, args) => self.check_call(callee, args, pos)?,
            ExprKind::MethodCall(recv, name, args) => self.check_method(e.id, recv, *name, args, pos)?,
        })
    }

    /// Checks an expression used as a value; its type is a variable if it diverges.
    fn check_value(&mut self, e: &'a Expr, exp: Expect) -> Res<Ty> {
        let t = self.check_expr(e, exp)?;
        if self.p.types.is_unsized(t) && !matches!(e.kind, ExprKind::Unary(..)) {
            bail!(e.pos, "a value of type `{}` has no known size", self.p.ty_name(t));
        }
        Ok(if t == Ty::NEVER { self.new_var(Var::General(true)) } else { t })
    }
    fn int_literal(&mut self, exp: Expect) -> Ty {
        let hint = match exp {
            Expect::None => None,
            Expect::Cast(t) | Expect::Has(t) | Expect::Coerce(t) => Some(self.shallow(t)),
        };
        if let Some(t) = hint {
            if t.as_int().is_some() || self.is_int_var(t) {
                return t;
            }
            if let (Expect::Cast(_), None) = (exp, t.as_var()) {
                match self.p.types.kind(t) {
                    TyKind::Char => return Ty::U8,
                    TyKind::Ptr(..) => return Ty::USIZE,
                    _ => {}
                }
            }
        }
        self.new_var(Var::Int)
    }
    fn elem_hint(&mut self, exp: Expect) -> Expect {
        let Some(t) = exp.ty() else { return Expect::None };
        let t = self.shallow(t);
        if t.as_var().is_some() {
            return Expect::None;
        }
        match self.p.types.kind(t) {
            TyKind::Array(e, _) | TyKind::Slice(e) => Expect::Coerce(*e),
            _ => Expect::None,
        }
    }
    /// Checks one of several expressions that must agree on a type.
    fn check_arm(&mut self, e: &'a Expr, m: &mut Merge) -> Res<()> {
        let exp = match (m.expect, m.ty) {
            (Expect::Coerce(t), _) => Expect::Coerce(t),
            (_, Some(t)) => Expect::Coerce(t),
            (exp, None) => exp,
        };
        let t = self.check_expr(e, exp)?;
        match exp {
            Expect::Coerce(to) => {
                self.coerce(e.id, t, to, e.pos)?;
                if t != Ty::NEVER {
                    m.ty = Some(to);
                }
            }
            _ if t != Ty::NEVER => m.ty = Some(t),
            _ => {}
        }
        Ok(())
    }
    fn autoderef(&mut self, t: Ty, pos: u32) -> Res<(Ty, u8)> {
        let mut t = self.shallow(t);
        let mut derefs = 0;
        while let TyKind::Ref(inner, _) = self.known(t, pos)? {
            t = self.shallow(inner);
            derefs += 1;
        }
        Ok((t, derefs))
    }
    fn find_loop(&self, label: Option<Symbol>, pos: u32) -> Res<usize> {
        let found = match label {
            Some(_) => self.loops.iter().rposition(|l| l.label == label),
            None => self.loops.len().checked_sub(1),
        };
        match found {
            Some(i) => Ok(i),
            None => bail!(pos, "no loop to break from or continue"),
        }
    }
    fn check_cond(&mut self, c: &'a Cond) -> Res<()> {
        match c {
            Cond::Expr(e) => self.check_has(e, Ty::BOOL),
            Cond::Let(pat, e) => {
                let t = self.check_value(e, Expect::None)?;
                self.check_pat(pat, t, Mode::Move)?;
                self.commit_pat_names();
                Ok(())
            }
        }
    }
    fn check_block(&mut self, b: &'a Block, exp: Expect) -> Res<Ty> {
        let scope = self.scope.len();
        for s in &b.stmts {
            match s {
                Stmt::Let { pat, ty, init } => {
                    let t = match (ty, init) {
                        (Some(ty), init) => {
                            let t = self.p.resolve_ty(ty, self.module, self.self_ty)?;
                            if let Some(init) = init {
                                self.check_coerce(init, t)?;
                            }
                            t
                        }
                        (None, Some(init)) => self.check_value(init, Expect::None)?,
                        (None, None) => self.new_var(Var::General(false)),
                    };
                    if self.p.types.is_unsized(t) {
                        bail!(pat.pos, "a local cannot have type `{}`", self.p.ty_name(t));
                    }
                    self.check_pat(pat, t, Mode::Move)?;
                    self.commit_pat_names();
                }
                Stmt::Expr { expr, semi: true } => {
                    self.check_expr(expr, Expect::None)?;
                }
                Stmt::Expr { expr, semi: false } => self.check_coerce(expr, Ty::UNIT)?,
            }
        }
        let ty = match &b.tail {
            Some(tail) => {
                let mut m = Merge { expect: exp, ty: None };
                self.check_arm(tail, &mut m)?;
                m.ty.unwrap_or(Ty::NEVER)
            }
            None if self.diverges => Ty::NEVER,
            None => Ty::UNIT,
        };
        self.scope.truncate(scope);
        Ok(ty)
    }
    fn check_path(&mut self, id: NodeId, segs: &[Symbol], turbofish: Option<&'a Type>, pos: u32) -> Res<Ty> {
        let target = self.resolve_expr_path(segs, pos)?;
        self.nodes[id as usize].target = target;
        let name = || segs.last().unwrap();
        if turbofish.is_some() {
            bail!(pos, "generic arguments are not supported here");
        }
        Ok(match target {
            Target::Local(l) => self.locals[l as usize],
            Target::Def(def) => match def {
                Def::Const(id) => self.p.const_ty(id)?,
                Def::Static(id) => {
                    if self.ret.is_none() {
                        bail!(pos, "constants cannot refer to statics");
                    }
                    self.p.static_ty(id)?
                }
                Def::IntLimit(i, _) => Ty::int(i),
                Def::Ctor(a) => {
                    let AdtCtor { kind: CtorKind::Unit, ty, .. } = self.ctor(a, 0)? else {
                        bail!(pos, "constructor `{}` needs arguments", self.p.names.name(*name()));
                    };
                    ty
                }
                Def::Variant(a, v) => {
                    let AdtCtor { kind: CtorKind::Unit, ty, .. } = self.ctor(a, v)? else {
                        bail!(pos, "variant `{}` needs fields", self.p.names.name(*name()));
                    };
                    ty
                }
                _ => bail!(pos, "`{}` is not a value", self.p.names.name(*name())),
            },
            _ => unreachable!(),
        })
    }
    fn ctor(&mut self, adt: u32, variant: u32) -> Res<AdtCtor> {
        self.p.adt_fields(adt)?;
        let ty = self.p.adt_ty(adt);
        let v = &self.p.adts[adt as usize].variants[variant as usize];
        Ok(AdtCtor { kind: v.ctor, ty, fields: v.fields.len() })
    }
    fn check_call(&mut self, callee: &'a Expr, args: &'a [Expr], pos: u32) -> Res<Ty> {
        let single;
        let (segs, turbofish) = match &callee.kind {
            ExprKind::Ident(name) => {
                single = [*name];
                (&single[..], None)
            }
            ExprKind::Path(p) => (&p.segs[..], p.turbofish.as_ref()),
            _ => bail!(pos, "expected a fn"),
        };
        let target = self.resolve_expr_path(segs, callee.pos)?;
        self.nodes[callee.id as usize].target = target;
        let Target::Def(def) = target else { bail!(pos, "expected a fn, found a local variable") };
        if turbofish.is_some() && def != Def::SizeOf {
            bail!(pos, "generic arguments are not supported here");
        }
        let (adt, variant) = match def {
            Def::Fn(id) => {
                let f = &self.p.fns[id as usize];
                if self.ret.is_none() {
                    bail!(pos, "calls are not allowed in constants");
                }
                let (params, ret) = (f.params.clone(), f.ret);
                self.check_all(args, &params, pos)?;
                return Ok(ret);
            }
            Def::SizeOf => {
                let Some(t) = turbofish else { bail!(pos, "size_of needs a type argument") };
                let t = self.p.resolve_ty(t, self.module, self.self_ty)?;
                let size = self.p.layout(t, pos)?.size;
                self.nodes[callee.id as usize].target = Target::Int(size as i64);
                self.check_all(args, &[], pos)?;
                return Ok(Ty::USIZE);
            }
            Def::Ctor(a) => (a, 0),
            Def::Variant(a, v) => (a, v),
            _ => bail!(pos, "expected a fn"),
        };
        let c = self.ctor(adt, variant)?;
        if c.kind != CtorKind::Tuple {
            bail!(pos, "this constructor takes no arguments");
        }
        if args.len() != c.fields {
            bail!(pos, "expected {} arguments, found {}", c.fields, args.len());
        }
        for (i, arg) in args.iter().enumerate() {
            let t = self.p.adts[adt as usize].variants[variant as usize].fields[i].1;
            self.check_coerce(arg, t)?;
        }
        Ok(c.ty)
    }
    fn check_struct_lit(&mut self, id: NodeId, lit: &'a StructLit, pos: u32) -> Res<Ty> {
        let (ty, adt, variant) = self.resolve_struct_path(&lit.path)?;
        self.nodes[id as usize].target = Target::Def(Def::Variant(adt, variant));
        let count = self.p.adts[adt as usize].variants[variant as usize].fields.len();
        let mut seen = vec![false; count];
        for f in &lit.fields {
            let Some((i, t)) = self.find_field(adt, variant, f.name) else {
                bail!(f.expr.pos, "no field `{}` in `{}`", self.field_name(f.name), self.p.ty_name(ty));
            };
            if std::mem::replace(&mut seen[i as usize], true) {
                bail!(f.expr.pos, "field `{}` is given twice", self.field_name(f.name));
            }
            self.nodes[f.id as usize].target = Target::Field(i);
            self.check_coerce(&f.expr, t)?;
        }
        if let Some(base) = &lit.base {
            if self.p.adts[adt as usize].is_enum() {
                bail!(pos, "struct update needs a struct");
            }
            self.check_has(base, ty)?;
        } else if let Some(i) = seen.iter().position(|s| !s) {
            let name = self.p.adts[adt as usize].variants[variant as usize].fields[i].0;
            bail!(pos, "missing field `{}`", self.p.names.name(name));
        }
        Ok(ty)
    }
    fn check_place(&self, e: &Expr) -> Res<()> {
        let ok = match &e.kind {
            ExprKind::Ident(_) | ExprKind::Path(_) | ExprKind::Field(..) | ExprKind::Index(..) => true,
            ExprKind::Unary(op, _) => *op == UnOp::Deref,
            _ => false,
        };
        if ok { Ok(()) } else { bail!(e.pos, "cannot assign to this expression") }
    }
    fn check_binary(&mut self, op: BinOp, a: &'a Expr, b: &'a Expr, pos: u32) -> Res<Ty> {
        if matches!(op, BinOp::AndAnd | BinOp::OrOr) {
            self.check_has(a, Ty::BOOL)?;
            let diverges = self.diverges;
            self.check_has(b, Ty::BOOL)?;
            self.diverges = diverges;
            return Ok(Ty::BOOL);
        }
        let t = self.check_value(a, Expect::None)?;
        if op.is_shift() {
            let u = self.check_value(b, Expect::None)?;
            for (t, e) in [(t, a), (u, b)] {
                let t = self.shallow(t);
                if !self.is_int_var(t) && t.as_int().is_none() {
                    bail!(e.pos, "cannot shift with type `{}`", self.p.ty_name(t));
                }
            }
            return Ok(t);
        }
        self.check_has(b, t)?;
        let s = self.shallow(t);
        let ok = self.is_int_var(s) || s.as_int().is_some() || s.as_var().is_none() && match self.p.types.kind(s) {
            TyKind::Bool => op.is_cmp() || matches!(op, BinOp::And | BinOp::Or | BinOp::Xor),
            TyKind::Char | TyKind::Ptr(..) => op.is_cmp(),
            _ => false,
        };
        if !ok {
            bail!(pos, "operator is not defined for type `{}`", self.p.ty_name(s));
        }
        Ok(if op.is_cmp() { Ty::BOOL } else { t })
    }
    fn check_index_base(&mut self, id: NodeId, base: &'a Expr, pos: u32) -> Res<Ty> {
        let t = self.check_expr(base, Expect::None)?;
        let (t, derefs) = self.autoderef(t, pos)?;
        self.nodes[id as usize].derefs = derefs;
        match self.p.types.kind(t) {
            TyKind::Array(e, _) | TyKind::Slice(e) => Ok(*e),
            _ => bail!(pos, "cannot index into a value of type `{}`", self.p.ty_name(t)),
        }
    }
    fn check_method(&mut self, id: NodeId, recv: &'a Expr, name: Symbol, args: &'a [Expr], pos: u32) -> Res<Ty> {
        if self.ret.is_none() {
            bail!(pos, "calls are not allowed in constants");
        }
        let recv_ty = self.check_expr(recv, Expect::None)?;
        let (t, derefs) = self.autoderef(recv_ty, pos)?;
        self.nodes[id as usize].derefs = derefs;
        let kind = self.p.types.kind(t).clone();
        if let TyKind::Adt(a) = kind {
            if let Some(&Def::Fn(f)) = self.p.assoc.get(&(a, name)) {
                let def = &self.p.fns[f as usize];
                if let Some((self_kind, _)) = def.ast.self_param {
                    let (params, ret) = (def.params.clone(), def.ret);
                    let node = &mut self.nodes[id as usize];
                    node.target = Target::Def(Def::Fn(f));
                    node.autoref = match self_kind {
                        SelfKind::Value => None,
                        SelfKind::Ref => Some(false),
                        SelfKind::RefMut => Some(true),
                    };
                    self.check_all(args, &params[1..], pos)?;
                    return Ok(ret);
                }
            }
        }
        use Builtin::*;
        let (builtin, ret) = match (&kind, self.p.names.name(name)) {
            (TyKind::Array(..) | TyKind::Slice(_), "len") => (Len, Ty::USIZE),
            (TyKind::Str, "len") => (StrLen, Ty::USIZE),
            (TyKind::Str, "as_bytes") => {
                let bytes = self.p.types.mk(TyKind::Slice(Ty::U8));
                (AsBytes, self.p.types.mk_ref(bytes, false))
            }
            (TyKind::Int(_), "wrapping_add") => (WrappingAdd, t),
            (TyKind::Int(_), "wrapping_sub") => (WrappingSub, t),
            (TyKind::Int(_), "wrapping_mul") => (WrappingMul, t),
            (TyKind::Int(_), "wrapping_neg") => (WrappingNeg, t),
            (TyKind::Ptr(..), "is_null") => (IsNull, Ty::BOOL),
            (TyKind::Ptr(..), "add") => (PtrAdd, t),
            _ => bail!(pos, "no method `{}` on type `{}`", self.p.names.name(name), self.p.ty_name(t)),
        };
        self.nodes[id as usize].target = Target::Builtin(builtin);
        match builtin {
            WrappingAdd | WrappingSub | WrappingMul => self.check_all(args, &[t], pos)?,
            PtrAdd => self.check_all(args, &[Ty::USIZE], pos)?,
            _ => self.check_all(args, &[], pos)?,
        }
        Ok(ret)
    }

    // ---- patterns ----
    /// Checks `pat` against a value of type `ty`, with default binding modes.
    fn check_pat(&mut self, pat: &'a Pat, ty: Ty, mut mode: Mode) -> Res<()> {
        let pos = pat.pos;
        let mut ty = self.shallow(ty);
        // An identifier may turn out to be a constant or a unit variant or struct.
        let mut path_target = None;
        match &pat.kind {
            PatKind::Wild => {
                self.nodes[pat.id as usize].ty = ty;
                return Ok(());
            }
            PatKind::Or(alts) => return self.check_or_pat(alts, ty, mode),
            PatKind::Ident { by_ref, mutable, name, sub } => {
                if by_ref.is_none() && !mutable && sub.is_none() {
                    match self.p.module_lookup(self.module, *name, Ns::Value, pos)? {
                        Some(def @ (Def::Const(_) | Def::Variant(..) | Def::Ctor(_))) if self.is_unit_like(def) => {
                            path_target = Some(def);
                        }
                        _ => {}
                    }
                }
                if path_target.is_none() {
                    let autoref = by_ref.or(match mode {
                        Mode::Move => None,
                        Mode::Ref => Some(false),
                        Mode::RefMut => Some(true),
                    });
                    let local_ty = match autoref {
                        Some(m) => self.p.types.mk_ref(ty, m),
                        None => ty,
                    };
                    let local = self.bind_name(*name, local_ty, pos)?;
                    self.nodes[pat.id as usize] = Node { ty, target: Target::Local(local), autoref, ..NO_NODE };
                    return sub.as_ref().map_or(Ok(()), |s| self.check_pat(s, ty, mode));
                }
            }
            PatKind::Ref(inner) => {
                self.nodes[pat.id as usize].ty = ty;
                let target = match ty.as_var() {
                    Some(_) => {
                        let v = self.new_var(Var::General(false));
                        let r = self.p.types.mk_ref(v, false);
                        self.unify(ty, r, pos)?;
                        v
                    }
                    None => match self.p.types.kind(ty) {
                        TyKind::Ref(t, _) => *t,
                        _ => bail!(pos, "expected a value of type `{}`, found a reference pattern", self.p.ty_name(ty)),
                    },
                };
                return self.check_pat(inner, target, Mode::Move);
            }
            _ => {}
        }
        // The remaining patterns look through references.
        let mut derefs = 0;
        while ty.as_var().is_none() {
            let TyKind::Ref(inner, m) = *self.p.types.kind(ty) else { break };
            mode = if m && mode != Mode::Ref { Mode::RefMut } else { Mode::Ref };
            ty = self.shallow(inner);
            derefs += 1;
        }
        let node = &mut self.nodes[pat.id as usize];
        (node.ty, node.derefs) = (ty, derefs);
        match &pat.kind {
            PatKind::Int { neg, suffix, .. } => {
                let t = match suffix {
                    Some(s) => Ty::int(*s),
                    None => self.new_var(Var::Int),
                };
                self.unify(ty, t, pos)?;
                if *neg {
                    self.negations.push((pos, t));
                }
            }
            PatKind::Bool(_) => self.unify(ty, Ty::BOOL, pos)?,
            PatKind::Char(_) => self.unify(ty, Ty::CHAR, pos)?,
            PatKind::Byte(_) => self.unify(ty, Ty::U8, pos)?,
            PatKind::Range(lo, hi) => {
                self.check_pat(lo, ty, mode)?;
                self.check_pat(hi, ty, mode)?;
                let t = self.shallow(ty);
                if !self.is_int_var(t) && t.as_int().is_none() && t != Ty::CHAR {
                    bail!(pos, "range patterns need integers or chars");
                }
            }
            PatKind::Ident { .. } => self.check_path_pat(pat.id, path_target.unwrap(), ty, pos)?,
            PatKind::Path(p) => {
                let def = self.p.resolve_path(&p.segs, Ns::Value, self.module, self.self_ty, pos)?;
                if !self.is_unit_like(def) {
                    bail!(pos, "expected a constant, unit struct or unit variant");
                }
                self.check_path_pat(pat.id, def, ty, pos)?;
            }
            PatKind::Tuple { pats, rest } => {
                if ty.as_var().is_some() {
                    let ts: Vec<Ty> = pats.iter().map(|_| self.new_var(Var::General(false))).collect();
                    let t = self.p.types.mk(TyKind::Tuple(ts.into()));
                    self.unify(ty, t, pos)?;
                    ty = self.shallow(ty);
                }
                let TyKind::Tuple(ts) = self.p.types.kind(ty).clone() else {
                    bail!(pos, "expected `{}`, found a tuple pattern", self.p.ty_name(ty));
                };
                self.nodes[pat.id as usize].ty = ty;
                self.check_pat_count(pats.len(), *rest, ts.len(), pos)?;
                for (p, &t) in pats.iter().zip(ts.iter()) {
                    self.check_pat(p, t, mode)?;
                }
            }
            PatKind::TupleStruct { path, pats, rest } => {
                let def = self.p.resolve_path(&path.segs, Ns::Value, self.module, self.self_ty, pos)?;
                let (adt, variant) = match def {
                    Def::Ctor(a) => (a, 0),
                    Def::Variant(a, v) => (a, v),
                    _ => bail!(pos, "expected a tuple struct or tuple variant"),
                };
                let c = self.ctor(adt, variant)?;
                if c.kind != CtorKind::Tuple {
                    bail!(pos, "expected a tuple struct or tuple variant");
                }
                self.unify(ty, c.ty, pos)?;
                let node = &mut self.nodes[pat.id as usize];
                (node.ty, node.target) = (c.ty, Target::Def(def));
                self.check_pat_count(pats.len(), *rest, c.fields, pos)?;
                for (i, p) in pats.iter().enumerate() {
                    let t = self.p.adts[adt as usize].variants[variant as usize].fields[i].1;
                    self.check_pat(p, t, mode)?;
                }
            }
            PatKind::Struct { path, fields, rest } => {
                let (t, adt, variant) = self.resolve_struct_path(path)?;
                self.unify(ty, t, pos)?;
                let node = &mut self.nodes[pat.id as usize];
                (node.ty, node.target) = (t, Target::Def(Def::Variant(adt, variant)));
                let mut seen = Vec::with_capacity(fields.len());
                for f in fields {
                    let Some((i, t)) = self.find_field(adt, variant, FieldName::Named(f.name)) else {
                        bail!(f.pat.pos, "no field `{}` in `{}`", self.p.names.name(f.name), self.p.ty_name(t));
                    };
                    if seen.contains(&i) {
                        bail!(f.pat.pos, "field `{}` is matched twice", self.p.names.name(f.name));
                    }
                    seen.push(i);
                    self.nodes[f.id as usize].target = Target::Field(i);
                    self.check_pat(&f.pat, t, mode)?;
                }
                let v = &self.p.adts[adt as usize].variants[variant as usize];
                if !rest && seen.len() != v.fields.len() {
                    bail!(pos, "pattern does not mention all fields; add `..`");
                }
            }
            PatKind::Wild | PatKind::Or(_) | PatKind::Ref(_) => unreachable!(),
        }
        Ok(())
    }
    fn check_pat_count(&self, pats: usize, rest: bool, fields: usize, pos: u32) -> Res<()> {
        if pats > fields || pats < fields && !rest {
            bail!(pos, "expected {fields} subpatterns, found {pats}");
        }
        Ok(())
    }
    fn is_unit_like(&self, def: Def) -> bool {
        match def {
            Def::Const(_) | Def::IntLimit(..) => true,
            Def::Ctor(a) => match self.p.adts[a as usize].ast {
                crate::program::AdtAst::Struct(s) => s.ctor == CtorKind::Unit,
                _ => false,
            },
            Def::Variant(a, v) => match self.p.adts[a as usize].ast {
                crate::program::AdtAst::Enum(e) => e.variants[v as usize].ctor == CtorKind::Unit,
                _ => false,
            },
            _ => false,
        }
    }
    fn check_path_pat(&mut self, id: NodeId, def: Def, ty: Ty, pos: u32) -> Res<()> {
        let t = match def {
            Def::Const(c) => {
                let t = self.p.const_ty(c)?;
                if t.as_int().is_none() && t != Ty::BOOL && t != Ty::CHAR {
                    bail!(pos, "constant patterns must be integers, bools or chars");
                }
                t
            }
            Def::IntLimit(i, _) => Ty::int(i),
            Def::Ctor(a) | Def::Variant(a, _) => self.p.adt_ty(a),
            _ => unreachable!(),
        };
        self.unify(ty, t, pos)?;
        let node = &mut self.nodes[id as usize];
        (node.ty, node.target) = (t, Target::Def(def));
        Ok(())
    }
    fn bind_name(&mut self, name: Symbol, ty: Ty, pos: u32) -> Res<u32> {
        let mut local = None;
        if let Some(names) = &self.or_names {
            let Some(&(_, l)) = names.iter().find(|(n, _)| *n == name) else {
                bail!(pos, "`{}` is not bound in all alternatives", self.p.names.name(name));
            };
            local = Some(l);
        }
        if self.pat_names.iter().any(|(n, _)| *n == name) {
            bail!(pos, "`{}` is bound twice in one pattern", self.p.names.name(name));
        }
        let local = match local {
            Some(l) => {
                self.unify(self.locals[l as usize], ty, pos)?;
                l
            }
            None => self.new_local(ty),
        };
        self.pat_names.push((name, local));
        Ok(local)
    }
    fn check_or_pat(&mut self, alts: &'a [Pat], ty: Ty, mode: Mode) -> Res<()> {
        let before = self.pat_names.len();
        self.check_pat(&alts[0], ty, mode)?;
        let first = self.pat_names[before..].to_vec();
        let outer = self.or_names.take();
        for alt in &alts[1..] {
            self.pat_names.truncate(before);
            self.or_names = Some(first.clone());
            self.check_pat(alt, ty, mode)?;
            if self.pat_names.len() != before + first.len() {
                bail!(alt.pos, "alternatives bind different names");
            }
        }
        self.or_names = outer;
        Ok(())
    }
}

struct AdtCtor {
    kind: CtorKind,
    ty: Ty,
    fields: usize,
}
fn f_pos(f: &Fn) -> u32 {
    f.body.as_ref().map_or(0, |b| b.pos)
}
