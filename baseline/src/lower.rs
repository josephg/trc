//! Checked AST -> IR, one fn at a time.
use crate::ast::*;
use crate::consteval::wrap;
use crate::data::{field_ty, Data};
use crate::ir::*;
use crate::program::{ConstVal, Def, Layout, Program};
use crate::typeck::{Body, Builtin, Node, Target};
use crate::types::*;
use crate::util::*;
use std::rc::Rc;

/// Foreign fns, deduplicated by name.
#[derive(Default)]
pub struct Imports {
    pub names: Vec<Symbol>,
    map: FxMap<Symbol, u32>,
}
impl Imports {
    pub fn add(&mut self, name: Symbol) -> u32 {
        *self.map.entry(name).or_insert_with(|| {
            self.names.push(name);
            self.names.len() as u32 - 1
        })
    }
}

/// Where a value lives; `len` is meaningful for slices and `str`.
#[derive(Clone, Copy)]
struct Place {
    mem: Mem,
    len: Opd,
}
struct LoopInfo {
    label: Option<Symbol>,
    on_break: Label,
    on_continue: Label,
    dst: Mem,
}

struct Lower<'b, 'a> {
    p: &'b mut Program<'a>,
    data: &'b mut Data,
    imports: &'b mut Imports,
    body: &'b Body,
    f: &'b mut IrFn,
    /// Frame offset of each local, once declared.
    slots: Vec<u32>,
    /// Current and maximal extent of the frame. Temporaries are freed at the end of expression statements.
    top: u64,
    max: u64,
    loops: Vec<LoopInfo>,
    ret: Mem,
    ret_label: Label,
    /// The current position is unreachable: emit nothing.
    dead: bool,
    /// Constants used as places must be copied, since they are about to be borrowed mutably.
    copy_consts: bool,
    /// While trying the combinations of a guarded arm: the alternative to use for each or-pattern.
    or_picks: Vec<(NodeId, usize)>,
}

/// The destination of values without size.
const NOWHERE: Mem = Mem { base: Base::Frame, off: 0 };
const ZERO: Opd = Opd::Imm(0);

pub fn lower_fn(p: &mut Program, data: &mut Data, imports: &mut Imports, id: u32, body: &Body, f: &mut IrFn) -> Res<()> {
    f.insts.clear();
    f.args.clear();
    f.params.clear();
    f.labels = 0;
    let def = &p.fns[id as usize];
    let (ast, params, ret_ty, pos) = (def.ast, def.params.clone(), def.ret, def.pos);
    let mut cx = Lower {
        p, data, imports, body, f, slots: vec![0; body.locals.len()], top: 0, max: 0, loops: Vec::new(),
        ret: NOWHERE, ret_label: 0, dead: false, copy_consts: false, or_picks: Vec::new(),
    };
    cx.ret_label = cx.new_label();
    let ret_size = cx.size(ret_ty);
    let ret_slot = cx.alloc(if ret_size > 16 { 8 } else { ret_size });
    cx.f.ret = (ret_slot, ret_size);
    cx.ret = if ret_size > 16 { Mem { base: Base::Ptr(ret_slot), off: 0 } } else { Mem::frame(ret_slot) };

    let mut offsets = Vec::with_capacity(params.len());
    for &t in params.iter() {
        let size = cx.size(t);
        let off = cx.alloc(size);
        if size > 0 {
            cx.f.params.push((off, size));
        }
        offsets.push(off);
    }
    if let Some((_, node)) = ast.self_param {
        cx.set_slot(node, offsets.remove(0));
    }
    for ((pat, _), off) in ast.params.iter().zip(offsets) {
        cx.bind_value(pat, Mem::frame(off));
    }
    let ret = cx.ret;
    cx.eval(ast.body.as_ref().unwrap(), ret);
    let label = cx.ret_label;
    cx.label(label);
    cx.emit(Inst::Ret);
    if cx.max >= 1 << 30 {
        bail!(pos, "the frame of this fn is too large");
    }
    cx.f.frame_size = cx.max as u32;
    Ok(())
}

fn cc(op: BinOp) -> Cc {
    match op {
        BinOp::Eq => Cc::Eq,
        BinOp::Ne => Cc::Ne,
        BinOp::Lt => Cc::Lt,
        BinOp::Le => Cc::Le,
        BinOp::Gt => Cc::Gt,
        _ => Cc::Ge,
    }
}
fn arith(op: BinOp) -> Op {
    match op {
        BinOp::Add => Op::Add,
        BinOp::Sub => Op::Sub,
        BinOp::Mul => Op::Mul,
        BinOp::Div => Op::Div,
        BinOp::Rem => Op::Rem,
        BinOp::And => Op::And,
        BinOp::Or => Op::Or,
        BinOp::Xor => Op::Xor,
        _ => unreachable!(),
    }
}
/// Evaluating a simple expression cannot change any variable.
fn is_simple(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(..) | ExprKind::Bool(_) | ExprKind::Char(_) | ExprKind::Byte(_) | ExprKind::Str(_)
        | ExprKind::ByteStr(_) | ExprKind::Ident(_) | ExprKind::Path(_) => true,
        ExprKind::Field(e, _) | ExprKind::Unary(_, e) | ExprKind::Cast(e, _) | ExprKind::AddrOf(_, e) => is_simple(e),
        _ => false,
    }
}

