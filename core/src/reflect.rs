//! What constants ask about the type that a `TypeId` names: `try_as_dyn`, `TypeId::info`. Such an id is the address of
//! the name of the type, see lib/intrins.rs.
use crate::{glob::*, lex::*};

impl G {
    /// The type with the name object `o`.
    #[cold]
    pub fn type_named(&self, o: u32) -> Option<Ty> {
        let here = self
            .paths
            .lock()
            .unwrap()
            .iter()
            .find(|(k, x)| **x == o && *k >> 40 == 1)
            .map(|(k, _)| *k as u32);
        here.or_else(|| {
            self.keys_of(crate::pre::PATH)
                .find(|k| k[4] == o && k[1] == 1 << 8)
                .map(|k| k[2])
        })
    }
    /// Of type `t`: 0 its size, -1 if it has none. 1 its `TypeKind`, by the order in there. 2 how many traits a `dyn`
    /// type names.
    #[cold]
    pub fn facts_of(&self, what: i64, t: Ty) -> i64 {
        match what {
            0 => {
                if self.no_size(t) {
                    -1
                } else {
                    self.layout(t).size as i64
                }
            }
            1 => {
                if mods(t) != 0 {
                    if self.deref(t).0 >= CPTR {
                        13
                    } else {
                        12
                    }
                } else {
                    match self.tys[t as usize] {
                        Tk::Tuple(..) => 0,
                        Tk::Array(..) => 1,
                        Tk::Slice(_) => 2,
                        Tk::Dyn(..) => 3,
                        Tk::FnPtr(_, _) => 14,
                        Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => {
                            let a = &self.adts[a as usize];
                            if a.is_enum() {
                                5
                            } else if a.repr & crate::attr::UNION != 0 {
                                6
                            } else {
                                4
                            }
                        }
                        Tk::Prim => match t {
                            t::UNIT => 0,
                            t::BOOL => 7,
                            t::CHAR => 8,
                            t::STR => 11,
                            t::NEVER => 15,
                            _ => {
                                if self.layout(t).kind & FL != 0 {
                                    10
                                } else {
                                    9
                                }
                            }
                        },
                        _ => 15,
                    }
                }
            }
            _ => self.dyn_parts(t).len() as i64,
        }
    }
    /// The traits that `dyn` type `t` names, each as a `dyn` type of its own; last those that are auto traits.
    #[cold]
    pub fn dyn_parts(&self, t: Ty) -> Vec<(Ty, bool)> {
        let Tk::Dyn(d, l, m) = self.tys[t as usize] else {
            return vec![];
        };
        let (tr, items, autos) = self.shape(d);
        let main = tr.map(|_| (self.intern(Tk::Dyn(self.mkshape(tr, items, &[]), l, m)), false));
        main.into_iter()
            .chain(
                autos
                    .iter()
                    .map(|a| (self.intern(Tk::Dyn(self.mkshape(None, &[], &[*a]), t::UNIT, 0)), true)),
            )
            .collect()
    }
    /// The vtable of `t` for `dyn` type `d`, if it has these traits whatever its lifetimes are.
    #[cold]
    pub fn vtable_if(&self, t: Ty, d: Ty) -> Option<u32> {
        if self.no_size(t) || !self.is_dyn(d) {
            return None;
        }
        let (_, items, autos) = {
            let Tk::Dyn(d, _, _) = self.tys[d as usize] else {
                unreachable!()
            };
            self.shape(d)
        };
        if !items.is_empty() || !autos.is_empty() {
            return None;
        }
        let b = self.dyn_ref(d, t)?;
        self.always(b.tr, b.args, 0).then(|| self.vtable(t, d, 0))
    }
    /// Is `args: tr` true for all lifetimes that the types may have? As rustc in its `TypingMode::Reflection`: only by
    /// impls that do not ask about any. It may say no too often.
    fn always(&self, tr: Asks, args: Ty, depth: u32) -> bool {
        if !tr.is_trait() || depth > 64 {
            return false;
        }
        if tr == self.lang_tr(La::TSIZED) {
            return !self.no_size(args);
        }
        // `fn(&u8)` and `fn(&'static u8)` are one type here.
        if self.is_auto(tr) || self.about_fns(args) || !self.holds(tr, args, depth) {
            return false;
        }
        if (tr == COPY || tr == CLONE) && !self.by_hand(tr.expect_trait(), args) {
            if mods(args) != 0 || args < t::NPRIM {
                return true;
            }
            let Tk::App(_, a, n) = self.tys[args as usize] else {
                return self.adt(args).is_some();
            };
            return self
                .tylist
                .slice(a as usize, n as usize)
                .iter()
                .all(|x| matches!(self.tys[(*x & BASE) as usize], Tk::Val(..)) || self.always(tr, *x, depth + 1));
        }
        let Some(s) = self.select(tr.expect_trait(), args, depth) else {
            return false;
        };
        let im = self.timpls[s.im as usize];
        let l = self.tuple_of(s.iargs);
        self.no_lifes(&im)
            && self
                .bounds
                .slice(im.b0 as usize, im.nb as usize)
                .iter()
                .all(|b| self.always(b.tr, self.subst(b.args, l), depth + 1))
    }
    /// Is there a fn pointer in `t`?
    fn about_fns(&self, t: Ty) -> bool {
        match self.tys[(t & BASE) as usize] {
            Tk::FnPtr(_, _) => true,
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::Dyn(_, e, _) => self.about_fns(e),
            Tk::Tuple(a, n) | Tk::App(_, a, n) => (a..a + n).any(|i| self.about_fns(self.tylist[i as usize])),
            _ => false,
        }
    }
    /// Does impl `im` hold for all lifetimes? Each parameter may be there once, `'static` nowhere, and bounds only on
    /// parameters or on what has none.
    fn no_lifes(&self, im: &TImpl) -> bool {
        let mut seen = vec![false; im.np as usize];
        if !self.each_once(im.args, &mut seen) {
            return false;
        }
        for b in self.bounds.slice(im.b0 as usize, im.nb as usize) {
            if !b.tr.is_trait() {
                return false;
            }
            let l = self.trargs(b.tr.expect_trait(), &b.args);
            let from = matches!(self.tys[(l[0] & BASE) as usize], Tk::Param(_)) as usize * (mods(l[0]) == 0) as usize;
            if l[from..].iter().any(|t| self.hasv(*t)) {
                return false;
            }
        }
        // One by `derive` has a lifetime for each of the type.
        let mut p = im.tok;
        if self.adt(self.trargs(im.tr, &im.args)[0]).is_some_and(|a| a.tok == p) {
            return true;
        }
        while p > 0 && self.tok(p) != kw(s::IMPL) {
            p -= 1;
        }
        // Each lifetime once in the parameters of the impl, where it is declared, and once behind them.
        let own = if self.tok(p + 1) == k::LT {
            self.generics(p + 1, |_, _| ()).1
        } else {
            p + 1
        };
        let mut names = vec![];
        while !matches!(self.tok(p).kind(), k::LC | k::SEMI | k::EOF) {
            let t = self.tok(p);
            if p == own {
                names.clear();
            }
            if t.kind() == k::LIFE {
                if matches!(self.tok(p - 1), k::COLON | k::PLUS)
                    || t.payload() == s::STATIC
                    || t.payload() != s::UNDERSCORE && names.contains(&t)
                {
                    return false;
                }
                names.push(t);
            }
            if t.kind() == k::IDENT && self.hides_life(p, 0) {
                return false;
            }
            p += 1;
        }
        true
    }
    /// Is every parameter in `t` new, and nothing there a type that may have a lifetime that does not show?
    fn each_once(&self, t: Ty, seen: &mut [bool]) -> bool {
        let mut list = |a: u32, n: u32| (a..a + n).all(|i| self.each_once(self.tylist[i as usize], seen));
        match self.tys[(t & BASE) as usize] {
            Tk::Param(i) => !std::mem::replace(&mut seen[i as usize], true),
            Tk::Dyn(..) | Tk::Proj(..) | Tk::FnPtr(_, _) => false,
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.each_once(e, seen),
            Tk::Tuple(a, n) | Tk::App(_, a, n) => list(a, n),
            _ => true,
        }
    }
    /// Is the name at `p` that of an alias of its crate with a lifetime in it? Where it is from is not looked at.
    fn hides_life(&self, p: u32, deep: u32) -> bool {
        let sym = self.tok(p);
        self.all(&self.aliases).any(|i| {
            let mut q = self.aliases[i].tok;
            if !std::ptr::eq(self.crate_at(q), self.crate_at(p)) {
                return false;
            }
            while self.tok(q) != kw(s::TYPE) {
                q -= 1;
            }
            if self.tok(q + 1) != sym {
                return false;
            }
            let mut q = self.aliases[i].tok;
            while !matches!(self.tok(q).kind(), k::SEMI | k::EOF) {
                let t = self.tok(q);
                if t.kind() == k::LIFE || deep > 8 || t.kind() == k::IDENT && t != sym && self.hides_life(q, deep + 1) {
                    return true;
                }
                q += 1;
            }
            false
        })
    }
}
