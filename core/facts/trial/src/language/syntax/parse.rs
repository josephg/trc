//! What stands in heads and bodies. Places are counted from the start of the slice that is given.
use super::{lex::*, outline::*};

#[derive(Clone, Debug)]
pub struct Seg {
    pub name: Sym,
    pub args: Vec<TyAst>,
}
#[derive(Clone, Debug)]
pub struct PathAst {
    pub tok: u32,
    pub start: Start,
    pub segs: Vec<Seg>,
    /// `<T as Trait>::x`: T, and how many segments are the trait's
    pub of: Option<(Box<TyAst>, usize)>,
}
#[derive(Clone, Debug)]
pub enum TyAst {
    Path(PathAst),
    Ref(bool, Box<TyAst>),
    Ptr(bool, Box<TyAst>),
    Tuple(Vec<TyAst>),
    Slice(Box<TyAst>),
    Array(Box<TyAst>, Range),
    Fn(Vec<TyAst>),
    Dyn(Vec<PathAst>),
    Impl(Vec<PathAst>),
    Never,
    Infer,
    Lit(Sym),
    Opaque,
}
#[derive(Default, Debug)]
pub struct Head {
    pub params: Vec<Sym>,
    pub bounds: Vec<PathAst>,
    pub inputs: Vec<TyAst>,
    pub output: Option<TyAst>,
    pub of_trait: Option<PathAst>,
}
pub enum Expr {
    Num(i128),
    Path(PathAst),
    Bin(u8, Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
    Opaque,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum After {
    Nothing,
    Call,
    Struct,
}
pub enum Event {
    Path(PathAst, After),
    Method(u32, Sym),
    Macro(PathAst, Range),
}

pub struct P<'a> {
    pub t: &'a [Token],
    pub i: usize,
}
const OPAQUE: TyAst = TyAst::Opaque;
fn is_word(s: Sym) -> bool {
    s.0 > kw::SELF_TY.0
        && s.0 <= kw::YIELD.0
        && ![kw::UNION, kw::AUTO, kw::DEFAULT, kw::SAFE, kw::RAW, kw::MACRO_RULES].contains(&s)
}

impl P<'_> {
    pub fn is(&self, c: u8) -> bool {
        self.t.get(self.i).is_some_and(|t| t.is(c))
    }
    fn is2(&self, a: u8, b: u8) -> bool {
        self.t.get(self.i).is_some_and(|t| t.is(a) && t.joint) && self.t.get(self.i + 1).is_some_and(|t| t.is(b))
    }
    fn kw(&self, s: Sym) -> bool {
        self.t.get(self.i).is_some_and(|t| t.kw(s) && t.ch == 0)
    }
    fn open(&self, c: u8) -> bool {
        self.t.get(self.i).is_some_and(|t| t.open(c))
    }
    fn eat(&mut self, c: u8) -> bool {
        let y = self.is(c);
        if y {
            self.i += 1
        }
        y
    }
    fn eat_kw(&mut self, s: Sym) -> bool {
        let y = self.kw(s);
        if y {
            self.i += 1
        }
        y
    }
    fn name(&self) -> Option<Sym> {
        self.t.get(self.i)?.sym()
    }
    pub fn done(&self) -> bool {
        self.i >= self.t.len()
    }
    pub fn skip(&mut self) {
        if let Some(t) = self.t.get(self.i) {
            self.i += if t.t == T::Open { t.val as usize + 1 } else { 1 }
        }
    }
    fn group(&mut self) -> (usize, usize) {
        let a = self.i + 1;
        self.skip();
        (a, self.i - 1)
    }
    /// Within a group: calls `f` until the group's end, with a comma between.
    fn list<R>(&mut self, (a, z): (usize, usize), mut f: impl FnMut(&mut Self) -> R) -> Vec<R> {
        let (back, mut out) = (self.i, vec![]);
        self.i = a;
        while self.i < z {
            let was = self.i;
            out.push(f(self));
            while self.i < z && !self.is(b',') {
                self.skip()
            }
            self.i += 1;
            debug_assert!(self.i > was);
        }
        self.i = back;
        out
    }
    fn attrs(&mut self) {
        while self.is(b'#') {
            self.i += 1;
            self.eat(b'!');
            self.skip()
        }
    }

