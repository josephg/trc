//! Lifetimes of the constants of impls and traits, where one is used: `A::<'a>::C`, `<T as Foo<'a>>::C`. Such a
//! constant is read as a fn is that takes nothing but `Self` and returns the constant.
use super::{graph::Maker, lifetimes::*, regions::*, trail::K, *};
use crate::lex::Token;
use std::rc::Rc;

/// Constant `c` is named by the text from `from` to `to`. `args`: a tuple of what stands for its parameters. `node`:
/// the value; `at`: the place that a pattern compares it with.
#[derive(Clone, Copy)]
pub struct Named {
    pub c: u32,
    pub from: u32,
    pub to: u32,
    pub args: Ty,
    pub node: u32,
    pub at: u32,
}
/// `x` of a `Told` that is about `Trail::named`.
pub const CONSTANT: u8 = 2;
/// The same for the arguments that the path of a constructor names, see `tl_ctor`.
pub const WRITTEN: u8 = 3;

impl Fx<'_> {
    /// The path from `from` to the cursor names constant `c`, of type `ty`, in an expression, or in a pattern for the
    /// place `at`.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_constant(&mut self, c: usize, from: u32, args: Ty, ty: Ty, at: u32) {
        let g = self.g;
        let k = &g.consts[c];
        if k.kind != 0 || k.home.is_own() && k.self_ty == NONE {
            return;
        }
        let of = match k.home.get() {
            Home::Own => None,
            Home::Impl(im) => Some(g.timpls[im as usize].tr),
            Home::Trait(tr) => Some(tr),
        };
        let lives =
            of.is_some_and(|t| g.traits[t as usize].lt != 0) || k.self_ty != NONE && self.life_slots(k.self_ty) != 0;
        if !lives && self.tl_named(from) == 0 {
            return;
        }
        self.tl.flush();
        let node = self.tl.root(trail::El::Temp, ty);
        // It is there for ever.
        self.tl.kept.push(node);
        self.tl.named.push(Named { c: c as u32, from, to: self.p, args, node, at });
        let i = self.tl.named.len() as u32 - 1;
        self.tl.put(K::Told, CONSTANT, from, node, i);
        if at == NONE && self.life_slots(ty) != 0 {
            self.tl.made(node, from);
        }
    }
    /// The lifetimes of constant `c`: `Self` is the parameter if it is of an impl.
    pub(super) fn known_const(&mut self, c: u32) -> Option<Rc<Sig>> {
        if let Some(x) = self.tl.known.consts.get(&c) {
            return x.clone();
        }
        let r = self
            .read_in(self.g.consts[c as usize].module, |fx| fx.read_const(c))
            .flatten()
            .map(Rc::new);
        self.tl.known.consts.insert(c, r.clone());
        r
    }
    fn read_const(&mut self, c: u32) -> Option<Sig> {
        let g = self.g;
        let k = g.consts[c as usize];
        if k.tok == 0 || g.tok(k.tok) != k::COLON {
            return None;
        }
        let im = if k.home.as_trait().is_some() {
            None
        } else {
            Some(g.impl_of_const(c)?)
        };
        self.enter_const(&k);
        self.inbody = false;
        self.kb = (k.b0, k.nb);
        let (lt, list, wheres) = match im {
            Some(i) => {
                let x = g.impl_at(i);
                (x.lt, x.lt.max(x.gt & !GC), g.find_where(x.for_tok.max(x.ty_tok)))
            }
            None => {
                let x = &g.traits[k.home.expect_trait() as usize];
                (x.lt, x.lt, g.find_where(x.tok))
            }
        };
        self.start_record(&[lt], im);
        let mut r = Sig::default();
        if let Some(i) = im {
            let p = self.own_header(i)?;
            self.implied(k.self_ty, &p.l, &p.tys, &mut r.outlives, &mut r.types);
            r.me = Some(p.clone());
            r.params.push(p);
            let x = g.impl_at(i);
            if x.for_tok != 0 {
                r.of_impl = self.trait_of_header(x, k.self_ty);
            }
        }
        self.p = k.tok + 1;
        self.marking = true;
        // What is left out in the type of a constant is `'static`.
        let b = &mut self.slo.binders[0];
        (b.elides, b.inputs) = (slots::OUT, vec![slots::Input::Static]);
        self.ty_unsized();
        r.ret = self.recorded();
        self.slo.binders[0].elides = 0;
        self.read_bounds(&[(list, None), (wheres, None)], &mut r.outlives, &mut r.types, None);
        r.n = self.number_names();
        r.names = self.names_read();
        if im.is_none() {
            let a = self.own_trait(k.home.expect_trait(), &r);
            r.asks.push(a);
        }
        self.end_record();
        Some(r)
    }
}
impl G {
    /// Which impl is constant `c` in, as `G::impl_at` counts?
    fn impl_of_const(&self, c: u32) -> Option<usize> {
        if c >= self.base.consts {
            return self
                .impls
                .slice(0, self.impls.len())
                .iter()
                .position(|x| self.items(x).iter().any(|i| i.1 == mkdef(d::CONST, c)))
                .map(|i| i + self.base.impls as usize);
        }
        // Those of other crates have no list of what is in them, but their text.
        let tok = self.consts[c as usize].tok;
        let (i, x) = self
            .all(&self.lib_impls)
            .map(|i| (i, &self.lib_impls[i]))
            .filter(|x| x.1.ty_tok < tok)
            .max_by_key(|x| x.1.ty_tok)?;
        let mut q = x.for_tok.max(x.ty_tok);
        while q < tok && self.tok(q).kind() != k::LC {
            q += 1;
        }
        (q < tok && tok < q + self.tok(q).payload()).then_some(i)
    }
}
impl Maker<'_, '_> {
    /// What a use of a constant asks for, and which lifetimes its value has.
    pub(super) fn constant(&mut self, s: &mut Lives, here: &Sig, i: u32, tk: u32) {
        let u = self.fx.tl.named[i as usize];
        let k = self.g.consts[u.c as usize];
        let whole = if k.np == 0 { NONE } else { self.full(u.args) };
        if k.np != 0 && whole == NONE {
            return s.lose([NONE; 2]);
        }
        let args: Vec<Ty> = if k.np == 0 {
            vec![]
        } else {
            self.g.tuple_of(whole).to_vec()
        };
        let Some(sig) = self.fx.known_const(u.c) else {
            return s.lose([NONE; 2]);
        };
        let own: Vec<u32> = (1..sig.n).map(|_| s.fresh()).collect();
        let of: Vec<Full> = args.iter().map(|t| self.new_lives(s, *t)).collect();
        let parts: Vec<&[u32]> = of.iter().map(|p| &*p.l).collect();
        for a in &of {
            if a.l.len() > 1 && self.has_bounds(a.ty) {
                self.formed(s, a, tk);
            }
        }
        let me = if k.home.as_trait().is_some() {
            self.of_trait(s, here, &u, &sig, &own, &of, tk);
            of.first().cloned()
        } else {
            self.asked(s, &sig.params[0], k.self_ty, &own, &parts, &args)
        };
        if let Some(me) = me {
            if let Some(a) = self.self_said(s, here, &u, me.ty) {
                let a = s.written(a);
                self.relate(s, &a, &me, INV, tk, Why::Told);
            }
            if me.l.len() > 1 && self.has_bounds(me.ty) {
                self.formed(s, &me, tk);
            }
        }
        let at = |x: u32| {
            if x == STATIC || x >= BOUND {
                x
            } else {
                own[x as usize - 1]
            }
        };
        for (a, b) in sig.outlives.iter().filter(|x| x.1 & PERHAPS == 0) {
            s.edge(at(*a), at(*b), tk, Why::Predicate);
        }
        for (t, b) in sig.types.iter().filter(|x| x.1 & PERHAPS == 0) {
            let i = t.wrapping_sub(t::PARAM0) as usize;
            if let Some(a) = of.get(i) {
                self.all_outlive(s, a.ty, &a.l, at(*b), tk, Why::Predicate);
            }
        }
        let around = self.given.replace(sig.clone());
        let value = self.asked(s, &sig.ret, k.ty, &own, &parts, &args);
        self.given = around;
        let Some(value) = value else { return };
        for to in [u.node, u.at] {
            if let Some(b) = self.held(s, to).filter(|b| b.ty == value.ty) {
                self.relate(s, &value, &b, CO, tk, Why::Told);
            }
        }
    }
    /// A constant that a trait declares: the lifetimes of the trait that the text says, and what the impl or the bound
    /// for these types takes.
    fn of_trait(&mut self, s: &mut Lives, here: &Sig, u: &Named, sig: &Sig, own: &[u32], of: &[Full], tk: u32) {
        let tr = self.g.consts[u.c as usize].home.expect_trait();
        let names = own_lifes(self.g, self.g.traits[tr as usize].lt);
        let lifes: Vec<u32> = names
            .iter()
            .map(|n| sig.names.iter().find(|x| x.0 == *n).map_or(UNKNOWN, |x| own[x.1 as usize - 1]))
            .collect();
        if let Some(ask) = self.trait_said(here, u) {
            for (a, b) in ask.lifes.iter().zip(&lifes) {
                s.edge(*a, *b, tk, Why::Told);
                s.edge(*b, *a, tk, Why::Told);
            }
            for (p, b) in ask.args.iter().zip(of.iter().skip(1)) {
                if let Some(a) = self.said(p, b.ty) {
                    self.relate(s, &a, b, INV, tk, Why::Told);
                }
            }
        }
        self.by_ask(s, here, tr, &lifes, of, tk);
        self.impl_asks(s, tr, &lifes, of, tk);
    }
    /// The `Foo<'a>` of `<T as Foo<'a>>::C`.
    fn trait_said(&mut self, here: &Sig, u: &Named) -> Option<Ask> {
        let g = self.g;
        // Not the list in `A::<'a>::C`.
        if g.tok(u.from) != k::LT || g.tok(u.from - 1) == k::PATH {
            return None;
        }
        let q = g.skip_ty(u.from + 1);
        if g.tok(q) != kw(s::AS) {
            return None;
        }
        // `Foo` alone says nothing.
        let list = (q + 1..)
            .find(|q| !matches!(g.tok(*q).kind(), k::IDENT | k::KW | k::PATH))
            .unwrap();
        if g.tok(list) == k::LT {
            self.fx.known_ask(q + 1, here)
        } else {
            None
        }
    }
    /// The value `e.node` was made, or is taken apart, by a constructor with these arguments.
    pub(super) fn told_args(&mut self, s: &mut Lives, here: &Sig, e: &super::trail::Ev) {
        let Some(a) = self.held(s, e.node) else { return };
        let b = if self.g.tok(e.ty) == kw(s::SELFTY) {
            here.me.as_ref().and_then(|p| self.said(p, a.ty))
        } else {
            self.args_said(s, here, e.ty, a.ty)
        };
        if let Some(b) = b {
            let b = s.written(b);
            self.relate(s, &a, &b, INV, e.tk, Why::Told);
        }
    }
    /// The type before the name of the fn `f` that is called at `tk`: `A::<'a>::new(..)`, `<A<'a>>::new(..)`.
    pub(super) fn said_type(
        &mut self,
        s: &mut Lives,
        here: &Sig,
        f: u32,
        sig: &Sig,
        own: &[u32],
        parts: &[&[u32]],
        args: &[Ty],
        tk: u32,
    ) {
        let g = self.g;
        let Some(me) = &sig.me else { return };
        let fun = &g.fns[f as usize];
        if g.tok(tk) == kw(s::SELFTY) {
            if g.tok(tk + 1) != k::PATH || g.tok(tk + 2) != fun.name << 6 | k::IDENT || fun.of_trait().is_some() {
                return;
            }
            let Some(b) = self.asked(s, me, fun.self_ty, own, parts, args) else {
                return;
            };
            if let Some(a) = here.me.as_ref().and_then(|p| self.said(p, b.ty)) {
                self.relate(s, &a, &b, INV, tk, Why::Told);
            }
            return;
        }
        let mut q = tk;
        while g.tok(q).kind() == k::IDENT && g.tok(q + 1) == k::PATH {
            q += 2;
        }
        if g.tok(q) != k::LT || q > tk && g.tok(q - 1) != k::PATH {
            return;
        }
        let end = g.skip_angles(q);
        if g.tok(end) != k::PATH
            || g.tok(end + 1) != fun.name << 6 | k::IDENT
            || !(q..end).any(|i| g.tok(i).kind() == k::LIFE)
        {
            return;
        }
        let Some(b) = self.asked(s, me, fun.self_ty, own, parts, args) else {
            return;
        };
        let a = if q > tk {
            self.args_said(s, here, q, b.ty)
        } else {
            self.fx.known_at(q + 1, here, false).and_then(|p| self.said(&p, b.ty))
        };
        if let Some(a) = a {
            let a = s.written(a);
            self.relate(s, &a, &b, INV, tk, Why::Told);
        }
    }
    /// What the text says of the type `ty` that a constant is of: `<A<'a>>::C`, `A::<'a>::C`.
    fn self_said(&mut self, s: &mut Lives, here: &Sig, u: &Named, ty: Ty) -> Option<Full> {
        let g = self.g;
        if g.tok(u.from) == k::LT {
            let p = self.fx.known_at(u.from + 1, here, false)?;
            return self.said(&p, ty);
        }
        let list = (u.from + 1..u.to).find(|q| g.tok(*q) == k::LT)?;
        self.args_said(s, here, list, ty)
    }
    /// The struct or enum type `ty` with what the list at `list` says of its arguments, as in `A::<'a, &'static u8>`.
    fn args_said(&mut self, s: &mut Lives, here: &Sig, list: u32, ty: Ty) -> Option<Full> {
        let g = self.g;
        let o = g.opened(ty);
        // Not that of an alias.
        let (a, name) = (&g.adts[self.kind_of(ty)? as usize], g.tok(list - 2).payload());
        if a.name != name
            && !g
                .variants
                .slice(a.variants as usize, a.nvariants as usize)
                .iter()
                .any(|v| v.name == name)
        {
            return None;
        }
        let (mut lifes, mut types, mut q, mut i) = (vec![], vec![], list + 1, 0);
        while !matches!(g.tok(q), k::GT | k::SHR) {
            if g.tok(q).kind() == k::LIFE {
                let name = g.tok(q).payload();
                lifes.push(if name == s::STATIC {
                    STATIC
                } else {
                    here.names.iter().find(|n| n.0 == name).map_or_else(|| s.fresh(), |n| n.1)
                });
                q += 1;
            } else {
                let p = self.fx.known_at(q, here, false)?;
                types.extend_from_slice(&self.said(&p, *o.parts.get(i)?)?.l);
                (q, i) = (g.skip_ty(q), i + 1);
            }
            if g.tok(q) == k::COMMA {
                q += 1;
            }
        }
        while lifes.len() < o.n as usize {
            lifes.push(s.fresh());
        }
        lifes.extend(types);
        (lifes.len() as u32 == self.slots(ty)).then(|| Full { ty, l: lifes.into() })
    }
}
