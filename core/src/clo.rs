//! Closures and calls of values. A closure's body is compiled where it stands, into a `Body` of its own that shares the
//! inference table with the enclosing fn. What it captures, and how, is read off the finished IR; only then is the
//! closure value built. See docs/design/closures.md.
use super::*;
use crate::lex::Token;
use crate::util::Settled;

/// A closure of the fn being checked. Its types may still be inferred.
pub struct PClo {
    pub id: CloId,
    pub kind: CloKind,
    pub params: Ty,
    pub ret: Ty,
    pub caps: Vec<Ty>,
    pub real: Vec<Ty>, // see `Clo::real`; of `CORO` these and then `Clo::inner`
    pub tok: u32,
    pub at: Vec<u32>, // see `Clo::at`
    pub lends: Lends,
    pub body: Body,
    pub why: [(u32, u8); 2], // why it is not `Fn`, and not `FnMut`: the first use, and how
    pub once: bool,          // it was made where only `FnOnce` is asked for: so it is no more, whatever its body does
}
/// Does the future of an `async` closure refer to what the closure holds?
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lends {
    No,
    /// By a `&mut`: the closure is no `FnMut`, but a call leaves it where it is.
    Reborrowed,
    /// The future has to keep a closure that is called by value.
    Kept,
    /// Of the future: it keeps this closure.
    Keeps(CloId),
}
pub(super) const MOVE_: u8 = 2;
/// Notes taken while the body of a closure is compiled.
#[derive(Default)]
pub struct Notes {
    /// Accesses to variables of enclosing bodies: (instruction with the variable's address, variable).
    roots: Vec<(u32, u32)>,
    /// Uses that the IR does not show: (address, offset, use, type of the place).
    uses: Vec<(Ref, u32, u8, Ty)>,
    /// References whose use as a value is among those.
    taken: Vec<u32>,
    /// Reads that move nothing, whatever the type.
    peeks: Vec<u32>,
    /// The last of the instructions that `Fx::round` has made for the address of a field that is an object.
    ends: Vec<u32>,
    /// With drops, whose order this decides: all accesses to variables, as in `roots`, also those that were not kept.
    order: Vec<(u32, u32)>,
    /// Loads of the pointer of a box, whose type this is.
    boxes: Vec<(u32, Ty)>,
    /// Loads of a `&mut` of this type that is lent as a `&` or `*const`.
    lent: Vec<(u32, Ty)>,
    /// The same as `boxes` where the pointer is copied, as it is one that may be fat by instance: from where.
    copied: Vec<(Ref, u32, Ty)>,
    /// Where the accesses in `roots` are written, and `PClo::why`.
    at: Vec<u32>,
    why: [(u32, u8); 2],
    /// What the rules since 2021 would change: see migrate.rs.
    changes: u8,
    /// For `trim`, of the lists in the order there.
    settled: Settled<8>,
}
/// `size` bytes at `off` from node `node`.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    node: u32,
    off: u32,
    size: u64,
    ty: Ty,
}
/// A captured place: its value, or a reference to it. `reborrow`: the value is a reference, of which only the target is
/// borrowed. `bx`: it is the pointer in a box of that type.
#[derive(Clone, Copy)]
struct Item {
    var: u32,
    at: Place,
    val: bool,
    mode: u8,
    reborrow: bool,
    bx: Ty,
}
struct Use {
    acc: u32,
    it: Item,
}
type Addr = (u32, u32, u32);
/// Buffers of `captures`, kept from closure to closure.
#[derive(Default)]
pub struct Scratch {
    im: Vec<Addr>,
    lm: Vec<Addr>,
    nset: Vec<u8>,
    peek: Vec<bool>,
    taken: Vec<bool>,
    uses: Vec<Use>,
    of: Vec<u32>,
}

