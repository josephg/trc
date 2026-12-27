//! Which bodies cannot have an error about lifetimes that come from outside, by a short look at their trail: nothing in
//! them asks a lifetime of the signature to outlive another one or `'static`. A lifetime is asked for only by the
//! result, by what is behind a `&mut` (or stands elsewhere where it is not covariant), by a type that is written in the
//! body, and as `'static` by calls, fields and objects.
use super::{graph::*, trail::*, *};
use crate::lex::Token;

/// What is known of a type; above `COUNT` how many lifetimes it has.
const SEEN: u32 = 1;
pub(super) const LIVES: u32 = 2;
/// There is an object in it, which lives for ever if nothing else is said.
const OBJECT: u32 = 4;
/// Parameters, associated types or closures: what lives in these is not said here.
pub(super) const OPEN: u32 = 8;
/// A pointer or an object in it binds lifetimes.
pub(super) const MARKED: u32 = 16;
/// A struct or enum in it says `'static` in its header: of a parameter, or in a `where`.
const FOREVER: u32 = 32;
/// All its lifetimes may be shortened, if it is known (`VARIES`).
const SHRINKS: u32 = 64;
const VARIES: u32 = 128;
/// Closures and associated types.
pub(super) const HIDDEN: u32 = 256;
const COUNT: u32 = 9;
/// What is only true of the type itself, not of one that it is in.
const OWN: u32 = SHRINKS | VARIES;

