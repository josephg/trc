//! Generic bodies of the library with their small callees in them (docs/design/inline.md). `inline.rs` works on
//! instances, so without this it takes the same `ptr::add` into the same `Iter::next` for each type again. Here that is
//! done once, on the body with its parameters; an image has the outcome behind the body itself. It is only for
//! `Inl::expand` to read: what the body pass notes for code generation (uses, ranges, hints) is not kept right in it.
//!  A callee is taken in if all of these are known without the types: which fn it is, that its code runs straight from
//! start to end, that it drops nothing, and how its arguments travel. That is a matter of the bodies alone, so the
//! outcome is the same whoever makes it, and when.
use crate::{
    finished::Finished,
    glob::*,
    inline::*,
    ir::*,
    lines::{note, Into},
    places::HERE,
};

/// How long a callee may be, and how deep in others.
const LONG: usize = 40;
const DEEP: usize = 8;
const FULL: usize = 2000;
/// How a value travels: in two registers or one, not at all, by address, or that depends on the types.
#[derive(Clone, Copy, PartialEq)]
enum Class {
    Fat,
    One(Ty),
    Unit,
    Mem,
    Open,
}
/// In place of a type, for the slot of a fn that is made flat with pointers that may be wide.
const FLAT_WIDE: Ty = Ty::of_bits(NONE - 1);
/// May `t` have no size, where the parameters in `rlx` may have none?
fn open_base(g: &G, rlx: Option<u64>, t: Ty) -> bool {
    let Some(mask) = rlx.filter(|_| mods(t) == 0) else {
        return false;
    };
    if t.is_param() {
        return t.param_number() < 64 && mask >> t.param_number() & 1 != 0;
    }
    if !t.is_prim() && g.tail(t) == OPEN_TAIL {
        return open_base(g, rlx, g.tail_type(t));
    }
    g.open_proj(t)
}
/// `rlx`: only in a body for arguments without a size, where pointers to these parameters, and to associated types that
/// may have none, are thin or fat.
fn class(g: &G, rlx: Option<u64>, t: Ty) -> Class {
    if mods(t) == 0 && !g.plain(t) || rlx.is_some() && mods(t) != 0 && open_base(g, rlx, g.deref(t).1) {
        return Class::Open;
    }
    let u = g.inner(t);
    if mods(u) != 0 {
        return if g.is_fat(u) { Class::Fat } else { Class::One(u) };
    }
    if g.layout(u).kind != 0 {
        Class::One(u)
    } else if g.is_unit(u) {
        Class::Unit
    } else {
        Class::Mem
    }
}
/// What is passed: a value, or where one is that has to be loaded, or a value whose class is not known.
#[derive(Clone, Copy)]
enum Arg {
    Val(Ref),
    At(Ref, u32, Ty),
    Open(Ref),
}
/// The body that is copied: its types, what its locals from `l0` on are here if something else, and the first of its
/// instructions in `map`.
struct From<'a> {
    k: &'a Kept,
    lt: &'a [Ty],
    subs: &'a [Ref],
    l0: u32,
    b0: u32,
    m0: usize,
    /// Loops around it.
    depth: u8,
    /// As in `Line::into`.
    into: u32,
    /// The token that its panics tell, or 0.
    place: u32,
    /// That, or else where they are, is not told in place of the caller, see `HERE`.
    here: bool,
    sret: Ref,
    gret: bool,
}
#[derive(Default)]
pub struct Flat {
    b: Body,
    map: Vec<Ref>,
    stack: Vec<CallableBits>,
    took: u32,
    track: bool,
    lib: u8,
    /// That of the body which all of it goes into.
    own: u8,
    /// See `class`.
    rlx: Option<u64>,
}

