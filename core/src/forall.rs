//! What `for<'a>` rules out when an impl or a type is chosen, and other last ways to tell a type.
//!  The numbers of types know no lifetimes. So `impl Tr<'static> for ()` seems to prove `for<'a> (): Tr<'a>`, and if
//! another impl does too, nothing is chosen. Only then, where there would be an error, the text of both is compared
//! here. rustc calls that the leak check.
use super::*;

/// How deep bounds of impls are followed.
const DEEP: u32 = 4;


/// Does the list of an argument end at `t`?
fn ends(t: u32) -> bool {
    matches!(t.kind(), k::COMMA | k::GT | k::SHR | k::GE | k::SHREQ | k::RP | k::RB | k::RC | k::LC | k::SEMI | k::EOF)
}

impl G {
    /// Is the bound at `q` one of the fn that is called at `call`, or of something else than a fn? What such a bound
    /// leads to is asked for later, and then not for all lifetimes.
    fn asked_by(&self, mut q: u32, call: Written) -> bool {
        while !matches!(self.tok(q).kind(), k::SEMI | k::LC | k::RC | k::EOF) && self.tok(q) != kw(s::FN) {
            q -= 1;
        }
        self.tok(q) != kw(s::FN)
            || call.token().is_some_and(|tk| {
                (crate::lint::begins(self, tk)..=tk)
                    .any(|i| self.tok(i).payload() == self.tok(q + 1).payload() && self.tok(i).kind() == k::IDENT)
            })
    }
    /// Has impl `im`, which fits `args`, a bound with `for<..>` that no impl proves for all lifetimes?
    #[cold]
    pub fn leaks(&self, im: &TImpl, args: Ty, depth: u32) -> bool {
        let Some(l) = self.fit(im, args, depth) else {
            return true;
        };
        self.bounds.slice(im.b0, im.nb as usize).iter().any(|b| {
            let Some(q) = self.binders.lock().unwrap().iter().find(|x| x.0 == *b).map(|x| x.1) else {
                return false;
            };
            let Some((at, names)) = self.for_names(q, b.tr) else {
                return false;
            };
            let a = self.subst(b.args, &l);
            let h = self.head(self.trargs(b.tr.expect_trait(), &a)[0]);
            let mut fit = vec![];
            for h in [h, ANY] {
                let mut l = self.impls_for(b.tr.expect_trait(), h, || Some(self.second(b.tr.expect_trait(), a)));
                while let Some((_, other)) = l.next(self) {
                    if self.fit(&other, a, depth + 1).is_some() {
                        fit.push(other);
                    }
                }
            }
            !fit.is_empty()
                && fit.iter().all(|other| {
                    self.impl_head(other.tok)
                        .is_some_and(|(head, _)| self.lifetimes_met(at + 2, head, &names).is_none())
                })
        })
    }
    /// Of a bound with `for<..>` that begins at `q`: where trait `tr` is named, if it has arguments, and all lifetimes
    /// that are bound.
    fn for_names(&self, mut q: u32, tr: Asks) -> Option<(u32, Vec<u32>)> {
        // Not a trait but an associated type: `-> U` of `for<'a> Fn(&'a T) -> U`.
        if !tr.is_trait() {
            return None;
        }
        let name = tok(k::IDENT, self.traits[tr.expect_trait()].name);
        let mut names = vec![];
        for _ in 0..1000 {
            let t = self.tok(q);
            if t == name {
                return (self.tok(q + 1) == k::LT).then_some((q, names));
            }
            if t == kw(s::FOR) && self.tok(q + 1) == k::LT {
                let end = self.skip_angles(q + 1);
                names.extend(
                    (q + 2..end)
                        .map(|i| self.tok(i))
                        .filter(|t| t.kind() == k::LIFE)
                        .map(|t| t.payload()),
                );
                q = end;
                continue;
            }
            if matches!(t.kind(), k::SEMI | k::EOF) {
                return None;
            }
            q += 1;
        }
        None
    }
    /// `impl` of the impl for the type at `tok`.
    fn impl_start(&self, tok: u32) -> u32 {
        let mut q = tok;
        while q > 0 && self.tok(q) != kw(s::IMPL) {
            q -= 1;
        }
        q
    }
    /// Where the arguments of its trait begin, and where its head ends.
    fn impl_head(&self, tok: u32) -> Option<(u32, u32)> {
        let mut q = self.impl_start(tok) + 1;
        if self.tok(q) == k::LT {
            q = self.skip_angles(q);
        }
        while !matches!(self.tok(q).kind(), k::LT | k::LC | k::SEMI | k::EOF) && self.tok(q) != kw(s::FOR) {
            q += 1;
        }
        if self.tok(q) != k::LT {
            return None;
        }
        let end = (q..).find(|i| matches!(self.tok(*i).kind(), k::LC | k::SEMI | k::EOF))?;
        Some((q + 1, end))
    }
    /// Compares the arguments of a trait at `a`, where the lifetimes `names` may be any, with those of an impl at `b`.
    /// Which lifetimes of the impl are among them? `None` if the impl is for `'static` there, or if a type that is only
    /// named at `a` would have one of them in it.
    fn lifetimes_met(&self, mut a: u32, mut b: u32, names: &[u32]) -> Option<Vec<u32>> {
        let (mut met, mut inside) = (vec![], vec![]);
        loop {
            let (x, y) = (self.tok(a), self.tok(b));
            if matches!(x.kind(), k::EOF | k::SEMI) || matches!(y.kind(), k::EOF | k::SEMI) {
                break;
            }
            if x.kind() == k::LIFE {
                if y.kind() == k::LIFE {
                    if names.contains(&x.payload()) {
                        if y.payload() == s::STATIC {
                            return None;
                        }
                        met.push(y.payload());
                    }
                    b += 1;
                }
                a += 1;
            } else if x.kind() == k::IDENT && ends(self.tok(a + 1)) {
                let end = self.argument_end(b);
                inside.push(b..end);
                (a, b) = (a + 1, end);
            } else if x == y {
                if matches!(x.kind(), k::GT | k::SHR)
                    && self.tok(a + 1).kind() != k::COMMA
                    && !matches!(self.tok(a + 1).kind(), k::GT | k::SHR)
                {
                    break;
                }
                (a, b) = (a + 1, b + 1);
            } else {
                break;
            }
        }
        let named = inside
            .into_iter()
            .flatten()
            .any(|q| self.tok(q).kind() == k::LIFE && met.contains(&self.tok(q).payload()));
        (!named).then_some(met)
    }
    /// The end of the generic argument at `q`.
    fn argument_end(&self, mut q: u32) -> u32 {
        while !ends(self.tok(q)) {
            match self.tok(q).kind() {
                k::LT => q = self.skip_angles(q),
                k::LP | k::LB => q += self.tok(q).payload() + 1,
                _ => q += 1,
            }
        }
        q
    }
}