impl Lower<'_, '_> {
    // ---- helpers ----
    fn node(&self, id: NodeId) -> Node {
        self.body.nodes[id as usize]
    }
    fn ty(&self, e: &Expr) -> Ty {
        self.node(e.id).ty
    }
    fn emit(&mut self, i: Inst) {
        if !self.dead {
            self.f.insts.push(i);
        }
    }
    fn new_label(&mut self) -> Label {
        self.f.labels += 1;
        self.f.labels - 1
    }
    fn label(&mut self, l: Label) {
        self.dead = false;
        self.emit(Inst::Label(l));
    }
    fn jump(&mut self, l: Label) {
        self.emit(Inst::Jump(l));
        self.dead = true;
    }
    fn layout(&mut self, t: Ty) -> Rc<Layout> {
        self.p.layout(t, 0).expect("layouts of checked types exist")
    }
    fn size(&mut self, t: Ty) -> u32 {
        if let Some(i) = t.as_int() { i.size() } else { self.layout(t).size as u32 }
    }
    fn alloc(&mut self, size: u32) -> u32 {
        let off = self.top;
        self.top += align_up(size as u64, 8);
        self.max = self.max.max(self.top);
        off as u32
    }
    fn temp(&mut self, size: u32) -> Mem {
        Mem::frame(self.alloc(size))
    }
    /// The register representation of a type, if it has one.
    fn scalar(&mut self, t: Ty) -> Option<Scalar> {
        if let Some(i) = t.as_int() {
            return Some(i.scalar());
        }
        match *self.p.types.kind(t) {
            TyKind::Bool => Some(Scalar::BOOL),
            TyKind::Char => Some(Scalar::CHAR),
            TyKind::Ptr(..) => Some(Scalar::PTR),
            TyKind::Ref(t, _) if !self.p.types.is_unsized(t) => Some(Scalar::PTR),
            TyKind::Adt(a) if self.p.adts[a as usize].is_unit_enum() => self.layout(t).tag,
            _ => None,
        }
    }
    fn mov(&mut self, dst: Mem, src: Opd, s: Scalar) {
        self.emit(Inst::Mov { dst, src, from: s, to: s });
    }
    fn copy(&mut self, dst: Mem, src: Mem, t: Ty) {
        if let Some(s) = self.scalar(t) {
            self.mov(dst, Opd::Mem(src), s);
        } else {
            let size = self.size(t);
            if size > 0 {
                self.emit(Inst::Copy { dst, src, size });
            }
        }
    }
    /// A private copy of an operand that a later side effect could change.
    fn snapshot(&mut self, o: Opd, s: Scalar) -> Opd {
        let Opd::Mem(_) = o else { return o };
        let t = self.temp(8);
        self.mov(t, o, s);
        Opd::Mem(t)
    }
    /// The address of a place.
    fn addr(&mut self, mem: Mem) -> Opd {
        if let Mem { base: Base::Ptr(slot), off: 0 } = mem {
            return Opd::Mem(Mem::frame(slot));
        }
        let t = self.temp(8);
        self.emit(Inst::Lea { dst: t, src: mem });
        Opd::Mem(t)
    }
    /// The target of a pointer stored in `mem`.
    fn deref(&mut self, mem: Mem) -> Place {
        let slot = match mem {
            Mem { base: Base::Frame, off } => off,
            _ => {
                let t = self.alloc(8);
                self.mov(Mem::frame(t), Opd::Mem(mem), Scalar::PTR);
                t
            }
        };
        Place { mem: Mem { base: Base::Ptr(slot), off: 0 }, len: Opd::Mem(mem.add(8)) }
    }
    /// Follows `n` references starting from a place of type `t`.
    fn autoderef(&mut self, mut place: Place, mut t: Ty, n: u8) -> (Place, Ty) {
        for _ in 0..n {
            place = self.deref(place.mem);
            t = self.p.types.pointee(t);
        }
        if let TyKind::Array(_, n) = *self.p.types.kind(t) {
            place.len = Opd::Imm(n as i64);
        }
        (place, t)
    }
    fn store_ref(&mut self, dst: Mem, place: Place, t: Ty) {
        match place.mem {
            Mem { base: Base::Ptr(slot), off: 0 } => self.mov(dst, Opd::Mem(Mem::frame(slot)), Scalar::PTR),
            src => self.emit(Inst::Lea { dst, src }),
        }
        if self.p.types.is_unsized(t) {
            self.mov(dst.add(8), place.len, Scalar::PTR);
        }
    }