impl From<'_> {
    fn ty(&self, g: &G, t: Ty) -> Ty {
        if t == Ty::NONE {
            t
        } else {
            res(g, self.lt, t)
        }
    }
    fn r(&self, map: &[Ref], r: Ref) -> Ref {
        if r == NOREF {
            return r;
        }
        match rk(r) {
            TMP => map[self.m0 + ri(r)],
            LOC | ADDR => match self.subs.get(ri(r)) {
                Some(&s) if s != NOREF => s,
                _ => mk(rk(r), self.l0 + ri(r) as u32),
            },
            BIG => mk(BIG, self.b0 + ri(r) as u32),
            _ => r,
        }
    }
}
impl Flat {
    fn put(&mut self, op: Op, x: Mode, ty: Ty, a: u32, b: u32) -> Ref {
        self.b.insts.push(Inst { op: op.into(), uses: 1, x, ty, a, b });
        mk(TMP, self.b.insts.len() as u32 - 1)
    }
    fn copy(&mut self, ty: Ty, d: Ref, s: Ref) {
        let e = self.b.extra.len() as u32;
        self.b.extra.extend([d, 0, s, 0]);
        self.put(op::COPY, Mode::NONE, ty, e, 0);
    }
    /// A local that gets `v` here and never changes.
    fn fresh(&mut self, ty: Ty, v: Ref, depth: u8) -> Ref {
        let l = self.b.locals.len() as u32;
        self.put(op::SET, Mode::NONE, t::UNIT, l, v);
        self.b.locals.push(Local {
            ty,
            start: 0,
            end: 1,
            weight: 1,
            call_s: 0,
            call_e: 0,
            last_mod: self.b.insts.len() as u32,
            loopid: 0,
            depth,
            flags: 0,
            starts: Starts::UNASKED,
            gap: [0],
        });
        mk(LOC, l)
    }
    /// `v` as it is now: a local in memory may change through its address.
    fn now(&mut self, g: &G, v: Ref, depth: u8) -> Option<Ref> {
        if v == NOREF || rk(v) != LOC {
            return Some(v);
        }
        let l = ri(v);
        if self.b.locals[l].flags & (MEM | PAIR) == 0 && (l == 0 || self.b.locals[l - 1].flags & PAIR == 0) {
            return Some(v);
        }
        let t = self.b.locals[l].ty;
        let t = if t == Ty::NONE { t::USIZE } else { t };
        if class(g, self.rlx, t) == Class::Open {
            return None;
        }
        Some(self.fresh(
            if mods(t) == 0 && g.layout(t).kind == 0 {
                t::USIZE
            } else {
                t
            },
            v,
            depth,
        ))
    }

