//! Does what an impl has fit what its trait promises, as far as lifetimes go? Who calls a method by its trait sees only
//! the signature there: so the method of the impl has to take all that this says it is given, and give what it says.
//! The lifetimes of the header and those of the signature in the trait are given; those of the impl's own method are to
//! be found, as in a call. Types have been compared before, without their lifetimes.
use super::{
    borrowck::UNDECIDED,
    calm::{LIVES, OPEN},
    graph::*,
    lifetimes::*,
    regions::*,
    *,
};
use crate::lex::Token;
use std::rc::Rc;

/// What does not fit.
enum Misfit {
    /// A bound that the trait does not have, and where that is.
    Stricter(u32),
    /// The signature: one lifetime would have to outlive another, `true` if only by way of one of the impl's method.
    Other(bool),
}

/// An item of an impl beside that of the trait, in the same terms.
struct Frame {
    /// What is given: the lifetimes of the header and of the item in the trait, and what is known of them.
    here: Rc<Sig>,
    s: Lives,
    /// The parameters of the impl and of its item.
    params: Vec<Ty>,
    /// What stands for each lifetime of the item of the impl and of that in the trait, but for `'static`.
    own: Vec<u32>,
    given: Vec<u32>,
    /// What stands for each type parameter there.
    args: Vec<Ty>,
    parts: Vec<Full>,
}

fn unknown(tk: u32, what: &str) -> ! {
    fail(tk, format!("the lifetimes in {what} are not known"))
}
/// The lifetime `x` of a signature, where `own` has what stands for each but `'static`.
fn at(own: &[u32], x: u32) -> u32 {
    if x == STATIC || x >= BOUND {
        x
    } else {
        own.get(x as usize - 1).copied().unwrap_or(UNKNOWN)
    }
}

impl Fx<'_> {
    /// Fn `f` of an impl of a trait, where the trait has `tf`.
    pub(super) fn check_fits(&mut self, f: FnId, tf: FnId) {
        let fun = &self.g.fns[f];
        if self.g.bck == 0 || !self.has_text(f) || !self.has_text(tf) {
            return;
        }
        let g = self.g;
        if !g.full && (self.fits_plainly(f, tf) || self.says_the_same(f, tf)) {
            return;
        }
        match self.held_against(|m| m.fits(fun, f, tf)) {
            None => {}
            // That there are others in number has been said.
            Some(_) if crate::life::early_differs(g, &g.fns[tf], fun) => {}
            Some(Misfit::Stricter(tk)) => fail(tk, "impl has stricter requirements than trait"),
            Some(Misfit::Other(true)) => {
                fail(g.fn_start(fun), "`impl` item signature doesn't match `trait` item signature")
            }
            Some(Misfit::Other(false)) => incompatible("method", g.fn_start(fun)),
        }
    }
    /// Most methods have only lifetimes that a `&` leaves out, in the same places as the trait's: these mean the same.
    fn fits_plainly(&mut self, f: FnId, tf: FnId) -> bool {
        let g = self.g;
        let (mine, theirs) = (&g.fns[f], &g.fns[tf]);
        let Some(kind) = self.plain_kind(mine) else {
            return false;
        };
        let of_trait = match self.tl.known.plain_fns.get(&tf) {
            Some(x) => *x,
            None => {
                let x = crate::image::in_text_of(g, theirs.module, || self.plain_kind(theirs));
                self.tl.known.plain_fns.insert(tf, x);
                x
            }
        };
        // `&self` is the same in both, whatever `Self` is.
        let mut both = types_of(g, mine).into_iter().zip(types_of(g, theirs)).skip(kind.skips());
        of_trait == Some(kind) && both.all(|(a, b)| self.life_slots(a) == self.life_slots(b))
    }
    /// Is each lifetime in the types of fn `f` that of a `&` which leaves it out? One in an alias, or in a struct that
    /// is named without it, has none, so there are more of them than of `&`.
    fn plain_kind(&self, f: &Func) -> Option<Plain> {
        let kind = if crate::outlive::plain_self(self.g, f) {
            Plain::Method
        } else {
            Plain::Function
        };
        let types = types_of(self.g, f);
        let held: u32 = types[kind.skips()..].iter().map(|t| self.life_slots(*t)).sum();
        (crate::outlive::refs_that_leave_out(self.g, f, kind == Plain::Method) == Some(held)).then_some(kind)
    }
    /// Constant `c` of an impl of a trait, where the trait has `tc`.
    pub(super) fn check_const_fits(&mut self, c: ConstId, tc: ConstId) {
        if self.g.bck != 0 && !self.held_against(|m| m.constant_fits(c, tc)) {
            incompatible("const", self.g.consts[c].tok - 2);
        }
    }
    fn held_against<R>(&mut self, f: impl FnOnce(&mut Maker) -> R) -> R {
        let at = self.p;
        let mut m = Maker::new(self);
        let r = guard(|| f(&mut m));
        m.end();
        if r.is_err() {
            self.tl.spare = None;
        }
        self.p = at;
        r.unwrap_or_else(|e| fail(e.tok, format!("{UNDECIDED}: {}", e.msg)))
    }
}
/// A fn in whose types only a `&` has lifetimes, which it leaves out.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Plain {
    /// With a `self` or `&self` without a type, which does not count.
    Method,
    Function,
}
impl Plain {
    /// How many of the parameters do not count.
    fn skips(self) -> usize {
        (self == Plain::Method) as usize
    }
}
/// The types of the parameters of fn `f`, and of what it gives.
fn types_of(g: &G, f: &Func) -> Vec<Ty> {
    let params = g.tylist.slice(f.params as usize, f.nparams as usize);
    params.iter().copied().chain([f.ret]).collect()
}
fn incompatible(what: &str, tk: u32) -> ! {
    CompileError::new(tk, format!("{what} not compatible with trait"))
        .with_code(308)
        .raise()
}

