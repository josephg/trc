//! Reads the rules of a macro. All that can be wrong with them by themselves is found here, as in rustc.
use super::*;

pub(super) struct Def_<'g> {
    pub(super) g: &'g G,
    pub(super) arm: Arm,
    uses: Vec<u32>,
    /// The bracket that opens what is written.
    open: u32,
}

impl Def_<'_> {
    fn new_arm() -> Arm {
        Arm {
            ops: vec![],
            out: vec![],
            rvars: vec![],
            vars: vec![],
            reps: vec![],
            nlv: 0,
            idle: vec![],
            raws: Default::default(),
        }
    }
    /// `$( .. ) sep op` at `q`, the `$`: (position after it, separator or 0, operator).
    fn rep(&self, q: u32) -> (u32, u32, u32) {
        let g = self.g;
        let op = |t| matches!(t, k::STAR | k::PLUS | odd::QUEST);
        let a = q + 1 + g.tok(q + 1).payload() + 1;
        if op(g.tok(a)) {
            return (a + 1, 0, g.tok(a));
        }
        let b = a + g.glued(a, g.tok(a)).tokens;
        if opens(g.tok(a)) || closes(g.tok(a)) || !op(g.tok(b)) {
            fail(a, "expected one of: `*`, `+`, or `?`");
        }
        if g.tok(b) == odd::QUEST {
            fail(a, "the `?` macro repetition operator does not take a separator");
        }
        (b + 1, a, g.tok(b))
    }
    fn matcher(&mut self, mut q: u32, end: u32, reps: &mut Vec<u32>) {
        let g = self.g;
        while q < end {
            let t = g.tok(q);
            // Documentation comments match nothing.
            if t == k::HASH {
                let b = q + 1 + (g.tok(q + 1) == k::BANG) as u32;
                if b + 3 < end
                    && g.tok(b).kind() == k::LB
                    && g.tok(b + 3).kind() == k::STR
                    && g.lit(g.tok(b + 3).payload())[0] == b'/'
                {
                    if let Some(Op::Frag(
                        fr::EXPR | fr::EXPR21 | fr::STMT | fr::PAT | fr::PATP | fr::PATH | fr::TY | fr::VIS,
                        _,
                    )) = self.arm.ops.last()
                    {
                        fail(q, "a fragment is followed by a documentation comment, which is not allowed");
                    }
                    q = b + 5;
                    continue;
                }
            }
            if t == odd::DOLLAR && g.tok(q + 1).kind() == k::LP {
                let (after, sep, op) = self.rep(q);
                let id = self.arm.reps.len() as u32;
                self.arm.reps.push(Rep { depth: reps.len() as u32, vars: vec![] });
                let at = self.arm.ops.len();
                self.arm.ops.push(Op::End);
                reps.push(id);
                self.matcher(q + 2, q + 1 + g.tok(q + 1).payload(), reps);
                reps.pop();
                let first = at as u32 + 1;
                if sep == 0 && self.nullable(at + 1) {
                    fail(q + 1, "repetition matches empty token tree");
                }
                if sep != 0 {
                    self.arm.ops.push(Op::Sep(g.glued(sep, norm(g.tok(sep))).is));
                    self.arm.ops.push(Op::After { first, id });
                } else {
                    self.arm.ops.push(Op::Again { first, id, once: op == odd::QUEST });
                }
                self.arm.ops[at] = Op::Seq { end: self.arm.ops.len() as u32, id, opt: op != k::PLUS };
                q = after;
            } else if t == odd::DOLLAR && q + 1 < end {
                let n = norm(g.tok(q + 1));
                if !matches!(n.kind(), k::IDENT | k::KW) || q + 1 >= end {
                    fail(q + 1, "expected identifier or `(` after `$`");
                }
                if n == kw(s::CRATE) {
                    self.arm.ops.push(Op::Tok(n));
                    q += 2;
                    continue;
                }
                let f = norm(g.tok(q + 3));
                if q + 3 >= end || g.tok(q + 2) != k::COLON || !matches!(f.kind(), k::IDENT | k::KW) {
                    fail(q, "missing fragment specifier");
                }
                if f.payload().wrapping_sub(s::FR_BLOCK) > fr::VIS || f.kind() != k::IDENT {
                    fail(q + 3, format!("invalid fragment specifier `{}`", g.name(f.payload())));
                }
                if self.arm.vars.iter().any(|v| v.sym == n.payload() && v.ctx == g.ctx(q + 1)) {
                    fail(q + 1, "duplicate matcher binding");
                }
                let mut kind = f.payload() - s::FR_BLOCK;
                // Until 2021 a `pat` had no `|` outside of brackets.
                if kind == fr::PAT
                    && !(crate::load::X0 - PTOKS as u32..crate::load::X0).contains(&q)
                    && g.edition_of(q) < "2021"
                {
                    kind = fr::PATP;
                }
                // Until 2024 an `expr` did not begin with `const` or `_`.
                if kind == fr::EXPR
                    && !(crate::load::X0 - PTOKS as u32..crate::load::X0).contains(&q)
                    && g.edition_of(q) < "2024"
                {
                    kind = fr::EXPR21;
                }
                let v = self.arm.vars.len() as u32;
                self.arm.vars.push(MVar {
                    sym: n.payload(),
                    ctx: g.ctx(q + 1),
                    kind,
                    depth: reps.len() as u32,
                    base: self.arm.nlv as u32,
                });
                self.arm.nlv += reps.len() + 1;
                for r in &*reps {
                    self.arm.reps[*r as usize].vars.push(v);
                }
                self.arm.ops.push(Op::Frag(kind, v));
                q += 4;
            } else if matches!(t.kind(), k::LP | k::LB | k::LC) {
                self.arm.ops.push(Op::Open(t.kind()));
                self.matcher(q + 1, q + t.payload(), reps);
                q += t.payload();
                self.arm.ops.push(Op::Tok(g.tok(q)));
                q += 1;
            } else if t == odd::SUFFIX {
                fail(q, "unsupported: a literal with a suffix in the pattern of a macro");
            } else {
                let Sign { is: t, tokens: n } = g.glued(q, t);
                self.arm
                    .ops
                    .push(if norm(t).kind() == k::IDENT && g.syms.raws.load(Relaxed) != 0 {
                        Op::Name(norm(t), q)
                    } else {
                        Op::Tok(if t.kind() == k::NTO { u32::MAX } else { norm(t) })
                    });
                q += n;
            }
        }
    }
    /// Can everything from step `i` on match nothing?
    fn nullable(&self, mut i: usize) -> bool {
        while i < self.arm.ops.len() {
            match self.arm.ops[i] {
                Op::Frag(fr::VIS, _) => i += 1,
                Op::Seq { end, opt, .. } => {
                    if !opt && !self.nullable_to(i + 1, end as usize) {
                        return false;
                    }
                    i = end as usize;
                }
                _ => return false,
            }
        }
        true
    }
    fn nullable_to(&self, i: usize, end: usize) -> bool {
        (i..end).all(|i| {
            matches!(
                self.arm.ops[i],
                Op::Frag(fr::VIS, _) | Op::Seq { .. } | Op::Again { .. } | Op::Sep(_) | Op::After { .. }
            )
        })
    }
    /// The variable whose name is at `q`. Names from two expansions are two variables, as with `let`.
    fn var(&self, q: u32) -> Option<u32> {
        let t = norm(self.g.tok(q));
        if !matches!(t.kind(), k::IDENT | k::KW) {
            return None;
        }
        let vars = &self.arm.vars;
        let first = vars.iter().position(|v| v.sym == t.payload())?;
        if vars[first + 1..].iter().all(|v| v.sym != t.payload()) {
            return Some(first as u32);
        }
        let ctx = self.g.ctx(q);
        vars.iter().position(|v| v.sym == t.payload() && v.ctx == ctx).map(|x| x as u32)
    }
    /// Is there anything but tokens to copy in `q..end`?
    fn plain(&self, q: u32, end: u32) -> bool {
        (q..end).all(|q| self.g.tok(q) != odd::DOLLAR && self.g.tok(q).kind() != k::NTO)
    }
    fn body(&mut self, mut q: u32, end: u32, inarg: bool, used: &mut Vec<u32>) {
        let g = self.g;
        let mut run = q;
        let q0 = q;
        macro_rules! flush {
            () => {
                if q > run {
                    self.arm.out.push(Out::Run(run, q - run));
                }
            };
        }
        while q < end {
            let t = g.tok(q);
            match t.kind() {
                k::ODD if t == odd::DOLLAR => {
                    let n = g.tok(q + 1);
                    if n.kind() == k::LP && q + 1 < end {
                        flush!();
                        let (after, sep, _) = self.rep(q);
                        let at = self.arm.out.len();
                        self.arm.out.push(Out::Crate(0));
                        let mut l = vec![];
                        self.body(q + 2, q + 1 + n.payload(), inarg, &mut l);
                        l.sort_unstable();
                        l.dedup();
                        l.retain(|v| self.arm.vars[*v as usize].depth != 0);
                        let v0 = self.arm.rvars.len() as u32;
                        self.arm.rvars.extend(&l);
                        self.arm.out[at] = Out::Rep { end: self.arm.out.len() as u32, sep, vars: (v0, l.len() as u32) };
                        used.extend(l);
                        q = after;
                        run = q;
                    } else if let (true, Some(v)) = (q + 1 < end, self.var(q + 1)) {
                        flush!();
                        let mode = if inarg {
                            INARG
                        } else {
                            misfit::mode(g, q, self.arm.vars[v as usize].kind, self.open)
                        };
                        self.arm.out.push(Out::Var(v, mode));
                        used.push(v);
                        q += 2;
                        run = q;
                    } else if n == kw(s::CRATE) && q + 1 < end {
                        flush!();
                        self.arm.out.push(Out::Crate(q + 1));
                        q += 2;
                        run = q;
                    } else if n == odd::DOLLAR && q + 1 < end {
                        flush!();
                        g.needs(q, Feature::MacroMetavarExpr);
                        run = q + 1;
                        q += 2;
                    } else if n.kind() == k::LC && q + 1 < end {
                        flush!();
                        self.metavar(q + 2, q + 1 + n.payload(), used);
                        q += n.payload() + 2;
                        run = q;
                    } else if q + 1 < end && !matches!(n.kind(), k::IDENT | k::MACID | k::KW | k::NTO) && g.own(q) {
                        fail(
                            q + 1,
                            if n.kind() == k::LB {
                                "expected `(` or `{`, found `[`"
                            } else {
                                "expected an identifier behind `$`"
                            },
                        );
                    } else {
                        q += 1;
                    }
                }
                k::NTO => {
                    flush!();
                    q += t.payload() + 1;
                    self.arm.out.push(Out::Nt(q - t.payload() - 1, q));
                    run = q;
                }
                k::LP | k::LB | k::LC => {
                    let e = q + t.payload();
                    if self.plain(q + 1, e) {
                        q = e + 1;
                        continue;
                    }
                    flush!();
                    // The arguments of a macro, or the rules of one being defined.
                    let name = |t: u32| matches!(t.kind(), k::MACID | k::IDENT) || t.kind() == k::KW;
                    let mac = q >= q0 + 2 && g.tok(q - 1) == k::BANG && name(g.tok(q - 2))
                        || q >= q0 + 3
                            && name(g.tok(q - 1))
                            && g.tok(q - 2) == k::BANG
                            && g.tok(q - 3) == tok(k::MACID, s::MACRO_RULES);
                    let at = self.arm.out.len();
                    self.arm.out.push(Out::Open(t.kind(), 0));
                    self.body(q + 1, e, inarg || mac, used);
                    self.arm.out[at] = Out::Open(t.kind(), self.arm.out.len() as u32);
                    self.arm.out.push(Out::Close(g.tok(e)));
                    q = e + 1;
                    run = q;
                }
                _ => q += 1,
            }
        }
        flush!();
    }
    /// `${..}`, with `p..end` in the braces.
    #[cold]
    fn metavar(&mut self, p: u32, end: u32, used: &mut Vec<u32>) {
        let g = self.g;
        if g.tok(p).kind() != k::IDENT || p == end {
            fail(p, "expected identifier");
        }
        let what = g.name(g.tok(p).payload());
        if g.tok(p + 1).kind() != k::LP || p + 1 == end {
            fail(p, "expected `(`");
        }
        let (mut q, e) = (p + 2, p + 1 + g.tok(p + 1).payload());
        if e + 1 != end {
            fail(e + 1, "unexpected trailing tokens");
        }
        g.needs(
            p,
            if what.starts_with("concat") {
                Feature::MacroMetavarExprConcat
            } else {
                Feature::MacroMetavarExpr
            },
        );
        let depth = |q: &mut u32| {
            if *q == e {
                return 0;
            }
            let t = g.tok(*q);
            if t.kind() == k::INTBIG {
                fail(*q, "only unsuffixes integer literals are supported in meta-variable expressions");
            }
            if t.kind() != k::INT {
                fail(*q, "meta-variable expression depth must be a literal");
            }
            *q += 1;
            t.payload()
        };
        let var = |q: &mut u32| {
            if *q == e || g.tok(*q) != odd::DOLLAR {
                fail(*q, "meta-variables within meta-variable expressions must be referenced using a dollar sign");
            }
            *q += 2;
            self.var(*q - 1)
                .unwrap_or_else(|| fail(*q - 1, "this is not a variable of the macro"))
        };
        let o = match what {
            "count" => {
                let v = var(&mut q);
                let d = if g.tok(q) == k::COMMA {
                    q += 1;
                    if q == e {
                        fail(p, "`count` followed by a comma must have an associated index indicating its depth");
                    }
                    depth(&mut q)
                } else {
                    0
                };
                used.push(v);
                Out::Count(v, d, p)
            }
            "ignore" => {
                used.push(var(&mut q));
                if q != e {
                    fail(q, "unexpected trailing tokens");
                }
                return;
            }
            "index" => Out::Index(depth(&mut q), p),
            "len" => Out::Len(depth(&mut q), p),
            "concat" | "concat_str" => {
                let mut n = 0;
                loop {
                    let t = g.tok(q);
                    if q < e && t == odd::DOLLAR {
                        used.push(var(&mut q));
                    } else if q < e
                        && (matches!(norm(t).kind(), k::IDENT | k::KW) || t.kind() == k::STR)
                        && !g.is_raw(q)
                    {
                        q += 1;
                    } else {
                        fail(q, "expected identifier or string literal");
                    }
                    n += 1;
                    if q == e {
                        break;
                    }
                    if g.tok(q) != k::COMMA {
                        fail(q, "expected comma");
                    }
                    q += 1;
                }
                if n < 2 {
                    fail(p, "`concat` must have at least two elements");
                }
                Out::Concat(p)
            }
            _ => fail(p, "unrecognized metavariable expression"),
        };
        if q != e {
            fail(q, "unexpected trailing tokens");
        }
        self.arm.out.push(o);
    }
}

