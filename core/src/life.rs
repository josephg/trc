//! Names of lifetimes, and where they may be left out. They mean nothing to the rest of the compiler, so this reads the
//! text of each header once more.
use crate::lex::Token;
use crate::wording::wrong_count;
use crate::{
    glob::*,
    lex::{k, kw, s, tok},
};

/// What a lifetime that is left out stands for: it is fine; it is, except of a path; it is an error; it counts, in a
/// parameter; or nothing says which one, in a result.
#[derive(Clone, Copy, PartialEq)]
enum M {
    Any,
    Head,
    Bound,
    Count,
    Fail,
}
const MISSING: &str = "missing lifetime specifier";
/// `'_` where a lifetime is declared or has to be named.
pub const RESERVED: &str = "`'_` cannot be used here";

/// What is said of the lifetime at `q` that has no name, or of the `&` or type that lacks one. In a bound or a `where`,
/// and in the type of a constant parameter, each has to be named; elsewhere one is missing.
#[cold]
fn unnamed(g: &G, q: u32) -> &'static str {
    let is_named = crate::fail::unless_wrong(|| is_in_bound(g, q)) == Some(true);
    match g.tok(q) {
        _ if !is_named => MISSING,
        t if t.kind() == k::LIFE => RESERVED,
        t if matches!(t, k::AND | k::ANDAND) => "`&` without an explicit lifetime name cannot be used here",
        _ => MISSING,
    }
}

/// Is `q` between the `<` and `>` of the parameters of an item, or in its `where`?
fn is_in_bound(g: &G, q: u32) -> bool {
    let (from, _) = g.declaration(q);
    let mut p = from + 1;
    while p < q {
        if g.tok(p) == kw(s::WHERE) {
            return true;
        }
        let is_list = g.tok(p) == k::LT && (g.tok(p - 1) == kw(s::IMPL) || g.tok(p - 2).kind() == k::KW);
        let end = if is_list { g.skip_angles(p) } else { g.behind_tree(p) };
        if is_list && q < end {
            return true;
        }
        p = end;
    }
    false
}
/// Marks types in `W::names`.
const TYPE: u32 = 1 << 31;
struct W<'a> {
    g: &'a G,
    module: u32,
    me: u32, // name of the self type
    names: Vec<u32>,
    cand: Vec<u32>,
    fresh: u32,
    lax: bool,       // names are checked elsewhere
    long: &'a [u64], // symbols that name something with lifetimes

    // of each `for<..>` around the cursor, and `UNDERSCORE` for those left out in the parameters of a `Fn(..)` in whose
    // result it is
    ranks: Vec<u32>,
    all: bool, // in an alias: an `impl` there has all lifetimes in scope

    asyn: bool,     // in the parameters of an `async fn`, where a path has to show that it has lifetimes
    left: Vec<u32>, // where lifetimes are missing in the result that is being read
}

