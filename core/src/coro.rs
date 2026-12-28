//! async. An async block is a closure that can stop: its body is compiled like that of one, into the fn `Future::poll`
//! of its type, whose fields are the captures, the state, and what lives across an `.await`. Which locals these are is
//! read off the finished IR, which is then written out anew. See docs/design/async.md.
use super::*;

/// States: not begun, 1: done, a panic went through it, and from here on at the `.await`s.
pub const PANICKED: u32 = 2;
const BEGUN: u32 = 3;
/// See `Fx::ready`.
pub(super) const DONE: u8 = 0;
const GIVE: u8 = 1;
const WAIT: u8 = 2;
const STOP: u8 = 3;
/// Calls `f` with each operand of instruction `x` that is a `Ref`, also those in `extra`.
fn operands(x: &mut Inst, extra: &mut [u32], f: &mut dyn FnMut(&mut Ref)) {
    match x.op {
        op::MUL..=op::GE
        | op::UMULH
        | op::ROR
        | op::CHKIDX..=op::CHKNE
        | op::ASTORE..=op::AMIN
        | op::ELEM
        | op::PICK
        | op::STORE => {
            f(&mut x.a);
            f(&mut x.b);
        }
        op::NEG
        | op::NOT
        | op::WNEG
        | op::CAST
        | op::LOAD
        | op::PADD
        | op::FIELD
        | op::UN
        | op::BITS
        | op::ALOAD
        | op::BRT
        | op::BRF
        | op::ISVAR
        | op::DISC
        | op::SETVAR
        | op::DROP
        | op::HIDE => f(&mut x.a),
        op::RET | op::RETG => {
            if x.a != NOREF {
                f(&mut x.a);
            }
            if x.b != NOREF {
                f(&mut x.b);
            }
        }
        op::SET => f(&mut x.b),
        op::COPY | op::FILL => {
            let e = &mut extra[x.a as usize..];
            f(&mut e[0]);
            f(&mut e[2]);
        }
        op::CALL | op::CALLG => {
            let e = &mut extra[x.b as usize..];
            let n = (e[0] & NARGS) as usize;
            if e[1] != NOREF {
                f(&mut e[1]);
            }
            for r in &mut e[2..2 + n] {
                f(r);
            }
        }
        op::ACAS => {
            f(&mut x.a);
            let e = &mut extra[x.b as usize..];
            f(&mut e[0]);
            f(&mut e[1]);
        }
        op::RET2
        | op::LABEL
        | op::JMP
        | op::SIZEOF
        | op::ACONST
        | op::ACADDR
        | op::FNADDR
        | op::THREAD
        | op::TRAP
        | op::NOP
        | op::FCONST
        | op::FENCE
        | op::DSET
        | op::YIELD
        | op::INITP
        | op::MOVEP
        | op::VARP => {}
        // A new one must be in a list here.
        o => unreachable!("operands of {}", OPS[o as usize]),
    }
}
/// The operand whose address, or one in the same value, `x` gives if it computes one.
fn moves_address(x: Inst) -> Option<Ref> {
    match x.op {
        op::FIELD | op::PADD | op::ELEM | op::CAST | op::BITS => Some(x.a),
        op::ADD | op::SUB | op::WADD | op::WSUB => Some(x.a),
        // The address of a constant, or of a copy of it.
        op::PICK => Some(x.b),
        _ => None,
    }
}
/// Only with `DERUST_STRICT`: no instruction of the finished body may name two fields of the frame that share their
/// room, as what only one state needs does with what only another one needs. The copy from one to the other would
/// write over what it still has to read. `only`: the state of each field, which begin at `n + 1`.
#[cold]
fn check_rooms(insts: &[Inst], extra: &mut [u32], env: Ref, clo: Ty, n: u32, only: &[u32]) {
    let mut into = vec![NONE; insts.len()];
    for i in 0..insts.len() {
        let mut x = insts[i];
        if x.op == op::FIELD && x.a == env && x.ty == clo && x.b > n {
            into[i] = x.b - n - 1;
            continue;
        }
        if let Some(r) = moves_address(x).filter(|r| rk(*r) == TMP) {
            into[i] = into[ri(r)];
        }
        let mut one = NONE;
        operands(&mut x, extra, &mut |r| {
            let f = if rk(*r) == TMP { into[ri(*r)] } else { NONE };
            if f == NONE || only[f as usize] == NONE {
                return;
            }
            if one != NONE && only[one as usize] != only[f as usize] {
                fail(
                    0,
                    format!(
                        "internal: fields {one} and {f} of a coroutine share their room, and `{}` names both",
                        OPS[insts[i].op as usize]
                    ),
                );
            }
            one = f;
        });
    }
}
/// The flags that a drop asks.
fn flags(left: Left, extra: &[u32]) -> Vec<u32> {
    match left {
        Left::All => vec![],
        Left::IfFlag(flag) => vec![flag],
        Left::Parts(at) => parts_left(extra, at)
            .into_iter()
            .map(|s| s.1)
            .filter(|s| *s < ST_LIVE)
            .collect(),
    }
}
/// What is left of path `q`, by `DROP` instruction `x` of the whole that it is a direct part of: the flags and the last
/// operand of its own `DROP`, or `NONE` for nothing.
fn part(b: &Body, x: Inst, extra: &mut Vec<u32>, q: u32) -> (u32, u32) {
    let Left::Parts(at) = x.left() else {
        return (x.x as u32, x.b);
    };
    let l = parts_left(extra, at);
    let within = |mut p: u32| {
        while p != NONE && p != q {
            p = b.paths[p as usize].par;
        }
        p == q
    };
    let m: Vec<(u32, u32)> = l.iter().copied().filter(|s| within(s.0)).collect();
    if m.len() > 1 {
        let o = extra.len() as u32;
        extra.push(m.len() as u32);
        for s in m {
            extra.extend([s.0, s.1]);
        }
        return (DF_OPEN as u32, o);
    }
    match m.first().unwrap_or(&l[0]).1 {
        ST_DEAD => (NONE, 0),
        ST_LIVE => (0, NONE),
        f => (DF_FLAG as u32, f),
    }
}
/// May a panic come out of it? As `Fx::may_unwind`.
fn panics(o: u8) -> bool {
    o <= op::SHR
        || o >= op::CHKIDX && o <= op::CHKNE
        || matches!(o, op::CALL | op::CALLG | op::DROP | op::NEG | op::TRAP)
}
type Bits = Vec<u64>;
fn has(b: &[u64], i: usize) -> bool {
    b[i / 64] >> (i % 64) & 1 != 0
}
fn put(b: &mut [u64], i: usize) {
    b[i / 64] |= 1 << (i % 64);
}
fn join(a: &mut [u64], b: &[u64]) {
    for (a, b) in a.iter_mut().zip(b) {
        *a |= b;
    }
}
/// The places that the nodes from one down name, as a set. From one node to another only those are counted that are not
/// below both.
struct Due {
    top: u32,
    count: Vec<u32>,
    set: Bits,
}
impl Due {
    fn new(n: usize, words: usize) -> Due {
        Due { top: NONE, count: vec![0; n], set: vec![0; words] }
    }
    fn go(&mut self, to: u32, nodes: &[Node], names: &[Vec<Ref>], place: impl Fn(Ref) -> Option<usize>) {
        let (mut a, mut z) = (self.top, to);
        self.top = to;
        while a != z {
            // A node is made after the one below it; `NONE` is the lowest.
            if a.wrapping_add(1) > z.wrapping_add(1) {
                for l in names[a as usize].iter().filter_map(|r| place(*r)) {
                    self.count[l] -= 1;
                    if self.count[l] == 0 {
                        cut(&mut self.set, l);
                    }
                }
                a = nodes[a as usize].up;
            } else {
                for l in names[z as usize].iter().filter_map(|r| place(*r)) {
                    self.count[l] += 1;
                    put(&mut self.set, l);
                }
                z = nodes[z as usize].up;
            }
        }
    }
}
/// New nodes for `l`, of which the first is done first, then `up`; the number of the first.
fn chain(nodes: &mut Vec<Node>, l: &[Node], mut up: u32) -> u32 {
    for x in l.iter().rev() {
        nodes.push(Node { up, ..*x });
        up = nodes.len() as u32 - 1;
    }
    up
}
fn cut(b: &mut [u64], i: usize) {
    b[i / 64] &= !(1 << (i % 64));
}
/// The numbers in `b`, in order.
fn each(b: &[u64]) -> impl Iterator<Item = usize> + '_ {
    b.iter().enumerate().flat_map(|(w, x)| {
        let mut x = *x;
        std::iter::from_fn(move || {
            (x != 0).then(|| {
                let i = x.trailing_zeros() as usize;
                x &= x - 1;
                w * 64 + i
            })
        })
    })
}
/// What is in one of many sets at least, in the order found; what is in more than one; and in which first.
struct Sum {
    list: Vec<usize>,
    one: Bits,
    two: Bits,
    first: Vec<u32>,
}
fn sum<'a>(n: usize, l: impl Iterator<Item = &'a Bits>) -> Sum {
    let mut s = Sum {
        list: vec![],
        one: vec![0; n.div_ceil(64)],
        two: vec![0; n.div_ceil(64)],
        first: vec![NONE; n],
    };
    for (k, b) in l.enumerate() {
        for (w, x) in b.iter().enumerate() {
            let new = x & !s.one[w];
            s.two[w] |= x & s.one[w];
            s.one[w] |= x;
            for i in each(&[new]) {
                s.first[w * 64 + i] = k as u32;
                s.list.push(w * 64 + i);
            }
        }
    }
    s
}

