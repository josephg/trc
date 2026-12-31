//! The constants and statics of the program: when they are read, and what they get.
use super::{
    machine::{Destination, Start},
    place::Place,
    turn::{outer, settle, Typed},
    *,
};
use std::sync::atomic::Ordering::*;

/// Makes sure that const `c` has its value or, with parameters, its IR. Any thread may ask, at any time: those of other
/// crates wait until then.
#[inline]
pub fn need(g: &G, c: ConstId) {
    if g.consts[c].state.get() != ValueIs::Known {
        make(g, c);
    }
}
#[cold]
fn make(g: &G, c: ConstId) {
    outer(g, || {
        // One with parameters has IR, which all programs share.
        if let (true, Some(owner)) = (g.consts[c].is_generic(), g.other_owner(c)) {
            // Whether code and IR of an image are right is for each crate to say. One that has taken a body from there
            // has to get the constants within it from there, too: they are in no text that could be read alone.
            if !take_old(g, c) {
                as_owner(g, owner, || make(owner, c));
            }
            return;
        }
        crate::image::within(g, g.consts[c].module, || {
            if !g.consts[c].is_generic() {
                eval(g, c);
            } else {
                build(g, c);
            }
        })
    })
}
/// Takes the IR of `c` from the image that has it, if that is so.
fn take_old(g: &G, c: ConstId) -> bool {
    let Some(ir) = g.old_ir(crate::pre::CONSTIR, c.bits()) else {
        return false;
    };
    g.kbodies.row(c).set(ir);
    g.consts[c].state.set(ValueIs::Known);
    true
}
/// Evaluates or reads something as the crate `owner`, for `g`, who sees to the values of the statics that it declares.
pub(super) fn as_owner<R>(g: &G, owner: &G, f: impl FnOnce() -> R) -> R {
    let r = crate::image::at_home(f);
    let declared = std::mem::take(&mut *owner.declared.lock().unwrap());
    g.declared.lock().unwrap().extend(declared);
    r
}

/// The values, or IR, of all constants of the crate. Serial.
pub fn all(g: &G) {
    let _turn = turn::take();
    // From one to the next, but not after an error. Those that one of them needs take others.
    let mut kept = None;
    for c in g.own_consts() {
        // A `const {}` that was read in vain: what it is in has been read again.
        if g.consts[c].state.get() == ValueIs::Evaluating {
            continue;
        }
        // Each that is wrong is told, and then what is wrong in the bodies.
        gather(g, || unless_of_std(g, || {
            if g.consts[c].is_generic() {
                build_in(g, c, &mut kept);
            } else if g.consts[c].self_ty == Ty::NONE {
                eval_in(g, c, &mut kept);
            } else {
                eval_of_impl(g, c, &mut kept);
            }
        }));
    }
    gather(g, || settle(g));
}
/// Evaluates const `c` of an impl. If it fails when it runs, only what uses it fails too.
fn eval_of_impl<'g>(g: &'g G, c: ConstId, kept: &mut Option<Evaluator<'g>>) {
    if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| eval_in(g, c, kept))) {
        if !e.downcast_ref::<CompileError>().is_some_and(|e| matches!(e.why, Why::OfRun { .. })) {
            std::panic::resume_unwind(e);
        }
    }
}
/// Does `read` for a constant of std, while an image of that is made. All of them are right, so an error is one of
/// derust: the constant stays without a value, and who uses it gets the error.
fn unless_of_std(g: &G, read: impl FnOnce()) {
    let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)) else {
        return;
    };
    match e.downcast_ref::<CompileError>() {
        Some(error) if g.old.making && !error.why.is_internal() => {
            if g.core_tells == crate::opts::CoreTells::Counts {
                let (line, _) = g.place(error.tok);
                eprintln!("core: std constant in line {line}: {}", error.msg.lines().next().unwrap_or_default());
            }
        }
        _ => std::panic::resume_unwind(e),
    }
}