fn closes(t: u32) -> i32 {
    match t.kind() {
        k::GT | k::GE => 1,
        k::SHR | k::SHREQ => 2,
        _ => 0,
    }
}
impl W<'_> {
    fn t(&self, q: u32) -> u32 {
        self.g.tok(q)
    }
    /// The `<` of the list that ends before `q`, or `q` if none does.
    fn back(&self, q: u32) -> u32 {
        if closes(self.t(q - 1)) == 0 {
            return q;
        }
        let (mut p, mut d) = (q, 0);
        loop {
            p -= 1;
            let t = self.t(p);
            d += closes(t);
            d -= match t.kind() {
                k::LT => 1,
                k::SHL => 2,
                _ => 0,
            };
            if d <= 0 {
                return p;
            }
        }
    }
    /// The end of the type or, with `plus`, the bounds at `q`.
    fn ext(&self, mut q: u32, b: u32, plus: bool) -> u32 {
        let mut d = 0;
        while q < b {
            let t = self.t(q);
            match t.kind() {
                k::LT => d += 1,
                k::SHL => d += 2,
                k::GT | k::SHR | k::GE | k::SHREQ => {
                    d -= closes(t);
                    if d < 0 {
                        return q;
                    }
                }
                k::COMMA | k::SEMI | k::EQ | k::LC | k::RP | k::RB | k::RC | k::EOF if d == 0 => return q,
                k::PLUS if d == 0 && !plus => return q,
                k::KW if d == 0 && t == kw(s::WHERE) => return q,
                k::LP | k::LB | k::LC => q += t.payload(),
                _ => {}
            }
            q += 1;
        }
        b
    }
    /// Where there is a `:` in `q..e`, not within brackets.
    fn colon(&self, mut q: u32, e: u32) -> Option<u32> {
        while q < e {
            match self.t(q).kind() {
                k::COLON => return Some(q),
                k::LT => {
                    q = self.g.skip_angles(q);
                    continue;
                }
                k::LP | k::LB | k::LC => q += self.t(q).payload(),
                _ => {}
            }
            q += 1;
        }
        None
    }
    fn declare(&mut self, sym: u32, q: u32) {
        if sym == s::UNDERSCORE {
            wrong(self.g, q, RESERVED);
        }
        if sym == s::STATIC {
            wrong(self.g, q, format!("invalid lifetime parameter name: `'{}`", self.g.name(sym)));
        }
        if self.names.contains(&sym) {
            wrong(
                self.g,
                q,
                format!("lifetime name `'{}` shadows a lifetime name that is already in scope", self.g.name(sym)),
            );
        }
        self.names.push(sym);
    }
    /// The starts of the parameters in the list at `q`, each with its end, and the end of the list.
    fn heads(&self, q: u32, mut f: impl FnMut(u32, u32)) -> u32 {
        let end = self.g.skip_angles(q);
        let mut p = q + 1;
        while p < end {
            if self.t(p) == k::HASH {
                p = self.g.generic_attrs(p);
                continue;
            }
            if closes(self.t(p)) != 0 {
                break;
            }
            let mut e = self.ext(p, end, true);
            if self.t(e) == k::EQ {
                e = self.ext(e + 1, end, true);
            }
            f(p, e);
            if self.t(e) != k::COMMA {
                break;
            }
            p = e + 1;
        }
        end
    }
    /// Declares the lifetimes in the list at `q`. Returns its end.
    fn list(&mut self, q: u32) -> u32 {
        let mut l = vec![];
        // Types may be named like others that have lifetimes.
        let end = self.heads(q, |p, _| {
            let t = self.t(p);
            if t.kind() == k::LIFE || t.kind() == k::IDENT && self.long[(t >> 12) as usize] >> (t >> 6 & 63) & 1 != 0 {
                l.push(p);
            }
        });
        for p in l {
            let t = self.t(p);
            if t.kind() == k::LIFE {
                self.declare(t.payload(), p);
            } else {
                self.names.push(TYPE | t.payload());
            }
        }
        end
    }
    /// How many lifetimes the type or trait has whose path ends at `q`.
    fn lifes(&self, q: u32) -> u32 {
        let sym = self.t(q).payload();
        if self.long[sym as usize / 64] >> (sym % 64) & 1 == 0 {
            0
        } else {
            self.takes(q).unwrap_or(0)
        }
    }
    /// The same, `None` if it is not one of them, or unknown.
    fn takes(&self, q: u32) -> Option<u32> {
        let p = self.list_of(self.meant(q)?)?;
        if p == 0 {
            return Some(0);
        }
        let mut n = 0;
        self.heads(p, |p, _| n += (self.t(p).kind() == k::LIFE) as u32);
        Some(n)
    }
    /// The list of the parameters of `x`, if there are lifetimes in it.
    fn list_of(&self, x: Def) -> Option<u32> {
        let g = self.g;
        Some(match dk(x) {
            d::TYPE => g.adt(x.ty()).map_or(0, |a| a.lt),
            d::ALIAS => g.aliases[AliasId::of(x)].lt,
            d::TRAIT => g.traits[TraitId::at(di(x) as u32)].lt,
            _ => return None,
        })
    }
    /// What the path that ends at `q` names, if it is certain.
    fn meant(&self, q: u32) -> Option<Def> {
        let (g, sym) = (self.g, self.t(q).payload());
        let mut p = q;
        while self.t(p - 1) == k::PATH && matches!(self.t(p - 2).kind(), k::IDENT | k::KW) {
            p -= 2;
        }
        if self.t(p - 1) == k::PATH || p == q && self.names.contains(&(TYPE | sym)) {
            return None;
        }
        let mut x = match self.t(p).payload() {
            s::SELFTY => return None,
            s::CRATE => mkdef(d::MOD, g.root.peek()),
            n if self.t(p - 1) == k::PATH => g.colons(self.module, p, n, 0),
            s::SELF => mkdef(d::MOD, g.real(self.module)),
            s::SUPER => mkdef(d::MOD, g.real(g.modules[g.real(self.module) as usize].parent)),
            n => match g.lexical(self.module, n, 0) {
                Def::NONE => match g.outside(self.module, n) {
                    Def::NONE => g.scoped(self.module, n, 0),
                    x => x,
                },
                x => x,
            },
        };
        while p < q {
            if dk(x) != d::MOD {
                return None;
            }
            p += 2;
            x = g.lookup(di(x) as u32, self.t(p).payload(), 0);
        }
        Some(x)
    }
    /// The path that ends at `q` has the arguments at `i`: are there as many lifetimes as it takes?
    fn count(&self, q: u32, i: u32) {
        let mut n = 0;
        let e = self.heads(i, |p, _| n += (self.t(p).kind() == k::LIFE) as u32);
        if matches!(self.t(e), k::EQ | k::COLON) {
            return;
        } // `Item<'a> = T`
        if let Some(c) = self.takes(q) {
            if c != n {
                let of = self.meant(q).map_or("item", |x| crate::wording::kind_of_def(self.g, x));
                self.g.fault(wrong_count(q, of, "", "lifetime", (c, c), n));
            }
        }
    }
    fn left(&mut self, q: u32, m: M, path: u32) {
        match m {
            M::Any => {}
            M::Head => {
                if path != 0 {
                    wrong(self.g, q, "implicit elided lifetime not allowed here");
                }
            }
            M::Bound => wrong(self.g, q, unnamed(self.g, q)),
            M::Fail => self.left.extend((0..path.max(1)).map(|_| q)),
            M::Count if path != 0 && self.asyn => wrong(self.g, q, "implicit elided lifetime not allowed here"),
            M::Count => {
                for _ in 0..path.max(1) {
                    self.fresh += 1;
                    self.cand.push(u32::MAX - self.fresh);
                }
            }
        }
    }
    /// The parameters in the group at `q`: is there one lifetime that those left out in the result can stand for?
    /// `sure`: a parameter always has a pattern.
    fn params(&mut self, q: u32, sure: bool) -> bool {
        let (g, end) = (self.g, q + self.t(q).payload());
        // `None`: no lifetime so far; else whether there is one only.
        let (mut r, mut own, mut p, mut first) = (None, false, q + 1, true);
        while p < end {
            p = g.present(p, end, |q| g.skip_field(q, end));
            if p >= end {
                break;
            }
            self.cand.clear();
            if sure && first {
                let mut i = p;
                let by = self.t(i) == k::AND;
                if by {
                    i += 1;
                    if self.t(i).kind() == k::LIFE {
                        i += 1;
                    }
                }
                if self.t(i) == kw(s::MUT) {
                    i += 1;
                }
                if self.t(i) == kw(s::SELF) {
                    first = false;
                    if by {
                        own = true;
                        r = Some(true);
                    }
                    let e = self.ext(i + 1, end, true);
                    if self.t(i + 1) == k::COLON {
                        r = self.of_self(i + 2, e);
                        own = r.is_some();
                    }
                    self.scan(p, e, M::Any);
                    p = e + 1;
                    continue;
                }
            }
            first = false;
            if sure {
                while self.t(p) != k::COLON {
                    if matches!(self.t(p).kind(), k::LP | k::LB | k::LC) {
                        p += self.t(p).payload();
                    }
                    p += 1;
                    if p >= end {
                        return true;
                    }
                }
                p += 1;
            } else if self.t(p + 1) == k::COLON {
                p += 2;
            }
            let e = self.ext(p, end, true);
            self.scan(p, e, M::Count);
            if !own && !self.cand.is_empty() {
                r = Some(r.is_none() && self.cand.iter().all(|c| *c == self.cand[0]));
            }
            p = e + 1;
        }
        self.cand.clear();
        r == Some(true)
    }
    /// The same for the type of `self`: only references in it count that have `Self` anywhere behind them, as in
    /// `&Arc<Self>`.
    fn of_self(&mut self, a: u32, b: u32) -> Option<bool> {
        let mut l = vec![];
        for q in a..b {
            if !matches!(self.t(q), k::AND | k::ANDAND) {
                continue;
            }
            let mut i = q + 1;
            let mut l1 = u32::MAX - q;
            if self.t(i).kind() == k::LIFE {
                if self.t(i).payload() != s::UNDERSCORE {
                    l1 = self.t(i).payload();
                }
                i += 1;
            }
            let end = self.ext(i, b, false);
            if !(i..end).any(|i| {
                self.t(i) == kw(s::SELFTY)
                    || self.t(i).kind() == k::IDENT && self.t(i).payload() == self.me && self.t(i + 1) != k::PATH
            }) {
                continue;
            }
            l.push(l1);
            // The first of `&&` never has a name.
            if self.t(q) == k::ANDAND {
                l.push(u32::MAX / 2 - q);
            }
        }
        if l.is_empty() {
            None
        } else {
            Some(l.iter().all(|x| *x == l[0]))
        }
    }
    /// `scan` of the result of a fn. All lifetimes that are missing there are one error.
    fn result(&mut self, a: u32, b: u32, m: M) {
        let around = std::mem::take(&mut self.left);
        self.scan(a, b, m);
        let left = std::mem::replace(&mut self.left, around);
        if let Some(first) = left.first() {
            let many = if left.len() > 1 { "s" } else { "" };
            wrong(self.g, *first, format!("{MISSING}{many}"));
        }
    }
    /// `(..) -> T` of a type, with the cursor at `(`. Returns its end.
    fn nested(&mut self, q: u32, b: u32, m: M) -> u32 {
        let c = std::mem::take(&mut self.cand);
        let asyn = std::mem::replace(&mut self.asyn, false);
        let ok = self.params(q, false);
        self.asyn = asyn;
        let unnamed = self.cand.iter().any(|c| *c > u32::MAX / 2);
        self.cand = c;
        let q = q + self.t(q).payload() + 1;
        if self.t(q) != k::ARROW {
            return q;
        }
        let e = self.ext(q + 1, b, false);
        let n = self.cand.len();
        if unnamed {
            self.ranks.push(s::UNDERSCORE);
        }
        self.result(
            q + 1,
            e,
            if !ok {
                M::Fail
            } else if m == M::Count {
                m
            } else {
                M::Any
            },
        );
        if unnamed {
            self.ranks.pop();
        }
        // None of them is one of the fn around it, also if it has a name.
        self.cand.truncate(n);
        e
    }
    /// Fails if the `impl` at `q` has one of the lifetimes in `ranks`: it says so, or it has all that there are.
    #[cold]
    fn captures(&self, q: u32, b: u32) {
        let e = self.ext(q + 1, b, true);
        let has = |x: u32| (q..e).any(|p| self.t(p) == x);
        let lists = (q..e).any(|p| self.t(p) == kw(s::USE) && self.t(p + 1) == k::LT);
        let implied = !lists && (self.all || self.g.edition_of(q) >= "2024");
        // Within it `'_` may belong to another `Fn(..) -> ..`.
        let named = self
            .ranks
            .iter()
            .any(|r| has(tok(k::LIFE, *r)) && !(*r == s::UNDERSCORE && has(k::ARROW)));
        if implied || named {
            // What is around it: `dyn Fn() -> impl Trait`, or another `impl`.
            let begins = |q: &u32| self.t(*q) == kw(s::DYN) || self.t(*q) == kw(s::IMPL);
            let outer = match (1..q).rev().find(begins) {
                Some(at) if self.t(at) == kw(s::DYN) => "`dyn` type",
                _ => "outer `impl Trait`",
            };
            wrong(self.g, q, &format!("`impl Trait` cannot capture higher-ranked lifetime from {outer}"));
        }
    }
    /// The lifetime at `q` in a `use<..>` has to be a parameter, or with `'_` the only one that it can be.
    #[cold]
    fn captured(&mut self, q: u32, m: M) {
        match self.t(q).payload() {
            s::UNDERSCORE => self.left(q, m, 0),
            s::STATIC => {
                wrong(self.g, q, "expected lifetime parameter in `use<...>` precise captures list, found `'static`")
            }
            n if !self.lax && !self.names.contains(&n) => undeclared(self.g, q),
            _ => {}
        }
    }
    /// Checks the types and bounds in `a..b`.
    fn scan(&mut self, a: u32, b: u32, m: M) {
        let g = self.g;
        let mut q = a;
        while q < b {
            let t = self.t(q);
            match t.kind() {
                k::HASH => {
                    q += 1;
                    q += self.t(q).payload();
                }
                k::AND | k::ANDAND => {
                    if t == k::ANDAND {
                        self.left(q, m, 0);
                    }
                    if self.t(q + 1).kind() != k::LIFE {
                        self.left(q, m, 0);
                    }
                }
                k::LIFE => {
                    let n = t.payload();
                    if self.t(q + 1).kind() == k::LIFE {
                        fail(
                            q + 1,
                            format!("expected one of `+` or `,`, found `'{}`", g.name(self.t(q + 1).payload())),
                        );
                    }
                    if n == s::UNDERSCORE {
                        self.left(q, m, 0);
                    } else if self.lax || n == s::STATIC || self.names.contains(&n) {
                        if m == M::Count {
                            self.cand.push(n);
                        }
                    } else {
                        undeclared(g, q);
                    }
                }
                k::LB => {
                    let end = q + t.payload();
                    let mut i = q + 1;
                    while i < end && self.t(i) != k::SEMI {
                        if matches!(self.t(i).kind(), k::LP | k::LB | k::LC) {
                            i += self.t(i).payload();
                        }
                        i += 1;
                    }
                    self.scan(q + 1, i, m);
                    q = end;
                }
                k::LC => q += t.payload(),
                k::MACID => {
                    q += 1;
                    if matches!(self.t(q + 1).kind(), k::LP | k::LB | k::LC) {
                        q += 1 + self.t(q + 1).payload();
                    }
                }
                k::KW
                    if t == kw(s::FOR)
                        && self.t(q + 1) == k::LT
                        && (self.t(q + 2).kind() == k::LIFE || matches!(self.t(q + 2), k::GT | k::HASH)) =>
                {
                    let n = self.names.len();
                    let p = self.list(q + 1);
                    // The type in a `where` with its bounds, or one bound.
                    let mut e = self.ext(p, b, false);
                    if let Some(c) = self.colon(p, e) {
                        e = self.ext(p, b, true);
                        let mut i = c;
                        while i < e {
                            match self.t(i).kind() {
                                k::LT => {
                                    i = g.skip_angles(i);
                                    continue;
                                }
                                k::LP | k::LB | k::LC => i += self.t(i).payload(),
                                k::KW
                                    if self.t(i) == kw(s::FOR)
                                        && n != self.names.len()
                                        && self.t(i + 1) == k::LT
                                        && self.t(i + 2) != k::GT =>
                                {
                                    wrong(g, i, "nested quantification of lifetimes")
                                }
                                _ => {}
                            }
                            i += 1;
                        }
                    }
                    let (r, c) = (self.ranks.len(), self.cand.len());
                    self.ranks.extend_from_slice(&self.names[n..]);
                    self.scan(p, e, m);
                    self.unnamed_inputs(n, p, e);
                    // Its own lifetimes are not those of the parameters.
                    for i in (c..self.cand.len()).rev() {
                        if self.names[n..].contains(&self.cand[i]) {
                            self.cand.remove(i);
                        }
                    }
                    self.ranks.truncate(r);
                    self.names.truncate(n);
                    q = e;
                    continue;
                }
                k::KW if t == kw(s::IMPL) && m == M::Count => {
                    let e = self.ext(q + 1, b, true);
                    let c = std::mem::take(&mut self.cand);
                    self.scan(q + 1, e, M::Bound);
                    self.cand = c;
                    q = e;
                    continue;
                }
                k::KW if t == kw(s::IMPL) && !self.ranks.is_empty() => self.captures(q, b),
                k::KW if t == kw(s::DYN) => {
                    if !self.one_bound(q + 1, b)
                        && !self.lax
                        && q > a
                        && matches!(self.t(q - 1), k::LT | k::COMMA | k::EQ)
                    {
                        self.deduced(a, q);
                    }
                }
                k::KW if t == kw(s::FN) && self.t(q + 1).kind() == k::LP => {
                    q = self.nested(q + 1, b, m);
                    continue;
                }
                k::KW if t == kw(s::USE) && self.t(q + 1) == k::LT => {
                    let end = g.skip_angles(q + 1);
                    for q in q + 2..end {
                        if self.t(q).kind() == k::LIFE {
                            self.captured(q, m);
                        }
                    }
                    q = end;
                    continue;
                }
                k::IDENT => {
                    let n = self.t(q + 1);
                    if n.kind() == k::LP {
                        q = self.nested(q + 1, b, m);
                        continue;
                    }
                    // What an `=` follows is a name in `Trait<Name = T>`, but at the end it is the type of a constant.
                    if q + 1 >= b || !matches!(n, k::COLON | k::PATH | k::EQ) || n == k::PATH && self.t(q + 2) == k::LT
                    {
                        let i = if n == k::PATH { q + 2 } else { q + 1 };
                        if self.t(i) == k::LT && self.t(i + 1).kind() == k::LIFE {
                            self.count(q, i);
                        } else {
                            let c = self.lifes(q);
                            if c != 0 {
                                self.left(q, m, c);
                            }
                        }
                    }
                }
                _ => {}
            }
            q += 1;
        }
    }
    /// Of the bounds at `q` of a `dyn`, only one may be a lifetime.
    fn one_bound(&self, mut q: u32, b: u32) -> bool {
        let mut one = false;
        while q < b {
            if self.t(q).kind() == k::LIFE {
                if one {
                    fail(q, "only a single explicit lifetime bound is permitted");
                }
                one = true;
            }
            q = self.ext(q, b, false);
            if self.t(q) != k::PLUS {
                return one;
            }
            q += 1;
        }
        one
    }
    /// The `dyn` at `q` says no lifetime and is an argument in a `<..>` behind `a`: does it follow from there? Not if
    /// the parameter has bounds with several lifetimes, nor for an associated type of a trait that has some.
    #[cold]
    fn deduced(&self, a: u32, q: u32) {
        let (mut p, mut d, mut commas) = (q - 1, 0, 0);
        loop {
            if p <= a {
                return;
            }
            let t = self.t(p);
            match t.kind() {
                k::LT if d == 0 => break,
                k::LT => d -= 1,
                k::SHL => d -= 2,
                k::GT | k::SHR => d += closes(t),
                k::COMMA if d == 0 => commas += 1,
                k::LP | k::LB | k::LC if d == 0 => return,
                k::LP | k::LB | k::LC => d -= 1,
                k::RP | k::RB | k::RC => d += 1,
                _ => {}
            }
            if d < 0 {
                return;
            }
            p -= 1;
        }
        let owner = if self.t(p - 1) == k::PATH { p - 2 } else { p - 1 };
        if self.t(owner).kind() != k::IDENT {
            return;
        }
        // The trait itself may say it.
        let mut e = q + 1;
        while self.t(e + 1) == k::PATH {
            e += 2;
        }
        match self.meant(e) {
            Some(x) if dk(x) == d::TRAIT && !self.says(TraitId::at(di(x) as u32).into()) => {}
            _ => return,
        }
        let Some(x) = self.meant(owner) else { return };
        let bound = self.t(q - 1) == k::EQ;
        if bound && dk(x) != d::TRAIT {
            return;
        }
        // `Item<'a> = dyn ..`
        let own = bound && (self.back(q - 1)..q).any(|q| self.t(q).kind() == k::LIFE);
        let Some(list) = self.list_of(x).filter(|l| *l != 0 || own) else {
            return;
        };
        let unclear = bound || {
            let (mut lifes, mut types) = (0, vec![]);
            self.heads(list, |p, e| {
                if self.t(p).kind() == k::LIFE {
                    lifes += 1
                } else {
                    types.push((p, e))
                }
            });
            let given = {
                let mut n = 0;
                self.heads(p, |p, _| n += (self.t(p).kind() == k::LIFE) as usize);
                n
            };
            let Some(&(p, e)) = types.get(commas - given.min(commas)) else {
                return;
            };
            let mut l: Vec<u32> = (p + 1..e)
                .filter(|q| matches!(self.t(q - 1), k::COLON | k::PLUS))
                .map(|q| self.t(q))
                .filter(|t| t.kind() == k::LIFE)
                .collect();
            l.sort_unstable();
            l.dedup();
            dk(x) == d::TYPE && lifes != 0 && l.len() > 1
        };
        if unclear {
            wrong(self.g, q, "cannot deduce the lifetime bound for this trait object type from context");
        }
    }
    /// May the header of trait `tr`, or of one above it, have a lifetime as a bound?
    fn says(&self, tr: Asks) -> bool {
        let x = &self.g.traits[tr.expect_trait()];
        let mut e = x.tok;
        while !matches!(self.t(e).kind(), k::LC | k::SEMI | k::EOF) {
            if self.t(e).kind() == k::LIFE {
                return true;
            }
            e += 1;
        }
        self.g
            .bounds
            .slice(x.b0 as usize, x.ns as usize)
            .iter()
            .any(|b| b.tr != tr && b.tr.is_trait() && self.says(b.tr))
    }
    /// Of `for<'a>` before `a..b`, whose lifetimes are `names[n..]`: does a result or an associated type name one that
    /// no input does?
    #[cold]
    fn unnamed_inputs(&self, n: usize, a: u32, b: u32) {
        let mut bounds = vec![];
        // `Type: Bound + Bound`, where the type is an input of each, or a single bound or type of fns.
        let colon = self.colon(a, b);
        let mut q = colon.map_or(a, |c| c + 1);
        while q < b {
            let e = self.ext(q, b, false);
            bounds.push((q, e));
            q = e + 1;
        }
        for (q, e) in bounds {
            let (mut inputs, mut outputs) = (vec![], vec![]);
            if let Some(c) = colon {
                inputs.push((a, c));
            }
            let is_fn = self.ins_and_outs(q, e, &mut inputs, &mut outputs);
            for life in self.names[n..].iter().filter(|l| **l & TYPE == 0).map(|l| tok(k::LIFE, *l)) {
                if inputs.iter().any(|(a, b)| self.constrains(*a, *b, life)) {
                    continue;
                }
                let Some((at, _, name)) = outputs.iter().find(|(a, b, _)| (*a..*b).any(|q| self.t(q) == life)) else {
                    continue;
                };
                let life = self.g.name(life.payload());
                if is_fn {
                    fail(
                        *at,
                        format!(
                            "return type references lifetime `'{life}`, which is not constrained by the fn input types"
                        ),
                    );
                }
                // It is told where the name is.
                let at = if *name == 0 {
                    *at
                } else {
                    let mut p = *at - 2;
                    while self.t(p).payload() != *name || self.t(p).kind() != k::IDENT {
                        p -= 1;
                    }
                    p
                };
                fail(
                    at,
                    format!(
                        "binding for associated type `{}` references lifetime `'{life}`, which does not appear in \
                        the trait input types",
                        if *name == 0 { "Output" } else { self.g.name(*name) }
                    ),
                );
            }
        }
    }
    /// The inputs and outputs of the bound or type of fns at `q..e`, each output with its name, 0 for that behind `->`.
    /// Is it a type of fns?
    fn ins_and_outs(
        &self,
        mut q: u32,
        e: u32,
        inputs: &mut Vec<(u32, u32)>,
        outputs: &mut Vec<(u32, u32, u32)>,
    ) -> bool {
        let mut is_fn = false;
        while q < e {
            let t = self.t(q);
            is_fn |= t == kw(s::FN);
            match t.kind() {
                k::LP => {
                    let close = q + t.payload();
                    inputs.push((q + 1, close));
                    if self.t(close + 1) == k::ARROW {
                        outputs.push((close + 2, e, 0));
                    }
                    return is_fn;
                }
                k::LT => {
                    self.heads(q, |a, b| {
                        // `Name<..> = T`: what the name takes is an input.
                        let mut p = a + 1;
                        if self.t(p) == k::LT {
                            p = self.g.skip_angles(p);
                        }
                        if self.t(a).kind() == k::IDENT && self.t(p) == k::EQ {
                            inputs.push((a, p));
                            outputs.push((p + 1, b, self.t(a).payload()));
                        } else {
                            inputs.push((a, b));
                        }
                    });
                    return is_fn;
                }
                _ => q += 1,
            }
        }
        is_fn
    }
    /// Does an input at `a..b` tell what `life` is? The arguments of `<T as Trait<'a>>::X` do not.
    fn constrains(&self, a: u32, b: u32, life: u32) -> bool {
        let mut q = a;
        while q < b {
            if self.t(q) == life {
                return true;
            }
            if self.t(q) == k::LT && !(self.t(q - 1).kind() == k::IDENT || self.t(q - 1) == k::PATH) {
                q = self.g.skip_angles(q);
                continue;
            }
            q += 1;
        }
        false
    }
    /// The list of parameters at `lt`, or 0.
    fn generics(&mut self, lt: u32) {
        if lt != 0 {
            let mut l = vec![];
            self.list(lt);
            self.heads(lt, |p, e| l.push((p, e)));
            for (p, e) in l {
                self.scan(p, e, M::Bound);
            }
        }
    }
    fn func(&mut self, f: &Func) {
        let g = self.g;
        if f.nb > 1 && self.repeats(f.b0, f.nb as u32) {
            let pe = f.sig + self.t(f.sig).payload();
            self.unclear(self.back(f.sig), g.find_where(pe), if f.has_body() { f.body() } else { self.semi(pe) });
        }
        let a = self.back(f.sig);
        let pe = f.sig + self.t(f.sig).payload();
        let end = if f.has_body() { f.body() } else { self.semi(pe) };
        // Most need no more than one look.
        let (mut q, mut some, mut life) = (a, false, false);
        loop {
            let t = self.t(q);
            let out = q < f.sig || q > pe;
            match t.kind() {
                k::LIFE => {
                    life = true;
                    break;
                }
                // Types with lifetimes of their own.
                k::ARROW if !out => life = true,
                k::KW if !out && t == kw(s::IMPL) => life = true,
                k::AND | k::ANDAND if out => some = true,
                k::IDENT if out => some |= self.long[(t >> 12) as usize] >> (t >> 6 & 63) & 1 != 0,
                _ => {}
            }
            q += 1;
            if q >= end {
                break;
            }
        }
        if !life && !some && !f.asyn {
            return;
        }
        let by_ref = self.t(f.sig + 1) == k::AND
            && f.has_self
            && (self.t(f.sig + 2) == kw(s::SELF) || self.t(f.sig + 3) == kw(s::SELF));
        if !life && by_ref && a == f.sig && g.find_where(pe) == 0 {
            return;
        }
        let n = self.names.len();
        if a != f.sig {
            self.generics(a);
        }
        self.asyn = f.asyn;
        let ok = self.params(f.sig, f.has_body() || !f.home.is_own() || f.cabi);
        self.asyn = false;
        let w = match g.find_where(pe) {
            0 => end,
            w => w,
        };
        self.result(pe + 1, w.min(end), if ok { M::Any } else { M::Fail });
        self.scan(w + 1, end, M::Bound);
        self.names.truncate(n);
    }
    /// The fields in the group at `q`.
    fn fields(&mut self, q: u32) {
        let (g, end) = (self.g, q + self.t(q).payload());
        let mut p = q + 1;
        while p < end {
            p = g.present(p, end, |q| g.skip_field(q, end));
            let e = g.skip_field(p, end);
            self.scan(p, e.min(end), M::Bound);
            p = e;
        }
    }
    fn adt(&mut self, a: &Adt) {
        let g = self.g;
        let lt = a.lt.max(a.gt & !GC);
        self.generics(lt);
        // Not all bounds in a `where` are in the list.
        if lt != 0 && a.wh != 0 || a.nb > 1 && self.repeats(a.b0, a.nb) {
            self.unclear(
                lt,
                a.wh,
                if a.kind == Form::Named || a.is_enum() {
                    a.tok
                } else {
                    self.semi(a.wh)
                },
            );
        }
        if lt != 0 {
            self.scan(g.skip_angles(lt), a.tok, M::Bound);
        }
        if !a.is_enum() {
            if a.kind != Form::Unit {
                self.fields(a.tok);
                let q = a.tok + self.t(a.tok).payload() + 1;
                if self.t(q) == kw(s::WHERE) {
                    let e = self.semi(q);
                    self.scan(q + 1, e, M::Bound);
                }
            }
            return;
        }
        let (mut p, end) = (a.tok + 1, a.tok + self.t(a.tok).payload());
        while p < end {
            if self.t(p) == k::HASH {
                let (q, r) = crate::collect::variant_attrs(g, p);
                p = if r & crate::collect::OFF != 0 {
                    g.skip_variant(q)
                } else {
                    q
                };
                continue;
            }
            p += 1;
            if matches!(self.t(p).kind(), k::LP | k::LC) {
                self.fields(p);
                p += self.t(p).payload() + 1;
            }
            if self.t(p) == k::EQ {
                p = g.skip_expr(p + 1);
            }
            p += 1;
        }
    }
    fn semi(&self, mut q: u32) -> u32 {
        while !matches!(self.t(q), k::SEMI | k::EOF) {
            if matches!(self.t(q).kind(), k::LP | k::LB | k::LC) {
                q += self.t(q).payload();
            }
            q += 1;
        }
        q
    }
    fn konst(&mut self, tok: u32, m: M) {
        if self.t(tok) == k::COLON {
            let e = self.ext(tok + 1, u32::MAX, true);
            self.scan(tok + 1, e, m);
        }
    }
    /// An associated type, from after its name.
    fn assoc(&mut self, q: u32) {
        let n = self.names.len();
        if self.t(q) == k::LT {
            self.generics(q);
        }
        let e = self.semi(q);
        self.scan(if self.t(q) == k::LT { self.g.skip_angles(q) } else { q }, e, M::Bound);
        self.names.truncate(n);
    }
    /// Declares what the header of `im` does.
    fn enter(&mut self, im: &Impl) {
        (self.module, self.me) = (im.module, 0);
        self.names.clear();
        self.generics(im.lt.max(im.gt & !GC));
        let mut q = if im.for_tok != 0 { im.for_tok + 1 } else { im.ty_tok };
        while self.t(q + 1) == k::PATH {
            q += 2;
        }
        if self.t(q).kind() == k::IDENT {
            self.me = self.t(q).payload();
        }
    }
    /// The header, and the associated types.
    fn imp(&mut self, im: &Impl) {
        let g = self.g;
        self.enter(im);
        let e = self.ext(im.ty_tok, u32::MAX, true);
        self.scan(im.ty_tok, e, M::Head);
        if im.for_tok != 0 {
            let t = &g.timpls[im.id];
            if t.nb > 1 && self.repeats(t.b0, t.nb) {
                self.unclear(im.lt.max(im.gt & !GC), e, u32::MAX);
            }
        }
        if self.t(e) == kw(s::WHERE) {
            let mut b = e + 1;
            while self.t(b).kind() != k::LC {
                b = self.ext(b, u32::MAX, true) + 1;
                if self.t(b - 1).kind() == k::LC {
                    b -= 1;
                }
            }
            self.scan(e + 1, b, M::Bound);
        }
        let mut any = false;
        for (_, x, _) in g.items(im) {
            if dk(*x) == d::ATYPE {
                self.assoc(g.type_at[di(*x)]);
                if im.for_tok != 0 && !im.neg {
                    crate::outlive::assoc(g, im, g.type_at[di(*x)]);
                }
                any = true;
            }
        }
        if any && self.names.iter().any(|n| *n & TYPE == 0) {
            self.constrained(im, e);
        }
    }
    /// Do the trait and the type of `im`, which end at `e`, or a bound on an associated type, say what the lifetimes
    /// are that its associated types name?
    #[cold]
    fn constrained(&self, im: &Impl, e: u32) {
        let g = self.g;
        let mut l = vec![];
        self.heads(im.lt.max(im.gt & !GC), |p, _| {
            if self.t(p).kind() == k::LIFE {
                l.push(p);
            }
        });
        let mut q = im.ty_tok;
        while q < e {
            // `<T as Trait<'a>>::X` says nothing.
            if self.t(q) == k::LT && !(self.t(q - 1).kind() == k::IDENT || self.t(q - 1) == k::PATH) {
                q = g.skip_angles(q);
                continue;
            }
            l.retain(|p| self.t(*p) != self.t(q));
            q += 1;
        }
        // `X = &'a T` in the bounds: more than rustc takes, which looks whether the rest is known.
        let mut b = im.lt.max(im.gt & !GC);
        while !l.is_empty() && self.t(b).kind() != k::LC {
            if self.t(b) == k::EQ {
                let e = self.ext(b + 1, u32::MAX, false);
                while b < e {
                    l.retain(|p| self.t(*p) != self.t(b));
                    b += 1;
                }
            }
            b += 1;
        }
        if l.is_empty() {
            return;
        }
        for (_, x, _) in g.items(im) {
            if dk(*x) == d::ATYPE {
                let q = g.type_at[di(*x)];
                for q in q..self.semi(q) {
                    if let Some(p) = l.iter().find(|p| self.t(**p) == self.t(q)) {
                        wrong(
                            g,
                            *p,
                            format!(
                                "the lifetime parameter `'{}` is not constrained by the impl trait, self type, or \
                                predicates",
                                g.name(self.t(q).payload())
                            ),
                        );
                    }
                }
            }
        }
    }
    fn tr(&mut self, x: &Trait) {
        let g = self.g;
        self.generics(x.lt.max(x.gt & !GC));
        let mut e = x.tok;
        while self.t(e).kind() != if x.is_alias() { k::SEMI } else { k::LC } {
            e = self.ext(e + 1, u32::MAX, true);
        }
        self.scan(x.tok, e, M::Bound);
        for f in g.fns.slice(x.f0, x.nf as usize) {
            self.func(f);
        }
        for c in g.consts.slice(x.c0, x.nc as usize) {
            self.konst(c.tok, M::Head);
        }
        for a in g.atys.slice(x.t0, x.nt as usize) {
            if a.name != s::IMPL {
                let q = self.back(a.tok);
                self.assoc(q);
            }
        }
    }
    /// Is one of these bounds there twice, if lifetimes do not count?
    fn repeats(&self, b0: u32, n: u32) -> bool {
        let l = self.g.bounds.slice(b0 as usize, n as usize);
        (1..l.len()).any(|i| l[..i].contains(&l[i]))
    }
    /// Two bounds that differ only in their lifetimes: nothing says which one is meant. `lt`: the parameters, or a
    /// token before none; `wh..end`: the `where`, if there is one.
    #[cold]
    fn unclear(&self, lt: u32, wh: u32, end: u32) {
        // Where it is, all of its tokens, and those without lifetimes.
        let mut seen: Vec<(u32, Vec<u32>, Vec<u32>)> = vec![];
        let mut add = |a: u32, c: u32, e: u32, binder: &[u32]| {
            let mut q = c + 1;
            while q < e {
                let (from, end) = (q, self.ext(q, e, false));
                q = end + 1;
                let mut names = binder.to_vec();
                let mut b = from;
                if self.t(b) == kw(s::FOR) {
                    b = self.binder(b, &mut names);
                }
                if self.t(b).kind() == k::LIFE || b >= end {
                    continue;
                }
                let all: Vec<u32> = (a..c + 1)
                    .chain(b..end)
                    .map(|q| self.t(q))
                    .filter(|t| closes(*t) == 0 /* half of a `>>` may be there */)
                    .map(|t| {
                        names
                            .iter()
                            .position(|n| *n == t)
                            .map_or(t, |i| tok(k::LIFE, (1 << 25) + i as u32))
                    })
                    .collect();
                let bare: Vec<u32> = all.iter().map(|t| if t.kind() == k::LIFE { k::LIFE } else { *t }).collect();
                if let Some(x) = seen.iter().find(|x| x.2 == bare && x.1 != all) {
                    wrong(
                        self.g,
                        x.0,
                        "type annotations needed: another bound differs from this one only in its lifetimes",
                    );
                }
                seen.push((a, all, bare));
            }
        };
        if self.t(lt) == k::LT {
            self.heads(lt, |p, _| {
                if self.t(p).kind() == k::IDENT && self.t(p + 1) == k::COLON {
                    add(p, p + 1, self.ext(p + 2, u32::MAX, true), &[]);
                }
            });
        }
        if wh == 0 || self.t(wh) != kw(s::WHERE) {
            return;
        }
        let mut p = wh + 1;
        while p < end && !matches!(self.t(p).kind(), k::LC | k::SEMI | k::EOF) {
            let e = self.ext(p, end, true);
            let mut names = vec![];
            let a = if self.t(p) == kw(s::FOR) && self.t(p + 1) == k::LT {
                self.binder(p, &mut names)
            } else {
                p
            };
            if let Some(c) = self.colon(a, e) {
                if self.t(a).kind() != k::LIFE {
                    add(a, c, e, &names);
                }
            }
            if self.t(e) != k::COMMA {
                break;
            }
            p = e + 1;
        }
    }
    /// Behind the `for<..>` at `q`, whose lifetimes come to `names`.
    fn binder(&self, q: u32, names: &mut Vec<u32>) -> u32 {
        let e = self.g.skip_angles(q + 1);
        names.extend((q + 2..e).map(|q| self.t(q)).filter(|t| t.kind() == k::LIFE));
        e
    }
    /// How many of the lifetimes of `f` are known before its arguments are, and how many it has.
    fn early(&self, f: &Func) -> (usize, usize) {
        let g = self.g;
        let life = |q: u32| self.t(q).kind() == k::LIFE;
        let (a, pe) = (self.back(f.sig), f.sig + self.t(f.sig).payload());
        let end = if f.has_body() { f.body() } else { self.semi(pe) };
        let wh = match g.find_where(pe) {
            0 => end,
            x => x.min(end),
        };
        let mut own = vec![];
        if a != f.sig {
            self.heads(a, |p, _| {
                if life(p) {
                    own.push(p);
                }
            });
        }
        let has = |a: u32, b: u32, n: u32| (a..b).any(|q| self.t(q) == n);
        // Known only from the arguments: those that bounds do not name and that are in parameters, or nowhere.
        let mut bound = vec![];
        let mut q = f.sig + 1;
        // `impl Trait<'a>` is a parameter with a bound.
        while q < pe {
            if self.t(q) == kw(s::IMPL) {
                let e = self.ext(q + 1, pe, true);
                bound.extend((q..e).map(|q| self.t(q)).filter(|t| t.kind() == k::LIFE));
                q = e;
            } else {
                q += 1;
            }
        }
        let late = |p: u32| {
            let n = self.t(p);
            self.t(p + 1) != k::COLON
                && !bound.contains(&n)
                && !(a..f.sig).any(|q| q != p && self.t(q) == n)
                && !has(wh, end, n)
                && (has(f.sig, pe, n) || !f.asyn && !has(pe, wh, n))
        };
        (own.iter().filter(|p| !late(**p)).count(), own.len())
    }
}
#[cold]
fn undeclared(g: &G, q: u32) {
    wrong(g, q, format!("use of undeclared lifetime name `'{}`", g.name(g.tok(q).payload())))
}
/// An error at `q` that says nothing about the lifetimes behind it.
#[cold]
fn wrong(g: &G, q: u32, msg: impl Into<String>) {
    g.fault(CompileError::new(q, msg.into()))
}

