//! Constant evaluation: consts and statics go through the ordinary body pass; whatever does not
//! fold on the way is run by this small IR interpreter.
use crate::{fx::*, glob::*, ir::*, lex::*};
use std::{cell::RefCell, sync::atomic::Ordering::*};

// Boxed: they are large, and move for each constant.
thread_local! { static POOL: RefCell<Vec<Box<Fx<'static>>>> = const { RefCell::new(Vec::new()) }; }

/// An evaluator; not one that belongs to an earlier compilation.
fn evaluator(g: &'static G) -> Box<Fx<'static>> { POOL.with(|p| p.borrow_mut().pop()).filter(|f| std::ptr::eq(f.g, g)).unwrap_or_else(|| Box::new(Fx::new(g))) }

#[derive(Clone, Copy, Default)]
struct Cv { v: i64, obj: u32 } // obj: 0 none, else local object + 1; objects >= GLOB are global
const GLOB: u32 = 1 << 30;
#[derive(Default)]
struct Mem { bytes: Vec<u8>, relocs: Vec<(u32, Cv)>, align: u32, id: u32 }

thread_local! { static HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
struct Held<'g>(#[allow(dead_code)] std::sync::MutexGuard<'g, ()>);
impl Drop for Held<'_> { fn drop(&mut self) { HELD.set(false); } }
/// One thread at a time evaluates constants; what it evaluates may need others.
fn hold(g: &G) -> Option<Held<'_>> { if HELD.get() { return None; } let l = g.klock.lock().unwrap_or_else(|e| e.into_inner()); HELD.set(true); Some(Held(l)) }
fn state(g: &G, c: usize) -> &std::sync::atomic::AtomicU8 { unsafe { std::sync::atomic::AtomicU8::from_ptr(&raw mut (*g.consts.raw().add(c)).state) } }
/// Makes sure that const `c` has its value or, with parameters, its IR. Any thread may ask, at any time: those of other crates wait until then.
#[inline]
pub fn need(g: &G, c: usize) { if state(g, c).load(Acquire) != 2 { make(g, c); } }
#[cold]
fn make(g: &G, c: usize) { outer(g, || crate::image::within(g, g.consts[c].module, || if g.consts[c].np == 0 { eval(g, c); } else { build(g, c); })) }
/// Evaluates something under the lock, and the statics whose addresses it took when nothing is being evaluated any more: they may read what it was.
fn outer<R>(g: &G, f: impl FnOnce() -> R) -> R {
    let held = hold(g);
    let r = f();
    // Before that is known, types are being laid out that they may need. `all` comes later.
    if held.is_some() && *g.ready == 3 { settle(g); }
    r
}
/// Gives a value to all statics that were only declared so far.
fn settle(g: &G) {
    loop { let l = std::mem::take(&mut *g.declared.lock().unwrap()); if l.is_empty() { return; } for c in l { need(g, c as usize); } }
}
/// The values, or IR, of all constants of the crate. Serial.
pub fn all(g: &G) {
    let _held = hold(g);
    for c in g.base.consts as usize..g.consts.len() { if g.consts[c].np == 0 { eval(g, c); } else { build(g, c); } }
    settle(g);
}
/// Reads an initialiser, a second time if a local changed while an operand still referred to it, see `Fx::func`.
fn twice<R>(fx: &mut Fx, mut f: impl FnMut(&mut Fx) -> R) -> R {
    let r = f(fx);
    if !fx.need_safe { return r; }
    fx.safe = true; let r = f(fx); fx.safe = false;
    r
}
pub fn eval(g: &G, c: usize) {
    let kc = g.consts.at(c);
    if kc.state == 1 { fail(kc.tok, format!("cycle while evaluating constant `{}`", g.name(kc.name))); }
    if kc.state == 2 { return; }
    kc.state = 1;
    let g: &'static G = unsafe { &*(g as *const G) };
    let mut fx = evaluator(g);
    let v = twice(&mut fx, |fx| {
        kc.ty = head(g, fx, kc);
        if kc.import != 0 { return None; }
        if kc.kind != 0 { reserve(g, c); }
        if g.tok(fx.p) != k::EQ { fail(fx.p, "expected `=`"); }
        fx.p += 1;
        fx.cmode = true;
        fx.const_init(kc.ty)
    });
    let ty = kc.ty;
    if kc.import != 0 {
        if g.tok(fx.p) == k::EQ { fail(kc.tok - 1, "incorrect `static` inside `extern` block: it cannot have a body"); }
        if mods(ty) == 0 && (ty == t::STR || matches!(g.tys[ty as usize], Tk::Slice(_))) { fail(kc.tok + 1, "the size for values of the type of this static cannot be known at compilation time"); }
        kc.obj = g.obj(Obj { bytes: vec![], relocs: vec![], align: g.pw, cst: false, own: c as u32, var: true });
        g.cells.lock().unwrap().push((kc.obj, c as u32));
    }
    if g.tok(fx.p) != k::SEMI { fail(fx.p, "expected `;`"); }
    fx.finish();
    if kc.import != 0 { state(g, c).store(2, Release); POOL.with(|p| p.borrow_mut().push(fx)); return; }
    let kd = g.layout(ty).kind;
    // The value may be known, but what was computed on the way can still fail.
    if v.is_some() && fx.b.insts.iter().any(|i| i.op != op::NOP) { fx.store_init(ty); let o = run(g, &fx.b.ir(), kc.tok, false, if kc.kind != 0 { kc.obj } else { NONE }); if fx.cmut { legit(g, kc.kind, ty, o, kc.tok); } }
    if let (Some(v), true) = (v, kd != 0) {
        kc.scalar = true; kc.val = v;
        if kc.kind != 0 { let n = 1usize << (kd & 3); fill(g, kc.obj, Obj { bytes: v.to_le_bytes()[..n].to_vec(), relocs: vec![], align: n as u32, cst: false, own: c as u32, var: true }); }
    } else {
        fx.store_init(ty);
        kc.obj = run(g, &fx.b.ir(), kc.tok, kc.kind == 0, if kc.kind != 0 { kc.obj } else { NONE });
        if fx.cmut { legit(g, kc.kind, ty, kc.obj, kc.tok); }
        // A number is one, no matter how it came about: constants with parameters count on it.
        if kc.kind == 0 { (kc.scalar, kc.val) = scalar(g, kc.obj, ty); if kc.scalar { kc.obj = 0; } }
    }
    state(g, c).store(2, Release);
    POOL.with(|p| p.borrow_mut().push(fx));
}
/// The value in `o` of a const or static (`kind`) must not contain a `&mut` or `*mut` to a temporary, but in a `static mut`.
#[cold]
#[inline(never)]
fn legit(g: &G, kind: u8, ty: Ty, o: u32, tk: u32) {
    if kind == 2 { return; }
    let (mut todo, mut seen) = (vec![(ty, o, 0u32)], std::collections::HashSet::new());
    while let Some((t, o, off)) = todo.pop() {
        let ob = unsafe { &*g.objs[o as usize] };
        if mods(t) != 0 {
            let (k, to) = g.deref(t);
            let Some(r) = ob.relocs.iter().find(|r| r.0 == off) else { continue };
            let x = unsafe { &*g.objs[r.1 as usize] };
            if x.own != NONE { continue; }
            if k == MUTREF || k == MPTR { fail(tk, "mutable borrows of temporaries that have their lifetime extended until the end of the program are not allowed"); }
            if seen.insert((r.1, r.2, to)) {
                if let (Tk::Slice(el), z) = (g.tys[(to & BASE) as usize], g.pw as usize) { if mods(to) == 0 && g.layout(el).size != 0 {
                    let mut n = [0; 8]; n[..z].copy_from_slice(&ob.bytes[off as usize + z..off as usize + 2 * z]);
                    for i in 0..u64::from_le_bytes(n) as u32 { todo.push((el, r.1, r.2 + i * g.layout(el).size)); }
                    continue;
                } }
                if to != t::STR { todo.push((to, r.1, r.2)); }
            }
            continue;
        }
        if t < t::NPRIM || ob.relocs.is_empty() { continue; }
        if let Tk::Array(el, n) = g.tys[t as usize] { for i in 0..n { todo.push((el, o, off + i * g.layout(el).size)); } continue; }
        let tag = g.adt(t).filter(|a| a.kind == 3 && a.nvariants > 1).map(|a| { let n = 1usize << (a.tag & 3); let mut x = [0; 8]; x[..n].copy_from_slice(&ob.bytes[off as usize..off as usize + n]); wrap(i64::from_le_bytes(x), a.tag | 8) });
        for (v, i, ft) in g.all_fields(t) { if v == NONE || tag.is_none_or(|x| g.disc(v as usize) == x) { todo.push((ft, o, off + g.field_off(t, i) as u32)); } }
    }
}
/// The object of a static, for its address: it need not have a value yet.
fn reserve(g: &G, c: usize) { let x = g.consts.at(c); if x.obj == 0 { x.obj = g.obj(Obj { bytes: vec![], relocs: vec![], align: 0, cst: false, own: c as u32, var: true }); } }
/// The place of the object is a new one: another thread may be looking at the old.
fn fill(g: &G, o: u32, x: Obj) { unsafe { std::sync::atomic::AtomicPtr::from_ptr(g.objs.raw().add(o as usize) as *mut *mut Obj) }.store(Box::into_raw(Box::new(x)), Release); }
/// Reads the type of static `c`, whose address another constant takes, and makes it an object. It gets a value when that is read, or later, see `outer`.
pub fn declare(g: &G, c: usize) {
    if state(g, c).load(Acquire) == 2 { return; }
    let _held = hold(g);
    let kc = g.consts.at(c);
    if kc.obj != 0 { return; }
    let g: &'static G = unsafe { &*(g as *const G) };
    let cycle = || fail(kc.tok, format!("cycle while evaluating the type of static `{}`", g.name(kc.name)));
    if kc.state != 0 { cycle() }
    kc.state = 1;
    let mut fx = evaluator(g);
    crate::image::within(g, kc.module, || kc.ty = head(g, &mut fx, kc));
    kc.state = 0;
    reserve(g, c);
    g.declared.lock().unwrap().push(c as u32);
    POOL.with(|p| p.borrow_mut().push(fx));
}
/// Evaluates the expression at `p`, of scalar type `ty`, in the scope of an item. Returns the position after it, too.
pub fn anon(g: &G, p: u32, module: u32, self_ty: Ty, ty: Ty, one: bool) -> (i64, u32) {
    let g: &'static G = unsafe { &*(g as *const G) };
    let mut fx = evaluator(g);
    let v = twice(&mut fx, |fx| { fx.reset(); (fx.p, fx.module, fx.self_ty, fx.cmode) = (p, module, self_ty, true); if one { fx.const_one(ty) } else { fx.const_init(ty) } });
    fx.finish();
    let v = v.filter(|_| fx.b.insts.iter().all(|i| i.op == op::NOP)).unwrap_or_else(|| {
        fx.store_init(ty);
        let o = unsafe { &*g.objs[outer(g, || run(g, &fx.b.ir(), p, false, NONE)) as usize] };
        let (mut x, kd) = ([0u8; 8], g.layout(ty).kind);
        let n = 1 << (kd & 3);
        x[..n].copy_from_slice(&o.bytes[..n]);
        wrap(i64::from_le_bytes(x), kd)
    });
    let p = fx.p;
    POOL.with(|p| p.borrow_mut().push(fx));
    (v, p)
}
/// See `G::disc`. Serial, like `fields`: later on all are known.
#[cold]
pub fn disc(g: &G, v: usize) -> i64 {
    let a = g.adts[g.variants[v].adt as usize];
    let cycle = |v: usize| fail(g.variants[v].tok.max(a.tok), format!("cycle detected when evaluating the discriminant of `{}::{}`", g.name(a.name), g.name(g.variants[v].name)));
    let ty = if a.repr >> 8 != 0 { a.repr >> 8 } else { t::ISIZE };
    // The last one at or before `v` that is known or written.
    let mut i = v;
    while g.variants[i].state != 2 && g.variants[i].tok == 0 && i > a.variants as usize { i -= 1; }
    let x = g.variants.at(i);
    if x.state == 1 { cycle(i); }
    if x.state == 0 && x.tok != 0 {
        x.state = 1;
        let (d, p) = anon(g, x.tok, a.module, a.ty, ty, false);
        if g.tok(p) != k::COMMA && g.tok(p) & 63 != k::RC { fail(p, "expected one of `,` or `}`"); }
        x.disc = d;
    }
    x.state = 2;
    let (mut d, top) = (x.disc, { let kd = g.layout(ty).kind; let n = 8 << (kd & 3); if kd & 4 != 0 { i64::MAX >> (64 - n) } else { (u64::MAX >> (64 - n)) as i64 } });
    for j in i + 1..=v {
        if d == top { fail(a.tok, format!("enum discriminant overflowed: `{}::{}`", g.name(a.name), g.name(g.variants[j].name))); }
        d += 1;
        let x = g.variants.at(j);
        (x.disc, x.state) = (d, 2);
    }
    d
}
/// Reads the signature of `f`, for a constant that comes before all are read. That happens again later, with the same result.
#[cold]
pub fn early_sig(g: &G, f: usize) {
    if f < NBF as usize { return; }
    let g: &'static G = unsafe { &*(g as *const G) };
    let mut fx = evaluator(g);
    crate::sig_batch(g, &mut fx, f..f + 1, false);
    POOL.with(|p| p.borrow_mut().push(fx));
}
/// Reads the fields of `adt`, unless that is done. Serial until all are read.
#[inline]
pub fn fields(g: &G, adt: u32) { if g.adts[adt as usize].state != 2 { read_fields(g, adt); } }
#[inline(never)]
fn read_fields(g: &G, adt: u32) {
    let x = g.adts.at(adt as usize);
    let a = *x;
    if a.state == 1 { fail(a.tok, format!("cycle detected when computing the fields of `{}`", g.name(a.name))); }
    x.state = 1;
    let g: &'static G = unsafe { &*(g as *const G) };
    let mut fx = evaluator(g);
    // Those of all variants, in one range of `G::fields`. Others may be read in between.
    let mut l: Vec<Field> = vec![];
    if a.gt != 0 { fx.enter_adt(&a); }
    let mut list = |mut p: u32, kind: u8| -> (u32, u32) {
        let first = l.len();
        if kind == 2 { return (first as u32, 0); }
        let end = p + (g.tok(p) >> 6);
        p += 1;
        while p < end {
            p = g.present(p, end, |q| g.skip_field(q, end));
            if p >= end { break; }
// Fields of variants are as visible as the enum.
            let vis = if a.kind != 3 { crate::collect::vis_at(g, a.module, &mut p) } else if g.tok(p) == kw(s::PUB) { fail(p, "visibility qualifiers are not permitted here") } else { 0 };
            let name = if kind == 0 { if g.tok(p) & 63 != k::IDENT || g.tok(p + 1) != k::COLON { fail(p, "expected field"); } p += 2; g.tok(p - 2) >> 6 } else { (l.len() - first) as u32 };
            if a.gt == 0 { fx.reset_sig(); }
            (fx.p, fx.module, fx.self_ty) = (p, a.module, if a.gt == 0 { a.ty } else { NONE });
            let ty = fx.ty();
            if kind == 0 && l[first..].iter().any(|f| f.name == name) { fail(p - 2, "field is already declared"); }
            let leak = g.hidden(ty, if a.kind == 3 { a.vis } else { vis }).is_some();
            l.push(Field { name, ty, off: 0, vis: vis | if leak { LEAK } else { 0 } });
            p = fx.p;
            if p < end { if g.tok(p) != k::COMMA { fail(p, "expected `,`"); } p += 1; }
        }
        (first as u32, (l.len() - first) as u32)
    };
    if a.kind != 3 { (x.fields, x.nfields) = list(a.tok, a.kind); } else {
        let mut p = a.tok + 1;
        for v in a.variants..a.variants + a.nvariants {
            p = g.present(p, NONE, |q| g.skip_variant(q)) + 1;
            let v = g.variants.at(v as usize);
            (v.fields, v.nfields) = list(p, v.kind);
            if v.kind != 2 { p += (g.tok(p) >> 6) + 1; }
            if v.tok != 0 { p = g.skip_expr(p + 1); }
            p += 1;
        }
    }
    let f0 = g.fields.extend(&l);
    (x.f0, x.nf) = (f0, l.len() as u32);
    x.fields += f0;
    if a.kind == 3 { for v in a.variants..a.variants + a.nvariants { g.variants.at(v as usize).fields += f0; } }
    x.state = 2;
    POOL.with(|p| p.borrow_mut().push(fx));
}
/// Enters the scope of a const and reads its type.
fn head(g: &G, fx: &mut Fx, kc: &Konst) -> Ty {
    fx.enter_const(kc);
    if g.tok(fx.p) != k::COLON { fail(fx.p, "expected `:`"); }
    fx.p += 1;
    fx.ty()
}
/// Checks a const that has parameters, and keeps its IR for the instances. Serial.
pub fn build(g: &G, c: usize) {
    let kc = g.consts.at(c);
    if kc.state != 0 { return; }
    let g: &'static G = unsafe { &*(g as *const G) };
    let mut fx = evaluator(g);
    let mut has = false;
    twice(&mut fx, |fx| {
        kc.ty = head(g, fx, kc);
        // Before its IR is there: it may name itself, which shows when it gets a value.
        kc.state = 1;
        has = g.tok(fx.p) == k::EQ;
        if has { fx.p += 1; fx.cmode = true; fx.const_init(kc.ty); }
    });
    if has {
        if g.tok(fx.p) != k::SEMI { fail(fx.p, "expected `;`"); }
        fx.finish();
        fx.store_init(kc.ty);
        g.kbodies.set(c, fx.b.keep(g));
    } else if kc.tr == 0 || kc.tr & IMPLF != 0 || g.tok(fx.p) != k::SEMI { fail(fx.p, "expected `=`"); }
    state(g, c).store(2, Release);
    POOL.with(|p| p.borrow_mut().push(fx));
}

thread_local! { static ACTIVE: RefCell<Vec<(u32, Ty)>> = const { RefCell::new(Vec::new()) }; }
/// In place of a const: the value of a const parameter, for which `args` stands.
pub const CPAR: u32 = NONE;
/// The value of const `c` for concrete arguments, as an index in `kinsts`. Any thread may ask; one at a time evaluates.
pub fn inst(g: &G, c: u32, args: Ty) -> u32 {
    let h = crate::util::mix((c as u64) << 32 | args as u64, 0x9E37_79B9_7F4A_7C15);
    let eq = |i: u32| { let x = &g.kinsts[i as usize]; (x.c, x.args) == (c, args) };
    if let Some(i) = g.kmap.find(h, eq) { return i; }
    let depth = ACTIVE.with(|a| a.borrow().len());
    outer(g, || inst1(g, c, args, h, depth))
}
fn inst1(g: &G, c: u32, args: Ty, h: u64, depth: usize) -> u32 {
    let eq = |i: u32| { let x = &g.kinsts[i as usize]; (x.c, x.args) == (c, args) };
    if let Some(i) = g.kmap.find(h, eq) { return i; }
    if depth > 128 || ACTIVE.with(|a| a.borrow().contains(&(c, args))) { fail(g.consts[c as usize].tok, format!("cycle while evaluating constant `{}`", g.name(g.consts[c as usize].name))); }
    struct Pop;
    impl Drop for Pop { fn drop(&mut self) { ACTIVE.with(|a| a.borrow_mut().pop()); } }
    ACTIVE.with(|a| a.borrow_mut().push((c, args)));
    let _pop = Pop;
    let mut r = KInst { c, args, scalar: false, val: 0, obj: 0 };
    if c == CPAR { let Tk::Val(_, lo, hi) = g.tys[args as usize] else { fail(0, "a constant argument without a value") }; (r.scalar, r.val) = (true, lo as i64 | (hi as i64) << 32); return g.kmap.get(h, eq, || g.kinsts.push(r)); }
    let (c2, a2) = g.resolve_const(c, args);
    let k2 = &g.consts[c2 as usize];
    if k2.np == 0 { need(g, c2 as usize); let k2 = &g.consts[c2 as usize]; (r.scalar, r.val, r.obj) = (k2.scalar, k2.val, k2.obj); }
    else if (c2, a2) != (c, args) { let x = g.kinsts[inst(g, c2, a2) as usize]; (r.scalar, r.val, r.obj) = (x.scalar, x.val, x.obj); }
    else {
        need(g, c as usize);
        let Tk::Tuple(s, n) = g.tys[args as usize] else { unreachable!() };
        let mut own = Own::default();
        let l = g.tylist.slice(s as usize, n as usize);
        let b = unsafe { &*g.kbodies.raw_get(c) }.instance(g, args, &mut own);
        r.obj = run(g, &b, k2.tok, true, NONE);
        (r.scalar, r.val) = scalar(g, r.obj, g.subst(g.consts[c as usize].ty, l));
    }
    g.kmap.get(h, eq, || g.kinsts.push(r))
}
/// Runs the body of const `c`, a block in a fn without type parameters.
pub fn settle_value(g: &G, c: usize, b: &Body, cmut: bool) {
    let k = g.consts.at(c);
    let obj = outer(g, || run(g, &b.ir(), k.tok, true, NONE));
    if cmut { legit(g, 0, k.ty, obj, k.tok); }
    (k.obj, (k.scalar, k.val)) = (obj, scalar(g, obj, k.ty));
}
/// After constants in a body were read that nobody evaluates yet: see `outer`.
pub fn later(g: &G) { if !g.declared.lock().unwrap().is_empty() { outer(g, || ()); } }
/// The value in an object if it is a number: no address is in it.
fn scalar(g: &G, obj: u32, ty: Ty) -> (bool, i64) {
    let (o, kd) = (unsafe { &*g.objs[obj as usize] }, g.layout(ty).kind);
    if kd == 0 || !o.relocs.is_empty() { return (false, 0); }
    let mut x = [0u8; 8]; let n = 1 << (kd & 3); x[..n].copy_from_slice(&o.bytes[..n]);
    (true, wrap(i64::from_le_bytes(x), kd))
}
/// The object with the value of `kinsts[i]`.
pub fn obj(g: &G, i: u32) -> u32 {
    // Made later than the rest of the entry, so other threads may be looking.
    let o = unsafe { std::sync::atomic::AtomicU32::from_ptr(&raw mut (*g.kinsts.raw().add(i as usize)).obj) };
    if o.load(Acquire) == 0 {
        let _held = hold(g);
        // Only a scalar has none.
        if o.load(Relaxed) == 0 { o.store(g.obj(Obj { bytes: g.kinsts[i as usize].val.to_le_bytes().to_vec(), relocs: vec![], align: 8, cst: true, own: NONE, var: false }), Release); }
    }
    o.load(Acquire)
}

/// The global object `o`, to be read, by the value of a static if `stat`. A static gets its value now.
fn object(g: &G, o: u32, tk: u32, stat: bool) -> &Obj {
    let c = unsafe { &*g.objs[o as usize] }.own;
    if c != NONE {
        if g.consts[c as usize].import != 0 { fail(tk, format!("cannot access extern static `{}`", g.name(g.consts[c as usize].name))); }
        if g.consts[c as usize].kind == 2 && !stat { fail(tk, "constant accesses mutable global memory"); }
        need(g, c as usize);
    }
    unsafe { &*g.objs[o as usize] }
}
/// Interprets the body; local 0 holds the result. Returns the global object: `into`, unless that is NONE.
fn run(g: &G, b: &Ir, tk: u32, cst: bool, into: u32) -> u32 {
    let rt = |t: Ty| if t != NONE && t & LOCAL != 0 { let r = b.ltres[(t & (LOCAL - 1)) as usize]; let mut r = r; if mods(t) & 7 != 0 { r = g.ptr_to(r, mods(t) & 7); } if mods(t) >> 3 != 0 { r = g.ptr_to(r, mods(t) >> 3); } r } else { t };
    let mut mem: Vec<Mem> = b.locals.iter().map(|l| { if l.flags & MEM == 0 { return Mem::default(); } let y = g.layout(rt(l.ty)); Mem { bytes: vec![0; y.size as usize], relocs: vec![], align: y.align as u32, id: 0 } }).collect();
    let mut loc = vec![Cv::default(); b.locals.len()];
    // Scalars whose address is taken live in memory: object, offset, size, signed. The second half of a fat pointer is behind the first.
    let home: Vec<(u32, usize, usize, bool)> = b.locals.iter().enumerate().map(|(i, l)| {
        if l.flags & MEM == 0 || l.flags & DFLAG != 0 { return (0, 0, 0, false); }
        if i != 0 && b.locals[i - 1].flags & PAIR != 0 { return (i as u32, g.pw as usize, g.pw as usize, false); }
        match g.layout(rt(l.ty)).kind { 0 if l.flags & PAIR == 0 => (0, 0, 0, false), 0 => (i as u32 + 1, 0, g.pw as usize, false), k => (i as u32 + 1, 0, 1 << (k & 3), k & 4 != 0) }
    }).collect();
    let mut tmp = vec![Cv::default(); b.insts.len()];
    let lab = |mut l: u32| { while b.labels[l as usize].alias != 0 { l = b.labels[l as usize].alias; } b.insts.iter().position(|i| i.op == op::LABEL && i.a == l).unwrap() };
    let get = |mem: &[Mem], p: Cv, off: usize, n: usize, signed: bool| -> Cv {
        let at = p.v as usize + off;
        let (bytes, rel) = if p.obj >= GLOB { let o = object(g, p.obj - GLOB, tk, into != NONE); (&o.bytes, o.relocs.iter().find(|r| r.0 as usize == at).map(|r| Cv { obj: GLOB + r.1, v: r.2 as i64 })) }
            else if p.obj != 0 { let m = &mem[p.obj as usize - 1]; (&m.bytes, m.relocs.iter().rev().find(|r| r.0 as usize == at).map(|r| r.1)) } else { fail(tk, "invalid constant expression") };
        if n == g.pw as usize { if let Some(r) = rel { return r; } }
        let mut x = [0u8; 8];
        for i in 0..n { x[i] = *bytes.get(at + i).unwrap_or(&0); }
        Cv { v: wrap(i64::from_le_bytes(x), n.trailing_zeros() as u8 | (signed as u8) << 2), obj: 0 }
    };
    // Is there an address at `off`? Of a type with less alignment than that.
    let relocated = |mem: &[Mem], p: Cv, off: usize| { let at = p.v as usize + off; if p.obj >= GLOB { object(g, p.obj - GLOB, tk, into != NONE).relocs.iter().any(|r| r.0 as usize == at) } else { p.obj != 0 && mem[p.obj as usize - 1].relocs.iter().any(|r| r.0 as usize == at) } };
    macro_rules! val { ($r:expr) => {{ let r = $r; match rk(r) { TMP => tmp[ri(r)], LOC => { let (o, at, n, s) = home[ri(r)]; if o == 0 { loc[ri(r)] } else { get(&mem, Cv { v: 0, obj: o }, at, n, s) } } ADDR => Cv { v: 0, obj: ri(r) as u32 + 1 }, OBJ => Cv { v: 0, obj: GLOB + ri(r) as u32 }, _ => Cv { v: b.cval(r).unwrap(), obj: 0 } } }}; }
    let putv = |mem: &mut [Mem], p: Cv, off: usize, n: usize, v: Cv| {
        if p.obj == 0 || p.obj >= GLOB { fail(tk, "modifying a static's initial value from another static's initializer"); }
        let at = p.v as usize + off;
        let m = &mut mem[p.obj as usize - 1];
        if m.bytes.len() < at + n { m.bytes.resize(at + n, 0); }
        m.bytes[at..at + n].copy_from_slice(&v.v.to_le_bytes()[..n]);
        m.relocs.retain(|r| r.0 as usize != at);
        if v.obj != 0 { m.relocs.push((at as u32, v)); }
    };
    if b.ndrops != 0 { for (l, x) in b.locals.iter().zip(&mut loc) { if l.flags & DFLAG != 0 { x.v = (l.depth == 2) as i64; } } }
    let mut pc = 0;
    let mut steps = 0u64;
    while pc < b.insts.len() {
        let i = b.insts[pc];
        let ty = rt(i.ty);
        let kd = |t: Ty| g.layout(t).kind;
        steps += 1;
        if steps > 50_000_000 { fail(tk, "constant evaluation takes too long"); }
        match i.op {
            op::MUL..=op::GE => {
                let (x, y) = (val!(i.a), val!(i.b));
                // `x | 0` and `x + 0` copy a local, see `Fx::safe`.
                if x.obj | y.obj != 0 { if y.obj != 0 || y.v != 0 || i.op != op::OR && i.op != op::WADD { fail(tk, "pointers cannot be compared or computed with in constants"); } tmp[pc] = x; pc += 1; continue; }
                tmp[pc] = Cv { v: fold(i.op, x.v, y.v, kd(ty)).unwrap_or_else(|| fail(tk, "constant evaluation overflows or panics")), obj: 0 } }
            op::NEG => tmp[pc] = Cv { v: fold(op::SUB, 0, val!(i.a).v, kd(ty)).unwrap_or_else(|| fail(tk, "constant evaluation overflows")), obj: 0 },
            op::NOT => tmp[pc] = Cv { v: wrap(!val!(i.a).v, kd(ty)), obj: 0 },
            op::CAST => tmp[pc] = Cv { v: wrap(val!(i.a).v, kd(ty)), obj: 0 },
            op::SET => { let v = val!(i.b); let (o, at, n, _) = home[i.a as usize]; if o == 0 { loc[i.a as usize] = v; } else { putv(&mut mem, Cv { v: 0, obj: o }, at, n, v); } }
            op::LOAD => { let k = kd(ty); tmp[pc] = get(&mem, val!(i.a), i.b as usize, 1 << (k & 3), k & 4 != 0); }
            op::STORE => { let (p, v) = (val!(i.a), val!(i.b)); putv(&mut mem, p, i.x as usize, 1 << (kd(ty) & 3), v); }
            op::PADD => { let mut p = val!(i.a); p.v += i.b as i64; tmp[pc] = p; }
            op::FIELD => { let mut p = val!(i.a); p.v += g.field_off(ty, i.b) as i64; tmp[pc] = p; }
            op::SIZEOF => tmp[pc] = Cv { v: g.layout(ty).size as i64, obj: 0 },
            op::ACONST => { let v = inst(g, i.a, rt(i.b)); tmp[pc] = Cv { v: g.kinsts[v as usize].val, obj: 0 }; }
            op::ACADDR => tmp[pc] = Cv { v: 0, obj: GLOB + obj(g, inst(g, i.a, rt(i.b))) },
            op::FNADDR => tmp[pc] = Cv { v: 0, obj: GLOB + g.fn_obj(g.code_of(rt(i.b), 0)) },
            op::ELEM => { let mut p = val!(i.a); p.v += val!(i.b).v * g.layout(ty).size as i64; tmp[pc] = p; }
            op::COPY | op::FILL => {
                let x = &b.extra[i.a as usize..i.a as usize + 4];
                let l = g.layout(ty);
                let (mut d, scalar) = (val!(x[0]), l.kind != 0);
                d.v += x[1] as i64;
                let src = val!(x[2]);
                let n = if i.op == op::FILL { if x[3] < LEN { x[3] } else { g.len_of(rt(x[3] & !LEN)) } } else { 1 };
                let so = if i.op == op::FILL { 0 } else { x[3] as usize };
                if i.op == op::FILL && scalar && i.x == 0 { if src.v != 0 || src.obj != 0 { for _ in 0..n { putv(&mut mem, d, 0, l.size as usize, src); d.v += l.size as i64; } } }
                else {
                    let words: Vec<(usize, usize, Cv)> = { let mut o = 0; let mut w = vec![]; while o < l.size as usize { let st = if (l.align as u32 >= g.pw || relocated(&mem, src, so + o)) && l.size as usize - o >= g.pw as usize { g.pw as usize } else { 1 }; w.push((o, st, get(&mem, src, so + o, st, false))); o += st; } w };
                    for _ in 0..n { for &(o, st, v) in &words { putv(&mut mem, d, o, st, v); } d.v += l.size as i64; }
                }
            }
            op::CHKIDX => if val!(i.a).v as u64 >= val!(i.b).v as u64 { fail(tk, "index out of bounds in constant"); },
            op::CHKLE => if val!(i.a).v as u64 > val!(i.b).v as u64 { fail(tk, "slice out of bounds in constant"); },
            op::LABEL | op::NOP | op::INITP | op::MOVEP | op::VARP => {}
            op::DSET => { let l = if i.b == 0 { std::slice::from_ref(&i.a) } else { &b.extra[i.a as usize..(i.a + i.b) as usize] }; for &l in l { loc[l as usize].v = i.x as i64; } }
            op::DROP => {
                // Only values that need no drop may go: `None`, or what is left after a move.
                let mut todo = vec![];
                let p = val!(i.a);
                let on = |s: u32| s == ST_LIVE || s != ST_DEAD && loc[s as usize].v != 0;
                if i.x & DF_OPEN != 0 {
                    let x = i.b as usize;
                    let st: Vec<_> = b.extra[x + 1..x + 1 + 2 * b.extra[x] as usize].chunks(2).map(|c| (c[0], c[1])).collect();
                    let mut open = vec![(0, ty, p)];
                    while let Some((q, t, p)) = open.pop() {
                        let kids: Vec<usize> = (q + 1..st.len()).filter(|&k| b.paths[st[k].0 as usize].par == st[q].0).collect();
                        if kids.is_empty() { if on(st[q].1) { todo.push((t, p)); } continue; }
                        if g.adt(t).is_some_and(|a| a.kind == 3) { if on(st[q].1) || kids.iter().any(|&k| on(st[k].1)) { todo.push((t, p)); } continue; }
                        for (_, f, ft) in g.open_fields(t, |i| kids.iter().any(|&k| b.paths[st[k].0 as usize].fld == i)) { let mut p = p; p.v += g.field_off(t, f) as i64; match kids.iter().find(|&&k| b.paths[st[k].0 as usize].fld == f) { Some(&k) => open.push((k, ft, p)), None => if on(st[q].1) { todo.push((ft, p)); } } }
                    }
                } else if i.x & DF_FLAG == 0 || on(i.b) { todo.push((ty, p)); }
                while let Some((t, p)) = todo.pop() {
                    if !g.needs_drop(t) { continue; }
                    let bad = || fail(tk, format!("destructor of `{}` cannot be evaluated at compile-time", g.tyname(t)));
                    if let Tk::Array(e, n) = g.tys[t as usize] { for k in 0..n { let mut p = p; p.v += k as i64 * g.layout(e).size as i64; todo.push((e, p)); } continue; }
                    let a = g.adt(t);
                    if a.is_some_and(|a| a.drop != 0) { bad() }
                    let tag = a.filter(|a| a.kind == 3).map(|a| get(&mem, p, 0, 1 << (a.tag & 3), a.tag & 4 != 0).v);
                    for (v, f, ft) in g.drop_fields(t) { if v != NONE && tag != Some(g.variants[v as usize].disc) { continue; } let mut p = p; p.v += g.field_off(t, f) as i64; todo.push((ft, p)); }
                }
            }
            op::JMP => { pc = lab(i.a); continue; }
            op::BRT | op::BRF => if (val!(i.a).v != 0) == (i.op == op::BRT) { pc = lab(i.b); continue; },
            op::TRAP => fail(tk, "evaluation of constant value failed: it panicked"),
            _ => fail(tk, "unsupported operation in constant"),
        }
        pc += 1;
    }
    publish(g, &mut mem, 0, cst, into, into != NONE)
}
/// Moves an interpreter object, and everything it points to, into the global object list. `var`: of a static.
fn publish(g: &G, mem: &mut [Mem], i: usize, cst: bool, into: u32, var: bool) -> u32 {
    if mem[i].id != 0 { return mem[i].id; }
    let rel = std::mem::take(&mut mem[i].relocs);
    let mut relocs: Vec<_> = rel.iter().map(|&(o, c)| (o, if c.obj >= GLOB { c.obj - GLOB } else { publish(g, mem, c.obj as usize - 1, false, NONE, var) }, c.v as u32)).collect();
    if relocs.iter().any(|r| unsafe { &*g.objs[r.1 as usize] }.own != NONE) {
        for r in &mut relocs { let c = unsafe { &*g.objs[r.1 as usize] }.own; if c != NONE { let i = g.consts[c as usize].import; if i & crate::attr::OWN != 0 { r.1 = g.consts[(i & !crate::attr::OWN) as usize].obj; } } }
    }
    relocs.sort_unstable();
    if relocs.iter().any(|r| r.0 % g.pw != 0) { fail(0, "unsupported: address in a packed field of a constant or static"); }
    let bytes = std::mem::take(&mut mem[i].bytes);
    let x = Obj { bytes, relocs, align: mem[i].align.max(1), cst, own: if into != NONE { unsafe { &*g.objs[into as usize] }.own } else { NONE }, var };
    mem[i].id = if into != NONE { fill(g, into, x); into } else { g.obj(x) };
    mem[i].id
}