/// While const `.1` is being evaluated: after an error it is as if nobody had asked.
struct Asked<'g>(&'g G, ConstId);
impl Drop for Asked<'_> {
    fn drop(&mut self) {
        let state = &self.0.consts[self.1].state;
        if std::thread::panicking() && state.get() == ValueIs::Evaluating {
            state.set(ValueIs::Unknown);
        }
    }
}
/// Gives const or static `c`, which has no parameters, its value.
pub fn eval(g: &G, c: ConstId) {
    eval_in(g, c, &mut None)
}
/// The same with the evaluator that is `kept`, if there is one, which stays there for the next.
fn eval_in<'g>(g: &'g G, c: ConstId, kept: &mut Option<Evaluator<'g>>) {
    let _reading = crate::pre::Reading::constant(g, c);
    let k = &g.consts[c];
    match k.state.get() {
        ValueIs::Evaluating => cycle(g, c),
        ValueIs::Known => return,
        ValueIs::Unknown => {}
    }
    k.state.set(ValueIs::Evaluating);
    let _shown = Shown::set(false);
    let _asked = Asked(g, c);
    let mut fx = kept.take().map_or_else(|| Evaluator::new(g), Evaluator::again);
    let v = initial(g, c, &mut fx);
    let ty = k.ty.peek();
    if k.import.is_some() {
        external(g, c, fx.p);
    } else if k.kind.is_static() && !g.no_size(ty) && !(g.aliased.load(Relaxed) && g.has_opaque(ty, 0)) {
        crate::glob::moved(0, || k.tok - 1, || g.layout(ty));
    }
    if g.tok(fx.p) != k::SEMI {
        crate::fail::syntax(fx.p, "expected `;`");
    }
    fx.finish();
    fx.publish();
    if k.import.is_none() {
        give_value(g, c, &mut fx, v);
    }
    k.state.set(ValueIs::Known);
    *kept = Some(fx);
}
/// Reads const `c`, and gives its value if that is known now.
fn initial(g: &G, c: ConstId, fx: &mut Fx) -> Option<i64> {
    let k = &g.consts[c];
    let typed = Typed::not_yet(c);
    head(g, fx, c);
    typed.known();
    if k.import.is_some() {
        return None;
    }
    if k.kind.is_static() {
        reserve(g, c);
    }
    if !behind_sign(g, fx) {
        crate::fail::syntax(fx.p, "expected `=`");
    }
    (fx.cmode, fx.kctx) = (true, true);
    fx.const_init(k.ty.peek(), false)
}
/// Enters the scope of a const and reads its type; the cursor is behind that.
fn head(g: &G, fx: &mut Fx, c: ConstId) {
    let k = &g.consts[c];
    fx.enter_const(c);
    if g.tok(fx.p) != k::COLON {
        crate::fail::syntax(fx.p, "expected `:`");
    }
    let mut ty = crate::door::rows::Rows::new(g).const_type(c);
    if !g.hasp(ty) {
        // `const C: <u8 as Trait>::Name`
        ty = g.subst(ty, &[]);
    }
    if k.import.is_none() && g.lacking(ty) {
        crate::fail::has_no_size(fx.p + 1, &g.tyname(ty));
    }
    k.ty.set(ty);
    fx.p = g.end_of_type(fx.p + 1);
    lent::check_empty(g, k.kind, fx.p);
}
/// Goes behind the `=` at the cursor, if there is one.
fn behind_sign(g: &G, fx: &mut Fx) -> bool {
    // It may be one token with the end of a list: `A<B>= C`.
    let is_there = matches!(g.tok(fx.p), k::EQ | k::GE | k::SHREQ);
    fx.p += is_there as u32;
    is_there
}