/// The names of all types, aliases and traits that have lifetimes; `own`: of this crate alone. In a project only those
/// of this crate and of the library, as the others have noted theirs.
pub fn long_names(g: &G, own: bool) -> Vec<u32> {
    let part = |table: u8, base: u32, len: usize| {
        let library = match g.win.no {
            _ if own => 0,
            0 => base as usize,
            _ => crate::shared::ground_len(table),
        };
        (0..library).chain(base as usize..len)
    };
    let mut l = vec![];
    l.extend(
        part(3, g.base.adts.bits(), g.adts.len())
            .map(|i| &g.adts[AdtId::new(i)])
            .filter(|a| a.lt != 0)
            .map(|a| a.name),
    );
    let alias = part(8, g.base.aliases.bits(), g.aliases.len()).map(|i| &g.aliases[AliasId::new(i)]);
    l.extend(alias.filter(|a| a.lt != 0).map(|a| g.tok(a.lt - 1).payload()));
    l.extend(
        part(9, g.base.traits.bits(), g.traits.len())
            .map(|i| &g.traits[TraitId::new(i)])
            .filter(|a| a.lt != 0)
            .map(|a| a.name),
    );
    l
}
/// The names of what has lifetimes.
fn long(g: &G) -> Vec<u64> {
    let mut long = vec![0u64; g.syms.count() as usize / 64 + 1];
    let below = g.left_below().flat_map(|l| &l.long);
    for n in long_names(g, false).iter().chain(below) {
        long[*n as usize / 64] |= 1 << (n % 64);
    }
    // Other names for them.
    for i in g.imports.slice(0, g.imports.len()) {
        if i.name != i.sym && long[i.sym as usize / 64] >> (i.sym % 64) & 1 != 0 {
            long[i.name as usize / 64] |= 1 << (i.name % 64);
        }
    }
    long
}
/// Does type or alias `x` take the lifetimes in the list at `i` of a body, of which there are some?
#[cold]
pub fn of_type(g: &G, x: Def, i: u32) {
    let lt = match dk(x) {
        d::TYPE => match g.adt(x.ty()) {
            Some(a) => a.lt,
            _ => return,
        },
        d::ALIAS => g.aliases[AliasId::of(x)].lt,
        _ => return,
    };
    let w = W {
        g,
        module: 0,
        me: 0,
        names: vec![],
        cand: vec![],
        fresh: 0,
        lax: true,
        long: &[],
        ranks: vec![],
        all: false,
        asyn: false,
        left: vec![],
    };
    let count = |q: u32| {
        let mut n = 0;
        if q != 0 {
            w.heads(q, |p, _| n += (w.t(p).kind() == k::LIFE) as u32);
        }
        n
    };
    let (c, n) = (count(lt), count(i));
    if c != n {
        wrong_count(i, crate::wording::kind_of_def(g, x), "", "lifetime", (c, c), n).raise();
    }
}
/// Does fn `f` take the lifetimes in the list at `i`, of which there are some? In a path none can be given if some are
/// known only from the arguments.
pub fn given(g: &G, f: &Func, i: u32, method: bool) {
    if !f.is_written() || g.tok(f.sig).kind() != k::LP {
        return;
    }
    let w = W {
        g,
        module: 0,
        me: 0,
        names: vec![],
        cand: vec![],
        fresh: 0,
        lax: true,
        long: &[],
        ranks: vec![],
        all: false,
        asyn: false,
        left: vec![],
    };
    let life = |q: u32| w.t(q).kind() == k::LIFE;
    let pe = f.sig + w.t(f.sig).payload();
    let (early, all) = w.early(f);
    let (mut some, mut plain, mut q) = (early != all, true, f.sig + 1);
    while q < pe {
        let t = w.t(q);
        if w.t(q + 1).kind() == k::LP && (t.kind() == k::IDENT || t == kw(s::FN)) {
            q += 2 + w.t(q + 1).payload();
            continue;
        }
        some |= matches!(t, k::AND | k::ANDAND) && !life(q + 1) || t.kind() == k::LIFE && t.payload() == s::UNDERSCORE;
        plain &= t.kind() != k::IDENT && t.kind() != k::NTO;
        q += 1;
    }
    let mut n = 0;
    w.heads(i, |p, _| n += life(p) as usize);
    // For a method rustc only warns. A path in its parameters may have lifetimes that are left out.
    if method && some && g.mine(i) {
        g.lint.note(
            g,
            i + 1,
            crate::lint::l::late_bound_lifetime_arguments,
            "cannot specify lifetime arguments explicitly if late bound lifetime parameters are present".into(),
        );
    }
    if n == early || method && (some || !plain) {
        return;
    }
    if some {
        fail(i + 1, "cannot specify lifetime arguments explicitly if late bound lifetime parameters are present");
    }
    let takes = (early as u32, early as u32);
    wrong_count(i, crate::wording::kind_of_fn(f), "", "lifetime", takes, n as u32).raise();
}
/// Has fn `f` of an impl as many lifetimes that are known early as `tf` of the trait? One is if a bound names it, or a
/// result without a parameter.
pub fn same_early(g: &G, tf: &Func, f: &Func) {
    let lists = |f: &Func| {
        let q = f.gt & !GC;
        matches!(g.tok(f.sig - 1), k::GT | k::SHR) && (q == 0 || g.tok(q + 1).kind() == k::LIFE)
    };
    if !lists(tf) && !lists(f) || f.derived() || g.tok(tf.sig).kind() != k::LP {
        return;
    }
    different_early(g, tf, f)
}
#[cold]
fn different_early(g: &G, tf: &Func, f: &Func) {
    if early_differs(g, tf, f) {
        wrong(
            g,
            f.sig - 1,
            format!("lifetime parameters or bounds on method `{}` do not match the trait declaration", g.name(f.name)),
        );
    }
}
#[cold]
pub fn early_differs(g: &G, tf: &Func, f: &Func) -> bool {
    let w = W {
        g,
        module: 0,
        me: 0,
        names: vec![],
        cand: vec![],
        fresh: 0,
        lax: true,
        long: &[],
        ranks: vec![],
        all: false,
        asyn: false,
        left: vec![],
    };
    w.early(tf).0 != w.early(f).0
}
/// Checks the headers in which there is something to check, `G::lifeq`.
pub fn check(g: &G) {
    let mut l = std::mem::take(&mut *g.lifeq.lock().unwrap());
    for l in &mut l {
        l.sort_unstable();
        l.dedup();
    }
    let nt = g.base.traits.max(NBT);
    if l.iter().all(|l| l.is_empty()) && g.traits.len() == nt.row() && g.own_aliases().len() == 0 {
        return;
    }
    let long = long(g);
    let mut w = W {
        g,
        module: 0,
        me: 0,
        names: vec![],
        cand: vec![],
        fresh: 0,
        lax: false,
        long: &long,
        ranks: vec![],
        all: false,
        asyn: false,
        left: vec![],
    };
    for x in g.traits.slice(nt, g.traits.len() - nt.row()) {
        w.names.clear();
        (w.me, w.module) = (0, x.module);
        w.tr(x);
    }
    for x in g.aliases.slice(g.base.aliases, g.own_aliases().len()) {
        w.names.clear();
        w.module = x.module;
        let l = x.lt.max(x.gt & !GC);
        w.generics(l);
        let q = if l == 0 { 0 } else { g.skip_angles(l) };
        if q != 0 && g.tok(q) == kw(s::WHERE) {
            w.scan(q + 1, x.tok - 1, M::Bound);
        }
        let e = w.semi(x.tok);
        w.all = true;
        w.scan(x.tok, e, M::Bound);
        w.all = false;
    }
    let [im, adts, fns, consts] = &l;
    for i in im {
        let x = &g.impls[*i as usize];
        if x.for_tok != 0 && !x.neg && g.timpls[x.id].tr == DROP {
            if let Some(a) = g.adt(g.timpls[x.id].args) {
                crate::outlive::dropped(g, x, a);
            }
        }
    }
    for i in adts {
        let x = &g.adts[AdtId::at(*i)];
        w.names.clear();
        w.module = x.module;
        w.adt(x);
    }
    // Those of impls need the names there.
    let (mut fset, mut cset) = (vec![0u64; g.fns.len() / 64 + 1], vec![0u64; g.consts.len() / 64 + 1]);
    let mut owned = false;
    w.names.clear();
    for i in fns {
        let x = &g.fns[FnId::at(*i)];
        if x.of_trait().is_some() || x.derived() {
            continue;
        }
        if x.self_ty != Ty::NONE {
            owned = true;
            fset[*i as usize / 64] |= 1 << (i % 64);
        } else {
            w.module = x.module;
            w.func(x);
        }
    }
    for i in consts {
        let x = &g.consts[ConstId::at(*i)];
        if x.self_ty != Ty::NONE {
            owned = true;
            cset[*i as usize / 64] |= 1 << (i % 64);
        } else if x.home.is_own() {
            w.module = x.module;
            w.konst(x.tok, M::Any);
        }
    }
    if !owned {
        for i in im {
            w.imp(&g.impls[*i as usize]);
        }
        return;
    }
    let mut k = 0;
    for (i, x) in g.impls.slice(0, g.impls.len()).iter().enumerate() {
        let head = im.get(k) == Some(&(i as u32));
        k += head as usize;
        let of = |x: Def| {
            let (i, l) = (
                di(x),
                if dk(x) == d::FN {
                    &fset
                } else if dk(x) == d::CONST {
                    &cset
                } else {
                    return false;
                },
            );
            l[i / 64] >> (i % 64) & 1 != 0
        };
        if head {
            w.imp(x);
        }
        let mut named = head;
        for (_, y, _) in g.items(x) {
            if !of(*y) {
                continue;
            }
            if !named {
                w.enter(x);
                named = true;
            }
            if dk(*y) == d::FN {
                w.func(&g.fns[FnId::of(*y)]);
            } else {
                w.konst(g.consts[ConstId::of(*y)].tok, M::Head);
            }
        }
    }
}
/// Checks the lifetimes that the bodies name and the types of fns there, `G::lifes`.
pub fn bodies(g: &G) {
    let mut l = std::mem::take(&mut *g.lifes.lock().unwrap());
    if l.is_empty() {
        return;
    }
    l.sort_unstable();
    l.dedup();
    let mut of = std::collections::HashMap::new();
    for im in g.impls.slice(0, g.impls.len()) {
        for (_, x, _) in g.items(im) {
            if dk(*x) == d::FN {
                of.insert(di(*x), im.lt);
            }
        }
    }
    for (i, t) in g.all(&g.traits).map(|i| (i, &g.traits[i])) {
        if i >= g.base.traits {
            for f in t.f0.run(t.nf) {
                of.insert(f.row(), t.lt);
            }
        }
    }
    let long = long(g);
    let mut w = W {
        g,
        module: 0,
        me: 0,
        names: vec![],
        cand: vec![],
        fresh: 0,
        lax: true,
        long: &long,
        ranks: vec![],
        all: false,
        asyn: false,
        left: vec![],
    };
    let mut fns: Vec<(u32, FnId)> = g
        .own_fns()
        .filter(|i| g.fns[*i].has_body() && !g.fns[*i].derived())
        .map(|i| (g.fns[i].body(), i))
        .collect();
    fns.sort_unstable();
    let mut fors = vec![];
    for q in l {
        // The innermost body around it.
        let mut i = fns.partition_point(|f| f.0 < q);
        while i > 0 && fns[i - 1].0 + g.tok(fns[i - 1].0).payload() < q {
            i -= 1;
        }
        if i == 0 {
            continue;
        }
        let (b, f) = fns[i - 1];
        if g.tok(q).kind() == k::LP {
            w.module = g.fns[f].module;
            w.nested(q, u32::MAX, M::Any);
            continue;
        }
        let n = g.tok(q);
        // Any list of parameters since then may be of a `for` or an item there.
        let named = |a: u32, b: u32| {
            (a..b).any(|p| g.tok(p) == n && (matches!(g.tok(p - 1), k::LT | k::COMMA) || g.tok(p - 1).kind() == k::RB))
        };
        let im = of.get(&f.row()).copied().unwrap_or(0);
        let sig = g.fns[f].sig;
        if let Some(p) = (b..q)
            .rev()
            .find(|p| g.tok(*p) == n && matches!(g.tok(p - 1), k::LT | k::COMMA))
        {
            let lt = (b..p).rev().find(|x| g.tok(*x) == k::LT).unwrap_or(b);
            if g.tok(lt - 1) == kw(s::FOR) && fors.last() != Some(&lt) {
                fors.push(lt);
                w.names.clear();
                let from = w.list(lt);
                if q >= from {
                    w.unnamed_inputs(0, from, w.ext(from, b + g.tok(b).payload(), false));
                }
                w.names.clear();
            }
        }
        if !(named(b, q) || named(w.back(sig), sig) || im != 0 && named(im, g.skip_angles(im))) {
            undeclared(g, q);
        }
    }
}

