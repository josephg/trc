//! TRIAL: calls, texts, constants with an address, and closures of the new reader.
use super::slice::*;
use super::slice_names::Here;
use super::*;
use derust_run_world::body::code::{self as lc};
use derust_run_world::body::items as li;
use derust_run_world::body::token::{Literal, Symbol};
use derust_run_world::body::types::{Ty as Term, Tys, TysAt};
use derust_run_world::body::door::Door;

/// The type arguments that stand in a finished body.
fn written(code: &lc::Code, args: Tys) -> &[Term] {
    match args.at {
        TysAt::List(at) => &code.tys[at as usize..][..args.len as usize],
        TysAt::Term(_) => unreachable!("in a finished body they are in its list"),
    }
}

impl<'g> Fx<'g> {
    /// The fn that the world calls `id`, with its type arguments.
    fn s_fn(&mut self, o: &mut Of<'_, 'g>, id: li::FnId, args: Tys) -> Res<(FnId, Vec<Ty>)> {
        use super::slice_types::Items;
        let args = self.largs(o, written(o.code, args))?;
        Here { fx: self, clos: o.closures() }.func(id, args)
    }
    /// A `const` or `static`: its value, or its address.
    pub(super) fn s_item(&mut self, o: &mut Of<'_, 'g>, id: li::ConstId, args: Tys, ty: Ty) -> Res<E> {
        let e = self.s_item_place(o, id, args, ty, false)?;
        Ok(self.pre0::<false>(e))
    }
    /// The same; `lent`: for a reference, so a `const` where it lies, if it lies somewhere.
    fn s_item_place(&mut self, o: &mut Of<'_, 'g>, id: li::ConstId, args: Tys, ty: Ty, lent: bool) -> Res<E> {
        let args = self.largs(o, written(o.code, args))?;
        let is_static = o.w.const_(id).is_static;
        let c = Here { fx: self, clos: o.closures() }.const_row(id)?;
        if is_static {
            // Whether it stands within `unsafe` is the checker's business.
            let was = std::mem::replace(&mut self.uns, true);
            let e = self.const_place(c);
            self.uns = was;
            let v = self.addr_of0(e);
            return Ok(E::new(ty, v));
        }
        if lent && args.is_empty() {
            crate::ceval::need(self.g, c);
            let k = &self.g.consts[c];
            if k.number().is_none() {
                return Ok(E::new(ty, V::L(mk(OBJ, k.obj.peek()), 0)));
            }
        }
        Ok(if args.is_empty() {
            self.const_place(c)
        } else {
            let args = self.g.intern_tuple(&args);
            crate::ceval::need(self.g, c);
            self.const_for(c, args, ty)
        })
    }
    pub(super) fn s_call(&mut self, f: FnId, targs: &[Ty], l: &[E], ret: Ty) -> Res<E> {
        let g = self.g;
        let fun = &g.fns[f];
        let base = self.args.len();
        for e in l {
            self.push_val(*e);
        }
        if f == g.traits[CLONE].f0 {
            return Ok(self.clone_(base, ret, ND));
        }
        if fun.intr != 0 {
            let gv = self.ltl.len() as u32;
            self.ltl.extend(targs);
            return Ok(self.call_end(f, base, ND, gv, Ty::NONE));
        }
        if fun.cabi || fun.vari {
            return no("a C fn");
        }
        let target = if targs.is_empty() {
            f.bits()
        } else {
            let at = self.b.gargs.len() as u32;
            self.b.gargs.extend(targs);
            self.b.gcalls.push((f.into(), at, targs.len() as u32));
            GENF | (self.b.gcalls.len() as u32 - 1)
        };
        let e = self.emit_call(target, ret, base, ND, 0);
        if g.loud && (fun.track || fun.home.as_trait().is_some()) {
            let i = self.last_call;
            self.tell_at(i, if fun.track { pn::CALL } else { pn::MAY });
        }
        Ok(e)
    }
    /// A call of a closure or of something else that is `Fn`: `e` is what the trait's fn has for `self`.
    pub(super) fn s_call_value(&mut self, o: &mut Of<'_, 'g>, mut e: E, l: &[E], ret: Ty, by: Option<CallBy>) -> Res<E> {
        let g = self.g;
        let mut kind = by.unwrap_or(CallBy::Fn);
        let mut ty = e.ty();
        let mut way = CallBy::FnOnce;
        while mods(ty) != 0 {
            let (k, to) = g.deref(ty);
            way = if k == MUTREF && way != CallBy::Fn { CallBy::FnMut } else { CallBy::Fn };
            let v = match self.pre0::<false>(e).v() {
                V::S(p) => V::L(p, 0),
                V::F(p, n) => V::F(p, n),
                _ => return no("what is called"),
            };
            e = E::new(to, v);
            ty = to;
        }
        if by == Some(CallBy::FnOnce) && way != CallBy::FnOnce {
            kind = way;
        }
        match g.itself(ty) {
            Some(Tk::FnDef(f, a)) => {
                let a = g.tuple_of(a).to_vec();
                return self.s_call(f, &a, l, ret);
            }
            Some(Tk::FnPtr(..)) => {
                let base = self.args.len();
                let e = self.pre0::<false>(e);
                self.push_arg(e);
                return self.s_indirect(FPTR, vec![ty], base, l, ret);
            }
            Some(Tk::Closure(..) | Tk::Param(_)) => {}
            _ if self.is_param(ty) => {}
            _ => return no(format!("a call of {}", self.tn(ty))),
        }
        let once = kind == CallBy::FnOnce && self.nd(ty);
        let p = match e.v() {
            V::L(p, 0) | V::M(p, 0) => p,
            V::L(p, off) | V::M(p, off) => self.addr(p, off),
            V::Unit => self.imm(1),
            _ => return no("what is called is in no memory"),
        };
        let base = self.args.len();
        let t0 = self.pos();
        self.args.push((p, t0));
        let mut args = vec![ty];
        if self.is_param(ty) {
            let l: Vec<Ty> = l.iter().map(|e| e.ty()).collect();
            args.extend([if l.is_empty() { t::UNIT } else { g.intern_tuple(&l) }, kind.tag()]);
        } else if kind == CallBy::FnOnce {
            args.push(t::UNIT);
        }
        if once && self.d.by_table {
            self.owe_called(o, ty, p);
        }
        let r = self.s_indirect(FCALL, args, base, l, ret)?;
        if g.loud && self.is_param(ty) {
            let call = self.last_call;
            self.tell_method(call, ty, kind);
        }
        if once && !self.dead {
            self.owed_called(o);
            self.drop_at(ty, p, 0, NONE, Mode::OF_CALLEE);
        }
        Ok(r)
    }
    fn s_indirect(&mut self, f: FnId, args: Vec<Ty>, base: usize, l: &[E], ret: Ty) -> Res<E> {
        for e in l {
            self.push_val(*e);
        }
        let at = self.b.gargs.len() as u32;
        self.b.gargs.extend(&args);
        self.b.gcalls.push((f.into(), at, args.len() as u32));
        Ok(self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), ret, base, ND, 1))
    }
    pub(super) fn s_text(&mut self, w: &G, s: Symbol, ty: Ty) -> Res<E> {
        let (bytes, is_str) = match Door::symbols(w).literal(s) {
            Literal::Str(s) => (s.as_bytes().to_vec(), true),
            Literal::ByteStr(s) => (s.to_vec(), false),
            _ => return no("a text of another kind"),
        };
        let n = self.imm(bytes.len() as i64);
        let o = self.g.new_obj(crate::glob::Obj { cst: false, ..crate::glob::Obj::constant(bytes, 1) });
        Ok(E::new(ty, if is_str { V::F(mk(OBJ, o), n) } else { V::S(mk(OBJ, o)) }))
    }
    /// The bytes of a constant, and the addresses in it.
    fn s_bytes(&mut self, o: &mut Of<'_, 'g>, c: lc::ConstIx, out: &mut [u8], base: u32, rel: &mut Vec<(u32, u32, u32)>) -> Res<()> {
        let g = self.g;
        let (ty, what) = &o.code.consts[c.index()];
        let ty = self.lty(o, *ty)?;
        match what {
            lc::Const::Int(n) => {
                let k = out.len();
                out.copy_from_slice(&n.to_le_bytes()[..k]);
            }
            lc::Const::Float(s) => {
                let k = out.len();
                out.copy_from_slice(&float_bits(ty, Door::symbols(o.w).text(*s))?.to_le_bytes()[..k]);
            }
            lc::Const::Item(id, args) => {
                let e = self.s_item_place(o, *id, *args, ty, true)?;
                match e.v() {
                    V::Unit => {}
                    V::S(r) if self.b.cval(r).is_some() => {
                        let k = out.len();
                        out.copy_from_slice(&self.b.cval(r).unwrap().to_le_bytes()[..k]);
                    }
                    V::M(p, off) | V::L(p, off) if rk(p) == OBJ => {
                        let x = g.ob(ri(p));
                        let end = off + out.len() as u32;
                        out.copy_from_slice(&x.bytes[off as usize..end as usize]);
                        rel.extend(x.relocs.iter().filter(|r| (off..end).contains(&r.0)).map(|r| (r.0 - off + base, r.1, r.2)));
                    }
                    V::S(p) if rk(p) == OBJ => rel.push((base, ri(p) as u32, 0)),
                    V::F(p, n) if rk(p) == OBJ && self.b.cval(n).is_some() => {
                        rel.push((base, ri(p) as u32, 0));
                        out[8..].copy_from_slice(&self.b.cval(n).unwrap().to_le_bytes());
                    }
                    _ => return no("reference to a const that is not known yet"),
                }
            }
            lc::Const::Empty => {}
            lc::Const::Tree { variant, parts } => {
                g.layout(ty);
                if let Some(a) = g.adt(ty).filter(|a| a.is_enum()) {
                    if let Some((at, kind, value, high)) = g.says(ty, a.variants.nth(*variant)) {
                        let (at, size) = (at as usize, 1 << (kind & 3));
                        out[at..at + size].copy_from_slice(&value.to_le_bytes()[..size]);
                        if let Some(high) = high {
                            out[at + 8..at + 16].copy_from_slice(&high.to_le_bytes());
                        }
                    }
                }
                for (n, c) in parts.iter().enumerate() {
                    let (fld, of) = match g.itself(ty) {
                        Some(Tk::Array(of, _)) => (n as u32, of),
                        _ => self.s_field(ty, *variant, n as u32)?,
                    };
                    let (at, size) = (g.field_off(ty, fld) as usize, g.layout(of).size as usize);
                    self.s_bytes(o, *c, &mut out[at..at + size], base + at as u32, rel)?;
                }
            }
            lc::Const::Str(s) => {
                let (p, n) = match self.s_text(o.w, *s, ty)?.v() {
                    V::F(p, n) => (p, n),
                    V::S(p) => {
                        rel.push((base, ri(p) as u32, 0));
                        return Ok(());
                    }
                    _ => return no("text"),
                };
                rel.push((base, ri(p) as u32, 0));
                let n = self.b.cval(n).unwrap();
                out[8..].copy_from_slice(&n.to_le_bytes());
            }
            lc::Const::Ref(c) => {
                let V::S(p) = self.s_lent_constant(o, ty, *c)?.v() else { return no("reference to a constant") };
                rel.push((base, ri(p) as u32, 0));
            }
            lc::Const::Repeat(c) => {
                let Some(Tk::Array(of, _)) = g.itself(ty) else { return no("repeat") };
                let size = g.layout(of).size as usize;
                for at in (0..out.len()).step_by(size.max(1)) {
                    self.s_bytes(o, *c, &mut out[at..at + size], base + at as u32, rel)?;
                }
            }
            lc::Const::Field { of, field } => {
                let whole = self.lty(o, o.code.consts[of.index()].0)?;
                let (mut b, mut inner) = (vec![0; g.layout(whole).size as usize], vec![]);
                self.s_bytes(o, *of, &mut b, 0, &mut inner)?;
                let field = if let Some(Tk::Array(..)) = g.itself(whole) { *field } else { self.s_field(whole, 0, *field)?.0 };
                let at = g.field_off(whole, field) as usize;
                out.copy_from_slice(&b[at..at + out.len()]);
                let within = |r: &&(u32, u32, u32)| (at..at + out.len()).contains(&(r.0 as usize));
                rel.extend(inner.iter().filter(within).map(|r| (r.0 - at as u32 + base, r.1, r.2)));
            }
            lc::Const::Un { not, of } => {
                let (of, v) = self.s_number(o, *of)?;
                let top = 1u128 << (8 * out.len() - 1);
                let v = match (*not, is_float(of)) {
                    (true, _) if of == t::BOOL => v ^ 1,
                    (true, _) => !v,
                    (_, true) => v ^ top,
                    _ => v.wrapping_neg(),
                };
                let k = out.len();
                out.copy_from_slice(&v.to_le_bytes()[..k]);
            }
            lc::Const::Bin { op, sides } => {
                let ((of, a), (_, b)) = (self.s_number(o, sides[0])?, self.s_number(o, sides[1])?);
                let op = operator(*op).wraps();
                let v = if is_float(of) {
                    if !matches!(of, t::F32 | t::F64) {
                        return no("a computed constant of f16 or f128");
                    }
                    fold(op, a as i64, b as i64, g.layout(of).kind).map(|v| v as u128)
                } else if matches!(op, op::SHL | op::SHR) {
                    wide::fold128(op, a, b & (8 * g.layout(of).size as u128 - 1), is_signed(of))
                } else {
                    wide::fold128(op, a, b, is_signed(of))
                };
                let k = out.len();
                out.copy_from_slice(&v.ok_or("a computed constant that panics")?.to_le_bytes()[..k]);
            }
            lc::Const::Cast(of) => {
                let (of, v) = self.s_number(o, *of)?;
                let v = if !is_float(of) && !is_float(ty) {
                    v
                } else if wide::is_wide(of) || wide::is_wide(ty) || is_soft(of) || is_soft(ty) {
                    return no("a computed cast of an odd type");
                } else {
                    fcast(v as i64, g.layout(of).kind, g.layout(ty).kind) as u128
                };
                let k = out.len();
                out.copy_from_slice(&v.to_le_bytes()[..k]);
            }
            lc::Const::Coerce { .. } => return no("a constant that is coerced"),
            lc::Const::Call { .. } => return no("a constant that a fn gives"),
            lc::Const::Param(_) | lc::Const::Format => return no("reference to a constant that an instance tells"),
        }
        Ok(())
    }
    /// The type of a constant that is a number, and its bits, continued to 128 as the type says.
    fn s_number(&mut self, o: &mut Of<'_, 'g>, c: lc::ConstIx) -> Res<(Ty, u128)> {
        let ty = self.lty(o, o.code.consts[c.index()].0)?;
        if self.cls(ty) != Cls::Scalar && !self.wide(ty) || mods(ty) != 0 {
            return no("a computed constant that is no number");
        }
        let mut b = vec![0; self.g.layout(ty).size as usize];
        self.s_bytes(o, c, &mut b, 0, &mut vec![])?;
        let less = is_signed(ty) && b.last().is_some_and(|b| *b > 127);
        b.resize(16, if less { 255 } else { 0 });
        Ok((ty, u128::from_le_bytes(b.try_into().expect("16 bytes"))))
    }
    pub(super) fn s_lent_constant(&mut self, o: &mut Of<'_, 'g>, ty: Ty, c: lc::ConstIx) -> Res<E> {
        let g = self.g;
        if let lc::Const::Item(id, args) = o.code.consts[c.index()].1 {
            let of = self.lty(o, o.code.consts[c.index()].0)?;
            let e = self.s_item_place(o, id, args, of, true)?;
            if let V::M(p, off) | V::L(p, off) = e.v() {
                return Ok(E::new(ty, V::S(self.addr(p, off))));
            }
        }
        let of = self.lty(o, o.code.consts[c.index()].0)?;
        if !self.conc(of) {
            return no("reference to a constant of open type");
        }
        let l = g.layout(of);
        let mut b = vec![0; l.size as usize];
        let mut relocs = vec![];
        self.s_bytes(o, c, &mut b, 0, &mut relocs)?;
        relocs.sort();
        let i = g.new_obj(crate::glob::Obj { cst: false, relocs, ..crate::glob::Obj::constant(b, 1 << l.lg) });
        Ok(E::new(ty, V::S(mk(OBJ, i))))
    }
    /// `Op::Format`: a text with references to its arguments.
    pub(super) fn s_format(&mut self, o: &mut Of<'_, 'g>, x: lc::Inst) -> Res<E> {
        let g = self.g;
        let Literal::Str(text) = Door::symbols(o.w).literal(Symbol(x.b)) else { return no("a text that is none") };
        let mut l = vec![];
        for n in 0..x.n as usize {
            let e = self.s_operand(o, o.code.lists[x.a as usize + n])?;
            let to = g.deref(e.ty()).1;
            l.push(match self.pre0::<false>(e).v() {
                V::S(r) => (to, r),
                // An argument without a size: a reference to it is given, as it can be shown as well.
                _ => {
                    let d = self.memlocal(e.ty());
                    self.put(d, e);
                    (e.ty(), d.p)
                }
            });
        }
        self.s_arguments(text, &l, false).ok_or("a name in a text".into())
    }
    /// `Op::Call`.
    pub(super) fn s_called(&mut self, o: &mut Of<'_, 'g>, x: lc::Inst) -> Res<E> {
        let ret = self.lty(o, x.ty)?;
        let mut l = vec![];
        for n in 0..x.n as usize {
            let a = o.code.lists[x.a as usize + n];
            l.push(self.s_operand(o, a)?);
        }
        match o.code.callees[x.b as usize] {
            lc::Callee::Fn { id, args, .. } => {
                let (f, args) = self.s_fn(o, id, args)?;
                self.s_call(f, &args, &l, ret)
            }
            lc::Callee::Value => self.s_call_value(o, l[0], &l[1..], ret, None),
            lc::Callee::Closure { of, .. } => {
                let by = match Door::symbols(o.w).text(o.w.func(of).name) {
                    "call" => CallBy::Fn,
                    "call_mut" => CallBy::FnMut,
                    _ => CallBy::FnOnce,
                };
                self.s_call_value(o, l[0], &l[1..], ret, Some(by))
            }
        }
    }

    // ------------------------------------------------------------ closures
    /// Gives each closure of a body its number and its captures' types, before anything is written.
    pub(super) fn s_closures(&mut self, w: &'g G, code: &lc::Code, body: &li::Body) -> Res<Vec<Clos>> {
        let g = self.g;
        let mut l: Vec<Clos> = vec![Clos { id: CloId::at(0), ty: t::UNIT, caps: vec![] }];
        if code.fns.len() == 1 {
            return Ok(l);
        }
        let np = self.cur.map_or(0, |f| g.fns[f].np as u32);
        let of = g.intern_tuple(&(0..np).map(Ty::param).collect::<Vec<_>>());
        let of = if np == 0 { t::UNIT } else { of };
        for _ in 1..code.fns.len() {
            let id = g.new_clo(crate::glob::Clo {
                tok: g.srcpos(self.p),
                konst: Told::new(false).peek(),
                st: Told::new(0),
                inner: Told::new(List::EMPTY),
                at: Told::new(0),
                caps: Told::new(List::EMPTY),
                real: Told::new(List::EMPTY),
                kind: Told::new(CloKind::Unread),
                params: Told::new(t::UNIT),
                ret: Told::new(t::UNIT),
                kept: ToldRef::new(None),
                within: Told::new(CloInBits::OTHER),
                up: Told::new(None),
                asy: false,
                sibling: Told::new(0),
                lends: Told::new(false),
                lent: Told::new(None),
            });
            l.push(Clos { id, ty: g.intern(Tk::Closure(id, of)), caps: vec![] });
        }
        for (n, f) in code.fns.iter().enumerate() {
            for i in f.insts.iter().filter(|i| i.op == lc::Op::Closure) {
                if n != 0 {
                    g.clos[l[i.a as usize].id].up.set(Some(l[n].id));
                }
            }
        }
        for n in 1..code.fns.len() {
            let mut o = Of::new(w, code, body, n as u32, l.clone());
            let f = &code.fns[n];
            let (mut caps, mut real) = (vec![], vec![]);
            for c in &f.captures {
                let ty = self.type_at(&mut o, c.place)?;
                let m = match c.by {
                    lc::By::Ref => REF,
                    lc::By::Mut => MUTREF,
                    lc::By::Move => {
                        caps.push(ty);
                        real.push(ty);
                        continue;
                    }
                };
                // As today: what is captured by reference is `&()` for the layout.
                caps.push(self.ptr_to(ty, m));
                real.push(self.ptr_to(ty, m));
            }
            let mut sig = f.signature.iter().map(|t| self.lty(&mut o, *t)).collect::<Res<Vec<_>>>()?;
            let ret = sig.pop().ok_or("a closure without a signature")?;
            l[n].caps = caps.clone();
            let params = if sig.is_empty() { t::UNIT } else { g.intern_tuple(&sig) };
            let tok = self.p;
            self.pclos.push(clo::PClo {
                id: l[n].id,
                kind: match f.kind {
                    Some(lc::ClosureKind::Fn) => CloKind::Fn,
                    Some(lc::ClosureKind::FnMut) => CloKind::FnMut,
                    _ => CloKind::FnOnce,
                },
                params,
                ret,
                caps,
                real,
                tok,
                at: vec![],
                lends: clo::Lends::No,
                body: Body::default(),
                why: [(NONE, 0); 2],
                once: false,
            });
        }
        Ok(l)
    }
    /// Writes the body of closure `n`, with the state of the fn around it put aside.
    pub(super) fn s_closure(&mut self, w: &'g G, code: &lc::Code, body: &li::Body, n: usize, clos: &[Clos]) -> Res<()> {
        use std::mem::{replace, take};
        let mut inner = self.pool.pop().unwrap_or_default();
        inner.clear();
        inner.lib = self.b.lib;
        let outer = replace(&mut self.b, inner);
        let was = (self.ret, self.rdst, self.gret, take(&mut self.loopstack));
        let c = &self.pclos[n - 1];
        let (params, ret, some) = (c.params, c.ret, !c.caps.is_empty());
        let ptys: Vec<Ty> = if params == t::UNIT { vec![] } else { self.g.tuple_of(params).to_vec() };
        self.fresh_state();
        let env = self.newlocal(t::USIZE, 0);
        (self.rdst, self.gret, self.ret) = (ND, NOREF, ret);
        self.b.ret = ret;
        let pls = self.params(&ptys, ret, false);
        if some {
            self.b.params.insert(0, env);
        }
        let mut o = Of::new(w, code, body, n as u32, clos.to_vec());
        o.env = some.then_some((mk(LOC, env), clos[n].ty));
        let r = self.slice1(&mut o, &ptys, &pls);
        if std::env::var_os("SLICE_DUMP").is_some() {
            eprintln!("CLOSURE {n} {}", clos[n].caps.iter().map(|c| self.tn(*c)).collect::<Vec<_>>().join(", "));
            dump(self);
        }
        self.pls = pls;
        self.pclos[n - 1].body = replace(&mut self.b, outer);
        (self.ret, self.rdst, self.gret, self.loopstack) = was;
        self.fresh_state();
        r
    }
    fn fresh_state(&mut self) {
        (self.block_start, self.last_call, self.last_side, self.dead, self.div, self.ghost) = (0, 0, 0, false, false, false);
        (self.d.table_top, self.d.by_table) = (NONE, self.unw);
        self.d.table_keep.clear();
    }
    /// `Op::Closure`: takes the captures.
    pub(super) fn s_make_closure(&mut self, o: &mut Of<'_, 'g>, x: lc::Inst) -> Res<E> {
        let f = o.made(x);
        let clo = o.clos[x.a as usize].ty;
        let d = self.memlocal(clo);
        for (k, c) in f.captures.iter().enumerate() {
            let e = self.place_of(o, c.place)?;
            let e = match c.by {
                lc::By::Move => {
                    let v = self.pre0::<false>(e);
                    let v = if let V::L(p, off) = v.v() { E::new(v.ty(), V::M(p, off)) } else { v };
                    if self.nd(e.ty()) {
                        self.tell_flags(o, c.place, false)?;
                    }
                    v
                }
                by => {
                    let t = self.ptr_to(e.ty(), if by == lc::By::Mut { MUTREF } else { REF });
                    E::new(t, if let V::F(..) = e.v() { e.v() } else { self.addr_of0(e) })
                }
            };
            if self.cls(e.ty()) != Cls::Unit {
                let p = self.e1(op::FIELD, clo, d.p, k as u32);
                self.put(Dst { p, off: 0 }, e);
            }
        }
        Ok(E::new(clo, V::M(d.p, 0)))
    }
}
