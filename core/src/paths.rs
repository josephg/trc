//! Paths to items, their generic arguments, and constants and statics as values.
use super::*;

impl G {
    /// What the text of fn `fun` says of its parameters: which are `?Sized`, and which `Sized`.
    pub fn relaxed_read(&self, fun: &Func) -> (u64, u64) {
        let g = self;
        let (mut r, mut l) = (0, vec![]);
        if let Some(tr) = fun.of_trait() {
            l.push(s::SELFTY);
            // The lifetimes of the trait are counted, and no name of these lists is one.
            l.extend(g.lifes_of(g.traits[tr].lt).map(|_| u32::MAX));
        }
        for q in [fun.igt, fun.gt] {
            if q != 0 {
                g.generics(q, |n, _| l.push(n));
            }
        }
        if l.is_empty() && !fun.anon {
            return (0, 0);
        }
        // The head of a trait impl has been read.
        let head = if fun.home.is_impl() { 0 } else { fun.igt & !GC };
        // Parameters that are `Sized` elsewhere, which outdoes `?Sized`.
        let mut szd = 0;
        // What follows the signature, up to the body.
        let wh = if fun.sig != 0 {
            fun.sig + g.tok(fun.sig).payload() + 1
        } else {
            0
        };
        // The `where` of an impl without a trait.
        let iw = if head == 0 {
            0
        } else {
            let mut q = g.skip_angles(head);
            loop {
                match g.tok(q).kind() {
                    k::LC => break 0,
                    k::LT | k::SHL => q = g.skip_angles(q),
                    k::LP | k::LB => q += g.tok(q).payload() + 1,
                    _ if g.tok(q) == kw(s::WHERE) => break q,
                    _ => q += 1,
                }
            }
        };
        let own = fun.of_trait().map_or(0, |t| g.traits[t].tok);
        // `Self` is a parameter as well in `impl<T: ?Sized> Tr for T`.
        let n = l.len();
        let me = fun.self_ty.term().as_param().filter(|me| fun.of_trait().is_none() && (*me as usize) < n && n < 64);
        if me.is_some() {
            l.push(s::SELFTY);
        }
        self.relaxed_in(
            &l,
            &[(head, 0), (iw, u32::MAX), (own, u32::MAX), (fun.gt & !GC, 0), (wh, u32::MAX)],
            &mut r,
            &mut szd,
        );
        if let Some(me) = me {
            szd = szd & !(1 << n) | (szd >> n & 1) << me;
        }
        if fun.anon {
            self.relaxed_impls(fun, n as u32, &mut r, &mut szd);
        }
        (r, szd)
    }
    /// What the bounds in `at` (from, to: 0 for the end of the list in `<>`, `u32::MAX` for a body) say of the
    /// parameters `l`: which are `?Sized`, which `Sized`.
    pub fn relaxed_in(&self, l: &[u32], at: &[(u32, u32)], r: &mut u64, szd: &mut u64) {
        let g = self;
        for (mut q, end) in at.iter().copied() {
            if q == 0 {
                continue;
            }
            let (q0, end) = (q, if end == 0 { g.skip_angles(q) } else { end });
            let mut on = None;
            while q < end {
                let t = g.tok(q);
                match t.kind() {
                    k::LC | k::SEMI | k::EOF if end == u32::MAX => break,
                    k::IDENT | k::KW if g.tok(q + 1) == k::COLON => on = l.iter().position(|n| *n == t.payload()),
                    k::COMMA => on = None,
                    k::LT | k::SHL if q > q0 => {
                        q = g.skip_angles(q);
                        continue;
                    }
                    k::LP | k::LB | k::LC => q += t.payload(),
                    k::ODD | k::IDENT if g.relaxing(q) => {
                        if t == odd::QUEST {
                            q = unasked(g, q);
                        }
                        if let Some(i) = on {
                            if i < 64 {
                                *r |= 1 << i;
                            }
                        }
                    }
                    k::IDENT if t.payload() == s::SIZED => {
                        if let Some(i) = on {
                            if i < 64 {
                                *szd |= 1 << i;
                            }
                        }
                    }
                    _ => {}
                }
                q += 1;
            }
        }
    }
    /// Those that `impl A + ?Sized` in the parameters at `sig` stands for, which are numbered from `i` on.
    fn relaxed_impls(&self, fun: &Func, mut i: u32, r: &mut u64, szd: &mut u64) {
        let (g, sig) = (self, fun.sig);
        // In the order in which they became parameters.
        let gt = if fun.gt == 0 { sig } else { fun.gt & !GC };
        for q in (sig + 1..sig + g.tok(sig).payload()).chain(gt..sig) {
            if g.tok(q) != kw(s::IMPL) {
                continue;
            }
            if i > 63 {
                return;
            }
            let mut p = q + 1;
            loop {
                let t = g.tok(p);
                match t.kind() {
                    k::LT | k::SHL => {
                        p = g.skip_angles(p);
                        continue;
                    }
                    k::LP if g.tok(p + 1) != odd::QUEST => p += t.payload(),
                    k::ODD | k::IDENT if g.relaxing(p) => {
                        *r |= 1 << i;
                        if t == odd::QUEST {
                            p = unasked(g, p);
                        }
                    }
                    k::IDENT if t.payload() == s::SIZED => *szd |= 1 << i,
                    k::COMMA | k::GT | k::SHR | k::RP | k::RB | k::EQ | k::SEMI | k::EOF => break,
                    _ => {}
                }
                p += 1;
            }
            i += 1;
        }
    }
}
