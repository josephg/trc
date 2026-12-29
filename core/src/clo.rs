//! Closures and calls of values. A closure's body is compiled where it stands, into a `Body` of its own that shares the
//! inference table with the enclosing fn. What it captures, and how, is read off the finished IR; only then is the
//! closure value built. See docs/design/closures.md.
use super::{
    lifetimes::{slot, Slot, BOUND, STATIC},
    *,
};
use crate::lex::Token;
use crate::util::{Settled};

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

    // ------------------------------------------------------------ fn values
    #[cold]
    pub(super) fn check_unsized_values(&mut self) {
        for (ty, tk) in std::mem::take(&mut self.unsized_values) {
            let ty = self.norm(ty, true);
            if self.unsized_(ty) || self.may_open(ty) && !self.env_asks_size(ty) {
                self.no_size(ty, tk);
            }
        }
    }
    /// The body of one: its parameters are the fields.
    pub(super) fn ctor_body(&mut self, x: Def, ty: Ty, ptys: &[Ty], pls: &[V]) {
        let fields = if dk(x) == d::VARIANT {
            self.g.variants[VariantId::of(x)].fields
        } else {
            self.g.adts[AdtId::of(x)].fields
        };
        let (ds, r) = self.aggdst(ty, self.rdst);
        self.tag(x, ds, ty);
        for (i, &t) in ptys.iter().enumerate() {
            let (_, p, off) = self.fplace(ty, ds.p, ds.off, fields.nth(i as u32));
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
                && (Some(f.module) == self.g.intrm.peek() || f.intr == intr::TRANSMUTE)
            {
                self.err(format!("cannot make a fn pointer of the intrinsic `{}`", self.g.name(f.name)));
            }
            if self.g.feat(Feature::RustcAttrs) && self.g.forced.lock().unwrap().contains(&f.sig) {
                self.err("cannot coerce functions which must be inlined to function pointers");
            }
            if self.g.feat(Feature::Splat) && self.g.splat(f, false) != NONE {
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
        let (mut marks, mut n) = (vec![], 0);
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
                let l = self.known_at(p + 1).map_or(vec![], |x| x.l);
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
    pub(super) fn open_op(&mut self, o: Op, l: E, r: E) -> E {
        let cmp = o.is_comparison();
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
    pub(super) fn compares_late(&mut self, o: Op, l: Ty, r: Ty) -> bool {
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
                    .slice(x.variants, x.nvariants as usize)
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
        !self.pclos.is_empty()
            && !t.is_local()
            && mods(t) == 0
            && matches!(self.g.itself(t), Some(Tk::Closure(..)))
            && self.clo_of(t).once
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
                matches!(i.op(), op::CALL | op::CALLG) || i.op() == op::LOAD && self.is_raw(i.ty)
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
                        .find(|x| x.op() == op::SET && x.a == ri(q) as u32)
                        .map_or(q, |x| x.b)
                } else {
                    q
                };
                let m = self.der(t).0;
                if m <= MUTREF
                    && rk(q) == TMP
                    && self.b.insts[ri(q)].op() == op::LOAD
                    && mods(self.b.insts[ri(q)].ty) != 0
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
                    if !matches!(x.op(), op::PADD | op::FIELD | op::ELEM) && (x.op() != op::LOAD || mods(x.ty) == 0) {
                        return e;
                    }
                    let t = if x.op() == op::LOAD { self.box_at(i) } else { Ty::NONE };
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
                    let mut sets = self.b.insts.iter().filter(|x| x.op() == op::SET && x.a == ri(r) as u32);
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
            r = if x.op() == op::ELEM {
                self.e2(x.op(), x.ty, r, x.b)
            } else {
                self.e1(x.op(), x.ty, r, x.b)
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
            let loads = insts.filter(|(i, _)| i.op() == op::LOAD && mods(i.ty) != 0);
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
            self.verify(crate::verify::Step::Finished);
            c.body.ltres = std::mem::take(&mut self.b.ltres);
            g.set_clo_kept(c.id, self.b.keep(g));
            std::mem::swap(&mut self.b, &mut c.body);
        }
        self.pool.extend(l.drain(..).map(|c| c.body));
        self.pclos = l;
    }
}