impl Fx<'_> {
    /// `async [move] { .. }`; the cursor is after `async`.
    #[cold]
    #[inline(never)]
    pub(super) fn async_block(&mut self, kind: CloKind, dst: Dst) -> E {
        let tk = self.p - 1;
        if kind != CloKind::Async {
            self.g.needs(tk, crate::mac::GENB);
        }
        let mv = self.eat(kw(s::MOVE));
        if self.kctx && !self.g.in_core(self.module) {
            fail(tk, "`async` blocks are not allowed in constant functions");
        }
        if self.t().kind() != k::LC {
            self.err("expected `{`");
        }
        let out = self.newvar(false);
        self.coroutine(
            Flow { kind, yt: out, rt: Ty::NONE },
            tk,
            mv,
            if kind == CloKind::Async { out } else { t::UNIT },
            dst,
            None,
            |_| (),
            |_, _| (),
        )
    }
    /// A block, to which `f` moves the cursor, as a future of `out`. What `pre` computes is computed again each time it
    /// goes on. `asy`: the body of an `async` closure, whose variables begin there. With `mv` it takes from the closure
    /// only what it uses up.
    pub(super) fn coroutine<T>(
        &mut self,
        Flow { kind, yt, rt }: Flow,
        tk: u32,
        mv: bool,
        out: Ty,
        dst: Dst,
        asy: Option<u32>,
        pre: impl FnOnce(&mut Self) -> T,
        f: impl FnOnce(&mut Self, T),
    ) -> E {
        if self.lang(G::flow_tr(kind)) == 0 {
            fail(
                tk,
                if kind == CloKind::Async {
                    "unsupported: async without the traits of core"
                } else {
                    "unsupported: coroutines without the core of Rust"
                },
            );
        }
        let pin = self.g.adts[self.lang_adt(La::PIN)].ty;
        let me = {
            let t = self.ptr_to(t::UNIT, MUTREF);
            if kind == CloKind::Gen {
                t
            } else {
                self.apply(tk, pin, &[t])
            }
        };
        let mut tys = vec![me];
        if kind != CloKind::Gen {
            tys.push(if !kind.is_coroutine() { self.context(tk) } else { rt });
        }
        let ret = self.flow_ret(kind, yt, out);
        let old = std::mem::replace(
            &mut self.coro,
            Coro {
                tk,
                out,
                cx: NOREF,
                env: 0,
                end: 0,
                held: vec![],
                ends: vec![],
                awaited: vec![],
                kept: vec![],
                own: vec![],
                asy: asy.is_some(),
                base: asy.unwrap_or(0),
                kind,
                yt,
                rt,
                room: ND,
                arg: None,
                none: 0,
                wide: false,
            },
        );
        self.is_coro = true;
        let e = self.closure_with(tk, mv, &tys, ret, dst, |s, vals| {
            // The first parameter, `Pin<&mut Self>`, says where the captures are.
            let (p, o) = if kind == CloKind::Gen {
                (NOREF, 0)
            } else {
                s.place(E::new(me, vals[0]))
            };
            let r = if kind == CloKind::Gen {
                let V::Var(l) = vals[0] else { unreachable!() };
                mk(LOC, l)
            } else {
                let (_, p, o) = s.fplace(me, p, o, s.g.adts[s.lang_adt(La::PIN)].fields);
                s.load(t::USIZE, p, o)
            };
            s.u(r);
            s.raw(op::SET, 0, t::UNIT, 0, r);
            s.use_local(0);
            // Who drops it gives no context; the others look at a bit of the state, see `states`.
            let c = if kind == CloKind::Async || kind == CloKind::AsyncGen {
                let Var(c) = vals[1] else { unreachable!() };
                c
            } else {
                let l = s.newlocal(t::USIZE, 0);
                let one = s.imm(1);
                s.raw(op::SET, 0, t::UNIT, l, one);
                s.use_local(l as usize);
                l
            };
            s.coro.arg = vals.get(1).copied();
            // The place for the result is one for `Poll`.
            (s.ret, s.rdst) = (out, ND);
            let x = pre(s);
            // The switch over the states goes here.
            (s.coro.cx, s.coro.env, s.block_start) = (mk(LOC, c), s.pos(), s.pos());
            if asy.is_some() && mv {
                s.lent_call(FBEGIN);
            }
            f(s, x);
            s.coro.end = s.p + s.t().payload();
            let ends = kind == CloKind::Gen || kind == CloKind::AsyncGen;
            if ends {
                s.coro.none = s.label();
                s.room.b.labels[s.room.coro.none as usize].refs = 1;
            }
            let simple = asy.is_none() && !kind.is_coroutine();
            let e = if simple {
                s.block(out, ND)
            } else {
                // With a return type its body is a block, and what follows that belongs to the closure.
                let past = s.past_closure((tk..).find(|q| matches!(s.g.tok(*q), k::OR | k::OROR)).unwrap());
                s.coro.end = if past != 0 { past } else { s.expr_end() };
                s.d.tail = s.due() as u32;
                s.term(NONE);
                if past != 0 {
                    s.block(out, ND)
                } else {
                    s.expr(out, ND)
                }
            };
            // As in `closure_with`: the target of the jump is not dead.
            let e = if let J(..) = e.v() { s.rv(e) } else { e };
            let past = s.p;
            // If it does not fit, that is an error of the tail.
            if simple {
                s.p = s.tail;
            }
            if !s.dead {
                if s.sh(e.ty()) == t::UNIT && !s.is_var(out) {
                    s.must(out, e.ty());
                }
                s.ret_(e);
            } else {
                s.coerce(e, out);
            }
            s.p = past;
            if ends {
                let l = s.coro.none;
                s.bind(l);
                let div = s.div;
                s.unowing(|s| s.ready(STOP, None));
                (s.dead, s.div) = (true, div);
            }
            Self::never()
        });
        self.coro = old;
        e
    }
    /// `&mut Context<'_>`.
    fn context(&mut self, tk: u32) -> Ty {
        let t = self.g.adts[self.lang_adt(La::CONTEXT)].ty;
        let t = self.apply(tk, t, &[]);
        self.ptr_to(t, MUTREF)
    }
    /// What a call that lets it go on returns.
    fn flow_ret(&mut self, kind: CloKind, yt: Ty, out: Ty) -> Ty {
        let (la, l) = match kind {
            CloKind::Async => (La::POLL, vec![out]),
            CloKind::Gen => (La::OPTION, vec![yt]),
            CloKind::AsyncGen => (La::POLL, vec![self.flow_ret(CloKind::Gen, yt, out)]),
            _ => (La::COSTATE, vec![yt, out]),
        };
        let t = self.g.adts[self.lang_adt(la)].ty;
        self.apply(self.p, t, &l)
    }
    /// Where `return e` or a `?` may make its value: where the body returns it, if nothing there waits to be dropped.
    /// In temporaries each of them had room of its own, 1.8 MB in a fn with a hundred `?` that returns a large struct.
    pub(super) fn return_dst(&mut self) -> Dst {
        let d = if self.coro.out == Ty::NONE {
            self.rdst
        } else if self.coro.kind == CloKind::Async {
            let whole = self.flow_ret(CloKind::Async, Ty::NONE, self.coro.out);
            let room = self.return_room(whole);
            let ready = self.g.adts[self.lang_adt(La::POLL)].variants;
            let (_, p, off) = self.fplace(whole, room.p, room.off, self.g.variants[ready as usize].fields);
            Dst { p, off }
        } else {
            ND
        };
        if self.dr && self.clash(d, 0) {
            ND
        } else {
            d
        }
    }
    /// The one place in the body of a coroutine for what its calls return, of type `ty`: where the caller wants it, if
    /// the type is known to go by address.
    fn return_room(&mut self, ty: Ty) -> Dst {
        if self.coro.room.p == NOREF {
            let ty = self.sh(ty);
            self.coro.room = if !ty.is_local() && self.cls(ty) == Cls::Agg && !self.regs(ty) {
                Dst { p: self.b.sret, off: 0 }
            } else {
                self.memlocal(ty)
            };
        }
        self.coro.room
    }
    /// May the operand of the `return` at `p` stop on the way? What a macro makes is not known here.
    #[cold]
    pub(super) fn may_wait(&self, mut p: u32) -> bool {
        let mut depth = 0;
        loop {
            match self.g.tok(p).kind() {
                k::LP | k::LB | k::LC => depth += 1,
                k::RP | k::RB | k::RC if depth == 0 => return false,
                k::RP | k::RB | k::RC => depth -= 1,
                k::SEMI | k::COMMA if depth == 0 => return false,
                k::EOF => return false,
                k::MACID => return true,
                k::KW if matches!(self.g.tok(p).payload(), s::AWAIT | s::YIELD) => return true,
                _ => {}
            }
            p += 1;
        }
    }
    /// Variant `k` of `la`, an enum of type `ty`, with `e` in it, at `dst`.
    fn made(&mut self, la: La, k: u32, ty: Ty, e: Option<E>, dst: Dst) -> E {
        let v0 = self.g.adts[self.lang_adt(la)].variants + k;
        let (d, v) = self.aggdst(ty, dst);
        if let Some(e) = e {
            let (_, p, o) = self.fplace(ty, d.p, d.off, self.g.variants[v0 as usize].fields);
            self.put(Dst { p, off: o }, e);
        }
        self.tag(mkdef(d::VARIANT, v0), d, ty);
        E::new(ty, v)
    }
    /// The body returns because it is done, with `e` as its value, because it gives (`GIVE`) `e`, or because it waits
    /// or is dropped.
    #[cold]
    #[inline(never)]
    pub(super) fn ready(&mut self, how: u8, e: Option<E>) {
        let (kind, yt, out) = (self.coro.kind, self.coro.yt, self.coro.out);
        let pt = self.flow_ret(kind, yt, out);
        let e = e.map(|e| self.coerce(e, if how == GIVE { yt } else { out }));
        // Not over what the end of the body has yet to drop.
        let room = self.return_room(pt);
        let dst = if self.dr && self.clash(room, 0) { ND } else { room };
        let r = match kind {
            CloKind::Async => self.made(La::POLL, (how != DONE) as u32, pt, e, dst),
            CloKind::Gen => self.made(La::OPTION, (how == GIVE) as u32, pt, e.filter(|_| how == GIVE), dst),
            CloKind::AsyncGen if how == WAIT => self.made(La::POLL, 1, pt, None, dst),
            CloKind::AsyncGen => {
                let t = self.flow_ret(CloKind::Gen, yt, out);
                let e = self.made(La::OPTION, (how == GIVE) as u32, t, e.filter(|_| how == GIVE), ND);
                self.made(La::POLL, 0, pt, Some(e), dst)
            }
            _ => self.made(La::COSTATE, (how != GIVE) as u32, pt, e, dst),
        };
        // In a local that is the room it is not where the caller wants it yet.
        let v = match r.v() {
            Done if rk(dst.p) == ADDR => M(dst.p, 0),
            v => v,
        };
        let ret = std::mem::replace(&mut self.ret, pt);
        self.clo_ret(E::new(pt, v));
        self.ret = ret;
    }
    /// `e.await`; the cursor is after it.
    #[cold]
    #[inline(never)]
    pub(super) fn suspend(&mut self, e: E) -> E {
        let tk = self.p - 1;
        if self.coro.out == Ty::NONE || !matches!(self.coro.kind, CloKind::Async | CloKind::AsyncGen) {
            fail(tk, "`await` is only allowed inside `async` functions and blocks");
        }
        // The arguments of the calls here are no operands of the expression around.
        let term = std::mem::take(&mut self.d.term);
        self.learn(e.ty());
        let of = if self.tl_on {
            self.tl.flush();
            (std::mem::replace(&mut self.tl.val, NONE), self.tl.val_tk)
        } else {
            (NONE, 0)
        };
        let base = self.args.len();
        self.push_val(e);
        let t = self.sh(e.ty());
        let f = self.call_tr(self.lang_tr(La::INTO_FUTURE), 0, &[t], base, ND, Ty::NONE);
        self.learn(f.ty());
        let ty = self.norm(f.ty(), false);
        // It stays where it is until it is done.
        let it = match f.v() {
            M(p, 0) => p,
            _ => {
                let d = self.memlocal(ty);
                self.put(d, f.typed(ty));
                d.p
            }
        };
        let (again, resume, done) = (self.label(), self.label(), self.label());
        let gone = self.dead;
        let m = self.due();
        if self.dr {
            self.owe(ty, it);
        }
        if !gone {
            // Without a context the future is dropped here.
            if self.dr {
                self.lref(resume);
                self.jmp(again);
                self.bind(resume);
                let (cx, z) = (self.coro.cx, self.imm(0));
                let c = self.e2(op::EQ, t::USIZE, cx, z);
                self.br(false, c, again);
                let div = self.div;
                self.ready(WAIT, None);
                self.div = div;
            } else {
                self.lref(again);
            }
            self.bind(again);
        }
        // `poll(Pin { pointer: &mut it }, cx)`
        let pin = self.g.adts[self.lang_adt(La::PIN)];
        let to = self.ptr_to(ty, MUTREF);
        let pt = self.apply(tk, pin.ty, &[to]);
        let (d, v) = self.aggdst(pt, ND);
        let (_, p, o) = self.fplace(pt, d.p, d.off, pin.fields);
        self.put(Dst { p, off: o }, E::new(to, S(it)));
        let base = self.args.len();
        self.push_val(E::new(pt, v));
        let (cx, ct) = (self.coro.cx, self.context(tk));
        self.push_arg(E::new(ct, S(cx)));
        self.ln = self.p - 1;
        let r = self.call_tr(self.lang_tr(La::FUTURE), 0, &[ty], base, ND, Ty::NONE);
        self.ln = 0;
        self.learn(r.ty());
        let r = r.typed(self.norm(r.ty(), false));
        let (p, o) = self.place(r);
        let a = self.g.adts[self.lang_adt(La::POLL)];
        let c = self.has(r.ty(), p, o, a.variants);
        self.br(true, c, done);
        let div = self.div;
        if !self.dead {
            let to = if self.dr { resume } else { again };
            self.in_scope(to, ty, p);
            self.raw(op::YIELD, 0, t::UNIT, to, 0);
            self.unowing(|s| s.ready(WAIT, None));
        }
        self.div = div;
        (self.dead, self.ghost) = (true, false);
        self.bind(done);
        self.dead = gone;
        let (vt, p, o) = self.fplace(r.ty(), p, o, self.g.variants[a.variants as usize].fields);
        self.learn(vt);
        if self.tl_on {
            self.tl.val = NONE;
            if of.0 != NONE {
                let n = self.tl.root(trail::El::Temp, vt);
                self.tl.put(trail::K::Item, 1, of.1, n, of.0);
                self.tl.made(n, of.1);
            }
        }
        let mut e = self.rv(E::new(vt, L(p, o)));
        if let L(p, o) = e.v() {
            e.set_v(M(p, o));
        }
        self.leave(m);
        self.out_of_scope(L(it, 0));
        self.awaited(it, ty);
        self.d.term = term;
        // As behind a call that does not return.
        if self.sh(vt) == t::NEVER {
            self.raw(op::TRAP, 0, t::UNIT, 0, 1);
            (self.dead, self.div) = (true, true);
            return Self::never();
        }
        e
    }
    /// `yield e`, or `e.yield`; the cursor is at `yield` or behind it.
    #[cold]
    #[inline(never)]
    pub(super) fn yield_(&mut self, e: Option<E>) -> E {
        let tk = if e.is_some() { self.p - 1 } else { self.p };
        if self.coro.out == Ty::NONE || self.coro.kind == CloKind::Async {
            fail(tk, "`yield` can only be used in `#[coroutine]` closures, or `gen` blocks");
        }
        let yt = self.coro.yt;
        let e = match e {
            Some(e) => e,
            None => {
                self.p += 1;
                let ns = std::mem::replace(&mut self.nostruct, false);
                let e = if self.at_end() { Self::unit() } else { self.expr(yt, ND) };
                self.nostruct = ns;
                e
            }
        };
        let term = std::mem::take(&mut self.d.term);
        let e = self.coerce(e, yt);
        let e = self.rv(e);
        if self.tl_on {
            self.tl.give_out(trail::YIELDS);
        }
        let (resume, again) = (self.label(), self.label());
        let div = self.div;
        if !self.dead {
            self.lref(resume);
            self.in_scope(resume, t::UNIT, NOREF);
            self.raw(op::YIELD, 0, t::UNIT, resume, 0);
            self.unowing(|s| s.ready(GIVE, Some(e)));
            self.bind(resume);
            if self.dr {
                let (cx, z) = (self.coro.cx, self.imm(0));
                let c = self.e2(op::EQ, t::USIZE, cx, z);
                self.br(false, c, again);
                self.ready(WAIT, None);
                self.bind(again);
            }
        }
        self.div = div;
        let r = if !self.coro.kind.is_coroutine() {
            Self::unit()
        } else {
            let rt = self.coro.rt;
            let v = self.arrived(rt);
            E::new(
                rt,
                match v {
                    Var(l) if self.cls(rt) == Cls::Fat => F(mk(LOC, l), mk(LOC, l + 1)),
                    Var(l) => S(mk(LOC, l)),
                    L(p, o) => M(p, o),
                    v => v,
                },
            )
        };
        self.d.term = term;
        r
    }
    /// What it was given now, of type `t`, where no later call changes it.
    pub(super) fn arrived(&mut self, t: Ty) -> V {
        let v = self.coro.arg.unwrap();
        let e = |v| E::new(t, v);
        match (v, self.cls(t)) {
            (Unit, _) | (_, Cls::Unit) => Unit,
            (Var(l), Cls::Fat) => {
                let n = self.newlocal(t::USIZE, 0);
                self.newlocal(t::USIZE, 0);
                self.set(n, mk(LOC, l));
                self.set(n + 1, mk(LOC, l + 1));
                Var(n)
            }
            (Var(l), _) => {
                let n = self.newlocal(t, 0);
                self.set(n, mk(LOC, l));
                Var(n)
            }
            (L(p, o), _) => {
                let d = self.memlocal(t);
                self.put(d, e(M(p, o)));
                L(d.p, 0)
            }
            _ => unreachable!(),
        }
    }
    /// Notes what is in scope at an `.await`, of a future of type `ty`.
    fn in_scope(&mut self, at: u32, ty: Ty, but: Ref) {
        let base = self.vbase;
        self.coro.held.push((at, ty, Unit));
        let mut l: Vec<(u32, u32)> = self
            .undo
            .iter()
            .filter(|u| u.0 as usize != self.g.nsym.peek())
            .flat_map(|u| [(u.1, u.0), (self.scope[u.0 as usize], u.0)])
            .filter(|i| i.0 > base)
            .collect();
        l.sort_unstable();
        l.dedup();
        for (i, s) in l {
            let e = self.vars[i as usize - 1];
            // The IR says nothing of what has no size.
            let none = e.v() == Unit || self.size_of(e.ty()) == 0;
            if none && (e.ty() == t::UNIT || !(self.p..self.coro.end).any(|q| self.g.tok(q) == k::IDENT | s << 6)) {
                continue;
            }
            self.coro.held.push((at, e.ty(), if none { Unit } else { e.v() }));
        }
        // What a poll gave has nothing in it here.
        self.room.coro.held.extend(
            self.room
                .d
                .owed()
                .filter(|(_, v)| !matches!(*v, L(p, _) | M(p, _) if p == but))
                .map(|(t, v)| (at, t, v)),
        );
    }
    /// The place `v` is no longer needed.
    pub(super) fn out_of_scope(&mut self, v: V) {
        let l = match v {
            L(p, 0) if rk(p) == ADDR => ri(p) as u32,
            Var(l) => l,
            _ => return,
        };
        let p = self.pos();
        self.coro.ends.push((l, p));
    }
    /// The future at `it` is done. Is it all that its local has, and has it no name? Then its room is free from here on,
    /// not just at the end of the statement. If a pattern has named it, that may be the value that a `match` is about,
    /// of which another arm, further down, still has a reference.
    fn awaited(&mut self, it: Ref, ty: Ty) {
        if rk(it) != ADDR {
            return;
        }
        let l = ri(it) as u32;
        let of = self.sh(self.b.locals[l as usize].ty);
        let is_named = |e: &E| matches!(e.v(), L(p, _) | M(p, _) | F(p, _) if rk(p) == ADDR && ri(p) as u32 == l);
        if of != self.sh(ty) || self.vars.iter().any(is_named) {
            return;
        }
        if let Err(at) = self.coro.awaited.binary_search(&l) {
            self.coro.awaited.insert(at, l);
        }
    }
    /// The statement whose first local is `from` is over, and it was no `let`: its temporaries are gone.
    #[cold]
    pub(super) fn temps_end(&mut self, from: usize) {
        let p = self.pos();
        for l in from..self.b.locals.len() {
            let is_over = self.coro.awaited.binary_search(&(l as u32)).is_ok();
            if self.b.locals[l].flags & MEM != 0 && !is_over {
                self.coro.ends.push((l as u32, p));
            }
        }
    }
    #[cold]
    pub(super) fn scope_ends(&mut self, mark: usize) {
        for i in mark..self.undo.len() {
            if self.undo[i].0 as usize == self.g.nsym.peek() {
                continue;
            }
            let v = self.scope[self.undo[i].0 as usize];
            for v in [v, self.undo[i].1] {
                if v > self.vbase && (i == mark || v != self.undo[i].1) {
                    let v = self.vars[v as usize - 1].v();
                    if !matches!(v, L(p, _) if self.coro.kept.contains(&(ri(p) as u32))) {
                        self.out_of_scope(v);
                    }
                }
            }
        }
    }
    /// The locals that a reference was made to.
    pub(super) fn lent(&self) -> Vec<u32> {
        let at = |mut r: Ref| {
            while rk(r) == TMP {
                let x = self.b.insts[ri(r)];
                if !matches!(x.op, op::FIELD | op::PADD | op::ELEM) {
                    break;
                }
                r = x.a;
            }
            (rk(r) == ADDR).then_some(ri(r) as u32)
        };
        self.notes.borrows().filter_map(at).collect()
    }
    /// Makes the body that was just read, in `self.b`, one that goes on where it stopped. `clo` captures `caps`.
    /// Returns the types of the fields behind the state, the only state that needs each (`Clo::at`)    /// and those of
    /// all that is there at some `.await`: what is used after it, and what is still in scope and was `lent`.
    pub(super) fn states(&mut self, lent: &[u32], clo: Ty, caps: &[Ty]) -> (Vec<Ty>, Vec<Ty>, Vec<u32>) {
        let n = caps.len() as u32;
        let mut b = std::mem::take(&mut self.b);
        // Of `let x;` the type may be known by now.
        for l in &mut b.locals {
            if l.ty != Ty::NONE && l.ty.is_local() {
                l.ty = self.sh(l.ty);
            }
        }
        let head = self.coro.env;
        let len = b.insts.len();
        let nl = b.locals.len();
        let words = nl.div_ceil(64);
        // ---- blocks: they begin at labels, and behind what jumps
        let mut at = vec![NONE; b.labels.len()];
        for (i, x) in b.insts.iter().enumerate() {
            if x.op == op::LABEL {
                at[x.a as usize] = i as u32;
            }
        }
        let label = |b: &Body, mut l: u32| {
            while b.labels[l as usize].alias != 0 {
                l = b.labels[l as usize].alias;
            }
            l
        };
        let ins = |op: u8, uses: u8, x: u16, ty: Ty, a: u32, b: u32| Inst { op, uses, x, ty, a, b };
        // These are there again each time.
        let mut own = vec![false; nl];
        own[0] = true;
        let flow = self.coro.kind;
        // What drops the others says it with the highest bit of the state.
        let bit = flow == CloKind::Gen || flow.is_coroutine();
        if bit {
            own[ri(self.coro.cx)] = true;
        }
        for p in &b.params {
            own[(p & 0x3fff_ffff) as usize] = true;
        }
        if b.sret != NOREF {
            own[ri(b.sret)] = true;
        }
        if self.coro.room.p != NOREF {
            own[ri(self.coro.room.p)] = true;
        }
        // Temporaries that cross blocks lie in locals too.
        let cross = |b: &Body, i: usize| b.insts[i].crossing_local(i, &b.bigcross).map(|l| l as usize);
        for i in 0..head as usize {
            if let Some(l) = cross(&b, i) {
                own[l] = true;
            }
        }
        // Flags are in memory for backends only.
        let inreg = |b: &Body, l: usize| b.locals[l].flags & MEM == 0 || b.locals[l].flags & DFLAG != 0;
        for l in &mut b.locals {
            if l.flags & DFLAG != 0 {
                l.ty = Ty::NONE;
            }
        }
        let reg = |b: &Body, r: Ref| {
            if rk(r) == LOC && !own[ri(r)] && inreg(b, ri(r)) {
                Some(ri(r))
            } else {
                None
            }
        };
        // Behind a jump nothing counts up to the next label.
        let mut gone = vec![false; len];
        let mut dead = false;
        for (i, x) in b.insts.iter().enumerate() {
            if x.op == op::LABEL {
                dead = false;
            }
            gone[i] = dead && x.op != op::NOP;
            dead |= matches!(x.op, op::JMP | op::RET | op::RETG | op::TRAP);
        }
        let yields: Vec<usize> = (0..len).filter(|i| b.insts[*i].op == op::YIELD && !gone[*i]).collect();
        let wide = bit && yields.len() > 120 || yields.len() > 250;
        self.coro.wide = wide;
        let sty = if wide { t::U16 } else { t::U8 };
        // ---- what a panic reads: per node the place and the flags, and per instruction the node that is due
        let mut extra = std::mem::take(&mut b.extra);
        let asks: Vec<Vec<Ref>> = b
            .nodes
            .iter()
            .map(|x| {
                let mut l = vec![x.p];
                if x.x & N_TO == 0 {
                    l.extend(flags(x.left(), &extra).into_iter().map(|f| mk(LOC, f)));
                }
                l
            })
            .collect();
        let mut ask = vec![NONE; if b.nodes.is_empty() { 0 } else { len }];
        let (mut nd, mut top) = (0, NONE);
        for (i, a) in ask.iter_mut().enumerate() {
            while b.due.get(nd).is_some_and(|d| d.0 as usize <= i) {
                top = b.due[nd].1;
                nd += 1;
            }
            if !gone[i] && panics(b.insts[i].op) {
                *a = top;
            }
        }
        // ---- what is live, backwards until nothing changes. `inn`: at each label.
        let mut inn: Vec<Bits> = vec![vec![]; b.labels.len()];
        let place = |b: &Body, r: Ref| {
            if rk(r) == TMP {
                cross(b, ri(r)).filter(|l| !own[*l])
            } else {
                reg(b, r)
            }
        };
        let mut due = Due::new(nl, words);
        for (l, a) in at.iter().enumerate() {
            if *a != NONE {
                inn[l] = vec![0; words];
            }
        }
        let mut more = !yields.is_empty();
        while more {
            more = false;
            let mut live: Bits = vec![0; words];
            for i in (0..len).rev() {
                if gone[i] {
                    continue;
                }
                let mut x = b.insts[i];
                match x.op {
                    op::JMP => {
                        live = inn[label(&b, x.a) as usize].clone();
                        continue;
                    }
                    op::RET | op::RETG | op::TRAP => live.fill(0),
                    op::BRT | op::BRF => {
                        let l = label(&b, x.b) as usize;
                        for (a, b) in live.iter_mut().zip(&inn[l]) {
                            *a |= b;
                        }
                    }
                    op::YIELD => {
                        let l = label(&b, x.a) as usize;
                        for (a, b) in live.iter_mut().zip(&inn[l]) {
                            *a |= b;
                        }
                    }
                    op::LABEL => {
                        let l = x.a as usize;
                        if inn[l] != live {
                            inn[l].clone_from(&live);
                            more = true;
                        }
                        continue;
                    }
                    op::SET => {
                        if let Some(l) = reg(&b, mk(LOC, x.a)) {
                            cut(&mut live, l);
                        }
                    }
                    op::DSET => {
                        let l = if x.b == 0 {
                            vec![x.a]
                        } else {
                            extra[x.a as usize..(x.a + x.b) as usize].to_vec()
                        };
                        for l in l {
                            cut(&mut live, l as usize);
                        }
                    }
                    _ => {}
                }
                if let Some(l) = cross(&b, i) {
                    cut(&mut live, l);
                }
                if x.op == op::DROP {
                    for l in flags(x.left(), &extra) {
                        put(&mut live, l as usize);
                    }
                }
                if ask.get(i).is_some_and(|a| *a != NONE) {
                    due.go(ask[i], &b.nodes, &asks, |r| place(&b, r));
                    join(&mut live, &due.set);
                }
                operands(&mut x, &mut extra, &mut |r| match rk(*r) {
                    TMP => {
                        if let Some(l) = cross(&b, ri(*r)) {
                            if !own[l] {
                                put(&mut live, l);
                            }
                        }
                    }
                    _ => {
                        if let Some(l) = reg(&b, *r) {
                            put(&mut live, l);
                        }
                    }
                });
            }
        }
        // ---- fields
        let mut tys = vec![];
        let mut field = vec![NONE; nl];
        // Of temporaries, the instruction has the type.
        let mut kept = vec![t::USIZE; nl];
        for i in 0..len {
            if let Some(l) = cross(&b, i) {
                let x = b.insts[i];
                kept[l] = match x.op {
                    op::MUL..=op::WSUB
                    | op::NEG
                    | op::NOT
                    | op::WNEG
                    | op::CAST
                    | op::FCONST
                    | op::UN
                    | op::ROR
                    | op::BITS
                    | op::LOAD
                    | op::ACONST
                    | op::CALL
                    | op::CALLG => x.ty,
                    op::EQ..=op::GE | op::ISVAR => t::BOOL,
                    op::DISC => t::I64,
                    _ => t::USIZE,
                };
            }
        }
        let regs = sum(nl, yields.iter().map(|y| &inn[label(&b, b.insts[*y].a) as usize]));
        // A pointer that may be fat by instance is in memory in the second reading of the body: its field has the same
        // place in both, and shares its room with no other.
        let open: Vec<bool> = b.locals.iter().map(|l| self.may_fat(l.ty)).collect();
        for &i in &regs.list {
            if open[i] {
                continue;
            }
            field[i] = n + 1 + tys.len() as u32;
            let t = b.locals[i].ty;
            tys.push(if b.locals[i].flags & DFLAG != 0 {
                t::BOOL
            } else if t == Ty::NONE {
                kept[i]
            } else {
                t
            });
        }
        // The local that a temporary points into. It is needed as long as such an address is: the copy in
        // `{ let v = a.await; .. }` reads through one that was taken before `v` begins.
        let mut into = vec![NONE; len];
        for (i, x) in b.insts.iter().enumerate() {
            if gone[i] {
                continue;
            }
            into[i] = match moves_address(*x) {
                Some(r) if rk(r) == ADDR => ri(r) as u32,
                Some(r) if rk(r) == TMP => into[ri(r)],
                _ => NONE,
            };
        }
        // In memory. Where a local is first mentioned, it is made. An address may be in a register, or in a reference.
        let mut first = vec![usize::MAX; nl];
        let mut away = vec![false; nl];
        for &l in lent {
            away[l as usize] = true;
        }
        for i in 0..len {
            if gone[i] {
                continue;
            }
            let mut x = b.insts[i];
            operands(&mut x, &mut extra, &mut |r| {
                if matches!(rk(*r), ADDR | LOC) {
                    let f = &mut first[ri(*r)];
                    *f = (*f).min(i);
                }
            });
            if x.op == op::SET {
                let f = &mut first[x.a as usize];
                *f = (*f).min(i);
            }
            let r = if matches!(x.op, op::SET | op::STORE) {
                x.b
            } else if cross(&b, i).is_some() {
                i as u32
            } else {
                continue;
            };
            let l = match rk(r) {
                ADDR => ri(r),
                TMP => into[ri(r)] as usize,
                _ => continue,
            };
            if l < nl {
                away[l] = true;
            }
        }
        // The two words of one value are one field.
        let two = {
            let t = self.mkslice(t::U8);
            self.ptr_to(t, REF)
        };
        let second = |b: &Body, i: usize| i > 0 && b.locals[i - 1].flags & (MEM | PAIR) == MEM | PAIR;
        for i in 1..nl {
            if second(&b, i) {
                first[i - 1] = first[i - 1].min(first[i]);
                first[i] = first[i - 1];
                away[i - 1] |= away[i];
            }
        }
        let into = |r: Ref| {
            let l = if rk(r) == TMP { into[ri(r)] as usize } else { nl };
            (l < nl).then(|| l - second(&b, l) as usize)
        };
        // Used later, before it is made anew?
        let whole = |b: &Body, r: Ref| matches!(rk(r), ADDR | LOC).then(|| ri(r) - second(b, ri(r)) as usize);
        let mut due = Due::new(nl, words);
        let mut used: Vec<Bits> = inn.iter().map(|x| vec![0; x.len()]).collect();
        let mut more = !yields.is_empty();
        while more {
            more = false;
            let mut live: Bits = vec![0; words];
            for i in (0..len).rev() {
                if gone[i] {
                    continue;
                }
                let mut x = b.insts[i];
                match x.op {
                    op::JMP => {
                        live = used[label(&b, x.a) as usize].clone();
                        continue;
                    }
                    op::RET | op::RETG | op::TRAP => live.fill(0),
                    op::BRT | op::BRF | op::YIELD => {
                        let l = label(&b, if x.op == op::YIELD { x.a } else { x.b }) as usize;
                        for (a, b) in live.iter_mut().zip(&used[l]) {
                            *a |= b;
                        }
                    }
                    op::LABEL => {
                        let l = x.a as usize;
                        if used[l] != live {
                            used[l].clone_from(&live);
                            more = true;
                        }
                        continue;
                    }
                    _ => {}
                }
                let made = x.op != op::DROP;
                if x.op == op::SET && first[x.a as usize] == i {
                    cut(&mut live, x.a as usize);
                }
                operands(&mut x, &mut extra, &mut |r| {
                    if matches!(rk(*r), ADDR | LOC) {
                        let l = ri(*r);
                        let l = l - second(&b, l) as usize;
                        if first[l] == i && made {
                            cut(&mut live, l);
                        } else {
                            put(&mut live, l);
                        }
                    } else if let Some(l) = into(*r) {
                        put(&mut live, l);
                    }
                });
                // A pointer that may be fat is written whole each time, as a register is in the first reading.
                let to = match x.op {
                    op::COPY if extra[x.a as usize + 1] == 0 => extra[x.a as usize],
                    op::CALL | op::CALLG => extra[x.b as usize + 1],
                    _ => NOREF,
                };
                if rk(to) == ADDR && open[ri(to)] {
                    let mut n = 0;
                    operands(&mut x, &mut extra, &mut |r| n += (*r == to) as u32);
                    if n == 1 {
                        cut(&mut live, ri(to));
                    }
                }
                if ask.get(i).is_some_and(|a| *a != NONE) {
                    due.go(ask[i], &b.nodes, &asks, |r| whole(&b, r));
                    join(&mut live, &due.set);
                }
            }
        }
        let held = std::mem::take(&mut self.coro.held);
        let mut there: Vec<Ty> = vec![];
        for &(at, ty, v) in &held {
            let at = label(&b, at) as usize;
            if inn[at].is_empty() {
                continue;
            }
            let l = match v {
                Unit => {
                    there.push(ty);
                    continue;
                }
                Var(l) => l as usize,
                L(p, _) | M(p, _) if matches!(rk(p), ADDR | LOC) => ri(p),
                _ => continue,
            };
            if !own[l]
                && if inreg(&b, l) {
                    has(&inn[at], l)
                } else {
                    has(&used[at], l) || away[l]
                }
            {
                there.push(ty);
            }
        }
        there.sort_unstable();
        there.dedup();
        let mems = sum(nl, yields.iter().map(|y| &used[label(&b, b.insts[*y].a) as usize]));
        // Where the scope of each ends. One that begins and ends between two `.await`s is in no field.
        let end: Vec<usize> = {
            let mut e = vec![len; nl];
            for &(l, p) in &self.coro.ends {
                let e = &mut e[l as usize];
                *e = if *e == len { p as usize } else { (*e).max(p as usize) };
            }
            e
        };
        let over = |l: usize| yields.partition_point(|y| *y < first[l]) == yields.partition_point(|y| *y < end[l]);
        if let Some(&last) = yields.last() {
            for i in 0..nl {
                if !inreg(&b, i)
                    && !own[i]
                    && !second(&b, i)
                    && (away[i] && first[i] < last && !over(i) || has(&mems.one, i))
                    || open[i] && inreg(&b, i) && has(&regs.one, i)
                {
                    field[i] = n + 1 + tys.len() as u32;
                    if b.locals[i].flags & PAIR != 0 {
                        field[i + 1] = field[i];
                    }
                    tys.push(if b.locals[i].flags & PAIR != 0 {
                        two
                    } else if b.locals[i].ty == Ty::NONE {
                        t::USIZE
                    } else {
                        b.locals[i].ty
                    });
                }
            }
        }
        // ---- states that need each field. What only one needs can share its room with what only others need, if they
        // are never there at once.
        let mut only = vec![NONE; tys.len()];
        let mut some: Vec<usize> = vec![];
        for i in 0..nl {
            if field[i] != NONE && !second(&b, i) && !open[i] {
                let l = if inreg(&b, i) { &regs } else { &mems };
                // What may be pointed to is also needed from where it is made to where it ends.
                let (from, to) = if !inreg(&b, i) && away[i] {
                    let at = |p: usize| yields.partition_point(|y| *y < p);
                    (at(first[i]), at(end[i]))
                } else {
                    (0, 0)
                };
                let k = match to.saturating_sub(from) {
                    0 => l.first[i],
                    1 if l.first[i] == NONE || l.first[i] == from as u32 => from as u32,
                    _ => NONE,
                };
                if k != NONE && !has(&l.two, i) {
                    only[(field[i] - n - 1) as usize] = k;
                    if !inreg(&b, i) {
                        some.push(i);
                    }
                }
            }
        }
        let w = some.len().div_ceil(64);
        let mut meet: Vec<Bits> = vec![vec![0; w]; some.len()];
        let which: Vec<usize> = {
            let mut l = vec![usize::MAX; nl];
            for (k, i) in some.iter().enumerate() {
                l[*i] = k;
                if *i + 1 < nl && second(&b, *i + 1) {
                    l[*i + 1] = k;
                }
            }
            l
        };
        if some.len() > 1 {
            // All sets here are of places in `some`.
            let used: Vec<Bits> = used
                .iter()
                .map(|l| {
                    let mut r = vec![0; w];
                    for i in each(l) {
                        if which[i] != usize::MAX {
                            put(&mut r, which[i]);
                        }
                    }
                    r
                })
                .collect();
            // What may be pointed to, from where it ends back to where it is made.
            let mut ends: Vec<(usize, usize)> = some
                .iter()
                .enumerate()
                .filter(|(_, l)| away[**l] && first[**l] <= end[**l])
                .map(|(k, l)| (end[*l], k))
                .collect();
            let mut makes: Vec<(usize, usize)> = ends.iter().map(|e| (first[some[e.1]], e.1)).collect();
            ends.sort_unstable();
            makes.sort_unstable();
            let mut lent: Bits = vec![0; w];
            let mut live: Bits = vec![0; w];
            let mut last: Bits = vec![0; w];
            let mut due = Due::new(some.len(), w);
            for i in (0..len).rev() {
                if gone[i] {
                    continue;
                }
                let mut x = b.insts[i];
                match x.op {
                    op::JMP => live = used[label(&b, x.a) as usize].clone(),
                    op::RET | op::RETG | op::TRAP => live.fill(0),
                    op::BRT | op::BRF | op::YIELD => {
                        let l = label(&b, if x.op == op::YIELD { x.a } else { x.b }) as usize;
                        for (a, b) in live.iter_mut().zip(&used[l]) {
                            *a |= b;
                        }
                    }
                    _ => {}
                }
                while let Some(e) = ends.pop_if(|e| e.0 > i) {
                    put(&mut lent, e.1);
                }
                while let Some(m) = makes.pop_if(|m| m.0 > i) {
                    cut(&mut lent, m.1);
                }
                let mut now: Bits = live.iter().zip(&lent).map(|(a, b)| a | b).collect();
                if x.op == op::SET && which[x.a as usize] != usize::MAX {
                    put(&mut now, which[x.a as usize]);
                }
                let made = x.op != op::DROP;
                operands(&mut x, &mut extra, &mut |r| {
                    if matches!(rk(*r), ADDR | LOC) {
                        let l = ri(*r);
                        let l = l - second(&b, l) as usize;
                        if which[l] == usize::MAX {
                            return;
                        }
                        put(&mut now, which[l]);
                        if first[l] == i && made {
                            cut(&mut live, which[l]);
                        } else {
                            put(&mut live, which[l]);
                        }
                    } else if let Some(k) = into(*r).map(|l| which[l]).filter(|k| *k != usize::MAX) {
                        put(&mut now, k);
                        put(&mut live, k);
                    }
                });
                if x.op == op::SET
                    && first[x.a as usize] == i
                    && which[x.a as usize] != usize::MAX
                    && !second(&b, x.a as usize)
                {
                    cut(&mut live, which[x.a as usize]);
                }
                if ask.get(i).is_some_and(|a| *a != NONE) {
                    due.go(ask[i], &b.nodes, &asks, |r| whole(&b, r).map(|l| which[l]).filter(|k| *k != usize::MAX));
                    join(&mut now, &due.set);
                    join(&mut live, &due.set);
                }
                if now != last {
                    for k in each(&now) {
                        for (a, b) in meet[k].iter_mut().zip(&now) {
                            *a |= b;
                        }
                    }
                    last = now;
                }
            }
        }
        let many = |k: usize| meet[k].iter().map(|x| x.count_ones()).sum::<u32>();
        for j in 0..some.len() {
            for k in 0..j {
                if has(&meet[j], k) {
                    let (x, y) = ((field[some[j]] - n - 1) as usize, (field[some[k]] - n - 1) as usize);
                    if only[x] != only[y] && only[x] != NONE && only[y] != NONE {
                        only[if many(j) > many(k) { x } else { y }] = NONE;
                    }
                }
            }
        }
        // ---- wasm cannot jump into a loop: per loop (position of its label), where each state goes from there; and
        // the first step of each state
        let mut via: Vec<(u32, u32, u32)> = vec![];
        let mut enter: Vec<u32> = yields.iter().map(|y| label(&b, b.insts[*y].a)).collect();
        if self.g.pw == 4 {
            let mut loops: Vec<(u32, u32)> = vec![];
            for (j, x) in b.insts.iter().enumerate() {
                if !gone[j] {
                    if let Some(l) = match x.op {
                        op::JMP => Some(x.a),
                        op::BRT | op::BRF => Some(x.b),
                        _ => None,
                    } {
                        let i = at[label(&b, l) as usize];
                        if i <= j as u32 {
                            loops.push((i, j as u32));
                        }
                    }
                }
            }
            for (k, e) in enter.iter_mut().enumerate() {
                let mut i = at[*e as usize];
                while let Some(h) = loops.iter().filter(|l| l.0 < i && i <= l.1).map(|l| l.0).max() {
                    via.push((h, k as u32 + BEGUN, *e));
                    (i, *e) = (h, b.insts[h as usize].a);
                }
            }
        }
        // ---- the new body
        b.lib |= crate::pre::CORO;
        const NEW: u32 = 1 << 31;
        let env = mk(LOC, 0);
        let old = std::mem::take(&mut b.insts);
        let mut out: Vec<Inst> = Vec::with_capacity(len + len / 4 + 16 * yields.len() + 16);
        let label_new = |b: &mut Body| {
            b.labels.push(Lab { refs: 1, alias: 0 });
            b.labels.len() as u32 - 1
        };
        let place = |out: &mut Vec<Inst>, f: u32| {
            out.push(ins(op::FIELD, 1, 0, clo, env, f));
            out.len() as u32 - 1
        };
        let pw = self.g.pw;
        let place_of = |out: &mut Vec<Inst>, b: &Body, l: usize, f: u32| {
            let p = place(out, f);
            if second(b, l) {
                out.push(ins(op::PADD, 1, 0, t::UNIT, p, pw));
            }
            out.len() as u32 - 1
        };
        // Where an instruction is now, and where what belongs to it begins.
        let (mut map, mut begin) = (vec![0u32; len + 1], vec![0u32; len + 1]);
        for i in 0..head as usize {
            map[i] = i as u32;
            begin[i] = i as u32;
            out.push(old[i]);
        }
        let f = place(&mut out, n);
        out.push(ins(op::LOAD, 0, 0, sty, f, 0));
        let mut st = out.len() as u32 - 1;
        // A panic changes one byte of it only.
        if wide {
            let f = place(&mut out, n);
            out.push(ins(op::STORE, 0, 0, sty, f, mk(IMM, PANICKED)));
        }
        if bit {
            let high = if wide { 1 << 15 } else { 1 << 7 };
            let c = ri(self.coro.cx);
            out[st as usize].uses = 2;
            out.push(ins(op::LT, 1, 0, sty, st, mk(IMM, high)));
            let i = out.len() as u32;
            out.push(ins(op::SET, 0, 0, t::UNIT, c as u32, i - 1));
            out.push(ins(op::AND, 0, 0, sty, st, mk(IMM, high - 1)));
            st = i + 1;
        }
        let sl = b.locals.len() as u32;
        b.locals.push(Local {
            ty: sty,
            start: st,
            end: st,
            weight: 2,
            call_s: 0,
            call_e: 0,
            last_mod: 0,
            loopid: 0,
            depth: 0,
            flags: 0,
            gap: [0; 2],
        });
        out[st as usize].uses = 1;
        out.push(ins(op::SET, 0, 0, t::UNIT, sl, st));
        let num = |v: u32| mk(IMM, v);
        let mut stubs = vec![];
        let start = label_new(&mut b);
        for k in std::iter::once(0).chain(yields.iter().enumerate().map(|(k, _)| k as u32 + BEGUN)) {
            let l = if k == 0 {
                start
            } else {
                let l = label_new(&mut b);
                stubs.push(l);
                l
            };
            out.push(ins(op::EQ, 1, 0, sty, mk(LOC, sl), num(k)).for_branch());
            let c = out.len() as u32 - 1;
            out.push(ins(op::BRT, 0, 0, t::UNIT, c, l));
        }
        if flow == CloKind::Gen || flow == CloKind::AsyncGen {
            out.push(ins(op::EQ, 1, 0, sty, mk(LOC, sl), num(1)).for_branch());
            let c = out.len() as u32 - 1;
            let l = label(&b, self.coro.none);
            out.push(ins(op::BRT, 0, 0, t::UNIT, c, l));
        }
        b.locals[sl as usize].end = out.len() as u32;
        for panicked in [true, false] {
            if panicked && !self.g.unwinds {
                continue;
            }
            let other = label_new(&mut b);
            if panicked {
                out.push(ins(op::EQ, 1, 0, sty, mk(LOC, sl), num(PANICKED)).for_branch());
                let c = out.len() as u32 - 1;
                out.push(ins(op::BRF, 0, 0, t::UNIT, c, other));
                b.locals[sl as usize].end = out.len() as u32;
            }
            if self.g.loud {
                let text = self.g.obj(Obj {
                    unset: vec![],
                    bytes: match (flow, panicked) {
                        (CloKind::Gen, true) => "`gen fn` should just keep returning `None` after panicking".into(),
                        (_, p) => format!(
                            "{} resumed after {}",
                            match flow {
                                CloKind::Async => "`async fn`",
                                CloKind::AsyncGen => "`async gen fn`",
                                _ => "coroutine",
                            },
                            if p { "panicking" } else { "completion" }
                        ),
                    }
                    .into_bytes(),
                    relocs: vec![],
                    align: 1,
                    cst: false,
                    own: None,
                    var: false,
                    val: false,
                });
                b.at.insert(
                    b.at.partition_point(|a| a.i < head || a.i & NEW != 0),
                    At {
                        i: out.len() as u32 | NEW,
                        tok: self.g.srcpos(self.coro.tk),
                        kind: crate::places::pn::TEXT,
                    },
                );
                out.push(ins(op::TRAP, 0, 0, t::UNIT, text, 0));
            } else {
                out.push(ins(op::TRAP, 0, 0, t::UNIT, 0, 0));
            }
            if panicked {
                out.push(ins(op::LABEL, 0, 0, t::UNIT, other, 0));
            } else {
                b.labels[other as usize].refs = 0;
            }
        }
        let first_state = out.len() as u32;
        for (k, &y) in yields.iter().enumerate() {
            out.push(ins(op::LABEL, 0, 0, t::UNIT, stubs[k], 0));
            let to = label(&b, old[y].a);
            for i in 0..nl {
                if has(&inn[to as usize], i) && inreg(&b, i) {
                    let p = place(&mut out, field[i]);
                    out.push(ins(op::LOAD, 1, 0, tys[(field[i] - n - 1) as usize], p, 0));
                    let v = out.len() as u32 - 1;
                    out.push(ins(op::SET, 0, 0, t::UNIT, i as u32, v));
                    let l = &mut b.locals[i];
                    (l.start, l.call_s) = (l.start.min(head), u32::MAX);
                }
            }
            b.labels[enter[k] as usize].refs += 1;
            out.push(ins(op::JMP, 0, 0, t::UNIT, enter[k], 0));
        }
        out.push(ins(op::LABEL, 0, 0, t::UNIT, start, 0));
        let mut k = BEGUN;
        // What it holds that is due from a new instruction on, which was made for that old one.
        let mut cuts: Vec<(u32, usize, Vec<Node>)> = vec![];
        // Of what `YIELD` begins, the result is `Pending`.
        let mut stops = false;
        for i in head as usize..len {
            let mut x = old[i];
            begin[i] = out.len() as u32;
            if gone[i] {
                map[i] = begin[i];
                continue;
            }
            match x.op {
                op::YIELD => {
                    let to = label(&b, x.a);
                    for i in 0..nl {
                        if has(&inn[to as usize], i) && inreg(&b, i) {
                            let p = place(&mut out, field[i]);
                            out.push(ins(op::STORE, 0, 0, tys[(field[i] - n - 1) as usize], p, mk(LOC, i as u32)));
                        }
                    }
                    let p = place(&mut out, n);
                    out.push(ins(op::STORE, 0, 0, sty, p, num(k)));
                    (k, stops) = (k + 1, true);
                    map[i] = out.len() as u32 - 1;
                    continue;
                }
                op::RET | op::RETG => {
                    if !stops {
                        let p = place(&mut out, n);
                        out.push(ins(op::STORE, 0, 0, sty, p, num(1)));
                    }
                    stops = false;
                }
                _ => {}
            }
            // What it holds goes one by one: as a whole it is dropped by this fn.
            if x.op == op::DROP && x.ty == clo && x.a == env {
                (b.ncalls, b.ndrops) = (b.ncalls - 1, b.ndrops - 1);
                map[i] = begin[i];
                let mut l = self.kept_parts(&b, caps, x, &mut extra);
                while !l.is_empty() {
                    let n = l.remove(0);
                    let p = place(&mut out, n.x >> 16);
                    if !b.nodes.is_empty() {
                        cuts.push((out.len() as u32, i, l.clone()));
                    }
                    out.push(ins(op::DROP, 0, n.x as u16 & 255, n.ty, p, n.b));
                    (b.ncalls, b.ndrops) = (b.ncalls + 1, b.ndrops + 1);
                    if l.is_empty() && !b.nodes.is_empty() {
                        cuts.push((out.len() as u32, i, vec![]));
                    }
                }
                continue;
            }
            // Of a call whose result has a type parameter's type, codegen wants the place to be a local.
            let mut after = None;
            if x.op == op::CALLG && extra[x.b as usize] & GRET != 0 && field[ri(extra[x.b as usize + 1])] != NONE {
                let l = ri(extra[x.b as usize + 1]);
                let t = b.locals.len() as u32;
                b.locals.push(Local { start: out.len() as u32, ..b.locals[l] });
                extra[x.b as usize + 1] = mk(ADDR, t);
                after = Some((field[l], t, b.locals[l].ty));
            }
            operands(&mut x, &mut extra, &mut |r| match rk(*r) {
                TMP => *r = map[ri(*r)],
                ADDR | LOC if ri(*r) < nl && field[ri(*r)] != NONE && !inreg(&b, ri(*r)) => {
                    let addr = rk(*r) == ADDR;
                    let l = ri(*r);
                    let mut p = place_of(&mut out, &b, l, field[l]);
                    if !addr {
                        out.push(ins(op::LOAD, 1, 0, b.locals[l].ty, p, 0));
                        p = out.len() as u32 - 1;
                    }
                    *r = p;
                }
                _ => {}
            });
            // A scalar in memory is set through its address.
            if x.op == op::SET && field[x.a as usize] != NONE && !inreg(&b, x.a as usize) {
                let p = place_of(&mut out, &b, x.a as usize, field[x.a as usize]);
                x = ins(op::STORE, 0, 0, b.locals[x.a as usize].ty, p, x.b);
            }
            map[i] = out.len() as u32;
            out.push(x);
            if x.op == op::LABEL && via.iter().any(|v| v.0 == i as u32) {
                let go = label_new(&mut b);
                let test = |out: &mut Vec<Inst>, b: &mut Body, op: u8, k: u32, l: u32| {
                    b.labels[l as usize].refs += 1;
                    out.push(ins(op::EQ, 1, 0, sty, mk(LOC, sl), num(k)).for_branch());
                    let c = out.len() as u32 - 1;
                    out.push(ins(op, 0, 0, t::UNIT, c, l));
                };
                b.labels[go as usize].refs = 0;
                test(&mut out, &mut b, op::BRT, 0, go);
                for &(_, k, l) in via.iter().filter(|v| v.0 == i as u32) {
                    // The last step.
                    if l == label(&b, old[yields[(k - BEGUN) as usize]].a) {
                        let no = label_new(&mut b);
                        b.labels[no as usize].refs = 0;
                        test(&mut out, &mut b, op::BRF, k, no);
                        out.push(ins(op::SET, 0, 0, t::UNIT, sl, num(0)));
                        b.labels[l as usize].refs += 1;
                        out.push(ins(op::JMP, 0, 0, t::UNIT, l, 0));
                        out.push(ins(op::LABEL, 0, 0, t::UNIT, no, 0));
                    } else {
                        test(&mut out, &mut b, op::BRT, k, l);
                    }
                }
                out.push(ins(op::LABEL, 0, 0, t::UNIT, go, 0));
            }
            if let Some((f, t, ty)) = after {
                let p = place(&mut out, f);
                let e = extra.len() as u32;
                extra.extend([p, 0, mk(ADDR, t), 0]);
                out.push(ins(op::COPY, 0, 0, ty, e, 0));
            }
        }
        (map[len], begin[len]) = (out.len() as u32, out.len() as u32);
        if self.g.watched {
            check_rooms(&out, &mut extra, env, clo, n, &only);
        }
        if !via.is_empty() {
            b.locals[sl as usize].end = out.len() as u32;
        }
        // ---- positions
        let to = |p: u32| if p as usize <= len { begin[p as usize] } else { p };
        for (i, l) in b.locals.iter_mut().enumerate().take(nl) {
            if i == 0 {
                (l.start, l.end, l.call_s, l.call_e, l.weight, l.loopid) =
                    (0, out.len() as u32, u32::MAX, b.ncalls, u32::MAX >> 4, 0);
                continue;
            }
            (l.start, l.last_mod) = (to(l.start), to(l.last_mod));
            if l.end != 0 && l.end != u32::MAX {
                l.end = to(l.end);
            }
        }
        if bit {
            let l = &mut b.locals[ri(self.coro.cx)];
            (l.end, l.last_mod) = (out.len() as u32, l.last_mod.max(first_state));
        }
        for l in b.loops.iter_mut().skip(1) {
            (l.start, l.end) = (to(l.start), to(l.end));
        }
        if self.g.unwinds {
            // What is due: the same in other places, what it holds one by one, and last of all the state.
            let (old_due, mut due) = (std::mem::take(&mut b.due), vec![]);
            let end = b.nodes.len() as u32;
            b.nodes
                .push(Node { ty: clo, p: env, off: 0, x: N_STATE | N_ENV | n << 16, b: NONE, up: NONE });
            for i in 0..end as usize {
                let mut x = b.nodes[i];
                if x.up == NONE {
                    x.up = end;
                }
                if x.ty == clo && x.p == env {
                    let mut l = self.kept_parts(&b, caps, ins(op::DROP, 0, x.x as u16, clo, env, x.b), &mut extra);
                    let up = x.up;
                    // The first of them goes here, in place of the whole.
                    x = if l.is_empty() {
                        Node { ty: t::UNIT, p: env, off: 0, x: 0, b: NONE, up }
                    } else {
                        let f = l.remove(0);
                        Node { up: chain(&mut b.nodes, &l, up), ..f }
                    };
                } else {
                    let l = ri(x.p);
                    match rk(x.p) {
                        TMP => x.p = map[l],
                        ADDR | LOC if l < nl && field[l] != NONE && !inreg(&b, l) => {
                            x.x |= N_ENV | field[l] << 16;
                            if rk(x.p) == LOC {
                                x.x |= N_VIA;
                                if second(&b, l) {
                                    fail(0, "internal: a panic does not find what to drop");
                                }
                            } else if second(&b, l) {
                                x.off += pw;
                            }
                            x.p = env;
                        }
                        _ => {}
                    }
                }
                b.nodes[i] = x;
            }
            let top = |x: u32| if x == NONE { end } else { x };
            due.push((first_state, end));
            let mut c = cuts.into_iter().peekable();
            for &(i, x) in &old_due {
                while let Some((at, i, l)) = c.next_if(|c| c.1 < i as usize) {
                    let up = top(old_due[..old_due.partition_point(|d| d.0 as usize <= i)]
                        .last()
                        .map_or(NONE, |d| d.1));
                    due.push((at, chain(&mut b.nodes, &l, up)));
                }
                if !gone[i as usize] {
                    due.push((map[i as usize], top(x)));
                }
            }
            for (at, i, l) in c {
                let up = top(old_due[..old_due.partition_point(|d| d.0 as usize <= i)]
                    .last()
                    .map_or(NONE, |d| d.1));
                due.push((at, chain(&mut b.nodes, &l, up)));
            }
            b.due = due;
        }
        b.at.retain_mut(|a| {
            let i = a.i as usize;
            if a.i & NEW != 0 {
                a.i &= !NEW;
                return true;
            }
            a.i = map[i];
            !gone[i]
        });
        for l in &mut b.notes.lines {
            l.i = begin[l.i as usize];
        }
        for c in &mut b.bigcross {
            c.0 = map[c.0 as usize];
        }
        for h in &mut b.hops {
            *h = (to(h.0), to(h.1));
        }
        for x in &mut b.shared {
            if rk(x.1) == TMP {
                x.1 = map[ri(x.1)];
            }
        }
        b.unsorted = true;
        for x in &mut b.arrs {
            (x.a, x.b) = (begin[x.a as usize], begin[x.b as usize]);
            if rk(x.to) == TMP {
                x.to = map[ri(x.to)];
            }
        }
        (b.insts, b.extra, b.stops) = (out, extra, true);
        self.b = b;
        (tys, there, only)
    }
    /// What is left of what this body holds, as `DROP` instruction `x` of the whole says, in the order it is dropped
    /// in.
    fn kept_parts(&self, b: &Body, caps: &[Ty], x: Inst, extra: &mut Vec<u32>) -> Vec<Node> {
        let mut l = vec![];
        for (k, &t) in caps.iter().enumerate() {
            let q = b.paths.iter().position(|p| p.par == 0 && p.fld == k as u32);
            if t == Ty::NONE {
                continue;
            }
            let t = q.map_or(t, |q| b.paths[q].ty);
            if !self.nd(t) {
                continue;
            }
            let (how, arg) = match q {
                Some(q) => part(b, x, extra, q as u32),
                None => (0, NONE),
            };
            if how != NONE {
                l.push(Node {
                    ty: t,
                    p: mk(LOC, 0),
                    off: 0,
                    x: how | N_ENV | (k as u32) << 16,
                    b: arg,
                    up: NONE,
                });
            }
        }
        l
    }
    /// The body of `FCORO`: what drops the future of type `t` at an address.
    #[cold]
    pub fn drop_coro(&mut self, t: Ty) {
        self.retry(|s| s.drop_coro_(t))
    }
    fn drop_coro_(&mut self, t: Ty) {
        let g = self.g;
        self.reset();
        self.fast = crate::load::X0;
        (self.inbody, self.uns, self.gener, self.openp, self.p) = (true, true, false, 0, 0);
        (self.ret, self.b.ret, self.b.cabi) = (t::UNIT, t::UNIT, false);
        let l = self.newlocal(t::USIZE, 0);
        self.b.params.push(l);
        let p = mk(LOC, l);
        let (c, args) = g.coro(t).unwrap();
        let c = g.clos[c].clone();
        let n = c.st.peek();
        let sty = g.list(c.caps.peek())[n as usize];
        let f = self.e1(op::FIELD, t, p, n);
        let st = self.load(sty, f, 0);
        let r = self.newlocal(sty, 0);
        self.set(r, st);
        let (begun, end) = (self.label(), self.label());
        let z = self.imm(0);
        let e = self.e2(op::EQ, sty, mk(LOC, r), z);
        self.br(false, e, begun);
        // If the drop of one panics, the others go too.
        let m = self.due();
        let l: Vec<(Ty, Ref)> = g
            .drop_fields(t)
            .into_iter()
            .filter(|f| f.1 < n)
            .map(|(_, i, ty)| (ty, self.e1(op::FIELD, t, p, i)))
            .collect();
        for &(ty, f) in l.iter().rev() {
            self.owe(ty, f);
        }
        self.leave(m);
        self.lent_end(t, p);
        self.jmp(end);
        self.bind(begun);
        // The way of a panic drops what the body holds, but not the closure that called it.
        if g.unwinds && g.room(t).is_some() {
            let other = self.label();
            let x = self.imm(PANICKED as i64);
            let c = self.e2(op::EQ, t::U8, mk(LOC, r), x);
            self.br(false, c, other);
            self.lent_end(t, p);
            self.jmp(end);
            self.bind(other);
        }
        let last = self.imm(PANICKED as i64);
        let e = self.e2(op::LE, sty, mk(LOC, r), last);
        self.br(true, e, end);
        if c.kind.peek() == CloKind::Gen || c.kind.peek().is_coroutine() {
            let high = self.imm(if sty == t::U16 { 1 << 15 } else { 1 << 7 });
            let v = self.e2(op::OR, sty, mk(LOC, r), high);
            let f = self.e1(op::FIELD, t, p, n);
            self.store(sty, f, 0, v);
        }
        let pin = g.adts[self.lang_adt(La::PIN)];
        let to = self.ptr_to(t, MUTREF);
        if c.kind.peek() == CloKind::Gen {
            let base = self.args.len();
            self.push_val(E::new(to, S(p)));
            self.call_tr(self.lang_tr(La::ITERATOR), 0, &[t], base, ND, Ty::NONE);
            self.bind(end);
            self.ret_(E::new(t::UNIT, Unit));
            return self.finish();
        }
        let pt = self.apply(0, pin.ty, &[to]);
        let (d, v) = self.aggdst(pt, ND);
        let (_, q, o) = self.fplace(pt, d.p, d.off, pin.fields);
        self.put(Dst { p: q, off: o }, E::new(to, S(p)));
        let base = self.args.len();
        self.push_val(E::new(pt, v));
        if c.kind.peek().is_coroutine() {
            // It does not look at what it is given.
            let r = g.subst(g.pair(c.params.peek()).1, g.tuple_of(args));
            let d = self.memlocal(r);
            let e = match self.cls(r) {
                Cls::Unit => E::new(r, Unit),
                Cls::Agg => E::new(r, M(d.p, 0)),
                _ => self.rv(E::new(r, L(d.p, 0))),
            };
            self.push_val(e);
            self.call_tr(self.lang_tr(La::COROUTINE), 0, &[t, r], base, ND, Ty::NONE);
        } else {
            let (z, ct) = (self.imm(0), self.context(0));
            self.push_arg(E::new(ct, S(z)));
            // If that panics, the state says so and the closure is still there: once more from the start.
            let m = self.due();
            if g.unwinds && g.room(t).is_some() {
                self.owe(t, p);
            }
            self.call_tr(self.lang_tr(G::flow_tr(c.kind.peek())), 0, &[t], base, ND, Ty::NONE);
            self.forget(m);
        }
        self.bind(end);
        self.ret_(E::new(t::UNIT, Unit));
        self.finish();
    }

    /// Is this the body of a coroutine, and no closure in it?
    pub fn in_coroutine(&self) -> bool {
        self.coro.out != Ty::NONE
    }
    // ------------------------------------------------------------ async closures `async move |x| b` is `move |x| async
    // { b }` with `x` moved into the block. If the block uses up what the closure holds, that is moved into it too, and
    // the closure is `FnOnce`. Else the future has references to the closure, which must stay where it is. But a call
    // by value gives the closure away: `FONCE` moves it into the future, where there is room for it, and when that
    // begins, and does not move any more, its references are set right.
    /// Does an `async` closure begin at `q`?
    #[cold]
    pub(super) fn async_clo(&self, q: u32) -> bool {
        self.g.tok(q) == kw(s::ASYNC)
            && matches!(self.g.tok(q + 1 + (self.g.tok(q + 1) == kw(s::MOVE)) as u32), k::OR | k::OROR)
    }
    /// Behind the last expression in a list or statement, which begins at the cursor.
    fn expr_end(&self) -> u32 {
        let mut q = self.p;
        loop {
            let t = self.g.tok(q);
            match t.kind() {
                k::COMMA | k::SEMI | k::RP | k::RB | k::RC | k::EOF => return q,
                k::LP | k::LB | k::LC | k::NTO => q += t.payload() + 1,
                _ => q += 1,
            }
        }
    }
    /// Calls `f` for the future that this body is.
    #[cold]
    pub(super) fn lent_call(&mut self, f: FnId) {
        self.room.coro.own.push(self.room.b.gargs.len() as u32);
        self.meta_call(f, t::UNIT, &[mk(LOC, 0)], t::UNIT);
    }
    /// Room for the closure in the future of type `t` at `p`: the address of where the closure was, the type of the
    /// closure, and the closure's address.
    fn lent_room(&mut self, t: Ty, p: Ref) -> Option<(Ref, Ty, Ref)> {
        let (c, o) = self.g.room(t)?;
        let n = self.g.clos[self.g.coro(t).unwrap().0].caps.peek().len();
        let r = self.e1(op::FIELD, t, p, n);
        Some((r, c, self.e1(op::PADD, t::USIZE, r, o)))
    }
    /// The closure of type `c` at `me` was called by value, and its future of type `t` is at `to`.
    #[cold]
    pub(super) fn keep(&mut self, me: Ref, c: Ty, to: Dst, t: Ty) {
        if self.dead {
            return;
        }
        let q = self.addr(to.p, to.off);
        let (r, _, to) = self.lent_room(t, q).unwrap();
        self.store(t::USIZE, r, 0, me);
        self.copy(c, to, 0, me, 0);
    }
    /// Drops the closure in the future of type `t` at `p`, if there is one.
    fn lent_end(&mut self, t: Ty, p: Ref) {
        let Some((r, c, q)) = self.lent_room(t, p) else { return };
        let no = self.label();
        let (b, z) = (self.load(t::USIZE, r, 0), self.imm(0));
        let x = self.e2(op::NE, t::USIZE, b, z);
        self.br(false, x, no);
        // First, as this may panic, and then the future is dropped.
        let z = self.imm(0);
        self.store(t::USIZE, r, 0, z);
        self.drop_now(c, q);
        self.bind(no);
    }
    /// The body of `FBEGIN` and `FEND` for a future of type `t`.
    #[cold]
    pub fn lent_shim(&mut self, f: FnId, t: Ty) {
        self.retry(|s| s.lent_body(f, t))
    }
    fn lent_body(&mut self, f: FnId, t: Ty) {
        let g = self.g;
        self.reset();
        self.fast = crate::load::X0;
        (self.inbody, self.uns, self.gener, self.openp, self.p) = (true, true, false, 0, 0);
        (self.ret, self.b.ret, self.b.cabi) = (t::UNIT, t::UNIT, false);
        let l = self.newlocal(t::USIZE, 0);
        self.b.params.push(l);
        let p = mk(LOC, l);
        if f == FEND {
            self.lent_end(t, p);
        } else if let Some((r, _, to)) = self.lent_room(t, p) {
            let (c, a) = g.coro(t).unwrap();
            let c = &g.clos[c];
            let no = self.label();
            let (b, z) = (self.load(t::USIZE, r, 0), self.imm(0));
            let x = self.e2(op::NE, t::USIZE, b, z);
            self.br(false, x, no);
            // All its references into where the closure was. That to a part is to where the variable would begin, so it
            // may lie outside.
            for i in 0..c.st.peek() {
                let y = g.subst(g.list(c.caps.peek())[i as usize], g.tuple_of(a));
                if y.base() != t::NEVER || mods(y) == 0 {
                    continue;
                }
                let f = self.e1(op::FIELD, t, p, i);
                let (v, b) = (self.load(t::USIZE, f, 0), self.load(t::USIZE, r, 0));
                let d = self.e2(op::WSUB, t::USIZE, v, b);
                let v = self.e2(op::WADD, t::USIZE, to, d);
                self.store(t::USIZE, f, 0, v);
            }
            self.bind(no);
        }
        self.ret_(E::new(t::UNIT, Unit));
        self.finish();
    }
}