/// Reads the rules between `q`, their opening bracket, and its partner.
pub fn define(g: &G, name: u32, q: u32, at: u32, depth: u32) -> Macro {
    let mut m = Macro::new(name, Native::No, depth, at);
    (m.open, m.dollar) = (
        q,
        if q < X0 && q >= X0 - PTOKS as u32 {
            g.crates[0].dollar
        } else {
            g.crate_at(q).dollar
        },
    );
    // `macro name(..) { .. }` is a rule without brackets around it.
    let new = g.tok(q - 2) == kw(s::MACRO);
    let one = new && g.tok(q).kind() == k::LP;
    let (mut p, end) = if one {
        (q, q + g.tok(q).payload() + 1)
    } else {
        (q + 1, q + g.tok(q).payload())
    };
    if p == end {
        fail(q, "macros must contain at least one rule");
    }
    while p < end {
        let mut d = Def_ { g, arm: Def_::new_arm(), uses: vec![], open: 0 };
        if !matches!(g.tok(p).kind(), k::LP | k::LB | k::LC) {
            let kind = [("attr", "macro_attr", "attributes"), ("derive", "macro_derive", "derives")]
                .into_iter()
                .find(|x| g.tok(p).kind() == k::IDENT && g.name(g.tok(p).payload()) == x.0);
            match kind {
                None => fail(p, "expected macro matcher"),
                Some(x) if g.feature(x.1) => {}
                Some(x) => fail(p, format!("`macro_rules!` {} are unstable", x.2)),
            }
            // No attribute finds such a rule, so its use is an error. `attr(..) {..} => {..}`
            p += 1;
            while p < end && g.tok(p) != k::SEMI {
                p += if opens(g.tok(p)) { g.tok(p).payload() } else { 0 } + 1;
            }
            p += 1;
            continue;
        }
        let e = p + g.tok(p).payload();
        d.matcher(p + 1, e, &mut vec![]);
        d.arm.ops.push(Op::End);
        d.check_follow(p);
        if !one && g.tok(e + 1) != k::FATARROW {
            fail(e + 1, "expected `=>`");
        }
        let b = e + 1 + !one as u32;
        if !one && b >= end || !matches!(g.tok(b).kind(), k::LP | k::LB | k::LC) {
            fail(b, "macro rhs must be delimited");
        }
        let e = b + g.tok(b).payload();
        let mut used = std::mem::take(&mut d.uses);
        d.open = b;
        d.body(b + 1, e, false, &mut used);
        d.modes();
        m.arms.push(d.arm);
        p = e + 1;
        if p < end {
            if g.tok(p) != if new { k::COMMA } else { k::SEMI } {
                fail(
                    p,
                    if new {
                        "expected `,` between macro rules"
                    } else {
                        "expected `;` between macro rules"
                    },
                );
            }
            p += 1;
        }
        for q in b + 1..e {
            let t = g.tok(q);
            if g.item_kw(q) {
                m.items = true;
            }
            if t.kind() == k::MACID {
                m.calls_named |= g.tok(q - 1) == crate::lex::odd::DOLLAR;
                if t.payload() == s::MACRO_RULES {
                    m.rules = true;
                } else if !m.calls.contains(&t.payload()) {
                    m.calls.push(t.payload());
                }
            }
        }
        if e >= X0 {
            for q in b + 1..e {
                let w = g.ctx(q);
                if !m.ctxs.contains(&w) {
                    m.ctxs.push(w);
                }
            }
        }
    }
    if m.ctxs.is_empty() {
        m.ctxs.push(None);
    }
    m
}

