//! Constant evaluation: consts and statics go through the ordinary body pass; whatever does not
//! fold on the way is run by this small IR interpreter.
use crate::places::pn;
use crate::{
    fx::*,
    fx::{
        intrin::{fold_ror, fold_un},
        wide::{native, shape},
    },
    glob::*,
    ir::*,
    lex::*,
    routines::UMULH,
};
use std::{cell::RefCell, sync::atomic::Ordering::*};

// Boxed: they are large, and move for each constant.
thread_local! { static POOL: RefCell<Vec<Box<Fx<'static>>>> = const { RefCell::new(Vec::new()) }; }

/// Keeps one that is no longer needed: to make another takes as long as compiling a fn.
pub fn done(mut fx: Box<Fx<'static>>) {
    /// In a project a thread evaluates for one crate after the other.
    const FEW: usize = 6;
    fx.tl_on = false;
    fx.put_aside();
    let old = POOL.with(|p| {
        let mut l = p.borrow_mut();
        l.push(fx);
        (l.len() > FEW).then(|| l.remove(0))
    });
    drop(old);
}
/// An evaluator; not one that belongs to an earlier compilation.
pub fn evaluator(g: &'static G) -> Box<Fx<'static>> {
    POOL.with(|p| {
        let mut l = p.borrow_mut();
        let at = l.iter().rposition(|f| std::ptr::eq(f.g, g))?;
        Some(l.remove(at))
    })
    .filter(|f| f.has_all_names())
    .unwrap_or_else(|| Box::new(Fx::new(g)))
}

/// What a value of an evaluator points into: nothing, as it is a number; memory of the evaluator, a place in `Mem`s; or
/// an object, a place in `G::objs`.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Within(u32);
impl Within {
    const NOTHING: Within = Within(0);
    /// From here on they are objects. Below it is own memory, + 1.
    const OBJECTS: u32 = 1 << 30;

    #[inline(always)]
    fn own(i: usize) -> Within {
        Within(i as u32 + 1)
    }
    #[inline(always)]
    fn object(o: u32) -> Within {
        Within(Self::OBJECTS + o)
    }
    #[inline(always)]
    fn is_nothing(self) -> bool {
        self.0 == 0
    }
    #[inline(always)]
    fn is_object(self) -> bool {
        self.0 >= Self::OBJECTS
    }
    #[inline(always)]
    fn as_object(self) -> Option<u32> {
        self.is_object().then(|| self.0 - Self::OBJECTS)
    }
    #[inline(always)]
    fn as_own(self) -> Option<usize> {
        (!self.is_nothing() && !self.is_object()).then(|| self.0 as usize - 1)
    }
}
/// A value: a number, or a pointer to byte `v` of what it is `within`.
#[derive(Clone, Copy, Default)]
struct Cv {
    v: i64,
    within: Within,
    /// A bit for each byte that is not set; of a piece of a pointer the number of its first byte, plus 1.
    un: u8,
    /// Nobody may write through it: it comes from a `&x` with an `x` in which no cell is. `UNWRITABLE` says so.
    fixed: bool,
}
impl Cv {
    #[inline(always)]
    fn number(v: i64) -> Cv {
        Cv { v, within: Within::NOTHING, un: 0, fixed: false }
    }
    /// A pointer to the start of that.
    #[inline(always)]
    fn start_of(within: Within) -> Cv {
        Cv { v: 0, within, un: 0, fixed: false }
    }
    #[inline(always)]
    fn is_pointer(self) -> bool {
        !self.within.is_nothing()
    }
}
#[derive(Default)]
struct Mem {
    bytes: Vec<u8>,
    unset: Vec<bool>,       // of each byte
    relocs: Vec<(u32, Cv)>, // in the order of places
    pieces: Vec<(u32, Cv)>, // the bytes of pointers that are no longer whole, in that order too
    align: u32,
    id: u32,
    heap: Heap,
}
/// Is an object one that `const_allocate` has made?
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Heap {
    #[default]
    No,
    Allocated,
    /// And `const_make_global` was called for it.
    Global,
    /// It was, but is given back.
    Gone,
}
impl Mem {
    fn reloc(&self, at: usize) -> Result<usize, usize> {
        if self.relocs.last().is_none_or(|r| (r.0 as usize) < at) {
            Err(self.relocs.len())
        } else {
            self.relocs.binary_search_by_key(&at, |r| r.0 as usize)
        }
    }

    /// Which addresses have a byte in the `n` from `at` on.
    fn relocs_in(&self, at: usize, n: usize, pw: usize) -> std::ops::Range<usize> {
        if self.relocs.last().is_none_or(|r| r.0 as usize + pw <= at) {
            let e = self.relocs.len();
            return e..e;
        }
        self.relocs.partition_point(|r| r.0 as usize + pw <= at)
            ..self.relocs.partition_point(|r| (r.0 as usize) < at + n)
    }
    /// Which pieces are among the `n` bytes from `at` on.
    fn pieces_in(&self, at: usize, n: usize) -> std::ops::Range<usize> {
        self.pieces.partition_point(|x| (x.0 as usize) < at)..self.pieces.partition_point(|x| (x.0 as usize) < at + n)
    }
    /// The byte at `at`, if it is one of a pointer, as a piece.
    #[cold]
    fn piece(&self, at: usize, pw: usize) -> Option<Cv> {
        if let Some((o, v)) = self.relocs.get(self.relocs_in(at, 1, pw).start).filter(|r| r.0 as usize <= at) {
            return Some(Cv { un: (at - *o as usize) as u8 + 1, ..*v });
        }
        self.pieces
            .get(self.pieces_in(at, 1).start)
            .filter(|x| x.0 as usize == at)
            .map(|x| x.1)
    }
    /// The `n` bytes from `at` on are no part of a pointer any more: what is left of those that were there stays as
    /// pieces.
    #[cold]
    fn split(&mut self, at: usize, n: usize, pw: usize) {
        let l = self.pieces_in(at, n);
        self.pieces.drain(l);
        let l = self.relocs_in(at, n, pw);
        for (o, v) in self.relocs.drain(l).collect::<Vec<_>>() {
            for i in (0..pw).filter(|i| !(at..at + n).contains(&(o as usize + i))) {
                self.add_piece(o as usize + i, Cv { un: i as u8 + 1, ..v });
            }
        }
    }
    fn add_piece(&mut self, at: usize, v: Cv) {
        let i = self.pieces_in(at, 0).start;
        self.pieces.insert(i, (at as u32, v));
    }
    /// Writes a piece of `n` bytes. The last one that was missing makes the pointer whole again.
    #[cold]
    fn put_piece(&mut self, at: usize, n: usize, v: Cv, pw: usize) {
        let first = v.un as usize - 1;
        self.bytes[at..at + n].copy_from_slice(&v.v.to_le_bytes()[first..first + n]);
        self.unset[at..at + n].fill(false);
        for i in 0..n {
            self.add_piece(at + i, Cv { un: v.un + i as u8, ..v });
        }
        let Some(from) = at.checked_sub(first) else { return };
        let l = self.pieces_in(from, pw);
        if l.len() != pw
            || !self.pieces[l.clone()]
                .iter()
                .enumerate()
                .all(|(i, x)| (x.1.within, x.1.v, x.1.un as usize) == (v.within, v.v, i + 1))
        {
            return;
        }
        self.pieces.drain(l);
        let i = self.relocs_in(from, 0, 0).start;
        self.relocs.insert(i, (from as u32, Cv { un: 0, ..v }));
    }
}

thread_local! { static HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
// The constants that this thread is evaluating and whose types it has read. In `G::consts` nothing may change that
// others read meanwhile, not for a moment either.
thread_local! { static HEADS: RefCell<Vec<ConstId>> = const { RefCell::new(Vec::new()) }; }
struct Held(#[allow(dead_code)] crate::waits::Constants);
impl Drop for Held {
    fn drop(&mut self) {
        HELD.set(false);
    }
}
/// One thread at a time evaluates constants; what it evaluates may need others, and bodies that other threads read:
/// `waits.rs` says what happens then.
fn hold() -> Option<Held> {
    if HELD.get() {
        return None;
    }
    let l = crate::waits::Constants::take();
    HELD.set(true);
    crate::jitter::point("constants");
    Some(Held(l))
}
/// The IR of fn `f` for constants that call it. Under the lock.
fn read_for_constants(g: &'static G, f: FnId, wide: bool) -> &'static Kept {
    let mut fx = evaluator(g);
    (fx.wide, fx.cread) = (wide, true);
    crate::image::within(g, g.fns[f].module, || fx.func(f));
    fx.wide = false;
    // What it is comes from the body as others see it: its closures have other numbers there, but look the
    // same.
    let mut last = g.fns[f].opaques.get().filter(|_| fx.opqs);
    while let Some(it) = last {
        crate::instances::ask_own(g, it);
        last = g.atys[it].before();
    }
    let k = fx.b.keep(g);
    (fx.wide, fx.cread) = (false, false);
    done(fx);
    g.cbodies.lock().unwrap().insert((f.into(), wide), k);
    k
}
/// Makes sure that const `c` has its value or, with parameters, its IR. Any thread may ask, at any time: those of other
/// crates wait until then.
#[inline]
pub fn need(g: &G, c: ConstId) {
    if g.consts[c].state.get() != ValueIs::Known {
        make(g, c);
    }
}
/// Evaluates or reads something as the crate `owner`, for `g`, who sees to the values of the statics that it declares.
fn as_owner<R>(g: &G, owner: &'static G, f: impl FnOnce() -> R) -> R {
    let r = crate::image::at_home(f);
    let declared = std::mem::take(&mut *owner.declared.lock().unwrap());
    g.declared.lock().unwrap().extend(declared);
    r
}
#[cold]
fn make(g: &G, c: ConstId) {
    outer(g, || {
        // One with parameters has IR, which all programs share.
        if let (true, Some(owner)) = (g.consts[c].np != 0, crate::project::other_owner(g, c)) {
            // Whether code and IR of an image are right is for each crate to say. One that has taken a body from there
            // has to get the constants within it from there, too: they are in no text that could be read alone.
            if let Some(k) = g.old_ir(crate::pre::CONSTIR, c.bits()) {
                g.kbodies.row(c).set(k);
                return g.consts[c].state.set(ValueIs::Known);
            }
            return as_owner(g, owner, || make(owner, c));
        }
        crate::image::within(g, g.consts[c].module, || {
            if g.consts[c].np == 0 {
                eval(g, c);
            } else {
                build(g, c);
            }
        })
    })
}
/// Is this thread evaluating const `c`, of which it knows the type? A closure in there may name it.
pub fn within(g: &G, c: ConstId) -> bool {
    HELD.get() && g.consts[c].state.get() == ValueIs::Evaluating && HEADS.with(|h| h.borrow().contains(&c))
}
/// Evaluates something under the lock, and the statics whose addresses it took when nothing is being evaluated any
/// more: they may read what it was.
fn outer<R>(g: &G, f: impl FnOnce() -> R) -> R {
    let held = hold();
    let r = f();
    // Before that is known, types are being laid out that they may need. `all` comes later.
    if held.is_some() && g.ready.peek() == 3 {
        if ACTIVE.with(|a| a.borrow().is_empty()) {
            settle(g);
        } else {
            DUE.set(true);
        }
    }
    r
}
/// Gives a value to all statics that were only declared so far.
fn settle(g: &G) {
    loop {
        let l = std::mem::take(&mut *g.declared.lock().unwrap());
        if l.is_empty() {
            return;
        }
        for c in l {
            need(g, c);
        }
    }
}
thread_local! {
/// The last error was one of an initialiser that ran.
 static RAN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Has one failed that ran, since this was asked?
pub fn ran() -> bool {
    RAN.replace(false)
}
/// Evaluates const `c` of an impl. If that fails, only what uses it fails too.
fn quiet(g: &G, c: ConstId) {
    RAN.set(false);
    if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| eval(g, c))) {
        if !RAN.get() || !e.is::<CompileError>() {
            std::panic::resume_unwind(e);
        }
        RAN.set(false);
    }
}
/// While const `.1` is being evaluated: after an error it is as if nobody had asked.
struct Asked<'g>(&'g G, ConstId);
impl Drop for Asked<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() && self.0.consts[self.1].state.get() == ValueIs::Evaluating {
            self.0.consts[self.1].state.set(ValueIs::Unknown);
        }
    }
}
/// The values, or IR, of all constants of the crate. Serial.
pub fn all(g: &G) {
    let _held = hold();
    for c in g.own_consts() {
        // A `const {}` that was read in vain: what it is in has been read again.
        if g.consts[c].state.get() == ValueIs::Evaluating {
            continue;
        }
        let read = g.reading(|| {
            if g.consts[c].np != 0 {
                build(g, c);
            } else if g.consts[c].self_ty == Ty::NONE {
                eval(g, c);
            } else {
                quiet(g, c);
            }
        });
        if read.is_none() {
            g.lose_const(c);
        }
    }
    g.alone(|| settle(g));
}
/// Reads an initialiser, a second time if a local changed while an operand still referred to it, see `Fx::func`.
fn twice<R>(fx: &mut Fx, mut f: impl FnMut(&mut Fx) -> R) -> R {
    fx.retry(|fx| {
        fx.unfat();
        let mut r = f(fx);
        if fx.need_safe {
            fx.safe = true;
            r = f(fx);
        }
        r = fx.settle_fat(r, &mut f);
        fx.safe = false;
        r
    })
}
/// Reads const `c`, and gives its value if that is known now.
fn initial(g: &'static G, c: ConstId, fx: &mut Fx<'static>) -> Option<i64> {
    let kc = &g.consts[c];
    let v = twice(fx, |fx| {
        fx.lf = 0;
        kc.ty.set(head(g, fx, kc));
        HEADS.with(|h| h.borrow_mut().push(c));
        if fx.lf & 1 != 0 {
            g.note_life(LifeIn::Const, c.row());
        }
        if kc.import.is_some() {
            return None;
        }
        if kc.kind.is_static() {
            reserve(g, c);
        }
        if !fx.at_eq() {
            fail(fx.p, "expected `=`");
        }
        fx.p += 1;
        (fx.cmode, fx.kctx) = (true, true);
        let ty = if g.aliased.load(std::sync::atomic::Ordering::Relaxed) {
            let l = g.const_defs(c);
            if l.is_empty() {
                kc.ty.peek()
            } else {
                fx.hide_const(l, kc.ty.peek())
            }
        } else {
            kc.ty.peek()
        };
        if g.bck != 0 {
            fx.tl_const(c);
        }
        fx.const_init(ty)
    });
    HEADS.with(|h| h.borrow_mut().retain(|x| *x != c));
    v
}
/// Closure `x` is in const `c` of an image: has that read again, for its IR.
#[cold]
pub fn closure(g: &G, c: ConstId, x: CloId) {
    let g: &'static G = g.forever();
    outer(g, || {
        if g.clo_kept(x).is_some() {
            return;
        }
        if g.consts[c].np != 0 {
            return make(g, c);
        }
        crate::image::within(g, g.consts[c].module, || {
            let _reading = crate::pre::Reading::constant(g, c);
            let mut fx = evaluator(g);
            initial(g, c, &mut fx);
            fx.finish();
            done(fx);
        });
    });
}
/// The IR just made; with opaque types an instance of it, where they are what is behind them.
fn body<'b>(g: &G, opaque: bool, b: &'b mut Body) -> Ir<'b> {
    if !opaque {
        return b.ir();
    }
    shown(g, b)
}
fn shown(g: &G, b: &mut Body) -> Ir<'static> {
    // The next to use this one, perhaps for a closure, does not set it.
    b.late = true;
    let k = b.keep(g);
    b.late = false;
    let _shown = Shown(crate::glob::show(true));
    k.instance(g, g.intern_tuple(&[]), Box::leak(Box::default()))
}
pub struct Shown(pub bool);
impl Drop for Shown {
    fn drop(&mut self) {
        crate::glob::show(self.0);
    }
}
thread_local! { static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Does this thread run a constant?
pub fn busy() -> bool {
    BUSY.get()
}
pub fn eval(g: &G, c: ConstId) {
    let _reading = crate::pre::Reading::constant(g, c);
    let kc = &g.consts[c];
    if kc.state.get() == ValueIs::Evaluating {
        cycle(g, c);
    }
    if kc.state.get() == ValueIs::Known {
        return;
    }
    g.consts[c].state.set(ValueIs::Evaluating);
    let _shown = Shown(crate::glob::show(false));
    let _asked = Asked(g, c);
    let g: &'static G = g.forever();
    let mut fx = evaluator(g);
    let v = initial(g, c, &mut fx);
    let ty = kc.ty.peek();
    if kc.import.is_some() {
        if g.tok(fx.p) == k::EQ {
            fail(kc.tok - 1, "incorrect `static` inside `extern` block");
        }
        if g.no_size(ty) {
            fail(kc.tok + 1, "the size for values of the type of this static cannot be known at compilation time");
        }
        if let Err(e) = crate::glob::guard(|| g.layout(ty)) {
            if crate::glob::too_big(&e.msg) && !e.msg.starts_with("unsupported") {
                fail(crate::attr::head_of(g, kc.tok - 1), "extern static is too large for the target architecture");
            }
        }
        kc.obj.set(g.new_obj(Obj {
            unset: vec![],
            bytes: vec![],
            relocs: vec![],
            align: g.pw,
            cst: false,
            own: Some(c),
            var: true,
            val: false,
        }));
        // Every linker has one in each program or library, which tells it from others: whoever declares it means the
        // same. std (linux_like.rs) keeps to its own list of what to drop if there is none.
        if g.pw == 8 && g.link_name_of(kc) == "__dso_handle" {
            fill(
                g,
                kc.obj.peek(),
                Obj {
                    unset: vec![],
                    bytes: vec![0; 8],
                    relocs: vec![(0, crate::places::dso_handle(g), 0)],
                    align: 8,
                    cst: false,
                    own: Some(c),
                    var: true,
                    val: false,
                },
            );
        } else if crate::attr::bound(g, g.link_name_of(kc)).is_some() {
            kc.val.set(crate::attr::AT_BOUND);
            g.firsts.lock().unwrap().push((c, crate::attr::BOUND));
        } else {
            g.cells.lock().unwrap().push((kc.obj.peek(), c));
        }
    } else if kc.kind.is_static() && !g.no_size(ty) && !(g.aliased.load(Relaxed) && g.has_opaque(ty, 0)) {
        crate::glob::moved(0, || kc.tok - 1, || g.layout(ty));
    }
    if g.tok(fx.p) != k::SEMI {
        fail(fx.p, "expected `;`");
    }
    fx.finish();
    if fx.tl_on {
        fx.check_trail(fx.g.consts[c].name);
    }
    fx.const_drops(kc.tok);
    fx.publish();
    if kc.import.is_some() {
        g.consts[c].state.set(ValueIs::Known);
        done(fx);
        return;
    }
    let kd = g.layout(ty).kind;
    // The value may be known, but what was computed on the way can still fail.
    if fx.cmut {
        held_cell(g, kc);
    }
    if v.is_some() && fx.b.insts.iter().any(|i| i.op != op::NOP) {
        fx.store_init(ty);
        let o = run(
            g,
            &body(g, fx.opqs, &mut fx.b),
            &fx.marks,
            kc.tok,
            false,
            if kc.kind.is_static() { kc.obj.peek() } else { NONE },
        );
        valid(g, ty, o, kc.tok);
        if fx.cmut {
            legit(g, kc.kind, ty, o, kc.tok);
        }
    }
    if let (Some(v), true) = (v, kd != 0) {
        kc.scalar.set(true);
        kc.val.set(v);
        valid_num(g, ty, v, kc.tok);
        if kc.kind.is_static() {
            let n = 1usize << (kd & 3);
            fill(
                g,
                kc.obj.peek(),
                Obj {
                    unset: vec![],
                    bytes: v.to_le_bytes()[..n].to_vec(),
                    relocs: vec![],
                    align: n as u32,
                    cst: false,
                    own: Some(c),
                    var: true,
                    val: false,
                },
            );
        }
    } else {
        fx.store_init(ty);
        kc.obj.set(run(
            g,
            &body(g, fx.opqs, &mut fx.b),
            &fx.marks,
            kc.tok,
            !kc.kind.is_static(),
            if kc.kind.is_static() { kc.obj.peek() } else { NONE },
        ));
        valid(g, ty, kc.obj.peek(), kc.tok);
        if fx.cmut {
            legit(g, kc.kind, ty, kc.obj.peek(), kc.tok);
        }
        // A number is one, no matter how it came about: constants with parameters count on it.
        if !kc.kind.is_static() {
            let obj = kc.obj.peek();
            kc.holds.set(holds(g, ty, obj, 0));
            let (is_scalar, val) = scalar(g, obj, ty);
            kc.val.set(val);
            kc.scalar.set(is_scalar);
            if is_scalar {
                kc.obj.set(0);
            }
        }
    }
    g.consts[c].state.set(ValueIs::Known);
    done(fx);
}
const CELL_LENT: &str = "interior mutable shared borrows of temporaries that have their lifetime extended until the \
    end of the program are not allowed";
/// The `&` that begins the value of the constant whose name is before `tk`, if its value is a block that ends in that.
#[cold]
fn lent_at(g: &G, tk: u32) -> Option<u32> {
    let mut q = tk;
    while !matches!(g.tok(q).kind(), k::EQ | k::SEMI | k::EOF) {
        q += 1;
    }
    if g.tok(q + 1).kind() != k::LC {
        return None;
    }
    let at = crate::attr::start_of(g, q + 1 + g.tok(q + 1).payload());
    (g.tok(at) == k::AND).then_some(at)
}
/// Is `x` a type with a cell in it, whatever its parameters are?
fn holds_cell(g: &G, x: Def) -> bool {
    if dk(x) != d::TYPE || di(x) < t::NPRIM as usize {
        return false;
    }
    let (Tk::Struct(a) | Tk::Enum(a)) = g.tys[x.ty()] else {
        return false;
    };
    let np = g.adts[a].np as usize;
    g.cells(if np == 0 {
        x.ty()
    } else {
        g.intern_app(a, &vec![t::U8; np])
    })
}
/// `{ let mut a = Some(Cell::new(0)); a = None; &{a} }`: rustc goes by what `a` ever was, not by the value at the end.
#[cold]
fn held_cell(g: &G, c: &Konst) {
    if mods(c.ty.peek()) == 0 || {
        let (k, to) = g.deref(c.ty.peek());
        k != REF || !g.cells(to)
    } {
        return;
    }
    let Some(at) = lent_at(g, c.tok) else { return };
    if g.tok(at + 1).kind() != k::LC || g.tok(at + 2).kind() != k::IDENT {
        return;
    }
    let var = g.tok(at + 2);
    // Does `Cell::new(..)` begin at `q`?
    let cell = |q: u32| {
        g.tok(q).kind() == k::IDENT && g.tok(q + 1) == k::PATH && g.tok(q + 3).kind() == k::LP && {
            holds_cell(g, g.lookup(c.module, g.tok(q).payload(), 0))
        }
    };
    let mut q = c.tok;
    while g.tok(q).kind() != k::LC {
        q += 1;
    }
    q += 1;
    while q < at {
        let mut end = q;
        while end < at && g.tok(end) != k::SEMI {
            end = g.behind_tree(end);
        }
        let name = q + (g.tok(q) == kw(s::LET)) as u32 + (g.tok(q + 1) == kw(s::MUT)) as u32;
        if g.tok(name) == var && (q..end).any(cell) {
            fail(at, CELL_LENT);
        }
        q = end + 1;
    }
}
/// The value in `o` of a const or static (`kind`) must not contain a `&mut` or `*mut` to a temporary, but in a `static
/// mut`, and no `&` to one with a cell in it. (Of `*const T` nobody knows what was borrowed.)
#[cold]
#[inline(never)]
fn legit(g: &G, kind: ConstKind, ty: Ty, o: u32, tk: u32) {
    // `= &mut [];`, which is not promoted as it would be anywhere else.
    let empty = {
        let mut q = tk;
        while !matches!(g.tok(q).kind(), k::EQ | k::SEMI | k::EOF) {
            q += 1;
        }
        g.tok(q + 1) == k::AND && g.tok(q + 2) == kw(s::MUT) && g.tok(q + 3) == tok(k::LB, 1) && g.tok(q + 5) == k::SEMI
    };
    let (mut todo, mut seen) = (vec![(ty, o, 0u32, false)], std::collections::HashSet::new());
    while let Some((t, o, off, lent)) = todo.pop() {
        let ob = g.ob(o as usize);
        if lent && holds(g, t, o, off) & 1 != 0 {
            fail(lent_at(g, tk).unwrap_or(tk), CELL_LENT);
        }
        if mods(t) != 0 {
            let (k, to) = g.deref(t);
            let Some(r) = ob.reloc(off as usize) else { continue };
            let x = g.ob(r.1 as usize);
            if x.own.is_some() {
                continue;
            }
            // `&mut []` is one to nothing.
            let none = x.bytes.is_empty()
                && !empty
                && mods(to) == 0
                && to != t::UNIT
                && !matches!(g.itself(to), Some(Tk::Struct(_) | Tk::Tuple(..)));
            if kind != ConstKind::StaticMut && (k == MUTREF || k == MPTR) && !none {
                fail(
                    tk,
                    "mutable borrows of temporaries that have their lifetime extended until the end of the \
                    program are not allowed",
                );
            }
            if seen.insert((r.1, r.2, to)) {
                if let (Tk::Slice(el), z) = (g.kind(to), g.pw as usize) {
                    if mods(to) == 0 && g.layout(el).size != 0 {
                        let mut n = [0; 8];
                        n[..z].copy_from_slice(&ob.bytes[off as usize + z..off as usize + 2 * z]);
                        for i in 0..u64::from_le_bytes(n) as u32 {
                            todo.push((el, r.1, r.2 + i * g.layout(el).size, k == REF));
                        }
                        continue;
                    }
                }
                if to != t::STR {
                    todo.push((to, r.1, r.2, k == REF));
                }
            }
            continue;
        }
        if t.is_prim() || ob.relocs.is_empty() || g.is_union(t) {
            continue;
        }
        if let Some(Tk::Array(el, n)) = g.itself(t) {
            for i in 0..if g.layout(el).size == 0 {
                n.or_many().min(1)
            } else {
                n.known()
            } {
                todo.push((el, o, off + i * g.layout(el).size, false));
            }
            continue;
        }
        for (ft, at) in live(g, t, ob, off) {
            todo.push((ft, o, at, false));
        }
    }
}
pub const NO_OFFSET: &str = "`extern type` field does not have a known offset";
/// The value of type `ty` in `o`, and what it refers to, must be one that its type allows (E0080).
fn valid(g: &G, ty: Ty, o: u32, tk: u32) {
    valid_in(g, ty, g.ob(o as usize), tk)
}
/// The same for a scalar that is known without running anything.
#[inline]
fn valid_num(g: &G, ty: Ty, v: i64, tk: u32) {
    if !ty.is_prim() || ty == t::BOOL || ty == t::CHAR {
        valid_in(
            g,
            ty,
            &Obj {
                bytes: v.to_le_bytes().to_vec(),
                unset: vec![],
                relocs: vec![],
                align: 8,
                cst: true,
                own: None,
                var: false,
                val: true,
            },
            tk,
        );
    }
}
#[inline(never)]
fn valid_in(g: &G, ty: Ty, o: &Obj, tk: u32) {
    // What is behind an address without anything there: of size 0.
    let none = Obj {
        bytes: vec![],
        unset: vec![],
        relocs: vec![],
        align: 1,
        cst: true,
        own: None,
        var: false,
        val: true,
    };
    let (mut todo, mut seen) = (vec![(ty, o, 0u32, false, 0u64)], std::collections::HashSet::new());
    // `loose`: in a `ManuallyDrop`, where a reference may be to what is gone. `n`: the length of what has no size of
    // its own.
    while let Some((t, ob, off, loose, n)) = todo.pop() {
        let bad = |m: &str| -> ! {
            fail(tk, format!("constructing invalid value of type `{}`: encountered {m}", g.tyname(t)))
        };
        let unset = |n: u32, what: &str| {
            if ob.is_unset(off, n) {
                bad(&format!("uninitialized memory, but expected {what}"))
            }
        };
        let word = |off: u32, n: u32| {
            let mut x = [0; 8];
            x[..n as usize].copy_from_slice(&ob.bytes[off as usize..(off + n) as usize]);
            u64::from_le_bytes(x)
        };
        let rel = |off: u32| ob.reloc(off as usize);
        if mods(t) != 0 {
            let ((k, to), pw) = (g.deref(t), g.pw);
            let fat = g.is_fat(t);
            unset(if fat { 2 * pw } else { pw }, "a pointer");
            let object = fat && g.tail(to) == DYN_TAIL;
            if fat && !object && rel(off + pw).is_some() {
                bad("a pointer, but expected a length");
            }
            // Pointers need a vtable too.
            let vt = if object {
                match rel(off + pw) {
                    Some(&(_, x, 0)) if g.is_vtable(x, g.end_of(to)) => x,
                    _ => bad("a pointer, but expected a vtable pointer"),
                }
            } else {
                0
            };
            if k != REF && k != MUTREF {
                continue;
            }
            // Of an object: the number of its vtable.
            let (n, open) = if object {
                (vt as u64, true)
            } else if fat {
                (word(off + pw, pw), g.no_size(to))
            } else {
                (0, false)
            };
            // As in `about`: a length has a meaning only for what has no size.
            let mut align = g.about(intr::ALIGN as u32, to) as u32;
            let size = if object {
                let s;
                (align, s) = object_layout(g, to, vt);
                s as u128
            } else if open {
                (g.about(intr::PER as u32, to) as u128 * n as u128 + g.about(intr::FIXED as u32, to) as u128)
                    .next_multiple_of(align.max(1) as u128)
            } else {
                g.layout(to).size as u128
            };
            if size >= 1 << (8 * pw - 1) {
                bad("invalid reference metadata: slice is bigger than largest supported object");
            }
            let Some(&(_, x, at)) = rel(off) else {
                match word(off, pw) {
                    0 => bad("a null reference"),
                    v if size != 0 && !loose => bad(&format!("a dangling reference ({v:#x} has no provenance)")),
                    v if v % align.max(1) as u64 != 0 => bad("an unaligned reference"),
                    _ => {
                        if size == 0 {
                            todo.push((to, &none, 0, false, n));
                        }
                        continue;
                    }
                }
            };
            if !fat && g.thin_end(to).is_some() {
                fail(tk, NO_OFFSET);
            }
            let to_ob = g.ob(x as usize);
            // A static may not have its value yet, and is checked for itself.
            if let Some(own) = to_ob.own {
                let c = &g.consts[own];
                if !loose
                    && c.import.is_none()
                    && c.np == 0
                    && c.ty.peek() != Ty::NONE
                    && at as u128 + size > g.layout(c.ty.peek()).size as u128
                {
                    bad("a dangling reference (going beyond the bounds of its allocation)");
                }
                if !loose
                    && size != 0
                    && c.import.is_none()
                    && c.kind != ConstKind::StaticMut
                    && c.ty.peek() != Ty::NONE
                    && g.cells(to)
                    && !g.cells(c.ty.peek())
                {
                    bad("`UnsafeCell` in read-only memory");
                }
                continue;
            }
            if loose {
                continue;
            }
            if at as u128 + size > to_ob.bytes.len() as u128 {
                bad("a dangling reference (going beyond the bounds of its allocation)");
            }
            if at % align.max(1) != 0 {
                bad("an unaligned reference");
            }
            if size == 0 {
                todo.push((to, &none, 0, false, n));
            } else if seen.insert((x, at, to, n)) {
                todo.push((to, to_ob, at, false, n));
            }
            continue;
        }
        match t {
            t::UNIT => continue,
            t::STR => {
                if ob.is_unset(off, n as u32) {
                    bad("uninitialized data in str");
                }
                continue;
            }
            t::NEVER => bad("a value of the never type `!`"),
            t::BOOL => {
                unset(1, "a boolean");
                let v = word(off, 1);
                if v > 1 {
                    bad(&format!("{v:#04x}, but expected a boolean"));
                }
                continue;
            }
            t::CHAR => {
                unset(4, "a unicode scalar value");
                let v = word(off, 4);
                if char::from_u32(v as u32).is_none() {
                    bad(&format!(
                        "{v:#010x}, but expected a valid unicode scalar value (in `0..=0x10FFFF` but not in \
                        `0xD800..=0xDFFF`)"
                    ));
                }
                continue;
            }
            _ if t.is_prim() => {
                let n = g.layout(t).size;
                unset(n, "a number");
                if ob
                    .relocs
                    .get(ob.relocs.partition_point(|r| r.0 + g.pw <= off))
                    .is_some_and(|r| r.0 < off + n)
                {
                    fail(tk, "unable to turn pointer into integer");
                }
                continue;
            }
            _ => {}
        }
        match g.tys[t] {
            Tk::Array(el, n) => {
                let z = g.layout(el).size;
                if !n.is_zero() && !numbers(g, el, ob) {
                    for i in 0..if z == 0 { 1 } else { n.known() } {
                        todo.push((el, ob, off + i * z, loose, 0));
                    }
                }
            }
            Tk::Slice(el) => {
                let z = g.layout(el).size;
                if n != 0 && !numbers(g, el, ob) {
                    for i in 0..if z == 0 { 1 } else { n as u32 } {
                        todo.push((el, ob, off + i * z, loose, 0));
                    }
                }
            }
            // One from a library is checked there, and its type not known here.
            Tk::Dyn(..) => {
                if let Some(c) = g.vtable_of(n as u32) {
                    todo.push((c, ob, off, loose, 0));
                }
            }
            Tk::FnPtr(_, _) => {
                unset(g.pw, "a function pointer");
                if rel(off).is_none() {
                    let v = word(off, g.pw);
                    bad(&if v == 0 {
                        "a null function pointer".into()
                    } else {
                        format!("{v:#x}, but expected a function pointer")
                    });
                }
            }
            _ if g.is_union(t) => {}
            Tk::App(a, ..) if g.is_lang(a, La::MAYBE_UNINIT) => {}
            _ => {
                if let Some(a) = g.adt(t).filter(|a| a.is_enum()) {
                    if a.nvariants == 0 {
                        bad("a value of an uninhabited type");
                    }
                    if a.nvariants > 1 {
                        // The tag may be in a field, where an address says one of them as well.
                        let is = g.variant_of(t, |at, k| {
                            let (at, n) = (off + at, 1 << (k & 3));
                            if ob.is_unset(at, n) {
                                bad("uninitialized memory, but expected a valid enum tag");
                            }
                            if rel(at).is_some() {
                                None
                            } else {
                                Some(wrap(word(at, n) as i64, k))
                            }
                        });
                        if is.is_none() {
                            bad("no valid enum tag");
                        }
                    }
                }
                let loose = loose || matches!(g.itself(t), Some(Tk::App(a, ..)) if g.is_lang(a, La::MANUALLY));
                for (ft, mut at) in live(g, t, ob, off) {
                    // The place of an object depends on its alignment.
                    if n != 0 && mods(ft) == 0 && g.tail(ft) == DYN_TAIL {
                        at = off + (at - off).next_multiple_of(object_layout(g, ft, n as u32).0.min(g.packed(t)));
                    }
                    todo.push((ft, ob, at, loose, n));
                }
            }
        }
    }
}
/// The alignment and size of a value of type `t`, which ends in an object with vtable `vt`. The same as
/// `Fx::dyn_layout`.
#[cold]
fn object_layout(g: &G, t: Ty, vt: u32) -> (u32, u64) {
    if g.is_dyn(t) {
        let b = &g.ob(vt as usize).bytes;
        let at = |i: u32| {
            let mut x = [0; 8];
            let n = g.pw as usize;
            x[..n].copy_from_slice(&b[i as usize * n..(i as usize + 1) * n]);
            u64::from_le_bytes(x)
        };
        return (at(2) as u32, at(1));
    }
    let (i, n) = g.last_field(t);
    let (al, sz) = object_layout(g, n, vt);
    let end = al.min(g.packed(t));
    let al = end.max(g.layout(t).align());
    (al, ((g.field_off(t, i) as u64).next_multiple_of(end as u64) + sz).next_multiple_of(al as u64))
}
/// Is there nothing to say against any value of type `t` in `ob`: it is a number, all bytes are set, and none belongs
/// to an address?
fn numbers(g: &G, t: Ty, ob: &Obj) -> bool {
    ob.unset.is_empty()
        && ob.relocs.is_empty()
        && mods(t) == 0
        && match t {
            t::NEVER | t::BOOL | t::CHAR | t::STR => false,
            _ => t.is_prim() || matches!(g.itself(t), Some(Tk::Array(e, _)) if numbers(g, e, ob)),
        }
}
/// Which variant is at `off`.
fn variant(g: &G, t: Ty, ob: &Obj, off: u32) -> Option<u32> {
    g.variant_of(t, |at, k| {
        let at = off + at;
        if ob.reloc(at as usize).is_some() {
            return None;
        }
        let n = 1usize << (k & 3);
        let mut x = [0; 8];
        x[..n].copy_from_slice(&ob.bytes[at as usize..at as usize + n]);
        Some(wrap(i64::from_le_bytes(x), k))
    })
}
/// The types and places of the fields that the value of type `t` at `off` in `ob` has, of an enum those of its variant.
fn live(g: &G, t: Ty, ob: &Obj, off: u32) -> Vec<(Ty, u32)> {
    let is = if g.adt(t).is_some_and(|a| a.is_enum() && a.nvariants > 1) {
        variant(g, t, ob, off)
    } else {
        None
    };
    g.all_fields(t)
        .into_iter()
        .filter(|f| f.0 == NONE || is.is_none_or(|x| x == f.0))
        .map(|(_, i, ft)| (ft, off + g.field_off(t, i) as u32))
        .collect()
}
/// What is in the value of type `ty` at `off` in `o`, not what its type allows: 1 an `UnsafeCell`, 2 something that
/// needs drop. If neither, all uses can share it: `&NONE` is `'static`, also of an `Option<Cell<_>>`. rustc looks at
/// the expressions instead and knows less, but where it differs nobody can tell.
fn holds(g: &G, ty: Ty, o: u32, off: u32) -> u8 {
    let mut r = 0;
    seek(g, ty, g.ob(o as usize), off, &mut r);
    r
}
fn seek(g: &G, t: Ty, ob: &Obj, off: u32, r: &mut u8) {
    let m = g.cells(t) as u8 | (g.has_glue(t) as u8) << 1;
    if m & !*r == 0 {
        return;
    }
    match g.tys[t] {
        // What an element holds is decided by its bytes and addresses (a niche may be in one), so one like that before
        // it, without any, is not looked at.
        Tk::Array(el, n) => {
            let z = g.layout(el).size as usize;
            let at = |i: usize| off as usize + i * z;
            for i in 0..(if z == 0 { n.or_many().min(1) } else { n.known() }) as usize {
                if i == 0
                    || ob.bytes[at(i)..at(i + 1)] != ob.bytes[at(i - 1)..at(i)]
                    || ob
                        .relocs
                        .get(ob.relocs.partition_point(|x| (x.0 as usize) < at(i - 1)))
                        .is_some_and(|x| (x.0 as usize) < at(i + 1))
                {
                    seek(g, el, ob, at(i) as u32, r);
                    if m & !*r == 0 {
                        return;
                    }
                }
            }
            return;
        }
        Tk::App(a, ..) if g.is_lang(a, La::MAYBE_UNINIT) => {
            *r |= m;
            return;
        }
        _ if g.is_union(t) => {
            *r |= m;
            return;
        }
        Tk::App(a, ..) if g.is_lang(a, La::UNSAFE_CELL) => *r |= 1,
        _ => {
            if g.adt(t).is_some_and(|a| a.drop.is_some()) {
                *r |= 2;
            }
        }
    }
    for (ft, at) in live(g, t, ob, off) {
        seek(g, ft, ob, at, r);
    }
}
/// The object of a static, for its address: it need not have a value yet.
fn reserve(g: &G, c: ConstId) {
    let x = &g.consts[c];
    if x.obj.peek() == 0 {
        x.obj.set(g.new_obj(Obj {
            unset: vec![],
            bytes: vec![],
            relocs: vec![],
            align: 0,
            cst: false,
            own: Some(c),
            var: true,
            val: false,
        }));
    }
}
/// The place of the object is a new one: another thread may be looking at the old.
pub fn fill(g: &G, o: u32, x: Obj) {
    g.objs.row(o as usize).set(Box::leak(Box::new(x)));
}
/// Reads the type of static `c`, whose address another constant takes, and makes it an object. It gets a value when
/// that is read, or later, see `outer`.
pub fn declare(g: &G, c: ConstId) {
    if g.consts[c].state.get() == ValueIs::Known {
        return;
    }
    let _held = hold();
    let kc = &g.consts[c];
    if kc.obj.peek() != 0 {
        return;
    }
    let g: &'static G = g.forever();
    let cycle = || fail(kc.tok, format!("cycle while evaluating the type of static `{}`", g.name(kc.name)));
    if kc.state.get() != ValueIs::Unknown {
        cycle()
    }
    g.consts[c].state.set(ValueIs::Evaluating);
    let mut fx = evaluator(g);
    crate::image::within(g, kc.module, || kc.ty.set(head(g, &mut fx, kc)));
    g.consts[c].state.set(ValueIs::Unknown);
    reserve(g, c);
    g.declared.lock().unwrap().push(c);
    done(fx);
}
/// Is this thread evaluating const `c`?
pub fn active(g: &G, c: ConstId) -> bool {
    HELD.get() && g.consts[c].state.get() == ValueIs::Evaluating
}
/// The type of const `c`, which may be the one being evaluated: what a closure in it names is needed when that runs.
pub fn type_of(g: &G, c: ConstId) -> Ty {
    if g.consts[c].state.get() != ValueIs::Known {
        let _held = hold();
        let kc = &g.consts[c];
        if kc.state.get() == ValueIs::Unknown {
            let g: &'static G = g.forever();
            let mut fx = evaluator(g);
            // `ty` is still NONE, unless it was read before: then other threads may be looking at it
            g.consts[c].state.set(ValueIs::Evaluating);
            crate::image::within(g, kc.module, || kc.ty.set(head(g, &mut fx, kc)));
            g.consts[c].state.set(ValueIs::Unknown);
            done(fx);
        }
        if kc.ty.peek() == Ty::NONE {
            cycle(g, c);
        }
    }
    g.consts[c].ty.peek()
}
/// A parameter `T`, and the type that stands for it.
#[derive(Clone, Copy)]
pub struct TypeParam {
    pub name: u32,
    pub ty: Ty,
}
/// What a constant without a name may use of the item around it.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub self_ty: Ty,
    /// The trait of the impl, and its arguments.
    pub own: Option<TraitId>,
    pub owna: Ty,
    /// The type parameters in scope. Only the `n` of `[x; n]` may name them.
    pub params: &'a [TypeParam],
    /// What holds for these, with all that follows from it.
    pub bounds: &'a [Bound],
}
impl Around<'_> {
    fn of_type(self_ty: Ty) -> Self {
        Around { self_ty, own: None, owna: Ty::NONE, params: &[], bounds: &[] }
    }
}
/// Evaluates the expression at `p`, of scalar type `ty`, in the scope of an item. Returns the position after it, too.
pub fn anon(g: &G, p: u32, module: u32, around: Around, ty: Ty, one: bool) -> (i64, u32) {
    let (v, p) = anon128(g, p, module, around, ty, one);
    (v as i64, p)
}
pub fn anon128(g: &G, p: u32, module: u32, around: Around, ty: Ty, one: bool) -> (i128, u32) {
    let r = anon_obj(g, p, module, around, ty, one, true);
    let v = r.0.map(|v| v as i128).unwrap_or_else(|| {
        let o = g.ob(r.2 as usize);
        if wide::is_wide(ty) {
            return i128::from_le_bytes(o.bytes[..16].try_into().unwrap());
        }
        let (mut x, kd) = ([0u8; 8], g.layout(ty).kind);
        let n = 1 << (kd & 3);
        x[..n].copy_from_slice(&o.bytes[..n]);
        wrap(i64::from_le_bytes(x), kd) as i128
    });
    (v, r.1)
}
/// The number if it is known without running anything, or with `num` false always the object; and the token behind.
fn anon_obj(g: &G, p: u32, module: u32, around: Around, ty: Ty, one: bool, num: bool) -> (Option<i64>, u32, u32) {
    let _none = crate::pre::Reading::none();
    let _shown = Shown(crate::glob::show(false));
    let g: &'static G = g.forever();
    let mut fx = evaluator(g);
    let mut p1 = p;
    let v = twice(&mut fx, |fx| {
        fx.reset();
        if module < g.root.peek() {
            fx.drops_on();
        }
        (fx.p, fx.module, fx.cmode, fx.kctx, fx.inner) = (p, module, true, true, true);
        fx.enter_around(&around);
        let r = if one { fx.const_one(ty) } else { fx.const_init(ty) };
        p1 = fx.p;
        r
    });
    fx.finish();
    let v = v.filter(|_| num && fx.b.insts.iter().all(|i| i.op == op::NOP));
    let o = if v.is_some() {
        0
    } else {
        fx.store_init(ty);
        let o = outer(g, || run(g, &body(g, fx.opqs, &mut fx.b), &fx.marks, p, false, NONE));
        valid(g, ty, o, p);
        o
    };
    done(fx);
    (v, p1, o)
}
/// The constant argument at `p`, of a type that is no number: see `Fx::adt_const`.
#[cold]
pub fn anon_tree(g: &G, p: u32, module: u32, around: Around, ty: Ty, one: bool) -> Ty {
    let o = anon_obj(g, p, module, around, ty, one, false).2;
    tree(g, ty, g.ob(o as usize), 0, p, 0)
}
/// The value of an `i128` or `u128` that is a constant argument.
pub fn wide_of(g: &G, v: Ty) -> u128 {
    let Some(Tk::Val(_, a, b)) = g.itself(v) else {
        unreachable!()
    };
    g.num(Ty::of_bits(a)) as u64 as u128 | (g.num(Ty::of_bits(b)) as u64 as u128) << 64
}
/// The value of type `ty` at `off` as a constant argument.
fn tree(g: &G, ty: Ty, ob: &Obj, off: u32, tk: u32, deep: u32) -> Ty {
    if deep > 200 {
        fail(tk, "constant cannot be used as pattern: it contains itself, or is nested too deeply");
    }
    let word = |off: u32, n: usize| {
        let mut x = [0; 8];
        x[..n].copy_from_slice(&ob.bytes[off as usize..off as usize + n]);
        i64::from_le_bytes(x)
    };
    let list = |l: Vec<Ty>| g.intern(Tk::Val(ty, g.intern_tuple(&l).bits(), 0));
    if mods(ty) != 0 {
        let to = g.deref(ty).1;
        let el = if to == t::STR {
            t::U8
        } else if let (0, Tk::Slice(e)) = (mods(to), g.kind(to)) {
            e
        } else {
            Ty::NONE
        };
        let none = Obj {
            bytes: vec![],
            unset: vec![],
            relocs: vec![],
            align: 1,
            cst: true,
            own: None,
            var: false,
            val: true,
        };
        let (o, at) = match ob.reloc(off as usize) {
            Some(&(_, x, at)) => (g.ob(x as usize), at),
            None => (&none, 0),
        };
        if el == Ty::NONE {
            return list(vec![tree(g, to, o, at, tk, deep + 1)]);
        }
        let z = g.layout(el).size;
        return list(
            (0..word(off + g.pw, g.pw as usize) as u32)
                .map(|i| tree(g, el, o, at + i * z, tk, deep + 1))
                .collect(),
        );
    }
    if wide::is_wide(ty) {
        return g.val128(ty, word(off, 8) as u64 as u128 | (word(off + 8, 8) as u64 as u128) << 64);
    }
    let kd = g.layout(ty).kind;
    if (t::BOOL..t::STR).contains(&ty) || kd != 0 && mods(ty) == 0 && g.is_cenum(ty) {
        return g.val(ty, wrap(word(off, 1 << (kd & 3)), kd));
    }
    if let Some(Tk::Array(e, n)) = g.itself(ty) {
        let z = g.layout(e).size;
        return list((0..n.or_many()).map(|i| tree(g, e, ob, off + i * z, tk, deep + 1)).collect());
    }
    let a = g.adt(ty).filter(|a| a.is_enum());
    let is = a.map_or(NONE, |a| {
        if a.nvariants == 1 {
            a.variants
        } else {
            variant(g, ty, ob, off).unwrap()
        }
    });
    list(
        a.map(|_| g.val(t::U32, is as i64))
            .into_iter()
            .chain(
                g.all_fields(ty)
                    .into_iter()
                    .filter(|f| f.0 == is)
                    .map(|(_, f, t)| tree(g, t, ob, off + g.field_off(ty, f) as u32, tk, deep + 1)),
            )
            .collect(),
    )
}
/// See `G::disc`. Serial, like `fields`: later on all are known.
#[cold]
pub fn disc(g: &G, v: usize) -> i64 {
    if g.variants[v].state.peek() == DiscIs::KnownWide {
        return mixed(wide_of(g, Ty::of_bits(g.variants[v].disc.peek() as u32)) as i128);
    }
    let a = g.adts[g.variants[v].adt];
    let cycle = |v: usize| {
        fail(
            g.variants[v].tok.max(a.tok),
            format!(
                "cycle detected when evaluating the discriminant of `{}::{}`",
                g.name(a.name),
                g.name(g.variants[v].name)
            ),
        )
    };
    let ty = a.int_type().unwrap_or(t::ISIZE);
    // The last one at or before `v` that is known or written.
    let mut i = v;
    let wide = wide::is_wide(ty);
    let give = |v: usize, d: i128| {
        let x = &g.variants[v];
        let (disc, state) = if wide {
            (g.val128(ty, d as u128).bits() as i64, DiscIs::KnownWide)
        } else {
            (d as i64, DiscIs::Known)
        };
        x.disc.set(disc);
        x.state.set(state);
    };
    while !g.variants[i].state.peek().is_known() && g.variants[i].tok == 0 && i > a.variants as usize {
        i -= 1;
    }
    let x = &g.variants[i];
    if x.state.peek() == DiscIs::Evaluating {
        cycle(i);
    }
    if x.state.peek() == DiscIs::Unknown && x.tok != 0 {
        x.state.set(DiscIs::Evaluating);
        let (d, p) = anon128(g, x.tok, a.module, Around::of_type(a.ty), ty, false);
        if g.tok(p) != k::COMMA && g.tok(p).kind() != k::RC {
            fail(p, "expected one of `,` or `}`");
        }
        give(i, d);
    }
    if !x.state.peek().is_known() {
        give(i, 0);
    }
    let (mut d, top) = (
        g.disc128(i),
        if wide {
            if ty == t::I128 {
                i128::MAX
            } else {
                -1
            }
        } else {
            let kd = g.layout(ty).kind;
            let n = 8 << (kd & 3);
            (if kd & 4 != 0 {
                i64::MAX >> (64 - n)
            } else {
                (u64::MAX >> (64 - n)) as i64
            }) as i128
        },
    );
    for j in i + 1..=v {
        if d == top {
            fail(crate::attr::variant_at(g, &a, j as u32 - a.variants), "enum discriminant overflowed");
        }
        d = if wide {
            d.wrapping_add(1)
        } else {
            (d as i64).wrapping_add(1) as i128
        };
        give(j, d);
    }
    if wide {
        mixed(d)
    } else {
        d as i64
    }
}
/// Reads the signature of `f`, for a constant that comes before all are read. That happens again later, with the same
/// result.
#[cold]
pub fn early_sig(g: &G, f: FnId) {
    if f < g.base.fns.max(NBF) {
        return;
    }
    thread_local! { static BUSY: RefCell<Vec<FnId>> = const { RefCell::new(Vec::new()) }; }
    if BUSY.with(|b| b.borrow().contains(&f)) {
        BUSY.with(|b| b.borrow_mut().clear());
        fail(g.fns[f].sig, format!("cycle detected when computing the signature of `{}`", g.name(g.fns[f].name)));
    }
    BUSY.with(|b| b.borrow_mut().push(f));
    let g: &'static G = g.forever();
    let mut fx = evaluator(g);
    crate::image::within(g, g.fns[f].module, || crate::decls::sig_batch(g, &mut fx, f.run(1), false));
    BUSY.with(|b| b.borrow_mut().pop());
    done(fx);
}
/// Reads the fields of `adt`, unless that is done. Serial until all are read.
#[inline]
pub fn fields(g: &G, adt: AdtId) {
    if g.adts[adt].state != FieldsAre::Read {
        read_fields(g, adt);
    }
}
/// The length of an array in `a`, which is being read, needs `a`.
#[cold]
fn cyclic(g: &G, a: &Adt) -> ! {
    let mut q = a.tok;
    while !matches!(g.tok(q).kind(), k::LC | k::LP | k::SEMI) {
        q += 1;
    }
    let end = q + if g.tok(q) == k::SEMI { 0 } else { g.tok(q).payload() };
    // The `[` around, or 0.
    let mut len = 0;
    while q < end {
        let t = g.tok(q);
        if t.kind() == k::LB {
            len = q + t.payload();
        }
        if q < len && t.payload() == a.name && t.kind() == k::IDENT {
            fail(q, "cycle detected when evaluating type-level constant");
        }
        q += 1;
    }
    fail(a.tok, format!("cycle detected when computing the fields of `{}`", g.name(a.name)))
}
#[inline(never)]
fn read_fields(g: &G, adt: AdtId) {
    let x = g.adts.at(adt);
    let a = *x;
    if a.state == FieldsAre::Reading {
        cyclic(g, &a);
    }
    x.state = FieldsAre::Reading;
    let g: &'static G = g.forever();
    let mut fx = evaluator(g);
    // Those of all variants, in one range of `G::fields`. Others may be read in between.
    let mut l: Vec<Field> = vec![];
    if a.gt != 0 {
        fx.enter_adt(&a);
    }
    (fx.lf, fx.forever) = (0, false);
    let mut list = |mut p: u32, kind: Form| -> (u32, u32) {
        let first = l.len();
        if kind == Form::Unit {
            return (first as u32, 0);
        }
        let end = p + g.tok(p).payload();
        p += 1;
        while p < end {
            p = g.present(p, end, |q| g.skip_field(q, end));
            if p >= end {
                break;
            }
            // Fields of variants are as visible as the enum.
            let vis = if !a.is_enum() {
                crate::collect::vis_at(g, a.module, &mut p)
            } else if g.tok(p) == kw(s::PUB) {
                crate::definitions::no_visibility(g, p, crate::definitions::OF_ENUM)
            } else {
                0
            };
            let name = if kind == Form::Named {
                if g.tok(p).kind() != k::IDENT || g.tok(p + 1) != k::COLON {
                    fail(p, "expected field");
                }
                p += 2;
                g.tok(p - 2).payload()
            } else {
                (l.len() - first) as u32
            };
            if a.gt == 0 {
                fx.reset_sig();
                fx.wh = a.wh;
            }
            (fx.p, fx.module, fx.self_ty) = (p, a.module, if a.gt == 0 { a.ty } else { fx.self_ty });
            let ty = fx.ty_unsized();
            // What a struct of another type ends in is known with its fields.
            let last = !a.is_enum() && a.repr & crate::attr::UNION == 0 && (fx.p >= end || fx.p + 1 >= end);
            if let (true, 0, Tk::App(d, ..) | Tk::Struct(d)) = (
                !ty.is_prim() && !ty.is_local(),
                mods(ty),
                if mods(ty) == 0 && !ty.is_local() {
                    g.tys[ty]
                } else {
                    Tk::Prim
                },
            ) {
                if g.adts[d].state == FieldsAre::Unread && !g.adts[d].is_enum() {
                    self::fields(g, d);
                }
            }
            if !last && fx.lacking(ty) {
                fx.no_size(ty, p);
            }
            let e = if !last && !ty.is_prim() && mods(ty) == 0 && !ty.is_local() && g.tail(ty) == OPEN_TAIL {
                g.tail_type(ty)
            } else {
                ty
            };
            if e.is_param()
                && !last
                && fx.relaxed(adt, e.param_number())
                && !g.asks_size(e, g.bounds.slice(a.b0 as usize, a.nb as usize))
            {
                fx.no_size(ty, p);
            }
            if kind == Form::Named && l[first..].iter().any(|f| f.name == name) {
                fail(p - 2, format!("field `{}` is already declared", g.name(name)));
            }
            let leak = g.hidden(ty, if a.is_enum() { a.vis } else { vis }).is_some();
            l.push(Field { name, ty, off: Told::new(0), vis: vis | if leak { LEAK } else { 0 } });
            p = fx.p;
            if p < end {
                if g.tok(p) != k::COMMA {
                    fail(
                        p,
                        if g.tok(p) == k::EQ {
                            "default values on fields are experimental"
                        } else {
                            "expected `,`"
                        },
                    );
                }
                p += 1;
            }
        }
        (first as u32, (l.len() - first) as u32)
    };
    if !a.is_enum() {
        (x.fields, x.nfields) = list(a.tok, a.kind);
    } else {
        let mut p = a.tok + 1;
        for v in a.variants..a.variants + a.nvariants {
            p = g.present(p, NONE, |q| g.skip_variant(q)) + 1;
            let v = g.variants.at(v as usize);
            (v.fields, v.nfields) = list(p, v.kind);
            if v.kind != Form::Unit {
                p += g.tok(p).payload() + 1;
            }
            if v.tok != 0 {
                p = g.skip_expr(p + 1);
            }
            p += 1;
        }
    }
    if fx.lf != 0 || a.lt != 0 {
        g.note_life(LifeIn::Adt, adt.row());
    }
    x.forever = fx.forever;
    let f0 = g.fields.extend(&l);
    (x.f0, x.nf) = (f0, l.len() as u32);
    x.fields += f0;
    if let (true, Some(f)) = (!a.is_enum(), l.last()) {
        x.tail = tail(g, &a, adt, f.ty, &fx);
    }
    if a.is_enum() {
        for v in a.variants..a.variants + a.nvariants {
            g.variants.at(v as usize).fields += f0;
        }
    }
    x.state = FieldsAre::Read;
    done(fx);
}
/// Which fields, in the order of `G::fields`, have a type that `derive(PartialEq)` takes for a number: it goes by the
/// name that is written, behind references.
#[cold]
pub fn scalars(g: &G, a: &Adt) -> Vec<bool> {
    let mut l = vec![];
    let mut list = |mut p: u32, kind: Form| {
        if kind == Form::Unit {
            return;
        }
        let end = p + g.tok(p).payload();
        p += 1;
        while p < end {
            p = g.present(p, end, |q| g.skip_field(q, end));
            if p >= end {
                break;
            }
            let next = g.skip_field(p, end);
            if !a.is_enum() {
                crate::collect::past_vis(g, &mut p);
            }
            if kind == Form::Named {
                p += 2;
            }
            loop {
                p += match g.tok(p).kind() {
                    k::AND | k::ANDAND | k::LIFE | k::NTO => 1,
                    k::STAR => 2,
                    _ if g.tok(p) == kw(s::MUT) => 1,
                    _ => break,
                };
            }
            let t = g.tok(p);
            l.push(
                t == tok(k::LP, 1)
                    || t.kind() == k::IDENT
                        && !matches!(g.tok(p + 1).kind(), k::PATH | k::LT | k::SHL)
                        && (matches!(
                            t.payload(),
                            s::BOOL
                                | s::TCHAR
                                | s::I8
                                | s::I16
                                | s::I32
                                | s::I64
                                | s::I128
                                | s::U8
                                | s::U16
                                | s::U32
                                | s::U64
                                | s::U128
                                | s::F32
                                | s::F64
                        ) || matches!(g.name(t.payload()), "f16" | "f128")),
            );
            p = next;
        }
    };
    if !a.is_enum() {
        list(a.tok, a.kind);
        return l;
    }
    let mut p = a.tok + 1;
    for v in a.variants..a.variants + a.nvariants {
        p = g.present(p, NONE, |q| g.skip_variant(q)) + 1;
        let v = &g.variants[v as usize];
        list(p, v.kind);
        if v.kind != Form::Unit {
            p += g.tok(p).payload() + 1;
        }
        if v.tok != 0 {
            p = g.skip_expr(p + 1);
        }
        p += 1;
    }
    l
}
/// What a struct ends in whose last field has type `t`: see `Adt::tail`.
fn tail(g: &G, a: &Adt, adt: AdtId, mut t: Ty, fx: &Fx) -> Ty {
    loop {
        if mods(t) != 0 || t < t::STR || t.is_local() {
            return t::UNIT;
        }
        match g.tys[t] {
            _ if t == t::STR => return t,
            Tk::Slice(_) | Tk::Dyn(..) => return t,
            Tk::Struct(d) if g.adts[d].repr & crate::attr::FOREIGN != 0 => return t,
            Tk::Param(i) => {
                return if fx.relaxed(adt, i) && !g.asks_size(t, g.bounds.slice(a.b0 as usize, a.nb as usize)) {
                    t
                } else {
                    t::UNIT
                }
            }
            Tk::Proj(..) => {
                return if g.open_proj(t) && !g.asks_size(t, g.bounds.slice(a.b0 as usize, a.nb as usize)) {
                    t
                } else {
                    t::UNIT
                }
            }
            _ => t = g.tail_type(t),
        }
    }
}
/// Enters the scope of a const and reads its type.
fn head(g: &G, fx: &mut Fx, kc: &Konst) -> Ty {
    fx.enter_const(kc);
    if g.tok(fx.p) != k::COLON {
        fail(fx.p, "expected `:`");
    }
    fx.p += 1;
    let ty = if kc.import.is_some() { fx.ty_unsized() } else { fx.ty() };
    fx.no_code();
    ty
}
/// Checks a const that has parameters, and keeps its IR for the instances. Serial.
pub fn build(g: &G, c: ConstId) {
    let _shown = Shown(crate::glob::show(false));
    let _reading = crate::pre::Reading::constant(g, c);
    let kc = &g.consts[c];
    if kc.state.get() != ValueIs::Unknown {
        return;
    }
    if let Some(k) = g.old_ir(crate::pre::CONSTIR, c.bits()) {
        g.kbodies.row(c).set(k);
        g.consts[c].state.set(ValueIs::Known);
        return;
    }
    let g: &'static G = g.forever();
    let mut fx = evaluator(g);
    let mut has = false;
    twice(&mut fx, |fx| {
        kc.ty.set(head(g, fx, kc));
        if kc.home.as_trait().is_some() {
            fx.open_const(kc.home.expect_trait(), kc.ty.peek(), kc.tok + 1);
        }
        // Before its IR is there: it may name itself, which shows when it gets a value.
        g.consts[c].state.set(ValueIs::Evaluating);
        has = fx.at_eq();
        if has {
            fx.p += 1;
            (fx.cmode, fx.kctx) = (true, true);
            if g.bck != 0 {
                fx.tl_const(c);
            }
            fx.const_init(kc.ty.peek());
        }
    });
    if has {
        if g.tok(fx.p) != k::SEMI {
            fail(fx.p, "expected `;`");
        }
        fx.finish();
        if fx.tl_on {
            fx.check_trail(fx.g.consts[c].name);
        }
        fx.const_drops(kc.tok);
        fx.store_init(kc.ty.peek());
        g.kbodies.row(c).set(fx.b.keep(g));
    } else if kc.home.as_trait().is_none() || g.tok(fx.p) != k::SEMI {
        fail(fx.p, "expected `=`");
    }
    g.consts[c].state.set(ValueIs::Known);
    done(fx);
}