impl Fx<'_> {
    // ------------------------------------------------------------ callable types
    /// What this body knows of the closure `t`, if it is one of its own.
    pub(super) fn own_closure(&self, t: Ty) -> Option<&PClo> {
        let Some(Tk::Closure(c, _)) = self.g.itself(t) else {
            return None;
        };
        self.pclos.binary_search_by_key(&c, |x| x.id).ok().map(|i| &self.pclos[i])
    }
    pub(super) fn clo_of(&self, t: Ty) -> &PClo {
        self.own_closure(t).expect("a closure of this body")
    }
    pub(super) fn elems(&self, t: Ty) -> Vec<Ty> {
        let t = self.sh(t);
        if t == t::UNIT {
            return vec![];
        }
        let Lt::Tuple(s) = self.lk(t) else {
            self.err("the parameters of `Fn` traits must be a tuple")
        };
        (0..s.len()).map(|i| self.telem(s, i)).collect()
    }
    /// The parameters of something that can be called, as the `Fn` traits have them.
    pub(super) fn plist(&mut self, l: &[Ty]) -> Ty {
        if l.is_empty() {
            t::UNIT
        } else {
            self.tuple(l)
        }
    }
    /// The signature of a fn item type.
    fn fn_sig(&mut self, f: FnId, a: Ty) -> (Ty, Ty) {
        let l = self.elems(a);
        let gv = self.ltl.len() as u32;
        self.ltl.extend(l);
        let f = self.g.fns[f];
        let l: Vec<Ty> = (0..f.params.len())
            .map(|i| {
                let t = self.g.list(f.params)[i as usize];
                self.inst(t, gv)
            })
            .collect();
        (self.plist(&l), self.inst(f.ret, gv))
    }
    /// `G::callable` with inference variables and parameters.
    pub(super) fn callable(&mut self, t: Ty) -> Option<(CallBy, Ty, Ty)> {
        let t = self.sh(t);
        if mods(t) != 0 {
            let (k, i) = self.der(t);
            let (c, p, r) = self.callable(i)?;
            return match k {
                REF if c == CallBy::Fn => Some((c, p, r)),
                MUTREF if c >= CallBy::FnMut => Some((CallBy::FnMut, p, r)),
                _ => None,
            };
        }
        if self.is_param(t) || self.dynamic(t) {
            match self.lk(t) {
                Lt::Opq(..) => self.know(t),
                Lt::Dyn(..) => self.know_dyn(t),
                _ => self.ask_about(t),
            }
            for tr in [FN, FNMUT, FNONCE] {
                let Some(i) = self.env.iter().position(|b| {
                    b.tr == tr && {
                        let x = self.pair(b.args).0;
                        x == t || Ty::any_local([x, t]) && self.same(x, t) == Answer::Yes
                    }
                }) else {
                    continue;
                };
                let a = self.env[i].args;
                return Some((fn_rank(tr), self.pair(a).1, self.proj(OUTPUT, a, self.p)));
            }
            return None;
        }
        match self.lk(t) {
            Lt::FnPtr(l, _) => {
                let l = self.elems(l);
                let n = marks(&l).0;
                if self.unsized_(l[n]) {
                    return None;
                }
                Some((CallBy::Fn, self.plist(&l[..n]), l[n]))
            }
            Lt::FnDef(f, a) => {
                let (p, r) = self.fn_sig(f, a);
                Some((CallBy::Fn, p, r))
            }
            // Alloc has impls for this, which need values without a known size.
            Lt::App(a, ..) if self.g.is_lang(a, La::BOX) => {
                let Lt::App(_, s) = self.lk(t) else { unreachable!() };
                let i = self.telem(s, 0);
                self.callable(i)
            }
            Lt::Link(_) if !t.is_local() && matches!(self.g.itself(t), Some(Tk::Closure(..))) => {
                let Some(c) = self.own_closure(t) else {
                    return self.g.callable(t);
                };
                Some((c.kind.call()?, c.params, c.ret))
            }
            _ => None,
        }
    }
    /// Fails if `t` is a closure of this body that is not `tr` because of what it does with its captures: where rustc
    /// says so.
    #[cold]
    pub(super) fn wrong_kind(&self, mut tr: TraitId, t: Ty, tk: u32) {
        let mut t = self.sh(t);
        // Behind a `&`, it has to be `Fn` for any of them.
        while mods(t) != 0 {
            let (kind, inner) = self.der(t);
            if kind == REF {
                tr = FN;
            }
            t = self.sh(inner);
        }
        if t.is_local() {
            return;
        }
        let Some(c) = self.own_closure(t) else { return };
        let asked = fn_rank(tr);
        let Some(is) = c.kind.call().filter(|is| *is < asked) else {
            return;
        };
        let (at, mode) = c.why[2 - asked as usize];
        let (trait_, only) = (asked.name(), is.name());
        // One that is made before says itself what it is.
        if at == NONE || c.tok < tk && self.g.tok(c.tok - 1) != k::AND {
            fail(
                c.tok,
                format!(
                    "expected a closure that implements the `{trait_}` trait, but this closure only implements \
                    `{only}`"
                ),
            );
        }
        // What a closure within it takes shows where that begins, what another body does at its end.
        let (at, name) = if self.g.tok(at).kind() == k::IDENT {
            (at, self.g.name(self.g.tok(at).payload()))
        } else if matches!(self.g.tok(at), k::OR | k::OROR)
            || [s::MOVE, s::ASYNC].iter().any(|w| self.g.tok(at) == kw(*w))
        {
            (at, "a value")
        } else {
            (c.tok, "a value")
        };
        fail(
            at,
            if mode == MOVE_ {
                format!("cannot move out of `{name}`, a captured variable in an `{trait_}` closure")
            } else {
                let what = if crate::spans::assigned(self.g, at) {
                    format!("cannot assign to `{name}`")
                } else {
                    format!("cannot borrow `{name}` as mutable")
                };
                format!("{what}, as it is a captured variable in a `{trait_}` closure")
            },
        );
    }
    /// Is it an `async` closure of this body whose future refers to it? That is no `FnMut`.
    pub(super) fn lending(&self, t: Ty) -> bool {
        let t = self.sh(t);
        !t.is_local() && self.own_closure(t).is_some_and(|c| c.lends != Lends::No)
    }
    #[inline(never)]
    pub(super) fn fn_sel(&mut self, tr: TraitId, me: Ty, args: Ty) -> Pick {
        let mut x = me;
        while mods(x) != 0 {
            x = self.deref_ty(x).1;
        }
        if self.is_var(x) {
            return Pick::Maybe;
        }
        // Only safe ones, with any ABI.
        if match self.lk_any(x) {
            Lt::FnPtr(l, _) => marks(&self.elems(l)).1 & 6 != 0,
            Lt::FnDef(f, _) => {
                let f = &self.g.fns[f];
                f.unsaf || f.vari
            }
            _ => false,
        } {
            return Pick::No;
        }
        if tr != FNONCE && (!self.lend_ok && self.lending(x) || self.is_once(x)) {
            return Pick::No;
        }
        let want = self.pair(args).1;
        match self.callable(me) {
            Some((k, p, _)) if k >= fn_rank(tr) && self.same(p, want) != Answer::No => Pick::Builtin,
            _ => Pick::No,
        }
    }

    // ------------------------------------------------------------ fn values
    /// The left operand of an operator turns out to be of a type that has it by an impl, `&i32` say: then the body is
    /// read once more, as for `late_cast`.
    #[cold]
    fn late_op(&mut self, o: Op, x: Ty, y: Ty, out: Ty, tk: u32) -> bool {
        let traits = [La::MUL, La::DIV, La::REM, La::ADD, La::SUB, La::SHL, La::SHR, La::BITAND, La::BITXOR, La::BITOR];
        let Some(&(_, at)) = self.binops.iter().rev().find(|b| b.0 == tk) else {
            return false;
        };
        if matches!(self.lk_any(x), Lt::IntVar | Lt::FloatVar) || self.prim(x) {
            return false;
        }
        if o.is_comparison() {
            let own = if mods(x) != 0 {
                self.der(x).0 <= MUTREF
            } else {
                x != t::NEVER && !matches!(self.lk_any(x), Lt::FnPtr(..))
            };
            if own {
                self.late_types.push(LateType { ty: x, at: LateAt::Left(at), from: None });
            }
            return own;
        }
        let Some(t) = traits.get(o as usize) else { return false };
        let Some(tr) = self.lang_trait(*t) else { return false };
        let args = self.tuple(&[x, y]);
        let r = self.item_ty(Bound { tr: tr.into(), args }, s::OUTPUT, tk);
        self.late_types.push(LateType { ty: x, at: LateAt::Left(at), from: None });
        self.unify(r, out)
    }
    /// The same for the right operand of a number.
    #[cold]
    fn late_right(&mut self, o: Op, x: Ty, y: Ty, out: Ty, tk: u32) -> bool {
        let traits = [La::MUL, La::DIV, La::REM, La::ADD, La::SUB, La::SHL, La::SHR, La::BITAND, La::BITXOR, La::BITOR];
        let Some(&(_, at)) = self.binops.iter().rev().find(|b| b.0 == tk) else {
            return false;
        };
        let Some(tr) = traits.get(o as usize).and_then(|t| self.lang_trait(*t)) else {
            return false;
        };
        let args = self.tuple(&[x, y]);
        self.fuel = FUEL;
        if !self.may(tr.into(), args, 0) {
            return false;
        }
        let r = self.item_ty(Bound { tr: tr.into(), args }, s::OUTPUT, tk);
        self.late_types.push(LateType { ty: y, at: LateAt::Right(at), from: None });
        self.unify(r, out)
    }
    /// Is it the type of a parameter of a closure, `|x|`, that nothing has told so far? A number may be added to a `T`
    /// or a `&T`: as in rustc it says nothing of that then.
    #[inline]
    pub(super) fn is_untold(&self, t: Ty) -> bool {
        !self.untold.is_empty() && self.is_var(t) && {
            let t = self.sh(t);
            self.on() && self.untold.iter().any(|v| self.sh(*v) == t)
        }
    }
    pub(super) fn is_number(&self, t: Ty) -> bool {
        let t = self.sh(t);
        is_int(t) || is_float(t) || self.open_number(t)
    }
    /// Does the crate of this body see an impl by which `o` compares the number `t` with something else than its own
    /// type?
    fn others_compare(&mut self, o: Op, t: Ty) -> bool {
        let g = self.g;
        let tr = self.lang_tr(if matches!(o, op::EQ | op::NE) {
            La::EQ
        } else {
            La::PARTIAL_ORD
        });
        let of_others = |t: Ty| {
            let mut l = g.impls_for(tr, g.head(t), || None);
            std::iter::from_fn(move || l.next(g))
                .map(|x| x.1)
                .filter(move |im| g.trargs(tr, &im.args)[1] != t)
        };
        let t = self.sh(t);
        let impls: Vec<TImpl> = if !t.is_local() {
            of_others(t).collect()
        } else {
            (0..t::NPRIM)
                .map(Ty::at)
                .filter(|t| is_int(*t) || is_float(*t))
                .flat_map(of_others)
                .collect()
        };
        !impls.is_empty() && self.sees_any(&impls)
    }
    /// Decides an operator once its left operand is known.
    #[cold]
    pub(super) fn prove_op(&mut self, o: Op, a: Ty, tk: u32) -> bool {
        let l = self.elems(a);
        let (x, y) = (self.sh(l[0]), self.sh(l[1]));
        let shift = o == op::SHL || o == op::SHR;
        if self.is_var(x) {
            return false;
        }
        if o.is_comparison() && self.on() && self.is_number(x) {
            if self.is_var(y) && self.others_compare(o, x) {
                return false;
            }
            // `1 == *d` where `d` turns out to be a `&i32_le`.
            if !self.is_var(y) && !self.prim(y) {
                if let Some(&(_, at)) = self.binops.iter().rev().find(|b| b.0 == tk) {
                    self.late_types.push(LateType { ty: y, at: LateAt::Right(at), from: None });
                    return true;
                }
            }
        }
        // One of 128 bits is in two registers, which an open type is not.
        if !o.is_comparison() && self.is_number(x) && !self.wide(x) {
            if self.is_untold(y) {
                return false;
            }
            // `9 - y` where `y` turns out to be a `&i32`: the body is read once more.
            if self.on() && !self.is_var(y) && !self.prim(y) && self.late_right(o, x, y, l[2], tk) {
                return true;
            }
        }
        if x.is_local()
            && (matches!(self.lk_any(x), Lt::IntVar) && (shift || !is_int(y))
                || matches!(self.lk_any(x), Lt::FloatVar) && !is_float(y))
        {
            return false;
        }
        if !x.is_prim() && self.on() && self.late_op(o, x, y, l[2], tk) {
            return true;
        }
        if shift && self.is_var(y) {
            return false;
        }
        let fits = if shift {
            is_int(y) || matches!(self.lk_any(y), Lt::IntVar)
        } else {
            self.unify(x, y)
        };
        if !fits {
            self.unlike(tk, x, y).raise();
        }
        let x = self.sh(x);
        let cmp = o.is_comparison();
        let ptr = mods(x) != 0 && self.der(x).0 > MUTREF && self.cls(x) == Cls::Scalar
            || matches!(self.lk_any(x), Lt::FnPtr(_, _));
        if !(is_int(x)
            || is_float(x) && (cmp || matches!(o, op::MUL | op::DIV | op::REM | op::ADD | op::SUB))
            || x == t::BOOL && (cmp || matches!(o, op::AND | op::OR | op::XOR))
            || cmp && (x == t::CHAR || x == t::NEVER || ptr))
        {
            fail(tk, format!("no such operation on type `{}`", self.tn(x)));
        }
        if o == op::REM && is_float(x) && !self.cmode && !self.rems.0.contains(&(tk, x)) {
            self.rems.0.push((tk, x));
            self.rems.1 = true;
        }
        if !cmp && !self.unify(x, l[2]) {
            self.unlike(tk, l[2], x).raise();
        }
        true
    }
    /// Do arguments or the result of a C fn go where only its whole signature tells?
    #[inline(never)]
    pub(super) fn c_open(&self, f: &Func) -> bool {
        f.params.len() > 6
            || f.win
            || self
                .g
                .list(f.params)
                .iter()
                .chain([&f.ret])
                .any(|t| is_float(*t) || !matches!(self.cls(*t), Cls::Unit | Cls::Scalar))
    }

    /// May this have a `Fn` trait by an impl?
    #[inline]
    pub(super) fn may_impl_fn(&self, t: Ty) -> bool {
        mods(t) != 0
            || matches!(self.lk_any(t), Lt::App(..))
            || !t.is_local() && matches!(self.g.itself(t), Some(Tk::Struct(_) | Tk::Enum(_)))
    }
    /// Has the crate that is read, which may be another one, this feature?
    pub fn has_feat(&self, f: Feature) -> bool {
        match crate::image::away() {
            None => self.g.feat(f),
            Some(m) => self.g.crates.iter().any(|c| c.root == m && c.feats.has(f)),
        }
    }

    // ------------------------------------------------------------ arguments

    // ------------------------------------------------------------ closures
    fn is_once(&self, t: Ty) -> bool {
        let t = self.sh(t);
        !t.is_local() && self.own_closure(t).is_some_and(|c| c.once)
    }
    /// `return` in a closure: how the value travels depends on its type, which may have become known only now, or not
    /// yet.
    #[inline(never)]
    pub(super) fn clo_ret(&mut self, e: E) {
        let rt = self.sh(self.ret);
        match self.cls(rt) {
            Cls::Agg if self.regs(rt) => {
                let room = self.coro.room;
                let d = if room.p != NOREF && e.v() == M(room.p, 0) {
                    room
                } else {
                    let d = self.memlocal(rt);
                    self.put(d, e);
                    d
                };
                self.exit_to(0);
                self.u(d.p);
                let p = self.b.sret;
                self.u(p);
                self.raw(op::RETG, Mode::NONE, rt, d.p, p);
            }
            Cls::Agg => {
                let d = Dst { p: self.b.sret, off: 0 };
                self.put(d, e);
                if self.far() && self.to_far(Inst::new(op::RET, t::UNIT, NOREF, NOREF)) {
                    self.ghost = false;
                    return;
                }
                self.exit_to(0);
                self.raw(op::RET, Mode::NONE, t::UNIT, NOREF, NOREF);
            }
            _ => {
                let e = self.rv(e);
                let (a, b) = match e.v() {
                    S(a) => (a, NOREF),
                    F(a, b) => (a, b),
                    _ => (NOREF, NOREF),
                };
                self.exit_to(0);
                if a != NOREF {
                    self.u(a);
                }
                if b != NOREF {
                    self.u(b);
                }
                self.raw(op::RET, Mode::NONE, t::UNIT, a, b);
            }
        }
        (self.dead, self.ghost) = (true, false);
    }
    /// Instruction `r` gives the address of a field whose place depends on the object that it is.
    #[cold]
    pub(super) fn note_end(&mut self, r: Ref) {
        if self.incl && rk(r) == TMP {
            self.notes.ends.push(ri(r) as u32);
        }
    }

    // ------------------------------------------------------------ captures

    // ------------------------------------------------------------ end of the enclosing fn
    /// Publishes the closures of the fn, now that all types are known.
    #[inline(never)]
    pub(super) fn finish_closures(&mut self) {
        let g = self.g;
        let mut l = std::mem::take(&mut self.pclos);
        let known = |s: &Self, t: Ty, tk: u32| {
            let t = s.norm(t, true);
            if t.is_local() {
                fail(tk, "type annotations needed");
            }
            t
        };
        for (n, c) in l.iter().enumerate() {
            // One of an image is as it was: others may be looking at it.
            if let Some(args) = self.made_for {
                g.wclos.lock().unwrap().insert((self.cur.unwrap(), n as u32, args), c.id);
            }
            if c.id < g.base.clos {
                continue;
            }
            if self.made_for.is_none() {
                let x = &g.clos[c.id];
                let up = x.up.peek();
                x.sibling
                    .set(l[..n].iter().filter(|c| g.clos[c.id].up.peek() == up).count() as u32);
                let within = match (self.cur, crate::pre::Reading::of()) {
                    (Some(f), _) => CloIn::Fn(f, n as u32),
                    (None, Some(c)) => CloIn::Const(c),
                    (None, None) => CloIn::Other,
                };
                x.within.set(within.into());
            }
            let (params, ret) = (known(self, c.params, c.tok), known(self, c.ret, c.tok));
            let caps: Vec<Ty> = c.caps.iter().map(|t| known(self, *t, c.tok)).collect();
            let real: Vec<Ty> = c.real.iter().map(|t| known(self, *t, c.tok)).collect();
            if (!c.kind.is_block() || c.kind.is_coroutine())
                && [params, ret].iter().chain(&real).any(|t| g.has_closure(*t, c.id))
            {
                fail(c.tok, "closure/coroutine type that references itself");
            }
            let caps0 = g.add_list(&caps);
            let x = &g.clos[c.id];
            if c.kind.is_block() {
                x.inner.set(g.add_list(&real[x.st.peek() as usize..]));
                x.at.set(g.states.extend(&c.at));
            }
            x.lends.set(c.lends == Lends::Kept);
            if let Lends::Keeps(closure) = c.lends {
                x.lent.set(Some(closure));
            }
            x.caps.set(caps0);
            x.params.set(params);
            x.ret.set(ret);
            x.real.set(if real == caps { caps0 } else { g.add_list(&real) });
            x.kind.set(c.kind);
        }
        if let Some(cur) = self
            .cur
            .filter(|f| self.made_for.is_none() && g.fns[*f].np != 0 && !l.is_empty())
        {
            let of = l.iter().enumerate().map(|(n, c)| ((cur, n as u32), c.id));
            g.first_clos.lock().unwrap().extend(of);
        }
        for c in &mut l {
            std::mem::swap(&mut self.b, &mut c.body);
            self.b.ltres = std::mem::take(&mut c.body.ltres);
            self.p = c.tok;
            self.settle_calls();
            self.b.settle(g);
            if !self.b.arrs.is_empty() {
                crate::arrays::arrays(g, &mut self.b);
            }
            self.verify(crate::verify::Step::Finished);
            c.body.ltres = std::mem::take(&mut self.b.ltres);
            g.set_clo_kept(c.id, self.b.keep(g));
            std::mem::swap(&mut self.b, &mut c.body);
        }
        self.pool.extend(l.drain(..).map(|c| c.body));
        self.pclos = l;
    }
}