/// Static `c` is from an `extern` block. Its declaration has been read up to `p`.
fn external(g: &G, c: ConstId, p: u32) {
    let k = &g.consts[c];
    let ty = k.ty.peek();
    if g.tok(p) == k::EQ {
        fail(k.tok - 1, "incorrect `static` inside `extern` block");
    }
    if g.no_size(ty) {
        let msg = "the size for values of the type of this static cannot be known at compilation time";
        CompileError::new(k.tok + 1, msg).with_code(277).raise();
    }
    if let Err(e) = crate::glob::guard(|| g.layout(ty)) {
        if e.why == Why::TooLarge {
            fail(crate::attr::head_of(g, k.tok - 1), "extern static is too large for the target architecture");
        }
    }
    let o = g.new_obj(Obj::of_static(c, vec![], g.pw));
    k.obj.set(o);
    // Every linker has one in each program or library, which tells it from others: whoever declares it means the same.
    // std (linux_like.rs) keeps to its own list of what to drop if there is none.
    if g.pw == 8 && g.link_name_of(k) == "__dso_handle" {
        let relocs = vec![(0, crate::places::dso_handle(g), 0)];
        g.fill_obj(o, Obj { relocs, ..Obj::of_static(c, vec![0; 8], 8) });
    } else if crate::linknames::bound(g, g.link_name_of(k)).is_some() {
        k.val.set(crate::linknames::AT_BOUND);
        g.firsts.lock().unwrap().push((c, crate::linknames::BOUND));
    } else {
        g.cells.lock().unwrap().push((o, c));
    }
}

/// Gives `c` its value, which `fx` has read; `v` if it is known already.
fn give_value(g: &G, c: ConstId, fx: &mut Fx, v: Option<i64>) {
    let k = &g.consts[c];
    let (ty, kind) = (k.ty.peek(), g.layout(k.ty.peek()).kind);
    let is_static = k.kind.is_static();
    if fx.cmut {
        lent::check_text(g, k);
    }
    let run = |fx: &mut Fx, fresh: Destination| {
        let o = run_read(
            g,
            fx,
            k.tok,
            if is_static {
                Destination::Static(k.obj.peek())
            } else {
                fresh
            },
        );
        valid::check(g, ty, o, k.tok);
        if fx.cmut {
            lent::check(g, k.kind, ty, o, k.tok);
        }
        o
    };
    // The value may be known, but what was computed on the way can still fail.
    if v.is_some() && fx.b.insts.iter().any(|i| i.op() != op::NOP) {
        run(fx, Destination::Fresh);
    }
    let Some(v) = v.filter(|_| kind != 0) else {
        let o = run(fx, Destination::Constant);
        k.obj.set(o);
        if !is_static {
            describe(g, k, o);
        }
        return;
    };
    k.scalar.set(true);
    k.val.set(v);
    valid::check_number(g, ty, v, k.tok);
    if is_static {
        let n = 1 << (kind & 3);
        g.fill_obj(k.obj.peek(), Obj::of_static(c, v.to_le_bytes()[..n].to_vec(), n as u32));
    }
}
/// Notes what is known of the value of `k` in object `o`. A number is one, no matter how it came about: constants with
/// parameters count on it.
fn describe(g: &G, k: &Konst, o: u32) {
    let value = Place::whole(g, o, k.ty.peek());
    k.holds.set(value.holds());
    if let Some(v) = value.number() {
        k.val.set(v);
        k.scalar.set(true);
        k.obj.set(0);
    }
}
/// Runs the body of const `c`, a block in a fn without type parameters, and gives it that value. No other thread knows
/// it, so this one waits for its turn only for what it refers to. `may_lend`, `opaque`: `Fx::cmut` and `opqs` of its
/// reader.
pub fn settle_value(g: &G, c: ConstId, b: &mut Body, may_lend: bool, opaque: bool) {
    let k = &g.consts[c];
    let ty = k.ty.peek();
    let mut own = Own::default();
    let ir = body(g, opaque, b, &mut own);
    let start = Start { tk: k.tok, marks: &[], into: Destination::Constant, is_promoted: k.is_promoted() };
    let done = machine::run(g, &ir, start);
    later(g);
    if done.overflows {
        k.over.set(true);
    }
    valid::check(g, ty, done.obj, k.tok);
    if may_lend {
        lent::check(g, ConstKind::Const, ty, done.obj, k.tok);
    }
    let value = Place::whole(g, done.obj, ty);
    k.obj.set(done.obj);
    if let Some(v) = value.number() {
        k.val.set(v);
        k.scalar.set(true);
    }
    k.holds.set(value.holds());
}