fn cycle(g: &G, c: ConstId) -> ! {
    let k = &g.consts[c];
    let word = if g.tok(k.tok - 1).kind() == crate::lex::k::KW {
        k.tok - 1
    } else {
        k.tok
    };
    let msg = format!("cycle detected when checking if `{}` is a trivial const", g.name(k.name));
    CompileError::new(word, msg).with_code(391).raise()
}
thread_local! { static ACTIVE: RefCell<Vec<(ConstId, Ty)>> = const { RefCell::new(Vec::new()) }; }
/// In place of a const: the value of a const parameter, for which `args` stands.
pub const CPAR: ConstId = ConstId::at(NONE);
/// The same for the halves of an `i128` or `u128`.
pub const CPAR_LO: ConstId = ConstId::at(NONE - 1);
pub const CPAR_HI: ConstId = ConstId::at(NONE - 2);
// Statics are to get their values when this thread evaluates nothing any more.
thread_local! { static DUE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// The value of const `c` for concrete arguments, as an index in `kinsts`. Any thread may ask, and evaluates it without
/// waiting for others that do the same: the first value is taken.
pub fn inst(g: &G, c: ConstId, args: Ty) -> u32 {
    let h = crate::util::mix((c.bits() as u64) << 32 | args.bits() as u64, 0x9E37_79B9_7F4A_7C15);
    let eq = |i: u32| {
        let x = &g.kinsts[i as usize];
        (x.c, x.args) == (c, args)
    };
    if let Some(i) = g.kmap.find(h, eq) {
        return i;
    }
    let depth = ACTIVE.with(|a| a.borrow().len());
    let i = crate::fail::explained(|| inst1(g, c, args, h, depth), |error| with_instance(g, c, args, error));
    if depth == 0 && DUE.replace(false) {
        later(g);
    }
    i
}
/// `error` came up in the evaluation of `c` for `args`: if it is in the text of that, it is told which one it was.
#[cold]
fn with_instance(g: &G, c: ConstId, args: Ty, error: CompileError) -> CompileError {
    let of = &g.consts[c];
    let is_said = error.more.as_ref().is_some_and(|more| !more.label.is_empty());
    if args == Ty::NONE {
        // One without arguments is found by its text.
        return error;
    }
    let given = g.tuple_of(args);
    if is_said || given.is_empty() || !error.has_code("E0080") || !g.own(of.tok) {
        return error;
    }
    let end = crate::fail::unless_wrong(|| g.skip_item(crate::attr::head_of(g, of.tok - 1)));
    if !end.is_some_and(|end| (of.tok..end).contains(&error.tok)) {
        return error;
    }
    let (tr, of_trait) = if let Some(tr) = of.home.as_trait() {
        (Some(tr), given.to_vec())
    } else if of.home.is_impl() {
        let im = &g.timpls[of.home.expect_impl()];
        let types = g.trargs(im.tr, &im.args).iter();
        (Some(im.tr), types.map(|ty| g.subst(*ty, given)).collect())
    } else if of.self_ty == Ty::NONE {
        // `const { .. }` in a fn with parameters: it has no name.
        return error;
    } else {
        (None, vec![g.subst(of.self_ty, given)])
    };
    let name = crate::typenames::telling(|| {
        let me = g.tyname(of_trait[0]);
        let Some(tr) = tr else {
            return match me.split_once('<') {
                Some((name, arguments)) => format!("{name}::<{arguments}"),
                None => me,
            };
        };
        let written = g.written_args(tr, of_trait[0], &of_trait[1..]);
        let names: Vec<String> = written.iter().map(|ty| g.tyname(*ty)).collect();
        format!("<{me} as {}{}>", g.name(g.traits[tr].name), crate::wording::listed(&names))
    });
    error.label(format!("evaluation of `{name}::{}` failed here", g.name(of.name)))
}
fn inst1(g: &G, c: ConstId, args: Ty, h: u64, depth: usize) -> u32 {
    let _none = crate::pre::Reading::none();
    let eq = |i: u32| {
        let x = &g.kinsts[i as usize];
        (x.c, x.args) == (c, args)
    };
    let add = |r: KInst| g.kmap.get(h, eq, || g.kinsts.add(r));
    if depth > 2 * g.deep() as usize || ACTIVE.with(|a| a.borrow().contains(&(c, args))) {
        cycle(g, c);
    }
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            ACTIVE.with(|a| a.borrow_mut().pop());
        }
    }
    ACTIVE.with(|a| a.borrow_mut().push((c, args)));
    let _pop = Pop;
    let mut r = KInst { c, args, scalar: false, over: false, holds: 0, val: 0, obj: Told::new(0) };
    if let (true, Tk::Val(ty, _, _)) = (c == CPAR, g.tys[args]) {
        if !(t::BOOL..t::STR).contains(&ty) && !(mods(ty) == 0 && g.is_cenum(ty) && g.layout(ty).kind != 0) {
            return outer(g, || {
                if let Some(i) = g.kmap.find(h, eq) {
                    return i;
                }
                let g: &'static G = g.forever();
                let mut fx = evaluator(g);
                let _none = crate::pre::Reading::none();
                fx.whole_tree(ty, args);
                fx.finish();
                r.obj.put(run(g, &body(g, fx.opqs, &mut fx.b), &fx.marks, 0, false, NONE));
                done(fx);
                add(r)
            });
        }
    }
    if c >= CPAR_HI {
        let half = match g.tys[args] {
            Tk::Val(_, lo, _) if c == CPAR_LO => lo,
            Tk::Val(_, _, hi) if c == CPAR_HI => hi,
            _ => args.bits(),
        };
        (r.scalar, r.val) = (true, g.num(Ty::of_bits(half)));
        return add(r);
    }
    let (c2, a2) = g.resolve_const(c, args);
    let k2 = &g.consts[c2];
    if k2.np == 0 {
        need(g, c2);
        let k2 = &g.consts[c2];
        r.obj.put(k2.obj.peek());
        (r.scalar, r.val, r.holds, r.over) =
            (k2.scalar.peek(), k2.val.peek(), k2.holds.peek(), k2.name == s::REF && k2.vis.peek() != 0);
    } else if (c2, a2) != (c, args) {
        let x = g.kinsts[inst(g, c2, a2) as usize].clone();
        (r.scalar, r.val, r.obj, r.holds) = (x.scalar, x.val, x.obj, x.holds);
    } else {
        need(g, c);
        if g.consts[c].state.get() != ValueIs::Known {
            cycle(g, c);
        }
        let Some(Tk::Tuple(s)) = g.itself(args) else {
            unreachable!()
        };
        let mut own = Own::default();
        let l = g.list(s);
        let Some(body) = g.kbodies.row(c).get() else {
            // One of a trait whose impl lacks it, which has been told: this only follows from that.
            fail(k2.tok, format!("no value for a constant of `{}`", crate::lenient::WRONG));
        };
        let b = body.instance(g, args, &mut own);
        let ty = g.subst(g.consts[c].ty.peek(), l);
        let same = if ty == g.consts[c].ty.peek() {
            depends(g, &b).map(|n| (c, n))
        } else {
            None
        };
        // The first with these numbers has the object for all.
        if let Some(n) = &same {
            if let Some(i) = g.cnums.lock().unwrap().get(n) {
                return add(KInst { c, args, ..g.kinsts[*i as usize].clone() });
            }
        }
        DUE.set(true);
        let (obj, over) = run1(g, &b, &[], k2.tok, true, NONE, promoted(g, c));
        valid(g, ty, obj, k2.tok);
        (r.scalar, r.val) = scalar(g, obj, ty);
        r.holds = holds(g, ty, obj, 0);
        r.over = over;
        r.obj.put(obj);
        let Some(n) = same else { return add(r) };
        use std::collections::hash_map::Entry;
        return match g.cnums.lock().unwrap().entry(n) {
            Entry::Occupied(e) => add(KInst { c, args, ..g.kinsts[*e.get() as usize].clone() }),
            Entry::Vacant(e) => *e.insert(add(r)),
        };
    }
    add(r)
}
/// The instance of const `c` for `args`, which have type parameters in them, if its value has nothing to do with these.
#[cold]
pub fn for_all(g: &G, c: ConstId, args: Ty) -> Option<u32> {
    let k = &g.consts[c];
    let c = if k.home.as_trait().is_none() {
        c
    } else {
        // The only impl of the trait is for all types.
        let mut l = g.impls_of(k.home.expect_trait()).into_iter();
        let (Some(i), None) = (l.next(), l.next()) else {
            return None;
        };
        let x = &g.timpls[i];
        if x.args != t::PARAM0 || x.np != 1 || k.np != 1 {
            return None;
        }
        match g.iitems[(x.items + g.iitem(c.def(), k.home.expect_trait())) as usize] {
            ImplItem::NONE => return None,
            m => ConstId::of(m.def()),
        }
    };
    need(g, c);
    let k = &g.consts[c];
    if k.np == 0 {
        return Some(inst(g, c, args));
    }
    if g.consts[c].state.get() != ValueIs::Known || g.hasp(k.ty.peek()) {
        return None;
    }
    let mut own = Own::default();
    let b = g.kbodies.row(c).get()?.instance(g, args, &mut own);
    let on = |t: Ty| t != Ty::NONE && t.is_local();
    (!b.insts
        .iter()
        .any(|i| on(i.ty) || matches!(i.op, op::SIZEOF | op::ACONST) && on(Ty::of_bits(i.b)))
        && depends(g, &b).is_some())
    .then(|| inst(g, c, args))
}
/// The numbers that this instance of a constant's body depends on, if its parameters reach it in no other way: sizes
/// and the like of types, other constants. The library has a `Layout` for each type: it is evaluated once for each size
/// and alignment.
fn depends(g: &G, b: &Ir) -> Option<Vec<i64>> {
    let on = |t: Ty| t != Ty::NONE && t.is_local();
    if on(b.ret)
        || b.locals.iter().any(|l| on(l.ty))
        || b.gcalls.iter().any(|c| on(Ty::of_bits(c.1)))
        || b.paths.iter().any(|p| on(p.ty))
        || b.nodes.iter().any(|n| on(n.ty))
    {
        return None;
    }
    let (mut r, mut jumps) = (vec![], false);
    for i in b.insts {
        match i.op {
            // What is perhaps never reached is not asked for.
            op::SIZEOF if on(i.ty) && !jumps => r.push(g.about(i.a, res(g, b.ltres, i.ty))),
            op::ACONST if on(Ty::of_bits(i.b)) && !on(i.ty) && !jumps => {
                let k = &g.kinsts[inst(g, ConstId::at(i.a), res(g, b.ltres, Ty::of_bits(i.b))) as usize];
                if !k.scalar {
                    return None;
                }
                r.push(k.val);
            }
            op::CALLG => {
                let x = i.b as usize;
                let n = (b.extra[x] & NARGS) as usize;
                if on(i.ty) || b.extra[x + 2 + n..x + 2 + 2 * n].iter().any(|t| on(Ty::of_bits(*t))) {
                    return None;
                }
            }
            op::FILL => return None,
            op::BRF | op::BRT | op::JMP | op::RET => jumps = true,
            _ => {
                if on(i.ty) || matches!(i.op, op::CAST | op::ACONST | op::ACADDR | op::FNADDR) && on(Ty::of_bits(i.b)) {
                    return None;
                }
            }
        }
    }
    Some(r)
}
/// Is this in compiler_builtins? Its routines are not `const`, but operators on `f128` are.
fn routine(g: &G, tok: u32) -> bool {
    g.crate_at(tok).name == "compiler_builtins"
}
/// Runs the body of const `c`, a block in a fn without type parameters. No other thread knows it, so this one takes the
/// lock only for what it refers to.
pub fn settle_value(g: &G, c: ConstId, b: &mut Body, cmut: bool, late: bool) {
    let k = &g.consts[c];
    let ir = if late { shown(g, b) } else { b.ir() };
    let (obj, over) = run1(g, &ir, &[], k.tok, true, NONE, promoted(g, c));
    later(g);
    if over {
        k.vis.set(1);
    }
    valid(g, k.ty.peek(), obj, k.tok);
    if cmut {
        legit(g, ConstKind::Const, k.ty.peek(), obj, k.tok);
    }
    let (is_scalar, val) = scalar(g, obj, k.ty.peek());
    k.obj.set(obj);
    k.val.set(val);
    k.holds.set(holds(g, k.ty.peek(), obj, 0));
    k.scalar.set(is_scalar);
}
/// After constants in a body were read that nobody evaluates yet: see `outer`.
pub fn later(g: &G) {
    if !g.declared.lock().unwrap().is_empty() {
        outer(g, || ());
    }
}
/// The value in an object if it is a number: no address is in it.
fn scalar(g: &G, obj: u32, ty: Ty) -> (bool, i64) {
    let (o, kd) = (g.ob(obj as usize), g.layout(ty).kind);
    if !o.relocs.is_empty() && is_int(ty) {
        fail(0, "unable to turn pointer into integer");
    }
    if kd == 0 || !o.relocs.is_empty() {
        return (false, 0);
    }
    let mut x = [0u8; 8];
    let n = 1 << (kd & 3);
    x[..n].copy_from_slice(&o.bytes[..n]);
    (true, wrap(i64::from_le_bytes(x), kd))
}
/// The object with the value of `kinsts[i]`.
pub fn obj(g: &G, i: u32) -> u32 {
    // Made later than the rest of the entry, so other threads may be looking.
    let o = &g.kinsts[i as usize].obj;
    if o.get() == 0 {
        let _held = hold();
        // Only a scalar has none.
        if o.peek() == 0 {
            o.set(g.new_obj(Obj {
                unset: vec![],
                bytes: g.kinsts[i as usize].val.to_le_bytes().to_vec(),
                relocs: vec![],
                align: 8,
                cst: true,
                own: None,
                var: false,
                val: true,
            }));
        }
    }
    o.get()
}