/// Name, opening bracket and position after the `macro_rules!` at `p`.
pub fn rules(g: &G, p: u32) -> (u32, u32, u32) {
    let n = g.tok(p + 2);
    if !matches!(n.kind(), k::IDENT) {
        fail(p + 2, "expected identifier");
    }
    if !matches!(g.tok(p + 3).kind(), k::LP | k::LB | k::LC) {
        fail(p + 3, "expected one of `(`, `[`, or `{`");
    }
    let e = p + 3 + g.tok(p + 3).payload() + 1;
    if g.tok(p + 3).kind() == k::LC {
        return (n.payload(), p + 3, e);
    }
    if g.tok(e) != k::SEMI {
        fail(e, "expected `;`");
    }
    (n.payload(), p + 3, e + 1)
}

/// The same for `macro` at `p`.
pub fn decl(g: &G, p: u32) -> (u32, u32, u32) {
    let (n, t) = (g.tok(p + 1), g.tok(p + 2));
    if n.kind() != k::IDENT {
        fail(p + 1, "expected identifier");
    }
    let e = p + 2 + t.payload() + 1;
    match t.kind() {
        k::LC => (n.payload(), p + 2, e),
        k::LP if g.tok(e).kind() == k::LC => (n.payload(), p + 2, e + g.tok(e).payload() + 1),
        k::LP => fail(e, "expected `{`"),
        _ => fail(p + 2, "expected one of `(` or `{`"),
    }
}
