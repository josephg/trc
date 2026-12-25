//! Which bodies cannot have an error about lifetimes that come from outside, by a short look at their trail: nothing in them asks a lifetime of the signature to outlive
//! another one or `'static`. A lifetime is asked for only by the result, by what is behind a `&mut` (or stands elsewhere where it is not covariant), by a type that is
//! written in the body, and as `'static` by calls, fields and objects.
use super::{graph::*, lifetimes::*, regions::*, trail::*, *};

/// What is known of a type.
const SEEN: u8 = 1;
/// It has lifetimes.
const LIVES: u8 = 2;
/// There is an object in it, which lives for ever if nothing else is said.
const OBJECT: u8 = 4;

impl Maker<'_, '_> {
    fn about(&mut self, t: Ty) -> u8 {
        if t == NONE || t & LOCAL != 0 { return SEEN | LIVES | OBJECT; }
        if mods(t) != 0 { let (k, to) = self.g.deref(t); return self.about(to) | if k <= MUTREF { LIVES } else { 0 }; }
        let l = &mut self.fx.tl.known.about;
        if l.len() <= t as usize { l.resize(t as usize + 64, 0); }
        if l[t as usize] != 0 { return l[t as usize]; }
        let o = self.g.opened(t);
        let mut r = SEEN | if o.n != 0 { LIVES } else { 0 } | if matches!(self.g.tys[t as usize], Tk::Dyn(..)) { OBJECT } else { 0 };
        for t in o.parts { r |= self.about(t); }
        self.fx.tl.known.about[t as usize] = r;
        r
    }
    fn lives_in(&mut self, n: u32) -> bool { if n == NONE { return false; } let t = self.ty(n); self.about(t) & LIVES != 0 }
    /// Is there nothing to find in this body?
    pub fn calm(&mut self) -> bool {
        let g = self.g;
        let fun = &g.fns[self.fx.cur as usize];
        if self.fx.tl.clos != 0 { return false; }
        let params = g.tylist.slice(fun.params as usize, fun.nparams as usize);
        let some = params.iter().any(|t| self.about(*t) & LIVES != 0);
        if !some && fun.np == 0 && self.about(fun.ret) & LIVES == 0 { return true; }
        (self.takes_only(params, fun.ret) || self.fx.known_sig(self.fx.cur).is_none_or(|s| self.settled(&s))) && self.asks_nothing(fun.np != 0)
    }
    /// Are the parameters covariant in all their lifetimes, and has the result none?
    fn takes_only(&mut self, params: &[Ty], ret: Ty) -> bool {
        self.about(ret) & LIVES == 0 && params.iter().all(|t| self.about(*t) & LIVES == 0 || {
            let mut l = vec![];
            self.variances(*t, CO, &mut l);
            l.iter().all(|v| *v == CO)
        })
    }
    /// Does all in the signature outlive whatever it may be asked to, except for `'static`?
    fn settled(&mut self, sig: &Sig) -> bool {
        let fun = &self.g.fns[self.fx.cur as usize];
        let mut to = vec![false; sig.n as usize];
        for x in &sig.ret.l { match slot(*x) { Slot::Region(x) if x < BOUND => to[x as usize] = true, Slot::Proj(_) => return false, _ => {} } }
        for (p, t) in sig.params.iter().zip(self.g.tylist.slice(fun.params as usize, fun.nparams as usize)) {
            let mut l = vec![];
            self.variances(*t, CO, &mut l);
            let own: Vec<u32> = p.l.iter().filter_map(|x| if let Slot::Region(x) = slot(*x) { Some(x) } else { None }).collect();
            if own.len() != l.len() { return false; }
            for (x, v) in own.iter().zip(l) { if v != CO && *x < BOUND { to[*x as usize] = true; } }
        }
        if to[0] { return false; }
        let known = outlived(sig);
        (1..sig.n).all(|b| !to[b as usize] || (1..sig.n).all(|a| a == b || known[a as usize][b as usize]) && (0..fun.np as u32).all(|i| self.lives(sig, &known, t::PARAM0 + i, b)))
    }
    /// Does nothing in the body ask for `'static`, or for a lifetime by its name?
    fn asks_nothing(&mut self, generic: bool) -> bool {
        for n in 0..self.nodes.len() {
            let x = self.nodes[n];
            let of = self.about(x.ty);
            if of & OBJECT != 0 || of & LIVES != 0 && x.el == El::Static { return false; }
            if let (El::Field(f), true) = (x.el, of & LIVES != 0) { if f & PART == 0 && self.names_static(self.ty(x.par)) { return false; } }
        }
        let l = std::mem::take(&mut self.fx.tl.l);
        let r = l.iter().all(|e| self.asks_not(e, generic));
        self.fx.tl.l = l;
        r
    }
    fn asks_not(&mut self, e: &Ev, generic: bool) -> bool {
        match e.k {
            K::Told => !(self.lives_in(e.node) && (e.ty..self.g.skip_ty(e.ty)).any(|q| self.g.tok(q) & 63 == k::LIFE)),
            K::Call => {
                let (f, to, n) = { let c = &self.fx.tl.calls[e.node as usize]; (c.f, c.to, c.args.len()) };
                if !generic && !self.lives_in(to) && !(0..n).any(|i| { let a = self.fx.tl.calls[e.node as usize].args[i]; self.lives_in(a) }) { return true; }
                f != NONE && self.fn_is_calm(f)
            }
            _ => true,
        }
    }
    /// Does the struct or enum have a `'static` in its fields?
    fn names_static(&mut self, t: Ty) -> bool {
        if t == NONE || mods(t) != 0 { return false; }
        let (Tk::App(a, ..) | Tk::Struct(a) | Tk::Enum(a)) = self.g.tys[t as usize] else { return false };
        self.fx.known_fields(a).is_none_or(|f| f.l.iter().any(|p| p.l.contains(&STATIC)))
    }
    /// Does fn `f` ask nothing of its arguments but that they live as long as it says?
    fn fn_is_calm(&mut self, f: u32) -> bool {
        if let Some(r) = self.fx.tl.known.calm.get(&f) { return *r; }
        let r = self.fx.known_sig(f).is_none_or(|s| {
            let fun = &self.g.fns[f as usize];
            let bounds = self.g.bounds.slice(fun.b0 as usize, fun.nb as usize);
            let own = |b: &Bound| if b.tr & BIND != 0 { b.tr != BIND | self.g.traits[FNONCE as usize].t0 } else { !(FNONCE..=FN).contains(&b.tr) && self.g.traits[b.tr as usize].np > 1 };
            !s.params.iter().any(|p| p.l.contains(&STATIC)) && !s.outlives.iter().any(|x| x.1 == STATIC) && !s.types.iter().any(|x| x.1 == STATIC && x.0 != NONE) && (!s.ret.l.contains(&STATIC) || self.takes_only(&[fun.ret], t::UNIT)) && !bounds.iter().any(own)
        });
        self.fx.tl.known.calm.insert(f, r);
        r
    }
}
