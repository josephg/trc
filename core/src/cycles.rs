//! Bounds of impls that rustc cannot make sense of, as what they ask leads back to the same question. Here such a
//! question may have an answer, but the impl is an error.
use crate::glob::*;

/// How far to look.
const DEEP: usize = 24;

impl G {
    /// The impls whose head fits `args: tr`, with what their parameters are, as far as that is told.
    fn heads_for(&self, tr: u32, args: Ty) -> Vec<(u32, Vec<Ty>)> {
        let mut l = vec![];
        for h in [self.head(self.trargs(tr, &args)[0]), ANY] {
            let mut c = self.first_impl(tr, h);
            while c != 0 {
                let im = self.timpls[c as usize - 1];
                let mut b = vec![NONE; im.np as usize];
                if !im.neg && !l.iter().any(|x: &(u32, _)| x.0 == c) && self.matr(im.args, args, &mut b, im.rlx) {
                    l.push((c, b));
                }
                c = self.next_impl(im.next);
            }
        }
        l
    }
    /// The associated types that `t` names, each with its arguments.
    fn projs_of(&self, t: Ty, l: &mut Vec<(u32, Ty)>) {
        if !self.hasj(t) {
            return;
        }
        if mods(t) != 0 {
            return self.projs_of(self.deref(t).1, l);
        }
        let mut all = |a: u32, n: u32| {
            for x in self.tylist.slice(a as usize, n as usize) {
                self.projs_of(*x, l);
            }
        };
        match self.tys[t as usize] {
            Tk::Proj(it, a) => {
                if !self.opaque(it) {
                    l.push((it, a));
                }
                self.projs_of(a, l);
            }
            Tk::Tuple(a, n) | Tk::App(_, a, n) => all(a, n),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::FnPtr(e, _) => self.projs_of(e, l),
            _ => {}
        }
    }
    /// Does knowing what associated type `it` of `args` is take knowing it? `env`: what may be assumed. `on`: what is
    /// asked for already.
    fn needs_itself(&self, it: u32, args: Ty, env: &[Bound], on: &mut Vec<(u32, Ty)>) -> bool {
        if on.contains(&(it, args)) {
            return true;
        }
        if on.len() > DEEP {
            return false;
        }
        on.push((it, args));
        let r = self.asks_back(self.trait_of(it), self.own_split(it, args).0, env, on);
        on.pop();
        r
    }
    /// The same of what the only impl for `args: tr` asks.
    fn asks_back(&self, tr: u32, args: Ty, env: &[Bound], on: &mut Vec<(u32, Ty)>) -> bool {
        const GOAL: u32 = 1 << 31;
        if tr & BIND != 0
            || on.len() > DEEP
            || env.iter().any(|b| (b.tr, b.args) == (tr, args))
            || on.contains(&(GOAL | tr, args))
        {
            return false;
        }
        let l = self.heads_for(tr, args);
        let [(c, binds)] = &l[..] else { return false };
        if binds.contains(&NONE) {
            return false;
        }
        on.push((GOAL | tr, args));
        let im = self.timpls[*c as usize - 1];
        let r = self.bounds.slice(im.b0 as usize, im.nb as usize).iter().any(|b| {
            let mut l = vec![];
            self.projs_of(b.args, &mut l);
            l.iter()
                .any(|&(it, a)| !self.hasj(a) && self.needs_itself(it, self.subst(a, binds), env, on))
                || l.is_empty() && self.asks_back(b.tr, self.subst(b.args, binds), env, on)
        });
        on.pop();
        r
    }
    /// Is the struct, enum or union `adt` in `t`?
    #[cold]
    pub fn names_adt(&self, t: Ty, adt: u32) -> bool {
        if mods(t) != 0 {
            return self.names_adt(self.deref(t).1, adt);
        }
        if t & LOCAL != 0 {
            return false;
        }
        let any = |a: u32, n: u32| {
            self.tylist
                .slice(a as usize, n as usize)
                .iter()
                .any(|x| self.names_adt(*x, adt))
        };
        match self.tys[t as usize] {
            Tk::Struct(a) | Tk::Enum(a) => a == adt,
            Tk::App(a, s, n) => a == adt || any(s, n),
            Tk::Tuple(a, n) => any(a, n),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::FnPtr(e, _) => self.names_adt(e, adt),
            _ => false,
        }
    }
    /// Rejects `T: Tr<A = <T as Tr>::A>`, unless lifetimes may tell the two apart.
    #[cold]
    pub fn own_answer(&self, it: u32, args: Ty, is: Ty, tk: u32) {
        let a = &self.atys[it as usize];
        if crate::inside() || self.traits[a.of.expect_trait() as usize].lt != 0 || self.tok(a.tok) == crate::lex::k::LT
        {
            return;
        }
        let mut l = vec![];
        self.projs_of(is, &mut l);
        if l.contains(&(it, args)) {
            fail(
                tk,
                format!("overflow evaluating the requirement `{} == _`", self.tyname(self.intern(Tk::Proj(it, args)))),
            );
        }
    }
    /// Does looking for what proves `args: tr` ask for ever larger types: `impl<T> Tr for T where Box<T>: Tr`? That the
    /// bound itself is assumed ends it neither here nor in rustc, but the same question again does. `on`: what is asked
    /// for already.
    fn without_end(&self, tr: u32, args: Ty, env: &[Bound], on: &mut Vec<(u32, Ty)>, fuel: &mut u32) -> bool {
        if on.contains(&(tr, args)) {
            return false;
        }
        if on.len() > DEEP {
            return true;
        }
        if *fuel == 0 {
            return false;
        }
        *fuel -= 1;
        on.push((tr, args));
        let r = self
            .heads_for(tr, args)
            .into_iter()
            .filter(|x| !x.1.contains(&NONE))
            .any(|(c, binds)| {
                let im = self.timpls[c as usize - 1];
                for b in self.bounds.slice(im.b0 as usize, im.nb as usize) {
                    if b.tr & BIND != 0 || self.hasj(b.args) {
                        return false;
                    }
                    let args = self.subst(b.args, &binds);
                    if self.by_impls(b.tr, args) && self.without_end(b.tr, args, env, on, fuel) {
                        return true;
                    }
                    if !self.follows(b.tr, args, env, 0) {
                        return false;
                    }
                }
                false
            });
        on.pop();
        r
    }
    /// Is `args: tr` about a type of the program with parameters in it, and is the trait one that only impls prove?
    fn by_impls(&self, tr: u32, args: Ty) -> bool {
        if tr & BIND != 0 || tr <= FN || !self.hasp(args) || self.hasj(args) || self.is_auto(tr) {
            return false;
        }
        let me = self.trargs(tr, &args)[0];
        mods(me) == 0 && matches!(self.tys[me as usize], Tk::App(..))
    }
    /// Rejects an impl with a bound on an associated type that is known only if the bound holds, and one with a bound
    /// that asks for ever larger types.
    pub fn no_cycle(&self, im: &TImpl) {
        let env = self.bounds.slice(im.b0 as usize, im.nb as usize);
        for b in env.iter().filter(|b| self.hasj(b.args)) {
            let mut l = vec![];
            self.projs_of(b.args, &mut l);
            for (it, a) in l {
                if !self.hasj(a) && self.needs_itself(it, a, env, &mut vec![]) {
                    fail(
                        im.tok,
                        format!(
                            "overflow evaluating the requirement `{} == _`",
                            self.tyname(self.intern(Tk::Proj(it, a)))
                        ),
                    );
                }
            }
        }
        for b in env.iter().filter(|b| self.by_impls(b.tr, b.args)) {
            if self.without_end(b.tr, b.args, env, &mut vec![], &mut 1000) {
                fail(im.tok, format!("overflow evaluating the requirement `{}`", self.brname(b.tr, b.args)));
            }
        }
    }
    /// Rejects impl `b`, which `a` specializes, if that is so only if one of both is chosen for the same types.
    pub fn no_circle(&self, a: &TImpl, b: &TImpl) {
        let mut binds = vec![NONE; b.np as usize];
        if b.nb == 0 || !self.matr(b.args, a.args, &mut binds, b.rlx) || binds.contains(&NONE) {
            return;
        }
        let env = self.bounds.slice(a.b0 as usize, a.nb as usize);
        let mut todo: Vec<(u32, Ty)> = self
            .bounds
            .slice(b.b0 as usize, b.nb as usize)
            .iter()
            .filter(|x| x.tr & BIND == 0 && !self.hasj(x.args))
            .map(|x| (x.tr, self.subst(x.args, &binds)))
            .collect();
        let mut i = 0;
        while i < todo.len() && i < 64 {
            let (tr, args) = todo[i];
            i += 1;
            if env.iter().any(|x| (x.tr, x.args) == (tr, args)) {
                continue;
            }
            let l = self.heads_for(tr, args);
            let is = |t: &TImpl| l.iter().any(|x| self.timpls[x.0 as usize - 1].tok == t.tok);
            if tr == a.tr && is(a) && is(b) {
                fail(b.tok, "cycle detected when computing whether impls specialize one another");
            }
            let [(c, binds)] = &l[..] else { continue };
            if binds.contains(&NONE) {
                continue;
            }
            let im = self.timpls[*c as usize - 1];
            for x in self.bounds.slice(im.b0 as usize, im.nb as usize) {
                let g = (
                    x.tr,
                    if x.tr & BIND == 0 && !self.hasj(x.args) {
                        self.subst(x.args, binds)
                    } else {
                        continue;
                    },
                );
                if !todo.contains(&g) {
                    todo.push(g);
                }
            }
        }
    }
}
