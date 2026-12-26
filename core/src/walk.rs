//! The walk over the tokens of items, which lists what they define: `Collect`. Bodies are skipped. What it finds counts
//! from the start of a chunk or of an expansion; `enter` gives it numbers.
use crate::{
    attr,
    attr::{BARE, DERIVED, HINT, NEVER, OFF, PROC},
    collect::*,
    glob::*,
    lex::*,
    mac::syntax::Around,
    mac::*,
};
use std::sync::atomic::Ordering::*;

/// A module as the walk of a chunk knows it: a number that counts from the start of the chunk, or, by the top two bits:
/// `UP | n`, `n` levels out from where the chunk starts; and for visibilities `AT | m`, module `m`, or `IN | p`, what
/// the path at token `p` names.
pub const UP: u32 = 1 << 30;
pub const AT: u32 = 2 << 30;
pub const IN: u32 = 3 << 30;

/// A name that an item defines in module `m`. `tok`: where it is written.
#[derive(Clone, Copy)]
pub struct Name {
    pub m: u32,
    pub sym: u32,
    pub ty: Def,
    pub val: Def,
    pub vis: u32,
    pub tok: u32,
}
/// What the walk knows of a fn and of a const: a third of `Func` and `Konst`, as writing to fresh memory is most of the
/// work here.
#[derive(Clone, Copy)]
pub struct Fun {
    pub name: u32,
    pub module: u32,
    pub sig: u32,
    pub body: u32,
    pub gt: u32,
    pub tr: u32,
    pub inl: u8,
}
const NOCONST: &str = "functions in traits and their impls cannot be declared const";
/// In `Fun::tr`: an `extern "C" fn`, not in an `extern` block; there are items in the body; a `const fn`; an intrinsic;
/// an `unsafe fn`.
pub const CDEF: u32 = 1 << 31;
pub const INNER: u32 = 1 << 30;
pub const KONST: u32 = 1 << 29;
pub const INTRF: u32 = 1 << 28;
pub const UNSAFE: u32 = 1 << 27;
pub const ASYNC: u32 = 1 << 25;
/// In a block that is `extern "Rust"`.
pub const RUST: u32 = 1 << 26;
pub const TRACKED: u32 = 1 << 24;
/// `#[target_feature]`.
pub const FEATF: u32 = 1 << 23;
/// `Func::win`.
pub const WIN: u32 = 1 << 22;
/// In `Func::inl`, next to those of inline.rs: a fn of a library that may need a feature, see `mark`.
pub const NEWFN: u8 = 16;
const _: () = assert!(attr::apart(&[CDEF, INNER, KONST, INTRF, UNSAFE, RUST, ASYNC, TRACKED, FEATF, WIN]));
#[derive(Clone, Copy)]
pub struct Con {
    pub name: u32,
    pub module: u32,
    pub tok: u32,
    pub tr: u32,
    pub kind: u8,
}
/// The items in a stretch of tokens, in the order of the source. All numbers in it count from its start, those of
/// modules from that of the chunk. `titems`: `next` is the name. `inh`: number of items in inherent impls. `hc`: see
/// `G::hc`.
#[derive(Default)]
pub struct Piece {
    /// What the trait that is being read is to the compiler, by one of its fns.
    pub lang: u8,
    pub names: Vec<Name>,
    pub fns: Vec<Fun>,
    pub consts: Vec<Con>,
    pub adts: Vec<Adt>,
    pub variants: Vec<Variant>,
    pub aliases: Vec<Alias>,
    pub traits: Vec<Trait>,
    pub atys: Vec<AType>,
    pub titems: Vec<TItem>,
    pub impls: Vec<Impl>,
    pub assoc: Vec<(u32, Def, u32)>,
    pub exports: Vec<(u32, u32)>,
    pub imports: Vec<Import>,
    pub steps: Vec<Step>,
    pub xcrates: usize,
    pub inh: u32,
    pub ntimpls: u32,
    pub hc: bool,
    /// Those that are `macro`: the definition, module, visibility, where the name is.
    pub macros: Vec<(&'static Macro, u32, u32, u32)>,
    /// The macro call that comes next.
    pub hole: Option<Hole>,
    /// Those that a `cfg` cuts out: see `Shared::cut`.
    pub cuts: Vec<(u32, Around)>,
}
impl Piece {
    /// With room for `n` fns: growing the lists step by step costs more than all else that a small macro does.
    fn new(n: usize) -> Self {
        Piece { names: Vec::with_capacity(n), fns: Vec::with_capacity(n), ..Default::default() }
    }
}
/// A macro call between items, or an impl or trait with one inside, at token `p` in module `m`; where macros are looked
/// up from there (see `Scope`), in how many expansions it is, and is there a `macro_rules` in its arguments?
#[derive(Clone, Copy)]
pub struct Hole {
    pub p: u32,
    pub m: u32,
    pub scope: u32,
    pub depth: u32,
    pub order: u32,
    pub rules: bool,
    // is `scope` an entry for itself? See `Scope::wait`
    pub own: bool,
}
impl Hole {
    /// What was in scope before it.
    pub fn before(&self, g: &G) -> u32 {
        if self.own {
            g.mac.scopes[self.scope as usize - 1].2
        } else {
            self.scope
        }
    }
}
/// What matters for the textual scope of macros, in the order of the source. Of a module: `#[macro_use]`? and the
/// position after it. Of a
/// macro: its definition and the position after that.
/// `Start`: a file, from this position on; with `#![macro_use]`? `Uses`: `#[macro_use] extern crate` of this name.
pub enum Mark {
    Open(bool),
    Close(u32),
    Macro(&'static Macro, u32),
    Hole,
    Start(u32, bool),
    // name, attributes from .. to
    Uses(u32, u32, u32),
}
/// What the walk of a chunk finds. `end`: the module at its end. `mod x;` counts as `mod x { .. }` and ends a chunk
/// within, whatever is in the file.
#[derive(Default)]
pub struct Chunk {
    pub mods: Vec<Module>,
    pub end: u32,
    pub marks: Vec<Mark>,
    pub pieces: Vec<Piece>,
    pub kid: Option<Kid>,
    /// `#[path]` of modules that are not files: (module, symbol).
    pub paths: Vec<(u32, u32)>,
    /// It is the start of a file that `#![cfg]` takes away.
    pub off: bool,
    /// It is the start of a file with `BARE`.
    pub bare: bool,
    /// It is the start of this one.
    pub file: Option<&'static crate::load::File>,
    /// The walk that found it: where that began, and how many it had found before. What the first one was called with.
    pub from: (u32, u32),
    pub args: Option<(u32, u8)>,
    /// Calls of macros in bodies with what may be items in the arguments. Has `unname` been called?
    pub calls: Vec<u32>,
    pub unnamed: bool,
}
/// `mod name;` at `tok`, with `path`: symbol of the literal, or `NONE`.
#[derive(Clone, Copy)]
pub struct Kid {
    pub tok: u32,
    pub name: u32,
    pub path: u32,
}
impl Chunk {
    /// From the names (`NONE`: a block) and `#[path]`s of the modules in the file around its start to those around its
    /// end.
    pub fn around(&self, l: &mut Vec<(u32, u32)>) {
        let (mut m, mut new) = (self.end, vec![]);
        while m & UP == 0 {
            new.push((
                if self.mods[m as usize].block {
                    NONE
                } else {
                    self.mods[m as usize].name
                },
                self.paths.iter().find(|p| p.0 == m).map_or(NONE, |p| p.1),
            ));
            m = self.mods[m as usize].parent;
        }
        l.truncate(l.len().saturating_sub((m & !UP) as usize));
        l.extend(new.into_iter().rev());
    }
    /// Takes back the name of the module at its end.
    pub fn unname(&mut self) {
        self.unnamed = true;
        self.pieces.last_mut().unwrap().names.pop();
    }
}
/// What starts where a walk starts: nothing, the crate, a file of a module.
pub const MIDDLE: u8 = 0;
pub const CRATE: u8 = 1;
pub const FILE: u8 = 2;

/// Walks item tokens, skipping bodies via bracket partners. Without `x` this is the walk of a chunk: macros stay holes,
/// and nothing outside of it is written.
pub struct Collect<'g> {
    pub g: &'g G,
    // the fn just read has `#![cfg(..)]` in its body that cuts it out
    cut: bool,
    // levels out of the start of the chunk up to which there are blocks
    blocks: u32,
    pub p: u32,
    pub m: u32,
    pub o: Piece,
    pub done: Vec<Piece>,
    pub mods: Vec<Module>,
    pub marks: Vec<Mark>,
    pub x: Option<Box<X<'g>>>,
    pub sc: Scope,
    // see `fill`
    pub unsure: bool,
    // of the expansion being read
    pub rest: Rest,
    // the call that waited before, and its place in the scope
    pub again: (u32, u32),
    pub exports: Vec<(u32, u32, u32)>,
    pub uses: Vec<(u32, u32, u32)>,
    pub order: u32,
    pub ended: Vec<Chunk>,
    paths: Vec<(u32, u32)>,
    // bodies of the item being read: from .. to, fn + 1 or 0
    pub bodies: Vec<(u32, u32, u32)>,
    // see `Chunk::calls`
    pub calls: Vec<u32>,
    // calls in bodies that make items: what has them becomes a hole
    pub force: Vec<u32>,
    pub made: Vec<(u32, u32, u32)>,
    start: u32,
    // `#[link(wasm_import_module)]` of the `extern` block being read
    from: Option<u32>,
    // `Func::inl` of the next fn, from its attributes
    inl: u8,
}
/// Lists the items in the chunk at `p..end`.
pub fn walk(g: &G, p: u32, end: u32, start: u8) -> Vec<Chunk> {
    walk1(g, p, end, start, vec![])
}
pub const WEAK: u8 = 16;
pub fn walk1(g: &G, p: u32, end: u32, start: u8, force: Vec<u32>) -> Vec<Chunk> {
    let mut c = Collect::new(g, p, UP, None);
    c.force = force;
    let mut bare = false;
    c.o = Piece::new((end - p) as usize / 128);
    if start != MIDDLE {
        if start == CRATE {
            g.mac.top.store(p, Relaxed);
        }
        let r;
        (c.p, r) = inner(g, p);
        if r & OFF != 0 {
            return vec![Chunk { end: UP, off: true, pieces: vec![Piece::default()], ..Default::default() }];
        }
        bare = r & BARE != 0;
        if start == FILE {
            c.marks.push(Mark::Start(p, r & USED != 0));
        }
    }
    c.items(end);
    c.cut(None);
    (c.ended[0].args, c.ended[0].bare) = (Some((end, start)), bare);
    c.ended
}
/// The module around `m`.
pub fn outer(g: &G, mods: &[Module], m: u32) -> u32 {
    if m & UP != 0 {
        m + 1
    } else if mods.is_empty() {
        g.modules[m as usize].parent
    } else {
        mods[m as usize].parent
    }
}

const NOVIS: &str = "visibility qualifiers are not permitted here";
impl<'g> Collect<'g> {
    /// Skips the item at `q` that a `cfg` cuts out. Its syntax is looked at later, when all is collected: a chunk may
    /// have to be read again.
    #[cold]
    fn cut_out(&mut self, q: u32, around: Around) -> u32 {
        let end = self.g.skip_item(q);
        if self.g.reads_cut(q) {
            self.o.cuts.push((q, around));
        }
        end
    }
    /// Goes to module `m` and the textual scope `h`, to ask only.
    pub fn at(&mut self, m: u32, h: u32) {
        (self.m, self.sc, self.order) = (m, Scope::at(h), NONE);
    }
    pub fn forget(&mut self) {
        self.sc = Scope::default();
    }
    pub fn new(g: &'g G, p: u32, m: u32, x: Option<Box<X<'g>>>) -> Self {
        Collect {
            g,
            cut: false,
            blocks: 0,
            p,
            m,
            o: Default::default(),
            done: vec![],
            mods: vec![],
            marks: vec![],
            x,
            unsure: false,
            rest: Default::default(),
            sc: Default::default(),
            again: (0, 0),
            exports: vec![],
            uses: vec![],
            order: 0,
            ended: vec![],
            paths: vec![],
            bodies: vec![],
            calls: vec![],
            force: vec![],
            made: vec![],
            start: p,
            from: None,
            inl: 0,
        }
    }
    #[inline]
    pub fn t(&self) -> u32 {
        self.g.tok(self.p)
    }
    #[inline]
    fn eat(&mut self, t: u32) -> bool {
        let r = self.t() == t;
        self.p += r as u32;
        r
    }
    /// Moves over the `gen` of a fn.
    #[inline]
    fn gen_(&mut self) -> bool {
        let r = self.t() == GENI && self.g.gen_fn(self.p);
        if r {
            self.g.needs(self.p, GENB);
            self.p += 1;
        }
        r
    }
    /// Is there an `async` behind the visibility at `q`?
    #[cold]
    fn asyn(&self, q: u32) -> bool {
        (q..q + 9)
            .map(|q| self.g.tok(q))
            .take_while(|t| !matches!(t & 63, k::LC | k::SEMI | k::EOF) && *t != kw(s::FN))
            .any(|t| t == kw(s::ASYNC))
    }
    fn want(&mut self, t: u32, what: &str) {
        if !self.eat(t) {
            if self.t() & 63 == k::RC && self.g.tok(self.p - 1) & 63 == k::RB {
                fail(self.p - 1, "expected item after attributes");
            }
            if t == kw(s::FN) {
                self.no_fn();
            }
            fail(self.p, format!("expected {what}"));
        }
    }
    /// The fn with the parameters at `sig` has no body, or one that something follows as if it were a generic argument.
    #[cold]
    fn no_body(&self, sig: u32) -> ! {
        let mut q = sig;
        while q < self.p {
            let t = self.g.tok(q);
            if matches!(t & 63, k::LC | k::LP | k::LB) {
                q += t >> 6;
            }
            q += 1;
            if t & 63 == k::LC && self.g.tok(q) == k::COMMA {
                fail(q, crate::fx::say::left_over(self.g, q, "expected item, found `,`"));
            }
        }
        fail(self.p, "expected fn body")
    }
    /// Behind what may stand before a `fn` there is none.
    #[cold]
    fn no_fn(&self) -> ! {
        let g = self.g;
        let (t, next) = (self.t(), g.tok(self.p + 1));
        if self.asyn(self.p) {
            fail(self.p, "expected `extern` or `fn`, found `async`");
        }
        if t & 63 != k::IDENT {
            fail(self.p, crate::fx::say::left_over(g, self.p, "expected `fn`"));
        }
        if g.name(t >> 6) == "async" && (next == kw(s::FN) || next == kw(s::UNSAFE)) {
            fail(self.p, "`async fn` is not permitted in Rust 2015");
        }
        if next & 63 == k::LP || next == k::LT {
            fail(self.p, "missing `fn` for function definition");
        }
        fail(self.p + 1, "expected one of `!` or `::`")
    }
    /// Over a `where` in front of the `=` of a type.
    fn to_eq(&mut self) {
        if self.t() == kw(s::WHERE) {
            while !matches!(self.t() & 63, k::EQ | k::SEMI | k::EOF | k::RC) {
                self.p += match self.t() & 63 {
                    k::LP | k::LB | k::LC => (self.t() >> 6) + 1,
                    _ => 1,
                };
            }
        }
    }
    fn ident(&mut self) -> u32 {
        let t = self.t();
        if t & 63 != k::IDENT {
            fail(self.p, "expected identifier");
        }
        self.p += 1;
        t >> 6
    }
    /// Skips `! (..)`, or the type `!`.
    #[cold]
    fn skip_call(&mut self) {
        if self.g.tok(self.p - 1) & 63 == k::MACID {
            self.p += 1;
            self.skip_group();
        } else {
            self.p += 1;
        }
    }
    pub fn skip_group(&mut self) {
        self.p += (self.t() >> 6) + 1;
    }
    fn attrs(&mut self) -> u32 {
        self.inl = 0;
        if self.t() != k::HASH {
            return 0;
        }
        let (r, first);
        (first, (self.p, r)) = (self.p, item_attrs(self.g, self.p));
        self.inl = (r & HINT != 0) as u8 | ((r & NEVER != 0) as u8) << 1;
        let r = r & !NEVER;
        if r & attr::LOOK == attr::LOOK {
            self.inl |= crate::inline::LOOK;
        }
        if !self.g.mac.attrs.is_empty() {
            r | self.twins(first)
        } else {
            r
        }
    }
    #[cold]
    #[inline(never)]
    fn twins(&self, mut p: u32) -> u32 {
        while p < self.p {
            if twin(self.g, p + 2) {
                return PROC;
            }
            p += (self.g.tok(p + 1) >> 6) + 2;
        }
        0
    }
    /// Returns the module within which the item is visible.
    fn vis(&mut self) -> u32 {
        if self.eat(kw(s::PUB)) {
            self.area()
        } else {
            self.real()
        }
    }
    /// `(crate)`, `(in a::b)`, .. or nothing.
    fn area(&mut self) -> u32 {
        if self.t() & 63 != k::LP {
            return AT;
        }
        let (a, one) = (self.g.tok(self.p + 1), self.t() >> 6 == 2);
        let r = if (a == kw(s::CRATE) || self.g.is_root(a)) && one {
            AT | *self.g.root
        } else if a == kw(s::SELF) && one {
            self.real()
        } else if a == kw(s::SUPER) && one {
            IN | self.p + 1
        } else if a == kw(s::IN) {
            IN | self.p + 2
        } else {
            fail(self.p + 1, "incorrect visibility restriction")
        };
        self.skip_group();
        r
    }
    /// Notes that the item being read defines `sym`, which is written at `tok`.
    #[inline]
    fn define(&mut self, sym: u32, ty: Def, val: Def, vis: u32, tok: u32) {
        let m = self.m;
        self.o.names.push(Name { m, sym, ty, val, vis, tok });
    }
    /// Skips `<...>` if present: (token of `<` or 0, number of type parameters).
    /// Where the list of parameters here is, if there are lifetimes in it.
    #[inline]
    fn lt(&self) -> u32 {
        if self.t() == k::LT && matches!(self.g.tok(self.p + 1) & 63, k::LIFE | k::HASH) {
            self.p
        } else {
            0
        }
    }
    fn skip_generics(&mut self) -> (u32, u32) {
        if self.t() != k::LT {
            return (0, 0);
        }
        let (g, mut c) = (self.g, 0);
        let n = g.generics(self.p, |_, q| {
            if g.tok(q - 1) == kw(s::CONST) {
                c = GC;
            }
        });
        let r = (if n.0 == 0 { 0 } else { self.p | c }, n.0);
        self.p = n.1;
        r
    }
    /// At the `{` of a body, not of a generic argument?
    fn at_body(&self) -> bool {
        self.t() & 63 == k::LC
            && !matches!(self.g.tok(self.p + (self.t() >> 6) + 1) & 63, k::COMMA | k::GT | k::SHR | k::RB)
    }
    fn skip_where(&mut self) {
        if self.t() == kw(s::WHERE) {
            while !self.at_body() && self.t() & 63 != k::SEMI {
                if self.t() == k::EOF {
                    fail(self.p, "expected `{`");
                }
                if self.t() & 63 == k::LC {
                    self.skip_group();
                    continue;
                }
                if matches!(self.t() & 63, k::LP | k::LB) {
                    self.p += self.t() >> 6;
                }
                self.p += 1;
            }
        }
    }
    fn skip_to_semi(&mut self) {
        let q = self.p;
        loop {
            match self.t() & 63 {
                k::SEMI => break,
                k::LP | k::LB | k::LC => self.skip_group(),
                k::EOF => fail(q, crate::mac::NO_SEMI),
                _ => self.p += 1,
            }
        }
        self.p += 1;
    }
    /// Reads items up to `end`. A module is an item that starts at its `{` and one that ends at its `}`: chunks may
    /// begin and end within.
    fn items(&mut self, end: u32) {
        while self.p < end {
            if self.t() == k::RC {
                self.leave();
            } else {
                self.item();
            }
        }
    }
    fn leave(&mut self) {
        self.p += 1;
        self.m = outer(self.g, &self.mods, self.m);
        if self.x.is_none() {
            self.marks.push(Mark::Close(self.p));
        } else {
            self.sc.leave(self.p);
        }
    }
    fn item(&mut self) {
        self.item1();
        if !self.bodies.is_empty() {
            self.nested();
        }
    }
    /// The item at `at`, where the cursor is; if it is a module, also what is in it: `item` only begins that.
    pub fn whole(&mut self, at: u32) {
        let g = self.g;
        self.item();
        if g.tok(self.p) & 63 != k::EOF {
            let mut a = at;
            while g.tok(a) == k::HASH {
                a += (g.tok(a + 1) >> 6) + 2;
            }
            while self.p < g.skip_item(a) {
                let e = g.skip_item(a);
                self.items(e);
            }
        }
    }
    fn item1(&mut self) {
        let first = self.p;
        let mut flags = self.attrs();
        let start = self.p;
        if start != first {
            self.g.attributed(start, NONE);
            if flags & OFF != 0 {
                self.p = self.cut_out(start, Around::Module);
                return;
            }
        }
        if !self.force.is_empty() || self.x.is_some() && !self.g.mac.no_items() {
            if self.must_wait(start) {
                self.p = self.g.skip_item(start);
                return self.hole(first, false);
            }
        }
        if self.name_waits(flags, first, start) {
            self.p = self.g.skip_item(start);
            return self.hole(first, false);
        }
        if flags & PROC != 0 {
            if self.x.is_none() {
                self.p = self.g.skip_item(start);
                return self.hole(first, false);
            }
            match self.foreign(first, start, &mut |c, e| c.items(e)) {
                Foreign::Done => return,
                Foreign::Later => {
                    self.p = self.g.skip_item(start);
                    return self.hole(first, false);
                }
                Foreign::Rest(b) => flags |= b,
            }
            if flags & OFF != 0 {
                self.p = self.cut_out(start, Around::Module);
                return;
            }
        }
        let vis = self.vis();
        let g = self.g;
        let mut t = self.t();
        // `impl(crate) trait`: see `may_impl`.
        if t == kw(s::IMPL) && g.tok(self.p + 1) & 63 == k::LP && !(crate::inside() && g.tok(self.p + 2) == k::RP) {
            g.needs(self.p, IMPLR);
            self.p += 1;
            self.area();
            t = self.t();
            let n = g.tok(self.p + 1);
            if !g.const_trait(self.p)
                && t != kw(s::TRAIT)
                && n != kw(s::TRAIT)
                && !(t == kw(s::UNSAFE) && n == tok(k::IDENT, s::AUTO))
            {
                fail(self.p, "expected `trait`");
            }
        }
        // `default impl`, `default unsafe impl`.
        let part = t & 63 == k::IDENT
            && crate::cfg::default_item(g, self.p)
            && (g.tok(self.p + 1) == kw(s::IMPL)
                || g.tok(self.p + 1) == kw(s::UNSAFE) && g.tok(self.p + 2) == kw(s::IMPL));
        if part {
            g.needs(self.p, SPECALL);
            self.p += 1;
            t = self.t();
        }
        let ctr = t & 63 == k::KW && g.const_trait(self.p);
        if ctr {
            g.needs(self.p, CONSTT);
            self.p += 1;
            t = self.t();
        }
        let uns = t == kw(s::UNSAFE)
            && (matches!(g.tok(self.p + 1), x if x == kw(s::TRAIT) || x == kw(s::IMPL))
                || g.tok(self.p + 1) == tok(k::IDENT, s::AUTO) && g.tok(self.p + 2) == kw(s::TRAIT));
        if uns {
            self.p += 1;
            t = self.t();
        }
        let auto = t == tok(k::IDENT, s::AUTO) && g.tok(self.p + 1) == kw(s::TRAIT);
        if auto {
            g.gate(start, "auto_traits");
            self.p += 1;
            t = self.t();
        }
        // A union is a struct, the fields of which are all in the same place.
        let uni = t == UNI && g.tok(self.p + 1) & 63 == k::IDENT;
        if uni {
            t = kw(s::STRUCT);
        }
        if t & 63 == k::IDENT && crate::cfg::default_item(g, self.p) {
            fail(self.p, "an item cannot be `default`");
        }
        if t == GENI && g.gen_fn(self.p) {
            g.needs(self.p, GENB);
            self.p += 1;
            t = self.t();
        }
        if t & 63 != k::KW {
            if self.p == start && at_mac(g, self.p) {
                return self.mac(flags, true, &mut |c, e| c.items(e));
            }
            crate::fx::say::no_item(g, start);
        }
        if g.tok(start) == kw(s::PUB) && t == kw(s::IMPL) {
            fail(start, NOVIS);
        }
        if flags & DERIVED != 0 && t != kw(s::STRUCT) && t != kw(s::ENUM) {
            fail(start, NODERIVE);
        }
        // `const fn` and the like: the same without the `const`.
        let konst = self.g.const_fn(self.p);
        if konst {
            self.p += 1;
            t = self.t();
        }
        if t == kw(s::ASYNC) {
            self.p += 1;
            self.gen_();
            t = self.t();
            if !matches!(t >> 6, s::FN | s::UNSAFE | s::EXTERN) {
                fail(self.p, "expected `fn`");
            }
        }
        self.p += 1;
        let at = self.p;
        if flags & attr::REPR != 0 && !matches!(t >> 6, s::STRUCT | s::ENUM) {
            fail(first, "attribute `repr` can only be used on structs, enums and unions");
        }
        match t >> 6 {
            s::EXTERN if self.t() == kw(s::CRATE) => self.extern_crate(first, start, vis, flags),
            s::MOD => {
                let name = self.ident();
                if matches!(g.name(name), "rustfmt" | "clippy" | "diagnostic" | "miri" | "rust_analyzer")
                    || g.feat(crate::mac::TOOL)
                {
                    crate::attrform::hidden_tool(g, at);
                }
                if self.t() & 63 != k::LC {
                    return self.file(first, start, at, name, vis, flags);
                }
                let open = self.p;
                let (p, r) = inner(g, open + 1);
                if r & OFF != 0 {
                    if self.t() >> 6 == 0 {
                        fail(self.p, "unclosed bracket");
                    }
                    self.skip_group();
                    return;
                }
                self.p = p;
                let flags = flags | r;
                let path = if first == start {
                    NONE
                } else {
                    path_attr(g, first, start)
                };
                let path = if path == NONE && p != open + 1 {
                    path_attr(g, open + 1, p)
                } else {
                    path
                };
                let new = Module { name, parent: self.m, bare: flags & BARE != 0, tok: at, ..Default::default() };
                let id = if self.x.is_none() {
                    self.mods.push(new);
                    self.mods.len() as u32 - 1
                } else {
                    g.modules.extend(&[new])
                };
                self.define(name, mkdef(d::MOD, id), 0, vis, at);
                self.m = id;
                if path != NONE {
                    if self.x.is_none() {
                        self.paths.push((id, path));
                    } else {
                        g.note_path(id, path);
                    }
                }
                if self.x.is_none() {
                    self.marks.push(Mark::Open(flags & USED != 0));
                } else {
                    self.sc.enter(flags & USED != 0);
                }
            }
            s::MACRO => self.decl(at - 1, vis, flags),
            s::USE => {
                self.use_tree(0, vis);
                self.want(k::SEMI, "`;`");
            }
            s::UNSAFE | s::FN | s::EXTERN if t == kw(s::EXTERN) || self.t() == kw(s::EXTERN) => {
                self.eat(kw(s::EXTERN));
                let win = if g.is_win(self.p) { WIN } else { 0 };
                let c;
                (self.p, c) = g.abi(self.p);
                if konst && self.t() != kw(s::FN) {
                    fail(self.p, "expected `fn`");
                }
                if self.eat(kw(s::FN)) {
                    let at = self.p;
                    let (n, f) = self.func(0);
                    if self.cut {
                        return self.uncollect();
                    }
                    self.o.fns[di(f)].tr |=
                        if c { CDEF | win } else { 0 } | if t == kw(s::UNSAFE) { UNSAFE } else { 0 };
                    if flags & attr::SYMBOL != 0 {
                        self.symbol(first, start, f, false);
                    }
                    self.define(n, 0, f, vis, at);
                } else {
                    if g.tok(start) == kw(s::PUB) {
                        fail(start, NOVIS);
                    }
                    if t != kw(s::UNSAFE) && g.edition_of(at - 1) >= "2024" {
                        fail(at - 1, "extern blocks must be unsafe");
                    }
                    if first != start && g.target.arch == crate::target::Arch::Wasm32 {
                        self.from = attr::import_module(g, first, start);
                    }
                    self.block(first, |x, e| x.extern_items(e, t == kw(s::UNSAFE), if c { win } else { RUST }));
                    self.from = None;
                }
            }
            s::UNSAFE | s::FN => {
                if t == kw(s::UNSAFE) {
                    self.want(kw(s::FN), "`fn`");
                }
                let at = self.p;
                let (n, f) = self.func(if flags & attr::INTR != 0 { 3 } else { 0 });
                if self.cut {
                    return self.uncollect();
                }
                if t == kw(s::UNSAFE) {
                    self.o.fns[di(f)].tr |= UNSAFE;
                }
                if flags & attr::SYMBOL != 0 {
                    self.symbol(first, start, f, false);
                }
                self.define(n, 0, f, vis, at);
            }
            s::STRUCT | s::ENUM => {
                let name = self.ident();
                let lt = self.lt();
                let (gt, np) = self.skip_generics();
                let wh = if gt != 0
                    || self.t() == kw(s::WHERE)
                    || self.t() & 63 == k::LP && g.tok(self.p + (self.t() >> 6) + 1) == kw(s::WHERE)
                {
                    g.find_where(self.p)
                } else {
                    0
                };
                self.skip_where();
                let id = self.o.adts.len() as u32;
                let mut a = Adt {
                    tail: t::UNIT,
                    name,
                    module: self.m,
                    tok: self.p,
                    ty: 0,
                    fields: 0,
                    nfields: 0,
                    kind: 3,
                    thin: 0,
                    state: 0,
                    lang: (flags >> 16) as u8,
                    der: (flags >> 8) as u8,
                    derive: (flags & 3) as u8,
                    repr: 0,
                    variants: self.o.variants.len() as u32,
                    nvariants: 0,
                    gt,
                    lt,
                    np,
                    f0: 0,
                    nf: 0,
                    wh,
                    b0: 0,
                    nb: 0,
                    forever: false,
                    drop: 0,
                    vis,
                };
                if t == kw(s::ENUM) {
                    if self.t() & 63 != k::LC {
                        fail(self.p, "expected `{`");
                    }
                    self.heads(start);
                    let end = self.p + (self.t() >> 6);
                    self.p += 1;
                    let dd = a.der >> DEFAULT & 1 != 0;
                    let mut given = false;
                    while self.p < end {
                        let (at, mut r) = (self.p, 0);
                        if self.t() == k::HASH {
                            (self.p, r) = variant_attrs(g, at);
                        }
                        if r & OFF != 0 {
                            self.p = g.skip_variant(self.p);
                            continue;
                        }
                        let dflt = r & attr::DEFAULT != 0;
                        if dflt && !dd {
                            fail(
                                at,
                                "cannot find attribute `default` in this scope: the enum does not derive `Default`",
                            );
                        }
                        if dflt && std::mem::replace(&mut given, true) {
                            fail(attr::default_at(g, at), "multiple declared defaults");
                        }
                        if self.p == end {
                            break;
                        }
                        let vn = self.ident();
                        let kind = match self.t() & 63 {
                            k::LP => 1,
                            k::LC => 0,
                            _ => 2,
                        };
                        if kind != 2 {
                            let q = self.p;
                            self.skip_group();
                            self.heads(q);
                        }
                        let mut tok = 0;
                        if self.eat(k::EQ) {
                            tok = self.p;
                            self.p = g.skip_expr(tok);
                            self.body(tok - 1, 0);
                        }
                        if self.p != end && self.t() != k::COMMA {
                            fail(self.p, "expected one of `,` or `}`");
                        }
                        if dflt && kind != 2 {
                            fail(at, "the `#[default]` attribute may only be used on unit enum variants");
                        }
                        self.o.variants.push(Variant {
                            name: vn,
                            adt: id,
                            disc: 0,
                            fields: 0,
                            nfields: 0,
                            tok,
                            kind,
                            state: 0,
                            dflt,
                            open: r & attr::INERT != 0,
                        });
                        self.p += 1;
                        a.nvariants += 1;
                    }
                    self.p = end + 1;
                    if dd && !given {
                        fail(start, "`#[derive(Default)]` on enum with no `#[default]`");
                    }
                    if flags & attr::REPR != 0 {
                        a.repr = attr::repr(g, first, start, &a);
                    }
                    let vs = &self.o.variants[a.variants as usize..];
                    if vs.iter().any(|v| v.kind != 2) && a.repr >> attr::INT == 0 {
                        if vs.iter().any(|v| v.tok != 0) {
                            fail(
                                a.tok - 1,
                                "`#[repr(inttype)]` must be specified for enums with explicit \
                                discriminants and non-unit variants",
                            );
                        }
                    }
                } else {
                    if uni {
                        if self.t() & 63 != k::LC {
                            fail(self.p, "expected `where`, or `{` after the name of a union");
                        }
                        if a.der & 125 != 0 {
                            fail(
                                attr::derive_at(
                                    g,
                                    start,
                                    g.syms.find(DERIVES[(a.der & 125).trailing_zeros() as usize].0).unwrap(),
                                ),
                                "this trait cannot be derived for unions",
                            );
                        }
                    }
                    a.kind = match self.t() & 63 {
                        k::LC => 0,
                        k::LP => 1,
                        _ => 2,
                    };
                    if a.kind != 2 {
                        self.skip_group();
                    }
                    self.skip_where();
                    if a.kind != 0 {
                        self.want(k::SEMI, "`;`");
                    }
                    self.heads(start);
                    if flags & attr::REPR != 0 {
                        a.repr = attr::repr(g, first, start, &a);
                    }
                    if flags & attr::FUNDA != 0 {
                        a.repr |= attr::LIKEREF;
                    }
                    if uni {
                        if a.repr & attr::TRANSPARENT != 0 {
                            g.needs(start, TUNION);
                        }
                        a.repr |= attr::UNION;
                        g.unions.store(true, Relaxed);
                    }
                }
                a.thin = if a.repr & attr::TRANSPARENT != 0 {
                    1
                } else if a.is_enum()
                    && a.nvariants == 2
                    && a.repr == 0
                    && self.o.variants[a.variants as usize..].iter().any(|v| v.kind != 2)
                {
                    2
                } else if a.is(La::BOX) {
                    3
                } else {
                    0
                };
                self.define(
                    name,
                    mkdef(d::TYPE, id),
                    if matches!(a.kind, 0 | 3) { 0 } else { mkdef(d::CTOR, id) },
                    vis,
                    at,
                );
                self.o.hc |= flags & 3 == 1 << COPY;
                self.o.adts.push(a);
            }
            s::IMPL => {
                let lt = self.lt();
                // `impl <T as Tr>::X {`: a type.
                let ty = self.t() == k::LT
                    && g.tok(self.p + 1) & 63 == k::IDENT
                    && !matches!(g.tok(self.p + 2), k::GT | k::COMMA | k::COLON | k::EQ);
                let (gt, _) = if ty { (0, 0) } else { self.skip_generics() };
                let neg = self.t() == k::BANG
                    && !matches!(g.tok(self.p + 1), x if x & 63 == k::LC || x == kw(s::FOR))
                    && self.eat(k::BANG);
                if neg {
                    g.gate(self.p - 1, "negative_impls");
                }
                let ty_tok = self.p;
                let mut for_tok = 0;
                while !self.at_body() {
                    if self.t() == k::EOF {
                        fail(self.p, "expected `{`");
                    }
                    if matches!(self.t() & 63, k::LC | k::LP | k::LB) {
                        self.skip_group();
                        continue;
                    }
                    if self.t() == kw(s::FOR)
                        && for_tok == 0
                        && !(g.tok(self.p + 1) == k::LT
                            && (g.tok(self.p + 2) & 63 == k::LIFE || g.tok(self.p + 2) == k::GT))
                    {
                        for_tok = self.p;
                    }
                    if self.t() == k::BANG {
                        self.skip_call();
                    } else {
                        self.p += 1;
                    }
                }
                self.heads(start);
                if part && (for_tok == 0 || neg) {
                    fail(
                        ty_tok,
                        if neg {
                            "negative impls cannot be default impls"
                        } else {
                            "inherent impls cannot be default"
                        },
                    );
                }
                if for_tok == 0 && (neg || uns) {
                    fail(
                        ty_tok,
                        if neg {
                            "inherent impls cannot be negative"
                        } else {
                            "inherent impls cannot be unsafe"
                        },
                    );
                }
                let items = self.o.assoc.len() as u32;
                let f0 = self.o.fns.len();
                if !self.block(first, |c, e| c.impl_items(e, for_tok != 0, ctr)) {
                    return;
                }
                if ctr {
                    for f in &mut self.o.fns[f0..] {
                        f.tr |= KONST;
                    }
                }
                let n = self.o.assoc.len() as u32 - items;
                let id = self.o.ntimpls;
                if for_tok != 0 {
                    self.o.ntimpls += 1;
                } else {
                    self.o.inh += n;
                }
                self.o.impls.push(Impl {
                    module: self.m,
                    gt,
                    lt,
                    ty_tok,
                    for_tok,
                    items,
                    n,
                    id,
                    neg,
                    part,
                    uns,
                    konst: ctr,
                });
            }
            s::TRAIT => {
                let name = self.ident();
                let lt = self.lt();
                let (gt, n) = self.skip_generics();
                let id = self.o.traits.len() as u32;
                let mut a = Trait {
                    lang: (flags >> 16) as u8,
                    name,
                    module: self.m,
                    gt,
                    lt,
                    tok: self.p,
                    np: n + 1,
                    f0: self.o.fns.len() as u32,
                    nf: 0,
                    c0: self.o.consts.len() as u32,
                    nc: 0,
                    t0: self.o.atys.len() as u32,
                    nt: 0,
                    b0: 0,
                    ns: 0,
                    na: 0,
                    nb: 0,
                    state: 0,
                    sized: false,
                    auto: auto || flags >> 16 == La::FNPTR as u32 + 1,
                    uns,
                    konst: ctr,
                    spec: (flags / attr::MARK & 3
                        | ((flags & attr::OVERLAP != 0) as u32) << 2
                        | ((flags & attr::COIND != 0) as u32) << 3) as u8,
                };
                if auto && ctr {
                    fail(at, "auto traits cannot be const");
                }
                if auto && (n != 0 || lt != 0) {
                    fail(at, "auto traits cannot have generic parameters");
                }
                if auto && self.t() & 63 != k::LC {
                    fail(self.p, "auto traits cannot have super traits or lifetime bounds");
                }
                if matches!(self.t(), k::EQ | k::GE | k::SHREQ) {
                    g.needs(at, crate::mac::ALIAS);
                    if uns {
                        fail(at, "trait aliases cannot be `unsafe`");
                    }
                    a.spec = 3;
                    self.skip_to_semi();
                    self.heads(start);
                    self.o.traits.push(a);
                    return self.define(name, mkdef(d::TRAIT, id), 0, vis, at);
                }
                while !self.at_body() {
                    if self.t() == k::EOF {
                        fail(self.p, "expected `{`");
                    }
                    if self.t() & 63 == k::LC {
                        self.skip_group();
                        continue;
                    }
                    self.p += 1;
                }
                self.heads(start);
                self.o.lang = 0;
                if !self.block(first, |c, e| c.trait_items(e, id)) {
                    return;
                }
                if a.lang == 0 {
                    a.lang = self.o.lang;
                } // on its fn
                if ctr {
                    for f in &mut self.o.fns[a.f0 as usize..] {
                        f.tr |= KONST;
                    }
                }
                a.nf = self.o.fns.len() as u32 - a.f0;
                a.nc = self.o.consts.len() as u32 - a.c0;
                a.nt = self.o.atys.len() as u32 - a.t0;
                if let (true, Some(p)) = (
                    auto,
                    self.o
                        .fns
                        .get(a.f0 as usize)
                        .map(|f| f.sig - 1)
                        .into_iter()
                        .chain(self.o.consts.get(a.c0 as usize).map(|c| c.tok))
                        .chain(self.o.atys.get(a.t0 as usize).map(|t| t.tok))
                        .min(),
                ) {
                    fail(p, "auto traits cannot have associated items");
                }
                if (a.is_mark() || a.may_overlap()) && a.nf + a.nc + a.nt != 0 {
                    let q = (at..).find(|q| g.tok(*q) & 63 == k::LC).unwrap() + 1;
                    fail(attrs(g, q).0, "marker traits cannot have associated items");
                }
                self.o.traits.push(a);
                self.define(name, mkdef(d::TRAIT, id), 0, vis, at);
            }
            s::CONST => {
                if flags & attr::SYMBOL != 0 {
                    attr::no_symbol(g, first, start, self.p - 1);
                }
                let (n, c) = self.konst(0);
                if n != s::UNDERSCORE {
                    self.define(n, 0, c, vis, at);
                }
            }
            s::STATIC => {
                let m = self.eat(kw(s::MUT));
                let at = self.p;
                let (n, c) = self.konst(1 + m as u8 | crate::attrform::per_thread(g, first, start) as u8 * WEAK);
                if flags & attr::SYMBOL != 0 {
                    self.symbol(first, start, c, false);
                }
                if flags & (attr::GALLOC | attr::EARLY) != 0 {
                    self.special(first, start, c, flags);
                }
                self.define(n, 0, c, vis, at);
            }
            s::TYPE => {
                let n = self.ident();
                let lt = self.lt();
                let (gt, np) = self.skip_generics();
                self.to_eq();
                if gt != 0 && matches!(self.t(), k::GE | k::SHREQ) {
                    self.p += 1;
                } else {
                    self.want(k::EQ, "`=`");
                }
                self.o.aliases.push(Alias {
                    module: self.m,
                    tok: self.p,
                    ty: 0,
                    state: 0,
                    gt,
                    lt,
                    np,
                    bad: 0,
                    dy: false,
                });
                let a = self.o.aliases.len() as u32 - 1;
                self.define(n, mkdef(d::ALIAS, a), 0, vis, at);
                let q = self.p;
                self.skip_to_semi();
                self.heads(start);
                if let Some(q) = (q..self.p).find(|q| g.tok(*q) == kw(s::WHERE)) {
                    fail(q, "where clauses are not allowed after the type for type aliases");
                }
            }
            _ => {
                self.p = start;
                if at_mac(g, start) {
                    return self.mac(flags, true, &mut |c, e| c.items(e));
                }
                if self.asyn(start) {
                    fail(start, "expected `extern` or `fn`, found `async`");
                }
                crate::fx::say::no_item(g, start)
            }
        }
        // The fns in its body come before it.
        if konst {
            self.o.fns.last_mut().unwrap().tr |= KONST;
        }
        if flags & attr::TRACK != 0 && matches!(t >> 6, s::FN | s::UNSAFE | s::EXTERN) {
            self.o.fns.last_mut().unwrap().tr |= TRACKED;
        }
        if flags & attr::FEAT != 0 && (konst || matches!(t >> 6, s::FN | s::UNSAFE | s::EXTERN | s::ASYNC)) {
            self.o.fns.last_mut().unwrap().tr |= FEATF;
        }
        if flags & attr::INTR != 0 && matches!(t >> 6, s::FN | s::UNSAFE) {
            self.o.fns.last_mut().unwrap().tr |= INTRF;
        }
    }
    /// `extern crate name as other;`, with the cursor at `crate`.
    #[cold]
    fn extern_crate(&mut self, first: u32, start: u32, vis: u32, flags: u32) {
        self.p += 1;
        let (g, tk, own) = (self.g, self.p, self.t() == kw(s::SELF));
        let sym = if own {
            self.p += 1;
            s::CRATE
        } else {
            self.ident()
        };
        let name = if self.eat(kw(s::AS)) {
            if self.eat(kw(s::UNDERSCORE)) {
                s::UNDERSCORE
            } else {
                self.ident()
            }
        } else if own {
            fail(tk, "`extern crate self;` requires renaming")
        } else {
            sym
        };
        self.want(k::SEMI, "`;`");
        if sym == s::ALLOC {
            g.allocs.store(true, std::sync::atomic::Ordering::Relaxed);
            if name == s::ALLOC {
                g.alloc.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        if sym == s::STD {
            g.std.store(true, std::sync::atomic::Ordering::Relaxed);
            g.mac.feats.fetch_or(crate::mac::WITHSTD, std::sync::atomic::Ordering::Relaxed);
        }
        // What there is of the library needs no crate yet.
        if !own && matches!(g.name(sym), "core" | "std" | "alloc") && g.krate(*g.root, sym) == 0 {
            if name != sym && name != s::UNDERSCORE {
                fail(tk, "unsupported: another name for a crate of the library");
            }
            return;
        }
        if flags & USED != 0 {
            if if self.x.is_some() {
                self.m != *g.root
            } else {
                self.m & UP == 0
            } {
                fail(start, "an `extern crate` loading macros into the current crate must be at the crate root");
            }
            if self.x.is_some() {
                self.uses.push((sym, first, start));
            } else {
                self.marks.push(Mark::Uses(sym, first, start));
            }
        }
        if !own {
            self.o.steps.push(Step { up: 0, sym: s::UNDERSCORE, tok: tk });
        }
        let up = if own { 0 } else { self.o.steps.len() as u32 };
        self.o
            .imports
            .push(Import { module: self.m, up, sym, tok: tk, name, vis, flags: TYPE_ONLY | XCRATE });
        self.o.xcrates += 1;
    }
    /// Notes the name for the linker of fn `f`, as the attributes at `p..end` say.
    #[cold]
    fn symbol(&mut self, p: u32, end: u32, f: Def, ext: bool) {
        if dk(f) == d::FN && self.g.name(self.o.fns[di(f)].name) == "global_asm_" {
            return self.global_asm(di(f));
        }
        let (f, st) = (di(f) as u32, dk(f) == d::CONST);
        let (g, m, scope, until) = (self.g, self.m, self.sc.head, self.order);
        let x = &mut self.x;
        let n = attr::symbol(g, p, end, ext, &mut |q| {
            let (x, mut b) = (x.as_mut()?, vec![]);
            (x.module, x.scope, x.until) = (m, Some(scope), until);
            x.piece(q, true, &mut b);
            Some(g.new_text(format!("{:?}", String::from_utf8_lossy(&b)).as_bytes()))
        });
        let Some(n) = n else { return };
        if st {
            self.o.exports.push((f | attr::OWN, n));
        } else {
            self.o.exports.push((f, n));
        }
    }
    /// Fn `f` stands for a `global_asm!`. Each symbol that its text gives to others needs a fn of its own, whose code
    /// is the whole text, entered at that label.
    #[cold]
    fn global_asm(&mut self, f: usize) {
        let g = self.g;
        let (m, scope, until) = (self.m, self.sc.head, self.order);
        let Some(x) = &mut self.x else { return };
        (x.module, x.scope, x.until) = (m, Some(scope), until);
        // `{ builtin # global_asm(..) }`
        let mut q = self.o.fns[f].body + 4;
        let end = q + (g.tok(q) >> 6);
        q += 1;
        let mut text = vec![];
        while q < end && matches!(g.tok(q) & 63, k::STR | k::MACID | k::NTO) {
            text.push(b'\n');
            q = x.piece(q, false, &mut text) + 1;
        }
        let names = crate::asm::globals(&String::from_utf8_lossy(&text));
        if names.is_empty() {
            return;
        }
        // The other arguments: a name or a number, and the last name of the path behind `sym`.
        let (mut l, mut n) = (vec![], 0);
        while q < end {
            let own = if g.tok(q + 1) == k::EQ {
                q += 2;
                g.name(g.tok(q - 2) >> 6).to_string()
            } else {
                n += 1;
                (n - 1).to_string()
            };
            let sym = g.tok(q) & 63 == k::IDENT && g.name(g.tok(q) >> 6) == "sym";
            while q < end && g.tok(q) != k::COMMA {
                q += if matches!(g.tok(q) & 63, k::LP | k::LB | k::LC | k::NTO) {
                    (g.tok(q) >> 6) + 1
                } else {
                    1
                };
            }
            if sym && g.tok(q - 1) & 63 == k::IDENT {
                l.push((own, g.name(g.tok(q - 1) >> 6)));
            }
            q += 1;
        }
        let mac = g.target.os == "macos";
        for (i, s) in names.iter().enumerate() {
            let s = match s.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                Some(s) => {
                    let s = if s.is_empty() { "0" } else { s };
                    let Some(x) = l.iter().find(|x| x.0 == s) else { continue };
                    x.1
                }
                None if mac => s.strip_prefix('_').unwrap_or(s),
                None => s,
            };
            let id = if i == 0 {
                f
            } else {
                let x = self.o.fns[f].clone();
                self.o.fns.push(x);
                self.o.fns.len() - 1
            };
            self.o.exports.push((id as u32, g.new_text(format!("{s:?}").as_bytes())));
        }
    }
    /// Static `c`, with the attributes at `p..end`, is the global allocator, or in a section that may matter.
    #[cold]
    fn special(&mut self, p: u32, end: u32, c: Def, flags: u32) {
        let c = di(c) as u32 | attr::OWN;
        if flags & attr::GALLOC != 0 {
            self.o.exports.push((c, attr::ALLOCATOR));
        }
        if flags & attr::EARLY != 0 {
            self.o.exports.push((c, attr::early_rank(self.g, p, end)));
        }
    }
    /// Fn `f` is `name` of module `from` on wasm: both are its name for the linker, with a zero between them.
    #[cold]
    fn import_from(&mut self, from: u32, f: Def, name: u32) {
        let (g, f) = (self.g, di(f) as u32);
        let own = match self.o.exports.last() {
            Some(x) if x.0 == f => {
                let n = x.1;
                self.o.exports.pop();
                n
            }
            _ => NONE,
        };
        let mut b = str_bytes(g.lit(from), 0).to_vec();
        b.push(0);
        if own == NONE {
            b.extend(g.name(name).as_bytes());
        } else {
            b.extend(&str_bytes(g.lit(own), 0)[..]);
        }
        let n = g.new_text(format!("{:?}", String::from_utf8_lossy(&b)).as_bytes());
        self.o.exports.push((f, n));
    }
    /// `mod name;`, with the cursor behind the name. Its attributes are at `first..start`, its name at `at`.
    #[cold]
    fn file(&mut self, first: u32, start: u32, at: u32, name: u32, vis: u32, flags: u32) {
        self.want(k::SEMI, "`;` or `{`");
        let g = self.g;
        let kid = Kid {
            tok: at,
            name,
            path: if first == start {
                NONE
            } else {
                path_attr(g, first, start)
            },
        };
        let new = Module { name, parent: self.m, bare: flags & BARE != 0, tok: at, ..Default::default() };
        let used = flags & USED != 0;
        if self.x.is_none() {
            self.mods.push(new);
            let id = self.mods.len() as u32 - 1;
            self.define(name, mkdef(d::MOD, id), 0, vis, at);
            // `real` is wanted for what follows in the bodies around it.
            let (mut b, mut n) = (self.m, 0);
            while b & UP == 0 && self.mods[b as usize].block {
                b = self.mods[b as usize].parent;
                n += 1;
            }
            if b & UP != 0 && (1..=self.blocks).contains(&(b & !UP)) {
                n += self.blocks + 1 - (b & !UP);
            }
            self.blocks = n;
            self.m = id;
            self.marks.push(Mark::Open(used));
            self.cut(Some(kid));
            // As if there were a `}`.
            self.p -= 1;
            self.leave();
            return;
        }
        // Out of a macro.
        let (up, after) = (self.m, self.p);
        // The expansion is made again if a call in it must wait. Its file is not: answers of macros belong to places in
        // it.
        let place = if *g.mac.procs {
            self.x.as_ref().unwrap().place(at)
        } else {
            0
        };
        let old = if place != 0 {
            g.files.placed.lock().unwrap().get(&place).copied()
        } else {
            None
        };
        if let Some((_, s, e)) = old {
            g.files.reused.lock().unwrap().push((s, e));
        }
        let (id, s, e) = old.unwrap_or_else(|| {
            let id = g.modules.extend(&[new]);
            let (s, e) = g.load_late(id, up, name, kid.path, at);
            late_macros(g, s, e);
            if place != 0 {
                g.files.placed.lock().unwrap().insert(place, (id, s, e));
            }
            (id, s, e)
        });
        let (p, r) = inner(g, s);
        if r & OFF != 0 {
            return;
        }
        if r & BARE != 0 {
            g.modules.at(id as usize).bare = true;
        }
        self.define(name, mkdef(d::MOD, id), 0, vis, at);
        self.sc.enter(used || r & USED != 0);
        self.sc.log(s);
        let depth = std::mem::take(&mut self.x.as_mut().unwrap().depth);
        (self.m, self.p) = (id, p);
        self.within(e, |c| c.items(e));
        self.x.as_mut().unwrap().depth = depth;
        (self.m, self.p) = (up, after);
        self.sc.leave(after);
        self.sc.log(after);
    }
    /// Ends the chunk here, and starts another one.
    fn cut(&mut self, kid: Option<Kid>) {
        self.done.push(std::mem::take(&mut self.o));
        self.ended.push(Chunk {
            mods: std::mem::take(&mut self.mods),
            end: self.m,
            marks: std::mem::take(&mut self.marks),
            pieces: std::mem::take(&mut self.done),
            kid,
            paths: std::mem::take(&mut self.paths),
            from: (self.start, self.ended.len() as u32),
            calls: std::mem::take(&mut self.calls),
            ..Default::default()
        });
        self.m = UP;
    }
    /// Reads the `{..}` at the cursor of the item that starts at `first`. If there are macros in it that are not known
    /// yet, the whole item becomes a hole: false.
    fn block(&mut self, first: u32, f: impl FnOnce(&mut Self, u32) -> bool) -> bool {
        if self.t() & 63 != k::LC {
            fail(
                (self.p.saturating_sub(2)..self.p + 3)
                    .find(|q| self.g.tok(*q) == odd::SUFFIX)
                    .unwrap_or(self.p),
                "expected `{`",
            );
        }
        let end = self.p + (self.t() >> 6);
        let nb = self.bodies.len();
        let l = (
            self.o.names.len(),
            self.o.fns.len(),
            self.o.consts.len(),
            self.o.atys.len(),
            self.o.titems.len(),
            self.o.assoc.len(),
            self.o.exports.len(),
        );
        let mut off = false;
        let known = (self.x.is_none() || !self.waits()) && {
            self.p += 1;
            if self.t() == k::HASH {
                let r;
                (self.p, r) = inner(self.g, self.p);
                off = r & OFF != 0;
            }
            !off && f(self, end)
        };
        // What the macros in it made may call others.
        let known = known
            && !(self.x.is_some()
                && !self.g.mac.no_items()
                && (nb..self.bodies.len()).any(|i| {
                    let (b, e, _) = self.bodies[i];
                    self.unknown(b, e)
                }));
        self.p = end + 1;
        if !known {
            self.o.names.truncate(l.0);
            self.o.fns.truncate(l.1);
            self.o.consts.truncate(l.2);
            self.o.atys.truncate(l.3);
            self.o.titems.truncate(l.4);
            self.o.assoc.truncate(l.5);
            self.o.exports.truncate(l.6);
            self.bodies.truncate(nb);
            // Without what a `#![cfg]` cuts out there is nothing to come back to.
            if !off {
                self.hole(first, false);
            }
        }
        known
    }
    /// Must the item at `start` wait until macros can be called, as one gives its name for the linker?
    fn name_waits(&self, flags: u32, first: u32, start: u32) -> bool {
        flags & attr::SYMBOL != 0 && self.x.is_none() && attr::named_by_macro(self.g, first, start)
    }
    /// At `safe fn` or `safe static`?
    fn safety(&self) -> bool {
        self.t() & 63 == k::IDENT
            && matches!(self.g.tok(self.p + 1), x if x == kw(s::FN) || x == kw(s::STATIC))
            && self.g.name(self.t() >> 6) == "safe"
    }
    /// The linker gets the name of an item in an `extern` block.
    fn plain_name(&self, p: u32, n: u32) {
        if !self.g.name(n).is_ascii() {
            fail(p, "items in `extern` blocks cannot use non-ascii identifiers");
        }
    }
    /// `un`: of an `unsafe extern` block, whose items may say `safe` or `unsafe`.
    fn extern_items(&mut self, end: u32, un: bool, abi: u32) -> bool {
        while self.p < end {
            let first = self.p;
            let flags = self.attrs();
            if flags & OFF != 0 {
                self.p = self.cut_out(self.p, Around::Extern);
                continue;
            }
            if self.name_waits(flags, first, self.p) {
                return false;
            }
            if flags & PROC != 0 {
                if self.x.is_none() {
                    return false;
                }
                match self.foreign(first, self.p, &mut |x, e| {
                    if !x.extern_items(e, un, abi) {
                        x.nobody()
                    }
                }) {
                    Foreign::Later => {
                        self.p = first;
                        return false;
                    }
                    _ => continue,
                }
            }
            if (self.t() & 63 != k::KW || self.g.tok(self.p + 1) == k::PATH) && !self.safety() && at_mac(self.g, self.p)
            {
                if self.x.is_none() {
                    return false;
                }
                self.mac(flags, false, &mut |x, e| {
                    if !x.extern_items(e, un, abi) {
                        x.nobody()
                    }
                });
                continue;
            }
            let start = self.p;
            let vis = self.vis();
            let safe = self.safety();
            if self.t() == kw(s::UNSAFE) || safe {
                if !un {
                    fail(
                        self.p,
                        "items in `extern` blocks without an `unsafe` qualifier cannot have safety qualifiers",
                    );
                }
                self.p += 1;
            }
            if self.eat(kw(s::STATIC)) {
                let m = self.eat(kw(s::MUT));
                let at = self.p;
                let (n, c) = self.konst(
                    5 + m as u8
                        | (safe as u8) << 3
                        | (self.g.weaks.lock().unwrap().iter().any(|p| (first..start).contains(p))) as u8 * WEAK,
                );
                self.plain_name(at, n);
                if flags & attr::SYMBOL != 0 {
                    self.symbol(first, start, c, true);
                }
                self.define(n, 0, c, vis, at);
                continue;
            }
            if self.t() == kw(s::TYPE) {
                self.extern_type(vis);
                continue;
            }
            if self.t() == kw(s::CONST)
                && matches!(self.g.tok(self.p + 1), t if t & 63 == k::IDENT || t == kw(s::UNDERSCORE))
            {
                fail(self.p + 1, "extern items cannot be `const`");
            }
            self.no_item();
            self.want(kw(s::FN), "`fn`");
            let at = self.p;
            let (n, f) = self.func(1);
            self.plain_name(at, n);
            if self.g.name(n).starts_with("__enzyme_") {
                self.g.gate(at, "link_enzyme_intrinsics");
            }
            self.o.fns[di(f)].tr |=
                if safe { 0 } else { UNSAFE } | abi | if flags & attr::TRACK != 0 { TRACKED } else { 0 };
            if flags & attr::SYMBOL != 0 {
                self.symbol(first, start, f, true);
            }
            if let Some(m) = self.from {
                self.import_from(m, f, n);
            }
            self.define(n, 0, f, vis, at);
        }
        true
    }
    /// `type T;`: a struct without fields, but nothing that needs its size may use it.
    #[cold]
    fn extern_type(&mut self, vis: u32) {
        let g = self.g;
        g.needs(self.p, EXTTY);
        self.p += 1;
        let at = self.p;
        let name = self.ident();
        self.plain_name(at, name);
        match self.t() & 63 {
            k::LT => fail(self.p, "`type`s inside `extern` blocks cannot have generic parameters"),
            k::COLON => fail(self.p, "bounds on `type`s in `extern` blocks have no effect"),
            k::EQ => fail(self.p, "incorrect `type` inside `extern` block"),
            _ if self.t() == kw(s::WHERE) => fail(self.p, "`type`s inside `extern` blocks cannot have `where` clauses"),
            _ => {}
        }
        let id = self.o.adts.len() as u32;
        self.define(name, mkdef(d::TYPE, id), 0, vis, at);
        self.o.adts.push(Adt {
            tail: t::UNIT,
            name,
            module: self.m,
            tok: self.p,
            ty: 0,
            fields: 0,
            nfields: 0,
            kind: 2,
            thin: 0,
            state: 0,
            lang: 0,
            der: 0,
            derive: 0,
            repr: attr::FOREIGN,
            variants: self.o.variants.len() as u32,
            nvariants: 0,
            gt: 0,
            lt: 0,
            np: 0,
            f0: 0,
            nf: 0,
            wh: 0,
            b0: 0,
            nb: 0,
            forever: false,
            drop: 0,
            vis,
        });
        self.want(k::SEMI, "`;`");
    }
    /// `tr`: of a trait; `ctr`: of a `const impl`.
    fn impl_items(&mut self, end: u32, tr: bool, ctr: bool) -> bool {
        while self.p < end {
            let first = self.p;
            let flags = self.attrs();
            let start = self.p;
            if flags & OFF != 0 {
                self.p = self.cut_out(self.p, Around::Impl);
                continue;
            }
            if flags & DERIVED != 0 {
                fail(self.p, NODERIVE);
            }
            if self.name_waits(flags, first, start) {
                return false;
            }
            if flags & PROC != 0 {
                if self.x.is_none() {
                    return false;
                }
                match self.foreign(first, start, &mut |c, e| {
                    if !c.impl_items(e, tr, ctr) {
                        c.nobody()
                    }
                }) {
                    Foreign::Later => {
                        self.p = first;
                        return false;
                    }
                    _ => continue,
                }
            }
            if tr && self.t() == kw(s::PUB) {
                fail(self.p, NOVIS);
            }
            let vis = self.vis();
            let dflt = self.t() & 63 == k::IDENT && crate::cfg::default_item(self.g, self.p);
            // In an impl without a trait it says nothing.
            if dflt {
                self.p += 1;
            }
            let konst = self.g.const_fn(self.p);
            if konst {
                if tr {
                    fail(self.p, NOCONST);
                }
                if ctr {
                    fail(self.p, "redundant `const` fn marker in const impl");
                }
                self.p += 1;
            }
            if self.t() == kw(s::ASYNC) && self.g.item_at(self.p) {
                if ctr {
                    fail(self.p, "async functions are not allowed in `const` impls");
                }
                self.p += 1;
            }
            self.gen_();
            let x = if self.eat(kw(s::FN)) {
                self.func(0)
            } else if self.eat(kw(s::TYPE)) {
                let n = self.ident();
                let q = self.p;
                if self.t() == k::LT {
                    self.p = self.g.skip_angles(q);
                }
                self.to_eq();
                self.want(k::EQ, "`=`");
                self.skip_to_semi();
                self.heads(q);
                (n, mkdef(d::ATYPE, q))
            } else if self.eat(kw(s::CONST)) {
                self.assoc_const()
            } else if !matches!(self.t(), x if x == kw(s::UNSAFE) || x == kw(s::EXTERN)) && at_mac(self.g, self.p) {
                if self.g.tok(start) == kw(s::PUB) {
                    fail(start, "can't qualify macro invocation with `pub`");
                }
                if self.x.is_none() {
                    return false;
                }
                self.mac(flags, false, &mut |c, e| {
                    if !c.impl_items(e, tr, ctr) {
                        c.nobody()
                    }
                });
                continue;
            } else {
                self.qualified(0)
            };
            if self.cut {
                self.uncollect();
                continue;
            }
            if konst {
                self.o.fns[di(x.1)].tr |= KONST;
            }
            if flags & attr::TRACK != 0 && dk(x.1) == d::FN {
                self.o.fns[di(x.1)].tr |= TRACKED;
            }
            if flags & attr::FEAT != 0 && dk(x.1) == d::FN {
                self.o.fns[di(x.1)].tr |= FEATF;
            }
            if dflt {
                self.g.needs(start, if dk(x.1) == d::FN { SPECIAL } else { SPECALL });
                self.g.dflts.lock().unwrap().push(match dk(x.1) {
                    d::FN => self.o.fns[di(x.1)].sig,
                    d::CONST => self.o.consts[di(x.1)].tok,
                    _ => di(x.1) as u32,
                });
            }
            if flags & attr::SYMBOL != 0 && dk(x.1) == d::FN {
                self.symbol(first, start, x.1, false);
            }
            self.o.assoc.push((x.0, x.1, vis));
        }
        true
    }
    /// The items of trait `id`.
    fn trait_items(&mut self, end: u32, id: u32) -> bool {
        while self.p < end {
            let first = self.p;
            let flags = self.attrs();
            if flags & OFF != 0 {
                self.p = self.cut_out(self.p, Around::Trait);
                continue;
            }
            if (flags >> 16) as u8 != 0 && flags & attr::LOOK != attr::LOOK {
                self.o.lang = (flags >> 16) as u8;
            }
            if flags & DERIVED != 0 {
                fail(self.p, NODERIVE);
            }
            if flags & PROC != 0 {
                if self.x.is_none() {
                    return false;
                }
                match self.foreign(first, self.p, &mut |c, e| {
                    if !c.trait_items(e, id) {
                        c.nobody()
                    }
                }) {
                    Foreign::Later => {
                        self.p = first;
                        return false;
                    }
                    _ => continue,
                }
            }
            let (nm, x);
            if self.t() == kw(s::FINAL)
                && matches!(self.g.tok(self.p + 1), x if x == kw(s::FN) || x == kw(s::UNSAFE) || x == kw(s::EXTERN))
            {
                self.g.needs(self.p, FINALF);
                self.p += 1;
                let mut q = self.p;
                while !matches!(self.g.tok(q) & 63, k::LC | k::SEMI | k::EOF) {
                    q += 1;
                }
                if self.g.tok(q) & 63 != k::LC {
                    fail(self.p, "`final` is only allowed on associated functions with a body");
                }
            }
            if self.g.const_fn(self.p) {
                fail(self.p, NOCONST);
            }
            if self.t() == kw(s::ASYNC) && self.g.item_at(self.p) {
                self.p += 1;
            }
            self.gen_();
            if self.eat(kw(s::TYPE)) {
                nm = self.ident();
                let (gt, np) = self.skip_generics();
                x = mkdef(d::ATYPE, self.o.atys.len() as u32);
                self.o.atys.push(AType {
                    name: nm,
                    tr: id,
                    tok: self.p,
                    b0: 0,
                    nb: 0,
                    hid: 0,
                    gt,
                    np,
                    w0: 0,
                    nw: 0,
                    rlx: false,
                    sized: false,
                    al: 0,
                });
                if !matches!(self.t(), k::COLON | k::SEMI | k::EQ) && self.t() != kw(s::WHERE) {
                    fail(self.p, "expected `:` or `;`");
                }
                self.skip_to_semi();
            } else if self.eat(kw(s::CONST)) {
                (nm, x) = self.assoc_const();
                self.o.consts[di(x)].tr = id + 1;
            } else if !matches!(self.t(), x if x == kw(s::UNSAFE) || x == kw(s::EXTERN)) && at_mac(self.g, self.p) {
                if self.x.is_none() {
                    return false;
                }
                self.mac(flags, false, &mut |c, e| {
                    if !c.trait_items(e, id) {
                        c.nobody()
                    }
                });
                continue;
            } else {
                (nm, x) = self.qualified(2);
                self.o.fns[di(x)].tr |= id + 1 | if flags & attr::TRACK != 0 { TRACKED } else { 0 };
                if flags & attr::FEAT != 0 {
                    self.o.fns[di(x)].tr |= FEATF;
                }
                let q = self.o.fns[di(x)].sig;
                if self.o.fns[di(x)].tr & ASYNC != 0 {
                    self.ret_type(q, id);
                }
                let q = q + (self.g.tok(q) >> 6) + 1;
                if self.g.tok(q) == k::ARROW {
                    self.rets(q, id);
                }
            }
            self.o.titems.push(TItem { def: x, tr: id, next: nm, n: 0 });
        }
        true
    }
    fn ret_type(&mut self, tok: u32, tr: u32) {
        self.o.atys.push(AType {
            name: s::IMPL,
            tr,
            tok,
            b0: 0,
            nb: 0,
            hid: 0,
            gt: 0,
            np: 0,
            w0: 0,
            nw: 0,
            rlx: false,
            sized: false,
            al: 0,
        });
    }
    /// Each `impl` in the result at `q` of a fn of trait `id` stands for an associated type without a name
    /// (`Fx::opaque_ret`), and so does the future of an `async fn`, by the place of its parameters.
    fn rets(&mut self, mut q: u32, id: u32) {
        loop {
            let t = self.g.tok(q);
            if matches!(t & 63, k::LC | k::SEMI | k::EOF) || t == kw(s::WHERE) {
                return;
            }
            if t & 63 == k::MACID {
                q = past_call(self.g, q);
                continue;
            }
            if t == kw(s::IMPL) {
                self.ret_type(q, id);
            }
            q += 1;
        }
    }
    /// Rejects attributes at the end of a block of items.
    fn no_item(&self) {
        if self.t() & 63 == k::RC && self.g.tok(self.p - 1) == k::RB {
            fail(self.p - 1, "expected item after attributes");
        }
    }
    /// `unsafe extern "C" fn ..`, see `func`.
    fn qualified(&mut self, kind: u32) -> (u32, Def) {
        if kind == 2 && self.t() == kw(s::PUB) {
            fail(self.p, NOVIS);
        }
        self.no_item();
        let u = self.eat(kw(s::UNSAFE));
        let mut c = self.eat(kw(s::EXTERN));
        let win = if c && self.g.is_win(self.p) { WIN } else { 0 };
        if c {
            (self.p, c) = self.g.abi(self.p);
        }
        self.want(kw(s::FN), "`fn`");
        let r = self.func(kind);
        self.o.fns[di(r.1)].tr |= if c { CDEF | win } else { 0 } | if u { UNSAFE } else { 0 };
        r
    }
    /// The module around the cursor that is not a block.
    fn real(&self) -> u32 {
        let mut m = self.m;
        if self.x.is_some() {
            return self.g.real(m);
        }
        while m & UP == 0 && self.mods[m as usize].block {
            m = self.mods[m as usize].parent;
        }
        if m & UP != 0 && m & !UP != 0 && m & !UP <= self.blocks {
            UP | self.blocks + 1
        } else {
            m
        }
    }
    /// `kind`: that of `Konst`, and 4 in an `extern` block, 8 if it is safe there, `WEAK`, which else is one with
    /// `#[thread_local]`.
    fn assoc_const(&mut self) -> (u32, Def) {
        if self.t() == kw(s::UNDERSCORE) {
            fail(self.p, "`const` items in this context need a name");
        }
        self.konst(0)
    }
    fn konst(&mut self, kind: u8) -> (u32, Def) {
        if self.t() & 63 == k::LC {
            fail(
                self.p - 1,
                if self.g.feature("const_block_items") {
                    "unsupported: const block items"
                } else {
                    "const block items are experimental"
                },
            );
        }
        let name = if kind == 0 && self.eat(kw(s::UNDERSCORE)) {
            s::UNDERSCORE
        } else {
            self.ident()
        };
        if self.t() == k::LT {
            fail(self.p, "a `const` item with generic parameters is experimental, and not supported");
        }
        self.o.consts.push(Con { name, module: self.m, tok: self.p, tr: 0, kind });
        let q = self.p;
        self.skip_to_semi();
        self.body(q, 0);
        (name, mkdef(d::CONST, self.o.consts.len() as u32 - 1))
    }
    /// `kind`: 0 with a body, 1 extern, 2 in a trait, 3 an intrinsic: these may be without.
    fn func(&mut self, kind: u32) -> (u32, Def) {
        let mut inl = std::mem::take(&mut self.inl);
        let at = self.p;
        let name = self.ident();
        let (gt, np) = self.skip_generics();
        if np != 0
            && crate::inside()
            && (at..self.p)
                .any(|q| self.g.tok(q) & 63 == k::IDENT && self.g.name(self.g.tok(q) >> 6) == "rustc_panics_when_zero")
        {
            inl |= crate::inline::LOOK;
        }
        if kind == 1 && np != 0 {
            fail(at, "foreign items may not have type parameters");
        }
        if self.t() & 63 != k::LP {
            fail(self.p, "expected `(`");
        }
        let sig = self.p;
        self.skip_group();
        let body = if kind == 1 {
            loop {
                match self.t() & 63 {
                    k::SEMI => break,
                    k::LC if self.at_body() => {
                        fail(at, "incorrect function inside `extern` block: it cannot have a body")
                    }
                    k::LP | k::LB | k::LC => self.skip_group(),
                    k::EOF => fail(self.p, "expected `;`"),
                    _ => self.p += 1,
                }
            }
            self.heads(at);
            self.p += 1;
            0
        } else {
            loop {
                match self.t() & 63 {
                    k::LC if self.at_body() => break,
                    k::LC | k::LB | k::LP => self.skip_group(),
                    k::BANG => self.skip_call(),
                    k::SEMI if kind >= 2 => break,
                    k::SEMI | k::EOF => self.no_body(sig),
                    _ => self.p += 1,
                }
            }
            self.heads(at);
            if self.t() == k::SEMI {
                self.p += 1;
                0
            } else {
                let b = self.p;
                self.skip_group();
                self.cut = kind == 0 && hollow(self.g, b);
                if !self.cut {
                    self.body(b, self.o.fns.len() as u32 + 1);
                }
                b
            }
        };
        self.o.fns.push(Fun {
            name,
            module: self.m,
            sig,
            body,
            gt,
            tr: if self.g.is_async(at) { ASYNC } else { 0 },
            inl,
        });
        (name, mkdef(d::FN, self.o.fns.len() as u32 - 1))
    }
    /// The fn that was read last is not there: `fn f() { #![cfg(off)] .. }`.
    #[cold]
    fn uncollect(&mut self) {
        self.cut = false;
        self.o.fns.pop();
    }
    /// What follows in a `use` after the path that ends with step `up`.
    fn use_tree(&mut self, mut up: u32, vis: u32) {
        loop {
            let tk = self.p;
            let t = self.t();
            match t & 63 {
                // `::`: a step of its own, see `imports::first`.
                k::PATH if up == 0 => {
                    self.p += 1;
                    let root = self.g.e15.0 && self.t() == k::STAR;
                    self.o
                        .steps
                        .push(Step { up, sym: if root { s::CRATE } else { s::UNDERSCORE }, tok: tk });
                    up = self.o.steps.len() as u32;
                    if self.t() == k::STAR && !root {
                        fail(tk, "cannot glob-import all possible crates");
                    }
                    if self.t() & 63 != k::LC {
                        continue;
                    }
                }
                k::STAR => {
                    self.p += 1;
                    if up == 0 {
                        if !self.g.e15.0 {
                            fail(tk, "bare glob");
                        }
                        self.o.steps.push(Step { up, sym: s::CRATE, tok: tk });
                        up = self.o.steps.len() as u32;
                    }
                    return self.import(up, 0, vis, GLOB);
                }
                k::LC => {
                    let end = self.p + (t >> 6);
                    self.p += 1;
                    // `a::{}`: there must be an `a`.
                    if self.p == end && up != 0 && self.g.tok(self.o.steps[up as usize - 1].tok) & 63 == k::IDENT {
                        self.import(up, s::UNDERSCORE, self.m, TYPE_ONLY);
                    }
                    while self.p < end {
                        self.use_tree(up, vis);
                        if self.p < end {
                            self.want(k::COMMA, "`,`");
                        }
                    }
                    self.p = end + 1;
                    return;
                }
                k::IDENT | k::KW => {
                    self.p += 1;
                    let sym = t >> 6;
                    let only = sym == s::SELF && up != 0;
                    let more = self.t() == k::PATH;
                    if !only {
                        self.o.steps.push(Step { up, sym, tok: tk });
                        up = self.o.steps.len() as u32;
                    }
                    if more {
                        self.p += 1;
                        continue;
                    }
                    let name = if self.eat(kw(s::AS)) {
                        if self.eat(kw(s::UNDERSCORE)) {
                            s::UNDERSCORE
                        } else {
                            self.ident()
                        }
                    } else {
                        let l = self.o.steps[up as usize - 1];
                        if self.g.tok(l.tok) & 63 == k::KW {
                            fail(
                                tk,
                                "imports of a crate root or a parent module need to be explicitly named: `use .. \
                                as name`",
                            );
                        }
                        l.sym
                    };
                    return self.import(up, name, vis, if only || name == s::UNDERSCORE { TYPE_ONLY } else { 0 });
                }
                // `$p:path`
                k::NTO if up == 0 => {
                    let end = tk + (t >> 6);
                    self.p += 1;
                    if self.t() == k::PATH {
                        self.o.steps.push(Step { up, sym: s::UNDERSCORE, tok: self.p });
                        up = self.o.steps.len() as u32;
                        self.p += 1;
                    }
                    loop {
                        let t = self.t();
                        if self.p >= end || !matches!(t & 63, k::IDENT | k::KW) {
                            fail(self.p, "expected identifier");
                        }
                        self.o.steps.push(Step { up, sym: t >> 6, tok: self.p });
                        up = self.o.steps.len() as u32;
                        self.p += 1;
                        if self.p >= end || self.t() != k::PATH {
                            break;
                        }
                        self.p += 1;
                    }
                    if self.p < end {
                        fail(self.p, "unexpected generic arguments in path");
                    }
                    self.p = end + 1;
                    if self.eat(k::PATH) {
                        continue;
                    }
                    let name = if self.eat(kw(s::AS)) {
                        if self.eat(kw(s::UNDERSCORE)) {
                            s::UNDERSCORE
                        } else {
                            self.ident()
                        }
                    } else {
                        self.o.steps[up as usize - 1].sym
                    };
                    return self.import(up, name, vis, if name == s::UNDERSCORE { TYPE_ONLY } else { 0 });
                }
                k::PATH => fail(tk, "the crate root in paths can only be used in start position"),
                _ => fail(tk, "expected path"),
            }
        }
    }
    fn import(&mut self, up: u32, name: u32, vis: u32, flags: u8) {
        let l = self.o.steps[up as usize - 1];
        self.o
            .imports
            .push(Import { module: self.m, up: l.up, sym: l.sym, tok: l.tok, name, vis, flags });
    }
    /// `macro name(..) { .. }` or `macro name { (..) => { .. } .. }` at `p`: an item like others, found by path and not
    /// by where it is.
    #[cold]
    fn decl(&mut self, p: u32, vis: u32, flags: u32) {
        let g = self.g;
        let (name, open, after) = decl(g, p);
        g.needs(p, DECL);
        g.syms.macs.store(true, Relaxed);
        let m = if flags & BUILTIN != 0 {
            Macro::builtin(name, 0)
        } else {
            define(g, name, open, GLOBAL, self.x.as_ref().map_or(0, |x| x.depth))
        };
        // Until its module is known: is it to have the hygiene of a `macro`?
        if m.native == Native::No && flags & SEMI == 0 {
            m.at.store(HYGIENIC, Relaxed);
        }
        self.o.macros.push((Box::leak(Box::new(m)), self.m, vis, p + 1));
        self.p = after;
    }
}