impl Maker<'_, '_> {
    fn fits(&mut self, fun: &Func, f: FnId, tf: FnId) -> Option<Misfit> {
        let (g, tk, im) = (self.g, fun.sig - 1, fun.home.expect_impl());
        let their_fn = &g.fns[tf];
        let mine = self.fx.known_sig(f).unwrap_or_else(|| unknown(tk, "this signature"));
        let theirs = self
            .fx
            .known_sig(tf)
            .unwrap_or_else(|| unknown(tk, "the signature in the trait"));
        // Those that a bound names are given by whoever names the method: the first there is the first here.
        let named = early(g, fun, &mine).into_iter().zip(early(g, their_fn, &theirs)).collect();
        let mut x = self.frame(im, &mine, &theirs, named, (fun.nig as u32, fun.np as u32), tk)?;

        let hidden = [&mine, &theirs].iter().any(|x| x.hides.is_some() || x.out.is_some());
        let n = fun.nparams as usize + !hidden as usize;
        let side = |x: &Sig, f: &Func| {
            let l = x.params.iter().chain([&x.ret]).cloned().zip(types_of(g, f));
            l.take(n).collect::<Vec<_>>()
        };
        let known = match self.compare(
            &mut x,
            (&mine, side(&mine, fun)),
            (&theirs, side(&theirs, their_fn)),
            fun.nparams as usize,
            tk,
        ) {
            Ok(known) => known,
            Err(through) => return Some(Misfit::Other(through)),
        };
        // Now its bounds, too. Those of the header hold.
        let said = self.bounds_said(fun, &mine);
        let place = |on: BoundOn, b: u32| said.iter().find(|x| (x.0, x.1) == (on, b)).map_or(tk, |x| x.2);
        for (a, b) in mine.outlives.iter().filter(|x| x.1 & PERHAPS == 0) {
            x.s.edge(at(&x.own, *a), at(&x.own, *b), place(BoundOn::Life(*a), *b), Why::Predicate);
        }
        for (t, b) in mine.types.iter().filter(|x| x.1 & PERHAPS == 0 && x.0 != NONE) {
            let b_here = at(&x.own, *b);
            self.all_outlive(&mut x.s, *t, &[], b_here, place(BoundOn::Type(*t), *b), Why::Predicate);
        }
        self.answered(&x.s);
        self.stricter(&x.s, &x.here, &known).map(Misfit::Stricter)
    }
    /// The same for constant `c` of an impl, where that of the trait is `tc`.
    fn constant_fits(&mut self, c: ConstId, tc: ConstId) -> bool {
        let (k, of) = (&self.g.consts[c], &self.g.consts[tc]);
        if (self.about(k.ty) | self.about(of.ty)) & (LIVES | OPEN) == 0 {
            return true;
        }
        let mine = self
            .fx
            .known_const(c)
            .unwrap_or_else(|| unknown(k.tok, "the type of this constant"));
        let theirs = self
            .fx
            .known_const(tc)
            .unwrap_or_else(|| unknown(k.tok, "the type in the trait"));
        let np = self.fx.psc.len() as u32;
        let Some(mut x) = self.frame(k.home.expect_impl(), &mine, &theirs, vec![], (np, np), k.tok) else {
            return true;
        };
        let (a, b) = (vec![(mine.ret.clone(), k.ty)], vec![(theirs.ret.clone(), of.ty)]);
        self.compare(&mut x, (&mine, a), (&theirs, b), 0, k.tok).is_ok()
    }
    /// What an item of impl `im` with the signature `mine` is compared in, where that in the trait has `theirs`.
    /// `named`: the lifetimes of the two that are the same; `nig..np`: the types that the item declares itself.
    fn frame(
        &mut self,
        im: TImplId,
        mine: &Sig,
        theirs: &Sig,
        named: Vec<(u32, u32)>,
        (nig, np): (u32, u32),
        tk: u32,
    ) -> Option<Frame> {
        let g = self.g;
        let tr = g.timpls[im].tr;
        let needs = self
            .fx
            .known_needs(im)
            .unwrap_or_else(|| unknown(tk, "the header of this impl"));
        // Those of the header, and behind them those of the signature in the trait that are not the trait's own.
        let mut here = Sig {
            n: needs.head.n,
            outlives: needs.outlives.clone(),
            types: needs.types.clone(),
            asks: needs.asks.clone(),
            whole: needs.whole.clone(),
            ..Default::default()
        };
        let of_trait = own_lifes(g, g.traits[tr].lt);
        let mut given: Vec<u32> = vec![];
        for x in 1..theirs.n {
            let name = theirs.names.iter().find(|n| n.1 == x).map(|n| n.0);
            let i = name.and_then(|n| of_trait.iter().position(|y| *y == n));
            given.push(match i {
                Some(i) => needs.head.lifes.get(i).copied().unwrap_or(UNKNOWN),
                None => {
                    here.n += 1;
                    here.n - 1
                }
            });
        }
        let mut s = Lives::given(here.n);
        // What the bounds say of associated types is asked for on the way.
        s.sig = Some(Rc::new(Sig {
            n: here.n,
            asks: here.asks.clone(),
            whole: here.whole.clone(),
            ..Default::default()
        }));
        let header: Vec<u32> = (1..needs.head.n).collect();
        let params: Vec<Ty> = (0..np).map(|i| t::PARAM0 + i).collect();
        let none: Vec<&[u32]> = vec![&[]; params.len()];

        // Of the impl's own item: those of the header are what they are there.
        let mut own = vec![UNKNOWN; mine.n as usize - 1];
        let mut tell = |x: &u32, y: &u32| {
            if let Some(o) = own.get_mut((*x as usize).wrapping_sub(1)).filter(|_| *y < BOUND) {
                *o = *y;
            }
        };
        if let (Some(a), Some(b)) = (&mine.me, needs.head.args.first()) {
            a.l.iter().zip(&b.l).for_each(|(x, y)| tell(x, y));
        }
        if let Some(a) = &mine.of_impl {
            a.lifes.iter().zip(&needs.head.lifes).for_each(|(x, y)| tell(x, y));
            for (a, b) in a.args.iter().zip(needs.head.args.iter().skip(1)) {
                a.l.iter().zip(&b.l).for_each(|(x, y)| tell(x, y));
            }
        }
        for (x, y) in named {
            own[x as usize - 1] = given[y as usize - 1];
        }
        for x in own.iter_mut().filter(|x| **x == UNKNOWN) {
            *x = s.fresh();
        }

        // `Self` and what else the trait is given, and the parameters of the item.
        let mut args = g.trargs(tr, &g.timpls[im].args).to_vec();
        let mut parts = vec![];
        // What an associated type in the header is, only the signature knows.
        let of_impl = mine.of_impl.iter().flat_map(|a| &a.args);
        let said: Vec<&Pat> = mine.me.iter().chain(of_impl).collect();
        for (i, (t, p)) in args.iter().zip(&needs.head.args).enumerate() {
            let part = match said.get(i).filter(|p| !p.l.contains(&UNKNOWN)) {
                Some(p) => self.asked(&mut s, p, *t, &own, &none, &params),
                None => self.asked(&mut s, p, *t, &header, &none, &params),
            };
            parts.push(part?);
        }
        for a in &parts {
            self.implies(&mut here, a);
        }
        for t in &params[nig as usize..] {
            args.push(*t);
            parts.push(Full { ty: *t, l: [].into() });
        }
        here.outlives
            .extend(theirs.outlives.iter().map(|(a, b)| (at(&given, *a), later(&given, *b))));
        for (t, b) in &theirs.types {
            let b = later(&given, *b);
            let Some(i) = t.checked_sub(t::PARAM0).map(|i| i as usize).filter(|i| *i < args.len()) else {
                here.types.push((*t, b));
                continue;
            };
            self.lasts(args[i], &parts[i].l, b, &mut here);
        }
        Some(Frame { here: Rc::new(here), s, params, own, given, args, parts })
    }
    /// What `t: 'b` with the lifetimes `l` in it tells. Of `U::Item: 'b` that is nothing about `U`.
    fn lasts(&self, t: Ty, l: &[u32], b: u32, here: &mut Sig) {
        let g = self.g;
        if mods(t) == 0 && matches!(g.tys[(t & BASE) as usize], Tk::Param(_) | Tk::Proj(..)) {
            return here.types.push((t, b));
        }
        let o = g.opened(t);
        let mut at = if o.parts.is_empty() { l.len() } else { o.n as usize };
        here.outlives.extend(l.iter().take(at).filter(|x| **x < BOUND).map(|x| (*x, b)));
        for t in o.parts {
            let n = self.slots(t) as usize;
            self.lasts(t, l.get(at..at + n).unwrap_or(&[]), b, here);
            at += n;
        }
    }
    /// The types of two signatures, of which the first `takes` are parameters and the last is the result: what is known
    /// of the lifetimes that are given then, or that something does not fit, and whether only by way of a lifetime to
    /// be found.
    fn compare(
        &mut self,
        x: &mut Frame,
        (mine, my_types): (&Rc<Sig>, Vec<(Pat, Ty)>),
        (theirs, their_types): (&Rc<Sig>, Vec<(Pat, Ty)>),
        takes: usize,
        tk: u32,
    ) -> Result<Vec<Vec<bool>>, bool> {
        let mut here = (*x.here).clone();
        let parts: Vec<&[u32]> = x.parts.iter().map(|x| &*x.l).collect();
        self.given = Some(theirs.clone());
        let mut asked = vec![];
        for (p, t) in their_types {
            let a = self.asked(&mut x.s, &p, t, &x.given, &parts, &x.args);
            if let Some(a) = &a {
                self.implies(&mut here, a);
            }
            asked.push(a);
        }
        self.given = Some(mine.clone());
        let none: Vec<&[u32]> = vec![&[]; x.params.len()];
        let mut has = vec![];
        for (p, t) in my_types {
            has.push(self.asked(&mut x.s, &p, t, &x.own, &none, &x.params));
        }
        self.given = None;
        x.here = Rc::new(here);
        x.s.sig = Some(x.here.clone());
        self.exact = true;
        for (i, (a, b)) in asked.iter().zip(&has).enumerate() {
            let (Some(a), Some(b)) = (a, b) else { continue };
            let (from, to) = if i < takes { (a, b) } else { (b, a) };
            self.relate(&mut x.s, from, to, CO, tk, Why::Argument);
        }
        self.answered(&x.s);
        let known = outlived(&x.here);
        match self.unfit(&x.s, &x.here, &known) {
            Some(through) => Err(through),
            None => Ok(known),
        }
    }
    /// Where the text of fn `f` with the signature `sig` has a bound on a lifetime.
    fn bounds_said(&self, f: &Func, sig: &Sig) -> Vec<(BoundOn, u32, u32)> {
        let life = |t: u32| {
            if t.payload() == s::STATIC {
                Some(STATIC)
            } else {
                sig.names.iter().find(|n| n.0 == t.payload()).map(|n| n.1)
            }
        };
        let on = |t: u32| {
            if t.kind() == k::LIFE {
                life(t).map(BoundOn::Life)
            } else {
                self.fx.psc.iter().find(|x| x.0 == t.payload()).map(|x| BoundOn::Type(x.1))
            }
        };
        let l = crate::outlive::asks_of(self.g, f);
        l.into_iter()
            .filter_map(|(who, q)| Some((on(who)?, life(self.g.tok(q))?, q)))
            .collect()
    }
    /// The type `a` is one that there can be: who gives it sees to that.
    fn implies(&mut self, here: &mut Sig, a: &Full) {
        let p = self.pattern_of(a);
        self.fx.implied(a.ty, &p.l, &p.tys, &mut here.outlives, &mut here.types);
    }
    /// Does a given lifetime have to outlive another that it is not known to? `true` if only by way of one that is to
    /// be found.
    fn unfit(&mut self, s: &Lives, here: &Sig, known: &[Vec<bool>]) -> Option<bool> {
        for a in 1..here.n {
            let by = s.reach(a);
            if let Some(b) = (0..here.n).find(|b| too_far(&by, known, a, *b)) {
                return Some(!s.edges.iter().any(|e| e.long == a && e.short == b));
            }
        }
        (!self.too_narrow(s, here.n).is_empty()).then_some(false)
    }
    /// The bound that asks for more than is given.
    fn stricter(&mut self, s: &Lives, here: &Sig, known: &[Vec<bool>]) -> Option<u32> {
        for a in 1..here.n {
            let by = s.reach(a);
            if let Some(b) = (0..here.n).find(|b| too_far(&by, known, a, *b)) {
                // The last one on the way that is a bound.
                let mut x = b;
                while x != a {
                    let e = &s.edges[by[x as usize] as usize];
                    if e.why == Why::Predicate {
                        return Some(e.tk);
                    }
                    x = e.long;
                }
                return Some(s.blame(&by, a, b).tk);
            }
        }
        for &(t, r, tk) in &s.types {
            let by = s.reach(r);
            let asked = |b: u32| b == r || by[b as usize] != NONE;
            if (0..here.n).any(|b| asked(b) && !self.lives(here, known, t, b)) {
                return Some(tk);
            }
        }
        None
    }
}
/// `by`: what `Lives::reach` found from `a` on.
fn too_far(by: &[u32], known: &[Vec<bool>], a: u32, b: u32) -> bool {
    a != b && by[b as usize] != NONE && !known[a as usize][b as usize]
}
/// What a bound on a lifetime is on.
#[derive(Clone, Copy, PartialEq)]
enum BoundOn {
    Life(u32),
    Type(Ty),
}
/// The lifetimes that fn `f` with the signature `sig` declares and a bound names, in their order.
fn early(g: &G, f: &Func, sig: &Sig) -> Vec<u32> {
    let list = match f.gt & !GC {
        0 => own_list(g, f.sig),
        q => q,
    };
    if list == 0 {
        return vec![];
    }
    let number = |n: &u32| sig.names.iter().find(|x| x.0 == *n).map(|x| x.1);
    own_lifes(g, list)
        .iter()
        .filter_map(number)
        .filter(|x| !sig.late[*x as usize])
        .collect()
}
/// The same for the second of a pair in `Sig::outlives`.
fn later(own: &[u32], x: u32) -> u32 {
    if x == UNKNOWN {
        x
    } else {
        at(own, x & !PERHAPS) | x & PERHAPS
    }
}