    // ---- operands and places ----
    /// The value of an expression that is a scalar constant.
    fn constant(&mut self, e: &Expr) -> Option<i64> {
        let node = self.node(e.id);
        let v = match &e.kind {
            ExprKind::Int(v, _) => *v as i64,
            ExprKind::Bool(b) => *b as i64,
            ExprKind::Char(c) => *c as i64,
            ExprKind::Byte(b) => *b as i64,
            ExprKind::Unary(UnOp::Neg, v) => match v.kind {
                ExprKind::Int(v, _) => (v as i64).wrapping_neg(),
                _ => return None,
            },
            ExprKind::Cast(inner, _) => self.constant(inner)?,
            ExprKind::Ident(_) | ExprKind::Path(_) => match node.target {
                Target::Def(def) => self.constant_def(def)?,
                _ => return None,
            },
            _ => return None,
        };
        Some(self.scalar(node.ty)?.normalize(v))
    }
    fn constant_def(&mut self, def: Def) -> Option<i64> {
        match def {
            Def::Const(id) => match self.p.consts[id as usize].value.as_ref().unwrap() {
                ConstVal::Int(v) => Some(*v as i64),
                _ => None,
            },
            Def::IntLimit(i, max) => Some(if max { i.max() } else { i.min() } as i64),
            Def::Variant(a, v) if self.p.adts[a as usize].is_unit_enum() => {
                let t = self.p.adt_ty(a);
                Some(self.layout(t).discrs[v as usize])
            }
            _ => None,
        }
    }
    fn is_place(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Ident(_) | ExprKind::Path(_) => {
                matches!(self.node(e.id).target, Target::Local(_) | Target::Def(Def::Static(_) | Def::Const(_)))
            }
            ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::RangeIndex(..) => true,
            ExprKind::Unary(op, _) => *op == UnOp::Deref,
            _ => false,
        }
    }
    /// Evaluates a scalar, before any coercion. The result may be the variable itself; see `snapshot`.
    fn opd(&mut self, e: &Expr) -> Opd {
        if let Some(v) = self.constant(e) {
            return Opd::Imm(v);
        }
        if self.is_place(e) {
            return Opd::Mem(self.place(e).mem);
        }
        let ty = self.ty(e);
        let size = self.size(ty);
        let t = self.temp(size);
        self.value(e, t);
        if ty == Ty::NEVER { ZERO } else { Opd::Mem(t) }
    }
    /// Evaluates two scalar operands, left to right.
    fn opd_pair(&mut self, a: &Expr, b: &Expr) -> (Opd, Opd) {
        let mut x = self.opd(a);
        if !is_simple(b) && self.is_place(a) {
            let t = self.ty(a);
            if let Some(s) = self.scalar(t) {
                x = self.snapshot(x, s);
            }
        }
        (x, self.opd(b))
    }
    /// Evaluates any value, after coercion, to memory that may be the variable itself.
    fn value_mem(&mut self, e: &Expr) -> Mem {
        if self.is_place(e) && !self.node(e.id).unsize {
            return self.place(e).mem;
        }
        let size = self.coerced_size(e);
        let t = self.temp(size);
        self.eval(e, t);
        t
    }
    fn coerced_size(&mut self, e: &Expr) -> u32 {
        let node = self.node(e.id);
        if node.unsize { 16 } else { self.size(node.ty) }
    }
    fn place(&mut self, e: &Expr) -> Place {
        let node = self.node(e.id);
        let mem = match &e.kind {
            ExprKind::Ident(_) | ExprKind::Path(_) if self.is_place(e) => match node.target {
                Target::Local(l) => Mem::frame(self.slots[l as usize]),
                Target::Def(Def::Static(id)) => self.data.static_mem(id),
                Target::Def(Def::Const(id)) => {
                    if let Some(v) = self.constant(e) {
                        let s = self.scalar(node.ty).unwrap();
                        let t = self.temp(8);
                        self.mov(t, Opd::Imm(v), s);
                        t
                    } else {
                        let mem = self.data.constant(self.p, id);
                        if self.copy_consts {
                            let size = self.size(node.ty);
                            let t = self.temp(size);
                            self.copy(t, mem, node.ty);
                            t
                        } else {
                            mem
                        }
                    }
                }
                _ => unreachable!(),
            },
            ExprKind::Field(base, _) => {
                let (place, t) = self.base_place(base, node.derefs);
                let Target::Field(i) = node.target else { unreachable!() };
                place.mem.add(self.layout(t).offsets[0][i as usize])
            }
            ExprKind::Index(base, index) => {
                let (place, t) = self.base_place(base, node.derefs);
                // As in rustc, a base reached through a variable is read after the index is evaluated.
                let index = self.opd(index);
                let size = self.size(node.ty);
                match (index, place.len) {
                    (Opd::Imm(i), Opd::Imm(n)) if (i as u64) < n as u64 && !self.p.types.is_unsized(t) => {
                        place.mem.add(i as u32 * size)
                    }
                    _ => {
                        let site = Site::new(Reason::Bounds, e.pos);
                        self.emit(Inst::PanicIf { cc: Cc::Ge, ty: Scalar::PTR, a: index, b: place.len, site });
                        self.offset(place.mem, index, size)
                    }
                }
            }
            ExprKind::RangeIndex(base, args) => {
                let elem = self.p.types.kind(node.ty).clone();
                let TyKind::Slice(elem) = elem else { unreachable!() };
                return self.slice_place(base, args, node.derefs, elem, e.pos);
            }
            ExprKind::Unary(UnOp::Deref, inner) => {
                let ptr = self.value_mem(inner);
                return self.deref(ptr);
            }
            _ => {
                let size = self.size(node.ty);
                let t = self.temp(size);
                self.value(e, t);
                t
            }
        };
        Place { mem, len: ZERO }
    }
    fn base_place(&mut self, base: &Expr, derefs: u8) -> (Place, Ty) {
        let place = self.place(base);
        self.autoderef(place, self.ty(base), derefs)
    }
    /// Protects a place from side effects of a following expression.
    fn stable_place(&mut self, place: Place, next_is_simple: bool) -> Place {
        if next_is_simple {
            return place;
        }
        let mem = match place.mem {
            Mem { base: Base::Ptr(slot), off } => {
                let Opd::Mem(t) = self.snapshot(Opd::Mem(Mem::frame(slot)), Scalar::PTR) else { unreachable!() };
                Mem { base: Base::Ptr(t.off), off }
            }
            m => m,
        };
        Place { mem, len: self.snapshot(place.len, Scalar::PTR) }
    }
    /// `mem + index * scale`
    fn offset(&mut self, mem: Mem, index: Opd, scale: u32) -> Mem {
        let base = self.addr(mem);
        let t = self.alloc(8);
        self.emit(Inst::PtrAdd { dst: Mem::frame(t), base, index, scale });
        Mem { base: Base::Ptr(t), off: 0 }
    }
    fn slice_place(&mut self, base: &Expr, args: &RangeArgs, derefs: u8, elem: Ty, pos: u32) -> Place {
        let (place, _) = self.base_place(base, derefs);
        let simple = |e: &Option<Expr>| e.as_ref().map_or(true, is_simple);
        let place = self.stable_place(place, simple(&args.start) && simple(&args.end));
        let mut start = args.start.as_ref().map_or(ZERO, |e| self.opd(e));
        if !simple(&args.end) {
            start = self.snapshot(start, Scalar::PTR);
        }
        let mut end = args.end.as_ref().map_or(place.len, |e| self.opd(e));
        let site = Site::new(Reason::Slice, pos);
        let ty = Scalar::PTR;
        if args.inclusive {
            self.emit(Inst::PanicIf { cc: Cc::Eq, ty, a: end, b: Opd::Imm(-1), site });
            let t = self.temp(8);
            self.emit(Inst::Bin { op: Op::Add, ty, dst: t, a: end, b: Opd::Imm(1), site: None });
            end = Opd::Mem(t);
        }
        self.emit(Inst::PanicIf { cc: Cc::Gt, ty, a: start, b: end, site });
        self.emit(Inst::PanicIf { cc: Cc::Gt, ty, a: end, b: place.len, site });
        let size = self.size(elem);
        let mem = self.offset(place.mem, start, size);
        let len = self.temp(8);
        self.emit(Inst::Bin { op: Op::Sub, ty, dst: len, a: end, b: start, site: None });
        Place { mem, len: Opd::Mem(len) }
    }
    /// A place that will be borrowed mutably (or not): constants must then be copied first.
    fn borrowed_place(&mut self, e: &Expr, mutable: bool) -> Place {
        let saved = std::mem::replace(&mut self.copy_consts, mutable);
        let place = self.place(e);
        self.copy_consts = saved;
        place
    }

    // ---- values ----
    /// Evaluates `e`, with its coercion, into `dst`. Nothing that `e` can read may alias `dst`.
    fn eval(&mut self, e: &Expr, dst: Mem) {
        let node = self.node(e.id);
        if !node.unsize {
            return self.value(e, dst);
        }
        let ptr = self.opd(e);
        self.mov(dst, ptr, Scalar::PTR);
        let TyKind::Array(_, n) = *self.p.types.kind(self.p.types.pointee(node.ty)) else { unreachable!() };
        self.mov(dst.add(8), Opd::Imm(n as i64), Scalar::PTR);
    }
    /// Evaluates for side effects only.
    fn discard(&mut self, e: &Expr) {
        if self.is_place(e) {
            self.place(e);
            return;
        }
        let size = self.coerced_size(e);
        let t = self.temp(size);
        self.eval(e, t);
    }
    fn value(&mut self, e: &Expr, dst: Mem) {
        let node = self.node(e.id);
        if let Some(v) = self.constant(e) {
            let s = self.scalar(node.ty).unwrap();
            return self.mov(dst, Opd::Imm(v), s);
        }
        if self.is_place(e) {
            let src = self.place(e).mem;
            return self.copy(dst, src, node.ty);
        }
        match &e.kind {
            ExprKind::Str(s) | ExprKind::ByteStr(s) => {
                let off = self.data.string(self.p, *s);
                self.emit(Inst::Lea { dst, src: Mem { base: Base::Rodata, off } });
                if let ExprKind::Str(_) = e.kind {
                    let len = self.p.strs[*s as usize].len() as i64;
                    self.mov(dst.add(8), Opd::Imm(len), Scalar::PTR);
                }
            }
            ExprKind::Ident(_) | ExprKind::Path(_) => self.construct(node.target, &[], node.ty, dst),
            ExprKind::Struct(lit) => self.struct_lit(lit, node, dst),
            ExprKind::Tuple(es) => {
                let l = self.layout(node.ty);
                for (e, off) in es.iter().zip(l.offsets[0].iter()) {
                    self.eval(e, dst.add(*off));
                }
            }
            ExprKind::Array(es) => {
                let TyKind::Array(t, _) = *self.p.types.kind(node.ty) else { unreachable!() };
                let size = self.size(t);
                for (i, e) in es.iter().enumerate() {
                    self.eval(e, dst.add(i as u32 * size));
                }
            }
            ExprKind::Repeat(v, _) => {
                let TyKind::Array(t, n) = *self.p.types.kind(node.ty) else { unreachable!() };
                let size = self.size(t);
                if n == 0 || size == 0 {
                    self.discard(v);
                } else if self.constant(v) == Some(0) {
                    self.emit(Inst::Zero { dst, size: size * n as u32 });
                } else {
                    self.eval(v, dst);
                    self.emit(Inst::Repeat { dst, elem: size, count: n as u32 });
                }
            }
            ExprKind::Block(b) => self.block(b, dst),
            ExprKind::If(cond, then, els) => {
                let (no, end) = (self.new_label(), self.new_label());
                self.cond(cond, no);
                self.eval(then, dst);
                if let Some(els) = els {
                    self.jump(end);
                    self.label(no);
                    self.eval(els, dst);
                    self.label(end);
                } else {
                    self.label(no);
                }
            }
            ExprKind::Match(scrutinee, arms) => self.match_expr(scrutinee, arms, dst),
            ExprKind::While(label, cond, body) => {
                let (top, end) = (self.new_label(), self.new_label());
                self.label(top);
                self.cond(cond, end);
                self.loop_body(*label, end, top, NOWHERE, body);
                self.jump(top);
                self.label(end);
            }
            ExprKind::Loop(label, body) => {
                let (top, end) = (self.new_label(), self.new_label());
                self.label(top);
                self.loop_body(*label, end, top, dst, body);
                self.jump(top);
                if node.ty != Ty::NEVER {
                    self.label(end);
                }
            }
            ExprKind::For(f) => self.for_loop(f),
            ExprKind::Return(v) => {
                let ret = self.ret;
                if let Some(v) = v {
                    self.eval(v, ret);
                }
                self.jump(self.ret_label);
            }
            ExprKind::Break(label, v) => {
                let (target, dst) = {
                    let l = self.find_loop(*label);
                    (l.on_break, l.dst)
                };
                if let Some(v) = v {
                    self.eval(v, dst);
                }
                self.jump(target);
            }
            ExprKind::Continue(label) => {
                let target = self.find_loop(*label).on_continue;
                self.jump(target);
            }
            ExprKind::Unary(op, inner) => {
                let a = self.opd(inner);
                let Some(ty) = self.scalar(node.ty) else { return };
                let site = Some(Site::new(Reason::Overflow, e.pos));
                self.emit(match op {
                    UnOp::Neg => Inst::Bin { op: Op::Sub, ty, dst, a: ZERO, b: a, site },
                    _ if node.ty == Ty::BOOL => Inst::Bin { op: Op::Xor, ty, dst, a, b: Opd::Imm(1), site: None },
                    _ => Inst::Not { ty, dst, a },
                });
            }
            ExprKind::Binary(op, a, b) => self.binary(*op, a, b, node.ty, dst, e),
            ExprKind::Assign(place, value) => self.assign(place, value),
            ExprKind::AssignOp(op, place, value) => {
                let mut b = self.opd(value);
                let (t, u) = (self.ty(place), self.ty(value));
                let (Some(ty), Some(amount)) = (self.scalar(t), self.scalar(u)) else { return };
                if !is_simple(place) && self.is_place(value) {
                    b = self.snapshot(b, amount);
                }
                let dst = self.place(place).mem;
                self.arith(*op, ty, amount, dst, Opd::Mem(dst), b, e.pos);
            }
            ExprKind::AddrOf(m, inner) => {
                let place = self.borrowed_place(inner, *m);
                let t = self.ty(inner);
                self.store_ref(dst, place, t);
            }
            ExprKind::Cast(inner, _) => {
                let t = self.ty(inner);
                let src = self.opd(inner);
                if let (Some(from), Some(to)) = (self.scalar(t), self.scalar(node.ty)) {
                    self.emit(Inst::Mov { dst, src, from, to });
                }
            }
            ExprKind::Call(callee, args) => {
                let target = self.node(callee.id).target;
                match target {
                    Target::Int(v) => self.mov(dst, Opd::Imm(v), Scalar::PTR),
                    Target::Def(Def::Fn(id)) => self.call(id, None, args, dst),
                    _ => self.construct(target, args, node.ty, dst),
                }
            }
            ExprKind::MethodCall(recv, _, args) => self.method(node, recv, args, dst),
            ExprKind::Int(..) | ExprKind::Bool(_) | ExprKind::Char(_) | ExprKind::Byte(_) | ExprKind::Field(..)
            | ExprKind::Index(..) | ExprKind::RangeIndex(..) => unreachable!("handled above"),
        }
    }
    /// A tuple struct or variant, or a unit one if there are no arguments.
    fn construct(&mut self, target: Target, args: &[Expr], ty: Ty, dst: Mem) {
        let l = self.layout(ty);
        let v = self.write_tag(target, &l, dst);
        for (e, off) in args.iter().zip(l.offsets[v].iter()) {
            self.eval(e, dst.add(*off));
        }
    }
    /// Returns the variant index.
    fn write_tag(&mut self, target: Target, l: &Layout, dst: Mem) -> usize {
        match (target, l.tag) {
            (Target::Def(Def::Variant(_, v)), Some(tag)) => {
                self.mov(dst, Opd::Imm(l.discrs[v as usize]), tag);
                v as usize
            }
            _ => 0,
        }
    }
    fn struct_lit(&mut self, lit: &StructLit, node: Node, dst: Mem) {
        let l = self.layout(node.ty);
        let v = self.write_tag(node.target, &l, dst);
        let mut given = vec![false; l.offsets[v].len()];
        for f in &lit.fields {
            let Target::Field(i) = self.node(f.id).target else { unreachable!() };
            given[i as usize] = true;
            self.eval(&f.expr, dst.add(l.offsets[v][i as usize]));
        }
        if let Some(base) = &lit.base {
            let src = self.value_mem(base);
            for i in (0..given.len()).filter(|&i| !given[i]) {
                let t = field_ty(self.p, node.ty, 0, i as u32);
                self.copy(dst.add(l.offsets[0][i]), src.add(l.offsets[0][i]), t);
            }
        }
    }
    fn block(&mut self, b: &Block, dst: Mem) {
        for s in &b.stmts {
            match s {
                Stmt::Let { pat, init: None, .. } => self.declare(pat),
                Stmt::Let { pat, init: Some(init), .. } => {
                    let node = self.node(pat.id);
                    match (&pat.kind, node.target) {
                        (PatKind::Ident { sub: None, .. }, Target::Local(l)) if node.autoref.is_none() => {
                            let size = self.size(node.ty);
                            let slot = self.temp(size);
                            self.eval(init, slot);
                            self.slots[l as usize] = slot.off;
                        }
                        _ => {
                            let mem = self.value_mem(init);
                            self.bind_value(pat, mem);
                        }
                    }
                }
                Stmt::Expr { expr, .. } => {
                    let top = self.top;
                    self.discard(expr);
                    self.top = top;
                }
            }
        }
        if let Some(tail) = &b.tail {
            self.eval(tail, dst);
        }
    }
    fn binary(&mut self, op: BinOp, a: &Expr, b: &Expr, ty: Ty, dst: Mem, e: &Expr) {
        if matches!(op, BinOp::AndAnd | BinOp::OrOr) {
            let (no, end) = (self.new_label(), self.new_label());
            self.branch(e, no, false);
            self.mov(dst, Opd::Imm(1), Scalar::BOOL);
            self.jump(end);
            self.label(no);
            self.mov(dst, ZERO, Scalar::BOOL);
            return self.label(end);
        }
        let (x, y) = self.opd_pair(a, b);
        let (t, u) = (self.ty(a), self.ty(b));
        let (Some(t), Some(u)) = (self.scalar(t), self.scalar(u)) else { return };
        if op.is_cmp() {
            self.emit(Inst::Cmp { cc: cc(op), ty: t, dst, a: x, b: y });
        } else {
            debug_assert_eq!(self.scalar(ty), Some(t));
            self.arith(op, t, u, dst, x, y, e.pos);
        }
    }
    fn arith(&mut self, op: BinOp, ty: Scalar, amount: Scalar, dst: Mem, a: Opd, b: Opd, pos: u32) {
        if op.is_shift() {
            let site = Site::new(Reason::Shift, pos);
            return self.emit(Inst::Shift { left: op == BinOp::Shl, ty, dst, a, b, amount, site });
        }
        let site = match op {
            BinOp::Div | BinOp::Rem => Some(Site::new(Reason::DivZero, pos)),
            BinOp::Add | BinOp::Sub | BinOp::Mul => Some(Site::new(Reason::Overflow, pos)),
            _ => None,
        };
        self.emit(Inst::Bin { op: arith(op), ty, dst, a, b, site });
    }
    fn assign(&mut self, place: &Expr, value: &Expr) {
        let t = self.ty(place);
        if self.ty(value) == Ty::NEVER {
            return self.discard(value);
        }
        let scalar = self.scalar(t);
        let from_place = self.is_place(value) && !self.node(value.id).unsize;
        if let Some(s) = scalar {
            let mut v = self.opd(value);
            if from_place && !is_simple(place) {
                v = self.snapshot(v, s);
            }
            let dst = self.place(place).mem;
            return self.mov(dst, v, s);
        }
        let mut src = self.value_mem(value);
        if from_place && !is_simple(place) {
            let size = self.size(t);
            let tmp = self.temp(size);
            self.copy(tmp, src, t);
            src = tmp;
        }
        let dst = self.place(place).mem;
        self.copy(dst, src, t);
    }

    // ---- calls ----
    fn method(&mut self, node: Node, recv: &Expr, args: &[Expr], dst: Mem) {
        let builtin = match node.target {
            Target::Def(Def::Fn(id)) => return self.call(id, Some((recv, node)), args, dst),
            Target::Builtin(b) => b,
            _ => unreachable!(),
        };
        let (place, t) = self.base_place(recv, node.derefs);
        let ptr = Scalar::PTR;
        let (op, arg) = match builtin {
            Builtin::Len | Builtin::StrLen => return self.mov(dst, place.len, ptr),
            Builtin::AsBytes => return self.store_ref(dst, place, t),
            Builtin::IsNull => {
                return self.emit(Inst::Cmp { cc: Cc::Eq, ty: ptr, dst, a: Opd::Mem(place.mem), b: ZERO });
            }
            Builtin::WrappingNeg => {
                let ty = self.scalar(t).unwrap();
                let b = Opd::Mem(place.mem);
                return self.emit(Inst::Bin { op: Op::Sub, ty, dst, a: ZERO, b, site: None });
            }
            Builtin::WrappingAdd => (Op::Add, &args[0]),
            Builtin::WrappingSub => (Op::Sub, &args[0]),
            Builtin::WrappingMul => (Op::Mul, &args[0]),
            Builtin::PtrAdd => (Op::Add, &args[0]),
        };
        let ty = self.scalar(t).unwrap();
        let mut a = Opd::Mem(place.mem);
        if !is_simple(arg) {
            a = self.snapshot(a, ty);
        }
        let b = self.opd(arg);
        if builtin == Builtin::PtrAdd {
            let scale = self.size(self.p.types.pointee(t));
            self.emit(Inst::PtrAdd { dst, base: a, index: b, scale });
        } else {
            self.emit(Inst::Bin { op, ty, dst, a, b, site: None });
        }
    }
    /// The argument for a value at `mem`, copied if a later argument might change it.
    fn arg(&mut self, mem: Mem, t: Ty, copy: bool) -> Arg {
        if let Some(s) = self.scalar(t) {
            let o = Opd::Mem(mem);
            return Arg::Scalar(if copy { self.snapshot(o, s) } else { o }, s);
        }
        let size = self.size(t);
        let overread = size < 16 && size % 8 != 0 && mem.base != Base::Frame;
        if copy || overread {
            let tmp = self.temp(size);
            self.copy(tmp, mem, t);
            return Arg::Agg(tmp, size);
        }
        Arg::Agg(mem, size)
    }
    fn call(&mut self, id: u32, recv: Option<(&Expr, Node)>, args: &[Expr], dst: Mem) {
        let mut list: Vec<Arg> = Vec::with_capacity(args.len() + 1);
        // Arguments before this index are followed by one with side effects.
        let complex = args.iter().rposition(|e| !is_simple(e)).unwrap_or(0);
        if let Some((recv, node)) = recv {
            let copy = !args.iter().all(is_simple);
            if let Some(m) = node.autoref {
                let place = self.borrowed_place(recv, m);
                let (place, _) = self.autoderef(place, self.ty(recv), node.derefs);
                let mut ptr = self.addr(place.mem);
                if copy {
                    ptr = self.snapshot(ptr, Scalar::PTR);
                }
                list.push(Arg::Scalar(ptr, Scalar::PTR));
            } else {
                let (place, t) = self.base_place(recv, node.derefs);
                list.push(self.arg(place.mem, t, copy));
            }
        }
        for (i, e) in args.iter().enumerate() {
            let node = self.node(e.id);
            if let Some(v) = self.constant(e) {
                let s = self.scalar(node.ty).unwrap();
                list.push(Arg::Scalar(Opd::Imm(v), s));
                continue;
            }
            let mem = self.value_mem(e);
            list.push(if node.unsize {
                Arg::Agg(mem, 16)
            } else {
                self.arg(mem, node.ty, i < complex && self.is_place(e))
            });
        }
        let start = self.f.args.len() as u32;
        self.f.args.extend(list.into_iter().filter(|a| !matches!(a, Arg::Agg(_, 0))));
        let args = (start, self.f.args.len() as u32);

        let def = &self.p.fns[id as usize];
        let (ret, name, is_extern) = (def.ret, def.ast.name, def.ast.body.is_none());
        let callee = if is_extern { Callee::Extern(self.imports.add(name)) } else { Callee::Fn(id) };
        let size = self.size(ret);
        if matches!(size, 0 | 1 | 2 | 4 | 8 | 16) || size > 16 {
            self.emit(Inst::Call { callee, args, dst, size });
        } else {
            // Results are stored as whole registers, which must not clobber the neighbours of `dst`.
            let t = self.temp(size);
            self.emit(Inst::Call { callee, args, dst: t, size });
            self.copy(dst, t, ret);
        }
        if ret == Ty::NEVER {
            self.emit(Inst::Trap);
            self.dead = true;
        }
    }

    // ---- control flow ----
    /// Jumps to `no` if the condition fails; otherwise its bindings are initialised.
    fn cond(&mut self, c: &Cond, no: Label) {
        match c {
            Cond::Expr(e) => self.branch(e, no, false),
            Cond::Let(pat, e) => {
                let mem = self.value_mem(e);
                self.declare(pat);
                self.pattern(pat, mem, no);
            }
        }
    }
    /// Jumps to `target` if the boolean `e` equals `when`.
    fn branch(&mut self, e: &Expr, target: Label, when: bool) {
        match &e.kind {
            ExprKind::Unary(UnOp::Not, inner) => self.branch(inner, target, !when),
            ExprKind::Binary(op @ (BinOp::AndAnd | BinOp::OrOr), a, b) => {
                // `&&` is decided early by false, `||` by true.
                let early = *op == BinOp::OrOr;
                if early == when {
                    self.branch(a, target, when);
                    self.branch(b, target, when);
                } else {
                    let skip = self.new_label();
                    self.branch(a, skip, early);
                    self.branch(b, target, when);
                    self.label(skip);
                }
            }
            ExprKind::Binary(op, a, b) if op.is_cmp() => {
                let (x, y) = self.opd_pair(a, b);
                let t = self.ty(a);
                let Some(ty) = self.scalar(t) else { return };
                let cc = if when { cc(*op) } else { cc(*op).negate() };
                self.emit(Inst::BranchIf { cc, ty, a: x, b: y, target });
            }
            _ => match self.opd(e) {
                Opd::Imm(v) => {
                    if (v != 0) == when {
                        self.jump(target);
                    }
                }
                a => {
                    let cc = if when { Cc::Ne } else { Cc::Eq };
                    self.emit(Inst::BranchIf { cc, ty: Scalar::BOOL, a, b: ZERO, target });
                }
            },
        }
    }
    fn find_loop(&self, label: Option<Symbol>) -> &LoopInfo {
        self.loops.iter().rev().find(|l| label.is_none() || l.label == label).unwrap()
    }
    fn loop_body(&mut self, label: Option<Symbol>, on_break: Label, on_continue: Label, dst: Mem, body: &Expr) {
        self.loops.push(LoopInfo { label, on_break, on_continue, dst });
        self.eval(body, NOWHERE);
        self.loops.pop();
    }
    fn for_loop(&mut self, f: &For) {
        let t = self.ty(&f.start);
        let Some(ty) = self.scalar(t) else { return self.discard(&f.start) };
        let (counter, end) = (self.temp(8), self.temp(8));
        self.eval(&f.start, counter);
        self.eval(&f.end, end);
        let (top, next, done) = (self.new_label(), self.new_label(), self.new_label());
        let (a, b) = (Opd::Mem(counter), Opd::Mem(end));
        // An inclusive loop tests for the last iteration before incrementing, so `..=MAX` terminates.
        if f.inclusive {
            self.emit(Inst::BranchIf { cc: Cc::Gt, ty, a, b, target: done });
        }
        self.label(top);
        if !f.inclusive {
            self.emit(Inst::BranchIf { cc: Cc::Ge, ty, a, b, target: done });
        }
        self.declare(&f.pat);
        self.bind_declared(&f.pat, counter);
        self.loop_body(f.label, done, next, NOWHERE, &f.body);
        self.label(next);
        if f.inclusive {
            self.emit(Inst::BranchIf { cc: Cc::Eq, ty, a, b, target: done });
        }
        self.emit(Inst::Bin { op: Op::Add, ty, dst: counter, a, b: Opd::Imm(1), site: None });
        self.jump(top);
        self.label(done);
    }
    fn match_expr(&mut self, scrutinee: &Expr, arms: &[Arm], dst: Mem) {
        let mem = self.value_mem(scrutinee);
        let end = self.new_label();
        for arm in arms {
            let next = self.new_label();
            self.declare(&arm.pat);
            match &arm.guard {
                None => {
                    self.pattern(&arm.pat, mem, next);
                }
                Some(guard) => self.guarded(&arm.pat, guard, mem, next),
            }
            self.eval(&arm.body, dst);
            self.jump(end);
            self.label(next);
        }
        self.emit(Inst::Trap);
        self.label(end);
    }
    /// A failing guard makes matching continue with the next alternative of an or-pattern, so every
    /// combination of alternatives gets its own copy of the test.
    fn guarded(&mut self, pat: &Pat, guard: &Expr, mem: Mem, no: Label) {
        let mut ors = Vec::new();
        collect_ors(pat, &mut ors);
        let combinations = ors.iter().try_fold(1usize, |n, o| n.checked_mul(o.1)).unwrap_or(usize::MAX);
        if ors.is_empty() || combinations > 256 {
            self.pattern(pat, mem, no);
            return self.branch(guard, no, false);
        }
        let matched = self.new_label();
        for mut n in 0..combinations {
            self.or_picks.clear();
            for &(id, count) in ors.iter().rev() {
                self.or_picks.push((id, n % count));
                n /= count;
            }
            let next = self.new_label();
            self.pattern(pat, mem, next);
            let picks = std::mem::take(&mut self.or_picks);
            self.branch(guard, next, false);
            self.or_picks = picks;
            self.jump(matched);
            self.label(next);
        }
        self.or_picks.clear();
        self.jump(no);
        self.label(matched);
    }

    // ---- patterns ----
    fn set_slot(&mut self, id: NodeId, off: u32) {
        let Target::Local(l) = self.node(id).target else { unreachable!() };
        self.slots[l as usize] = off;
    }
    /// Allocates slots for the bindings of a pattern.
    fn declare(&mut self, pat: &Pat) {
        match &pat.kind {
            PatKind::Ident { sub, .. } => {
                if let Target::Local(l) = self.node(pat.id).target {
                    let size = self.size(self.body.locals[l as usize]);
                    self.slots[l as usize] = self.alloc(size);
                }
                if let Some(s) = sub {
                    self.declare(s);
                }
            }
            PatKind::TupleStruct { pats, .. } | PatKind::Tuple { pats, .. } => pats.iter().for_each(|p| self.declare(p)),
            PatKind::Struct { fields, .. } => fields.iter().for_each(|f| self.declare(&f.pat)),
            PatKind::Ref(p) => self.declare(p),
            PatKind::Or(alts) => self.declare(&alts[0]),
            _ => {}
        }
    }
    /// Binds an irrefutable pattern to a value in memory that is not used otherwise, or is a place.
    fn bind_value(&mut self, pat: &Pat, mem: Mem) {
        self.declare(pat);
        self.bind_declared(pat, mem);
    }
    fn bind_declared(&mut self, pat: &Pat, mem: Mem) {
        let (no, ok) = (self.new_label(), self.new_label());
        if self.pattern(pat, mem, no) {
            self.jump(ok);
            self.label(no);
            self.emit(Inst::Trap);
            self.label(ok);
        }
    }
    fn test(&mut self, cc: Cc, ty: Scalar, mem: Mem, v: i64, no: Label) {
        self.emit(Inst::BranchIf { cc, ty, a: Opd::Mem(mem), b: Opd::Imm(v), target: no });
    }
    /// Tests the value at `mem` and initialises bindings; jumps to `no` on mismatch. Returns whether it can fail.
    fn pattern(&mut self, pat: &Pat, mut mem: Mem, no: Label) -> bool {
        let node = self.node(pat.id);
        for _ in 0..node.derefs {
            mem = self.deref(mem).mem;
        }
        match &pat.kind {
            PatKind::Wild => false,
            PatKind::Int { .. } | PatKind::Bool(_) | PatKind::Char(_) | PatKind::Byte(_) => {
                let (v, s) = self.pat_value(pat);
                self.test(Cc::Ne, s, mem, v, no);
                true
            }
            PatKind::Range(lo, hi) => {
                let ((lo, s), (hi, _)) = (self.pat_value(lo), self.pat_value(hi));
                self.test(Cc::Lt, s, mem, lo, no);
                self.test(Cc::Gt, s, mem, hi, no);
                true
            }
            PatKind::Ident { sub, .. } => {
                let Target::Local(l) = node.target else { return self.path_pattern(pat, mem, no) };
                let dst = Mem::frame(self.slots[l as usize]);
                if node.autoref.is_some() {
                    self.store_ref(dst, Place { mem, len: ZERO }, node.ty);
                } else {
                    self.copy(dst, mem, node.ty);
                }
                sub.as_ref().is_some_and(|s| self.pattern(s, mem, no))
            }
            PatKind::Path(_) => self.path_pattern(pat, mem, no),
            PatKind::TupleStruct { pats, .. } | PatKind::Tuple { pats, .. } => {
                let (v, mut refutable) = self.test_variant(node, mem, no);
                let l = self.layout(node.ty);
                for (p, off) in pats.iter().zip(l.offsets[v].iter()) {
                    refutable |= self.pattern(p, mem.add(*off), no);
                }
                refutable
            }
            PatKind::Struct { fields, .. } => {
                let (v, mut refutable) = self.test_variant(node, mem, no);
                let l = self.layout(node.ty);
                for f in fields {
                    let Target::Field(i) = self.node(f.id).target else { unreachable!() };
                    refutable |= self.pattern(&f.pat, mem.add(l.offsets[v][i as usize]), no);
                }
                refutable
            }
            PatKind::Ref(inner) => {
                let mem = self.deref(mem).mem;
                self.pattern(inner, mem, no)
            }
            PatKind::Or(alts) => {
                if let Some(&(_, pick)) = self.or_picks.iter().find(|(id, _)| *id == pat.id) {
                    return self.pattern(&alts[pick], mem, no);
                }
                let ok = self.new_label();
                let (last, init) = alts.split_last().unwrap();
                for alt in init {
                    let next = self.new_label();
                    let refutable = self.pattern(alt, mem, next);
                    self.jump(ok);
                    self.label(next);
                    if !refutable {
                        self.dead = true;
                    }
                }
                let refutable = self.pattern(last, mem, no);
                self.label(ok);
                refutable
            }
        }
    }
    /// Tests the tag, if the pattern names a variant of an enum. Returns the variant.
    fn test_variant(&mut self, node: Node, mem: Mem, no: Label) -> (usize, bool) {
        let l = self.layout(node.ty);
        match (node.target, l.tag) {
            (Target::Def(Def::Variant(_, v)), Some(tag)) => {
                self.test(Cc::Ne, tag, mem, l.discrs[v as usize], no);
                (v as usize, l.discrs.len() > 1)
            }
            _ => (0, false),
        }
    }
    fn path_pattern(&mut self, pat: &Pat, mem: Mem, no: Label) -> bool {
        let node = self.node(pat.id);
        if let Target::Def(Def::Const(_) | Def::IntLimit(..)) = node.target {
            let (v, s) = self.pat_value(pat);
            self.test(Cc::Ne, s, mem, v, no);
            return true;
        }
        self.test_variant(node, mem, no).1
    }
    /// The value of a literal or constant pattern.
    fn pat_value(&mut self, pat: &Pat) -> (i64, Scalar) {
        let node = self.node(pat.id);
        let s = self.scalar(node.ty).unwrap();
        let v = match &pat.kind {
            PatKind::Int { neg, value, .. } => {
                let v = *value as i128;
                wrap(node.ty.as_int().unwrap(), if *neg { -v } else { v }) as i64
            }
            PatKind::Bool(b) => *b as i64,
            PatKind::Char(c) => *c as i64,
            PatKind::Byte(b) => *b as i64,
            _ => match node.target {
                Target::Def(def) => self.constant_def(def).unwrap(),
                _ => unreachable!(),
            },
        };
        (s.normalize(v), s)
    }
}

/// All or-patterns inside `pat`, with their number of alternatives.
fn collect_ors(pat: &Pat, out: &mut Vec<(NodeId, usize)>) {
    match &pat.kind {
        PatKind::Ident { sub: Some(p), .. } => collect_ors(p, out),
        PatKind::Ref(p) => collect_ors(p, out),
        PatKind::TupleStruct { pats, .. } | PatKind::Tuple { pats, .. } => pats.iter().for_each(|p| collect_ors(p, out)),
        PatKind::Struct { fields, .. } => fields.iter().for_each(|f| collect_ors(&f.pat, out)),
        PatKind::Or(alts) => {
            out.push((pat.id, alts.len()));
            alts.iter().for_each(|p| collect_ors(p, out));
        }
        _ => {}
    }
}