    /// Copies a body. Gives the result of a callee, whose `RET` is its last instruction; `None`: it cannot be taken in
    /// after all.
    fn body(&mut self, inl: &mut Inl, f: &From) -> Option<(Ref, Ref)> {
        let (g, k) = (inl.g, f.k);
        let top = self.stack.len() == 1;
        self.map.resize(f.m0 + k.insts.len(), NOREF);
        let mut pos = Vec::with_capacity(k.insts.len() + 1);
        let (mut li, mut open, mut ac, mut skip, mut unread) = (1, vec![], 0, usize::MAX, false);
        let mut result = (NOREF, NOREF);
        let mut nl = 0;
        for (n, i) in k.insts.iter().enumerate() {
            pos.push(self.b.insts.len() as u32);
            if top {
                while open.last().is_some_and(|e| n as u32 >= *e) {
                    open.pop();
                }
                while li < k.loops.len() && k.loops[li].start as usize <= n {
                    if k.loops[li].end as usize > n {
                        open.push(k.loops[li].end);
                    }
                    li += 1;
                }
            }
            if n == skip {
                continue;
            }
            while nl < k.notes.lines.len() && k.notes.lines[nl].i as usize <= n {
                note(&mut self.b.notes.lines, self.b.insts.len(), k.notes.lines[nl].spot, f.into);
                nl += 1;
            }
            while ac < k.at.len() && (k.at[ac].i as usize) < n {
                ac += 1;
            }
            let told = k.at.get(ac).filter(|a| a.i as usize == n).map(|a| {
                let own = f.place == 0 || a.here();
                At {
                    tok: if own { a.tok } else { f.place },
                    kind: a.what() | if self.track && (a.here() || f.here) { HERE } else { 0 },
                    ..*a
                }
            });
            let depth = f.depth + open.len() as u8;
            let mut j = *i;
            j.ty = f.ty(g, i.ty);
            match i.op() {
                op::NOP if i.note() != Note::DeadBranch => continue,
                op::DSET | op::INITP | op::MOVEP | op::VARP => continue,
                // Constants are looked for up to the next one of these: those of a callee are not meant.
                op::NOP => unread = true,
                op::LABEL | op::JMP | op::TRAP => unread = false,
                op::RET | op::RETG if !top => {
                    let (x, y) = (f.r(&self.map, i.a), f.r(&self.map, i.b));
                    if i.op() == op::RETG {
                        let c = class(g, self.rlx, j.ty);
                        if f.gret {
                            if c != Class::Unit {
                                if f.sret == NOREF {
                                    return None;
                                }
                                self.copy(j.ty, f.sret, x);
                            }
                            return Some(result);
                        }
                        result = match c {
                            Class::Unit => result,
                            // Without `GRET` one of unknown class is in memory whatever the types are.
                            Class::Mem | Class::Open => {
                                if f.sret == NOREF {
                                    return None;
                                }
                                self.copy(j.ty, f.sret, x);
                                result
                            }
                            Class::One(t) => (self.put(op::LOAD, Mode::NONE, t, x, 0), NOREF),
                            Class::Fat => (
                                self.put(op::LOAD, Mode::NONE, t::USIZE, x, 0),
                                self.put(op::LOAD, Mode::NONE, t::USIZE, x, g.pw),
                            ),
                        };
                    } else if f.gret {
                        if x == NOREF {
                            return Some(result);
                        }
                        if k.ret == Ty::NONE || f.sret == NOREF {
                            return None;
                        }
                        match class(g, self.rlx, f.ty(g, k.ret)) {
                            Class::One(t) => {
                                self.put(op::STORE, Mode::NONE, t, f.sret, x);
                            }
                            Class::Fat => {
                                self.put(op::STORE, Mode::NONE, t::USIZE, f.sret, x);
                                self.put(op::STORE, Mode::at_offset(g.pw), t::USIZE, f.sret, y);
                            }
                            _ => return None,
                        }
                    } else {
                        result = (x, y);
                    }
                    return Some(result);
                }
                op::CALL | op::CALLG => {
                    let x = i.b as usize;
                    let na = (k.extra[x] & NARGS) as usize;
                    let gc = (i.a & GENF != 0).then(|| {
                        let c = k.gcalls[(i.a & !GENF) as usize];
                        (c.0, f.ty(g, Ty::of_bits(c.1)))
                    });
                    if k.extra[x] & (CCALL | SIMDC) == 0 && !unread && self.b.insts.len() < FULL {
                        let (c, t) = gc.unwrap_or((FnId::at(i.a).into(), t::UNIT));
                        let two = n + 1 < k.insts.len() && k.insts[n + 1].op() == op::RET2;
                        let was = self.b.notes.lines.last().map(|l| (l.spot, l.into));
                        let r = self.call(inl, f, i, c, t, told, depth);
                        if let Some((spot, into)) = was {
                            note(&mut self.b.notes.lines, self.b.insts.len(), spot, into);
                        }
                        if let Some(r) = r {
                            self.map[f.m0 + n] = r.0;
                            if two {
                                self.map[f.m0 + n + 1] = r.1;
                                skip = n + 1;
                            }
                            continue;
                        }
                    }
                    let e = self.b.extra.len();
                    let len = 2 + if i.op() == op::CALLG { 2 * na } else { na };
                    self.b.extra.extend(&k.extra[x..x + len]);
                    // What a constant would call instead: these bodies are not for constants.
                    self.b.extra[e] &= !CHOICE;
                    if i.op() == op::CALLG {
                        for t in &mut self.b.extra[e + 2 + na..] {
                            *t = f.ty(g, Ty::of_bits(*t)).bits();
                        }
                    }
                    j.b = e as u32;
                    if let Some((c, t)) = gc {
                        let l = g.tuple_of(t);
                        j.a = GENF | self.b.gcalls.len() as u32;
                        self.b.gcalls.push((c, self.b.gargs.len() as u32, l.len() as u32));
                        self.b.gargs.extend(l);
                    }
                }
                op::COPY | op::FILL => {
                    let e = i.a as usize;
                    j.a = self.b.extra.len() as u32;
                    self.b.extra.extend(&k.extra[e..e + 4]);
                    if i.op() == op::FILL {
                        let n = self.b.extra.last_mut().unwrap();
                        if let Some(t) = Len::of_bits(*n).ty() {
                            *n = Len::of_ty(f.ty(g, t)).bits();
                        }
                    }
                }
                op::ACAS => {
                    let e = i.b as usize;
                    j.b = self.b.extra.len() as u32;
                    self.b.extra.extend(&k.extra[e..e + 2]);
                }
                o if o.has_type_in_b() => j.b = f.ty(g, Ty::of_bits(i.b)).bits(),
                op::FCONST => (j.a, j.b) = (f.r(&self.map, i.a), f.r(&self.map, i.b)),
                _ => {}
            }
            let (map, extra) = (&self.map, &mut self.b.extra);
            j.each_ref(extra, |r| *r = f.r(map, *r));
            if i.op() == op::SET {
                j.a = f.l0 + i.a;
            }
            self.b.insts.push(j);
            let p = self.b.insts.len() as u32 - 1;
            self.map[f.m0 + n] = mk(TMP, p);
            if let Some(a) = told {
                self.b.at.push(At { i: p, ..a });
            }
        }
        pos.push(self.b.insts.len() as u32);
        for (l, x) in k.locals.iter().enumerate() {
            if x.last_mod != 0 {
                self.b.locals[f.l0 as usize + l].last_mod = pos[(x.last_mod as usize).min(k.insts.len())].max(1);
            }
        }
        if top {
            for l in &k.loops[1..] {
                let at = |p: u32| pos[(p as usize).min(k.insts.len())];
                self.b
                    .loops
                    .push(LoopRange { start: at(l.start), end: at(l.end), calls: l.calls });
            }
        }
        Some(result)
    }

