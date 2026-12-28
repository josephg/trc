//! Writes the expansion: the tokens of the rule, with what the variables stand for.
use super::*;

impl<'g> X<'g> {
    /// What is beside the token at `q` of the macro's body when it is written; see also `expand_marked`.
    fn own(&self, m: &Macro, q: u32) -> Side {
        let nth = match m.ctxs.len() {
            0 => return Side::place(q),
            1 => 0,
            _ => {
                let c = self.g.ctx(q);
                m.ctxs.iter().position(|x| *x == c).unwrap()
            }
        };
        Side {
            origin: Origin::Body(Context(self.start + 2 * nth as u32)),
            is_raw: self.g.is_raw(q),
        }
    }
    pub(super) fn write(&mut self, m: &Macro, arm: &Arm, mut i: usize, end: usize) {
        while i < end {
            match arm.out[i] {
                Out::Run(s, n) => {
                    self.need(n);
                    self.meet(self.g.tok(s));
                    if m.ctxs.len() == 1 {
                        let side = Side::body(Context(self.start));
                        self.set_all(s, n, |_| side);
                        if self.g.syms.raws.load(Relaxed) != 0 {
                            for q in arm.raws(self.g).iter().filter(|q| (s..s + n).contains(q)) {
                                let at = self.pos - (s + n - q);
                                self.g.side.set(at as usize, Side { is_raw: true, ..side }.pack());
                            }
                        }
                    } else {
                        for j in 0..n {
                            self.set(self.pos + j, self.g.tok(s + j), self.own(m, s + j));
                        }
                        if self.lines {
                            self.came(self.pos, s, n);
                        }
                        self.pos += n;
                    }
                }
                Out::Open(k, j) => {
                    let at = self.pos - self.start;
                    self.own1(k);
                    let j = j as usize;
                    self.write(m, arm, i + 1, j);
                    let Out::Close(t) = arm.out[j] else { unreachable!() };
                    self.close(at, t);
                    if self.lines {
                        // Where the brackets are in the macro, what is in them tells.
                        let q = match arm.out[i + 1] {
                            Out::Run(s, _) | Out::Nt(s, _) => s - 1,
                            Out::Crate(q) => q - 2,
                            _ => 0,
                        };
                        if opens(self.g.tok(q)) {
                            self.came(self.start + at, q, 1);
                            self.came(self.pos - 1, q + self.g.tok(q).payload(), 1);
                        }
                    }
                    i = j;
                }
                Out::Close(_) => unreachable!(),
                Out::Crate(q) => {
                    self.need(1);
                    let c = self.own(m, q);
                    self.push(kw(m.dollar), c);
                    if self.lines {
                        self.came(self.pos - 1, q - 1, 1);
                    }
                }
                Out::Nt(s, e) => {
                    self.flat(s, e, Some(m));
                }
                Out::Count(v, d, q) => {
                    let x = &arm.vars[v as usize];
                    let (l, n) = self.at[v as usize];
                    if l == x.depth {
                        fail(q, "`count` can not be placed inside the innermost repetition");
                    }
                    // As deep as it goes through the first ones.
                    let (mut top, mut i) = (l, n);
                    while top + 1 < x.depth {
                        let (s, c) = self.lv[(x.base + top) as usize][i as usize];
                        if c == 0 {
                            break;
                        }
                        i = s;
                        top += 1;
                    }
                    if d > top - l {
                        fail(
                            q,
                            format!(
                                "depth parameter of meta-variable expression `count` must be less than {}",
                                top - l + 1
                            ),
                        );
                    }
                    let (mut s, mut c) = self.lv[(x.base + l) as usize][n as usize];
                    for l in l + 1..x.depth - d {
                        let l = &self.lv[(x.base + l) as usize][s as usize..(s + c) as usize];
                        (s, c) = (l.first().map_or(0, |x| x.0), l.iter().map(|x| x.1).sum());
                    }
                    self.number(m, q, c);
                }
                Out::Index(d, q) | Out::Len(d, q) => {
                    let n = self.reps.len() as u32;
                    let len = matches!(arm.out[i], Out::Len(..));
                    if d >= n {
                        let what = if len { "len" } else { "index" };
                        fail(
                            q,
                            if n == 0 {
                                format!(
                                    "meta-variable expression `{what}` with depth parameter must be called inside \
                                    of a macro repetition"
                                )
                            } else {
                                format!("depth parameter of meta-variable expression `{what}` must be less than {n}")
                            },
                        );
                    }
                    let r = self.reps[(n - 1 - d) as usize];
                    self.number(m, q, if len { r.1 } else { r.0 });
                }
                Out::Concat(q) => self.concat(m, arm, q),
                Out::Var(v, mode) => {
                    let x = &arm.vars[v as usize];
                    let (l, n) = self.at[v as usize];
                    if l != x.depth {
                        fail(
                            self.spot(m, arm, i),
                            format!("variable `{}` is still repeating at this depth", self.g.name(x.sym)),
                        );
                    }
                    let (a, b) = self.lv[(x.base + l) as usize][n as usize];
                    if mode & UNFIT != 0 && mode & INARG == 0 {
                        // At the start it depends on what the call is.
                        if i == 0 && x.kind == fr::PATH {
                            self.unfit = (self.pos, self.spot(m, arm, i), x.kind);
                        } else {
                            let q = self.spot(m, arm, i);
                            let known = if self.g.tok(q) == odd::DOLLAR {
                                misfit::why(self.g, q, x.kind)
                            } else {
                                None
                            };
                            fail(
                                q,
                                known.unwrap_or_else(|| {
                                    format!("cannot use a `{}` macro fragment here", self.g.frag_name(x.kind))
                                }),
                            );
                        }
                    }
                    if mode & TRAITPOS != 0
                        && mode & INARG == 0
                        && !matches!(
                            self.g.tok(a).kind(),
                            k::IDENT | k::KW | k::PATH | k::LT | k::SHL | k::NTO | k::MACID
                        )
                    {
                        fail(self.spot(m, arm, i), "expected identifier, found metavariable");
                    }
                    if mode & CMP != 0 && mode & INARG == 0 && matches!(x.kind, fr::EXPR | fr::EXPR21) {
                        let mut sk = skim(self.g);
                        sk.expr(a, false);
                        if sk.cmp {
                            fail(a, "comparison operators cannot be chained");
                        }
                    }
                    // A statement is no expression, also if it is made of one.
                    if x.kind == fr::STMT && i == 0 && mode & INARG == 0 {
                        self.unfit = (self.pos, self.spot(m, arm, i), x.kind);
                    }
                    self.fragment(a, b, x.kind, mode);
                    // What is a statement ends with it, also without a `;`. An expression that is the last one may be
                    // the value of the block.
                    if x.kind == fr::STMT && mode & INARG == 0 {
                        let next = arm.out.get(i + 1);
                        let more = matches!(next, Some(o) if !matches!(o, Out::Close(_)))
                            && !(a..b)
                                .rev()
                                .find(|q| self.g.tok(*q).kind() != k::NTC)
                                .is_some_and(|q| matches!(self.g.tok(q).kind(), k::RC | k::SEMI));
                        if (more || self.is_let(a))
                            && !matches!(next, Some(Out::Run(q, _)) if self.g.tok(*q) == k::SEMI)
                        {
                            self.own1(k::SEMI);
                        }
                    }
                }
                Out::Rep { end, sep, vars } => {
                    let l = &arm.rvars[vars.0 as usize..(vars.0 + vars.1) as usize];
                    let mut n = NONE;
                    let mut old = Vec::with_capacity(l.len());
                    for &v in l {
                        let (lv, j) = self.at[v as usize];
                        let x = &arm.vars[v as usize];
                        if lv == x.depth {
                            continue;
                        }
                        let (s, c) = self.lv[(x.base + lv) as usize][j as usize];
                        if n != NONE && n != c {
                            fail(
                                self.spot(m, arm, i),
                                format!(
                                    "meta-variable `{}` repeats {c} times, but another repeats {n} times",
                                    self.g.name(x.sym)
                                ),
                            );
                        }
                        n = c;
                        old.push((v, (lv, j), s));
                    }
                    if n == NONE {
                        fail(
                            self.spot(m, arm, i),
                            "attempted to repeat an expression containing no syntax variables \
                            matched as repeating at this depth",
                        );
                    }
                    for j in 0..n {
                        if j != 0 && sep != 0 {
                            let n = self.g.glued(sep, self.g.tok(sep)).tokens;
                            for sep in sep..sep + n {
                                self.need(1);
                                let c = self.own(m, sep);
                                self.meet(self.g.tok(sep));
                                self.push(norm(self.g.tok(sep)), c);
                            }
                        }
                        for &(v, (lv, _), s) in &old {
                            self.at[v as usize] = (lv + 1, s + j);
                        }
                        self.reps.push((j, n));
                        self.write(m, arm, i + 1, end as usize);
                        self.reps.pop();
                    }
                    for (v, o, _) in old {
                        self.at[v as usize] = o;
                    }
                    i = end as usize;
                    continue;
                }
            }
            i += 1;
        }
    }
    /// Where the variable or the repetition `i` of a rule of `m` is written.
    #[cold]
    fn spot(&self, m: &Macro, arm: &Arm, i: usize) -> u32 {
        let (g, call) = (self.g, self.g.tok(self.start));
        let Some(k) = m.arms.iter().position(|a| std::ptr::eq(a, arm)) else {
            return call;
        };
        let mut p = m.open + 1;
        let end = |q: u32| q + g.tok(q).payload() + 1;
        for _ in 0..k {
            p = end(end(p) + 1) + 1;
        }
        p = end(p) + 1;
        if m.open == 0 || g.tok(p - 1) != k::FATARROW {
            return call;
        }
        let reps = matches!(arm.out[i], Out::Rep { .. });
        let nth = arm.out[..i]
            .iter()
            .filter(|o| matches!(o, Out::Rep { .. }) == reps && matches!(o, Out::Rep { .. } | Out::Var(..)))
            .count();
        let is = |q: &u32| {
            g.tok(*q) == odd::DOLLAR
                && if reps {
                    g.tok(q + 1).kind() == k::LP
                } else {
                    arm.vars.iter().any(|v| v.sym == norm(g.tok(q + 1)) >> 6)
                }
        };
        (p..end(p)).filter(is).nth(nth).unwrap_or(call)
    }
    fn number(&mut self, m: &Macro, q: u32, n: u32) {
        self.need(1);
        let c = self.own(m, q);
        self.push(tok(k::INT, n), c);
    }
    /// `${concat(..)}` and `${concat_str(..)}`, whose name is at `p`.
    #[cold]
    fn concat(&mut self, m: &Macro, arm: &Arm, p: u32) {
        let g = self.g;
        let (mut q, e) = (p + 2, p + 1 + g.tok(p + 1).payload());
        let mut b: Vec<u8> = vec![];
        while q < e {
            let (mut t, var) = (g.tok(q), g.tok(q) == odd::DOLLAR);
            if var {
                q += 1;
                let v = arm.vars.iter().position(|v| v.sym == norm(g.tok(q)) >> 6).unwrap();
                let x = &arm.vars[v];
                let (l, n) = self.at[v];
                if l != x.depth {
                    fail(q, "`${concat(...)}` variable is still repeating at this depth");
                }
                let (a, z) = self.lv[(x.base + l) as usize][n as usize];
                t = g.tok(a);
                if matches!(t.kind(), k::IDENT | k::KW) && g.is_raw(a) {
                    fail(q, "`${concat(..)}` currently does not support raw identifiers");
                }
                // Invisible brackets around a literal.
                if t.kind() == k::NTO && t.payload() == 2 {
                    t = g.tok(a + 1);
                } else if z != a + 1 {
                    t = k::EOF;
                }
                if !matches!(x.kind, fr::IDENT | fr::LITERAL | fr::TT)
                    || matches!(t.kind(), k::INT | k::INTBIG | k::FLOAT) && x.kind == fr::TT
                {
                    t = k::EOF;
                }
            }
            match t.kind() {
                k::STR => b.extend(str_bytes(g.lit(t.payload()), 0)),
                k::IDENT | k::KW | k::MACID => b.extend(g.name(t.payload()).as_bytes()),
                k::INT if var => b.extend(t.payload().to_string().bytes()),
                k::INTBIG if var => {
                    let l = g.lit(t.payload());
                    let l = &l[..l.iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count()];
                    if int_lit(&g.src, *g.syms.names.row(t.payload() as usize) as usize).is_some_and(|x| x.1 != 0) {
                        fail(q, "integer metavariables of `${concat(..)}` must not be suffixed");
                    }
                    b.extend(l);
                }
                k::FLOAT => fail(q, "floats are not supported as metavariables of `${concat(..)}`"),
                _ => fail(q, "metavariables of `${concat(..)}` must be of type `ident`, `literal` or `tt`"),
            }
            q += 2;
        }
        let t = if g.name(g.tok(p).payload()) == "concat_str" {
            tok(k::STR, g.new_str(&b))
        } else {
            let s = String::from_utf8_lossy(&b).into_owned();
            let Some(sym) = g.new_name(&s) else {
                fail(p, format!("`${{concat(..)}}` is not generating a valid identifier: `{s}`"))
            };
            tok(if sym < NKW { k::KW } else { k::IDENT }, sym)
        };
        self.need(1);
        let c = self.own(m, p);
        self.push(t, c);
    }
    /// Closes the bracket written at `start + at`.
    pub(super) fn close(&mut self, at: u32, t: u32) {
        self.own1(t);
        let o = self.start + at;
        self.g.toks.set(o as usize, self.g.tok(o) & 63 | (self.pos - 1 - o) << 6);
    }
    /// Token `t` is about to be written: does it make the one before the name of a macro?
    #[inline]
    fn meet(&mut self, t: u32) {
        if t == k::BANG && self.pos > self.start {
            let last = self.g.tok(self.pos - 1);
            if last & 63 == k::IDENT {
                self.g.toks.set(self.pos as usize - 1, last + (k::MACID - k::IDENT));
            }
        }
    }
    fn copy(&mut self, s: u32, e: u32) {
        let n = e - s;
        self.need(n);
        let g = self.g;
        if n == 1 {
            let t = g.tok(s);
            self.meet(t);
            self.set(self.pos, norm(t), self.from(s));
            if self.lines {
                self.came(self.pos, s, 1);
            }
            self.pos += 1;
            return;
        }
        self.meet(if n == 0 { 0 } else { g.tok(s) });
        if s < X0 || self.marks {
            self.set_all(s, n, |i| Side::place(s + i));
        } else {
            self.set_all(s, n, |i| g.side_of(s + i));
        }
    }
    fn wrapped(&mut self, s: u32, e: u32, kind: u32) {
        let at = self.pos - self.start;
        self.own1(k::NTO);
        self.copy(s, e);
        self.close(at, tok(k::NTC, kind));
    }
    /// What a fragment that ends within a `>>` has of it.
    fn ends(&mut self, b: u32) {
        let e = b & !(HALF | BOTH);
        let w = self.from(e);
        for _ in 0..1 + (b & BOTH != 0) as u32 {
            self.push(k::GT, w);
        }
    }
    fn fragment(&mut self, a: u32, b: u32, kind: u32, mode: u32) {
        let g = self.g;
        let (s, e) = (a & !(HALF | BOTH), b & !(HALF | BOTH));
        if a & HALF != 0 {
            let w = self.from(s);
            return self.push(
                match g.tok(s) {
                    k::GE => k::EQ,
                    k::SHREQ if a & BOTH == 0 => k::GE,
                    k::SHREQ => k::EQ,
                    _ => k::GT,
                },
                w,
            );
        }
        if b & HALF != 0 {
            // It ends in the middle of a `>>`.
            if mode & INARG != 0 {
                let at = self.pos - self.start;
                self.own1(k::NTO);
                self.copy(s, e);
                self.ends(b);
                self.close(at, tok(k::NTC, kind));
            } else {
                if s >= X0 {
                    self.flat(s, e, None);
                } else {
                    self.copy(s, e);
                }
                self.ends(b);
            }
            return;
        }
        let raw = matches!(kind, fr::TT | fr::IDENT | fr::LIFETIME);
        let whole = |x: u32| s < e && g.tok(s).kind() == x && s + g.tok(s).payload() + 1 == e;
        if mode & INARG != 0 {
            return if raw || whole(k::NTO) {
                self.copy(s, e)
            } else {
                self.wrapped(
                    s,
                    e,
                    if kind == fr::EXPR21 {
                        fr::EXPR
                    } else if kind == fr::PATP {
                        fr::PAT
                    } else {
                        kind
                    },
                )
            };
        }
        if !raw && self.pos > self.start && g.tok(self.pos - 1) == k::DOT {
            fail(s, format!("unexpected token: `{}` metavariable", self.g.frag_name(kind)));
        }
        // `$a;` with a macro call in it is one as a statement, which may make several.
        if mode & (STMT | ENDED) == STMT | ENDED && matches!(kind, fr::EXPR | fr::EXPR21) {
            let (mut a, mut b) = (s, e);
            while a < b && g.tok(a).kind() == k::NTO && a + g.tok(a).payload() + 1 == b {
                a += 1;
                b -= 1;
            }
            if self.is_call(a, b) {
                return if a >= X0 {
                    self.flat(a, b, None)
                } else {
                    self.copy(a, b)
                };
            }
        }
        if s >= X0 && (s..e).any(|q| g.tok(q).kind() == k::NTO) {
            if mode & NAMED != 0 {
                let (mut a, mut b) = (s, e);
                while a < b && g.tok(a).kind() == k::NTO && a + g.tok(a).payload() + 1 == b {
                    a += 1;
                    b -= 1;
                }
                if b == a + 1 && g.tok(a).kind() == k::IDENT {
                    return self.wrapped(a, b, kind);
                }
            }
            if whole(k::NTO) && (mode & WRAP != 0 || self.open_end(e, kind)) {
                return self.copy(s, e);
            }
            if raw || whole(k::NTO) {
                return self.flat(s, e, None);
            }
            let w = self.needs(s, e, kind, mode);
            if !w {
                return self.flat(s, e, None);
            }
            let at = self.pos - self.start;
            self.own1(k::NTO);
            self.flat(s, e, None);
            return self.close(at, tok(k::NTC, kind));
        }
        if mode & NAMED != 0 && e == s + 1 && g.tok(s).kind() == k::IDENT {
            return self.wrapped(s, e, kind);
        }
        if kind == fr::PATH
            && s + 1 < e
            && (s..e - 1).any(|q| g.tok(q).kind() == k::IDENT && matches!(g.tok(q + 1), k::LT | k::SHL))
        {
            return self.turbo(s, e);
        }
        if raw || !self.needs(s, e, kind, mode) {
            self.copy(s, e)
        } else {
            self.wrapped(s, e, kind)
        }
    }
    /// A `path` where it is used: `P<u8>::new` may be a value, so it is written as `P::<u8>::new`, which is the same
    /// everywhere.
    #[cold]
    fn turbo(&mut self, mut s: u32, e: u32) {
        let g = self.g;
        while s < e {
            let next =
                (s..e).find(|q| g.tok(*q).kind() == k::IDENT && *q + 1 < e && matches!(g.tok(*q + 1), k::LT | k::SHL));
            let Some(q) = next else { return self.copy(s, e) };
            let end = g.skip_angles(q + 1).min(e);
            self.copy(s, q + 1);
            self.own1(k::PATH);
            self.copy(q + 1, end);
            s = end;
        }
    }
    /// Is the statement at `q` a `let`?
    fn is_let(&self, mut q: u32) -> bool {
        while self.g.tok(q).kind() == k::NTO {
            q += 1;
        }
        if self.g.tok(q) == k::HASH {
            q = crate::collect::attrs(self.g, q).0;
        }
        self.g.tok(q) == kw(s::LET)
    }
    /// Is `q..e` a macro call and nothing else?
    fn is_call(&self, mut q: u32, e: u32) -> bool {
        let g = self.g;
        while q < e && matches!(g.tok(q).kind(), k::IDENT | k::KW | k::PATH) {
            q += 1;
        }
        q + 2 < e
            && g.tok(q).kind() == k::MACID
            && g.tok(q + 1) == k::BANG
            && matches!(g.tok(q + 2).kind(), k::LP | k::LB | k::LC)
            && q + 3 + g.tok(q + 2).payload() == e
    }
    /// Must this fragment, no longer an argument of a macro, stay in invisible brackets? Would the fragment that ends
    /// at `e` take in what is behind it: `0..`, `return`, `break 'a`, for instance the block in `for i in $e {}`? A
    /// lone `..` also says by its brackets whether it is a pattern.
    #[inline]
    fn open_end(&self, mut e: u32, kind: u32) -> bool {
        if !matches!(kind, fr::EXPR | fr::EXPR21 | fr::PAT | fr::PATP) {
            return false;
        }
        while self.g.tok(e - 1).kind() == k::NTC {
            e -= 1;
        }
        // `x @ $p` can only be a pattern.
        if self.pos > self.start && self.g.tok(self.pos - 1) == k::AT {
            return false;
        }
        let t = self.g.tok(e - 1);
        t == k::DOT2 || t == kw(s::RETURN) || t == kw(s::BREAK) || t.kind() == k::LIFE
    }
    fn needs(&self, s: u32, e: u32, kind: u32, mode: u32) -> bool {
        let g = self.g;
        let t = g.tok(s);
        if self.open_end(e, kind) {
            return true;
        }
        match kind {
            fr::EXPR | fr::EXPR21 | fr::LITERAL => {
                if t.kind() == k::LC && mode & (WRAP | STMT) == WRAP | STMT {
                    return true;
                }
                if e == s + 1 || matches!(t.kind(), k::LP | k::LB | k::NTO) && s + t.payload() + 1 == e {
                    return false;
                }
                if e == s + 2 && t.kind() == k::MINUS {
                    return mode & WRAP != 0;
                }
                // A call of a macro may stand where a pattern is read, and what was matched as an expression is only
                // one if it makes a literal.
                if mode & (SAFE | STMT) == SAFE {
                    return matches!(t.kind(), k::MACID | k::IDENT | k::KW | k::PATH) && self.is_call(s, e);
                }
                if t.kind() == k::NTO {
                    let mut q = s;
                    while g.tok(q).kind() == k::NTO {
                        q += 1;
                    }
                    if blocklike(g.tok(q)) {
                        return true;
                    }
                }
                if mode & STMT != 0 {
                    // `m! {..}` would be a statement by itself, and what it makes statements.
                    let mut q = s;
                    while q < e && matches!(g.tok(q).kind(), k::IDENT | k::KW | k::PATH) {
                        q += 1;
                    }
                    if q + 2 < e && g.tok(q).kind() == k::MACID && g.tok(q + 2).kind() == k::LC {
                        return true;
                    }
                }
                if blocklike(t) && mode & STMT != 0 {
                    return skim(g).block_like(s) != e;
                }
                mode & SAFE == 0
            }
            // Behind `&` and `*`, `dyn A + B` is no type by itself.
            fr::TY if t == kw(s::DYN) => mode & WRAP != 0 || (s..e).any(|q| g.tok(q) == k::PLUS),
            fr::TY | fr::PATH => mode & WRAP != 0,
            fr::BLOCK => mode & (WRAP | STMT) == WRAP | STMT,
            fr::PAT | fr::PATP => {
                mode & WRAP != 0 && {
                    let mut q = s;
                    loop {
                        if q >= e {
                            break false;
                        }
                        let t = g.tok(q);
                        if t == k::OR {
                            break true;
                        }
                        q += if opens(t) { t.payload() } else { 0 } + 1;
                    }
                }
            }
            _ => false,
        }
    }
    /// Copies tokens that are no longer arguments of a macro and have invisible brackets among them: of those, only the
    /// ones that are needed stay. `m`: the tokens are from the body of this macro.
    pub(super) fn flat(&mut self, s: u32, e: u32, m: Option<&Macro>) {
        let g = self.g;
        let mut q = s;
        while q < e {
            let t = g.tok(q);
            self.need(1);
            let w = match m {
                Some(m) => self.own(m, q),
                None => self.from(q),
            };
            if !opens(t) {
                self.meet(t);
                let keep = t.kind() == k::MACID && g.tok(q + 1) == k::BANG && q + 1 < e;
                self.push(if keep { t } else { norm(t) }, w);
                if self.lines {
                    self.came(self.pos - 1, q, 1);
                }
                q += 1;
                continue;
            }
            let c = q + t.payload();
            if t.kind() == k::NTO {
                let kind = g.tok(c).payload();
                let u = g.tok(c + 1);
                let mode = if match kind {
                    fr::TY | fr::PATH => {
                        matches!(u, k::LT | k::SHL | k::PATH)
                            || u.kind() == k::LC && !(q > s && matches!(g.tok(q - 1).kind(), k::SEMI | k::LC | k::RC))
                    }
                    fr::PAT => q > s && matches!(g.tok(q - 1), k::AND | k::ANDAND | k::AT),
                    _ => matches!(u.kind(), k::DOT | k::LP | k::LB),
                } {
                    WRAP
                } else {
                    0
                };
                if !self.needs(q + 1, c, kind, mode) {
                    self.flat(q + 1, c, m);
                    q = c + 1;
                    continue;
                }
            } else if q >= s + 2 && g.tok(q - 1) == k::BANG && g.tok(q - 2).kind() == k::MACID && m.is_none() {
                self.copy(q, c + 1);
                q = c + 1;
                continue;
            }
            let at = self.pos - self.start;
            self.push(t.kind(), w);
            if self.lines {
                self.came(self.pos - 1, q, 1);
            }
            if t.kind() != k::NTO && q >= s + 2 && g.tok(q - 1) == k::BANG && g.tok(q - 2).kind() == k::MACID {
                for j in q + 1..c {
                    self.need(1);
                    let w = self.own(m.unwrap(), j);
                    self.push(g.tok(j), w);
                    if self.lines {
                        self.came(self.pos - 1, j, 1);
                    }
                }
            } else {
                self.flat(q + 1, c, m);
            }
            self.close(at, g.tok(c));
            // It is from there too: `stringify!` asks for the space behind it.
            if m.is_none() {
                self.set(self.pos - 1, g.tok(c), self.from(c));
            }
            if self.lines {
                self.came(self.pos - 1, c, 1);
            }
            q = c + 1;
        }
    }
}