// ------------------------------------------------------------ the lint `mismatched_lifetime_syntaxes`

/// How a lifetime in a signature is written: not at all, `Path` for `Path<'a>`; `&T` or `'_`; or by its name.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Hidden,
    Elided,
    Named,
}
/// A lifetime in a signature: where, how, and its name, or 0 if it has none.
#[derive(Clone, Copy)]
struct Place {
    at: u32,
    way: Way,
    name: u32,
}

impl W<'_> {
    /// The lifetimes in the type `a..b`, without those in the parameters and results of `Fn(..) -> ..`.
    fn places(&self, a: u32, b: u32) -> Vec<Place> {
        let mut l = vec![];
        let mut q = a;
        while q < b {
            let t = self.t(q);
            match t.kind() {
                k::AND | k::ANDAND => {
                    if t == k::ANDAND {
                        l.push(Place { at: q, way: Way::Elided, name: 0 });
                    }
                    if self.t(q + 1).kind() != k::LIFE {
                        l.push(Place { at: q, way: Way::Elided, name: 0 });
                    }
                }
                k::LIFE if t.payload() == s::UNDERSCORE => l.push(Place { at: q, way: Way::Elided, name: 0 }),
                k::LIFE => l.push(Place { at: q, way: Way::Named, name: t.payload() }),
                k::LP if matches!(self.t(q - 1).kind(), k::IDENT | k::KW) => {
                    q += t.payload() + 1;
                    if self.t(q) == k::ARROW {
                        q = self.ext(q + 1, b, false);
                    }
                    continue;
                }
                k::IDENT if self.t(q + 1) != k::PATH && !matches!(self.t(q + 1), k::EQ | k::COLON | k::BANG) => {
                    let given = self.t(q + 1) == k::LT && self.t(q + 2).kind() == k::LIFE;
                    if !given {
                        for _ in 0..self.lifes(q) {
                            l.push(Place { at: q, way: Way::Hidden, name: 0 });
                        }
                    }
                }
                _ => {}
            }
            q += 1;
        }
        l
    }
    /// The lifetimes in the parameters of the fn whose `(` is at `q`, and which of them those left out in the result
    /// are: all with its name, or the one at a place.
    fn inputs(&self, q: u32) -> (Vec<Place>, Option<Place>) {
        let end = q + self.t(q).payload();
        let (mut all, mut of_self, mut p) = (vec![], None, q + 1);
        while p < end {
            let e = self.g.skip_field(p, end);
            // Behind the pattern; `self` has none.
            let me = (p..e.min(p + 4)).any(|i| self.t(i) == kw(s::SELF) && self.t(i + 1) != k::PATH);
            let from = match self.colon(p, e) {
                Some(c) => c + 1,
                None => p,
            };
            let l = self.places(from, e.min(end));
            if me {
                of_self = l.first().copied();
            }
            all.extend(l);
            p = e;
        }
        let one = all
            .first()
            .copied()
            .filter(|x| all.len() == 1 || x.name != 0 && all.iter().all(|y| y.name == x.name));
        (all, of_self.or(one))
    }
    /// What the signature of `f` writes in different ways: where, and the message.
    fn hidden(&mut self, f: &Func) -> Vec<u32> {
        let pe = f.sig + self.t(f.sig).payload();
        self.module = f.module;
        self.names.clear();
        let a = self.back(f.sig);
        if a != f.sig {
            self.list(a);
        }
        let mut l = self.inputs(f.sig).0;
        if self.t(pe + 1) == k::ARROW {
            l.extend(self.places(pe + 2, self.ext(pe + 2, u32::MAX, true)));
        }
        l.into_iter().filter(|x| x.way == Way::Hidden).map(|x| x.at).collect()
    }
    fn mismatched(&mut self, f: &Func) -> Vec<(u32, String)> {
        let pe = f.sig + self.t(f.sig).payload();
        if self.t(pe + 1) != k::ARROW {
            return vec![];
        }
        self.module = f.module;
        self.names.clear();
        let a = self.back(f.sig);
        if a != f.sig {
            self.list(a);
        }
        let (inputs, elided) = self.inputs(f.sig);
        let mut outputs = self.places(pe + 2, self.ext(pe + 2, u32::MAX, true));
        // What is left out in the result is one of the parameters.
        let unnamed = elided.is_some_and(|x| x.name == 0);
        if let Some(x) = elided {
            for o in &mut outputs {
                if o.name == 0 {
                    o.name = x.name;
                }
            }
        }
        let mut names: Vec<u32> = outputs.iter().map(|o| o.name).collect();
        names.sort_unstable();
        names.dedup();
        names
            .into_iter()
            .filter(|n| *n != 0 || unnamed)
            .filter_map(|n| {
                let ins = inputs
                    .iter()
                    .filter(|x| x.name == n && (n != 0 || elided.is_some_and(|e| e.at == x.at)));
                let l: Vec<Place> = ins.chain(outputs.iter().filter(|x| x.name == n)).copied().collect();
                let first = |way: Way| l.iter().find(|x| x.way == way).map(|x| x.at);
                let from_input = inputs.iter().any(|x| x.name == n);
                if !from_input {
                    return None;
                }
                let (what, other) = match (first(Way::Hidden), first(Way::Elided), first(Way::Named)) {
                    (Some(_), Some(_), Some(_)) => ("hiding or eliding", "named"),
                    (Some(_), Some(_), None) => ("hiding", "elided"),
                    (Some(_), None, Some(_)) => ("hiding", "named"),
                    (None, Some(_), Some(_)) => ("eliding", "named"),
                    _ => return None,
                };
                let at = first(Way::Hidden).or(first(Way::Elided)).unwrap();
                // Of a type that a macro makes nobody can say where.
                if at >= crate::X0 && f.sig < crate::X0 {
                    return None;
                }
                Some((at, format!("{what} a lifetime that's {other} elsewhere is confusing")))
            })
            .collect()
    }
}
/// Where a type in the signature of a fn has lifetimes that are not written.
pub fn hidden(g: &G) -> Vec<u32> {
    let long = long(g);
    let mut w = W {
        g,
        module: 0,
        me: 0,
        names: vec![],
        cand: vec![],
        fresh: 0,
        lax: true,
        long: &long,
        ranks: vec![],
        all: false,
        asyn: false,
        left: vec![],
    };
    let mut l = vec![];
    for i in g.own_fns() {
        let f = &g.fns[i];
        if !f.is_written() || f.sig == 0 || g.tok(f.sig).kind() != k::LP {
            continue;
        }
        l.extend(crate::glob::guard(|| w.hidden(f)).unwrap_or_default());
    }
    l
}
/// The signatures of this crate in which one lifetime is written in different ways.
pub fn mismatched(g: &G) -> Vec<(u32, String)> {
    let long = long(g);
    let mut w = W {
        g,
        module: 0,
        me: 0,
        names: vec![],
        cand: vec![],
        fresh: 0,
        lax: true,
        long: &long,
        ranks: vec![],
        all: false,
        asyn: false,
        left: vec![],
    };
    let mut l = vec![];
    for i in g.own_fns() {
        let f = &g.fns[i];
        if !f.is_written() || f.sig == 0 || g.tok(f.sig).kind() != k::LP {
            continue;
        }
        // Anything wrong in it is told elsewhere.
        l.extend(crate::glob::guard(|| w.mismatched(f)).unwrap_or_default());
    }
    l
}