    pub fn path(&mut self, in_type: bool) -> Option<PathAst> {
        let mut p = PathAst { tok: self.i as u32, start: Start::Plain, segs: vec![], of: None };
        if self.is(b'<') {
            self.i += 1;
            let t = self.ty();
            let mut n = 0;
            if self.eat_kw(kw::AS) {
                if let Some(q) = self.path(true) {
                    n = q.segs.len();
                    p.start = q.start;
                    p.segs = q.segs
                }
            }
            while !self.done() && !self.is(b'>') {
                self.skip()
            }
            self.i += 1;
            if !self.is2(b':', b':') {
                return None;
            }
            self.i += 2;
            p.of = Some((Box::new(t), n));
        } else if self.is2(b':', b':') {
            p.start = Start::Global;
            self.i += 2
        }
        loop {
            let t = *self.t.get(self.i)?;
            let name = t.sym()?;
            self.i += 1;
            if t.ch == b'$' {
                p.start = Start::Crate(name)
            } else {
                let mut args = vec![];
                if self.is2(b':', b':') && self.t.get(self.i + 2).is_some_and(|t| t.is(b'<')) {
                    self.i += 2;
                    args = self.generic_args()
                } else if in_type && self.is(b'<') && !(self.is2(b'<', b'=')) {
                    args = self.generic_args()
                } else if in_type && self.open(b'(') {
                    let g = self.group();
                    args = self.list(g, |p| p.ty());
                    if self.is2(b'-', b'>') {
                        self.i += 2;
                        args.push(self.ty())
                    }
                }
                p.segs.push(Seg { name, args });
            }
            if self.is2(b':', b':') && self.t.get(self.i + 2).is_some_and(|t| t.t == T::Ident) {
                self.i += 2
            } else {
                break;
            }
        }
        Some(p)
    }
    fn generic_args(&mut self) -> Vec<TyAst> {
        self.i += 1;
        let mut out = vec![];
        while !self.done() && !self.is(b'>') {
            let was = self.i;
            if self.t[self.i].t == T::Lifetime {
                self.i += 1
            } else if self.name().is_some() && self.t.get(self.i + 1).is_some_and(|t| t.is(b'=')) {
                self.i += 2;
                out.push(self.ty())
            } else if self.t[self.i].has_sym() && self.t[self.i].t != T::Ident {
                out.push(TyAst::Lit(Sym(self.t[self.i].val)));
                self.i += 1
            } else if self.is(b'-') {
                self.i += 1;
                continue;
            } else if self.open(b'{') {
                out.push(OPAQUE);
                self.skip()
            } else {
                let t = self.ty();
                if self.is(b':') {
                    self.i += 1;
                    self.bounds();
                }
                out.push(t)
            }
            if !self.eat(b',') && !self.is(b'>') && (self.i == was || !self.done()) {
                if self.i == was {
                    self.skip()
                }
            }
        }
        self.i += 1;
        out
    }
    fn bounds(&mut self) -> Vec<PathAst> {
        let mut out = vec![];
        loop {
            let paren = self.open(b'(');
            let close = if paren {
                let g = self.group();
                let z = self.i;
                self.i = g.0;
                Some(z)
            } else {
                None
            };
            while self.is(b'?') || self.is(b'~') || self.kw(kw::CONST) || self.kw(kw::ASYNC) {
                self.i += 1
            }
            if self.kw(kw::FOR) {
                self.i += 1;
                self.generics();
            }
            if self.t.get(self.i).is_some_and(|t| t.t == T::Lifetime) {
                self.i += 1
            } else if self.kw(kw::USE) {
                self.i += 1;
                self.generics();
            } else if let Some(p) = self.path(true) {
                out.push(p)
            }
            if let Some(z) = close {
                self.i = z
            }
            if !self.eat(b'+') {
                return out;
            }
        }
    }
    /// Parameters that are not lifetimes, and the traits they must have.
    pub fn generics(&mut self) -> (Vec<Sym>, Vec<PathAst>) {
        // `impl <A as B>::C {}` has none
        if self.is(b'<') && self.t.get(self.i + 2).is_some_and(|t| t.kw(kw::AS)) {
            return (vec![], vec![]);
        }
        let (mut names, mut bounds) = (vec![], vec![]);
        if !self.eat(b'<') {
            return (names, bounds);
        }
        while !self.done() && !self.is(b'>') {
            self.attrs();
            let was = self.i;
            if self.t.get(self.i).is_some_and(|t| t.t == T::Lifetime) {
                self.i += 1;
                while !self.done() && !self.is(b',') && !self.is(b'>') {
                    self.i += 1
                }
            } else {
                let konst = self.eat_kw(kw::CONST);
                if let Some(n) = self.name() {
                    names.push(n);
                    self.i += 1
                }
                if self.eat(b':') {
                    if konst {
                        self.ty();
                    } else if !self.is(b'=') && !self.is(b',') && !self.is(b'>') {
                        bounds.extend(self.bounds())
                    }
                }
                if self.eat(b'=') {
                    if self.open(b'{') || self.t.get(self.i).is_some_and(|t| t.t == T::Num) {
                        self.skip()
                    } else {
                        self.ty();
                    }
                }
            }
            if !self.eat(b',') && self.i == was {
                self.skip()
            }
        }
        self.i += 1;
        (names, bounds)
    }
    pub fn ty(&mut self) -> TyAst {
        let Some(t) = self.t.get(self.i).copied() else {
            return OPAQUE;
        };
        match t.t {
            T::Open if t.ch == b'(' => {
                let g = self.group();
                let one = g.1 > g.0 && !self.t[g.1 - 1].is(b',');
                let mut v = self.list(g, |p| p.ty());
                if one && v.len() == 1 {
                    v.pop().unwrap()
                } else {
                    TyAst::Tuple(v)
                }
            }
            T::Open if t.ch == b'[' => {
                let g = self.group();
                let after = std::mem::replace(&mut self.i, g.0);
                let e = self.ty();
                let r = if self.is(b';') {
                    TyAst::Array(Box::new(e), ((self.i + 1) as u32, g.1 as u32))
                } else {
                    TyAst::Slice(Box::new(e))
                };
                self.i = after;
                r
            }
            T::Punct if t.ch == b'&' => {
                self.i += 1;
                if self.t.get(self.i).is_some_and(|t| t.t == T::Lifetime) {
                    self.i += 1
                }
                let m = self.eat_kw(kw::MUT);
                TyAst::Ref(m, Box::new(self.ty()))
            }
            T::Punct if t.ch == b'*' => {
                self.i += 1;
                let m = self.kw(kw::MUT);
                if m || self.kw(kw::CONST) {
                    self.i += 1
                }
                TyAst::Ptr(m, Box::new(self.ty()))
            }
            T::Punct if t.ch == b'!' => {
                self.i += 1;
                TyAst::Never
            }
            T::Punct if t.ch == b'?' => TyAst::Dyn(self.bounds()),
            T::Punct if t.ch == b'<' || t.ch == b':' => self.path(true).map_or_else(
                || {
                    self.i += 1;
                    OPAQUE
                },
                TyAst::Path,
            ),
            T::Ident => {
                let s = Sym(t.val);
                if t.ch == 0 {
                    if s == kw::UNDERSCORE {
                        self.i += 1;
                        return TyAst::Infer;
                    }
                    if s == kw::DYN
                        && self
                            .t
                            .get(self.i + 1)
                            .is_some_and(|t| !t.is(b':') && !t.is(b',') && !t.is(b'>'))
                    {
                        self.i += 1;
                        return TyAst::Dyn(self.bounds());
                    }
                    if s == kw::IMPL {
                        self.i += 1;
                        return TyAst::Impl(self.bounds());
                    }
                    if s == kw::FOR {
                        self.i += 1;
                        self.generics();
                        return self.ty();
                    }
                    if [kw::UNSAFE, kw::EXTERN, kw::FN].contains(&s) {
                        while !self.done() && !self.open(b'(') {
                            self.i += 1
                        }
                        if self.done() {
                            return OPAQUE;
                        }
                        let g = self.group();
                        let mut v = self.list(g, |p| {
                            if p.name().is_some() && p.t.get(p.i + 1).is_some_and(|t| t.is(b':') && !t.joint) {
                                p.i += 2
                            }
                            p.ty()
                        });
                        if self.is2(b'-', b'>') {
                            self.i += 2;
                            v.push(self.ty())
                        }
                        return TyAst::Fn(v);
                    }
                }
                let Some(p) = self.path(true) else { return OPAQUE };
                if self.is(b'!') && self.t.get(self.i + 1).is_some_and(|t| t.t == T::Open) {
                    self.i += 1;
                    self.skip();
                    return OPAQUE;
                }
                TyAst::Path(p)
            }
            _ => {
                self.skip();
                OPAQUE
            }
        }
    }
    fn wher(&mut self) -> Vec<PathAst> {
        let mut out = vec![];
        if !self.eat_kw(kw::WHERE) {
            return out;
        }
        while !self.done() {
            let was = self.i;
            if self.kw(kw::FOR) {
                self.i += 1;
                self.generics();
            }
            if self.t.get(self.i).is_some_and(|t| t.t == T::Lifetime) {
                while !self.done() && !self.is(b',') {
                    self.i += 1
                }
            } else {
                self.ty();
                if self.eat(b':') && !self.is(b',') && !self.done() {
                    out.extend(self.bounds())
                }
            }
            while !self.done() && !self.is(b',') {
                self.skip()
            }
            self.i += 1;
            debug_assert!(self.i > was);
        }
        out
    }
    fn expr(&mut self, min: u8) -> Expr {
        let mut l = if self.eat(b'-') {
            Expr::Neg(Box::new(self.expr(9)))
        } else if self.open(b'(') || self.open(b'{') {
            let g = self.group();
            let mut q = P { t: &self.t[..g.1], i: g.0 };
            let e = q.expr(0);
            if q.done() {
                e
            } else {
                Expr::Opaque
            }
        } else if self.t.get(self.i).is_some_and(|t| t.t == T::Num) {
            self.i += 1;
            return self.rest(Expr::Num(self.i as i128 - 1), min);
        } else if self
            .t
            .get(self.i)
            .is_some_and(|t| t.t == T::Ident && !is_word(Sym(t.val)) || t.is(b':') || t.is(b'<'))
        {
            match self.path(false) {
                Some(p) if !self.t.get(self.i).is_some_and(|t| t.t == T::Open || t.is(b'!') || t.is(b'.')) => {
                    Expr::Path(p)
                }
                _ => Expr::Opaque,
            }
        } else {
            Expr::Opaque
        };
        if matches!(l, Expr::Opaque) {
            self.i = self.t.len();
            return l;
        }
        l = self.rest(l, min);
        l
    }
    fn rest(&mut self, mut l: Expr, min: u8) -> Expr {
        loop {
            if self.eat_kw(kw::AS) {
                self.ty();
                continue;
            }
            let Some(t) = self.t.get(self.i).copied() else { return l };
            let two = t.joint && self.t.get(self.i + 1).is_some_and(|u| u.is(t.ch));
            let p = match t.ch {
                _ if t.t != T::Punct => 0,
                b'*' | b'/' | b'%' => 8,
                b'+' | b'-' => 7,
                b'<' | b'>' if two => 6,
                b'&' if !two => 5,
                b'|' if !two => 3,
                _ => 0,
            };
            if p == 0 {
                self.i = self.t.len();
                return Expr::Opaque;
            }
            if p <= min {
                return l;
            }
            self.i += if p == 6 { 2 } else { 1 };
            let r = self.expr(p);
            if matches!(r, Expr::Opaque) {
                return r;
            }
            l = Expr::Bin(t.ch, Box::new(l), Box::new(r));
        }
    }
}

