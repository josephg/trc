//! Output tree and a rustfmt-like printer. All strings are leaked: the process is short-lived.

pub type S = &'static str;

pub fn leak(s: String) -> S {
    Box::leak(s.into_boxed_str())
}

#[derive(Clone, Debug)]
pub enum E {
    /// Path or literal.
    A(S),
    Call(S, Vec<E>),
    M(Box<E>, S, Vec<E>),
    F(Box<E>, S),
    I(Box<E>, Box<E>),
    /// `base[a..b]`, inclusive if the flag is set.
    R(Box<E>, Option<Box<E>>, Option<Box<E>>, bool),
    B(S, Box<E>, Box<E>),
    /// Prefix operator: `-`, `!`, `*`, `&`, `&mut `.
    U(S, Box<E>),
    C(Box<E>, S),
    SL(S, Vec<(S, E)>, Option<Box<E>>),
    T(Vec<E>),
    Arr(Vec<E>),
    Rep(Box<E>, S),
    If(Box<E>, Block, Option<Box<E>>),
    /// `let pat = e`, only as the condition of `If` and `While`.
    Let(S, Box<E>),
    Match(Box<E>, Vec<Arm>),
    Blk(Block),
    Unsafe(Block),
    Loop(S, Block),
    While(S, Box<E>, Block),
    For(S, S, Box<E>, Box<E>, bool, Block),
    Ret(Option<Box<E>>),
    Brk(S, Option<Box<E>>),
    Cont(S),
    /// Parameters with their bars, and the body.
    Clo(S, Box<E>),
    /// `lhs op rhs` for `=` and `op=`.
    Asg(S, Box<E>, Box<E>),
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub pat: S,
    pub guard: Option<E>,
    pub body: E,
}

#[derive(Clone, Debug, Default)]
pub struct Block {
    pub stmts: Vec<St>,
    pub tail: Option<Box<E>>,
}

#[derive(Clone, Debug)]
pub enum St {
    Let(S, Option<S>, Option<E>),
    Ex(E, bool),
    Com(S),
    Blank,
}

/// The brackets of a call: `name![` calls a macro with square ones.
fn brackets(f: S) -> (S, char, char) {
    match f.strip_suffix('[') {
        Some(f) => (f, '[', ']'),
        None => (f, '(', ')'),
    }
}

impl E {
    pub fn bx(self) -> Box<E> {
        Box::new(self)
    }
    pub fn block_like(&self) -> bool {
        matches!(self, E::If(..) | E::Match(..) | E::Blk(_) | E::Unsafe(_) | E::Loop(..) | E::While(..) | E::For(..))
    }
}

pub fn blk1(tail: E) -> Block {
    Block { stmts: vec![], tail: Some(tail.bx()) }
}

const WIDTH: usize = 100;

fn bin_prec(op: S) -> u8 {
    match op {
        "*" | "/" | "%" => 16,
        "+" | "-" => 15,
        "<<" | ">>" => 14,
        "&" => 13,
        "^" => 12,
        "|" => 11,
        "&&" => 9,
        "||" => 8,
        _ => 10,
    }
}

fn prec(e: &E) -> u8 {
    match e {
        E::B(op, ..) => bin_prec(op),
        E::U(..) => 18,
        E::C(..) => 17,
        E::Ret(_) | E::Brk(..) | E::Cont(_) | E::Asg(..) | E::Let(..) | E::Clo(..) => 0,
        // As operands, block-like expressions are always parenthesised.
        _ if e.block_like() => 0,
        _ => 20,
    }
}

/// Whether the printed form ends in `as Type`, after which `<` and `<<` would be misparsed.
fn ends_in_type(e: &E) -> bool {
    match e {
        E::C(..) => true,
        E::B(op, _, r) => prec(r) > bin_prec(op) && ends_in_type(r),
        _ => false,
    }
}