    /// The call `i` of fn `c`: its result, if it is taken in.
    #[allow(clippy::too_many_arguments)]
    fn call(
        &mut self,
        inl: &mut Inl,
        f: &From,
        i: &Inst,
        c: CallableBits,
        t: Ty,
        told: Option<At>,
        depth: u8,
    ) -> Option<(Ref, Ref)> {
        let g = inl.g;
        if c < NBF.into()
            || c.is_closure()
            || self.stack.len() > DEEP
            || self.stack.contains(&c)
            || !c
                .as_fn()
                .is_some_and(|f| g.fns[f].of_trait().is_none() && g.in_lib(g.fns[f].module))
        {
            return None;
        }
        let (l, rlx) = (g.tuple_of(t), self.rlx);
        let may = |t: Ty| g.no_size(t) || open_base(g, rlx, t);
        let mut k = inl.first(c)?;
        // As `Inl::callee1` does it. The body for arguments without a size is right for others, too.
        let wide = l.iter().any(|t| may(*t)) || k.open.iter().any(|t| may(g.subst(*t, l)));
        if wide {
            k = inl.with(|g, fx| crate::instances::wide_ir(g, c.expect_fn(), false, fx))?;
            if !k.open.is_empty() {
                return None;
            }
        }
        // Who looks at it depends on what it depends on.
        self.lib |= k.lib & (crate::pre::DEPENDS | crate::pre::ASKS);
        if k.insts.len() > LONG
            || k.labels.len() > 1
            || k.loops.len() > 1
            || k.ndrops != 0
            || k.deadb
            || k.late
            || k.stops
            || k.cabi
            || k.stop != 0
            || !(k.nodes.is_empty() && k.hops.is_empty())
        {
            return None;
        }
        if !k.insts.last().is_some_and(|i| matches!(i.op(), op::RET | op::RETG))
            || k.insts
                .iter()
                .filter(|i| matches!(i.op(), op::RET | op::RETG | op::TRAP))
                .count()
                != 1
        {
            return None;
        }
        // Whether a fn checks for overflow goes with it, and `expand` goes by the body that all of this ends up in, not
        // by the caller here.
        if (k.lib ^ self.own) & crate::pre::NOCHK != 0
            && k.insts
                .iter()
                .any(|i| i.op().wraps() != i.op() || matches!(i.op(), op::SHL | op::SHR))
        {
            return None;
        }
        if !k.at.is_empty() && k.track && told.is_none() {
            return None;
        }
        let b = &self.b;
        let was = (
            b.insts.len(),
            b.extra.len(),
            b.locals.len(),
            b.bigs.len(),
            b.gcalls.len(),
            b.gargs.len(),
            b.at.len(),
            self.map.len(),
            b.notes.lines.len(),
            b.notes.into.len(),
        );
        // It ends in the line where it began.
        let into = if g.lines && !g.unseen_fn(c, t) {
            let x = self.b.notes.lines.last().copied().unwrap_or_default();
            self.b.notes.into.push(Into { up: x.into, spot: x.spot, f: c.bits(), ty: t });
            let n = self.b.notes.into.len() as u32;
            note(&mut self.b.notes.lines, self.b.insts.len(), x.spot, n);
            n
        } else {
            self.b.notes.lines.last().map_or(0, |x| x.into)
        };
        self.stack.push(c);
        let r = self.enter(inl, f, i, k, l, told, (depth, into));
        self.stack.pop();
        self.map.truncate(was.7);
        if r.is_none() {
            let b = &mut self.b;
            b.insts.truncate(was.0);
            b.extra.truncate(was.1);
            b.locals.truncate(was.2);
            b.bigs.truncate(was.3);
            b.gcalls.truncate(was.4);
            b.gargs.truncate(was.5);
            b.at.truncate(was.6);
            b.notes.lines.truncate(was.8);
            b.notes.into.truncate(was.9);
            return None;
        }
        self.took += 1;
        self.lib |= k.lib & crate::pre::OPT;
        // It takes pointers to these for thin.
        let mut thin = |t: Ty| {
            if mods(t) == 0
                && !t.is_prim()
                && !matches!(g.itself(t), Some(Tk::Param(_)))
                && (g.tail(t) == OPEN_TAIL || g.open_proj(t))
            {
                let o = self.b.open.get_mut();
                if !o.contains(&t) {
                    o.push(t);
                }
            }
        };
        if !wide {
            l.iter().for_each(|t| thin(*t));
            k.open.iter().for_each(|t| thin(g.subst(*t, l)));
        }
        r
    }
    #[allow(clippy::too_many_arguments)]
    fn enter(
        &mut self,
        inl: &mut Inl,
        f: &From,
        i: &Inst,
        k: &'static Kept,
        l: &[Ty],
        told: Option<At>,
        (depth, into): (u8, u32),
    ) -> Option<(Ref, Ref)> {
        let g = inl.g;
        let x = i.b as usize;
        let e = &f.k.extra[x..];
        let na = (e[0] & NARGS) as usize;
        let lt: Vec<Ty> = k.ltres.iter().map(|t| if t.is_local() { *t } else { g.subst(*t, l) }).collect();
        // What is passed, one per register, but where that depends on the types.
        let mut args = vec![];
        for j in 0..na {
            let r = f.r(&self.map, e[2 + j]);
            let r = self.now(g, r, depth)?;
            let t = if i.op() == op::CALLG { e[2 + na + j] } else { NONE };
            if t == NONE {
                args.push(Arg::Val(r));
                continue;
            }
            match class(g, self.rlx, f.ty(g, Ty::of_bits(t))) {
                Class::Fat => args.extend([Arg::At(r, 0, t::USIZE), Arg::At(r, g.pw, t::USIZE)]),
                Class::One(t) => args.push(Arg::At(r, 0, t)),
                Class::Unit => {}
                Class::Mem => args.push(Arg::Val(r)),
                Class::Open => args.push(Arg::Open(r)),
            }
        }
        let sret = {
            let r = f.r(&self.map, e[1]);
            self.now(g, r, depth)?
        };
        let l0 = self.b.locals.len() as u32;
        let b0 = self.b.bigs.len() as u32;
        for y in k.locals {
            let ty = if y.ty == Ty::NONE { y.ty } else { res(g, &lt, y.ty) };
            self.b.locals.push(Local { ty, depth: depth + y.depth, ..*y });
        }
        self.b.bigs.extend(k.bigs);
        let mut subs = vec![NOREF; k.locals.len()];
        let mut args = args.into_iter();
        // The parameter in local `l` gets `v`.
        let give = |s: &mut Self, subs: &mut Vec<Ref>, l: usize, v: Ref| {
            let y = &k.locals[l];
            // On wasm what is passed on as a constant would be taken for one of 32 bits.
            if y.flags & MEM == 0 && y.last_mod == 0 && !(g.pw == 4 && matches!(rk(v), IMM | BIG)) {
                subs[l] = v;
            } else {
                s.put(op::SET, Mode::NONE, t::UNIT, l0 + l as u32, v);
                if y.last_mod == 0 {
                    s.b.locals[l0 as usize + l].last_mod = s.b.insts.len() as u32;
                }
            }
        };
        // One whose result may be in registers has it for nothing if it is.
        if sret != NOREF {
            if k.sret != NOREF {
                give(self, &mut subs, ri(k.sret), sret);
            }
        } else if k.sret != NOREF
            && (k.ret == Ty::NONE
                || !matches!(class(g, self.rlx, res(g, &lt, k.ret)), Class::One(_) | Class::Fat | Class::Unit))
        {
            return None;
        }
        for &p in k.params {
            let l = (p & !PARAMT) as usize;
            let d = mk(ADDR, l0 + l as u32);
            let ty = self.b.locals[l0 as usize + l].ty;
            let mut one = |s: &mut Self| match args.next()? {
                Arg::Val(r) => Some(r),
                Arg::At(r, o, t) => Some(s.put(op::LOAD, Mode::NONE, t, r, o)),
                Arg::Open(_) => None,
            };
            match p >> 30 {
                PM_REG => {
                    let v = one(self)?;
                    give(self, &mut subs, l, v);
                }
                PM_PTR => match class(g, self.rlx, ty) {
                    Class::Fat => {
                        let v = one(self)?;
                        self.put(op::STORE, Mode::NONE, t::USIZE, d, v);
                        let v = one(self)?;
                        self.put(op::STORE, Mode::at_offset(g.pw), t::USIZE, d, v);
                    }
                    Class::One(t) => {
                        let v = one(self)?;
                        self.put(op::STORE, Mode::NONE, t, d, v);
                    }
                    Class::Unit => {}
                    Class::Mem => {
                        let v = one(self)?;
                        self.copy(ty, d, v);
                    }
                    Class::Open => {
                        let Some(Arg::Open(r)) = args.next() else { return None };
                        self.copy(ty, d, r);
                    }
                },
                _ => return None,
            }
        }
        if args.next().is_some() {
            return None;
        }
        // `told` has it already from who calls `f`.
        let (place, here) = if k.track {
            told.map_or((0, true), |a| (a.tok, a.here()))
        } else {
            (0, true)
        };
        let m0 = self.map.len();
        let r = self.body(
            inl,
            &From {
                k,
                lt: &lt,
                subs: &subs,
                l0,
                b0,
                m0,
                depth,
                into,
                place,
                here,
                sret,
                gret: e[0] & GRET != 0,
            },
        )?;
        // One that is given back: a variable of the caller may change before the result is used, and a constant has no
        // type.
        let ty = if k.ret == Ty::NONE { k.ret } else { res(g, &lt, k.ret) };
        let mut keep = |v: Ref| {
            if v == NOREF {
                v
            } else if rk(v) == LOC && (ri(v) as u32) < l0 {
                let t = self.b.locals[ri(v)].ty;
                self.fresh(t, v, depth)
            } else if g.pw == 4 && matches!(rk(v), IMM | BIG) {
                let t = if ty == Ty::NONE {
                    t::USIZE
                } else {
                    match class(g, self.rlx, ty) {
                        Class::One(t) => t,
                        _ => t::USIZE,
                    }
                };
                self.fresh(t, v, depth)
            } else {
                v
            }
        };
        Some((keep(r.0), keep(r.1)))
    }
}
impl Inl<'_> {
    /// Body `k` of fn or closure `f` with its small callees in it, if there are any. `wide`: it is the one for
    /// arguments without a size.
    pub fn flat(&mut self, f: CallableBits, k: &'static Kept, wide: bool) -> Option<&'static Kept> {
        let g = self.g;
        if !self.flats {
            return None;
        }
        if !g.fn_of(f.into()).is_some_and(|f| g.in_lib(g.fns[f].module)) {
            return None;
        }
        let slot = g.done[0].slot(f.into(), if wide { FLAT_WIDE } else { Ty::NONE });
        match slot.now() {
            Finished::NotYet => {
                let p = g.old_flat(f.into(), wide).unwrap_or_else(|| self.flatten(f.into(), k, wide));
                slot.put(p.map_or(Finished::Never, Finished::There));
                p
            }
            Finished::There(k) => Some(k),
            _ => None,
        }
    }
    #[inline(never)]
    fn flatten(&mut self, f: CallableBits, k: &'static Kept, wide: bool) -> Option<&'static Kept> {
        let g = self.g;
        if k.stops
            || k.stop != 0
            || k.cabi
            || k.late
            || !k.hops.is_empty()
            || !k.insts.iter().any(|i| matches!(i.op(), op::CALL | op::CALLG))
        {
            return None;
        }
        let mut s = self.flatter.take().unwrap_or_default();
        s.b.clear();
        s.map.clear();
        s.stack.clear();
        s.stack.push(f);
        (s.took, s.track, s.lib, s.own) = (0, k.track, k.lib, k.lib);
        s.rlx = wide.then(|| self.relaxed(f.expect_fn()));
        s.b.locals.extend(
            k.locals
                .iter()
                .map(|y| Local { ty: if y.ty == Ty::NONE { y.ty } else { res(g, k.ltres, y.ty) }, ..*y }),
        );
        s.b.bigs.extend(k.bigs);
        s.b.open.get_mut().extend(k.open);
        s.body(
            self,
            &From {
                k,
                lt: k.ltres,
                subs: &[],
                l0: 0,
                b0: 0,
                m0: 0,
                depth: 0,
                into: 0,
                place: 0,
                here: false,
                sret: NOREF,
                gret: false,
            },
        );
        let mut r = None;
        if s.took != 0 || s.lib != k.lib {
            let b = &mut s.b;
            b.labels.clear();
            b.labels.extend(k.labels);
            b.params.extend(k.params);
            b.nodes.extend(k.nodes.iter().map(|n| Node {
                ty: if n.ty == Ty::NONE {
                    Ty::NONE
                } else {
                    res(g, k.ltres, n.ty)
                },
                ..*n
            }));
            b.ltres.clear();
            (b.sret, b.ret, b.ncalls, b.ndrops, b.unsorted, b.deadb, b.track, b.def, b.lib) = (
                k.sret,
                if k.ret == Ty::NONE {
                    k.ret
                } else {
                    res(g, k.ltres, k.ret)
                },
                k.ncalls,
                k.ndrops,
                true,
                k.deadb,
                k.track,
                k.def,
                s.lib,
            );
            r = Some(b.keep(g));
        }
        self.flatter = Some(s);
        r
    }
}
