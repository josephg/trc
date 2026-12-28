//! How the fragments of a rule are put where it uses them: whether they need invisible brackets to stay in one piece,
//! as far as the tokens around them tell. Decided once, when the macro is defined.
use super::*;

/// How `Out::Var` puts its fragment: within the arguments of another macro (then it stays recognisable), no brackets
/// needed, where a statement may start, always in brackets.
pub(super) const INARG: u32 = 1;
pub(super) const SAFE: u32 = 2;
pub(super) const STMT: u32 = 4;
pub(super) const WRAP: u32 = 8;
/// Before a comparison; where rustc never takes one; before a `;`.
pub(super) const CMP: u32 = 16;
pub(super) const UNFIT: u32 = 32;
pub(super) const ENDED: u32 = 64;
/// A pattern: a name alone is not the name of a new variable.
pub(super) const NAMED: u32 = 128;
/// The trait of `<A as $t>::B`.
pub(super) const TRAITPOS: u32 = 256;

impl Def_<'_> {
    /// Kinds of tokens (bits) that may come after step `i` of the transcriber, or before it. `up[i]`: the repetition
    /// around it.
    fn near(&self, up: &[u32], i: usize, fwd: bool) -> u64 {
        const ANY: u64 = !0;
        let first = |o: &Out| match *o {
            Out::Run(s, n) => 1 << (self.g.tok(if fwd { s } else { s + n - 1 }) & 63),
            Out::Open(k, _) | Out::Close(k) => 1 << (k & 63),
            Out::Var(v, _) => match self.arm.vars[v as usize].kind {
                fr::IDENT => 1 << k::IDENT | 1 << k::KW,
                fr::LIFETIME => 1 << k::LIFE,
                fr::LITERAL if !fwd => 1 << k::INT,
                fr::BLOCK => 1 << if fwd { k::LC } else { k::RC },
                _ => ANY,
            },
            _ => ANY,
        };
        let l = &self.arm.out;
        let r = up[i];
        let edge = if r != NONE {
            let Out::Rep { end, .. } = l[r as usize] else {
                unreachable!()
            };
            if fwd {
                i + 1 == end as usize
            } else {
                i == r as usize + 1
            }
        } else if fwd {
            i + 1 == l.len()
        } else {
            i == 0
        };
        if edge {
            if r == NONE {
                return 1 << k::EOF;
            }
            let Out::Rep { sep, .. } = l[r as usize] else {
                unreachable!()
            };
            return (if sep != 0 { 1 << (self.g.tok(sep) & 63) } else { ANY }) | self.near_rep(up, r as usize, fwd);
        }
        if fwd {
            first(&l[i + 1])
        } else {
            let p = &l[i - 1];
            if let Out::Rep { .. } = p {
                ANY
            } else if up[i - 1] != r {
                ANY
            } else {
                first(p)
            }
        }
    }
    fn near_rep(&self, up: &[u32], r: usize, fwd: bool) -> u64 {
        if !fwd {
            return self.near(up, r, false);
        }
        let Out::Rep { end, .. } = self.arm.out[r] else {
            unreachable!()
        };
        // As if the repetition were the single step before `end`.
        let (end, r2) = (end as usize, up[r]);
        let stop = if r2 == NONE {
            self.arm.out.len()
        } else {
            let Out::Rep { end, .. } = self.arm.out[r2 as usize] else {
                unreachable!()
            };
            end as usize
        };
        if end < stop {
            return match self.arm.out[end] {
                Out::Run(s, _) => 1 << (self.g.tok(s) & 63),
                Out::Open(k, _) | Out::Close(k) => 1 << (k & 63),
                _ => !0,
            };
        }
        if r2 == NONE {
            return 1 << k::EOF;
        }
        let Out::Rep { sep, .. } = self.arm.out[r2 as usize] else {
            unreachable!()
        };
        (if sep != 0 { 1 << (self.g.tok(sep) & 63) } else { !0 }) | self.near_rep(up, r2 as usize, true)
    }
    /// Decides which fragments need brackets to stay in one piece, as far as the tokens around them tell.
    pub(super) fn modes(&mut self) {
        const fn m(l: &[u32]) -> u64 {
            let mut r = 0;
            let mut i = 0;
            while i < l.len() {
                r |= 1 << l[i];
                i += 1;
            }
            r
        }
        const START: u64 = m(&[k::EOF, k::LC, k::RC, k::SEMI, k::FATARROW]);
        const START_ONLY: u64 = m(&[k::EOF]);
        const ARROW_ONLY: u64 = m(&[k::FATARROW]);
        const BEFORE: u64 = START | m(&[k::LP, k::LB, k::COMMA, k::EQ, k::COLON]);
        const BEHIND: u64 = m(&[k::EOF, k::RP, k::RB, k::RC, k::COMMA, k::SEMI, k::FATARROW]);
        let n = self.arm.out.len();
        for (v, x) in self.arm.vars.iter().enumerate() {
            let named = |o: &Out| match *o {
                Out::Var(w, _) => w == v as u32,
                Out::Run(..) | Out::Open(..) | Out::Close(_) | Out::Rep { .. } | Out::Crate(_) => false,
                _ => true,
            };
            if matches!(x.kind, fr::ITEM | fr::EXPR | fr::EXPR21 | fr::BLOCK | fr::TY)
                && !self.arm.out.iter().any(named)
            {
                self.arm.idle.push(v as u32);
            }
        }
        let mut up = vec![NONE; n];
        for i in 0..n {
            if let Out::Rep { end, .. } = self.arm.out[i] {
                up[i + 1..end as usize].fill(i as u32);
            }
        }
        for i in 0..n {
            let Out::Var(v, mode) = self.arm.out[i] else { continue };
            let (a, b) = (self.near(&up, i, false), self.near(&up, i, true));
            let mut m2 = mode;
            if a & !BEFORE == 0 && b & !BEHIND == 0 {
                m2 |= SAFE;
            }
            if a & START != 0 {
                m2 |= STMT;
            }
            if b != !0 && b & m(&[k::SEMI]) != 0 {
                m2 |= ENDED;
            }
            // Behind a type in a statement a `{` is no struct literal.
            if match self.arm.vars[v as usize].kind {
                fr::TY | fr::PATH => {
                    b != !0
                        && (b & m(&[k::LT, k::SHL, k::PATH]) != 0
                            || b & m(&[k::LC]) != 0 && a & m(&[k::SEMI, k::LC, k::RC]) == 0)
                }
                fr::EXPR | fr::EXPR21 | fr::LITERAL => b & m(&[k::DOT, k::LP, k::LB]) != 0,
                fr::BLOCK => b != !0 && b & m(&[k::DOT, k::LP, k::LB]) != 0,
                fr::PAT | fr::PATP => a & m(&[k::AND, k::ANDAND, k::AT, k::KW]) != 0,
                _ => false,
            } {
                m2 |= WRAP;
            }
            if b != !0 && b & m(&[k::EQEQ, k::NE, k::LT, k::GT, k::LE, k::GE]) != 0 {
                m2 |= CMP;
            }
            if self.arm.vars[v as usize].kind == fr::BLOCK
                && i > 0
                && match self.arm.out[i - 1] {
                    Out::Run(s, n) => {
                        let t = self.g.tok(s + n - 1);
                        t == kw(s::UNSAFE)
                            || t == k::COLON
                                && if n > 1 {
                                    self.g.tok(s + n - 2).kind() == k::LIFE
                                } else {
                                    i > 1
                                        && matches!(self.arm.out[i - 2], Out::Var(l, _)
                                            if self.arm.vars[l as usize].kind == fr::LIFETIME)
                                }
                    }
                    _ => false,
                }
                || self.arm.vars[v as usize].kind == fr::PATH
                    && matches!(a, START_ONLY | ARROW_ONLY)
                    && b == 1 << k::BANG
            // `$m!(..)` is a call, but not where there must be an expression
            {
                m2 |= UNFIT;
            }
            let kind = self.arm.vars[v as usize].kind;
            if matches!(kind, fr::EXPR | fr::EXPR21 | fr::LITERAL | fr::PAT | fr::PATP | fr::BLOCK)
                && self.names_attribute(i)
            {
                m2 |= UNFIT;
            }
            // As the field in `$s.$e`; a `...` ends with that token, too.
            let dots =
                i > 0 && matches!(self.arm.out[i - 1], Out::Run(s, n) if n > 1 && self.g.tok(s + n - 2) == k::DOT2);
            if a == 1 << k::DOT && !dots && matches!(kind, fr::EXPR | fr::EXPR21 | fr::LITERAL) {
                m2 |= UNFIT;
            }
            self.arm.out[i] = Out::Var(v, m2);
        }
    }
    /// Is step `i` where an attribute has its name (which may be a `ty` that is a path): right behind `#[`, or behind
    /// the condition of a `#[cfg_attr(`?
    fn names_attribute(&self, i: usize) -> bool {
        let out = &self.arm.out;
        let ends = |i: usize, t: u32| matches!(out[i], Out::Run(s, n) if self.g.tok(s + n - 1) == t);
        let opens = |i: usize, t: u32| matches!(out[i], Out::Open(k, _) if k == t.kind());
        let hash = |i: usize| ends(i, k::HASH) || ends(i, k::BANG);
        i > 1 && opens(i - 1, k::LB) && hash(i - 2)
            || i > 4
                && ends(i - 1, k::COMMA)
                && opens(i - 2, k::LP)
                && ends(i - 3, tok(k::IDENT, s::CFG_ATTR))
                && opens(i - 4, k::LB)
                && hash(i - 5)
    }
}