fn exposes_struct_lit(e: &E) -> bool {
    match e {
        E::SL(..) => true,
        E::B(_, a, b) => exposes_struct_lit(a) || exposes_struct_lit(b),
        E::U(_, a) | E::C(a, _) | E::M(a, ..) | E::F(a, _) | E::I(a, _) | E::R(a, ..) => exposes_struct_lit(a),
        _ => false,
    }
}

pub struct Printer<'a> {
    pub out: &'a mut String,
}

impl Printer<'_> {
    /// `&&` and `||` after `if let p =` would be let chains.
    fn let_prec(x: &E) -> u8 {
        if exposes_struct_lit(x) {
            21
        } else if matches!(x, E::B(..)) {
            10
        } else {
            0
        }
    }
    fn nl(&mut self, ind: usize) {
        self.out.push('\n');
        const SP: &str = "                                                                                ";
        let mut n = ind;
        while n > SP.len() {
            self.out.push_str(SP);
            n -= SP.len();
        }
        self.out.push_str(&SP[..n]);
    }
    fn col(&self) -> usize {
        let b = self.out.as_bytes();
        // Lines are short, so scanning back is cheap.
        b.iter().rev().take_while(|&&c| c != b'\n').count()
    }

    fn list(&mut self, v: &[E], lim: usize) -> bool {
        for (i, a) in v.iter().enumerate() {
            if i > 0 {
                self.out.push_str(", ");
            }
            if !self.flat(a, lim) {
                return false;
            }
        }
        true
    }
    fn sub(&mut self, e: &E, min: u8, lim: usize) -> bool {
        if prec(e) < min {
            self.out.push('(');
            let r = self.flat(e, lim);
            self.out.push(')');
            r
        } else {
            self.flat(e, lim)
        }
    }
    /// Prints on one line; false (with partial output) if impossible or past byte `lim` of the output.
    fn flat(&mut self, e: &E, lim: usize) -> bool {
        if self.out.len() > lim {
            return false;
        }
        let ok = match e {
            E::A(s) => {
                self.out.push_str(s);
                true
            }
            E::Call(f, a) => {
                let (f, open, close) = brackets(f);
                self.out.push_str(f);
                self.out.push(open);
                let from = self.out.len();
                let r = self.list(a, lim) && self.out.len() - from <= 60;
                self.out.push(close);
                r
            }
            E::M(r, m, a) => {
                let from = self.out.len();
                let chain = matches!(**r, E::M(..));
                let ok = self.sub(r, 19, lim);
                self.out.push('.');
                self.out.push_str(m);
                self.out.push('(');
                let r = ok && self.list(a, lim);
                self.out.push(')');
                r && (!chain || self.out.len() - from <= 60)
            }
            E::F(r, f) => {
                let r = self.sub(r, 19, lim);
                self.out.push('.');
                self.out.push_str(f);
                r
            }
            E::I(a, i) => {
                let r = self.sub(a, 19, lim);
                self.out.push('[');
                let r = r && self.flat(i, lim);
                self.out.push(']');
                r
            }
            E::R(a, lo, hi, incl) => {
                let mut r = self.sub(a, 19, lim);
                self.out.push('[');
                if let Some(x) = lo {
                    r = r && self.flat(x, lim);
                }
                self.out.push_str(if *incl { "..=" } else { ".." });
                if let Some(x) = hi {
                    r = r && self.flat(x, lim);
                }
                self.out.push(']');
                r
            }
            E::B(op, a, b) => {
                let p = bin_prec(op);
                let lp = if p == 10 { 11 } else { p };
                let lparen = prec(a) < lp || ((*op == "<" || *op == "<<") && ends_in_type(a));
                let r = self.sub(a, if lparen { 21 } else { 0 }, lim);
                self.out.push(' ');
                self.out.push_str(op);
                self.out.push(' ');
                r && self.sub(b, p + 1, lim)
            }
            E::U(op, a) => {
                self.out.push_str(op);
                self.sub(a, 18, lim)
            }
            E::C(a, t) => {
                let r = self.sub(a, 17, lim);
                self.out.push_str(" as ");
                self.out.push_str(t);
                r
            }
            E::SL(p, f, base) => {
                self.out.push_str(p);
                if f.is_empty() && base.is_none() {
                    self.out.push_str(" {}");
                    return true;
                }
                self.out.push_str(" { ");
                let from = self.out.len();
                let mut r = true;
                for (i, (n, x)) in f.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str(", ");
                    }
                    r = r && self.field(n, x, |p, x| p.flat(x, lim));
                }
                if let Some(b) = base {
                    self.out.push_str(if f.is_empty() { ".." } else { ", .." });
                    r = r && self.flat(b, lim);
                }
                r = r && self.out.len() - from <= 18;
                self.out.push_str(" }");
                r
            }
            E::T(v) => {
                self.out.push('(');
                let r = self.list(v, lim);
                self.out.push_str(if v.len() == 1 { ",)" } else { ")" });
                r
            }
            E::Arr(v) => {
                self.out.push('[');
                let r = self.list(v, lim);
                self.out.push(']');
                r
            }
            E::Rep(x, n) => {
                self.out.push('[');
                let r = self.flat(x, lim);
                self.out.push_str("; ");
                self.out.push_str(n);
                self.out.push(']');
                r
            }
            E::If(c, t, Some(f)) => {
                let from = self.out.len();
                let (Some(a), E::Blk(Block { stmts, tail: Some(b) })) = (&t.tail, &**f) else { return false };
                if !t.stmts.is_empty() || !stmts.is_empty() || matches!(**c, E::Let(..)) {
                    return false;
                }
                self.out.push_str("if ");
                let mut r = self.cond(c, lim);
                self.out.push_str(" { ");
                r = r && self.flat(a, lim);
                self.out.push_str(" } else { ");
                r = r && self.flat(b, lim);
                self.out.push_str(" }");
                r && self.out.len() - from <= 50
            }
            E::Unsafe(b) | E::Blk(b) => {
                let (true, Some(t)) = (b.stmts.is_empty(), &b.tail) else { return false };
                self.out.push_str(if matches!(e, E::Unsafe(_)) { "unsafe { " } else { "{ " });
                let r = self.flat(t, lim);
                self.out.push_str(" }");
                r
            }
            E::Let(p, x) => {
                self.out.push_str("let ");
                self.out.push_str(p);
                self.out.push_str(" = ");
                self.sub(x, Self::let_prec(x), lim)
            }
            E::Ret(x) => {
                self.out.push_str("return");
                x.as_ref().map_or(true, |x| {
                    self.out.push(' ');
                    self.flat(x, lim)
                })
            }
            E::Brk(l, x) => {
                self.out.push_str("break");
                if !l.is_empty() {
                    self.out.push(' ');
                    self.out.push_str(l);
                }
                x.as_ref().map_or(true, |x| {
                    self.out.push(' ');
                    self.flat(x, lim)
                })
            }
            E::Cont(l) => {
                self.out.push_str("continue");
                if !l.is_empty() {
                    self.out.push(' ');
                    self.out.push_str(l);
                }
                true
            }
            E::Clo(p, x) => {
                self.out.push_str(p);
                self.out.push(' ');
                self.flat(x, lim)
            }
            E::Asg(op, a, b) => {
                let r = self.flat(a, lim);
                self.out.push(' ');
                self.out.push_str(op);
                self.out.push(' ');
                r && self.flat(b, lim)
            }
            E::If(..) | E::Match(..) | E::Loop(..) | E::While(..) | E::For(..) => false,
        };
        ok && self.out.len() <= lim
    }
    fn field(&mut self, n: S, x: &E, f: impl Fn(&mut Self, &E) -> bool) -> bool {
        if matches!(x, E::A(s) if *s == n) {
            self.out.push_str(n);
            return true;
        }
        self.out.push_str(n);
        self.out.push_str(": ");
        f(self, x)
    }
    fn cond(&mut self, c: &E, lim: usize) -> bool {
        if exposes_struct_lit(c) {
            self.sub(c, 21, lim)
        } else {
            self.flat(c, lim)
        }
    }

    /// Prints `e`, whose continuation lines are indented by `ind`, leaving `room` columns for what follows.
    pub fn expr(&mut self, e: &E, ind: usize, room: usize) {
        let mark = self.out.len();
        let lim = mark + WIDTH.saturating_sub(self.col() + room);
        if self.flat(e, lim) {
            return;
        }
        self.out.truncate(mark);
        self.broken(e, ind, room);
    }
    fn paren(&mut self, e: &E, min: u8, ind: usize, room: usize) {
        if prec(e) < min {
            self.out.push('(');
            self.expr(e, ind, room + 1);
            self.out.push(')');
        } else {
            self.expr(e, ind, room);
        }
    }
    /// Arguments of a macro, one per line and without a last comma.
    fn mac(&mut self, f: S, v: &[E], ind: usize) {
        let (_, open, close) = brackets(f);
        self.out.push(open);
        for (i, a) in v.iter().enumerate() {
            self.nl(ind + 4);
            self.expr(a, ind + 4, 1);
            if i + 1 < v.len() {
                self.out.push(',');
            }
        }
        self.nl(ind);
        self.out.push(close);
    }
    fn args(&mut self, v: &[E], ind: usize) {
        if v.is_empty() {
            self.out.push_str("()");
            return;
        }
        // A lone block-like or struct argument hugs the parentheses.
        if v.len() == 1 && (v[0].block_like() || matches!(v[0], E::SL(..) | E::Call(..) | E::Arr(_) | E::Clo(..))) {
            self.out.push('(');
            self.expr(&v[0], ind, 2);
            self.out.push(')');
            return;
        }
        self.out.push('(');
        for a in v {
            self.nl(ind + 4);
            self.expr(a, ind + 4, 1);
            self.out.push(',');
        }
        self.nl(ind);
        self.out.push(')');
    }
    fn broken(&mut self, e: &E, ind: usize, room: usize) {
        match e {
            E::A(s) => self.out.push_str(s),
            E::Clo(p, x) => {
                self.out.push_str(p);
                self.out.push(' ');
                self.expr(x, ind, room);
            }
            E::Call(f, a) => {
                self.out.push_str(brackets(f).0);
                if f.contains('!') {
                    self.mac(f, a, ind);
                } else {
                    self.args(a, ind);
                }
            }
            E::M(r, m, a) => {
                if matches!(**r, E::M(..)) {
                    self.paren(r, 19, ind, 0);
                    self.nl(ind + 4);
                    self.out.push('.');
                    self.out.push_str(m);
                    let mark = self.out.len();
                    let lim = mark + WIDTH.saturating_sub(self.col() + room);
                    self.out.push('(');
                    if self.list(a, lim) && self.out.len() < lim {
                        self.out.push(')');
                    } else {
                        self.out.truncate(mark);
                        self.args(a, ind + 4);
                    }
                } else {
                    // `match … {}.m()` needs no parentheses, even at the start of a statement.
                    self.paren(r, if matches!(**r, E::Match(..)) { 0 } else { 19 }, ind, 10);
                    self.out.push('.');
                    self.out.push_str(m);
                    self.args(a, ind);
                }
            }
            E::F(r, f) => {
                self.paren(r, if matches!(**r, E::Match(..)) { 0 } else { 19 }, ind, f.len() + 1);
                self.out.push('.');
                self.out.push_str(f);
            }
            E::I(a, i) => {
                self.paren(a, 19, ind, 8);
                self.out.push('[');
                self.expr(i, ind + 4, room + 1);
                self.out.push(']');
            }
            E::R(a, lo, hi, incl) => {
                self.paren(a, 19, ind, 8);
                self.out.push('[');
                if let Some(x) = lo {
                    self.expr(x, ind + 4, 2);
                }
                self.out.push_str(if *incl { "..=" } else { ".." });
                if let Some(x) = hi {
                    self.expr(x, ind + 4, room + 1);
                }
                self.out.push(']');
            }
            E::B(op, a, b) => {
                let p = bin_prec(op);
                let lp = if p == 10 { 11 } else { p };
                let lparen = prec(a) < lp || ((*op == "<" || *op == "<<") && ends_in_type(a));
                self.paren(a, if lparen { 21 } else { 0 }, ind, 0);
                self.nl(ind + 4);
                self.out.push_str(op);
                self.out.push(' ');
                self.paren(b, p + 1, ind + 4, room);
            }
            E::U(op, a) => {
                self.out.push_str(op);
                self.paren(a, 18, ind, room);
            }
            E::C(a, t) => {
                self.paren(a, 17, ind, room + 4 + t.len());
                self.out.push_str(" as ");
                self.out.push_str(t);
            }
            E::SL(p, f, base) => {
                self.out.push_str(p);
                self.out.push_str(" {");
                for (n, x) in f {
                    self.nl(ind + 4);
                    self.field(n, x, |p, x| {
                        p.expr(x, ind + 4, 1);
                        true
                    });
                    self.out.push(',');
                }
                if let Some(b) = base {
                    self.nl(ind + 4);
                    self.out.push_str("..");
                    self.expr(b, ind + 4, 0);
                }
                self.nl(ind);
                self.out.push('}');
            }
            E::T(v) => {
                self.out.push('(');
                for a in v {
                    self.nl(ind + 4);
                    self.expr(a, ind + 4, 1);
                    self.out.push(',');
                }
                self.nl(ind);
                self.out.push(')');
            }
            E::Arr(v) => {
                self.out.push('[');
                let short = v.iter().all(|a| matches!(a, E::A(_) | E::U(_, _)));
                for (i, a) in v.iter().enumerate() {
                    if i == 0 || !short || self.col() > 84 {
                        self.nl(ind + 4);
                    } else {
                        self.out.push(' ');
                    }
                    self.expr(a, ind + 4, 1);
                    self.out.push(',');
                }
                self.nl(ind);
                self.out.push(']');
            }
            E::Rep(x, n) => {
                self.out.push('[');
                self.expr(x, ind, room + n.len() + 3);
                self.out.push_str("; ");
                self.out.push_str(n);
                self.out.push(']');
            }
            E::If(c, t, f) => {
                self.out.push_str("if ");
                self.cond_broken(c, ind);
                self.out.push(' ');
                self.block(t, ind);
                if let Some(f) = f {
                    self.out.push_str(" else ");
                    match &**f {
                        E::Blk(b) => self.block(b, ind),
                        f => self.broken(f, ind, room),
                    }
                }
            }
            E::Let(p, x) => {
                self.out.push_str("let ");
                self.out.push_str(p);
                self.out.push_str(" = ");
                self.paren(x, Self::let_prec(x), ind, 2);
            }
            E::Match(s, arms) => {
                self.out.push_str("match ");
                self.cond_broken(s, ind);
                self.out.push_str(" {");
                for a in arms {
                    self.nl(ind + 4);
                    self.arm(a, ind + 4);
                }
                self.nl(ind);
                self.out.push('}');
            }
            E::Blk(b) => self.block(b, ind),
            E::Unsafe(b) => {
                self.out.push_str("unsafe ");
                self.block(b, ind);
            }
            E::Loop(l, b) => {
                self.label(l);
                self.out.push_str("loop ");
                self.block(b, ind);
            }
            E::While(l, c, b) => {
                self.label(l);
                self.out.push_str("while ");
                self.cond_broken(c, ind);
                self.out.push(' ');
                self.block(b, ind);
            }
            E::For(l, p, a, b, incl, body) => {
                self.label(l);
                self.out.push_str("for ");
                self.out.push_str(p);
                self.out.push_str(" in ");
                self.range_end(a, ind);
                self.out.push_str(if *incl { "..=" } else { ".." });
                self.range_end(b, ind);
                self.out.push(' ');
                self.block(body, ind);
            }
            E::Ret(x) => {
                self.out.push_str("return");
                if let Some(x) = x {
                    self.out.push(' ');
                    self.expr(x, ind, room);
                }
            }
            E::Brk(l, x) => {
                self.out.push_str("break");
                if !l.is_empty() {
                    self.out.push(' ');
                    self.out.push_str(l);
                }
                if let Some(x) = x {
                    self.out.push(' ');
                    self.expr(x, ind, room);
                }
            }
            E::Cont(_) => {
                self.flat(e, usize::MAX);
            }
            E::Asg(op, a, b) => {
                self.expr(a, ind, 3);
                self.out.push(' ');
                self.out.push_str(op);
                self.out.push(' ');
                self.expr(b, ind, room);
            }
        }
    }
    fn range_end(&mut self, e: &E, ind: usize) {
        self.paren(e, if exposes_struct_lit(e) { 21 } else { 11 }, ind, 6);
    }
    fn cond_broken(&mut self, c: &E, ind: usize) {
        self.paren(c, if exposes_struct_lit(c) && !matches!(c, E::Let(..)) { 21 } else { 0 }, ind, 2);
    }
    fn label(&mut self, l: S) {
        if !l.is_empty() {
            self.out.push_str(l);
            self.out.push_str(": ");
        }
    }
    fn arm(&mut self, a: &Arm, ind: usize) {
        self.out.push_str(a.pat);
        if let Some(g) = &a.guard {
            self.out.push_str(" if ");
            self.expr(g, ind + 4, 5);
        }
        self.out.push_str(" => ");
        match &a.body {
            E::Blk(b) => {
                // `=> { e }` is what rustfmt would write as `=> e,`; keep it a block, on several lines.
                self.block(b, ind);
                return;
            }
            // These would be parsed as the whole arm or make `=> if` look odd; both are fine with a comma.
            x => self.expr(x, ind, 1),
        }
        self.out.push(',');
    }
    pub fn block(&mut self, b: &Block, ind: usize) {
        if b.stmts.is_empty() && b.tail.is_none() {
            self.out.push_str("{}");
            return;
        }
        self.out.push('{');
        self.block_body(b, ind + 4);
        self.nl(ind);
        self.out.push('}');
    }
    pub fn block_body(&mut self, b: &Block, ind: usize) {
        for s in &b.stmts {
            self.stmt(s, ind);
        }
        if let Some(t) = &b.tail {
            self.nl(ind);
            self.expr(t, ind, 0);
        }
    }
    /// Prints a newline, the indentation and the statement.
    pub fn stmt(&mut self, s: &St, ind: usize) {
        match s {
            St::Blank => {
                self.out.push('\n');
                return;
            }
            _ => self.nl(ind),
        }
        match s {
            St::Com(c) => self.out.push_str(c),
            St::Let(p, t, x) => {
                self.out.push_str("let ");
                self.out.push_str(p);
                if let Some(t) = t {
                    self.out.push_str(": ");
                    self.out.push_str(t);
                }
                if let Some(x) = x {
                    self.out.push_str(" = ");
                    self.expr(x, ind, 1);
                }
                self.out.push(';');
            }
            St::Ex(e, semi) => {
                // At the start of a statement a block-like expression stands alone.
                if e.block_like() {
                    self.broken(e, ind, 0);
                } else {
                    self.expr(e, ind, 1);
                }
                if *semi {
                    self.out.push(';');
                }
            }
            St::Blank => {}
        }
    }
}