impl Fx<'_> {
    /// `G::life_slots`, which it counts as well.
    pub(super) fn tl_slots(&self, t: Ty) -> u32 {
        if t == Ty::NONE {
            0
        } else {
            self.tl_about(t) >> COUNT
        }
    }
    #[inline]
    pub(super) fn tl_about(&self, t: Ty) -> u32 {
        if t.is_prim() {
            return SEEN;
        }
        if t == Ty::NONE || t.is_local() {
            return SEEN | LIVES | OBJECT | OPEN | HIDDEN | MARKED;
        }
        if mods(t) != 0 {
            let (k, to) = self.g.deref(t);
            return (self.tl_about_known(to) & !OWN) + if k <= MUTREF { 1 << COUNT } else { 0 }
                | if k <= MUTREF { LIVES } else { 0 };
        }
        self.tl_about_known(t)
    }
    /// The same, at once if `t` has no pointer in front and was asked for before.
    fn tl_about_known(&self, t: Ty) -> u32 {
        if t.is_prim() || t.is_local() || mods(t) != 0 {
            return self.tl_about(t);
        }
        let old = self.tl.known.about.borrow().get(t.bits() as usize);
        if old != 0 {
            old
        } else {
            self.tl_about_new(t)
        }
    }
    #[cold]
    #[inline(never)]
    fn tl_about_new(&self, t: Ty) -> u32 {
        let o = self.g.opened(t);
        let own = match self.g.tys[t] {
            Tk::Dyn(_, _, m) => OBJECT | if m != t::UNMARKED { MARKED } else { 0 },
            Tk::FnPtr(_, m) if m != t::UNMARKED => MARKED,
            Tk::Proj(it, _) if self.g.is_hidden(it) => HIDDEN,
            Tk::Param(_) => OPEN,
            Tk::Closure(..) | Tk::Proj(..) => OPEN | HIDDEN,
            Tk::App(a, ..) | Tk::Struct(a) | Tk::Enum(a) if self.adt_forever(a) => FOREVER,
            _ => 0,
        };
        let mut r = SEEN | own | if o.n != 0 { LIVES } else { 0 } | o.n << COUNT;
        for t in o.parts {
            let x = self.tl_about(t);
            r = r + (x >> COUNT << COUNT) | x & ((1 << COUNT) - 1) & !OWN;
        }
        *self.tl.known.about.borrow_mut().at(t.bits() as usize) = r;
        r
    }
    /// Is there a `'static` from token `q` up to the body?
    fn head_forever(&self, mut q: u32) -> bool {
        loop {
            match self.g.tok(q) {
                t if matches!(t.kind(), k::LC | k::SEMI | k::EOF) => return false,
                t if t == tok(k::LIFE, s::STATIC) => return true,
                _ => q += 1,
            }
        }
    }
    fn adt_forever(&self, a: AdtId) -> bool {
        let x = &self.g.adts[a];
        [x.lt, x.gt & !GC, x.wh].into_iter().any(|q| q != 0 && self.head_forever(q))
    }
    /// Is fn `f`, with the types from `gv` on, given a fn, a pointer to one, a closure or a `dyn Fn` that may take only
    /// certain lifetimes, where a bound like `F: Fn(&u8)` asks for one that takes any?
    pub(super) fn takes_fn(&self, f: FnId, gv: u32) -> bool {
        let g = self.g;
        let fun = &g.fns[f];
        // Also `F: FnMut(Self::Item)`: what that is may have some.
        let asks = |b: &Bound| is_fn_trait(b.tr) && (g.life_slots(b.args) != 0 || g.hasj(b.args));
        let bounds = g.bounds.slice(fun.b0 as usize, fun.nb as usize);
        // Another trait may have an `impl<F: Fn(&u8)> Handler for F`, or ask for that itself.
        let other = |b: &Bound| b.tr.is_trait() && !is_fn_trait(b.tr) && !g.is_auto(b.tr);
        let other = bounds.iter().any(other) || fun.of_trait().is_some_and(|tr| !is_fn_trait(tr));
        if !other && !bounds.iter().any(asks) {
            return false;
        }
        (0..fun.np as u32).any(|i| {
            let mut t = self.sh(self.ltl.get((gv + i) as usize).copied().unwrap_or(Ty::NONE));
            if other && self.has_code(t, 0) {
                return true;
            }
            // `&F` and `Box<F>` can be called as `F` can.
            for _ in 0..8 {
                if t == Ty::NONE {
                    return false;
                }
                t = if mods(t) != 0 {
                    self.sh(self.der(t).1)
                } else if let (Lt::App(_, s), true) = (self.lk_any(t), self.adt_of(t) == Some(self.g.lang_adt(La::BOX)))
                {
                    self.sh(self.telem(s, 0))
                } else {
                    break;
                };
            }
            if t.is_local() && self.is_var(t) {
                return false;
            }
            match self.lk_any(t) {
                Lt::FnPtr(..) | Lt::Dyn(..) => self.life_slots(t) != 0,
                Lt::FnDef(..) => true,
                // `F: Fn(&'a u8)`
                _ => {
                    self.is_param(t)
                        && self.env.iter().any(|b| {
                            b.tr.is_trait()
                                && !b.args.is_local()
                                && asks(b)
                                && g.trargs(b.tr.expect_trait(), &b.args)[0] == t
                        })
                }
            }
        })
    }
    /// Is there a fn or a pointer to one in the type?
    fn has_code(&self, t: Ty, depth: u32) -> bool {
        let t = self.sh(t);
        if t == Ty::NONE || t.is_prim() || depth > 4 {
            return depth > 4;
        }
        if mods(t) != 0 {
            return self.has_code(self.der(t).1, depth + 1);
        }
        match self.lk_any(t) {
            Lt::FnDef(..) => true,
            Lt::FnPtr(..) => self.life_slots(t) != 0,
            Lt::App(_, s) => (0..s.len()).any(|i| self.has_code(self.telem(s, i), depth + 1)),
            Lt::Tuple(s) => (0..s.len()).any(|i| self.has_code(self.telem(s, i), depth + 1)),
            Lt::Array(t, _) | Lt::Slice(t) => self.has_code(t, depth + 1),
            _ => false,
        }
    }
    /// Can no borrow be in a value of this type? In one of a type parameter are only those that came with it. `short`:
    /// or is it a pointer to such a value?
    pub(super) fn holds_none(&self, t: Ty, short: bool) -> bool {
        if t.is_prim() {
            return true;
        }
        let t = self.sh(t);
        if t == Ty::NONE || t.is_local() {
            return matches!(self.lk_any(t), Lt::IntVar | Lt::FloatVar);
        }
        let of = self.tl_about(t);
        if of & (LIVES | OBJECT | HIDDEN | MARKED) == 0 {
            return true;
        }
        if !short || mods(t) == 0 {
            return false;
        }
        let (k, to) = self.g.deref(t);
        k <= MUTREF && self.tl_about(to) & (LIVES | OBJECT | HIDDEN | MARKED) == 0
    }
}

impl Maker<'_, '_> {
    #[inline]
    pub(super) fn about(&self, t: Ty) -> u32 {
        self.fx.tl_about(t)
    }
    /// `G::life_slots`, which is asked for often.
    pub(super) fn slots(&self, t: Ty) -> u32 {
        if t == Ty::NONE || t.is_local() {
            return self.g.life_slots(t);
        }
        self.about(t) >> COUNT
    }
    pub(super) fn lives_in(&self, n: u32) -> bool {
        if n == NONE {
            return false;
        }
        let t = self.ty(n);
        self.about(t) & LIVES != 0
    }
    /// Does the place `x`, of whose type `of` is known, ask for `'static`?
    pub(super) fn place_asks(&self, x: &Place, of: u32) -> bool {
        of & OBJECT != 0
            || of & LIVES != 0
                && match x.el {
                    El::Static => true,
                    El::Field(f) if f & PART == 0 => self.names_static(self.ty(x.par)),
                    _ => false,
                }
    }
    /// Does the struct or enum have a `'static` in its fields?
    fn names_static(&self, t: Ty) -> bool {
        t != Ty::NONE && mods(t) == 0 && self.g.adt(t).is_some_and(|a| a.forever)
    }
}
