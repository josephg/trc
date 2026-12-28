//! Which items a file has, those in bodies included. Attributes that matter are carried out here: `cfg`, `derive`.
use super::lex::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Kind {
    Mod,
    Fn,
    Struct,
    Enum,
    Variant,
    Union,
    Trait,
    Impl,
    Const,
    Static,
    Type,
    Use,
    MacroDef,
    Call,
    Block,
    Bad,
    /// what one definition made of a call; not in texts
    Exp,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Vis {
    Private,
    Super,
    Crate,
    Pub,
}
pub mod flag {
    pub const MACRO_USE: u8 = 1;
    pub const EXPORT: u8 = 2;
    pub const HAS_BODY: u8 = 4;
    pub const FILE: u8 = 8;
    pub const VALUE: u8 = 16;
    pub const GENERIC: u8 = 32;
}
pub type Range = (u32, u32);
/// How a path begins: `::a`, `$crate::a` with the crate's name, or neither.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Start {
    Plain,
    Global,
    Crate(Sym),
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Leaf {
    pub start: Start,
    pub path: Vec<Sym>,
    pub name: Sym,
    pub glob: bool,
    /// `#[macro_use] extern crate`
    pub only_macros: bool,
    /// `{self}`: only as a type
    pub only_type: bool,
}
#[derive(Clone, Debug)]
pub struct Node {
    pub kind: Kind,
    pub name: Sym,
    pub vis: Vis,
    pub flags: u8,
    pub whole: Range,
    pub head: Range,
    pub body: Range,
    pub kids: Vec<Node>,
    pub leaves: Vec<Leaf>,
    /// the attribute `path`, with quotes
    pub path: Option<Sym>,
}
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Cfg(
    pub Set<(Sym, Option<Sym>)>,
    /// everything holds: only the extent matters
    pub bool,
);

struct P<'a> {
    t: &'a [Token],
    cfg: &'a Cfg,
    extra: Vec<Token>,
    extra_from: Vec<u32>,
}

/// The items between `r`. Implementations made by `derive` get tokens of their own at the end of `toks`.
pub fn outline(toks: &mut Vec<Token>, lines: &mut Vec<u32>, r: Range, cfg: &Cfg) -> Vec<Node> {
    let mut p = P { t: toks, cfg, extra: vec![], extra_from: vec![] };
    let v = p.items(r.0 as usize, r.1 as usize);
    let (extra, from) = (p.extra, p.extra_from);
    if !lines.is_empty() {
        let l: Vec<u32> = from.iter().map(|f| lines[*f as usize]).collect();
        lines.extend(l)
    }
    toks.extend(extra);
    v
}
#[derive(Default)]
struct Attrs {
    off: bool,
    flags: u8,
    path: Option<Sym>,
    derives: Vec<(usize, usize)>,
}

