//! Closures and calls of values. A closure's body is compiled where it stands, into a `Body` of its own that shares the
//! inference table with the enclosing fn. What it captures, and how, is read off the finished IR; only then is the
//! closure value built. See docs/design/closures.md.
use super::{
    lifetimes::{slot, Sig, Slot, BOUND, STATIC},
    migrate::Part,
    *,
};
use crate::lex::Token;
use crate::util::{retain_from, Buckets, Settled};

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
/// How a place is used, strongest last.
pub(super) const READ: u8 = 0;
pub(super) const WRITE: u8 = 1;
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
impl Notes {
    /// Addresses of what references are made to.
    pub(super) fn borrows(&self) -> impl Iterator<Item = Ref> + '_ {
        self.uses.iter().filter(|u| u.2 != MOVE_).map(|u| u.0)
    }
    fn clear(&mut self) {
        self.roots.clear();
        self.uses.clear();
        self.taken.clear();
        self.peeks.clear();
        self.ends.clear();
        self.order.clear();
        self.boxes.clear();
        self.lent.clear();
        self.copied.clear();
        self.at.clear();
        self.settled.clear();
    }
}
/// Step from a captured variable to a place in it. `off`: constant offset in the parent before the step.
#[derive(Clone, Copy, PartialEq)]
enum Step {
    Var(u32),
    Field(u32, Ty),
    Deref(Through),
    Elem,
}
/// What a dereference goes through.
#[derive(Clone, Copy, PartialEq)]
struct Through {
    /// The type of the pointer, as it is read.
    pointer: Ty,
    /// Of the box that it is in, or `NONE`.
    boxed: Ty,
    /// Of the `&mut` that is there, if it is read as a `&`, or `NONE`. That is what a `move` closure holds.
    lent: Ty,
}
#[derive(Clone, Copy, PartialEq)]
struct Node {
    par: u32,
    off: u32,
    step: Step,
}
impl Node {
    fn key(&self) -> (u32, u32) {
        let step = match self.step {
            Step::Var(i) | Step::Field(i, _) => i,
            Step::Deref(..) | Step::Elem => 0,
        };
        (self.par, self.off ^ step << 8)
    }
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
/// Paths by their place: node and offset.
#[derive(Default)]
struct PathsAt {
    list: Vec<((u32, u32), u32)>,
    index: Buckets,
}
/// The node of a captured variable, and the offset from there, that an address is at.
fn node_of(im: &[Addr], lm: &[Addr], (r, off): (Ref, u32)) -> Option<(u32, u32)> {
    let m = match rk(r) {
        TMP => im[ri(r)],
        LOC => lm[ri(r)],
        _ => return None,
    };
    (m.0 != 0).then(|| (m.0 - 1, m.1.wrapping_add(off)))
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
fn blank<T: Clone>(v: &mut Vec<T>, n: usize, x: T) {
    v.clear();
    v.resize(n, x);
}
const INF: u64 = 1 << 40;

/// Is the closure at `tk` that of an `iter!`?
pub(super) fn of_iter(g: &G, tk: u32) -> bool {
    g.tok(tk - 2) == k::BANG && g.tok(tk - 3).kind() == k::MACID && g.name(g.tok(tk - 3).payload()) == "iter"
}
impl Fx<'_> {
    // ------------------------------------------------------------ callable types
    pub(super) fn clo_of(&self, t: Ty) -> &PClo {
        let Some(Tk::Closure(c, _)) = self.g.itself(t) else {
            unreachable!()
        };
        let i = self.pclos.partition_point(|x| x.id < c);
        &self.pclos[i]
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
                if self.pclos.is_empty() {
                    return self.g.callable(t);
                }
                let c = self.clo_of(t);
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
        if t.is_local() || self.pclos.is_empty() || !matches!(self.g.itself(t), Some(Tk::Closure(..))) {
            return;
        }
        let c = self.clo_of(t);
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
        !self.pclos.is_empty()
            && !t.is_local()
            && mods(t) == 0
            && matches!(self.g.itself(t), Some(Tk::Closure(..)))
            && self.clo_of(t).lends != Lends::No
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
    /// The most that is asked of the closure that goes where `want` is expected: `FNONCE`, `FNMUT`, `FN` or `NONE`.
    #[cold]
    fn asked_kind(&mut self, want: Ty) -> Option<TraitId> {
        if want == Ty::NONE {
            return None;
        }
        let w = self.sh(want);
        if self.dynamic(w) {
            return self.callable(w).map(|(kind, ..)| kind.trait_id());
        }
        if !self.is_var(w) {
            return None;
        }
        let mut most = None;
        for i in 0..self.pending.len() {
            let b = Bound { tr: self.pending[i].tr, args: self.pending[i].args };
            if !b.tr.is_trait() || !is_fn_trait(b.tr) || self.trself(b.tr.expect_trait(), b.args) != w {
                continue;
            }
            most = most.max(b.tr.as_trait());
        }
        most
    }
    /// The fn pointer type that the closure at `tk` is cast to, with nothing around it but parentheses and blocks, or
    /// `NONE`: `(|x| *x) as fn(&u32) -> u32`.
    #[inline]
    fn cast_to_fn(&mut self, tk: u32) -> Ty {
        if matches!(self.g.tok(tk - 1).kind(), k::LP | k::LC | k::NTO) {
            self.cast_to_fn0(tk)
        } else {
            Ty::NONE
        }
    }
    #[inline(never)]
    fn cast_to_fn0(&mut self, tk: u32) -> Ty {
        let g = self.g;
        let (mut l, mut r) = (tk - 1, 0);
        loop {
            let open = g.tok(l).kind();
            if !matches!(open, k::LP | k::LC | k::NTO) {
                return Ty::NONE;
            }
            let end = l + g.tok(l).payload();
            // All of the group, and no tuple or statement.
            if r == 0 && self.has_semi(l + 1, end)
                || r != 0 && end != r + 1
                || open == k::LP && self.comma(l + 1, end) != end
            {
                return Ty::NONE;
            }
            (l, r) = (l - 1, end);
            if open == k::LC && matches!(g.tok(l), x if x == kw(s::UNSAFE) || x == kw(s::CONST)) {
                l -= 1;
            }
            // A call, or the block of an `if`.
            let before = g.tok(l).kind();
            if open == k::LP && matches!(before, k::IDENT | k::MACID | k::RP | k::RB | k::GT | k::SHR | k::NTC)
                || open == k::LC && !matches!(before, k::LP | k::LB | k::LC | k::NTO | k::COMMA | k::EQ)
            {
                return Ty::NONE;
            }
            if g.tok(r + 1) == kw(s::AS) {
                break;
            }
        }
        let p = std::mem::replace(&mut self.p, r + 2);
        let to = self.ty();
        self.p = p;
        if matches!(self.lk_any(to), Lt::FnPtr(..)) {
            to
        } else {
            Ty::NONE
        }
    }
    /// Is there a `;` from `q` to `end` that is not in a group?
    fn has_semi(&self, mut q: u32, end: u32) -> bool {
        while q < end {
            match self.g.tok(q).kind() {
                k::SEMI => return true,
                k::LP | k::LB | k::LC | k::NTO => q += self.g.tok(q).payload(),
                _ => {}
            }
            q += 1;
        }
        false
    }
    /// The signature that is expected of a closure where `want` is: from a fn pointer type, or from the bounds on a
    /// type not known yet.
    fn expected_sig(&mut self, want: Ty) -> (Option<Ty>, Option<Ty>) {
        if want == Ty::NONE {
            return (None, None);
        }
        let w = self.sh(want);
        if let Lt::FnPtr(l, _) = self.lk_any(w) {
            let l = self.elems(l);
            let (n, m) = marks(&l);
            return if m & 1 != 0 {
                (None, None)
            } else {
                (Some(self.plist(&l[..n])), Some(l[n]))
            };
        }
        if self.dynamic(w) {
            return match self.callable(w) {
                Some((_, p, r)) => (Some(p), Some(r)),
                None => (None, None),
            };
        }
        if !self.is_var(w) {
            return (None, None);
        }
        let mut todo: Vec<Bound> = self.pending.iter().map(|o| Bound { tr: o.tr, args: o.args }).collect();
        let (mut ps, mut ret) = (None, None);
        let mut i = 0;
        while i < todo.len() {
            let b = todo[i];
            i += 1;
            if b.tr.as_operator().is_some() {
                continue;
            }
            if !b.tr.is_trait() {
                if b.tr != Asks::item(OUTPUT) {
                    continue;
                }
                let (a, r) = self.pair(b.args);
                let (f, p) = self.pair(a);
                if self.sh(f) == w {
                    if ps.is_none_or(|q| q == p || !self.norm(p, false).is_local()) {
                        ps = Some(p);
                    }
                    ret = Some(r);
                    if !self.norm(p, false).is_local() {
                        break;
                    }
                }
                continue;
            }
            if self.trself(b.tr.expect_trait(), b.args) != w {
                continue;
            }
            if is_fn_trait(b.tr) {
                let p = self.pair(b.args).1;
                if ps.is_none_or(|q| self.norm(q, false).is_local() && !self.norm(p, false).is_local()) {
                    ps = Some(p);
                }
                continue;
            }
            if b.tr.as_trait().is_some_and(|tr| tr < NBT) || i > 1000 {
                continue;
            }
            let t = self.g.traits[b.tr.expect_trait()];
            if t.ns == 0 {
                continue;
            }
            let l = if t.np == 1 { vec![b.args] } else { self.elems(b.args) };
            let gv = self.ltl.len() as u32;
            self.ltl.extend(l);
            for s in self.g.bounds.slice(t.b0 as usize, t.ns as usize) {
                let args = self.inst(s.args, gv);
                todo.push(Bound { tr: s.tr, args });
            }
        }
        (ps, ret)
    }

    // ------------------------------------------------------------ fn values
    /// Fn `f` used as a value: its type arguments are at `ltl[gv..]`.
    pub(super) fn fn_value(&mut self, f: FnId, gv: u32, tk: u32) -> E {
        let fun = self.g.fns[f];
        if !fun.home.is_own() || fun.nb != 0 {
            self.oblige_call(f, gv);
        }
        let l: Vec<Ty> = (gv..gv + fun.np as u32)
            .map(|i| self.norm(self.ltl[i as usize], false))
            .collect();
        if f == self.g.traits[CLONE].f0 {
            // It has no code: `|x| x.clone()`.
            let (t, u) = (l[0], self.ptr_to(l[0], REF));
            return self.closure_with(tk, false, &[u], t, ND, |s, v| {
                let e = s.pre(E::new(u, v[0]));
                let a = s.args.len();
                s.push_arg(e);
                s.clone_(a, t, ND)
            });
        }
        let a = self.tuple(&l);
        self.tl_fn_named(f, gv);
        self.sized_named(f, a);
        if fun.np != 0 {
            self.note_unsized_values(f, &l, tk);
        }
        E::new(self.mkfndef(f, a), Unit)
    }
    /// Fn `f` with type arguments `args` is named as a value: which types that may have no size does it take as values?
    /// Whether they have one is asked when they are known, unless the crate allows parameters without a size.
    fn note_unsized_values(&mut self, f: FnId, args: &[Ty], tk: u32) {
        let fun = &self.g.fns[f];
        for ty in self.g.list(fun.params) {
            let number = ty.param_number();
            let Some(arg) = args.get(number as usize) else { continue };
            if number < 64 && self.relaxed_of(f) >> number & 1 != 0 && !self.has_feat(crate::mac::UNSZ) {
                self.unsized_values.push((*arg, tk));
            }
        }
    }
    #[cold]
    pub(super) fn check_unsized_values(&mut self) {
        for (ty, tk) in std::mem::take(&mut self.unsized_values) {
            let ty = self.norm(ty, true);
            if self.unsized_(ty) || self.may_open(ty) && !self.env_asks_size(ty) {
                self.no_size(ty, tk);
            }
        }
    }
    /// A builtin method as a fn, which has no code: `|a, b| a.name(b)`, or the call of one, `T::name(a, b)`.
    #[cold]
    pub(super) fn method_value(&mut self, ty: Ty, name: u32, tk: u32) -> E {
        let ty = self.sh(ty);
        let (ps, ret) = (vec![ty; if name == s::WNEG { 1 } else { 2 }], ty);
        if self.t().kind() == k::LP {
            // Called at once.
            let mut l = [E::new(ty, Unit); 2];
            let ns = std::mem::replace(&mut self.nostruct, false);
            self.p += 1;
            let mut t0 = 0;
            for (i, &p) in ps.iter().enumerate() {
                if self.t() == k::RP {
                    self.arity(ps.len() as u32);
                }
                let e = self.expr(p, ND);
                let e = self.coerce(e, p);
                let e = self.rv(e);
                l[i] = if i + 1 < ps.len() { self.over_left(e) } else { e };
                if i == 0 {
                    t0 = self.pos();
                }
                if !self.eat(k::COMMA) && self.t() != k::RP {
                    self.err("expected `,` or `)`");
                }
            }
            self.hzv(l[0].v(), t0);
            if self.t() == k::HASH {
                self.elem();
            }
            if !self.eat(k::RP) {
                self.arity(ps.len() as u32);
            }
            self.nostruct = ns;
            return self.calc(name, ty, l[0], l[1]);
        }
        self.closure_with(tk, false, &ps, ret, ND, |s, v| {
            let a = s.rv(E::new(ps[0], v[0]));
            let b = if ps.len() == 2 { s.rv(E::new(ty, v[1])) } else { a };
            s.calc(name, ty, a, b)
        })
    }
    /// What the builtin method `name` of `ty` says of values.
    #[cold]
    fn calc(&mut self, name: u32, ty: Ty, a: E, b: E) -> E {
        match a.v() {
            _ if is_wide(ty) => {
                let a = self.wread(a);
                if name == s::WNEG {
                    self.wneg(a, true)
                } else {
                    self.warith(
                        match name {
                            s::WADD => op::WADD,
                            s::WSUB => op::WSUB,
                            _ => op::WMUL,
                        },
                        a,
                        b,
                    )
                }
            }
            S(a) => {
                let z = self.imm(0);
                let b = if name == s::WNEG { z } else { self.s(b) };
                E::new(
                    ty,
                    S(match name {
                        s::WNEG => self.bin(op::WSUB, ty, z, a),
                        s::WADD => self.bin(op::WADD, ty, a, b),
                        s::WSUB => self.bin(op::WSUB, ty, a, b),
                        _ => self.bin(op::WMUL, ty, a, b),
                    }),
                )
            }
            _ => unreachable!(),
        }
    }
    /// A tuple struct or variant as a fn item: one for each, see `G::ctor_fn`.
    pub(super) fn ctor_value(&mut self, x: Def, ty: Ty, fields: u32, n: u32, tk: u32) -> E {
        for f in self.g.fields.slice(fields as usize, n as usize) {
            self.see_field(f, tk);
        }
        let gv = self.app_args(ty);
        let f = self.g.ctor_fn(x);
        self.fn_value(f, gv, tk)
    }
    /// The body of one: its parameters are the fields.
    pub(super) fn ctor_body(&mut self, x: Def, ty: Ty, ptys: &[Ty], pls: &[V]) {
        let fields = if dk(x) == d::VARIANT {
            self.g.variants[di(x)].fields
        } else {
            self.g.adts[AdtId::of(x)].fields
        };
        let (ds, r) = self.aggdst(ty, self.rdst);
        self.tag(x, ds, ty);
        for (i, &t) in ptys.iter().enumerate() {
            let (_, p, off) = self.fplace(ty, ds.p, ds.off, fields + i as u32);
            self.put(Dst { p, off }, E::new(t, pls[i]));
        }
        self.ret_(E::new(ty, r));
    }
    /// The body of one of the fns that alloc declares: `__rust_alloc`, `.._dealloc`, `.._realloc` or `.._alloc_zeroed`,
    /// which take the alignment as an `Alignment` and the memory as a `NonNull<u8>`.
    pub(super) fn galloc_body(&mut self, k: u32, ptys: &[Ty], pls: &[V]) {
        let g = self.g;
        let own = g.galloc.load(std::sync::atomic::Ordering::Relaxed);
        if own == 0 {
            let f = g
                .symbol_fn(["__rdl_alloc", "__rdl_dealloc", "__rdl_realloc", "__rdl_alloc_zeroed"][k as usize])
                .unwrap();
            let (base, x) = (self.args.len(), g.fns[f]);
            for (i, (_, v)) in ptys.iter().zip(pls).enumerate() {
                let ty = g.list(x.params)[i];
                let v = self.rv(E::new(ty, *v));
                self.push_val(v);
            }
            self.uns = true;
            let e = self.call_end(f, base, ND, self.ltl.len() as u32, Ty::NONE);
            return self.ret_(e);
        }
        let e = self.const_place(ConstId::at(own));
        let Some((_, f)) = g.galloc_fn(k) else {
            self.err("the library has no `GlobalAlloc`")
        };
        self.uns = true;
        let l: Vec<E> = ptys.iter().zip(pls).map(|(t, v)| E::new(*t, *v)).collect();
        let (ptr, l) = if k == 0 || k == 3 {
            (None, &l[..])
        } else {
            (Some(l[0]), &l[1..])
        };
        // A `NonNull<u8>` is the pointer in it.
        let ptr = ptr.map(|p| {
            let ty = self.ptr_to(t::U8, MPTR);
            self.rv(E::new(ty, p.v()))
        });
        let layout = g.list(g.fns[f].params)[if ptr.is_some() { 2 } else { 1 }];
        let base = self.args.len();
        self.push_val(l[0]);
        self.push_val(l[1]);
        let layout = self.core_fn(layout, "from_size_alignment_unchecked", base, ND);
        let (base, gv) = (self.args.len(), self.ltl.len() as u32);
        self.ltl.push(e.ty());
        let (v, ty) = (self.addr_of(e), self.ptr_to(e.ty(), REF));
        self.push_arg(E::new(ty, v));
        if let Some(p) = ptr {
            self.push_val(p);
        }
        self.push_val(layout);
        if k == 2 {
            self.push_val(l[2]);
        }
        let e = self.call_end(f, base, ND, gv, Ty::NONE);
        self.ret_(e);
    }
    /// Is a value of this type a fn item, or a closure that captures nothing?
    pub(super) fn is_code(&self, t: Ty) -> bool {
        let t = self.sh(t);
        match self.lk_any(t) {
            Lt::FnDef(..) => true,
            Lt::Link(_) => {
                !t.is_local()
                    && mods(t) == 0
                    && matches!(self.g.itself(t), Some(Tk::Closure(..)))
                    && self.clo_of(t).caps.is_empty()
            }
            _ => false,
        }
    }
    /// Makes a fn pointer of a fn item or a closure without captures.
    pub(super) fn reify(&mut self, e: E) -> E {
        self.reify_as(e, Ty::NONE)
    }
    /// `want`: the type that the pointer is to have. If nothing says that, it matters which lifetimes it binds.
    fn reify_as(&mut self, e: E, want: Ty) -> E {
        let (mut mark, told) = (t::UNMARKED, want == Ty::NONE);
        let (_, p, r) = self.callable(e.ty()).unwrap();
        let types = if self.tl_on { self.elems(p) } else { vec![] };
        // What a struct of one field makes may have no size.
        if self.unsized_(r) {
            self.no_size(r, self.p - 1);
        }
        let mut l = self.elems(p);
        l.push(r);
        if let Lt::FnDef(fi, _) = self.lk_any(e.ty()) {
            if told {
                mark = self.sig_mark(fi);
            }
            let f = &self.g.fns[fi];
            if f.intr != 0
                && self.g.in_core(f.module)
                && !self.g.in_core(self.module)
                && (f.module == self.g.intrm.peek() || f.intr == intr::TRANSMUTE)
            {
                self.err(format!("cannot make a fn pointer of the intrinsic `{}`", self.g.name(f.name)));
            }
            if self.g.feat(crate::mac::RUSTC) && self.g.forced.lock().unwrap().contains(&f.sig) {
                self.err("cannot coerce functions which must be inlined to function pointers");
            }
            if self.g.feat(crate::mac::SPLAT) && self.g.splat(f, false) != NONE {
                self.err("unsupported: a pointer to a fn with `rustc_splat`");
            }
            let n = l.len() + self.g.fn_marks(f)
                - if f.feat && self.g.has_features(fi, self.cur) {
                    2
                } else {
                    0
                };
            l.resize(n, t::CABI);
        } else if told {
            mark = self.closure_mark(self.sh(e.ty()));
        }
        let l = self.tuple(&l);
        let ptr = self.mkfnptr(l, mark);
        if let (true, Lt::FnDef(f, a)) = (self.tl_on, self.lk_any(e.ty())) {
            self.tl_reified(f, a, &types, r, if told { ptr } else { want });
        }
        E::new(ptr, S(self.raw(op::FNADDR, Mode::NONE, t::USIZE, 0, self.sh(e.ty()).bits())))
    }
    /// The mark of a pointer to a closure, as `sig_mark` for a fn: the lifetimes that are left out in the types it
    /// gives its parameters, as in `|x: &u8|`.
    #[cold]
    fn closure_mark(&mut self, t: Ty) -> Ty {
        let g = self.g;
        let mut p = self.clo_of(t).tok;
        while g.tok(p).kind() == k::KW {
            p += 1;
        }
        if g.tok(p) != k::OR {
            return t::UNMARKED;
        }
        p += 1;
        let (nothing, mut marks, mut n) = (Sig { n: 1, ..Default::default() }, vec![], 0);
        for param in 0.. {
            while !matches!(g.tok(p).kind(), k::COLON | k::COMMA | k::OR | k::OROR | k::EOF) {
                p += if matches!(g.tok(p).kind(), k::LP | k::LB | k::LC) {
                    g.tok(p).payload() + 1
                } else {
                    1
                };
            }
            if g.tok(p) == k::COLON {
                // One that is named belongs to the fn around it: such a type is not read here, and stays without marks.
                let l = self.known_at(p + 1, &nothing, true).map_or(vec![], |x| x.l);
                for (place, x) in l.iter().enumerate() {
                    match slot(*x) {
                        // Each that is left out is one of its own.
                        Slot::Region(x) if x != STATIC && x < BOUND => {
                            marks.push((param, place as u32, n));
                            n += 1;
                        }
                        Slot::Region(_) => {}
                        // How many places a `_` has is not known, and so not which ones come behind it.
                        _ => break,
                    }
                }
                p = g.skip_ty(p + 1);
            }
            if g.tok(p) != k::COMMA || g.tok(p + 1) == k::OR {
                break;
            }
            p += 1;
        }
        g.mkmark(&mut marks)
    }
    /// Where values of different fn types may meet, as in the arms of an `if`: pointers from the first on.
    #[inline(never)]
    pub(super) fn decay(&mut self, e: E) -> E {
        if self.is_code(e.ty()) {
            self.reify(e)
        } else {
            e
        }
    }
    /// If `w` is a pointer to a safe fn and `f` an unsafe fn or a pointer to one: `w` as an unsafe pointer.
    pub(super) fn raised(&mut self, w: Ty, f: Ty) -> Option<Ty> {
        let (w, f) = (self.sh(w), self.sh(f));
        let Lt::FnPtr(a, mark) = self.lk_any(w) else {
            return None;
        };
        let mut a = self.elems(a);
        let m = match self.lk_any(f) {
            Lt::FnPtr(b, _) => marks(&self.elems(b)).1,
            Lt::FnDef(f, _) => self.g.fn_marks(&self.g.fns[f]) as u8,
            _ => 0,
        };
        if marks(&a).1 & 2 != 0 || m != marks(&a).1 + 2 {
            return None;
        }
        a.extend([t::CABI; 2]);
        let a = self.tuple(&a);
        Some(self.mkfnptr(a, mark))
    }
    /// Before `e` becomes one of the values in `m`. As in rustc the first arm may become unsafe because of the second,
    /// and in an `if` any of them.
    #[inline(never)]
    pub(super) fn raise(&mut self, m: &mut Merge, e: &E) {
        if m.any && m.back {
            if let Some(t) = self.raised(m.ty, e.ty()) {
                m.ty = t;
            }
        }
        if m.any {
            m.back = false;
        }
        m.code = self.is_code(e.ty());
    }
    /// `e`, of type `f`, does not have type `w`: is it a fn item or closure for a fn pointer?
    #[cold]
    pub(super) fn coerce_fn(&mut self, e: E, w: Ty, f: Ty) -> E {
        if let Lt::FnPtr(a, _) = self.lk_any(w) {
            let r = if self.is_code(f) { self.reify_as(e, w) } else { e };
            if let Lt::FnPtr(b, mark) = self.lk_any(r.ty()) {
                // Safe ones go where unsafe ones may be.
                let (a, mut b) = (self.elems(a), self.elems(b));
                let ty = if marks(&b).1 & 2 == 0 && marks(&a).1 == marks(&b).1 + 2 {
                    b.extend([t::CABI; 2]);
                    let b = self.tuple(&b);
                    self.mkfnptr(b, mark)
                } else {
                    r.ty()
                };
                self.must(w, ty);
                // Only now it may show that what a struct of one field makes has no size.
                let to = a[marks(&a).0];
                if self.unsized_(to) {
                    self.no_size(to, self.p - 1);
                }
                return r.typed(w);
            }
        }
        if self.env.iter().any(|b| !b.tr.is_trait()) && self.at_field_end() && self.said_same(w, f) {
            let L(p, o) = self.temp(e).v() else { return e };
            return E::new(w, L(p, o));
        }
        self.must(w, f);
        e
    }
    /// Is a field the last that was read? The value of a body is looked at with the cursor behind the first token of
    /// it.
    fn at_field_end(&self) -> bool {
        let g = self.g;
        let mut q = self.p;
        if q == self.tail {
            while !matches!(g.tok(q).kind(), k::RC | k::SEMI | k::EOF) {
                q += if matches!(g.tok(q).kind(), k::LP | k::LB | k::LC) {
                    g.tok(q).payload()
                } else {
                    0
                } + 1;
            }
        }
        g.tok(q - 2) == k::DOT || g.tok(q - 1).kind() == k::RC && g.tok(q - 3) == k::DOT
    }
    /// Does a bound say of an associated type that it is `w`, and the only impl that it is `f`? `where Back:
    /// Backend<Layout = T>`. Only a field is asked
    /// that: its type was read where nobody knew of the bound.
    fn said_same(&self, w: Ty, f: Ty) -> bool {
        self.env.iter().filter(|b| !b.tr.is_trait() && !b.args.is_local()).any(|b| {
            let (a, t) = self.g.pair(b.args);
            t == w
                && !Ty::any_local([a, f])
                && !self.g.hasp(a)
                && self.g.type_by_impl(b.tr.expect_item(), a, &[], 0) == Some(f)
        })
    }
    /// An operator whose left operand has a type not known yet. As in rustc nothing follows until it is, not even that
    /// both operands have the same type.
    #[cold]
    pub(super) fn open_op(&mut self, o: u8, l: E, r: E) -> E {
        let cmp = (op::EQ..=op::GE).contains(&o);
        self.narrow_(l.ty());
        let shift = o == op::SHL || o == op::SHR;
        let ty = if cmp {
            t::BOOL
        } else {
            let v = self.newvar(false);
            self.narrow_(v);
            v
        };
        let args = self.tuple(&[l.ty(), r.ty(), ty]);
        let (a, b) = (
            self.s(l),
            if shift && self.wide(r.ty()) {
                self.wamount(
                    r,
                    if o == op::SHL {
                        crate::places::pn::SHL
                    } else {
                        crate::places::pn::SHR
                    },
                )
            } else if self.wide(r.ty()) {
                // Once the left one is known, the body is read again in any case: then with two halves, or with an
                // impl.
                self.imm(0)
            } else {
                self.s(r)
            },
        );
        if self.on() {
            self.room.binops.push((self.room.p - 1, self.room.binat));
        }
        self.oblige(Asked::Operator(o).into(), args, Written::before(self.p));
        if o == op::REM {
            if let Some(x) = self.rems.0.iter().find(|x| x.0 == self.p - 1) {
                return E::new(ty, S(self.frem(x.1, a, b)));
            }
        }
        if self.wide(ty) {
            let v = self.poison(ty);
            return E::new(ty, v);
        }
        // Of any number it is known that this fails: which one it is, is asked at the end.
        if shift || o == op::DIV || o == op::REM {
            self.may_fail(o, l.ty(), a, b);
        }
        E::new(ty, S(self.e2(o, l.ty(), a, b)))
    }
    /// The left operand of an operator turns out to be of a type that has it by an impl, `&i32` say: then the body is
    /// read once more, as for `late_cast`.
    #[cold]
    fn late_op(&mut self, o: u8, x: Ty, y: Ty, out: Ty, tk: u32) -> bool {
        let traits = [La::MUL, La::DIV, La::REM, La::ADD, La::SUB, La::SHL, La::SHR, La::BITAND, La::BITXOR, La::BITOR];
        let Some(&(_, at)) = self.binops.iter().rev().find(|b| b.0 == tk) else {
            return false;
        };
        if matches!(self.lk_any(x), Lt::IntVar | Lt::FloatVar) || self.prim(x) {
            return false;
        }
        if (op::EQ..=op::GE).contains(&o) {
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
    fn late_right(&mut self, o: u8, x: Ty, y: Ty, out: Ty, tk: u32) -> bool {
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
    /// An operand of an operator, if an earlier reading of the body has found its type.
    #[cold]
    pub(super) fn told_op(&mut self, at: LateAt, t: Ty) {
        if self.is_var(t) {
            if let Some(to) = self.found_type(at) {
                self.unify(t, to);
            }
        }
    }
    /// Has the comparison `o` of an `l` with an `r` to wait? A number may be compared with other types than its own if
    /// there are impls for that: then it says nothing of an `r` that is not known yet.
    #[cold]
    #[inline(never)]
    pub(super) fn compares_late(&mut self, o: u8, l: Ty, r: Ty) -> bool {
        self.on() && self.is_var(r) && self.is_number(l) && self.others_compare(o, l) && !self.learn(r)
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
    fn others_compare(&mut self, o: u8, t: Ty) -> bool {
        let g = self.g;
        let tr = self.lang_tr(if o <= op::NE { La::EQ } else { La::PARTIAL_ORD });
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
    pub(super) fn prove_op(&mut self, o: u8, a: Ty, tk: u32) -> bool {
        let l = self.elems(a);
        let (x, y) = (self.sh(l[0]), self.sh(l[1]));
        let shift = o == op::SHL || o == op::SHR;
        if self.is_var(x) {
            return false;
        }
        if (op::EQ..=op::GE).contains(&o) && self.on() && self.is_number(x) {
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
        if o < op::EQ && self.is_number(x) && !self.wide(x) {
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
        let cmp = (op::EQ..=op::GE).contains(&o);
        let ptr = mods(x) != 0 && self.der(x).0 > MUTREF && self.cls(x) == Cls::Scalar
            || matches!(self.lk_any(x), Lt::FnPtr(_, _));
        if !(is_int(x)
            || is_float(x) && (cmp || o <= op::SUB)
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
    /// Casts that only fn pointers, and types not known yet, allow.
    #[cold]
    pub(super) fn cast_fn(&mut self, e: E, from: Ty, to: Ty) -> E {
        if self.is_var(from) && is_int(to) {
            self.narrow_(from);
            self.room.later.push((from, self.room.p - 1, 0));
            let a = self.s(e);
            return E::new(to, S(self.e1(op::CAST, to, a, from.bits())));
        }
        if let Lt::FnPtr(_, _) = self.lk_any(to) {
            return self.coerce(e, to);
        }
        if mods(from) | mods(to) == 0 && !from.is_prim() && !to.is_prim() && self.coerces(to, from) {
            return self.coerce_struct(e, to, from);
        }
        // An enum without fields that is not held in a register, because of its alignment.
        if let (Some(a), true) = (self.adt_of(from), is_int(to) && !from.is_local()) {
            let x = self.g.adts[a];
            if x.is_enum()
                && x.drop.is_none()
                && self
                    .g
                    .variants
                    .slice(x.variants as usize, x.nvariants as usize)
                    .iter()
                    .all(|v| v.nfields == 0)
            {
                let (p, o) = self.place(e);
                if let Some(w) = self.wide_disc(from) {
                    return self.wcast(E::new(w, V::M(p, o)), w, to);
                }
                let (v, ty) = self.disc_at(from, p, o);
                return self.cast(E::new(ty, S(v)), to);
            }
        }
        if self.lnt.is_some() && is_int(to) && matches!(self.lk_any(from), Lt::FnDef(..)) {
            self.advise_cast();
        }
        let e = self.decay(e);
        if let (Lt::FnPtr(_, _), S(r)) = (self.lk_any(e.ty()), e.v()) {
            if is_int(to) {
                if self.kctx {
                    self.err("pointers cannot be cast to integers during const eval");
                }
                return E::new(to, S(self.e1(op::CAST, to, r, t::USIZE.bits())));
            }
            if mods(to) != 0 && self.is_thin_raw(to) {
                return E::new(to, S(r));
            }
        }
        // All that would also happen without the cast.
        if mods(from) != 0 && mods(to) != 0 {
            return guard(|| self.coerce(e, to)).unwrap_or_else(|error| {
                if error.msg != "mismatched types" {
                    error.raise();
                }
                self.bad_cast(from, to)
            });
        }
        if !self.is_var(from) && self.unify(from, to) {
            return e.typed(to);
        }
        self.bad_cast(from, to)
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
    /// May type parameter `ty` have a bound with `const` or `[const]`, without which a constant cannot call it? Whether
    /// there is any in the heads around the body.
    #[cold]
    fn marked_const(&self, ty: Ty) -> bool {
        let g = self.g;
        if self.cur.is_none() || !self.sh(ty).is_param() {
            return true;
        }
        let f = &g.fns[self.cur.unwrap()];
        // What a trait says of `Self` is not looked at.
        if f.of_trait().is_some() && !f.home.is_impl() {
            return true;
        }
        [f.igt & !GC, if f.gt != 0 { f.gt & !GC } else { f.sig }]
            .into_iter()
            .filter(|q| *q != 0)
            .any(|mut q| {
                while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) {
                    if g.tok(q) == kw(s::CONST) && matches!(g.tok(q - 1).kind(), k::COLON | k::PLUS | k::LB | k::KW) {
                        return true;
                    }
                    q += 1;
                }
                false
            })
    }
    /// Is it a closure that says `const`?
    #[cold]
    fn const_closure(&self, t: Ty) -> bool {
        !t.is_local() && mods(t) == 0 && matches!(self.g.itself(t), Some(Tk::Closure(c, _)) if self.g.clos[c].konst)
    }
    /// Calls the value `e`; the cursor is at `(`.
    #[inline(never)]
    pub(super) fn call_val(&mut self, e: E) -> E {
        if !self.tl_on || matches!(self.lk_any(self.sh(e.ty())), Lt::FnDef(..)) {
            return self.call_val0(e);
        }
        let (given, calls, tk) = (self.tl.given.len(), self.tl.calls.len(), self.p);
        self.room.tl.given.push(self.room.tl.here());
        let r = self.call_val0(e);
        self.tl.flush();
        // An own impl of `Fn` was called as a fn.
        if self.tl.calls.len() == calls || self.tl.calls.last().is_none_or(|c| c.to != self.tl.val) {
            self.tl_called(None, 0, given, tk, r.ty(), 0);
        } else {
            self.tl.given.truncate(given);
        }
        self.tl_ends(r.ty());
        r
    }
    fn call_val0(&mut self, e: E) -> E {
        let (tk, e0, want) = (self.p, e, std::mem::replace(&mut self.mwant, Ty::NONE));
        let mut e = self.autoderef(e);
        if self.learn(e.ty()) {
            e = self.autoderef(e);
        }
        let mut ty = self.sh(e.ty());
        // What leads to something that can be called.
        let mut over = false;
        while mods(ty) == 0 && (self.adt_of(ty).is_some() || self.is_param(ty)) {
            if self.callable(ty).is_some() {
                break;
            }
            let Some(x) = self.over_deref(e) else { break };
            e = self.autoderef(x);
            ty = self.sh(e.ty());
            over = true;
        }
        if self.is_var(ty) {
            fail(tk, "type annotations needed");
        }
        if self.may_impl_fn(ty) && self.callable(ty).is_none() {
            if let Some(r) = self.call_own(e0) {
                return r;
            }
        }
        if self.kctx
            && !self.past()
            && !self.g.in_core(self.module)
            && !matches!(self.lk_any(ty), Lt::FnDef(..))
            && !self.const_closure(ty)
            && !(self.is_param(ty) && self.ctraits() && self.marked_const(ty))
        {
            let place = self.const_context();
            fail(
                tk,
                if matches!(self.lk_any(ty), Lt::FnPtr(..)) {
                    format!("function pointer calls are not allowed in {place}")
                } else {
                    format!("cannot call non-const closure in {place}")
                },
            );
        }
        let base = self.args.len();
        let (mut vari, mut c) = (false, false);
        if let Lt::FnPtr(l, _) = self.lk_any(ty) {
            let m = marks(&self.elems(l)).1;
            (vari, c) = (m & 4 != 0, m & 1 != 0);
            if m & 2 != 0 {
                self.risky("call to unsafe function", tk);
            }
            if G::custom(m as usize) {
                fail(tk, NOCALL);
            }
        }
        if let Lt::FnDef(f, a) = self.lk_any(ty) {
            let gv = self.ltl.len() as u32;
            let l = self.elems(a);
            self.ltl.extend(l);
            // Nothing has said yet where this call begins, as the path of a fn does.
            if self.g.loud && self.g.fns[f].track {
                self.st = self.g.callee_start(tk);
            }
            return self.call(f, base, 0, ND, gv, want);
        }
        if let (true, Some((_, params, _))) = (self.telling, self.callable(ty)) {
            self.note_taken_closure(ty, params);
        }
        // It may be the type of a fn, but then nobody can call that.
        let gives = if let Lt::FnPtr(l, _) = self.lk_any(ty) {
            let l = self.elems(l);
            l[marks(&l).0]
        } else {
            self.callable(ty).map_or(Ty::NONE, |c| c.2)
        };
        if self.unsized_(gives) {
            self.no_size(gives, self.g.callee_start(tk));
        }
        let Some((mut kind, ps, ret)) = self.callable(ty) else {
            if ty == t::NEVER {
                fail(tk, "type annotations needed");
            }
            self.not_callable(e0.ty(), self.past_marks(crate::attr::expr_start(self.g, tk, false)), tk)
        };
        if self.is_once(ty) {
            kind = CallBy::FnOnce;
        }
        if over && kind == CallBy::FnMut {
            e = self.own(e);
        }
        if self.tl_on {
            if matches!(self.lk_any(ty), Lt::FnPtr(_, _)) || kind == CallBy::FnOnce {
                self.tl.flush();
            } else {
                self.tl_recv(if kind == CallBy::FnMut { MUTREF } else { REF }, e0, e.typed(ty));
            }
        }
        let (mut once, mut me) = (false, NOREF);
        let f = if let Lt::FnPtr(_, _) = self.lk_any(ty) {
            let e = self.rv(e);
            self.push_arg(e);
            FPTR
        } else {
            once = self.dr && kind == CallBy::FnOnce && self.nd(ty);
            if once {
                if let M(..) = e.v() {
                    e = self.own_temp(e, true);
                }
                if let L(p, o) = e.v() {
                    self.moved(p, o, ty);
                }
            }
            let ((p, o), m) = match e.v() {
                F(..) => self.base(e),
                _ => match self.addr_of(e) {
                    S(p) => ((p, 0), NOREF),
                    _ => unreachable!(),
                },
            };
            debug_assert!(o == 0);
            if once {
                self.part(ty, p, 0);
                me = p;
            }
            self.note(
                p,
                0,
                match kind {
                    CallBy::Fn => READ,
                    CallBy::FnMut => WRITE,
                    CallBy::FnOnce => MOVE_,
                },
                ty,
                p,
            );
            let t0 = self.pos();
            self.args.push((p, t0));
            if m != NOREF {
                self.args.push((m, t0));
                FCALLM
            } else {
                FCALL
            }
        };
        let ns = std::mem::replace(&mut self.nostruct, false);
        let end = self.p + self.t().payload();
        self.p += 1;
        let ps = self.elems(ps);
        if c && !self.is_win(ty) {
            self.c_vectors(&ps, ret, tk, true);
        }
        let h = self.hints.len();
        if want != Ty::NONE {
            self.expect_val(&ps, ret, want);
        }
        self.args_from(&ps, h, None);
        self.hints.truncate(h);
        let rest = if vari { self.c_rest() } else { vec![] };
        if self.t() == k::HASH {
            self.elem();
        }
        if self.p != end {
            self.arity(ps.len() as u32);
        }
        self.p += 1;
        self.nostruct = ns;
        if c {
            self.fat_args(&ps, base + 1, false);
        }
        if !self.pending.is_empty() {
            self.poll(false);
            self.learn(ret);
        }
        let ret = self.sh(ret);
        let a = self.b.gargs.len() as u32;
        self.b.gargs.push(ty);
        self.b.gargs.extend(&rest);
        // Only an instance knows what is called: that may have the trait by an impl.
        if f != FPTR && self.is_param(ty) {
            let l = self.plist(&ps);
            self.b.gargs.extend([l, kind.tag()]);
        }
        // By value: see `Cg::call_val`.
        else if kind == CallBy::FnOnce && f != FPTR {
            self.b.gargs.push(t::UNIT);
        }
        self.room.b.gcalls.push((f.into(), a, self.room.b.gargs.len() as u32 - a));
        if once {
            self.owe_callee(ty, me);
        }
        // The place of this call is that of all of it, which begins with what is called.
        if self.g.lines {
            self.ln = self.g.callee_start(tk);
        }
        let r = self.emit_call(
            GENF | (self.b.gcalls.len() as u32 - 1),
            ret,
            base,
            ND,
            1 | (c && mods(ret) != 0 && self.is_fat(ret)) as u32 * 2,
        );
        // An instance may call a fn that asks for its caller here.
        if self.g.loud && f == FCALL && self.is_param(ty) {
            let call = self.last_call;
            self.tell_method(call, ty, kind);
        }
        if once {
            self.drop_callee(ty, me);
        }
        r
    }

    /// May this have a `Fn` trait by an impl?
    #[inline]
    pub(super) fn may_impl_fn(&self, t: Ty) -> bool {
        mods(t) != 0
            || matches!(self.lk_any(t), Lt::App(..))
            || !t.is_local() && matches!(self.g.itself(t), Some(Tk::Struct(_) | Tk::Enum(_)))
    }
    /// Are the methods of the `Fn` traits there for this text?
    #[cold]
    pub(super) fn fn_methods(&self) -> bool {
        // A body of a library keeps to the features of that.
        self.g.in_core(self.module)
            || crate::image::away() == 0 && !self.g.own(self.p)
            || self.has_feat(crate::mac::FNTR)
    }
    /// Has the crate that is read, which may be another one, this feature?
    pub fn has_feat(&self, f: u64) -> bool {
        match crate::image::away() {
            0 => self.g.feat(f),
            m => self.g.crates.iter().any(|c| c.root == m && c.feats & f != 0),
        }
    }
    /// A method of a `Fn` trait, the arguments of which are at `ltl[gv..]`, is called: they are about a tuple.
    #[cold]
    pub(super) fn fn_tuple(&self, gv: u32, tk: u32) {
        let t = self.sh(self.ltl[gv as usize + 1]);
        let ok = |t: Ty| {
            !t.is_local() && matches!(self.g.itself(t), Some(Tk::Param(_) | Tk::Proj(..)))
                || matches!(self.lk(t), Lt::Var | Lt::Tuple(..) | Lt::Opq(..))
        };
        if mods(t) != 0 || t != t::UNIT && !ok(t) {
            fail(tk, "the parameters of a `Fn` trait are not a tuple");
        }
    }
    /// The path at the cursor names a member of trait `tr`.
    pub(super) fn fn_member(&self, tr: TraitId) {
        if is_fn_trait(tr) && !self.fn_methods() {
            self.g.needs(self.p - 1, crate::mac::FNTR);
        }
    }
    /// The call, with the arguments at the cursor, of a value that has a `Fn` trait by an impl, or what it refers to:
    /// the arguments become a tuple.
    #[cold]
    fn call_own(&mut self, mut e: E) -> Option<E> {
        let (tk, end) = (self.p, self.p + self.t().payload());
        let (mut n, mut q) = (0, tk + 1);
        while q < end {
            n += 1;
            q = self.comma(q, end) + 1;
        }
        loop {
            let u = self.sh(e.ty());
            if self.may_impl_fn(u) {
                for tr in [FN, FNMUT, FNONCE] {
                    let l: Vec<Ty> = (0..n).map(|_| self.newvar(false)).collect();
                    let l = self.plist(&l);
                    let a = self.tuple(&[u, l]);
                    let old = std::mem::replace(&mut self.spec, true);
                    self.fuel = FUEL;
                    let is = self.may(tr.into(), a, 0);
                    self.spec = old;
                    if !is {
                        continue;
                    }
                    self.oblige(tr.into(), a, Written::at(tk));
                    self.poll(false);
                    let base = self.args.len();
                    if self.tl_on && tr != FNONCE {
                        self.tl_recv(if tr == FN { REF } else { MUTREF }, e, e.typed(u));
                    }
                    let r = self.receiver(
                        e,
                        u,
                        match tr {
                            FN => REF,
                            FNMUT => MUTREF,
                            _ => 0,
                        },
                    );
                    self.push_val(r);
                    self.astuple = true;
                    let v = self.paren(l, ND);
                    self.astuple = false;
                    let v = self.coerce(v, l);
                    self.push_val(v);
                    return Some(self.call_tr(tr, 0, &[u, l], base, ND, Ty::NONE));
                }
            }
            if mods(u) != 0 {
                if self.der(u).0 > MUTREF {
                    return None;
                }
                e = self.deref(e);
            } else {
                e = self.over_deref(e)?;
                if !self.may_impl_fn(self.sh(e.ty())) {
                    return Some(self.call_val(e));
                }
            }
        }
    }

    // ------------------------------------------------------------ arguments
    /// Is the cursor at an expression that may be a closure and must know what is expected of it? Also a block that
    /// ends in one.
    #[inline]
    pub(super) fn has_clo(&self) -> bool {
        matches!(self.t().kind(), k::LC | k::NTO | k::MACID)
            || matches!(self.t(), x if x == kw(s::UNSAFE) || x == kw(s::IF) || x == kw(s::MATCH))
            || self.at_clo()
            || self.t() == k::PATH && self.mac_by_path()
            || self.peek(1) == k::PATH
                && (self.peek(2).kind() == k::MACID || self.peek(3) == k::PATH && self.mac_by_path())
    }
    #[cold]
    #[inline(never)]
    fn mac_by_path(&self) -> bool {
        self.macs && self.at_mac_path()
    }
    #[inline]
    pub(super) fn at_clo(&self) -> bool {
        let t = self.t();
        if matches!(t.kind(), k::LP | k::AND | k::ANDAND) {
            return self.at_clo_in(self.p);
        }
        t == k::OR
            || t == k::OROR
            || t.kind() == k::KW
                && (t == kw(s::MOVE) || t == kw(s::CONST) && self.const_clo(self.p) || self.async_clo(self.p))
    }
    /// Is the cursor at `(.., |x| ..)`? The first element of a tuple is seen by `has_clo`.
    #[inline]
    pub(super) fn holds_clo(&self) -> bool {
        self.t().kind() == k::LP && self.tuple_has_clo()
    }
    #[cold]
    fn tuple_has_clo(&self) -> bool {
        let end = self.p + self.t().payload();
        let mut q = self.p;
        while q < end {
            if self.at_clo_in(q + 1) {
                return true;
            }
            q = self.comma(q + 1, end);
        }
        false
    }
    fn const_clo(&self, q: u32) -> bool {
        matches!(self.g.tok(q + 1), x if x == k::OR || x == k::OROR || x == kw(s::MOVE))
    }
    /// The same for the token at `q`, in any number of parentheses and behind `&`.
    #[inline(never)]
    pub(super) fn at_clo_in(&self, mut q: u32) -> bool {
        loop {
            let t = self.g.tok(q);
            if matches!(t.kind(), k::LP | k::AND | k::ANDAND) || t == kw(s::MUT) {
                q += 1;
            } else {
                break;
            }
        }
        let t = self.g.tok(q);
        t == k::OR || t == k::OROR || t == kw(s::MOVE) || t == kw(s::CONST) && self.const_clo(q) || self.async_clo(q)
    }
    /// Arguments of a call of `f`, starting with a closure for parameter `i`.
    #[inline(never)]
    pub(super) fn clo_args(&mut self, f: FnId, i: u32, gv: u32, h: usize) {
        // What is asked of the closure says what its parameters are.
        self.oblige_call(f, gv);
        let fun = self.g.fns[f];
        let mut ps: Vec<Ty> = (i..fun.params.len())
            .map(|i| {
                let t = self.g.list(fun.params)[i as usize];
                self.inst(t, gv)
            })
            .collect();
        if self.hints.len() > h {
            self.told_by_result(f, &mut ps, h);
        }
        self.args_from(&ps, h, Some((f, gv)));
    }
    /// Evaluates arguments up to the `)`. `callee`: the fn and where its types are, if its bounds may settle some.
    fn args_from(&mut self, ps: &[Ty], h: usize, callee: Option<(FnId, u32)>) {
        for (i, &pt) in ps.iter().enumerate() {
            if self.t() == k::HASH {
                self.elem();
            }
            if self.t() == k::RP {
                self.arity(ps.len() as u32);
            }
            if self.at_clo() && i + 1 < ps.len() && self.sig_open(pt) {
                // rustc looks at closures after all other arguments, which may settle what it is told of their types.
                let at = self.arg_starts(ps.len() - i);
                if at.len() == ps.len() - i + 1 && at[..at.len() - 1].iter().any(|q| !self.at_clo_in(*q)) {
                    return self.defer(&ps[i..], &at, h, callee);
                }
            }
            self.tl.callee = callee;
            self.arg(pt, h);
            if self.tl_on {
                self.tl.arg();
            }
            if !self.eat(k::COMMA) && self.t() != k::RP {
                self.err("expected `,` or `)`");
            }
        }
    }
    fn sig_open(&mut self, pt: Ty) -> bool {
        let (p, r) = self.expected_sig(pt);
        let open = |s: &Self, t: Option<Ty>| t.is_some_and(|t| s.norm(t, false).is_local());
        open(self, p) || open(self, r)
    }
    /// Where each of the arguments from the cursor on starts, and the `)`. Commas between the bars of a closure or in
    /// type arguments separate nothing. Attributes in front of one are behind us, and those that a `cfg` leaves out.
    fn arg_starts(&mut self, n: usize) -> Vec<u32> {
        let g = self.g;
        let mut q = self.p;
        let mut l = vec![q];
        let mut due = true;
        loop {
            let t = g.tok(q);
            match t.kind() {
                k::HASH if due => {
                    let here = std::mem::replace(&mut self.p, q);
                    self.elem();
                    q = std::mem::replace(&mut self.p, here);
                    *l.last_mut().unwrap() = q;
                    continue;
                }
                k::LP | k::LB | k::LC | k::NTO => {
                    q += t.payload() + 1;
                    due = false;
                    continue;
                }
                k::RP | k::EOF => {
                    if l.last() != Some(&q) || l.len() == n + 1 {
                        l.push(q);
                    }
                    l.truncate(n + 1);
                    if l.len() == n + 1 {
                        l[n] = q;
                    }
                    return l;
                }
                k::COMMA => {
                    l.push(q + 1);
                    due = true;
                }
                k::OR if due => {
                    q += 1;
                    while g.tok(q) != k::OR {
                        match g.tok(q).kind() {
                            k::OROR => {}
                            k::LP | k::LB | k::LC => q += g.tok(q).payload(),
                            k::RP | k::EOF => break,
                            k::LT => {
                                q = g.skip_angles(q);
                                continue;
                            }
                            _ => {}
                        }
                        q += 1;
                    }
                }
                k::OROR if due => {}
                k::ARROW => {
                    while g.tok(q).kind() != k::LC && g.tok(q).kind() != k::EOF {
                        q += 1;
                    }
                    continue;
                } // of a closure: a block follows
                k::PATH if matches!(g.tok(q + 1), k::LT | k::SHL) => {
                    q = g.skip_angles(q + 1);
                    due = false;
                    continue;
                }
                k::LT if due => {
                    q = g.skip_angles(q);
                    due = false;
                    continue;
                }
                k::KW if t == kw(s::AS) => {
                    q += 1;
                    while matches!(g.tok(q).kind(), k::STAR | k::AND | k::ANDAND | k::LIFE)
                        || g.tok(q) == kw(s::CONST)
                        || g.tok(q) == kw(s::MUT)
                    {
                        q += 1;
                    }
                    while g.tok(q + 1) == k::PATH {
                        q += 2;
                    }
                    if g.tok(q + 1) == k::LT {
                        q = g.skip_angles(q + 1) - 1;
                    }
                    due = false;
                }
                k::IDENT..=k::BSTR => {
                    due =
                        t.kind() == k::KW && !matches!(t.payload(), s::SELF | s::SELFTY | s::AWAIT | s::TRUE | s::FALSE)
                }
                _ => due = true,
            }
            q += 1;
        }
    }
    /// Checks closures last although they are built in the order written: each argument becomes a piece of code that
    /// jumps to the next.
    fn defer(&mut self, ps: &[Ty], at: &[u32], h: usize, callee: Option<(FnId, u32)>) {
        let n = ps.len();
        let id = self.b.loops.len() as u32;
        let p = self.pos();
        // Some jumps lead back, so what is used in here must live throughout, as in a loop.
        self.b.loops.push(LoopRange { start: p, end: 0, calls: 0 });
        self.loopstack.push(id);
        let lab: Vec<u32> = (0..=n).map(|_| self.label()).collect();
        let mut dead = self.dead;
        // Where the closures will be, should a later argument leave.
        let held: Vec<(Ref, u32)> = if self.dr {
            (0..n)
                .map(|i| {
                    if self.at_clo_in(at[i]) {
                        self.reserve(ps[i])
                    } else {
                        (NOREF, NONE)
                    }
                })
                .collect()
        } else {
            vec![]
        };
        self.jmp(lab[0]);
        let (first, mut ends) = (self.pos(), vec![(0, 0); n]);
        let base = self.args.len();
        let mut got: Vec<Vec<(Ref, u32)>> = vec![vec![]; n];
        let mut kept: Vec<Ref> = vec![];
        let given = self.tl.given.len();
        if self.tl_on {
            self.tl.given.resize(given + n, NONE);
        }
        for clo in [false, true] {
            if clo && !self.pending.is_empty() {
                self.poll(true);
            }
            for i in 0..n {
                if self.at_clo_in(at[i]) != clo {
                    if !clo && self.dr {
                        self.await_(ps[i], held[i]);
                    }
                    continue;
                }
                self.b.labels[lab[i] as usize].refs += 1;
                ends[i].0 = self.pos();
                self.bind(lab[i]);
                self.p = at[i];
                self.tl.callee = callee;
                self.arg(ps[i], h);
                if self.tl_on {
                    self.tl.arg();
                    self.tl.given[given + i] = self.tl.given.pop().unwrap();
                }
                if !self.eat(k::COMMA) && self.p != at[n] {
                    self.err("expected `,` or `)`");
                }
                if self.t() == k::HASH {
                    self.elem();
                }
                if self.p != at[i + 1] {
                    self.err("expected `,` or `)`");
                }
                // Later code comes earlier in the IR: registers are not kept for it.
                if clo && self.dr && self.args.len() == base + 1 {
                    self.arrive(held[i]);
                }
                if clo {
                    for j in base..self.args.len() {
                        let (r, _) = self.args[j];
                        if matches!(rk(r), TMP | LOC) {
                            let d = self.memlocal(t::USIZE);
                            self.store(t::USIZE, d.p, 0, r);
                            kept.push(d.p);
                            self.args[j].0 = d.p;
                        }
                    }
                }
                got[i] = self.args.split_off(base);
                dead |= self.dead;
                if !self.dead {
                    self.jmp(lab[i + 1]);
                }
                ends[i].1 = self.pos();
            }
        }
        self.p = at[n];
        self.loopstack.pop();
        self.b.loops[id as usize].end = self.pos();
        self.b.loops[id as usize].calls = self.b.ncalls;
        let end = self.pos();
        self.b.hops.push((first, ends[0].0));
        for i in 0..n {
            self.b.hops.push((ends[i].1, ends.get(i + 1).map_or(end, |e| e.0)));
        }
        self.bind(lab[n]);
        for g in got {
            for (mut r, t) in g {
                if kept.contains(&r) {
                    r = self.load(t::USIZE, r, 0);
                }
                self.args.push((r, t));
            }
        }
        self.dead = dead;
    }

    // ------------------------------------------------------------ closures
    /// Reads the attributes of a parameter of a closure. If they switch it off, it is skipped.
    #[cold]
    fn param_off(&mut self) -> bool {
        let (q, r) = crate::collect::attrs(self.g, self.p);
        self.p = q;
        if matches!(self.t().kind(), k::OR | k::COMMA) {
            self.err("expected something after this attribute");
        }
        if r & crate::collect::OFF == 0 {
            return false;
        }
        while !matches!(self.t().kind(), k::OR | k::COMMA | k::EOF) {
            match self.t().kind() {
                k::LP | k::LB | k::LC | k::NTO => self.p += self.t().payload(),
                k::PATH if self.at_lt(1) => {
                    self.p = self.g.skip_angles(self.p + 1);
                    continue;
                }
                k::LT => {
                    self.p = self.g.skip_angles(self.p);
                    continue;
                }
                _ => {}
            }
            self.p += 1;
        }
        self.eat(k::COMMA);
        true
    }
    pub(super) fn closure(&mut self, want: Ty, dst: Dst) -> E {
        let tk = self.p;
        let g = self.g;
        let konst = self.eat(kw(s::CONST));
        if konst {
            self.g.needs(self.p - 1, crate::mac::CONSTCLO);
            if !self.kctx && !self.g.in_core(self.module) {
                self.err("cannot use `const` closures outside of const contexts");
            }
        }
        let fixed = self.eat(kw(s::STATIC));
        let flow = g.tok(tk - 1).kind() == k::RB && self.marked(tk);
        if fixed && !flow {
            fail(tk, "closures cannot be static");
        }
        // In `iter!` it makes a `gen` block as an `async` one makes a future.
        let iter = of_iter(g, tk);
        let asy = self.eat(kw(s::ASYNC)) || iter;
        let mv = self.eat(kw(s::MOVE));
        let mut yt = Ty::NONE;
        let want = if want == Ty::NONE && !flow {
            self.cast_to_fn(tk)
        } else {
            want
        };
        let asked = if self.tl_on && !flow {
            self.asked_kind(want)
        } else {
            None
        };
        let (eps, mut eret) = if flow {
            let l = self.expected_flow(want);
            yt = l[1];
            ((l[0] != Ty::NONE).then(|| self.plist(&l[..1])), (l[2] != Ty::NONE).then_some(l[2]))
        } else {
            self.expected_sig(want)
        };
        if asy && !iter {
            eret = self.expected_out(want, eret);
        }
        let eps = eps.filter(|p| !self.is_var(self.sh(*p))).map(|p| self.elems(p));
        let mut pats = vec![];
        let mut tys = vec![];
        let mut half = false;
        if self.half_or == self.p || !self.eat(k::OROR) {
            if self.half_or == self.p {
                self.p += 1;
            } else {
                if self.t().kind() == k::LP && self.g.tok(self.p - 1) == kw(s::MOVE) {
                    self.err(if self.g.feature("move_expr") {
                        "unsupported: `move(..)` as an expression"
                    } else {
                        "`move(expr)` syntax is experimental"
                    });
                }
                self.want(k::OR, "`|`");
            }
            while !self.eat(k::OR) {
                if self.t() == k::OROR && !pats.is_empty() {
                    half = true;
                    break;
                }
                if self.t() == k::HASH && self.param_off() {
                    continue;
                }
                pats.push(self.p);
                loop {
                    let t = self.t();
                    match t.kind() {
                        k::COLON | k::COMMA | k::OR | k::OROR => break,
                        k::LP | k::LB | k::LC => {
                            self.group_skip();
                        }
                        k::PATH if self.at_lt(1) => self.p = g.skip_angles(self.p + 1),
                        k::EOF | k::SEMI | k::RP | k::RC | k::RB => self.err("expected `|`"),
                        _ => self.p += 1,
                    }
                }
                let e = eps.as_ref().and_then(|l| l.get(tys.len()).copied());
                let t = if self.eat(k::COLON) {
                    let t = self.ty();
                    if let Some(e) = e {
                        if Ty::any_local([t, self.norm(e, false)]) {
                            self.unify(t, e);
                        }
                    }
                    t
                } else {
                    match e {
                        Some(e) => {
                            let e = self.sh(e);
                            if self.inbody && g.adtb.peek() {
                                self.wf(e, tk);
                            }
                            e
                        }
                        None => {
                            let v = self.newvar(false);
                            self.untold.push(v);
                            v
                        }
                    }
                };
                if self.unsized_(t) {
                    self.err("the size of a parameter of a closure must be known");
                }
                tys.push(t);
                if !self.eat(k::COMMA) && !matches!(self.t(), k::OR | k::OROR) {
                    self.err("expected `,` or `|`");
                }
            }
        }
        if let Some(l) = eps.as_ref().filter(|l| !flow && l.len() != tys.len()) {
            let count = |n: usize| format!("{n} argument{}", if n == 1 { "" } else { "s" });
            let msg = format!("closure is expected to take {}, but it takes {}", count(l.len()), count(tys.len()));
            self.wrong_number_of_parameters(tk, l.len(), tys.len(), msg);
        }
        let block = self.t() == k::ARROW;
        let ret = if self.eat(k::ARROW) {
            let t = self.ty();
            if self.t().kind() != k::LC {
                self.err("expected `{`");
            }
            if let Some(e) = eret {
                if Ty::any_local([t, self.norm(e, false)]) {
                    self.unify(t, e);
                }
            }
            t
        } else {
            eret.unwrap_or_else(|| self.newvar(false))
        };
        let ptys = tys.clone();
        let out = ret;
        if flow {
            if asy {
                fail(tk, "`async` coroutines are not yet supported");
            }
            if tys.len() > 1 {
                fail(tk, "too many parameters for a coroutine (expected 0 or 1 parameters)");
            }
            let rt = tys.first().copied().unwrap_or(t::UNIT);
            if yt == Ty::NONE {
                yt = self.newvar(false);
            }
            return self.coroutine(
                Flow {
                    kind: if fixed {
                        CloKind::StaticCoroutine
                    } else {
                        CloKind::Coroutine
                    },
                    yt,
                    rt,
                },
                tk,
                mv,
                out,
                dst,
                None,
                |_| (),
                |s, _| {
                    if !pats.is_empty() {
                        let v = s.arrived(rt);
                        s.clo_params(&pats, &ptys, &[v], half)
                    }
                },
            );
        }
        let ret = if asy { self.newvar(false) } else { ret };
        (self.tl.free, self.tl.asked_kind) = (eps.is_none(), asked);
        let e = self.closure_with(tk, mv, &tys, ret, dst, |s, vals| {
            if asy {
                let v0 = s.vars.len() as u32;
                for (ty, v) in ptys.iter().zip(vals) {
                    if s.dr {
                        s.declare(*ty, *v, true);
                    }
                    s.vars.push(E::new(*ty, *v));
                }
                let (d, base) = (s.rdst, s.vbase);
                let flow = if iter {
                    Flow { kind: CloKind::Gen, yt: out, rt: Ty::NONE }
                } else {
                    WAITS
                };
                return s.coroutine(
                    flow,
                    tk,
                    mv,
                    if iter { t::UNIT } else { out },
                    d,
                    Some(base),
                    |s| (0..vals.len() as u32).map(|i| s.argument(v0 + i)).collect::<Vec<V>>(),
                    |s, vals| s.clo_params(&pats, &ptys, &vals, half),
                );
            }
            s.clo_params(&pats, &ptys, vals, half);
            let d = s.rdst;
            s.d.tail = s.due() as u32;
            s.term(NONE);
            s.kctx = konst;
            // `|| -> T { .. }()` is a call of the closure.
            if block {
                s.block(ret, d)
            } else {
                s.expr(ret, d)
            }
        });
        if asy {
            self.paired(e.ty(), ret);
        }
        if want != Ty::NONE && self.told_once(want) {
            let t = self.sh(e.ty());
            if let Some(Tk::Closure(c, _)) = self.g.itself(t) {
                self.pclos.iter_mut().rev().find(|x| x.id == c).unwrap().once = true;
            }
        }
        e
    }
    /// The closure `c` makes futures of type `f`: do these refer to it?
    #[cold]
    fn paired(&mut self, c: Ty, f: Ty) {
        let (Tk::Closure(c, _), Tk::Closure(f, _)) = (self.g.tys[c], self.g.tys[self.sh(f)]) else {
            unreachable!()
        };
        let at = |s: &Self, c: CloId| s.pclos.partition_point(|x| x.id < c);
        let (i, j) = (at(self, c), at(self, f));
        match self.pclos[j].lends {
            Lends::No => {}
            Lends::Reborrowed => (self.pclos[i].lends, self.pclos[j].lends) = (Lends::Reborrowed, Lends::No),
            Lends::Kept | Lends::Keeps(_) => {
                (self.pclos[i].lends, self.pclos[j].lends) = (Lends::Kept, Lends::Keeps(c))
            }
        }
    }
    /// Is of what will be `want` only asked that it can be called once?
    fn told_once(&mut self, want: Ty) -> bool {
        let w = self.sh(want);
        if !self.is_var(w) {
            return false;
        }
        let asy = self.lang_trait(La::ASYNC_ONCE);
        let mut once = false;
        for i in 0..self.pending.len() {
            let (tr, args) = (self.pending[i].tr, self.pending[i].args);
            if !tr.is_trait() || tr.as_operator().is_some() || self.trself(tr.expect_trait(), args) != w {
                continue;
            }
            if tr == FNONCE || asy.is_some_and(|asy| tr == asy) {
                once = true;
                continue;
            }
            // Also not if a trait may ask for more.
            if is_fn_trait(tr)
                || self.async_fns(tr)
                || tr.as_trait().is_some_and(|tr| tr >= NBT && self.g.traits[tr].ns != 0)
            {
                return false;
            }
        }
        once
    }
    fn is_once(&self, t: Ty) -> bool {
        let t = self.sh(t);
        !self.pclos.is_empty()
            && !t.is_local()
            && mods(t) == 0
            && matches!(self.g.itself(t), Some(Tk::Closure(..)))
            && self.clo_of(t).once
    }
    /// What the future of an `async` closure is expected to give, if `want` is expected and that says it returns `ret`.
    #[cold]
    fn expected_out(&mut self, want: Ty, ret: Option<Ty>) -> Option<Ty> {
        let fut = self.g.traits[self.lang_tr(La::FUTURE)].t0;
        let once = self.lang_trait(La::ASYNC_ONCE);
        let l: Vec<Bound> =
            if want != Ty::NONE && self.dynamic(self.sh(want)) || ret.is_some_and(|r| self.dynamic(self.sh(r))) {
                self.env.clone()
            } else {
                vec![]
            };
        let l: Vec<Bound> = self.pending.iter().map(|o| Bound { tr: o.tr, args: o.args }).chain(l).collect();
        for b in l {
            if b.tr.as_item().is_none() {
                continue;
            }
            let (a, r) = self.pair(b.args);
            if b.tr == Asks::item(fut) && ret.is_some_and(|r| self.sh(r) == self.sh(a)) {
                return Some(r);
            }
            if want != Ty::NONE && once.is_some_and(|once| b.tr == Asks::item(self.g.traits[once].t0)) && {
                let f = self.pair(a).0;
                self.sh(f) == self.sh(want)
            } {
                return Some(r);
            }
        }
        None
    }
    /// Has the closure at `tk` the attribute `#[coroutine]`?
    #[cold]
    fn marked(&self, tk: u32) -> bool {
        let g = self.g;
        let mut e = tk - 1;
        while g.tok(e).kind() == k::RB {
            let Some(b) = (e.saturating_sub(4096)..e)
                .rev()
                .find(|b| g.tok(*b).kind() == k::LB && *b + g.tok(*b).payload() == e)
            else {
                return false;
            };
            if g.tok(b - 1) != k::HASH {
                return false;
            }
            if e == b + 2 && g.tok(b + 1) == tok(k::IDENT, s::COROUTINE) {
                return true;
            }
            e = b - 2;
        }
        false
    }
    /// What bounds on `want` say that a coroutine is given, yields and returns, or `NONE`.
    #[cold]
    fn expected_flow(&mut self, want: Ty) -> [Ty; 3] {
        let mut r = [Ty::NONE; 3];
        let Some(tr) = self.lang_trait(La::COROUTINE).filter(|_| want != Ty::NONE) else {
            return r;
        };
        let (w, t0) = (self.sh(want), self.g.traits[tr].t0);
        let env: Vec<Bound> = if self.dynamic(w) { self.env.clone() } else { vec![] };
        let l: Vec<Bound> = self
            .pending
            .iter()
            .map(|o| Bound { tr: o.tr, args: o.args })
            .chain(env)
            .collect();
        for b in l {
            let (it, a) = match b.tr {
                x if x == tr => (0, b.args),
                x if x == Asks::item(t0) => (1, self.pair(b.args).0),
                x if x == Asks::item(t0.nth(1)) => (2, self.pair(b.args).0),
                _ => continue,
            };
            let (me, arg) = self.pair(a);
            if self.sh(me) != w {
                continue;
            }
            r[0] = arg;
            if it != 0 {
                r[it as usize] = self.pair(b.args).1;
            }
        }
        r
    }
    /// Gives the parameters of a closure their names. The cursor is at its body, and is there again after that.
    fn clo_params(&mut self, pats: &[u32], ptys: &[Ty], vals: &[V], half: bool) {
        let g = self.g;
        let s = self;
        let body = s.p;
        if half {
            s.half_or = body;
        }
        let (first, free) = (s.undo.len(), s.tl.free);
        for (i, &q) in pats.iter().enumerate() {
            if s.dr {
                s.declare(ptys[i], vals[i], true);
            }
            let q = if g.tok(q) == kw(s::MUT) { q + 1 } else { q };
            let nt = g.tok(q);
            if nt.kind() == k::IDENT
                && matches!(g.tok(q + 1), k::COLON | k::COMMA | k::OR | k::OROR)
                && s.binds(nt.payload())
            {
                if q == pats[i] {
                    s.bound_alone(q, nt.payload(), ptys[i]);
                }
                let n = s.bsym(q, nt.payload());
                s.bound_at = q;
                s.push_var(n, ptys[i], vals[i]);
                if s.room.tl_on {
                    s.tl_let(q, ptys[i], trail::K::Param);
                    s.room.tl.writes(q + 2, q + 3);
                    s.room.tl.asked.push((
                        s.room.tl.own,
                        s.room.tl.nodes.len() as u32 - 1,
                        if !free {
                            0
                        } else if g.tok(q + 1) == k::COLON {
                            q + 2
                        } else {
                            trail::ALONE
                        },
                    ));
                    // What the closure is for says its types, but a lifetime that is written here holds as well.
                    let named = |q: u32| g.tok(q).kind() == k::LIFE && g.tok(q).payload() != s::UNDERSCORE;
                    if !free && g.tok(q + 1) == k::COLON && (q + 2..g.skip_ty(q + 2)).any(named) {
                        s.room.tl.told(s.room.tl.nodes.len() as u32 - 1, q + 2);
                    }
                }
            } else {
                s.room.bind_base = s.room.undo.len();
                if s.room.tl_on {
                    s.tl_scrut(ptys[i], pats[i], true);
                    s.room.tl.asked.push((s.room.tl.own, s.room.tl.sc.node, 0));
                }
                let (own, node) = (s.room.tl.own, s.room.tl.sc.node);
                s.room.p = pats[i];
                let (b0, k0) = (s.pends(), s.pn.len());
                s.pat1(E::new(ptys[i], vals[i]), 0, 0);
                s.irrefutable(ptys[i], k0, pats[i], exh::CLOSURE);
                s.matched(b0);
                if s.tl_on && free {
                    let at = if s.t() == k::COLON { s.p + 1 } else { trail::ALONE };
                    s.tl.writes(at, at + 1);
                    if let Some(x) = s.tl.asked.iter_mut().rev().find(|x| x.0 == own && x.1 == node) {
                        x.2 = at;
                    }
                }
                if !matches!(s.t().kind(), k::COLON | k::COMMA | k::OR | k::OROR) {
                    s.err("expected `|`");
                }
            }
        }
        for i in first + 1..s.undo.len() {
            if s.undo[first..i].iter().any(|x| x.0 == s.undo[i].0) {
                s.err("two parameters have the same name");
            }
        }
        s.p = body;
    }
    /// Has the closure at `tk`, in the library, no `#[rustc_inherit_overflow_checks]`?
    #[cold]
    fn unmarked_closure(&self, tk: u32) -> bool {
        let g = self.g;
        !(g.tok(tk - 1).kind() == k::RB
            && g.tok(tk - 2).kind() == k::IDENT
            && g.name(g.tok(tk - 2).payload()) == "rustc_inherit_overflow_checks")
    }
    /// A closure whose body `f` compiles, given the places of the parameters.
    pub(super) fn closure_with(
        &mut self,
        tk: u32,
        mv: bool,
        tys: &[Ty],
        ret: Ty,
        dst: Dst,
        f: impl FnOnce(&mut Self, &[V]) -> E,
    ) -> E {
        use std::mem::{replace, take};
        let g = self.g;
        let briefs = self.tl.brief.len() as u32;
        let was = (self.tl.sc, self.tl.pp, self.tl.fork, self.tl.from, self.tl.own);
        if self.tl_on {
            self.tl.flush();
            // An `async` block gives a `Poll` of that. What a `gen` block yields goes where others have their result.
            let gives = match self.coro.kind {
                CloKind::Async if self.is_coro => self.coro.out,
                CloKind::Gen | CloKind::AsyncGen if self.is_coro => self.coro.yt,
                CloKind::Coroutine | CloKind::StaticCoroutine if self.is_coro => {
                    self.plist(&[self.coro.yt, self.coro.out])
                }
                _ => ret,
            };
            let to = self.tl.root(trail::El::Temp, gives);
            self.tl.clos += 1;
            self.tl.own = self.tl.clos; // That of a block before it.
            if self.is_coro && self.coro.kind.is_coroutine() {
                self.room.tl.flows.push(self.room.tl.own);
            }

            self.tl.rest = NONE;
            match self.tl.asked_kind.take() {
                Some(FNONCE) => self.room.tl.once.push(self.room.tl.own),
                Some(FNMUT) => self.room.tl.changing.push(self.room.tl.own),
                _ => {}
            }
            self.room.tl.put(
                trail::K::Closure,
                if self.room.is_coro && self.room.coro.asy {
                    trail::OF_ASYNC
                } else {
                    mv as u8
                },
                tk,
                self.room.tl.own,
                to,
            );
        }
        let mut inner = self.pool.pop().unwrap_or_default();
        inner.clear();
        self.whalf.0 = NOREF;
        let (outer, n0, n1) = (replace(&mut self.b, inner), self.pclos.len(), self.odds.len());
        let ghost = replace(&mut self.ghost, false);
        let saved = (
            replace(&mut self.ret, ret),
            self.rdst,
            self.gret,
            take(&mut self.loopstack),
            take(&mut self.cx),
            (
                self.block_start,
                self.last_call,
                self.last_side,
                self.dead,
                self.div,
                self.nostruct,
                self.cmode,
                self.kctx,
            ),
            self.tagc,
            self.bind_base,
        );
        let up = (self.incl, self.fast, self.vbase, {
            let x = self.npool.pop().unwrap_or_default();
            replace(&mut self.notes, x)
        });
        let about = self.other_body();
        let mark = self.undo.len();
        (self.incl, self.fast, self.vbase) = (true, 0, self.vars.len() as u32);
        (
            self.rdst,
            self.gret,
            self.block_start,
            self.last_call,
            self.last_side,
            self.dead,
            self.div,
            self.cmode,
            self.kctx,
            self.tagc,
        ) = (ND, NOREF, 0, 0, 0, false, false, false, false, NOTAG);
        let kclo = self.kclo;
        self.kclo |= saved.5 .6;
        let coro = std::mem::take(&mut self.is_coro);
        let old_coro = if coro {
            None
        } else {
            Some(replace(&mut self.coro, NO_CORO))
        };
        let env = self.newlocal(t::USIZE, 0);
        let dr = replace(&mut self.room.dr, self.room.bdr);
        let outer_d = if self.bdr {
            let d = take(&mut self.d);
            self.begin_env();
            Some(d)
        } else {
            None
        };
        self.b.ret = ret;
        self.b.lib = if outer.lib & crate::pre::NOCHK != 0 && !self.unmarked_closure(tk) {
            outer.lib & !crate::pre::NOCHK | crate::pre::DEPENDS
        } else {
            outer.lib
        };
        if self.cls(ret) == Cls::Agg {
            let l = self.newlocal(t::USIZE, 0);
            self.b.sret = mk(LOC, l);
            if !self.regs(ret) {
                self.rdst = Dst { p: self.b.sret, off: 0 };
            }
        }
        let mut vals = Vec::with_capacity(tys.len());
        for &ty in tys {
            let v = match self.cls(ty) {
                Cls::Unit => Unit,
                Cls::Scalar => {
                    let l = self.newlocal(ty, 0);
                    self.b.params.push(l);
                    Var(l)
                }
                Cls::Fat => {
                    let l = self.newlocal(t::USIZE, 0);
                    self.newlocal(t::USIZE, 0);
                    self.b.params.extend([l, l + 1]);
                    Var(l)
                }
                Cls::Agg if self.regs(ty) => {
                    let d = self.memlocal(ty);
                    self.reg_param(ty, ri(d.p) as u32);
                    L(d.p, 0)
                }
                Cls::Agg => {
                    let l = self.newlocal(t::USIZE, OWNED);
                    self.b.params.push(l);
                    L(mk(LOC, l), 0)
                }
            };
            vals.push(v);
        }
        let mut e = f(self, &vals);
        // `true || x`: what follows the jump is dead, its target is not.
        if let J(..) = e.v() {
            e = self.rv(e);
        }
        if !self.dead {
            // What the body leaves without a name ends before the parameters.
            self.tl.rest = briefs;
            self.ret_(e);
        } else {
            let e = self.coerce(e, ret);
            let e = self.pre(e);
            self.note_moved(match e.v() {
                M(p, o) => E::new(e.ty(), L(p, o)),
                _ => e,
            });
        }
        self.far_ends();
        self.pop_scope(mark);
        let ends = if self.tl_on {
            {
                let at = self.last_token();
                let own = self.tl.own;
                self.tl.put(trail::K::ClosureEnd, 0, at, own, NONE);
            }
            self.tl.l.len() - 1
        } else {
            NONE as usize
        };
        (self.tl.sc, self.tl.pp, self.tl.fork, self.tl.from, self.tl.own) = was;
        let id = g.new_clo(Clo {
            tok: g.srcpos(tk),
            konst: Told::new(g.tok(tk) == kw(s::CONST)).peek(),
            st: Told::new(0),
            inner: Told::new(List::EMPTY),
            at: Told::new(0),
            caps: Told::new(List::EMPTY),
            real: Told::new(List::EMPTY),
            kind: Told::new(if coro { self.coro.kind } else { CloKind::Unread }),
            params: Told::new(t::UNIT),
            ret: Told::new(t::UNIT),
            kept: ToldRef::new(None),
            within: Told::new(CloInBits::OTHER),
            up: Told::new(None),
            asy: coro && self.coro.asy,
            sibling: Told::new(0),
            lends: Told::new(false),
            lent: Told::new(None),
        });
        for p in &self.pclos[n0..] {
            let c = &g.clos[p.id];
            if c.up.peek().is_none() {
                c.up.set(Some(id));
            }
        }
        let l: Vec<Ty> = (0..self.psc.len() as u32).map(|i| Ty::param(i)).collect();
        let ty = g.intern(Tk::Closure(id, self.intern_tuple(&l)));
        if self.tl_on {
            self.tl_closure(ends, tk, ty);
        }
        for k in 0..if coro { self.coro.own.len() } else { 0 } {
            self.room.b.gargs[self.room.coro.own[k] as usize] = ty;
        }
        let lent = if coro { self.lent() } else { vec![] };
        let asy = coro && self.coro.asy;
        let (nodes, items, kind) = self.captures(mv && !asy, self.g.edition_of(tk) < "2021", ty);
        let why = self.notes.why;
        if self.notes.changes != 0 {
            self.tell_changes(tk, self.notes.changes);
        }
        if g.feat(crate::mac::RUSTC) && crate::attr::shows_captures(g, tk) {
            self.show_captures(tk, &nodes, &items);
        }
        // It may also have a `&mut` of the closure's to itself: that is all the same to a call by value.
        // The copy of a pointer in a box refers to what is the closure's, too.
        let lends = if asy && mv && items.iter().any(|i| !i.val || i.bx != Ty::NONE) {
            Lends::Kept
        } else if asy && items.iter().any(|i| i.mode == WRITE && (!i.val || i.reborrow)) {
            Lends::Reborrowed
        } else {
            Lends::No
        };
        if self.odds.len() > n1 {
            self.settle_odds(n1);
        }
        if self.dr {
            self.elab();
            self.share_ends();
        }
        if !items.is_empty() && !coro {
            self.b.params.insert(0, env);
        }
        // `pre` marked the loads of fat pointers for `captures`.
        for i in 0..self.b.insts.len() {
            let x = self.b.insts[i];
            if x.op == op::LOAD && mods(x.ty) != 0 && self.is_fat(x.ty) {
                self.b.insts[i].ty = t::USIZE;
            }
        }
        let (across, out) = if coro {
            (
                self.states(
                    &lent,
                    ty,
                    &items.iter().map(|i| if i.val { i.at.ty } else { Ty::NONE }).collect::<Vec<_>>(),
                ),
                match self.coro.kind {
                    CloKind::Async => self.coro.out,
                    CloKind::Gen | CloKind::AsyncGen => self.coro.yt,
                    _ => self.plist(&[self.coro.yt, self.coro.out]),
                },
            )
        } else {
            ((vec![], vec![], vec![]), Ty::NONE)
        };
        let (state, flow) = (if self.coro.wide { t::U16 } else { t::U8 }, self.coro.kind);
        if let Some(c) = old_coro {
            self.coro = c;
        }
        // Back in the enclosing body.
        self.whalf.0 = NOREF;
        self.this_body(about);
        let body = replace(&mut self.b, outer);
        self.dr = dr;
        let chains = match outer_d {
            Some(d) => {
                let c = take(&mut self.d.chains);
                self.d = d;
                c
            }
            None => vec![],
        };
        (
            self.ret,
            self.rdst,
            self.gret,
            self.loopstack,
            self.cx,
            (
                self.block_start,
                self.last_call,
                self.last_side,
                self.dead,
                self.div,
                self.nostruct,
                self.cmode,
                self.kctx,
            ),
            self.tagc,
            self.bind_base,
        ) = saved;
        self.ghost = ghost;
        self.kclo = kclo;
        let used = replace(&mut self.notes, up.3);
        self.npool.push(used);
        (self.incl, self.fast, self.vbase) = (up.0, up.1, up.2);
        let params = self.plist(tys);
        let (mut caps, mut real) = (Vec::with_capacity(items.len()), Vec::with_capacity(items.len()));
        let mut v = Unit;
        if !items.is_empty() || coro {
            let (ds, r) = self.aggdst(ty, dst);
            v = r;
            let s0 = self.due();
            // What it moves it moves where it begins.
            let end = replace(&mut self.p, tk + 1);
            for (k, it) in items.iter().enumerate() {
                let (t, l) = self.capture(ty, ds, k as u32, it, &nodes, chains.get(k).map_or(&[], |c| c));
                caps.push(t);
                real.push(l);
                if self.dr && it.val {
                    let q = self.addr(ds.p, ds.off);
                    let f = self.e1(op::FIELD, ty, q, k as u32);
                    self.part(t, f, 0);
                }
            }
            self.p = end;
            self.land(s0);
            if coro {
                g.clos[id].st.set(items.len() as u32);
                let q = self.addr(ds.p, ds.off);
                let f = self.e1(op::FIELD, ty, q, items.len() as u32);
                let z = self.imm(0);
                self.store(state, f, 0, z);
                if lends == Lends::Kept {
                    let f = self.e1(op::FIELD, ty, q, (items.len() + 1 + across.0.len()) as u32);
                    self.store(t::USIZE, f, 0, z);
                }
            }
        }
        let (kind, ret) = if coro {
            caps.push(state);
            caps.extend(&across.0);
            real.extend(&across.1);
            (flow, out)
        } else {
            (kind.into(), ret)
        };
        self.pclos.push(PClo {
            id,
            kind,
            params,
            ret,
            caps,
            real,
            tok: tk,
            at: across.2,
            lends,
            body,
            why,
            once: false,
        });
        E::new(ty, v)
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
    /// The place of variable `i` of the enclosing body, a parameter of an `async fn`, which goes into the future even
    /// if it is not used.
    pub(super) fn argument(&mut self, i: u32) -> V {
        let e = self.slow_var(i);
        if let L(r, _) = e.v() {
            self.notes.uses.push((r, 0, MOVE_, e.ty()));
        }
        e.v()
    }
    /// Variable `i`, if it is one of an enclosing body or its type was not known when it was declared.
    #[cold]
    pub(super) fn slow_var(&mut self, i: u32) -> E {
        if self.lnt.is_some() {
            if let Some(l) = &mut self.room.lnt {
                l.used(self.g, i as usize, self.room.p - 1);
            }
        }
        let mut x = self.vars[i as usize];
        if i < self.vbase {
            if x.v() == Unit {
                return E::new(x.ty(), Unit);
            }
            // Two instructions, whose meaning `captures` decides.
            let r = self.e1(op::FIELD, t::UNIT, mk(LOC, 0), 0);
            let r = self.load(t::USIZE, r, 0);
            self.notes.roots.push((ri(r) as u32, i));
            self.room.notes.at.push(self.room.p - 1);
            let e = E::new(x.ty(), L(r, 0));
            if self.dr {
                self.notes.order.push((ri(r) as u32, i));
                self.note_captured(i, e);
            }
            return e;
        }
        if let Var(l) = x.v() {
            let t = self.norm(x.ty(), false);
            if !t.is_local() && self.cls(t) == Cls::Agg {
                let y = &mut self.b.locals[l as usize];
                y.ty = t;
                y.flags |= MEM;
                x.set_v(L(mk(ADDR, l), 0));
            } else if t.is_local() && self.b.locals[l as usize].flags & (MEM | PAIR) == MEM {
                x.set_v(L(mk(ADDR, l), 0)); // `[(D, {integer}); 2]`
            }
        }
        x
    }
    /// The address `r` of a place of type `ty` was taken, by a reference of kind `m`.
    #[cold]
    pub(super) fn note_ref(&mut self, v: V, m: u32, ty: Ty) {
        if let S(r) | F(r, _) = v {
            self.note(r, 0, if m == MUTREF { WRITE } else { READ }, ty, r);
        }
    }
    /// Is it a pointer that has a length or a vtable in some instances of this body?
    pub(super) fn may_fat(&self, t: Ty) -> bool {
        t != Ty::NONE && mods(t) != 0 && mods(t) >> 3 == 0 && t.base() >= t::PARAM0 && self.may_open(t.base())
    }
    fn is_raw(&self, t: Ty) -> bool {
        let t = self.sh(t);
        mods(t) != 0 && self.der(t).0 > MUTREF
    }
    /// `e` is a raw pointer that is followed, or a reference that `transmute` makes another of: what it points to,
    /// maybe as another type, is no place in a variable that is captured. That is only what its address was taken of.
    #[cold]
    #[inline(never)]
    pub(super) fn raw_value(&mut self, e: E) -> E {
        let S(p) = e.v() else { return e };
        let own = match rk(p) {
            TMP => {
                let i = &self.b.insts[ri(p)];
                matches!(i.op, op::CALL | op::CALLG) || i.op == op::LOAD && self.is_raw(i.ty)
            }
            LOC => self.is_raw(self.b.locals[ri(p)].ty),
            _ => true,
        };
        if own {
            return e;
        }
        let z = self.imm(0);
        E::new(e.ty(), S(self.e2(op::OR, t::USIZE, p, z)))
    }
    /// The place at `r + off` is used, by means of the reference `by`.
    fn note(&mut self, r: Ref, off: u32, mode: u8, ty: Ty, by: Ref) {
        if self.incl {
            self.notes.uses.push((r, off, mode, ty));
            if rk(by) == TMP {
                self.notes.taken.push(ri(by) as u32);
            }
        }
    }
    /// A reference that was taken to read at `r` is one to change it with.
    #[cold]
    pub(super) fn note_changed(&mut self, r: Ref) {
        for u in &mut self.notes.uses {
            if u.0 == r && u.2 == READ {
                u.2 = WRITE;
            }
        }
    }
    /// The value `e` is used, even if nothing comes of it.
    #[cold]
    pub(super) fn note_value(&mut self, e: E) {
        // A value with a `drop` always goes somewhere.
        if self.dr && self.nd(e.ty()) {
            return;
        }
        self.note_moved(e);
    }
    /// The operand `e` where a `want` is known to be needed: a pointer is loaded, which lends it on, as in an argument.
    /// Else it is moved.
    #[cold]
    pub(super) fn lent_on(&mut self, e: E, want: Ty) -> E {
        if want != Ty::NONE && mods(self.sh(want)) != 0 && mods(self.sh(e.ty())) != 0 {
            self.rv(e)
        } else {
            e
        }
    }
    fn note_moved(&mut self, e: E) {
        match e.v() {
            L(p, o) => self.note(p, o, MOVE_, e.ty(), NOREF),
            S(q) | F(q, _) => {
                let t = self.sh(e.ty());
                if mods(t) == 0 {
                    return;
                }
                // A reference that was read here, maybe into a local; one that was made here has its note.
                let q = if rk(q) == LOC {
                    self.b
                        .insts
                        .iter()
                        .rev()
                        .find(|x| x.op == op::SET && x.a == ri(q) as u32)
                        .map_or(q, |x| x.b)
                } else {
                    q
                };
                let m = self.der(t).0;
                if m <= MUTREF
                    && rk(q) == TMP
                    && matches!(self.b.insts[ri(q)], Inst { op: op::LOAD, ty, .. } if mods(ty) != 0)
                {
                    self.note(q, 0, if m == MUTREF { WRITE } else { READ }, Ty::NONE, NOREF);
                }
            }
            _ => {}
        }
    }
    /// All of the place at `r + off` counts as read although only a part is: an array that is indexed, an enum whose
    /// variant is tested.
    #[cold]
    pub(super) fn note_all(&mut self, r: Ref, off: u32, ty: Ty) {
        self.notes.uses.push((r, off, READ, ty));
    }
    /// How many notes and instructions there are.
    #[cold]
    pub(super) fn accesses(&self) -> (usize, u32) {
        (self.notes.uses.len(), self.pos())
    }
    /// `note_all`, as note number `i`.
    #[cold]
    pub(super) fn note_whole(&mut self, i: usize, r: Ref, off: u32, ty: Ty) {
        self.notes.uses.insert(i, (r, off, READ, ty));
        self.notes.settled.inserted(1, i);
    }
    /// The same place by an access of its own, so that parts of a pattern can be captured one by one.
    #[cold]
    pub(super) fn leaf(&mut self, e: E) -> E {
        let L(mut r, o) = e.v() else { return e };
        let mut l = vec![];
        let var = loop {
            match rk(r) {
                TMP => {
                    let i = ri(r) as u32;
                    if let Some(x) = self.notes.roots.iter().rev().find(|x| x.0 == i) {
                        break x.1;
                    }
                    let x = self.b.insts[i as usize];
                    if !matches!(x.op, op::PADD | op::FIELD | op::ELEM) && (x.op != op::LOAD || mods(x.ty) == 0) {
                        return e;
                    }
                    let t = if x.op == op::LOAD { self.box_at(i) } else { Ty::NONE };
                    l.push((x, t, self.dr && self.d.boxes.contains(&r)));
                    r = x.a;
                }
                LOC => {
                    // A variable of the closure may get another value, maybe by an assignment further down in a loop.
                    // Only what a match keeps has one for good.
                    if self.vars[self.vbase as usize..]
                        .iter()
                        .any(|v| matches!(v.v(), Var(l) if l == ri(r) as u32))
                    {
                        return e;
                    }
                    let mut sets = self.b.insts.iter().filter(|x| x.op == op::SET && x.a == ri(r) as u32);
                    match (sets.next(), sets.next()) {
                        (Some(x), None) => r = x.b,
                        _ => return e,
                    }
                }
                _ => return e,
            }
        };
        let L(mut r, _) = self.slow_var(var).v() else { return e };
        for (x, t, own) in l.iter().rev() {
            r = if x.op == op::ELEM {
                self.e2(x.op, x.ty, r, x.b)
            } else {
                self.e1(x.op, x.ty, r, x.b)
            };
            if *t != Ty::NONE {
                self.note_box(r, *t);
            }
            if *own {
                self.d.boxes.push(r);
            }
        }
        let n = E::new(e.ty(), L(r, o));
        if self.dr {
            self.note_same(e, n);
        }
        n
    }
    /// The type of the box whose pointer instruction `i` loads.
    fn box_at(&self, i: u32) -> Ty {
        self.notes.boxes.iter().rev().find(|x| x.0 == i).map_or(Ty::NONE, |x| x.1)
    }
    /// Instruction `r`, or the last one, reads without moving.
    #[cold]
    pub(super) fn peek_at(&mut self, r: Option<Ref>) {
        let i = match r {
            Some(r) if rk(r) == TMP => ri(r) as u32,
            _ => self.pos().wrapping_sub(1),
        };
        self.notes.peeks.push(i);
    }
    /// Instruction `r` gives the address of a field whose place depends on the object that it is.
    #[cold]
    pub(super) fn note_end(&mut self, r: Ref) {
        if self.incl && rk(r) == TMP {
            self.notes.ends.push(ri(r) as u32);
        }
    }
    /// Forgets notes on instructions that were dropped.
    #[cold]
    pub(super) fn trim(&mut self, n: u32) {
        let x = &mut self.notes;
        let [roots, uses, taken, ends, peeks, boxes, lent, copied] = x.settled.before(n);
        retain_from(&mut x.roots, roots, |r| r.0 < n);
        x.at.truncate(x.roots.len());
        retain_from(&mut x.uses, uses, |r| rk(r.0) != TMP || (ri(r.0) as u32) < n);
        retain_from(&mut x.taken, taken, |r| *r < n);
        retain_from(&mut x.ends, ends, |r| *r < n);
        retain_from(&mut x.peeks, peeks, |r| *r < n);
        retain_from(&mut x.boxes, boxes, |r| r.0 < n);
        retain_from(&mut x.lent, lent, |r| r.0 < n);
        retain_from(&mut x.copied, copied, |r| (ri(r.0) as u32) < n);
        let lens = [
            x.roots.len(),
            x.uses.len(),
            x.taken.len(),
            x.ends.len(),
            x.peeks.len(),
            x.boxes.len(),
            x.lent.len(),
            x.copied.len(),
        ];
        x.settled.set(n, lens);
    }
    /// The reference `e` that a closure has captured is lent on as `kind`, before it becomes another one: by what a
    /// closure reads its captures get their types and it its traits.
    #[cold]
    pub(super) fn lent_before(&mut self, e: E, kind: u32) -> E {
        let was = self.sh(e.ty());
        let (held, to) = self.der(was);
        let from = self.pos();
        let e = self.rv(e.typed(self.ptr_to(to, kind)));
        if held != kind {
            let insts = self.room.b.insts[from as usize..].iter().zip(from..);
            let loads = insts.filter(|(i, _)| i.op == op::LOAD && mods(i.ty) != 0);
            self.room.notes.lent.extend(loads.map(|(_, at)| (at, was)));
        }
        e
    }
    fn note_copied(&mut self, v: V, t: Ty) {
        if let L(p, o) | M(p, o) = v {
            if rk(p) == TMP {
                self.notes.copied.push((p, o, t));
            }
        }
    }
    /// The value `v`, or one that is about to be copied from there, is the pointer of a box of type `t`.
    #[cold]
    pub(super) fn note_unboxed(&mut self, v: V, t: Ty) {
        if let S(q) | F(q, _) = v {
            self.note_box(q, t);
        } else {
            self.note_copied(v, t);
        }
    }
    /// The last instruction loads the pointer of a box of type `t`.
    #[cold]
    pub(super) fn note_box(&mut self, r: Ref, t: Ty) {
        if rk(r) == TMP {
            self.notes.boxes.push((ri(r) as u32, t));
        }
    }

    // ------------------------------------------------------------ captures
    pub(super) fn size_of(&self, ty: Ty) -> u64 {
        if ty == Ty::NONE {
            return INF;
        }
        let t = self.norm(ty, true);
        if mods(t) != 0 {
            return self.g.pw as u64 * if self.is_fat(t) { 2 } else { 1 };
        }
        if self.conc(t) && !self.unsized_(t) {
            self.g.layout(t).size as u64
        } else {
            INF
        }
    }
    /// Works out from the finished body what it captures, makes its accesses use the captured values, and tells which
    /// `Fn` traits it has. `old`: the rules before edition 2021, all of each variable that is in it, if only in `let _
    /// = x`.
    fn captures(&mut self, mv: bool, old: bool, clo: Ty) -> (Vec<Node>, Vec<Item>, CallBy) {
        (self.notes.why, self.notes.changes) = ([(NONE, 0); 2], 0);
        if self.notes.roots.is_empty() {
            self.notes.clear();
            if self.dr {
                self.end_env(&[], vec![], clo, CallBy::Fn);
            }
            return (vec![], vec![], CallBy::Fn);
        }
        let mut notes = std::mem::take(&mut self.notes);
        let mut b = std::mem::take(&mut self.b);
        self.b.paths = std::mem::take(&mut b.paths);
        let Scratch { mut im, mut lm, mut nset, mut peek, mut taken, mut uses, mut of } =
            std::mem::take(&mut self.scratch);
        let n = b.insts.len();
        // For each instruction whose value is an address in a captured variable: node + 1, offset, access + 1.
        blank(&mut im, n, (0, 0, 0));
        blank(&mut lm, b.locals.len(), (0, 0, 0));
        blank(&mut nset, b.locals.len(), 0);
        for i in &b.insts {
            if i.op == op::SET {
                let x = &mut nset[i.a as usize];
                *x = x.saturating_add(1);
            }
        }
        for (x, l) in nset.iter_mut().zip(&b.locals) {
            if l.flags & MEM != 0 {
                *x = 9;
            }
        }
        let mut nodes: Vec<Node> = vec![];
        uses.clear();
        let mut kind = CallBy::Fn;
        let mut node_at = Buckets::default();
        let mut add = |nodes: &mut Vec<Node>, x: Node| {
            let known = node_at.find(x.key(), |i| nodes[i] == x);
            known.unwrap_or_else(|| {
                nodes.push(x);
                node_at.push(x.key());
                nodes.len() - 1
            }) as u32
                + 1
        };
        for (a, &(i, v)) in notes.roots.iter().enumerate() {
            im[i as usize] = (add(&mut nodes, Node { par: NONE, off: 0, step: Step::Var(v) }), 0, a as u32 + 1);
        }
        macro_rules! used {
            ($m:expr, $ty:expr, $mode:expr) => {{
                let m = $m;
                let (k, mut it) = self.use_of(mv, &nodes, m.0 - 1, m.1, self.norm($ty, false), $mode);
                if self.dr && it.val && it.at.ty != Ty::NONE && self.builtin(COPY, it.at.ty) != Answer::Yes {
                    it.at = self.whole_at(&im, &lm, it.at);
                }
                if k < kind {
                    // Of each trait that it loses, `Fn` first.
                    for lost in k as usize + 1..=kind as usize {
                        notes.why[2 - lost] = (notes.at[m.2 as usize - 1], it.mode);
                    }
                    kind = k;
                }
                uses.push(Use { acc: m.2 - 1, it });
            }};
        }
        macro_rules! at {
            ($r:expr) => {{
                let r = $r;
                match rk(r) {
                    TMP => im[ri(r)],
                    LOC => lm[ri(r)],
                    _ => (0, 0, 0),
                }
            }};
        }
        // A copy: that of a reference borrows its target again. One of a `&`, or of a `&mut` that becomes a `&`, is
        // what it points to: rustc has that if it is lent on, and else nobody may change the variable while the closure
        // lives.
        macro_rules! lent {
            ($m:expr, $ty:expr, $mode:expr, $box:expr) => {{
                let (m, ty): ((u32, u32, u32), Ty) = ($m, self.sh($ty));
                if self.may_fat(ty) && self.der(ty).0 <= MUTREF
                    || mods(ty) != 0 && (self.der(ty).0 == REF || self.der(ty).0 == MUTREF && $mode == READ)
                {
                    let d = add(
                        &mut nodes,
                        Node {
                            par: m.0 - 1,
                            off: m.1,
                            step: Step::Deref(Through { pointer: self.norm(ty, false), boxed: $box, lent: Ty::NONE }),
                        },
                    );
                    used!(
                        (d, 0, m.2),
                        Ty::NONE,
                        if self.der(ty).0 == MUTREF && $mode != READ {
                            WRITE
                        } else {
                            READ
                        }
                    );
                } else {
                    used!(m, ty, $mode);
                }
            }};
        }
        blank(&mut peek, n, false);
        for i in &notes.peeks {
            if (*i as usize) < n {
                peek[*i as usize] = true;
            }
        }
        blank(&mut taken, n, false);
        for x in &notes.taken {
            taken[*x as usize] = true;
        }
        // Locals that hold such a reference: what it points to is noted with its type where it was made.
        let mut ltaken = vec![false; b.locals.len()];
        for i in 0..n {
            let ins = b.insts[i];
            macro_rules! known {
                ($r:expr) => {
                    match rk($r) {
                        TMP => taken[ri($r)],
                        LOC => ltaken[ri($r)],
                        _ => false,
                    }
                };
            }
            // A reference used as a value: borrows its target again.
            macro_rules! val {
                ($r:expr) => {{
                    let r = $r;
                    let m = at!(r);
                    if m.0 != 0 && !known!(r) {
                        let md = if let Step::Deref(Through { pointer: t, .. }) = nodes[m.0 as usize - 1].step {
                            if self.der(t).0 == MUTREF {
                                WRITE
                            } else {
                                READ
                            }
                        } else {
                            READ
                        };
                        used!(m, Ty::NONE, md);
                    }
                }};
            }
            match ins.op {
                op::LOAD => {
                    let m = at!(ins.a);
                    if m.0 == 0 || im[i].0 != 0 {
                        continue;
                    }
                    let ty = if mods(ins.ty) != 0 { ins.ty } else { self.sh(ins.ty) };
                    let m = (m.0, m.1.wrapping_add(ins.b), m.2);
                    // The length that belongs to the address just loaded.
                    if ty == t::USIZE && i != 0 {
                        let q = b.insts[i - 1];
                        if q.op == op::LOAD
                            && q.a == ins.a
                            && q.b + self.g.pw == ins.b
                            && mods(q.ty) != 0
                            && self.is_fat(q.ty)
                        {
                            im[i].2 = m.2;
                            if ins.uses != 0 && im[i - 1].0 != 0 {
                                used!(im[i - 1], Ty::NONE, READ);
                            }
                            continue;
                        }
                    }
                    if mods(ty) != 0 && self.der(ty).0 <= MUTREF {
                        let noted =
                            |l: &[(u32, Ty)]| l.iter().find(|x| x.0 == i as u32).map_or(Ty::NONE, |x| self.sh(x.1));
                        im[i] = (
                            add(
                                &mut nodes,
                                Node {
                                    par: m.0 - 1,
                                    off: m.1,
                                    step: Step::Deref(Through {
                                        pointer: self.norm(ty, false),
                                        boxed: noted(&notes.boxes),
                                        lent: noted(&notes.lent),
                                    }),
                                },
                            ),
                            0,
                            m.2,
                        );
                    } else {
                        im[i].2 = m.2;
                        used!(m, ty, if peek[i] { READ } else { MOVE_ });
                    }
                }
                op::PADD => {
                    let m = at!(ins.a);
                    if m.0 != 0 {
                        im[i] = (m.0, m.1.wrapping_add(ins.b), m.2);
                    }
                }
                // To a field that is an object: as to an element.
                op::WADD if notes.ends.contains(&(i as u32 + 2)) => {}
                op::AND if notes.ends.contains(&(i as u32)) => {
                    let m = at!(b.insts[i - 2].a);
                    if m.0 != 0 {
                        im[i] = (add(&mut nodes, Node { par: m.0 - 1, off: m.1, step: Step::Elem }), 0, m.2);
                    }
                }
                op::FIELD => {
                    let m = at!(ins.a);
                    if m.0 == 0 {
                        continue;
                    }
                    let ty = self.norm(ins.ty, false);
                    im[i] = if self.conc(ty) {
                        (m.0, m.1 + self.g.field_off(ty, ins.b) as u32, m.2)
                    } else {
                        (add(&mut nodes, Node { par: m.0 - 1, off: m.1, step: Step::Field(ins.b, ty) }), 0, m.2)
                    };
                }
                op::ELEM => {
                    let m = at!(ins.a);
                    if m.0 != 0 {
                        im[i] = (add(&mut nodes, Node { par: m.0 - 1, off: m.1, step: Step::Elem }), 0, m.2);
                    }
                    val!(ins.b);
                }
                op::DROP => {
                    let m = at!(ins.a);
                    if m.0 != 0 {
                        used!(m, ins.ty, WRITE);
                    }
                }
                op::ISVAR | op::DISC => {
                    let m = at!(ins.a);
                    if m.0 != 0 {
                        used!(m, ins.ty, READ);
                    }
                }
                op::SETVAR => {
                    let m = at!(ins.a);
                    if m.0 != 0 {
                        used!((m.0, m.1 + ins.offset(), m.2), ins.ty, WRITE);
                    }
                }
                op::STORE => {
                    let m = at!(ins.a);
                    if m.0 != 0 {
                        used!((m.0, m.1 + ins.offset(), m.2), ins.ty, WRITE);
                    }
                    val!(ins.b);
                }
                op::COPY | op::FILL => {
                    let x = [0, 1, 2, 3].map(|j| b.extra[ins.a as usize + j]);
                    let m = at!(x[0]);
                    if m.0 != 0 {
                        used!(
                            (m.0, m.1 + x[1], m.2),
                            if ins.op == op::COPY {
                                ins.ty
                            } else {
                                let e = self.norm(ins.ty, true);
                                let n = self.ln(Len::of_bits(x[3]));
                                if e.is_local() || Self::ln_open(n) {
                                    Ty::NONE
                                } else {
                                    self.g.intern(Tk::Array(e, n))
                                }
                            },
                            WRITE
                        );
                    }
                    let m = at!(x[2]);
                    if m.0 == 0 {
                        continue;
                    }
                    if ins.op == op::COPY {
                        lent!(
                            (m.0, m.1 + x[3], m.2),
                            ins.ty,
                            if peek[i] { READ } else { MOVE_ },
                            notes
                                .copied
                                .iter()
                                .find(|c| (c.0, c.1) == (x[2], x[3]))
                                .map_or(Ty::NONE, |c| self.sh(c.2))
                        );
                    } else if ins.is_from_address() {
                        used!(m, ins.ty, READ);
                    } else {
                        val!(x[2]);
                    }
                }
                op::CALL | op::CALLG => {
                    let x = ins.b as usize;
                    let c = (b.extra[x] & NARGS) as usize;
                    if b.extra[x + 1] != NOREF {
                        let m = at!(b.extra[x + 1]);
                        if m.0 != 0 {
                            used!(m, ins.ty, WRITE);
                        }
                    }
                    for j in 0..c {
                        val!(b.extra[x + 2 + j]);
                    }
                }
                // Locals that hold an address for good, as patterns make them, stand for it.
                op::SET => {
                    let m = at!(ins.b);
                    if m.0 != 0 && nset[ins.a as usize] == 1 && !self.is_raw(b.locals[ins.a as usize].ty) {
                        lm[ins.a as usize] = m;
                        ltaken[ins.a as usize] = known!(ins.b);
                    } else {
                        val!(ins.b);
                    }
                }
                op::RET | op::RETG => {
                    if ins.a != NOREF {
                        val!(ins.a);
                    }
                    if ins.b != NOREF {
                        val!(ins.b);
                    }
                }
                op::CAST | op::NEG | op::NOT | op::WNEG | op::UN | op::BITS | op::ALOAD | op::BRT | op::BRF => {
                    val!(ins.a)
                }
                op::ACAS => {
                    val!(ins.a);
                    for j in 0..2 {
                        val!(b.extra[ins.b as usize + j]);
                    }
                }
                op::MUL..=op::GE | op::UMULH | op::PICK | op::ROR | op::ASTORE..=op::AMIN | op::CHKIDX..=op::CHKNE => {
                    val!(ins.a);
                    val!(ins.b);
                }
                _ => {}
            }
        }
        for &(r, off, mode, ty) in &notes.uses {
            let m = at!(r);
            if m.0 != 0 {
                let m = (m.0, m.1 + off, m.2);
                if mode == MOVE_ {
                    lent!(m, ty, mode, Ty::NONE);
                } else {
                    used!(m, ty, mode);
                }
            }
        }
        // An `async move` closure that uses up what it holds gives all of it to the future.
        if !mv && !self.coro.own.is_empty() && uses.iter().any(|u| u.it.mode == MOVE_ && u.it.var < self.coro.base) {
            b.paths = std::mem::take(&mut self.b.paths);
            (self.b, self.notes, self.scratch) = (b, notes, Scratch { im, lm, nset, peek, taken, uses, of });
            return self.captures(true, old, clo);
        }
        // One variable at a time, in the order in which they are first used: `let _ = x` is no use.
        let mut items: Vec<Item> = vec![];
        blank(&mut of, notes.roots.len(), NONE);
        let mut vars: Vec<u32> = vec![];
        let mut rank_of = Buckets::default();
        let rank = |rank_of: &Buckets, vars: &[u32], v: u32| rank_of.find((v, 0), |i| vars[i] == v);
        if !notes.order.is_empty() {
            let mut root_of = Buckets::default();
            for r in &notes.roots {
                root_of.push((r.1, 0));
            }
            for u in &uses {
                of[u.acc as usize] = 0;
            }
            for x in &notes.order {
                if rank(&rank_of, &vars, x.1).is_none()
                    && notes.roots.binary_search(x).map_or(true, |k| of[k] == 0)
                    && root_of.find((x.1, 0), |i| notes.roots[i].1 == x.1).is_some()
                {
                    vars.push(x.1);
                    rank_of.push((x.1, 0));
                }
            }
            of.fill(NONE);
        }
        for r in &notes.roots {
            if rank(&rank_of, &vars, r.1).is_none() {
                vars.push(r.1);
                rank_of.push((r.1, 0));
            }
        }
        let asks = old && self.g.lint.wants(crate::lint::l::rust_2021_incompatible_closure_captures);
        let twins = if self.dr { self.twins(&b, &im, &lm) } else { vec![] };
        if vars.len() > 1 {
            uses.sort_by_key(|u| rank(&rank_of, &vars, u.it.var));
        }
        for us in uses.chunk_by(|x, y| x.it.var == y.it.var) {
            let v = us[0].it.var;
            let k0 = items.len();
            for u in us {
                self.merge_use(&mut items, k0, u.it, &nodes);
            }
            for u in us {
                let k = items[k0..]
                    .iter()
                    .position(|i| self.covers(&nodes, i.at, u.it.at) == 2)
                    .map_or(NONE, |x| (k0 + x) as u32);
                let o = &mut of[u.acc as usize];
                if k == NONE || *o != NONE && *o != k {
                    *o = NONE - 1;
                } else {
                    *o = k;
                }
            }
            let whole = us.iter().any(|u| of[u.acc as usize] == NONE - 1)
                || items[k0..].iter().any(|i| i.val && i.at.ty == Ty::NONE);
            if asks && !whole {
                // Parts without a size may be at the same place, and are one item then: each time that one is moved it
                // is another.
                let small = us.iter().filter(|u| u.it.val && u.it.at.size == 0).map(|u| &u.it);
                let parts: Vec<Part> = items[k0..]
                    .iter()
                    .filter(|i| !i.val || i.at.size != 0)
                    .chain(small)
                    .map(|i| Part {
                        ty: self.norm(i.at.ty, true),
                        off: i.at.off as u64,
                        mode: if i.val { MOVE_ } else { i.mode },
                    })
                    .collect();
                if items[k0..].iter().all(|i| !i.val || nodes[i.at.node as usize].par == NONE) {
                    notes.changes |= self.capture_changes(self.vars[v as usize].ty(), &parts, mv);
                }
            }
            if whole || old || twins.contains(&v) {
                // An access that no single part serves: all of the variable.
                items.truncate(k0);
                let node = nodes.iter().position(|n| n.step == Step::Var(v)).unwrap() as u32;
                items.push(Item {
                    var: v,
                    at: Place { node, off: 0, size: INF, ty: self.vars[v as usize].ty() },
                    val: us.iter().any(|u| u.it.val),
                    mode: us.iter().map(|u| u.it.mode).max().unwrap(),
                    reborrow: false,
                    bx: Ty::NONE,
                });
                for u in us {
                    of[u.acc as usize] = k0 as u32;
                }
            }
        }
        if old {
            for &v in &vars {
                if !items.iter().any(|i| i.var == v) {
                    let node = nodes.iter().position(|n| n.step == Step::Var(v)).unwrap() as u32;
                    if asks {
                        notes.changes |= self.capture_changes(self.vars[v as usize].ty(), &[], mv);
                    }
                    items.push(Item {
                        var: v,
                        at: Place { node, off: 0, size: INF, ty: self.vars[v as usize].ty() },
                        val: mv,
                        mode: READ,
                        reborrow: false,
                        bx: Ty::NONE,
                    });
                }
            }
        }
        for it in &mut items {
            let Node { par, off, step: Step::Deref(Through { pointer: t, boxed: bx, .. }) } =
                nodes[it.at.node as usize]
            else {
                continue;
            };
            // A reference to all that one points to is a copy of that one. So is one to what a box holds, if that has a
            // length or a vtable: these are only in the box.
            if !it.val && it.at.size == INF && (bx == Ty::NONE || self.is_fat(t) || self.may_fat(t)) {
                *it = Item {
                    at: Place {
                        node: par,
                        off,
                        size: self.g.pw as u64 * if self.is_fat(t) { 2 } else { 1 },
                        ty: t,
                    },
                    val: true,
                    reborrow: true,
                    bx,
                    ..*it
                };
            }
        }
        // Both readings of a body need the same order, and note such pointers at different times: that of the places.
        if items.iter().any(|it| self.may_fat(self.sh(it.at.ty))) {
            let way = |it: &Item| {
                let mut l = vec![(it.at.off, 0)];
                let mut n = nodes[it.at.node as usize];
                while n.par != NONE {
                    l.push((
                        n.off,
                        match n.step {
                            Step::Field(i, _) => i + 1,
                            _ => 0,
                        },
                    ));
                    n = nodes[n.par as usize];
                }
                l.reverse();
                l
            };
            let mut l: Vec<usize> = (0..items.len()).collect();
            l.sort_by_key(|&i| (rank(&rank_of, &vars, items[i].var), way(&items[i])));
            let mut now = vec![0; l.len()];
            for (k, &i) in l.iter().enumerate() {
                now[i] = k as u32;
            }
            for o in &mut of {
                if let Some(k) = now.get(*o as usize) {
                    *o = *k;
                }
            }
            items = l.iter().map(|&i| items[i]).collect();
        }
        let paths = if self.dr {
            self.paths_at(&im, &lm)
        } else {
            PathsAt::default()
        };
        let mut own: Vec<u32> = if self.dr {
            items.iter().map(|it| self.path_near(&paths, &nodes, it)).collect()
        } else {
            vec![]
        };
        let mut ways: Vec<Vec<(u32, Ty)>> = own
            .iter()
            .map(|q| {
                let mut l = self.chain(*q);
                if let Some(i) = l.iter().position(|x| x.0 == drops::CONTENT) {
                    l.truncate(i);
                }
                l
            })
            .collect();
        for (q, it) in own.iter_mut().zip(&items) {
            if !it.val || it.bx != Ty::NONE || *q != self.path_among(&paths, it.at) {
                *q = NONE;
            }
        }
        if own.iter().filter(|q| **q != NONE).count() > 1 {
            // The parts of one variable are dropped in the order of their fields.
            let mut end = 0;
            while end < items.len() {
                let start = end;
                end += items[start..].iter().take_while(|it| it.var == items[start].var).count();
                let l: Vec<usize> = (start..end).filter(|&i| own[i] != NONE).collect();
                let mut m = l.clone();
                m.sort_by_key(|&i| self.chain(own[i]).iter().map(|x| x.0).collect::<Vec<_>>());
                if m == l {
                    continue;
                }
                let (i0, o0, w0) = (items.clone(), own.clone(), ways.clone());
                for (&to, &from) in l.iter().zip(&m) {
                    items[to] = i0[from];
                    own[to] = o0[from];
                    ways[to] = w0[from].clone();
                }
                for o in &mut of {
                    if let Some(k) = m.iter().position(|x| *x as u32 == *o) {
                        *o = l[k] as u32;
                    }
                }
            }
        }
        // Rewrite the accesses. The captured part stands alone in the closure: steps to it lead nowhere.
        for (a, &(r, _)) in notes.roots.iter().enumerate() {
            let r = r as usize;
            let Some(it) = items.get(of[a] as usize) else {
                for i in [r - 1, r] {
                    (b.insts[i].op, b.insts[i].ty, b.insts[i].b) = (op::PADD, t::UNIT, 0);
                }
                continue;
            };
            (b.insts[r - 1].ty, b.insts[r - 1].b) = (clo, of[a]);
            if it.val {
                (b.insts[r].op, b.insts[r].ty, b.insts[r].b) = (
                    op::PADD,
                    t::UNIT,
                    if nodes[it.at.node as usize].par == NONE {
                        0u32.wrapping_sub(it.at.off)
                    } else {
                        0
                    },
                );
            }
        }
        for i in 0..n {
            let (node, _, a) = im[i];
            if a == 0 || notes.roots[a as usize - 1].0 == i as u32 {
                continue;
            }
            let x = &mut b.insts[i];
            // Not really used?
            let Some(it) = items.get(of[a as usize - 1] as usize) else {
                if x.op == op::LOAD {
                    (x.op, x.ty, x.b) = (op::PADD, t::UNIT, 0);
                }
                continue;
            };
            if node == 0 {
                continue;
            }
            let mut q = it.at.node;
            while q != node - 1 && q != NONE {
                q = nodes[q as usize].par;
            }
            if q == NONE {
                continue;
            }
            let last = q == it.at.node;
            if last && at!(x.a).0 == node {
                continue;
            }
            (x.op, x.ty, x.b) = (
                op::PADD,
                t::UNIT,
                if last && it.val {
                    0u32.wrapping_sub(it.at.off)
                } else {
                    0
                },
            );
        }
        notes.clear();
        self.notes = notes;
        self.scratch = Scratch { im, lm, nset, peek, taken, uses, of };
        b.paths = std::mem::take(&mut self.b.paths);
        self.b = b;
        // Callers know the closure of the first reading, which sees more: there a use of what a `&mut` points to is no
        // move of the reference.
        if self.wide {
            let nth = self.pclos.len() as u32;
            if let Some(first) = self.cur.and_then(|f| self.g.nth_closure(f, nth)) {
                kind = self.g.clos[first].kind.peek().call().unwrap_or(kind);
            }
        }
        if self.dr {
            self.end_env(&own, ways, clo, kind);
        }
        (nodes, items, kind)
    }
    /// For `#[rustc_capture_analysis]`: an error with what the closure at `tk` captures. Fields are told by where they
    /// are, in bytes.
    #[cold]
    #[inline(never)]
    fn show_captures(&self, tk: u32, nodes: &[Node], items: &[Item]) -> ! {
        let mut l = vec![];
        for it in items {
            let mut place = String::new();
            let (mut node, mut off) = (it.at.node, it.at.off);
            loop {
                if off != 0 {
                    place = format!("+{off}{place}");
                }
                let x = nodes[node as usize];
                if let Step::Deref(..) = x.step {
                    place = format!(".*{place}");
                }
                if x.par == NONE {
                    break;
                }
                (node, off) = (x.par, x.off);
            }
            let name = self
                .scope
                .iter()
                .position(|v| *v == it.var + 1)
                .map_or("_", |sym| self.g.name(sym as u32));
            let how = if it.val && !it.reborrow {
                "ByValue"
            } else if it.mode == READ {
                "Immutable"
            } else {
                "Mutable"
            };
            l.push(format!("{name}{place} -> {how}"));
        }
        fail(
            tk,
            format!("Min Capture analysis includes: {}", if l.is_empty() { "nothing".into() } else { l.join(", ") }),
        )
    }
    /// The path of a captured place. A place in a box that only a closure in this body gets to has none, but the box
    /// has one.
    fn path_near(&self, paths: &PathsAt, nodes: &[Node], it: &Item) -> u32 {
        let mut at = if it.bx != Ty::NONE {
            Place { ty: it.bx, ..it.at }
        } else {
            it.at
        };
        loop {
            let q = self.path_among(paths, at);
            let Node { par, off, step: Step::Deref(Through { boxed: bx, .. }) } = nodes[at.node as usize] else {
                return q;
            };
            if q != NONE || bx == Ty::NONE {
                return q;
            }
            at = Place { node: par, off, size: self.g.pw as u64, ty: bx };
        }
    }
    /// The path whose value is at a captured place, of all.
    fn path_for(&self, im: &[Addr], lm: &[Addr], at: Place) -> u32 {
        self.path_places()
            .find(|(_, x, place)| node_of(im, lm, *place) == Some((at.node, at.off)) && self.is_of(x.ty, at))
            .map_or(NONE, |x| x.0)
    }
    /// The same for many places, once the addresses are known.
    fn path_among(&self, paths: &PathsAt, at: Place) -> u32 {
        let key = (at.node, at.off);
        let is_it = |i: usize| {
            let (place, path) = paths.list[i];
            place == key && self.is_of(self.b.paths[path as usize].ty, at)
        };
        paths.index.find(key, is_it).map_or(NONE, |i| paths.list[i].1)
    }
    fn is_of(&self, ty: Ty, at: Place) -> bool {
        ty != Ty::NONE && (at.ty == Ty::NONE || self.same(ty, at.ty) != Answer::No)
    }
    /// All paths at captured places, the first one last: that is the one to be found.
    fn paths_at(&self, im: &[Addr], lm: &[Addr]) -> PathsAt {
        let mut all = PathsAt::default();
        for (path, _, place) in self.path_places() {
            if let Some(key) = node_of(im, lm, place) {
                all.list.push((key, path));
            }
        }
        all.list.reverse();
        for x in &all.list {
            all.index.push(x.0);
        }
        all
    }
    /// What a move from there captures: nothing can be moved out of a type with a `drop` of its own.
    #[cold]
    fn whole_at(&self, im: &[Addr], lm: &[Addr], at: Place) -> Place {
        let q = self.path_for(im, lm, at);
        if q == NONE {
            return at;
        }
        let Some(w) = self.whole(q) else { return at };
        let (_, x, (r, o)) = self.path_places().nth(w as usize).unwrap();
        let m = match rk(r) {
            TMP => im[ri(r)],
            LOC => lm[ri(r)],
            _ => return at,
        };
        if m.0 == 0 {
            return at;
        }
        Place { node: m.0 - 1, off: m.1 + o, size: self.size_of(x.ty), ty: x.ty }
    }
    /// What the use `mode` of a place alone would capture, and which `Fn` trait it leaves (3 `Fn`, 2 `FnMut`, 1
    /// `FnOnce`).
    fn use_of(&self, mv: bool, nodes: &[Node], node: u32, off: u32, ty: Ty, mode: u8) -> (CallBy, Item) {
        // The innermost and outermost dereference outside any array.
        let (mut var, mut elem, mut inner, mut outer) = (node, NONE, NONE, NONE);
        loop {
            let x = nodes[var as usize];
            match x.step {
                Step::Elem => (elem, inner, outer) = (var, NONE, NONE),
                Step::Deref(..) => {
                    if inner == NONE {
                        inner = var;
                    }
                    outer = var;
                }
                _ => {}
            }
            if x.par == NONE {
                break;
            }
            var = x.par;
        }
        let Step::Var(var) = nodes[var as usize].step else {
            unreachable!()
        };
        let mode = if mode == MOVE_
            && match self.builtin(COPY, ty) {
                Answer::No => false,
                Answer::Maybe => !self.late_move(ty),
                _ => true,
            } {
            READ
        } else {
            mode
        };
        let kind = match mode {
            READ => CallBy::Fn,
            WRITE => CallBy::FnMut,
            _ => CallBy::FnOnce,
        };
        // The arguments of an `async` closure go into its future.
        let val = mv || mode == MOVE_ || self.coro.asy && var >= self.coro.base;
        // A slice is part of an array that is noted too, or all that a reference points to. That array may have no
        // size.
        let mut at = if ty != Ty::NONE && self.unsized_(ty) {
            Place { node, off, size: 0, ty: Ty::NONE }
        } else {
            Place { node, off, size: self.size_of(ty), ty }
        };
        // Arrays are captured whole, which a use of its own says.
        if elem != NONE {
            let x = nodes[elem as usize];
            at = Place { node: x.par, off: x.off, size: 0, ty: Ty::NONE };
        }
        if val {
            if outer != NONE {
                let Node { par, off, step: Step::Deref(Through { pointer: t, boxed: x, lent }) } =
                    nodes[outer as usize]
                else {
                    unreachable!()
                };
                at = if x != Ty::NONE {
                    Place { node: par, off, size: self.size_of(x), ty: x }
                } else {
                    Place {
                        node: par,
                        off,
                        size: self.g.pw as u64 * if self.is_fat(t) { 2 } else { 1 },
                        ty: if lent != Ty::NONE { lent } else { t },
                    }
                };
            }
        } else if inner != NONE {
            let n = inner;
            let Step::Deref(Through { pointer: t, .. }) = nodes[n as usize].step else {
                unreachable!()
            };
            let (k, inner) = self.der(t);
            if k == REF
                || self.is_fat(t)
                || self.may_fat(t)
                || at.node == n && at.off == 0 && at.size >= self.size_of(inner)
            {
                at = Place { node: n, off: 0, size: INF, ty: inner };
            }
        }
        (kind, Item { var, at, val, mode, reborrow: false, bx: Ty::NONE })
    }
    /// Does place `a` hold all of `b` (2), some of it or the reverse (1), or nothing (0)?
    fn holds(nodes: &[Node], a: Place, b: Place) -> u8 {
        let depth = |mut n: u32| {
            let mut d = 0;
            while nodes[n as usize].par != NONE {
                n = nodes[n as usize].par;
                d += 1;
            }
            d
        };
        let (mut x, mut y) = ((a.node, a.off, a.size, NONE), (b.node, b.off, b.size, NONE));
        let up = |p: &mut (u32, u32, u64, u32)| {
            let n = nodes[p.0 as usize];
            *p = (n.par, n.off, 0, p.0);
        };
        let (dx, dy) = (depth(x.0), depth(y.0));
        for _ in dy..dx {
            up(&mut x);
        }
        for _ in dx..dy {
            up(&mut y);
        }
        while x.0 != y.0 {
            up(&mut x);
            up(&mut y);
        }
        if dx != dy || x.3 == NONE {
            let (xe, ye) = (x.1 as u64 + x.2, y.1 as u64 + y.2);
            // Places nest: what starts within `a` ends there, though the end of `b` may be unknown (`INF`).
            let ye = if x.1 < y.1 && (y.1 as u64) < xe { ye.min(xe) } else { ye };
            if x.3 == NONE && x.1 <= y.1 && ye <= xe && (y.3 == NONE || (y.1 as u64) < xe) {
                return 2;
            }
            return ((y.1 as u64) < xe.max(x.1 as u64 + 1) && (x.1 as u64) < ye.max(y.1 as u64 + 1)) as u8;
        }
        // Different steps from one node.
        0
    }
    /// Adds what a use captures to the captures of its variable, which start at `i`: places that hold each other become
    /// one.
    fn merge_use(&self, l: &mut Vec<Item>, mut i: usize, mut u: Item, nodes: &[Node]) {
        while i < l.len() {
            let e = l[i];
            let (d, r) = (self.covers(nodes, e.at, u.at), self.covers(nodes, u.at, e.at));
            if d != 2 && r != 2 {
                i += 1;
                continue;
            }
            let mut at = if d == 2 { e.at } else { u.at };
            // Of a value and its only part, the value counts.
            if d == r
                && (at.ty == Ty::NONE
                    || u.at.ty != Ty::NONE
                        && (!u.at.ty.is_prim() && e.at.ty.is_prim()
                            || self.has_part(u.at.ty, e.at.ty) && (u.at.size == 0 || !self.has_part(e.at.ty, u.at.ty))))
            {
                at.ty = u.at.ty;
            }
            u = Item { at, val: e.val | u.val, mode: e.mode.max(u.mode), ..u };
            l.remove(i);
        }
        l.push(u);
    }
    /// `holds`, which places cannot tell of a part without a size and its neighbour, that share an address.
    fn covers(&self, nodes: &[Node], a: Place, b: Place) -> u8 {
        // Most parts of a variable lie apart, and each use is held against all of them.
        let ends_before = |a: Place, b: Place| a.size != 0 && b.size != 0 && a.off as u64 + a.size <= b.off as u64;
        if a.node == b.node && (ends_before(a, b) || ends_before(b, a)) {
            return 0;
        }
        let r = Self::holds(nodes, a, b);
        if r != 0
            && a.size.min(b.size) == 0
            && a.ty != Ty::NONE
            && b.ty != Ty::NONE
            && a.node == b.node
            && a.ty != b.ty
            && !self.has_part(a.ty, b.ty)
            && !(a.size == b.size && self.has_part(b.ty, a.ty))
        {
            return 0;
        }
        r
    }
    /// May a value of type `t` have a part of type `x`?
    #[cold]
    fn has_part(&self, t: Ty, x: Ty) -> bool {
        let t = self.norm(t, true);
        if t == x || !self.conc(t) {
            return true;
        }
        mods(t) == 0
            && !t.is_prim()
            && match self.g.tys[t] {
                Tk::Array(e, n) => {
                    matches!(self.lk(self.norm(x, true)), Lt::Array(f, m) if e == f && m.or_many() <= n.or_many())
                        || self.has_part(e, x)
                }
                _ => self.g.all_fields(t).iter().any(|f| self.has_part(f.2, x)),
            }
    }
    /// Variables of which two parts without a size, but with a `drop`, are moved from one address: no use tells which
    /// it means, so all of them is captured.
    #[inline(never)]
    fn twins(&self, b: &Body, im: &[Addr], lm: &[Addr]) -> Vec<u32> {
        let mut l: Vec<(u32, (u32, u32))> = vec![];
        let mut r = vec![];
        for i in &b.insts {
            if i.op != op::MOVEP || l.iter().any(|x| x.0 == i.a) || self.size_of(self.b.paths[i.a as usize].ty) != 0 {
                continue;
            }
            let (_, x, (p, o)) = self.path_places().nth(i.a as usize).unwrap();
            // An array is captured whole anyway.
            if x.par == NONE || matches!(self.lk(self.sh(self.b.paths[x.par as usize].ty)), Lt::Array(..)) {
                continue;
            }
            let m = match rk(p) {
                TMP => im[ri(p)],
                LOC => lm[ri(p)],
                _ => continue,
            };
            let at = (m.0, m.1.wrapping_add(o));
            let up = |mut q: u32, to: u32| {
                while q != NONE && q != to {
                    q = self.b.paths[q as usize].par;
                }
                q == to
            };
            if l.iter().any(|y| y.1 == at && !up(y.0, i.a) && !up(i.a, y.0)) {
                let mut q = i.a;
                while self.b.paths[q as usize].par != NONE {
                    q = self.b.paths[q as usize].par;
                }
                r.extend(self.d.roots.iter().find(|x| x.1 == q).map(|x| x.0));
            }
            l.push((i.a, at));
        }
        r
    }
    /// The `&mut T` at `off` in a value of type `t`, where `want` is `&T`.
    fn mutable_at(&self, t: Ty, off: u64, want: Ty) -> Option<Ty> {
        let t = self.sh(t);
        if t == want {
            return None;
        }
        if mods(t) != 0 {
            let (kind, to) = self.der(t);
            return (off == 0 && kind == MUTREF && self.sh(to) == self.sh(self.der(want).1)).then_some(t);
        }
        if !self.conc(t) || self.g.is_union(t) {
            return None;
        }
        self.g.all_fields(t).into_iter().find_map(|(_, i, field)| {
            let at = self.g.field_off(t, i);
            (at..at + self.size_of(field))
                .contains(&off)
                .then(|| self.mutable_at(field, off - at, want))?
        })
    }
    /// Stores capture `k` of a closure being built at `ds`, and returns its type.
    fn capture(&mut self, clo: Ty, ds: Dst, k: u32, it: &Item, nodes: &[Node], chain: &[(u32, Ty)]) -> (Ty, Ty) {
        let x = self.vars[it.var as usize];
        // For the lints this is no use of its own: the body has them all.
        let facts = self.lnt.take();
        let e = if self.fast == 0 { self.slow_var(it.var) } else { x };
        self.lnt = facts;
        let shift = |v: V, o: u32| match v {
            L(p, q) | M(p, q) => L(p, q + o),
            v => v,
        };
        let mut path = vec![it.at.node];
        loop {
            let par = nodes[*path.last().unwrap() as usize].par;
            if par == NONE {
                break;
            }
            path.push(par);
        }
        let mut v = e.v();
        if !chain.is_empty() {
            // Notes the path on the way, though a reference will not point to it but to the variable.
            let ((mut p, mut o), mut t) = (self.place(e), e.ty());
            for &(f, ft) in chain {
                (p, o) = if self.adt_of(self.sh(t)).is_some() {
                    let r = self.fplace(t, p, o, f);
                    (r.1, r.2)
                } else {
                    let L(p, o) = self.sub(p, o, t, f, ft).v() else {
                        unreachable!()
                    };
                    (p, o)
                };
                t = ft;
            }
            if it.val {
                v = L(p, o);
            }
        }
        if chain.is_empty() || !it.val {
            for n in path.iter().rev().skip(1) {
                let n = nodes[*n as usize];
                v = shift(v, n.off);
                let r = match n.step {
                    Step::Field(i, ty) => {
                        let (r, o) = self.place(E::new(e.ty(), v));
                        let q = self.addr(r, o);
                        self.e1(op::FIELD, ty, q, i)
                    }
                    Step::Deref(Through { pointer: ty, boxed: t, lent }) => {
                        let e = E::new(ty, v);
                        let e = if lent != Ty::NONE && self.incl {
                            self.lent_before(e.typed(lent), REF)
                        } else {
                            self.rv(e)
                        };
                        let (S(r) | F(r, _)) = e.v() else {
                            self.err("unsupported capture")
                        };
                        if t != Ty::NONE && self.incl {
                            self.note_box(r, t);
                        }
                        r
                    }
                    _ => unreachable!(),
                };
                v = L(r, 0);
            }
        }
        let field = |s: &mut Self| {
            let q = s.addr(ds.p, ds.off);
            s.e1(op::FIELD, clo, q, k)
        };
        let m = if it.mode == READ { REF } else { MUTREF };
        if !it.val {
            let S(r) = self.addr_of(E::new(e.ty(), v)) else {
                self.err("unsupported capture")
            };
            self.note(r, it.at.off, it.mode, it.at.ty, r);
            let f = field(self);
            self.store(t::USIZE, f, 0, r);
            let t = self.sh(if it.at.ty == Ty::NONE { e.ty() } else { it.at.ty });
            // Those of an `async` closure's future into the closure, for `lent_body`: `&!`, which nobody else has.
            let own = matches!(self.g.itself(clo), Some(Tk::Closure(c, _)) if self.g.clos[c].asy)
                && path.iter().all(|n| !matches!(nodes[*n as usize].step, Step::Deref(..)));
            return (if own { t::NEVER } else { t::UNIT }.with_pointer(m), self.ptr_to(t, m));
        }
        let mut ty = self.sh(if it.at.ty == Ty::NONE { e.ty() } else { it.at.ty });
        // A body that only reads through a `&mut` has it as a `&`. What moves in is the `&mut`: the closure is no
        // `Copy`, and it is `Send` if what that points to is.
        if !it.reborrow && mods(ty) != 0 && self.der(ty).0 == REF {
            let from = match nodes[it.at.node as usize].step {
                Step::Var(_) => e.ty(),
                Step::Field(i, t) if !t.is_local() => {
                    self.g.all_fields(t).iter().find(|x| x.1 == i).map_or(ty, |x| x.2)
                }
                _ => ty,
            };
            ty = self.mutable_at(from, it.at.off as u64, ty).unwrap_or(ty);
        }
        let v = if chain.is_empty() { shift(v, it.at.off) } else { v };
        let r = self.rv(E::new(ty, v));
        if self.incl && it.bx != Ty::NONE {
            self.note_copied(r.v(), it.bx);
        }
        if self.incl && mods(ty) != 0 && self.der(ty).0 <= MUTREF {
            if let S(q) | F(q, _) = r.v() {
                if it.bx != Ty::NONE {
                    self.note_box(q, it.bx);
                }
                if it.reborrow {
                    let i = self.der(ty).1;
                    self.note(q, 0, it.mode, i, q);
                } else if let L(p, o) = v {
                    self.note(p, o, MOVE_, ty, q);
                }
            }
        }
        let f = field(self);
        self.put(Dst { p: f, off: 0 }, r);
        if it.reborrow {
            let i = self.der(ty).1;
            let t = self.ptr_to(i, m);
            return (t, t);
        }
        (ty, ty)
    }

    // ------------------------------------------------------------ end of the enclosing fn
    /// Casts to an integer that waited for the final type.
    #[cold]
    pub(super) fn check_later(&mut self) {
        for (ty, tk, how) in std::mem::take(&mut self.later) {
            let t = self.norm(ty, true);
            let fl = how & 1 != 0;
            if self.is_var(t) {
                fail(tk, "type annotations needed");
            }
            if t == t::NEVER {
                continue;
            }
            if how >= 2 {
                if is_int(t) || fl && is_float(t) {
                    continue;
                }
                fail(tk, format!("type annotations needed for a cast to `{}`", self.tn(t)));
            }
            let en = mods(t) == 0 && !t.is_local() && self.adt_of(t).is_some() && self.cls(t) == Cls::Scalar;
            let thin = mods(t) != 0 && self.der(t).0 > MUTREF && self.cls(t) == Cls::Scalar;
            let ptr = thin || matches!(self.lk_any(t), Lt::FnPtr(_, _));
            let ok = is_int(t) || is_float(t) || !fl && (t == t::BOOL || t == t::CHAR || ptr || en);
            if !ok {
                fail(tk, format!("no such operation on type `{}`", self.tn(t)));
            }
        }
    }
    /// Types of one size, also in code that is never compiled. What is not known yet waits until it is.
    #[cold]
    pub(super) fn check_trans(&mut self) {
        let g = self.g;
        for (a, b, tk) in std::mem::take(&mut self.trans) {
            let (a, b) = (self.norm(a, true), self.norm(b, true));
            // An opaque type of this fn is what the body gives it.
            let own = |t: Ty| {
                if t.is_local() || mods(t) != 0 || self.hid.is_empty() {
                    t
                } else if let Some(Tk::Proj(it, _)) = g.itself(t) {
                    self.hid
                        .iter()
                        .find(|h| h.0 == it && h.2 == Ty::NONE)
                        .map(|h| self.norm(h.1, true))
                        .filter(|t| !t.is_local())
                        .unwrap_or(t)
                } else {
                    t
                }
            };
            let (a, b) = (own(a), own(b));
            if a == b || Ty::any_local([a, b]) {
                continue;
            }
            self.made_mutable(a, b, tk);
            if self.cmode {
                self.address_in_const(a, b, tk);
            }
            self.vain_transmute(a, b, tk);
            if !self.same_skel(a, b) {
                g.unlike(tk, a, b);
            }
        }
    }
    /// Notes a call of `simd_*` for `check_simds`. The cursor is behind it.
    #[cold]
    pub(super) fn note_simd(&mut self, fun: &Func, gv: u32) {
        let g = self.g;
        // rustc looks at them when it makes code, and for a constant it makes none.
        if self.cur.is_none() || !g.name(fun.name).starts_with("simd_") {
            return;
        }
        // Back to the parentheses, and in front of these to the name.
        let end = self.p - 1;
        let mut q = end - 1;
        while g.tok(q).kind() != k::LP || q + g.tok(q).payload() != end {
            q -= 1;
        }
        let name = (q.saturating_sub(64)..q)
            .rev()
            .find(|q| g.tok(*q) == tok(k::IDENT, fun.name))
            .unwrap_or(q);
        self.room
            .simds
            .push((fun.name, self.room.ltl[gv as usize..][..fun.np as usize].to_vec(), name));
    }
    #[cold]
    pub(super) fn check_simds(&mut self) {
        for (name, types, tk) in std::mem::take(&mut self.simds) {
            let types: Vec<Ty> = types.into_iter().map(|t| self.norm(t, true)).collect();
            // What depends on parameters is not known here.
            if !types.iter().all(|t| self.conc(*t) && !self.g.hasj(*t)) {
                continue;
            }
            if let Err(e) = crate::simdcheck::check(self.g, self.g.name(name), &types) {
                fail(tk, e);
            }
        }
    }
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
            if self.wide {
                g.wclos.lock().unwrap().insert((self.cur.unwrap(), n as u32), c.id);
                if !self.thunk {
                    g.note_wide(self.cur, n as u32, c.id);
                }
            }
            if c.id < g.base.clos {
                continue;
            }
            if !self.wide {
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
        if let Some(cur) = self.cur.filter(|f| !self.wide && g.fns[*f].np != 0 && !l.is_empty()) {
            let of = l.iter().enumerate().map(|(n, c)| ((cur, n as u32), c.id));
            g.first_clos.lock().unwrap().extend(of);
        }
        for c in &mut l {
            std::mem::swap(&mut self.b, &mut c.body);
            self.b.ltres = std::mem::take(&mut c.body.ltres);
            self.p = c.tok;
            self.unsolved();
            self.settle_calls();
            self.b.settle(g);
            if !self.b.arrs.is_empty() {
                crate::arrays::arrays(g, &mut self.b);
            }
            c.body.ltres = std::mem::take(&mut self.b.ltres);
            g.set_clo_kept(c.id, self.b.keep(g));
            std::mem::swap(&mut self.b, &mut c.body);
        }
        self.pool.extend(l.drain(..).map(|c| c.body));
        self.pclos = l;
    }
}