/// The global object `o`, to be read, by the value of a static if `stat`. A static gets its value now.
fn object(g: &G, o: u32, tk: impl Fn() -> u32, stat: bool) -> &Obj {
    if let Some(c) = g.ob(o as usize).own {
        if g.consts[c].import.is_some() {
            fail(tk(), format!("cannot access extern static `{}`", g.name(g.consts[c].name)));
        }
        if g.consts[c].kind == ConstKind::StaticMut && !stat {
            fail(tk(), "constant accesses mutable global memory");
        }
        need(g, c);
    }
    g.ob(o as usize)
}
/// Runs a constant's initialiser, `marks` as `Fx::marks`; local 0 holds the result. Returns the global object: `into`,
/// of a static, unless that is NONE.
fn run(g: &G, b: &Ir, marks: &[(u32, u32)], tk: u32, cst: bool, into: u32) -> u32 {
    run1(g, b, marks, tk, cst, into, false).0
}
const OVER: &str = "constant evaluation overflows or panics";
/// Is `c` a promoted constant? Its place panics if an operator in it overflows, and nothing is wrong if that is never
/// reached.
fn promoted(g: &G, c: ConstId) -> bool {
    g.consts[c].name == s::REF
}
/// Also: did an operator overflow? That is an error unless `prom`.
fn run1(g: &G, b: &Ir, marks: &[(u32, u32)], tk: u32, cst: bool, into: u32, prom: bool) -> (u32, bool) {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            BUSY.set(self.0);
        }
    }
    let _back = Back(BUSY.replace(true));
    let _shown = Shown(crate::glob::show(b.late || crate::glob::shown()));
    let gone = b
        .locals
        .iter()
        .map(|l| {
            if l.flags & BRIEF == 0 {
                l.flags & NAMED != 0
            } else {
                let t = res(g, b.ltres, l.ty);
                g.layout(t).size != 0 && (l.flags & NAMED != 0 || g.cells(t))
            }
        })
        .collect();
    let mut m = Vm {
        g,
        gone,
        tk,
        marks,
        at: 0,
        stat: into != NONE,
        mem: vec![],
        steps: 0,
        who: 0,
        depth: 0,
        prom,
        over: false,
        heaps: 0,
        codes: Default::default(),
    };
    let c = Code::new(g, *b);
    m.exec(&c, &[], Cv::default());
    (m.publish(0, cst, into), m.over)
}
/// rustc's lint `long_running_const_eval`, which is an error unless allowed: at most so many calls and jumps back.
/// How many calls and rounds of loops a constant may take: as in rustc, also with `-Z tiny-const-eval-limit`.
pub static LIMIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(2_000_000);
pub const TINY: u32 = 20;
/// A body, ready to be run: `labels` has the position of each label. `home`: where a scalar lives whose address is
/// taken, as object (counted from the frame's first, plus 1; 0: not in memory), offset, size, signed. The second half
/// of a fat pointer is behind the first.
struct Code<'a> {
    body: Ir<'a>,
    /// With what an instance has of its own.
    own: Option<Own>,
    labels: Vec<u32>,
    home: Vec<(u32, u32, u32, bool)>,
    /// It is `len` of a slice or `str`: loops call it in each round, and it is several calls deep.
    len: bool,
}
impl<'a> Code<'a> {
    /// Of a body as it is.
    fn new(g: &G, body: Ir<'a>) -> Code<'a> {
        Code::with(g, body, None, false)
    }
    /// The instance of `body` for `args`. `check`: whether what it asks of its constants is so, if that is not known.
    fn instance(g: &G, body: Ir<'a>, args: Ty, check: bool) -> Code<'a> {
        let mut own = Own::default();
        let ncalls = body.instance(g, args, &mut own).ncalls;
        Code::with(g, Ir { ncalls, ..body }, Some(own), check)
    }
    fn ir(&self) -> Ir<'_> {
        self.own.as_ref().map_or(self.body, |own| self.body.with(own))
    }
    fn with(g: &G, body: Ir<'a>, own: Option<Own>, check: bool) -> Code<'a> {
        let b = own.as_ref().map_or(body, |own| body.with(own));
        if check && b.deadb {
            b.required(g);
        }
        let mut at = vec![0; b.labels.len()];
        for (i, x) in b.insts.iter().enumerate() {
            if x.op == op::LABEL {
                at[x.a as usize] = i as u32;
            }
        }
        let labels = (0..b.labels.len())
            .map(|mut l| {
                while b.labels[l].alias != 0 {
                    l = b.labels[l].alias as usize;
                }
                at[l]
            })
            .collect();
        let home = b
            .locals
            .iter()
            .enumerate()
            .map(|(i, l)| {
                if l.flags & MEM == 0 || l.flags & DFLAG != 0 {
                    return (0, 0, 0, false);
                }
                if i != 0 && b.locals[i - 1].flags & PAIR != 0 {
                    return (i as u32, g.pw, g.pw, false);
                }
                match if l.ty == Ty::NONE {
                    0
                } else {
                    g.layout(res(g, b.ltres, l.ty)).kind
                } {
                    0 if l.flags & PAIR == 0 => (0, 0, 0, false),
                    0 => (i as u32 + 1, 0, g.pw, false),
                    k => (i as u32 + 1, 0, 1 << (k & 3), k & 4 != 0),
                }
            })
            .collect();
        Code { body, own, labels, home, len: false }
    }
}
/// The interpreter. All frames keep their locals in `mem`, those of the innermost last.
/// `at`: the instruction of the initialiser itself that is running, for errors.
struct Vm<'g> {
    g: &'g G,
    gone: Vec<bool>,
    tk: u32,
    marks: &'g [(u32, u32)],
    at: u32,
    stat: bool,
    mem: Vec<Mem>,
    steps: u32,
    /// Where the innermost fn with `#[track_caller]` was called.
    who: u32,
    depth: u32,
    prom: bool,
    over: bool,
    /// Allocations that live.
    heaps: u32,
    codes: std::collections::HashMap<(CallableBits, Ty), std::rc::Rc<Code<'static>>>,
}
impl Vm<'_> {
    fn bad(&self, m: impl Into<String>) -> ! {
        RAN.set(true);
        fail(self.tok(), m.into())
    }
    #[cold]
    fn panicked(&self, message: Option<String>) -> ! {
        self.bad(match message {
            Some(text) => format!("evaluation panicked: {text}"),
            None => "evaluation panicked".into(),
        })
    }
    /// What the panic of `trap` says, which our own code for `panic!` and `assert!` made.
    #[cold]
    fn message_of(&self, trap: &Inst, at: At) -> Option<String> {
        let g = self.g;
        match at.what() {
            // In a constant the message is not looked at before.
            pn::EXPLICIT if trap.b > 1 && g.tok(trap.b) == crate::lex::odd::TRAP => crate::spans::panic_text(g, trap.b),
            pn::EXPLICIT => Some("explicit panic".into()),
            pn::TEXT => Some(String::from_utf8_lossy(&g.ob(trap.a as usize).bytes).into_owned()),
            pn::COND => {
                let mut text = "assertion failed: ".to_string();
                g.write_text(trap.a, trap.a.wrapping_add(trap.b), &mut text);
                Some(text)
            }
            _ => None,
        }
    }
    /// The text of the `fmt::Arguments` at `p`. In a constant they are a `str`, or a template whose arguments are
    /// some.
    #[cold]
    fn message_at(&self, p: Cv) -> Option<String> {
        let word = self.g.pw as usize;
        let (template, args) = (self.get(p, 0, word, false), self.get(p, word, word, false));
        if !args.is_pointer() && args.v & 1 != 0 {
            return self.str_at(template, args.v as usize >> 1);
        }
        let (mut text, mut at, mut arg) = (String::new(), 0, 0);
        let byte = |at: usize| self.get(template, at, 1, false).v as usize;
        loop {
            let (skip, len) = match byte(at) {
                0 => return Some(text),
                0x80 => (3, byte(at + 1) | byte(at + 2) << 8),
                0xC0 => {
                    let value = self.get(args, arg * 2 * word, word, false);
                    let (start, len) = (self.get(value, 0, word, false), self.get(value, word, word, false));
                    text += &self.str_at(start, len.v as usize)?;
                    arg += 1;
                    (1, 0)
                }
                n if n < 0x80 => (1, n),
                _ => return None,
            };
            text += &self.str_at(Cv { v: template.v + (at + skip) as i64, ..template }, len)?;
            at += skip + len;
        }
    }
    #[cold]
    fn str_at(&self, start: Cv, len: usize) -> Option<String> {
        let bytes: Vec<u8> = (0..len).map(|i| self.get(start, i, 1, false).v as u8).collect();
        String::from_utf8(bytes).ok()
    }
    #[cold]
    fn fails(&mut self) -> i64 {
        self.fails_as(|| OVER.into())
    }
    /// An operation on these numbers fails.
    #[cold]
    fn unfolded(&mut self, o: u8, a: i64, b: i64, ty: Ty) -> i64 {
        let g = self.g;
        self.fails_as(|| crate::ir::unfolded(o, a, b, g.layout(ty).kind, &g.tyname(ty)))
    }
    fn fails_as(&mut self, why: impl FnOnce() -> String) -> i64 {
        if !self.prom || self.depth != 0 {
            self.bad(why());
        }
        self.over = true;
        0
    }
    /// Where the statement is that is running.
    #[cold]
    fn tok(&self) -> u32 {
        self.marks.iter().rev().find(|m| m.0 <= self.at).map_or(self.tk, |m| m.1)
    }
    fn get(&self, p: Cv, off: usize, n: usize, signed: bool) -> Cv {
        if p.un != 0 {
            self.unset(p);
        }
        let at = (p.v as usize).wrapping_add(off);
        let pw = self.g.pw as usize;
        let (mut un, rel, part);
        let bytes = if let Some(o) = p.within.as_object() {
            let o = object(self.g, o, || self.tok(), self.stat);
            un = 0;
            for &(a, e) in &o.unset[o.unset.partition_point(|r| r.1 as usize <= at)..] {
                if a as usize >= at + n {
                    break;
                }
                for i in (a as usize).max(at)..(e as usize).min(at + n) {
                    un |= 1 << (i - at);
                }
            }
            rel = o
                .reloc(at)
                .map(|r| Cv { within: Within::object(r.1), v: r.2 as i64, un: 0, fixed: false });
            part = {
                let i = o.relocs.partition_point(|r| r.0 as usize + pw <= at);
                o.relocs.get(i).is_some_and(|r| (r.0 as usize) < at + n)
            };
            &o.bytes
        } else if let Some(i) = p.within.as_own() {
            let Some(m) = self.mem.get(i) else {
                self.bad("a dangling pointer is used in a constant")
            };
            un = 0;
            for (i, u) in m.unset.iter().skip(at).take(n).enumerate() {
                un |= (*u as u8) << i;
            }
            rel = m.reloc(at).ok().map(|i| m.relocs[i].1);
            part = !m.relocs_in(at, n, pw).is_empty() || !m.pieces.is_empty() && !m.pieces_in(at, n).is_empty();
            &m.bytes
        } else {
            self.bad("invalid constant expression")
        };
        if n == pw {
            if let Some(r) = rel {
                return r;
            }
        }
        if at.checked_add(n).is_none_or(|e| e > bytes.len()) {
            self.bad("memory access is out of bounds in a constant");
        }
        if part {
            return self.part(p, at, n, un);
        }
        let mut x = [0u8; 8];
        x[..n].copy_from_slice(&bytes[at..at + n]);
        Cv {
            v: wrap(i64::from_le_bytes(x), n.trailing_zeros() as u8 | (signed as u8) << 2),
            within: Within::NOTHING,
            un,
            fixed: false,
        }
    }
    /// The scalar of type `ty` and kind `k` at `p + off`. A `MaybeUninit` may be a piece of a pointer, a number not.
    #[inline]
    fn value(&self, p: Cv, off: usize, ty: Ty, k: u8) -> Cv {
        let v = self.get(p, off, 1 << (k & 3), k & 4 != 0);
        if v.is_pointer() && v.un != 0 && ty.is_prim() {
            self.unset(v);
        }
        v
    }
    /// The `n` bytes at `at` of the object that `p` points into, some of which belong to a pointer: all of them have
    /// to, to the same one, and in order.
    #[cold]
    fn part(&self, p: Cv, at: usize, n: usize, un: u8) -> Cv {
        let pw = self.g.pw as usize;
        let byte = |at: usize| {
            if let Some(o) = p.within.as_object() {
                let o = self.g.ob(o as usize);
                let r = o
                    .relocs
                    .get(o.relocs.partition_point(|r| r.0 as usize + pw <= at))
                    .filter(|r| r.0 as usize <= at)?;
                Some(Cv {
                    within: Within::object(r.1),
                    v: r.2 as i64,
                    un: (at - r.0 as usize) as u8 + 1,
                    fixed: false,
                })
            } else {
                self.mem[p.within.as_own()?].piece(at, pw)
            }
        };
        let first = byte(at);
        let same = |f: Cv| {
            (1..n).all(|i| byte(at + i).is_some_and(|x| (x.within, x.v, x.un) == (f.within, f.v, f.un + i as u8)))
        };
        match first {
            Some(f) if un == 0 && same(f) => f,
            _ => self.bad("unable to read parts of a pointer from memory"),
        }
    }
    /// Is there a pointer in the word at `off` of which only some bytes are in it?
    fn broken(&self, p: Cv, off: usize, pw: usize) -> bool {
        let at = p.v as usize + off;
        if let Some(o) = p.within.as_object() {
            let l = &self.g.ob(o as usize).relocs;
            return !l.is_empty()
                && l[l.partition_point(|r| r.0 as usize + pw <= at)..]
                    .iter()
                    .take_while(|r| (r.0 as usize) < at + pw)
                    .any(|r| r.0 as usize != at);
        }
        let Some(m) = p.within.as_own().and_then(|i| self.mem.get(i)) else {
            return false;
        };
        !m.pieces.is_empty() && !m.pieces_in(at, pw).is_empty()
            || !m.relocs.is_empty() && m.relocs[m.relocs_in(at, pw, pw)].iter().any(|r| r.0 as usize != at)
    }
    /// The variant of the enum of type `t` at `p`.
    fn variant(&self, p: Cv, t: Ty) -> u32 {
        self.g
            .variant_of(t, |o, k| {
                let x = self.get(p, o as usize, 1 << (k & 3), k & 4 != 0);
                if x.un != 0 {
                    self.unset(x);
                }
                if x.is_pointer() {
                    None
                } else {
                    Some(x.v)
                }
            })
            .unwrap_or_else(|| self.bad("an enum without a valid variant is used in a constant"))
    }
    /// The memory at `p` to write `n` bytes to, and where in it; what is there is no address any more.
    fn room(&mut self, p: Cv, off: usize, n: usize) -> (&mut Mem, usize) {
        if p.un != 0 {
            self.unset(p);
        }
        if p.fixed {
            self.bad("writing through a pointer that was derived from a shared (immutable) reference");
        }
        let Some(i) = p.within.as_own() else {
            self.bad(if p.is_pointer() {
                "modifying a static's initial value from another static's initializer"
            } else {
                "invalid constant expression"
            })
        };
        if i >= self.mem.len() {
            self.bad("a dangling pointer is used in a constant");
        }
        let at = (p.v as usize).wrapping_add(off);
        if at.checked_add(n).is_none_or(|e| e > self.mem[i].bytes.len()) {
            self.bad("memory access is out of bounds in a constant");
        }
        let pw = self.g.pw as usize;
        let m = &mut self.mem[i];
        if !m.relocs_in(at, n, pw).is_empty() || !m.pieces.is_empty() {
            m.split(at, n, pw);
        }
        (m, at)
    }
    fn put(&mut self, p: Cv, off: usize, n: usize, v: Cv) {
        let pw = self.g.pw as usize;
        let (m, at) = self.room(p, off, n);
        if v.is_pointer() && v.un != 0 {
            return m.put_piece(at, n, v, pw);
        }
        m.bytes[at..at + n].copy_from_slice(&v.v.to_le_bytes()[..n]);
        for i in 0..n {
            m.unset[at + i] = v.un >> i & 1 != 0;
        }
        // `room` has taken away what was there.
        if v.is_pointer() {
            let i = m.relocs_in(at, 0, 0).start;
            m.relocs.insert(i, (at as u32, v));
        }
    }
    fn zero(&mut self, p: Cv, n: usize) {
        let (m, at) = self.room(p, 0, n);
        m.bytes[at..at + n].fill(0);
        m.unset[at..at + n].fill(false);
    }
    #[cold]
    fn unset(&self, c: Cv) -> ! {
        self.bad(if c.is_pointer() {
            "unable to turn pointer into integer"
        } else {
            "using uninitialized data, but this operation requires initialized memory"
        })
    }
    /// Is there an address at `off`? Of a type with less alignment than that.
    fn relocated(&self, p: Cv, off: usize) -> bool {
        let at = p.v as usize + off;
        if let Some(o) = p.within.as_object() {
            object(self.g, o, || self.tok(), self.stat).reloc(at).is_some()
        } else {
            let own = p.within.as_own().and_then(|i| self.mem.get(i));
            own.is_some_and(|m| m.reloc(at).is_ok())
        }
    }
    /// How many bytes there are, `within` something; `None` if that is not known.
    #[cold]
    fn extent(&self, within: Within) -> Option<u64> {
        let Some(o) = within.as_object() else {
            let m = self.mem.get(within.as_own()?)?;
            return (m.heap != Heap::Gone).then_some(m.bytes.len() as u64);
        };
        let ob = self.g.ob(o as usize);
        // A static may not have its value yet.
        let Some(own) = ob.own else {
            return Some(ob.bytes.len() as u64);
        };
        let c = &self.g.consts[own];
        (c.import.is_none()).then(|| self.g.layout(c.ty.peek()).size as u64)
    }
    /// `p` is compared with the number `n`: fails unless it is certain that they differ, whatever the address of the
    /// object is.
    #[cold]
    fn not_at(&self, p: Cv, n: i64) {
        let at = p.v.wrapping_sub(n);
        let align = self.aligned(p.within).max(1) as i64;
        if at & (align - 1) != 0 || self.extent(p.within).is_none_or(|z| at >= 0 && at as u64 <= z) {
            return;
        }
        self.bad("null-ness of this pointer cannot be determined in const context");
    }
    /// `p.offset(n)`, for elements of this size, must stay within the object, or just behind it.
    #[cold]
    fn within(&self, p: Cv, n: i64, size: i64) {
        let Some(by) = n.checked_mul(size).filter(|by| self.g.pw == 8 || *by as i32 as i64 == *by) else {
            self.bad("overflowing pointer arithmetic: the total offset in bytes does not fit in an `isize`")
        };
        if by == 0 {
            return;
        }
        let no = |why: String| -> ! {
            self.bad(format!(
                "in-bounds pointer arithmetic failed: attempting to offset pointer by {by} bytes, but got {why}"
            ))
        };
        if !p.is_pointer() {
            no(format!("{:#x}, which is a dangling pointer (it has no provenance)", p.v));
        }
        let Some(z) = self.extent(p.within) else { return };
        let to = p.v.checked_add(by);
        if p.v < 0 || p.v as u64 > z || to.is_none_or(|to| to < 0 || to as u64 > z) {
            no(format!("a pointer to byte {} of an allocation of {z}", p.v));
        }
    }
    /// The large index `at` was checked at `pc`: the place of the element must still be a number.
    #[cold]
    fn far(&self, b: &Ir, pc: usize, at: u64) {
        let of = b.insts[pc].a;
        let Some(i) = b.insts[pc + 1..].iter().find(|i| i.op == op::ELEM && i.b == of) else {
            return;
        };
        let t = if i.ty.is_local() {
            res(self.g, b.ltres, i.ty)
        } else {
            i.ty
        };
        if at as u128 * self.g.layout(t).size as u128 >= 1 << (8 * self.g.pw - 1) {
            self.bad("overflowing pointer arithmetic: the total offset in bytes does not fit in an `isize`");
        }
    }
    /// What that is aligned to.
    fn aligned(&self, within: Within) -> u32 {
        if let Some(o) = within.as_object() {
            self.g.ob(o as usize).align
        } else {
            within.as_own().and_then(|i| self.mem.get(i)).map_or(0, |m| m.align)
        }
    }
    /// Copies a value of type `ty` to `n` places, one after the other.
    fn copy(&mut self, mut d: Cv, src: Cv, ty: Ty, n: u32) {
        let l = self.g.layout(ty);
        let (size, pw) = (l.size as usize, self.g.pw as usize);
        let mut words = vec![];
        let mut o = 0;
        while o < size {
            let st =
                if size - o >= pw && (l.align() as usize >= pw && !self.broken(src, o, pw) || self.relocated(src, o)) {
                    pw
                } else {
                    1
                };
            words.push((o, st, self.get(src, o, st, false)));
            o += st;
        }
        for _ in 0..n {
            for &(o, st, v) in &words {
                self.put(d, o, st, v);
            }
            d.v += size as i64;
        }
    }
    fn step(&mut self) {
        self.steps += 1;
        if self.steps >= LIMIT.load(Relaxed) {
            self.long();
        }
    }
    /// Only a lint: what allows it, or has it warn, may take its time.
    #[cold]
    fn long(&mut self) {
        if self.g.writes("long_running_const_eval") {
            self.steps = 0;
        } else {
            self.bad("constant evaluation is taking a long time");
        }
    }
    /// The body of fn `f` for `args` (a tuple type), or without parameters.
    fn code(&mut self, f: CallableBits, args: Ty) -> std::rc::Rc<Code<'static>> {
        if let Some(c) = self.codes.get(&(f, args)) {
            return c.clone();
        }
        let g: &'static G = self.g.forever();
        if f.is_closure() {
            let x = &g.clos[f.expect_closure()];
            if !x.konst && !routine(g, x.tok) {
                self.bad("cannot call non-const closure in constants");
            }
            let kept = g
                .clo_ir(f.expect_closure(), &mut None)
                .expect("a closure that is called has IR");
            let c = std::rc::Rc::new(Code::instance(g, *kept, args, false));
            self.codes.insert((f, args), c.clone());
            return c;
        }
        if f < NBF.into() {
            // The size or alignment of a type that ends in one without; the call of a fn with a tuple.
            let mut fx = evaluator(g);
            if f == FSPREAD {
                fx.spread(g.tuple_of(args));
            } else {
                fx.with_meta(f.expect_fn(), g.tuple_of(args)[0]);
            }
            let c = std::rc::Rc::new(Code::new(g, *fx.b.keep(g)));
            done(fx);
            self.codes.insert((f, args), c.clone());
            return c;
        }
        let f = f.expect_fn();
        let fun = &g.fns[f];
        // The routines for `f16` and `f128`, which core only declares.
        if !fun.has_body() && fun.cabi && g.in_core(fun.module) {
            if let Some(k) = g.symbol_fn(g.link_name(fun)) {
                return self.code(k.into(), args);
            }
        }
        if !fun.has_body() || !fun.konst && !g.in_core(fun.module) && !routine(g, fun.sig) {
            self.bad(format!("cannot call non-const function `{}` in constants", g.name(fun.name)));
        }
        let known = |wide: bool| g.cbodies.lock().unwrap().get(&(f.into(), wide)).copied();
        let body = |wide: bool| {
            known(wide).unwrap_or_else(|| {
                let _held = hold();
                if let Some(k) = known(wide) {
                    return k;
                }
                if !g.sigs.peek() {
                    early_sig(g, f);
                }
                if let Some(owner) = crate::project::other_owner(g, f) {
                    return as_owner(g, owner, || read_for_constants(owner, f, wide));
                }
                read_for_constants(g, f, wide)
            })
        };
        // One where pointers to parameters may be fat, see `Fx::wide`.
        let mut k = body(false);
        if fun.np != 0 && (g.tuple_of(args).iter().any(|t| g.no_size(*t)) || crate::instances::is_open(g, k, args)) {
            k = body(true);
        }
        let k: Kept = *k;
        let _shown = Shown(crate::glob::show(true));
        let check = f >= g.base.fns.into();
        let mut code = if fun.np == 0 && !k.late {
            Code::with(g, k, None, check)
        } else {
            Code::instance(g, k, if fun.np == 0 { g.intern_tuple(&[]) } else { args }, check)
        };
        code.len = g.name(fun.name) == "len"
            && g.in_core(fun.module)
            && fun.params.len() == 1
            && fun.home.is_own()
            && (fun.self_ty == t::STR
                || mods(fun.self_ty) == 0
                    && !fun.self_ty.is_local()
                    && matches!(g.itself(fun.self_ty), Some(Tk::Slice(_))));
        let c = std::rc::Rc::new(code);
        self.codes.insert((f.into(), args), c.clone());
        c
    }
    /// Runs a body with these registers for arguments, `sret`: where its result goes unless it is in registers, which
    /// are returned.
    fn exec(&mut self, c: &Code, args: &[Cv], sret: Cv) -> [Cv; 2] {
        let g = self.g;
        let b = &c.ir();
        let base = self.mem.len();
        let rt = |t: Ty| {
            if t != Ty::NONE && t.is_local() {
                res(g, b.ltres, t)
            } else {
                t
            }
        };
        for l in b.locals {
            let m = if l.flags & MEM == 0 {
                Mem::default()
            } else {
                let y = g.layout(rt(l.ty));
                let n = if l.flags & PAIR != 0 { 2 * g.pw } else { y.size } as usize;
                Mem { bytes: vec![0; n], unset: vec![true; n], align: y.align(), ..Mem::default() }
            };
            self.mem.push(m);
        }
        let mut loc = vec![Cv::default(); b.locals.len()];
        let mut tmp = vec![Cv::default(); b.insts.len()];
        let mem = |l: usize| Cv::start_of(Within::own(base + l));
        let kd = |t: Ty| g.layout(t).kind;
        macro_rules! val {
            ($r:expr) => {{
                let r = $r;
                match rk(r) {
                    TMP => tmp[ri(r)],
                    LOC => {
                        let (o, at, n, s) = c.home[ri(r)];
                        if o == 0 {
                            loc[ri(r)]
                        } else {
                            self.get(mem(o as usize - 1), at as usize, n as usize, s)
                        }
                    }
                    ADDR => mem(ri(r)),
                    OBJ => Cv::start_of(Within::object(ri(r) as u32)),
                    _ => Cv::number(b.cval(r).unwrap()),
                }
            }};
        }
        // For what computes.
        macro_rules! num {
            ($r:expr) => {{
                let c = val!($r);
                if c.un != 0 {
                    self.unset(c);
                }
                c
            }};
        }
        macro_rules! cond {
            ($r:expr) => {{
                let c = num!($r);
                if c.v & !1 != 0 {
                    self.bad(format!("interpreting an invalid 8-bit value as a bool: {:#04x}", c.v));
                }
                c.v
            }};
        }
        macro_rules! set {
            ($l:expr, $v:expr) => {{
                let (l, v) = ($l as usize, $v);
                let (o, at, n, _) = c.home[l];
                if o == 0 {
                    loc[l] = v;
                } else {
                    self.put(mem(o as usize - 1), at as usize, n as usize, v);
                }
            }};
        }
        if b.ndrops != 0 {
            for (l, x) in b.locals.iter().zip(&mut loc) {
                if l.flags & DFLAG != 0 {
                    x.v = (l.depth == 2) as i64;
                }
            }
        }
        if b.sret != NOREF {
            set!(ri(b.sret), sret);
        }
        let mut args = args.iter();
        for &p in b.params {
            let l = (p & 0x3fff_ffff) as usize;
            let ty = rt(b.locals[l].ty);
            // Here a transparent struct goes by address, as others do: parts of it may be unset.
            let whole = p >> 30 != PM_REG && g.by_addr(ty);
            if whole && p >> 30 == PM_HI && !b.cabi {
                continue;
            }
            if b.win && g.is_unit(ty) {
                continue;
            }
            let Some(&a) = args.next() else { break };
            if b.cabi && p >> 30 == PM_HI {
                if b.locals[l].flags & MEM != 0 {
                    self.put(mem(l), 0, 8, a);
                    self.put(mem(l), 8, 8, Cv::default());
                } else {
                    set!(l, a);
                }
                continue;
            }
            match p >> 30 {
                PM_LO if whole => self.copy(mem(l), a, ty, 1),
                PM_REG if b.cabi && c.home[l].0 == 0 && b.locals[l].flags & MEM != 0 => self.copy(mem(l), a, ty, 1),
                PM_REG => set!(l, a),
                PM_LO => {
                    let n = if g.is_fat(ty) { g.pw } else { g.layout(ty).size as u32 };
                    self.put(mem(l), 0, n as usize, a);
                }
                PM_HI => self.put(mem(l), g.pw as usize, g.pw as usize, a),
                _ => self.copy(mem(l), a, ty, 1),
            }
        }
        let mut second = Cv::default();
        // The body of a constant always has the checks, a fn that it calls those of its crate. What does as the program
        // does in the library checks here.
        let nochk = b.lib & crate::pre::NOCHK != 0
            || g.opt.has(crate::opt::WRAP)
                && b.lib & crate::pre::CHECKED == 0
                && if self.depth == 0 {
                    self.prom
                } else {
                    b.lib & crate::pre::DEPENDS == 0
                };
        let mut pc = 0;
        let r = loop {
            if pc == b.insts.len() {
                break [Cv::default(); 2];
            }
            let mut i = b.insts[pc];
            if self.depth == 0 {
                self.at = pc as u32;
            }
            let ty = rt(i.ty);
            if nochk && kd(ty) & FL == 0 {
                i.op = crate::cg::wraps(i.op);
            }
            match i.op {
                op::MUL..=op::GE => {
                    let (x, y) = (val!(i.a), val!(i.b));
                    if x.un | y.un != 0 {
                        if y.v == 0 && !y.is_pointer() && y.un == 0 && matches!(i.op, op::OR | op::WADD) {
                            tmp[pc] = x;
                            pc += 1;
                            continue;
                        }
                        self.unset(if x.un != 0 { x } else { y });
                    }
                    // `x | 0` and `x + 0` copy a local, see `Fx::safe`.
                    if x.is_pointer() || y.is_pointer() {
                        // Only core compares or subtracts pointers here. Those into different objects have some order.
                        let r = match i.op {
                            op::EQ | op::NE if x.is_pointer() != y.is_pointer() => {
                                let (p, n) = if x.is_pointer() { (x, y.v) } else { (y, x.v) };
                                self.not_at(p, n);
                                Some((i.op == op::NE) as i64)
                            }
                            op::EQ | op::NE if x.within == y.within => Some(((x.v == y.v) == (i.op == op::EQ)) as i64),
                            // Such as the names of two types in a `TypeId`.
                            op::EQ | op::NE if x.within.is_object() && y.within.is_object() => {
                                Some((i.op == op::NE) as i64)
                            }
                            // One half of a comparison of two of them as `u128`.
                            op::XOR if x.within == y.within && x.v == y.v => Some(0),
                            op::XOR if x.within.is_object() && y.within.is_object() => Some(1),
                            op::LT..=op::GE if x.is_pointer() && y.is_pointer() => fold(
                                i.op,
                                (x.within.0 as i64) << 32 | x.v as u32 as i64,
                                (y.within.0 as i64) << 32 | y.v as u32 as i64,
                                11,
                            ),
                            op::SUB | op::WSUB if x.within == y.within => Some(x.v - y.v),
                            // To a multiple of an alignment that the object has, or an offset in it.
                            op::AND
                                if !y.is_pointer() && x.un == 0 && {
                                    let m = if kd(ty) & 3 == 2 { y.v as i32 as i64 } else { y.v };
                                    m < 0 && m & (m - 1) == m << 1 && self.aligned(x.within) as i64 >= -m
                                } =>
                            {
                                tmp[pc] = Cv { v: x.v & y.v, ..x };
                                pc += 1;
                                continue;
                            }
                            op::WADD if x.is_pointer() != y.is_pointer() && x.un | y.un == 0 => {
                                let p = if x.is_pointer() { x } else { y };
                                tmp[pc] = Cv { v: x.v.wrapping_add(y.v), ..p };
                                pc += 1;
                                continue;
                            }
                            _ => None,
                        };
                        if let Some(v) = r {
                            tmp[pc] = Cv::number(v);
                            pc += 1;
                            continue;
                        }
                        if y.is_pointer() || y.v != 0 || i.op != op::OR && i.op != op::WADD {
                            self.bad("pointers cannot be compared or computed with in constants");
                        }
                        tmp[pc] = x;
                        pc += 1;
                        continue;
                    }
                    let y = if nochk && matches!(i.op, op::SHL | op::SHR) {
                        Cv { v: y.v & ((8 << (kd(ty) & 3)) - 1), ..y }
                    } else {
                        y
                    };
                    tmp[pc] =
                        Cv::number(fold(i.op, x.v, y.v, kd(ty)).unwrap_or_else(|| self.unfolded(i.op, x.v, y.v, ty)))
                }
                op::NEG if kd(ty) & FL != 0 => tmp[pc] = Cv::number(num!(i.a).v ^ 1 << ((8 << (kd(ty) & 3)) - 1)),
                op::FCONST => tmp[pc] = val!(if kd(ty) == KF32 { i.b } else { i.a }),
                op::UN => tmp[pc] = Cv::number(fold_un(i.b, num!(i.a).v, kd(ty))),
                // Is an address aligned? The access itself will tell.
                op::ROR
                    if {
                        let v = val!(i.a);
                        v.is_pointer() && v.un == 0
                    } =>
                {
                    tmp[pc] = Cv::number(1)
                }
                op::ROR => tmp[pc] = Cv::number(fold_ror(num!(i.a).v, num!(i.b).v, kd(ty))),
                op::BITS => {
                    let k = kd(ty);
                    let c = val!(i.a);
                    let v = c.v;
                    if c.un != 0 {
                        tmp[pc] = if c.is_pointer() {
                            c
                        } else {
                            Cv { un: c.un & (u8::MAX >> (8 - (1 << (k & 3)))), ..c }
                        };
                        pc += 1;
                        continue;
                    }
                    tmp[pc] = Cv::number(if k & FL != 0 {
                        v & (u64::MAX >> (64 - (8 << (k & 3)))) as i64
                    } else {
                        wrap(v, k)
                    })
                }
                op::UMULH => {
                    tmp[pc] = Cv::number(
                        native(UMULH, &[num!(i.a).v as u64 as u128, num!(i.b).v as u64 as u128]).unwrap() as i64,
                    )
                }
                op::NEG => {
                    let v = num!(i.a).v;
                    tmp[pc] =
                        Cv::number(fold(op::SUB, 0, v, kd(ty)).unwrap_or_else(|| self.unfolded(op::NEG, v, 0, ty)))
                }
                op::WNEG => tmp[pc] = Cv::number(wrap(num!(i.a).v.wrapping_neg(), kd(ty))),
                op::NOT => tmp[pc] = Cv::number(wrap(!num!(i.a).v, kd(ty))),
                op::CAST if i.b == t::BOOL.bits() => tmp[pc] = Cv::number(cond!(i.a)),
                op::CAST => {
                    tmp[pc] = if num!(i.a).is_pointer() {
                        self.bad("pointers cannot be cast to integers during const eval")
                    } else {
                        Cv::number(fcast(num!(i.a).v, kd(rt(Ty::of_bits(i.b))), kd(ty)))
                    }
                }
                op::SET => {
                    let v = val!(i.b);
                    set!(i.a, v);
                }
                op::LOAD => {
                    let k = kd(ty);
                    let p = val!(i.a);
                    tmp[pc] = self.value(p, i.b as usize, ty, k);
                }
                op::STORE => {
                    let (p, v) = (val!(i.a), val!(i.b));
                    self.put(p, i.offset() as usize, 1 << (kd(ty) & 3), v);
                }
                op::PADD => {
                    let mut p = val!(i.a);
                    p.v += i.b as i64;
                    tmp[pc] = p;
                }
                op::FIELD => {
                    let mut p = val!(i.a);
                    p.v += g.field_off(ty, i.b) as i64;
                    tmp[pc] = p;
                }
                op::ISVAR => {
                    let v = self.variant(val!(i.a), ty);
                    tmp[pc] = Cv::number((v == i.b) as i64);
                }
                op::DISC => {
                    let v = if g.no_enum(ty) {
                        0
                    } else {
                        let v = self.variant(val!(i.a), ty);
                        g.disc(v as usize)
                    };
                    tmp[pc] = Cv::number(v);
                }
                op::SETVAR => {
                    if let Some((o, k, v, wide)) = g.says(ty, i.b) {
                        let (p, o) = (val!(i.a), i.offset() as usize + o as usize);
                        self.put(p, o, 1 << (k & 3), Cv::number(v));
                        if let Some(v) = wide {
                            self.put(p, o + 8, 8, Cv::number(v));
                        }
                    }
                }
                op::SIZEOF => {
                    tmp[pc] = Cv::number(if i.a == intr::CONSTS as u32 || i.a == intr::OFLOW as u32 {
                        1
                    } else if i.a == intr::UB as u32 {
                        g.ub as i64
                    } else {
                        // A pointer to an associated type may be a fat one.
                        if g.hasp(ty) && (i.a == intr::NEEDS_DROP as u32 || g.hasj(ty)) {
                            fail(0, "constant expression depends on a generic parameter");
                        }
                        g.about(i.a, ty)
                    })
                }
                op::ACONST => {
                    let v = inst(g, ConstId::at(i.a), rt(Ty::of_bits(i.b)));
                    tmp[pc] = Cv::number(g.kinsts[v as usize].val);
                }
                op::PICK => {
                    let k = b.insts[ri(i.a)];
                    tmp[pc] = if g.kinsts[inst(g, ConstId::at(k.a), rt(Ty::of_bits(k.b))) as usize].holds == 0 {
                        val!(i.a)
                    } else {
                        val!(i.b)
                    };
                }
                op::ACADDR => {
                    let k = inst(g, ConstId::at(i.a), rt(Ty::of_bits(i.b)));
                    if g.kinsts[k as usize].over {
                        self.bad(OVER);
                    }
                    tmp[pc] = Cv::start_of(Within::object(obj(g, k)));
                }
                op::FNADDR if i.a != 0 => {
                    tmp[pc] = Cv::start_of(Within::object(g.data_of(i.a, rt(Ty::of_bits(i.b)), 0)))
                }
                op::FNADDR => {
                    let o = g.for_data(|| g.fn_obj(g.code_of(rt(Ty::of_bits(i.b)), 0)));
                    tmp[pc] = Cv::start_of(Within::object(o));
                }
                op::ELEM => {
                    let mut p = val!(i.a);
                    let n = num!(i.b).v;
                    p.v += if g.pw == 4 { n as i32 as i64 } else { n } * g.layout(ty).size as i64;
                    tmp[pc] = p;
                }
                op::COPY | op::FILL => {
                    let x = &b.extra[i.a as usize..i.a as usize + 4];
                    let l = g.layout(ty);
                    let mut d = val!(x[0]);
                    d.v += x[1] as i64;
                    let mut src = val!(x[2]);
                    if i.op == op::COPY {
                        src.v += x[3] as i64;
                        self.copy(d, src, ty, 1);
                    } else if l.kind != 0 && i.x == 0 {
                        let n = g.flen(b.ltres, Len::of_bits(x[3]), l.size);
                        if src.v != 0 || src.is_pointer() || src.un != 0 {
                            for _ in 0..n {
                                self.put(d, 0, l.size as usize, src);
                                d.v += l.size as i64;
                            }
                        } else if n != 0 {
                            self.zero(d, n as usize * l.size as usize);
                        }
                    } else {
                        self.copy(d, src, ty, g.flen(b.ltres, Len::of_bits(x[3]), l.size));
                    }
                }
                op::CHKIDX => {
                    let (at, len) = (num!(i.a).v as u64, num!(i.b).v as u64);
                    if at >= len {
                        self.bad(format!("index out of bounds: the length is {len} but the index is {at}"));
                    }
                    if at >> 31 != 0 {
                        self.far(b, pc, at);
                    }
                }
                op::CHKLE => {
                    if num!(i.a).v as u64 > num!(i.b).v as u64 {
                        if self.prom && self.depth == 0 {
                            self.over = true;
                        } else {
                            self.bad("slice out of bounds, or overflow, in constant");
                        }
                    }
                }
                op::CHKNE
                    if b.cval(i.b) == Some(0) && {
                        let v = val!(i.a);
                        v.is_pointer() && v.un == 0
                    } => {}
                op::CHKNE => {
                    if num!(i.a).v == num!(i.b).v {
                        self.bad("evaluation panicked");
                    }
                }
                op::NOP if i.x == WITHIN => {
                    let (p, n) = (num!(i.a), num!(i.b).v);
                    self.within(p, if g.pw == 4 { n as i32 as i64 } else { n }, g.layout(ty).size as i64);
                }
                op::NOP if i.x == UNWRITABLE => tmp[ri(i.a)].fixed = true,
                op::LABEL | op::NOP | op::HIDE | op::INITP | op::MOVEP | op::VARP => {}
                op::DSET => {
                    let l = if i.b == 0 {
                        std::slice::from_ref(&i.a)
                    } else {
                        &b.extra[i.a as usize..(i.a + i.b) as usize]
                    };
                    for &l in l {
                        loc[l as usize].v = i.x as i64;
                    }
                }
                op::DROP => {
                    // Only values that need no drop may go: `None`, or what is left after a move.
                    let mut todo = vec![];
                    let p = val!(i.a);
                    let on = |s: u32| s == ST_LIVE || s != ST_DEAD && loc[s as usize].v != 0;
                    if i.x & DF_OPEN != 0 {
                        let x = i.b as usize;
                        let st: Vec<_> = b.extra[x + 1..x + 1 + 2 * b.extra[x] as usize]
                            .chunks(2)
                            .map(|c| (c[0], c[1]))
                            .collect();
                        let mut open = vec![(0, ty, p)];
                        while let Some((q, t, p)) = open.pop() {
                            let kids: Vec<usize> = (q + 1..st.len())
                                .filter(|&k| b.paths[st[k].0 as usize].par == st[q].0)
                                .collect();
                            if kids.is_empty() || g.is_box(t) {
                                if on(st[q].1) {
                                    todo.push((t, p));
                                }
                                continue;
                            }
                            let is = if g.adt(t).is_some_and(|a| a.is_enum()) {
                                self.variant(p, t)
                            } else {
                                NONE
                            };
                            for (v, f, ft) in
                                g.open_fields(t, |i| kids.iter().any(|&k| b.paths[st[k].0 as usize].fld == i))
                            {
                                if v != NONE && v != is {
                                    continue;
                                }
                                let mut p = p;
                                p.v += g.field_off(t, f) as i64;
                                match kids.iter().find(|&&k| b.paths[st[k].0 as usize].fld == f) {
                                    Some(&k) => open.push((k, ft, p)),
                                    None => {
                                        if on(st[q].1) {
                                            todo.push((ft, p));
                                        }
                                    }
                                }
                            }
                        }
                    } else if i.x & DF_FLAG == 0 || on(i.b) {
                        todo.push((ty, p));
                    }
                    while let Some((t, p)) = todo.pop() {
                        if !g.needs_drop(t) {
                            continue;
                        }
                        if crate::inside() && !matches!(g.itself(t), Some(Tk::Array(..))) {
                            continue;
                        }
                        let bad =
                            || self.bad(format!("destructor of `{}` cannot be evaluated at compile-time", g.tyname(t)));
                        if let Some(Tk::Array(e, n)) = g.itself(t) {
                            for k in (0..n.number().unwrap_or(0)).rev() {
                                let mut p = p;
                                p.v += k as i64 * g.layout(e).size as i64;
                                todo.push((e, p));
                            }
                            continue;
                        }
                        let a = g.adt(t);
                        if let Some((a, im)) = a.and_then(|a| Some((a, a.drop.get()?))) {
                            let im = &g.timpls[im];
                            if !im.konst {
                                bad()
                            }
                            let f = FnId::of(g.iitems[im.items as usize].def());
                            let l = if g.fns[f].np == 0 {
                                Ty::NONE
                            } else {
                                let Some(s) = g.select(DROP, t, 0) else {
                                    fail(a.tok, "`Drop` is not implemented for all types of this kind")
                                };
                                s.iargs
                            };
                            self.step();
                            if self.depth >= g.mac.limit.load(Relaxed).min(1000) {
                                self.bad("reached the configured maximum number of stack frames");
                            }
                            let code = self.code(f.into(), l);
                            self.depth += 1;
                            self.exec(&code, &[p], Cv::default());
                            self.depth -= 1;
                        }
                        let is = if a.is_some_and(|a| a.is_enum()) {
                            Some(self.variant(p, t))
                        } else {
                            None
                        };
                        for (v, f, ft) in g.drop_fields(t).into_iter().rev() {
                            if v != NONE && is != Some(v) {
                                continue;
                            }
                            let mut p = p;
                            p.v += g.field_off(t, f) as i64;
                            todo.push((ft, p));
                        }
                    }
                }
                op::JMP => {
                    let to = c.labels[i.a as usize] as usize;
                    if to <= pc {
                        if self.depth == 0 {
                            self.at = to as u32;
                        }
                        self.step();
                    }
                    pc = to;
                    continue;
                }
                op::BRT | op::BRF => {
                    if (cond!(i.a) != 0) == (i.op == op::BRT) {
                        let to = c.labels[i.b as usize] as usize;
                        if to <= pc {
                            if self.depth == 0 {
                                self.at = to as u32;
                            }
                            self.step();
                        }
                        pc = to;
                        continue;
                    }
                }
                op::RET => {
                    break [
                        if i.a != NOREF { val!(i.a) } else { Cv::default() },
                        if i.b != NOREF { val!(i.b) } else { Cv::default() },
                    ]
                }
                op::RETG => {
                    let p = val!(i.a);
                    let y = g.layout(ty);
                    if b.cabi && g.is_fat(ty) {
                        let d = val!(i.b);
                        self.copy(d, p, ty, 1);
                    }
                    if mods(ty) != 0 && g.is_fat(ty) {
                        break [self.get(p, 0, g.pw as usize, false), self.get(p, g.pw as usize, g.pw as usize, false)];
                    }
                    if y.kind != 0 {
                        break [self.value(p, 0, ty, y.kind), Cv::default()];
                    }
                    if y.size != 0 {
                        let d = val!(i.b);
                        self.copy(d, p, ty, 1);
                    }
                    break [Cv::default(); 2];
                }
                op::CALL | op::CALLG if i.a & GENF != 0 && routine_of(b.gcalls[(i.a & !GENF) as usize].0).is_some() => {
                    // A routine of the runtime.
                    let r = routine_of(b.gcalls[(i.a & !GENF) as usize].0).unwrap();
                    let (x, (wide, big)) = (i.b as usize, shape(r));
                    let l: Vec<u128> = (0..(b.extra[x] & NARGS) as usize)
                        .map(|j| {
                            let v = num!(b.extra[x + 2 + j]);
                            if wide >> j & 1 != 0 {
                                let word = |o| self.get(v, o, 8, false).v as u64 as u128;
                                word(0) | word(8) << 64
                            } else {
                                v.v as u64 as u128
                            }
                        })
                        .collect();
                    let v = native(r, &l).unwrap_or_else(|| self.fails() as u128);
                    if big {
                        let p = val!(b.extra[x + 1]);
                        for (o, v) in [(0, v), (8, v >> 64)] {
                            self.put(p, o, 8, Cv::number(v as i64));
                        }
                    } else {
                        tmp[pc] = Cv::number(v as i64);
                    }
                }
                op::CALL | op::CALLG => {
                    let x = i.b as usize;
                    let n = (b.extra[x] & NARGS) as usize;
                    let (f, targs) = if i.a & GENF == 0 {
                        (FnId::at(i.a).into(), Ty::NONE)
                    } else {
                        let (f, s, n) = b.gcalls[(i.a & !GENF) as usize + (b.extra[x] & CHOICE != 0) as usize];
                        (
                            f,
                            if b.extra[x] & CHOICE != 0 && f.as_fn().is_some_and(|f| g.fns[f].np == 0) {
                                Ty::NONE
                            } else if n == TUPLE {
                                rt(Ty::of_bits(s))
                            } else {
                                let l: Vec<Ty> = b.gargs[s as usize..(s + n) as usize].iter().map(|t| rt(*t)).collect();
                                g.intern_tuple(&l)
                            },
                        )
                    };
                    let of_trait = |f: &FnId| {
                        f.row() < g.fns.len() && !(FCALL..=FPTR).contains(f) && g.fns[*f].of_trait().is_some()
                    };
                    let (f, targs) = if let Some(f) = f.as_fn().filter(of_trait) {
                        if g.fn_virt(f.into(), targs) {
                            self.bad("methods of trait objects cannot be called in constants");
                        }
                        g.resolved(f, targs)
                    } else {
                        (f, targs)
                    };
                    // Of a closure or fn item, as `Cg::call_val` finds it: `skip` first arguments are not passed on.
                    let (mut f, mut targs, mut skip, mut own) = (f, targs, 0, Cv::default());
                    if f == FCALL {
                        let mut t = g.tuple_of(targs)[0];
                        own = val!(b.extra[x + 2]);
                        while mods(t) != 0 {
                            t = g.deref(t).1;
                            if g.is_fat(t) {
                                break;
                            }
                            own = self.get(own, 0, g.pw as usize, false);
                        }
                        match g.tys[t] {
                            Tk::Closure(c, a) if mods(t) == 0 => {
                                (f, targs, skip) = (CallableBits::closure(c), a, 1);
                            }
                            Tk::FnDef(h, a) if mods(t) == 0 => {
                                (f, targs, skip) = (h.into(), if g.fns[h].np == 0 { Ty::NONE } else { a }, 1);
                                if g.fns[h].of_trait().is_some() {
                                    (f, targs) = g.resolved(h, a);
                                }
                            }
                            _ => {}
                        }
                    }
                    let made = |f: FnId| f < NBF && !matches!(f, FSIZE | FALIGN | FSPREAD);
                    if f.as_fn().is_some_and(|f| made(f) || f.row() >= g.fns.len()) {
                        self.bad("calls of closures, fn pointers and `clone` are not allowed in constants");
                    }
                    let fun = f.as_fn().map(|f| &g.fns[f]);
                    let is = |what: u8| fun.is_some_and(|x| x.intr == what);
                    if is(intr::PANICF) {
                        let message = if n > skip {
                            self.message_at(val!(b.extra[x + 2 + skip]))
                        } else {
                            None
                        };
                        self.panicked(message);
                    }
                    self.step();
                    let mut l: Vec<Cv> = Vec::with_capacity(n);
                    if f.is_closure() && g.clos[f.expect_closure()].caps.peek().len() != 0 {
                        l.push(own);
                    }
                    for j in skip..n {
                        let a = val!(b.extra[x + 2 + j]);
                        let t = if i.op == op::CALLG {
                            b.extra[x + 2 + n + j]
                        } else {
                            NONE
                        };
                        if t == NONE {
                            l.push(a);
                            continue;
                        }
                        // The address of a value whose class this body does not know.
                        let t = rt(Ty::of_bits(t));
                        if mods(t) != 0 && g.is_fat(t) {
                            for o in [0, g.pw] {
                                l.push(self.get(a, o as usize, g.pw as usize, false));
                            }
                        } else {
                            let k = kd(t);
                            if k != 0 {
                                l.push(self.value(a, 0, t, k));
                            } else if !g.is_unit(g.inner(t)) {
                                l.push(a);
                            }
                        }
                    }
                    if fun.is_some_and(|x| x.vari) && i.a & GENF != 0 {
                        let (p, _, n, _) = crate::cabi::callee(g, b, i.a);
                        self.variadic(&mut l, &p, n as usize);
                        let f = f.expect_fn();
                        targs = if g.fns[f].np == 0 {
                            Ty::NONE
                        } else {
                            g.own_args(f, targs)
                        };
                    }
                    let to = b.extra[x + 1];
                    let to = if to != NOREF { val!(to) } else { Cv::default() };
                    let at = b.at.binary_search_by_key(&(pc as u32), |a| a.i).ok().map(|a| b.at[a]);
                    let who = if b.track && !at.is_some_and(|a| a.here()) {
                        self.who
                    } else {
                        at.map_or_else(|| self.tok(), |a| a.tok)
                    };
                    if is(intr::CALLER) {
                        tmp[pc] = Cv::start_of(Within::object(crate::places::caller(g, who)));
                        pc += 1;
                        continue;
                    }
                    if is(intr::OTHER) {
                        if let Some(v) = self.heap(f.expect_fn(), &l) {
                            tmp[pc] = v;
                            pc += 1;
                            continue;
                        }
                    }
                    if fun.is_some_and(|x| x.cabi && !x.has_body()) {
                        if let Some(v) = self.soft(f.expect_fn(), &l) {
                            if to.is_pointer() {
                                for (o, v) in [(0, v), (8, v >> 64)] {
                                    self.put(to, o, 8, Cv::number(v as i64));
                                }
                            } else {
                                tmp[pc] = Cv::number(v as i64);
                            }
                            pc += 1;
                            continue;
                        }
                    }
                    let who = std::mem::replace(&mut self.who, who);
                    if self.depth >= g.limits().min(1000) {
                        self.bad("reached the configured maximum number of stack frames");
                    }
                    let code = self.code(f, targs);
                    self.depth += 1;
                    let r = match l[..] {
                        [p, n] if code.len && p.un | n.un == 0 && !n.is_pointer() => [n, Cv::default()],
                        _ => self.exec(&code, &l, to),
                    };
                    self.depth -= 1;
                    self.who = who;
                    if b.extra[x] & GRET != 0 {
                        if mods(ty) != 0 && g.is_fat(ty) {
                            self.put(to, 0, g.pw as usize, r[0]);
                            self.put(to, g.pw as usize, g.pw as usize, r[1]);
                        } else {
                            let y = g.layout(ty);
                            if y.kind != 0 {
                                self.put(to, 0, y.size as usize, r[0]);
                            }
                        }
                    }
                    (tmp[pc], second) = (r[0], r[1]);
                }
                op::RET2 => tmp[pc] = second,
                op::TRAP if i.x == 2 => {
                    self.bad("constructing invalid value: encountered a value of an uninhabited type")
                }
                op::TRAP => {
                    let at = b.at.binary_search_by_key(&(pc as u32), |a| a.i).ok().map(|at| b.at[at]);
                    self.panicked(at.and_then(|at| self.message_of(&i, at)))
                }
                _ => self.bad("unsupported operation in constant"),
            }
            pc += 1;
        };
        if base != 0 {
            if self.heaps != 0
                && self.mem[base..]
                    .iter()
                    .any(|m| matches!(m.heap, Heap::Allocated | Heap::Global))
            {
                for m in &mut self.mem[base..] {
                    if m.heap == Heap::No {
                        *m = Mem { heap: Heap::Gone, ..Mem::default() };
                    }
                }
            } else {
                self.mem.truncate(base);
            }
        }
        r
    }
    /// Puts what a call has behind the first `n` parameters of a C fn into memory, 16 bytes for each, as
    /// `intrinsics_::va_arg` takes it in constants.
    #[cold]
    fn variadic(&mut self, l: &mut Vec<Cv>, tys: &[Ty], n: usize) {
        let g = self.g;
        let named = tys[..n].iter().filter(|t| !g.is_unit(g.inner(**t))).count();
        let rest: Vec<Ty> = tys[n..].iter().map(|t| g.c_inner(*t)).collect();
        self.mem.push(Mem {
            bytes: vec![0; 16 * rest.len()],
            unset: vec![true; 16 * rest.len()],
            relocs: vec![],
            align: 16,
            ..Mem::default()
        });
        let to = Cv::start_of(Within::own(self.mem.len() - 1));
        for (i, t) in rest.iter().enumerate() {
            let (v, y) = (l[named + i], g.layout(*t));
            if !g.by_addr(tys[n + i]) {
                self.put(to, 16 * i, y.size as usize, v);
            } else {
                self.copy(Cv { v: 16 * i as i64, ..to }, v, *t, 1);
            }
        }
        l.truncate(named);
        l.push(to);
    }
    /// A routine for `f16` and `f128` that core only declares, see soft.rs.
    #[cold]
    fn soft(&mut self, f: FnId, l: &[Cv]) -> Option<u128> {
        let g = self.g;
        let x = &g.fns[f];
        if !g.in_core(x.module) {
            return None;
        }
        let l: Vec<u128> = l
            .iter()
            .zip(g.list(x.params))
            .map(|(v, t)| {
                if wide::is_wide(*t) {
                    let word = |o| self.get(*v, o, 8, false).v as u64 as u128;
                    word(0) | word(8) << 64
                } else {
                    v.v as u64 as u128 & (u128::MAX >> (128 - 8 * g.layout(*t).size))
                }
            })
            .collect();
        crate::fx::soft::native(g.link_name(x), &l)
    }
    /// Allocations of constants, by the name of the intrinsic; `None` if it is another one.
    #[cold]
    fn heap(&mut self, f: FnId, l: &[Cv]) -> Option<Cv> {
        let name = self.g.name(self.g.fns[f].name);
        if name == "const_allocate" {
            // rustc 1.100 takes 0 as 1.
            let align = l[1].v.max((l[1].v == 0) as i64);
            if align < 1 || align & (align - 1) != 0 || align >> 30 != 0 {
                self.bad("invalid alignment passed to `const_allocate`");
            }
            if l[0].v as u64 >> 30 != 0 {
                self.bad("a constant needs too much memory");
            }
            let n = l[0].v as usize;
            self.mem.push(Mem {
                bytes: vec![0; n],
                unset: vec![true; n],
                align: align as u32,
                heap: Heap::Allocated,
                ..Mem::default()
            });
            self.heaps += 1;
            return Some(Cv::start_of(Within::own(self.mem.len() - 1)));
        }
        if name.starts_with("type_") {
            let named = |p: Cv| {
                let o = p.within.as_object().filter(|_| p.v == 0)?;
                self.g.type_named(o)
            };
            let t = |i: usize| named(l[i]).unwrap_or_else(|| self.bad("this `TypeId` does not name a type"));
            let at = |o| Cv::start_of(Within::object(o));
            return Some(match name {
                "type_about" => Cv::number(self.g.facts_of(l[1].v, t(0))),
                "type_part" => at(self.g.name_obj(self.g.dyn_parts(t(0))[l[1].v as usize].0).0),
                "type_auto" => Cv::number(self.g.dyn_parts(t(0))[l[1].v as usize].1 as i64),
                "type_vtable" => self.g.vtable_if(t(0), t(1)).map_or(Cv::default(), at),
                _ => return None,
            });
        }
        if name != "const_deallocate" && name != "const_make_global" {
            return None;
        }
        let (p, free) = (l[0], name == "const_deallocate");
        // A constant may free what is not its own: that does nothing.
        if free && p.within.is_object() {
            return Some(p);
        }
        let m = p.within.as_own().and_then(|i| self.mem.get_mut(i));
        let Some(m) = m.filter(|m| p.v == 0 && m.heap == Heap::Allocated || m.heap == Heap::Global && free) else {
            self.bad(format!("the pointer passed to `{name}` does not point to a heap allocation"))
        };
        if !free {
            m.heap = Heap::Global;
            return Some(p);
        }
        if m.heap == Heap::Global {
            self.bad("a global allocation is deallocated in a constant");
        }
        if m.bytes.len() as i64 != l[1].v || m.align as i64 != l[2].v.max((l[2].v == 0) as i64) {
            self.bad("an allocation is freed with another size or alignment in a constant");
        }
        *m = Mem { heap: Heap::Gone, ..Mem::default() };
        self.heaps -= 1;
        Some(p)
    }
    /// Moves object `i`, and everything it points to, into the global object list.
    fn publish(&mut self, i: usize, cst: bool, into: u32) -> u32 {
        // The names of the initialiser itself are gone too, unless the value was built in place.
        let heap = self.mem.get(i).map_or(Heap::No, |m| m.heap);
        if heap == Heap::Allocated {
            self.bad("encountered `const_allocate` pointer in the final value that was not made global");
        }
        let cst = cst || heap == Heap::Global;
        if i >= self.mem.len() || heap == Heap::Gone || heap == Heap::No && i != 0 && self.gone[i] {
            // `&x` as the value of a block: rustc's borrow checker names that reference, not of a raw pointer.
            let (g, q) = (self.g, self.tok());
            let raw = (self.tk..self.tk + 2).any(|q| g.tok(q) == k::COLON && g.tok(q + 1) == k::STAR);
            let own = !raw && g.tok(q) == k::AND && g.tok(q + 2) == k::RC && g.tok(q - 1) != k::COLON;
            fail(if own { q } else { self.tk }, "encountered a dangling reference in a constant");
        }
        if self.mem[i].id != 0 {
            return self.mem[i].id;
        }
        if !self.mem[i].pieces.is_empty() {
            fail(self.tk, "encountered partial pointer in final value");
        }
        let rel = std::mem::take(&mut self.mem[i].relocs);
        let mut relocs: Vec<_> = rel
            .iter()
            .map(|&(o, c)| {
                let to = match c.within.as_object() {
                    Some(o) => o,
                    None => self.publish(c.within.as_own().unwrap(), false, NONE),
                };
                (o, to, c.v as u32)
            })
            .collect();
        let g = self.g;
        if relocs.iter().any(|r| g.ob(r.1 as usize).own.is_some()) {
            for r in &mut relocs {
                if let Some(c) = g.ob(r.1 as usize).own {
                    if let Some(own) = g.meant_static(c) {
                        r.1 = g.consts[own].obj.peek();
                    }
                }
            }
        }
        relocs.sort_unstable();
        if relocs.iter().any(|r| r.0 % self.g.pw != 0) {
            fail(0, "unsupported: address in a packed field of a constant or static");
        }
        let bytes = std::mem::take(&mut self.mem[i].bytes);
        let (mut unset, m) = (vec![], &self.mem[i].unset);
        if m.contains(&true) {
            let mut a = 0;
            while a < m.len() {
                if !m[a] {
                    a += 1;
                    continue;
                }
                let s = a;
                while a < m.len() && m[a] {
                    a += 1;
                }
                unset.push((s as u32, a as u32));
            }
        }
        let own = (into != NONE).then(|| self.g.ob(into as usize).own).flatten();
        // In a static, too, what has no size is nowhere: see `Obj::nowhere`.
        let none = into == NONE && bytes.is_empty();
        let x = Obj {
            bytes,
            unset,
            relocs,
            align: self.mem[i].align.max(1),
            cst,
            own,
            var: self.stat && !none,
            val: !self.stat || none,
        };
        self.mem[i].id = if into != NONE {
            fill(self.g, into, x);
            into
        } else {
            self.g.obj(x)
        };
        self.mem[i].id
    }
}