impl P<'_> {
    fn kw(&self, i: usize, s: Sym) -> bool {
        self.t.get(i).is_some_and(|t| t.kw(s) && t.ch == 0)
    }
    fn is(&self, i: usize, c: u8) -> bool {
        self.t.get(i).is_some_and(|t| t.is(c))
    }
    fn open(&self, i: usize, c: u8) -> bool {
        self.t.get(i).is_some_and(|t| t.open(c))
    }
    fn name(&self, i: usize) -> Option<Sym> {
        self.t.get(i).and_then(|t| t.sym())
    }
    /// The place after the token or group at `i`.
    fn skip(&self, i: usize) -> usize {
        if self.t[i].t == T::Open {
            i + self.t[i].val as usize + 1
        } else {
            i + 1
        }
    }
    fn items(&mut self, mut i: usize, end: usize) -> Vec<Node> {
        let mut out = vec![];
        while i < end {
            if self.is(i, b';') {
                i += 1;
                continue;
            }
            i = self.item(i, end, &mut out);
        }
        out
    }
    fn holds(&self, i: usize, end: usize) -> bool {
        // cfg predicates: name, name = "value", not(p), all(p, ..), any(p, ..)
        let Some(n) = self.name(i) else { return false };
        if self.open(i + 1, b'(') {
            let close = self.skip(i + 1) - 1;
            let (mut j, mut each) = (i + 2, vec![]);
            while j < close {
                let mut k = j;
                while k < close && !self.is(k, b',') {
                    k = self.skip(k)
                }
                each.push(self.holds(j, k));
                j = k + 1
            }
            return if n == kw::NOT {
                !each.first().copied().unwrap_or(false)
            } else if n == kw::ALL {
                each.iter().all(|x| *x)
            } else {
                each.iter().any(|x| *x)
            };
        }
        let value = (i + 2 < end && self.is(i + 1, b'=')).then(|| Sym(self.t[i + 2].val));
        self.cfg.0.contains(&(n, value))
    }
    fn attr(&mut self, i: usize, end: usize, a: &mut Attrs) {
        let Some(n) = self.name(i) else { return };
        if n == kw::CFG && self.open(i + 1, b'(') {
            if !self.holds(i + 2, self.skip(i + 1) - 1) {
                a.off = true
            }
        } else if n == kw::CFG_ATTR && self.open(i + 1, b'(') {
            let close = self.skip(i + 1) - 1;
            let mut j = i + 2;
            while j < close && !self.is(j, b',') {
                j = self.skip(j)
            }
            if self.holds(i + 2, j) {
                j += 1;
                while j < close {
                    let mut k = j;
                    while k < close && !self.is(k, b',') {
                        k = self.skip(k)
                    }
                    self.attr(j, k, a);
                    j = k + 1
                }
            }
        } else if n == kw::DERIVE && self.open(i + 1, b'(') {
            let close = self.skip(i + 1) - 1;
            let mut j = i + 2;
            while j < close {
                let mut k = j;
                while k < close && !self.is(k, b',') {
                    k = self.skip(k)
                }
                if k > j {
                    a.derives.push((j, k))
                }
                j = k + 1
            }
        } else if n == kw::MACRO_USE {
            a.flags |= flag::MACRO_USE
        } else if n == kw::MACRO_EXPORT {
            a.flags |= flag::EXPORT
        } else if n == kw::PATH && self.is(i + 1, b'=') && i + 2 < end {
            a.path = Some(Sym(self.t[i + 2].val))
        }
    }
    fn attrs(&mut self, mut i: usize, end: usize) -> (Attrs, usize) {
        let mut a = Attrs::default();
        while i < end && self.is(i, b'#') {
            let j = if self.is(i + 1, b'!') { i + 2 } else { i + 1 };
            if !self.open(j, b'[') {
                break;
            }
            let next = self.skip(j);
            self.attr(j + 1, next - 1, &mut a);
            i = next;
        }
        (a, i)
    }
    /// From a `<` to the place after its `>`.
    fn angle(&self, mut i: usize, end: usize) -> usize {
        let mut depth = 0;
        while i < end {
            if self.is(i, b'<') {
                depth += 1
            } else if self.is(i, b'>')
                && !(i > 0 && self.t[i - 1].joint && (self.is(i - 1, b'-') || self.is(i - 1, b'=')))
            {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            } else if self.is(i, b';') {
                return i;
            }
            i = self.skip(i);
        }
        end
    }
    /// The first `{`, `;` or (if asked for) `(` or `=` outside of brackets.
    fn until(&self, mut i: usize, end: usize, paren: bool, eq: bool) -> usize {
        let mut wher = false;
        while i < end {
            if self.kw(i, kw::WHERE) {
                wher = true
            }
            if self.open(i, b'{') || self.is(i, b';') || paren && !wher && self.open(i, b'(') || eq && self.is(i, b'=')
            {
                return i;
            }
            i = if self.is(i, b'<') {
                self.angle(i, end)
            } else {
                self.skip(i)
            };
        }
        end
    }
    fn semi(&self, mut i: usize, end: usize) -> usize {
        while i < end && !self.is(i, b';') {
            i = self.skip(i)
        }
        i
    }

    fn item(&mut self, start: usize, end: usize, out: &mut Vec<Node>) -> usize {
        let (a, mut i) = self.attrs(start, end);
        if i >= end {
            return end;
        }
        let mut vis = Vis::Private;
        if self.kw(i, kw::PUB) {
            i += 1;
            vis = Vis::Pub;
            if self.open(i, b'(') && [kw::CRATE, kw::SUPER, kw::SELF, kw::IN].iter().any(|k| self.kw(i + 1, *k)) {
                vis = if self.kw(i + 1, kw::SUPER) {
                    Vis::Super
                } else if self.kw(i + 1, kw::SELF) {
                    Vis::Private
                } else {
                    Vis::Crate
                };
                i = self.skip(i);
            }
        }
        let head = i;
        let r = |a: usize, b: usize| (a as u32, b as u32);
        let mut n = Node {
            kind: Kind::Bad,
            name: kw::NONE,
            vis,
            flags: a.flags,
            whole: r(start, start),
            head: r(head, head),
            body: (0, 0),
            kids: vec![],
            leaves: vec![],
            path: a.path,
        };
        // words before `fn`, `impl` and `trait`
        let mut k = i;
        loop {
            if [kw::DEFAULT, kw::ASYNC, kw::UNSAFE, kw::SAFE, kw::AUTO]
                .iter()
                .any(|w| self.kw(k, *w))
                && self.name(k + 1).is_some()
            {
                k += 1
            } else if self.kw(k, kw::CONST)
                && [kw::FN, kw::UNSAFE, kw::ASYNC, kw::EXTERN].iter().any(|w| self.kw(k + 1, *w))
            {
                k += 1
            } else if self.kw(k, kw::EXTERN)
                && self.t.get(k + 1).is_some_and(|t| t.t == T::Str)
                && self.kw(k + 2, kw::FN)
            {
                k += 2
            } else if self.kw(k, kw::EXTERN) && self.kw(k + 1, kw::FN) {
                k += 1
            } else {
                break;
            }
        }
        let w = self.name(k).unwrap_or(kw::NONE);
        let named = self.name(k + 1).unwrap_or(kw::NONE);
        let next;
        if w == kw::FN && named != kw::NONE {
            let b = self.until(k + 2, end, false, false);
            if self.is(k + 2, b'<') {
                let z = self.angle(k + 2, end);
                if type_params(&self.t[k + 2..z]) > 0 {
                    n.flags |= flag::GENERIC
                }
            }
            (n.kind, n.name, n.head) = (Kind::Fn, named, r(head, b));
            next = if self.open(b, b'{') {
                let e = self.skip(b);
                n.flags |= flag::HAS_BODY;
                n.body = r(b, e);
                n.kids = self.blocks(b, e);
                e
            } else {
                (b + 1).min(end)
            };
        } else if (w == kw::STRUCT || w == kw::UNION && !self.is(k + 1, b'!') || w == kw::ENUM) && named != kw::NONE {
            let b = self.until(k + 2, end, true, false);
            (n.name, n.head) = (named, r(head, b));
            n.kind = if w == kw::STRUCT {
                Kind::Struct
            } else if w == kw::ENUM {
                Kind::Enum
            } else {
                Kind::Union
            };
            if self.open(b, b'{') {
                let e = self.skip(b);
                n.body = r(b, e);
                if w == kw::ENUM {
                    let mut j = b + 1;
                    while j < e - 1 {
                        let (a, k) = self.attrs(j, e - 1);
                        if let Some(name) = self.name(k)
                            && !a.off
                        {
                            n.kids.push(Node {
                                kind: Kind::Variant,
                                name,
                                vis: Vis::Pub,
                                flags: 0,
                                whole: r(k, k + 1),
                                head: r(k, k),
                                body: (0, 0),
                                kids: vec![],
                                leaves: vec![],
                                path: None,
                            })
                        }
                        j = k;
                        while j < e - 1 && !self.is(j, b',') {
                            j = self.skip(j)
                        }
                        j += 1;
                    }
                }
                next = e;
            } else if self.open(b, b'(') {
                let e = self.skip(b);
                n.body = r(b, e);
                n.flags |= flag::VALUE;
                next = (self.semi(e, end) + 1).min(end)
            } else {
                n.flags |= flag::VALUE;
                next = (b + 1).min(end)
            }
        } else if w == kw::TRAIT && named != kw::NONE {
            let b = self.until(k + 2, end, false, false);
            (n.kind, n.name, n.head) = (Kind::Trait, named, r(head, b));
            next = if self.open(b, b'{') {
                let e = self.skip(b);
                n.kids = self.items(b + 1, e - 1);
                e
            } else {
                (b + 1).min(end)
            };
        } else if w == kw::IMPL {
            let b = self.until(k + 1, end, false, false);
            (n.kind, n.head) = (Kind::Impl, r(k, b));
            if self.is(k + 1, b'<') && type_params(&self.t[k + 1..self.angle(k + 1, end)]) > 0 {
                n.flags |= flag::GENERIC
            }
            next = if self.open(b, b'{') {
                let e = self.skip(b);
                n.kids = self.items(b + 1, e - 1);
                e
            } else {
                n.kind = Kind::Bad;
                (b + 1).min(end)
            };
        } else if w == kw::MOD && named != kw::NONE {
            (n.kind, n.name) = (Kind::Mod, named);
            next = if self.open(k + 2, b'{') {
                let e = self.skip(k + 2);
                n.kids = self.items(k + 3, e - 1);
                e
            } else {
                n.flags |= flag::FILE;
                (self.semi(k + 2, end) + 1).min(end)
            };
        } else if w == kw::USE {
            let e = self.semi(k + 1, end);
            n.kind = Kind::Use;
            self.tree(k + 1, e, Start::Plain, vec![], &mut n.leaves);
            next = (e + 1).min(end);
        } else if w == kw::EXTERN && named == kw::CRATE {
            let e = self.semi(k + 2, end);
            n.kind = Kind::Use;
            if let Some(c) = self.name(k + 2) {
                let name = if self.kw(k + 3, kw::AS) {
                    self.name(k + 4).unwrap_or(c)
                } else {
                    c
                };
                let start = if c == kw::SELF { Start::Plain } else { Start::Global };
                n.leaves.push(Leaf {
                    start,
                    path: vec![if c == kw::SELF { kw::CRATE } else { c }],
                    name,
                    glob: false,
                    only_macros: false,
                    only_type: false,
                });
                if n.flags & flag::MACRO_USE != 0 {
                    n.leaves.push(Leaf {
                        start,
                        path: vec![c],
                        name: kw::NONE,
                        glob: true,
                        only_macros: true,
                        only_type: false,
                    })
                }
            }
            next = (e + 1).min(end);
        } else if (w == kw::EXTERN || w == kw::UNSAFE && named == kw::EXTERN) && {
            let b = self.until(k, end, false, false);
            self.open(b, b'{')
        } {
            let b = self.until(k, end, false, false);
            let e = self.skip(b);
            if !a.off {
                let v = self.items(b + 1, e - 1);
                out.extend(v)
            }
            return e;
        } else if (w == kw::CONST || w == kw::STATIC) && named != kw::NONE {
            let nm = if self.kw(k + 1, kw::MUT) { k + 2 } else { k + 1 };
            let q = self.until(nm, end, false, true);
            let e = self.semi(q, end);
            (n.kind, n.name) =
                (if w == kw::CONST { Kind::Const } else { Kind::Static }, self.name(nm).unwrap_or(kw::NONE));
            n.head = r(head, q);
            if self.is(q, b'=') {
                n.flags |= flag::HAS_BODY;
                n.body = r(q + 1, e);
                n.kids = self.blocks(q + 1, e)
            }
            next = (e + 1).min(end);
        } else if w == kw::TYPE && named != kw::NONE {
            let e = self.semi(k, end);
            (n.kind, n.name, n.head) = (Kind::Type, named, r(head, e));
            next = (e + 1).min(end);
        } else if w == kw::MACRO_RULES
            && self.is(k + 1, b'!')
            && self.name(k + 2).is_some()
            && self.t.get(k + 3).is_some_and(|t| t.t == T::Open)
        {
            let e = self.skip(k + 3);
            (n.kind, n.name, n.body) = (Kind::MacroDef, self.name(k + 2).unwrap(), r(k + 4, e - 1));
            next = e;
        } else if let Some((leaf, bang)) = self.call(k) {
            let e = self.skip(bang + 1);
            (n.kind, n.name, n.head, n.body) = (Kind::Call, *leaf.path.last().unwrap(), r(k, bang), r(bang + 2, e - 1));
            n.leaves.push(leaf);
            next = e;
        } else {
            let mut e = self.skip(i);
            while e < end && !self.is(e - 1, b';') && !matches!(self.t[e - 1], Token { t: T::Close, ch: b'}', .. }) {
                e = self.skip(e)
            }
            next = e;
        }
        n.whole = r(start, next);
        if a.off && !self.cfg.1 {
            return next;
        }
        let (name, line) = (n.name, start as u32);
        let is_type = matches!(n.kind, Kind::Struct | Kind::Enum | Kind::Union);
        out.push(n);
        if is_type {
            for (x, y) in a.derives {
                let d = self.derive(name, line, x, y);
                out.push(d)
            }
        }
        next
    }
    /// The stub for derives: one empty implementation.
    fn derive(&mut self, name: Sym, from: u32, x: usize, y: usize) -> Node {
        let a = self.extra.len();
        let std = y == x + 1
            && [
                kw::CLONE,
                kw::COPY,
                kw::DEBUG,
                kw::DEFAULT_TR,
                kw::EQ,
                kw::HASH,
                kw::ORD,
                kw::PARTIAL_EQ,
                kw::PARTIAL_ORD,
            ]
            .iter()
            .any(|k| self.kw(x, *k));
        self.extra.push(Token::ident(kw::IMPL));
        if std {
            self.extra.extend([
                Token::punct(b':', true),
                Token::punct(b':', false),
                Token::ident(kw::CORE),
                Token::punct(b':', true),
                Token::punct(b':', false),
            ])
        }
        self.extra.extend_from_slice(&self.t[x..y]);
        self.extra.extend([Token::ident(kw::FOR), Token::ident(name)]);
        self.extra_from.resize(self.extra.len(), from);
        let r = ((self.t.len() + a) as u32, (self.t.len() + self.extra.len()) as u32);
        Node {
            kind: Kind::Impl,
            name: kw::NONE,
            vis: Vis::Private,
            flags: 0,
            whole: r,
            head: r,
            body: (0, 0),
            kids: vec![],
            leaves: vec![],
            path: None,
        }
    }
    /// `a::b!` before brackets: the path and the place of the `!`.
    fn call(&self, mut i: usize) -> Option<(Leaf, usize)> {
        let (mut start, mut path) = (Start::Plain, vec![]);
        if self.is(i, b':') && self.is(i + 1, b':') {
            start = Start::Global;
            i += 2
        }
        loop {
            let s = self.name(i)?;
            if self.t[i].ch == b'$' {
                start = Start::Crate(s)
            } else {
                path.push(s)
            }
            i += 1;
            if self.is(i, b'!') && self.t.get(i + 1).is_some_and(|t| t.t == T::Open) {
                break;
            }
            if !(self.is(i, b':') && self.is(i + 1, b':')) {
                return None;
            }
            i += 2;
        }
        Some((
            Leaf {
                start,
                name: *path.last()?,
                path,
                glob: false,
                only_macros: false,
                only_type: false,
            },
            i,
        ))
    }
    fn tree(&self, mut i: usize, end: usize, mut start: Start, mut path: Vec<Sym>, out: &mut Vec<Leaf>) {
        if self.is(i, b':') {
            if path.is_empty() {
                start = Start::Global
            }
            i += 2
        }
        while i < end {
            if self.is(i, b'*') {
                out.push(Leaf { start, path, name: kw::NONE, glob: true, only_macros: false, only_type: false });
                return;
            }
            if self.open(i, b'{') {
                let close = self.skip(i) - 1;
                let mut j = i + 1;
                while j < close {
                    let mut k = j;
                    while k < close && !self.is(k, b',') {
                        k = self.skip(k)
                    }
                    if k > j {
                        self.tree(j, k, start, path.clone(), out)
                    }
                    j = k + 1
                }
                return;
            }
            let Some(s) = self.name(i) else { return };
            let mut only_type = false;
            if self.t[i].ch == b'$' {
                start = Start::Crate(s)
            } else if s == kw::SELF && !path.is_empty() {
                only_type = true
            } else {
                path.push(s)
            }
            i += 1;
            if i < end && self.is(i, b':') {
                i += 2;
                continue;
            }
            let name = if self.kw(i, kw::AS) {
                self.name(i + 1).unwrap_or(kw::UNDERSCORE)
            } else {
                path.last().copied().unwrap_or(kw::NONE)
            };
            if !path.is_empty() || start != Start::Plain {
                out.push(Leaf { start, path, name, glob: false, only_macros: false, only_type })
            }
            return;
        }
    }
    /// Items among the statements of a body. Every block that has some becomes a node.
    fn blocks(&mut self, i: usize, end: usize) -> Vec<Node> {
        let (mut items, mut subs) = (vec![], vec![]);
        self.stmts(i, end, false, &mut items, &mut subs);
        subs
    }
    fn stmts(&mut self, mut i: usize, end: usize, block: bool, items: &mut Vec<Node>, subs: &mut Vec<Node>) {
        let mut at_start = block;
        while i < end {
            if at_start && self.begins_item(i, end) {
                let mut v = vec![];
                i = self.item(i, end, &mut v);
                // blocks and items stay in the order of the text
                items.append(subs);
                items.append(&mut v);
                continue;
            }
            let t = self.t[i];
            if t.t == T::Open {
                let e = self.skip(i);
                if i > 0 && self.is(i - 1, b'!') && i > 1 && self.t[i - 2].t == T::Ident {
                    i = e;
                    at_start = t.ch == b'{';
                    continue;
                }
                if t.ch == b'{' {
                    let (mut its, mut sb) = (vec![], vec![]);
                    self.stmts(i + 1, e - 1, true, &mut its, &mut sb);
                    if its.is_empty() {
                        subs.append(&mut sb)
                    } else {
                        its.append(&mut sb);
                        subs.push(Node {
                            kind: Kind::Block,
                            name: kw::NONE,
                            vis: Vis::Private,
                            flags: 0,
                            whole: (i as u32, e as u32),
                            head: (i as u32, i as u32),
                            body: (i as u32, e as u32),
                            kids: its,
                            leaves: vec![],
                            path: None,
                        });
                    }
                } else {
                    self.stmts(i + 1, e - 1, false, items, subs)
                }
                at_start = block && t.ch == b'{';
                i = e;
                continue;
            }
            at_start = block && t.is(b';');
            i += 1;
        }
    }
    fn begins_item(&self, mut i: usize, end: usize) -> bool {
        while i < end && self.is(i, b'#') && self.open(i + 1, b'[') {
            i = self.skip(i + 1)
        }
        let Some(w) = (i < end).then(|| self.name(i)).flatten() else {
            return false;
        };
        let named = self.name(i + 1);
        match w {
            kw::FN | kw::STRUCT | kw::ENUM | kw::TRAIT | kw::MOD | kw::TYPE => named.is_some(),
            kw::USE | kw::IMPL | kw::PUB => true,
            kw::STATIC => named.is_some_and(|n| n != kw::MOVE),
            kw::EXTERN => true,
            kw::CONST => named.is_some_and(|n| n != kw::MOVE && n != kw::ASYNC),
            kw::UNSAFE => named.is_some_and(|n| [kw::FN, kw::IMPL, kw::TRAIT, kw::EXTERN].contains(&n)),
            kw::ASYNC => named == Some(kw::FN),
            kw::UNION => named.is_some() && (self.open(i + 2, b'{') || self.is(i + 2, b'<')),
            kw::MACRO_RULES => self.is(i + 1, b'!') && self.name(i + 2).is_some(),
            _ => false,
        }
    }
}
/// The number of parameters that are not lifetimes, between `<` and `>`.
fn type_params(t: &[Token]) -> usize {
    super::parse::P { t, i: 0 }.generics().0.len()
}