/// The initial value of a constant or a length, if it is made of whole numbers. A `Num` holds the token's place.
pub fn const_expr(t: &[Token]) -> Expr {
    let mut p = P { t, i: 0 };
    let e = p.expr(0);
    if p.done() {
        e
    } else {
        Expr::Opaque
    }
}
pub fn number(text: &str) -> Option<i128> {
    let t: String = text.chars().filter(|c| *c != '_').collect();
    let (radix, d) = match t.get(..2) {
        Some("0x") => (16, &t[2..]),
        Some("0b") => (2, &t[2..]),
        Some("0o") => (8, &t[2..]),
        _ => (10, &t[..]),
    };
    let end = if radix == 16 {
        ["u", "i"].iter().filter_map(|c| d.find(c)).min().unwrap_or(d.len())
    } else {
        d.find(|c: char| !c.is_ascii_digit()).unwrap_or(d.len())
    };
    let tail = &d[end..];
    if !(tail.is_empty() || tail.starts_with('u') || tail.starts_with('i')) {
        return None;
    }
    i128::from_str_radix(&d[..end], radix).ok()
}

pub fn head(kind: Kind, t: &[Token]) -> Head {
    let mut p = P { t, i: 0 };
    let mut h = Head::default();
    match kind {
        Kind::Fn => {
            while !p.done() && !p.eat_kw(kw::FN) {
                p.i += 1
            }
            p.i += 1;
            (h.params, h.bounds) = p.generics();
            if p.open(b'(') {
                let g = p.group();
                h.inputs = p.list(g, |p| {
                    p.attrs();
                    let end = {
                        let mut q = P { t: p.t, i: p.i };
                        while q.i < g.1 && !q.is(b',') {
                            q.skip()
                        }
                        q.i
                    };
                    let mut q = P { t: &p.t[..end], i: p.i };
                    let mut refs = vec![];
                    while !q.done() && !(q.is(b':') && !q.t[q.i].joint) {
                        if q.is(b'&') {
                            refs.push(false)
                        }
                        if q.kw(kw::MUT) && !refs.is_empty() {
                            *refs.last_mut().unwrap() = true
                        }
                        if q.is2(b':', b':') {
                            q.i += 1
                        }
                        q.skip()
                    }
                    let r = if q.done() {
                        let me = TyAst::Path(PathAst {
                            tok: p.i as u32,
                            start: Start::Plain,
                            segs: vec![Seg { name: kw::SELF_TY, args: vec![] }],
                            of: None,
                        });
                        refs.into_iter().fold(me, |t, m| TyAst::Ref(m, Box::new(t)))
                    } else {
                        q.i += 1;
                        q.ty()
                    };
                    p.i = end;
                    r
                });
            }
            if p.is2(b'-', b'>') {
                p.i += 2;
                h.output = Some(p.ty())
            }
            h.bounds.extend(p.wher());
        }
        Kind::Struct | Kind::Enum | Kind::Union | Kind::Trait | Kind::Type => {
            while !p.done()
                && !(p.kw(kw::STRUCT) || p.kw(kw::ENUM) || p.kw(kw::UNION) || p.kw(kw::TRAIT) || p.kw(kw::TYPE))
            {
                p.i += 1
            }
            p.i += 2;
            (h.params, h.bounds) = p.generics();
            if p.eat(b':') && !p.is(b'=') && !p.done() {
                h.bounds.extend(p.bounds())
            }
            if p.kw(kw::WHERE) {
                let mut e = P { t: p.t, i: p.i };
                while !e.done() && !e.is(b'=') {
                    e.skip()
                }
                h.bounds.extend(P { t: &p.t[..e.i], i: p.i }.wher());
                p.i = e.i
            }
            if p.eat(b'=') {
                h.output = Some(p.ty())
            }
        }
        Kind::Const | Kind::Static => {
            while !p.done() && !(p.is(b':') && !p.t[p.i].joint) {
                p.i += 1
            }
            p.i += 1;
            if !p.done() {
                h.output = Some(p.ty())
            }
        }
        Kind::Impl => {
            while !p.done() && !p.eat_kw(kw::IMPL) {
                p.i += 1
            }
            if p.is(b'<') && !p.t.get(p.i + 1).is_some_and(|t| t.open(b'(')) {
                (h.params, h.bounds) = p.generics()
            }
            while p.is(b'!') || p.is(b'?') || p.kw(kw::CONST) {
                p.i += 1
            }
            let t = p.ty();
            if p.eat_kw(kw::FOR) {
                if let TyAst::Path(t) = t {
                    h.of_trait = Some(t)
                }
                h.output = Some(p.ty())
            } else {
                h.output = Some(t)
            }
            h.bounds.extend(p.wher());
        }
        _ => {}
    }
    h
}
/// Types of all fields, with the variant's or field's name before each. `t`: the braces or parentheses.
pub fn fields(kind: Kind, t: &[Token], off: &dyn Fn(&[Token]) -> bool) -> Vec<(Sym, TyAst)> {
    let mut p = P { t, i: 0 };
    let mut out = vec![];
    if p.t.is_empty() {
        return out;
    }
    fn one(p: &mut P, name: Sym, off: &dyn Fn(&[Token]) -> bool) -> Option<(Sym, TyAst)> {
        let a = p.i;
        p.attrs();
        let gone = off(&p.t[a..p.i]);
        if p.eat_kw(kw::PUB)
            && p.open(b'(')
            && p.t
                .get(p.i + 1)
                .is_some_and(|t| [kw::CRATE, kw::SUPER, kw::SELF, kw::IN].iter().any(|k| t.kw(*k)))
        {
            p.skip()
        }
        let mut name = name;
        if p.t.get(p.i + 1).is_some_and(|t| t.is(b':') && !t.joint)
            && let Some(n) = p.name()
        {
            name = n;
            p.i += 2
        }
        let t = p.ty();
        (!gone).then_some((name, t))
    }
    let g = p.group();
    if kind == Kind::Enum {
        let vs = p.list(g, |p| {
            let a = p.i;
            p.attrs();
            let gone = off(&p.t[a..p.i]);
            let name = p.name().unwrap_or(kw::NONE);
            p.i += 1;
            if p.t.get(p.i).is_some_and(|t| t.t == T::Open) && !gone {
                let g = p.group();
                p.list(g, |p| one(p, name, off))
            } else {
                vec![]
            }
        });
        out.extend(vs.into_iter().flatten().flatten());
    } else {
        out.extend(p.list(g, |p| one(p, kw::NONE, off)).into_iter().flatten())
    }
    out
}