/// Checks a const that has parameters, and keeps its IR for the instances. Serial.
pub fn build(g: &G, c: ConstId) {
    build_in(g, c, &mut None)
}
fn build_in<'g>(g: &'g G, c: ConstId, kept: &mut Option<Evaluator<'g>>) {
    let _shown = Shown::set(false);
    let _reading = crate::pre::Reading::constant(g, c);
    let k = &g.consts[c];
    if k.state.get() != ValueIs::Unknown || take_old(g, c) {
        return;
    }
    let mut fx = kept.take().map_or_else(|| Evaluator::new(g), Evaluator::again);
    head(g, &mut fx, c);
    // Before its IR is there: it may name itself, which shows when it gets a value.
    k.state.set(ValueIs::Evaluating);
    let has_value = behind_sign(g, &mut fx);
    if has_value {
        (fx.cmode, fx.kctx) = (true, true);
        fx.const_init(k.ty.peek(), false);
    }
    if has_value {
        if g.tok(fx.p) != k::SEMI {
            crate::fail::syntax(fx.p, "expected `;`");
        }
        fx.finish();
        k.holds.set(fx.has);
        g.kbodies.row(c).set(fx.b.keep(g));
    } else if k.home.as_trait().is_none() || g.tok(fx.p) != k::SEMI {
        crate::fail::syntax(fx.p, "expected `=`");
    }
    k.state.set(ValueIs::Known);
    *kept = Some(fx);
}
/// Closure `x` is in const `c` of an image: has that read again, for its IR.
#[cold]
pub fn closure(g: &G, c: ConstId, x: CloId) {
    outer(g, || {
        if g.clo_kept(x).is_some() {
            return;
        }
        if g.consts[c].is_generic() {
            return make(g, c);
        }
        crate::image::within(g, g.consts[c].module, || {
            let _reading = crate::pre::Reading::constant(g, c);
            let mut fx = Evaluator::new(g);
            initial(g, c, &mut fx);
            fx.finish();
        });
    });
}

/// The object of a static, for its address: it need not have a value yet.
fn reserve(g: &G, c: ConstId) {
    let k = &g.consts[c];
    if k.obj.peek() == 0 {
        k.obj.set(g.new_obj(Obj::of_static(c, vec![], 0)));
    }
}
/// Reads the type of static `c`, whose address another constant takes, and makes it an object. It gets a value when
/// that is read, or later, see `outer`.
pub fn declare(g: &G, c: ConstId) {
    let k = &g.consts[c];
    if k.state.get() == ValueIs::Known {
        return;
    }
    let _turn = turn::take();
    if k.obj.peek() != 0 {
        return;
    }
    if k.state.get() != ValueIs::Unknown {
        fail(k.tok, format!("cycle while evaluating the type of static `{}`", g.name(k.name)));
    }
    read_type(g, c);
    reserve(g, c);
    g.declared.lock().unwrap().push(c);
}
/// The type of const `c`, which may be the one being evaluated: what a closure in it names is needed when that runs.
pub fn type_of(g: &G, c: ConstId) -> Ty {
    let k = &g.consts[c];
    if k.state.get() != ValueIs::Known {
        let _turn = turn::take();
        // The type is still `NONE`, unless it was read before: then other threads may be looking at it.
        if k.state.get() == ValueIs::Unknown {
            read_type(g, c);
        }
        if k.ty.peek() == Ty::NONE {
            cycle(g, c);
        }
    }
    k.ty.peek()
}
fn read_type(g: &G, c: ConstId) {
    let k = &g.consts[c];
    k.state.set(ValueIs::Evaluating);
    let mut fx = Evaluator::new(g);
    crate::image::within(g, k.module, || head(g, &mut fx, c));
    k.state.set(ValueIs::Unknown);
}

pub(super) fn cycle(g: &G, c: ConstId) -> ! {
    let k = &g.consts[c];
    let word = if g.tok(k.tok - 1).kind() == k::KW {
        k.tok - 1
    } else {
        k.tok
    };
    let msg = format!("cycle detected when checking if `{}` is a trivial const", g.name(k.name));
    CompileError::new(word, msg).with_code(391).raise()
}