/// Walks through code and reports what it names. Without types and local variables this is a guess, the same for all:
/// a small single word is a local variable unless something is done with it that needs an item.
pub fn scan(t: &[Token], (from, to): Range, skips: &[Range], f: &mut dyn FnMut(Event)) {
    let mut p = P { t: &t[..to as usize], i: from as usize };
    let mut skips = skips.iter().filter(|s| s.0 >= from).peekable();
    let mut ended = false; // the token before ends an expression
    while !p.done() {
        if let Some(s) = skips.peek()
            && p.i as u32 >= s.0
        {
            p.i = p.i.max(s.1 as usize);
            skips.next();
            ended = false;
            continue;
        }
        let tok = p.t[p.i];
        match tok.t {
            T::Punct if tok.ch == b'#' && p.t.get(p.i + 1).is_some_and(|t| t.open(b'[')) => {
                p.i += 1;
                p.skip();
                ended = false
            }
            T::Punct if tok.ch == b'.' && !(tok.joint) && p.t.get(p.i + 1).is_some_and(|t| t.t == T::Ident) => {
                p.i += 1;
                let (at, name) = (p.i as u32, p.name().unwrap());
                p.i += 1;
                if name != kw::AWAIT && (p.open(b'(') || p.is2(b':', b':')) {
                    f(Event::Method(at, name))
                }
                ended = true;
            }
            T::Ident if tok.ch == 0 && is_word(Sym(tok.val)) => {
                p.i += 1;
                ended = false
            }
            T::Ident | T::Punct
                if tok.t == T::Ident
                    || p.is2(b':', b':') && !ended
                    || tok.ch == b'<' && !ended && !p.is2(b'<', b'<') && !p.is2(b'<', b'=') =>
            {
                let at = p.i;
                let Some(path) = p.path(false) else {
                    p.i = p.i.max(at + 1);
                    ended = false;
                    continue;
                };
                ended = true;
                if p.is(b'!') && p.t.get(p.i + 1).is_some_and(|t| t.t == T::Open) {
                    p.i += 1;
                    let g = p.group();
                    f(Event::Macro(path, (g.0 as u32, g.1 as u32)));
                    continue;
                }
                let single = path.segs.len() == 1 && path.start == Start::Plain && path.of.is_none();
                if path.segs.is_empty() {
                    continue;
                }
                let first = path.segs[0].name;
                if single && [kw::SELF, kw::CRATE, kw::SUPER, kw::UNDERSCORE, kw::TRUE, kw::FALSE].contains(&first) {
                    continue;
                }
                let after = if p.open(b'(') {
                    After::Call
                } else if p.open(b'{') {
                    After::Struct
                } else {
                    After::Nothing
                };
                f(Event::Path(path, after));
            }
            _ => {
                p.i += 1;
                ended = matches!(tok.t, T::Close | T::Num | T::Str | T::Char)
            }
        }
    }
}
