//! The walk over the tokens of items, which lists what they define: `Collect`. Bodies are skipped. What it finds counts
//! from the start of a chunk or of an expansion; `enter` gives it numbers.
use crate::definitions;
use crate::{attr, attributes::*, collect::*, glob::*, lex::*, mac::syntax::Around, mac::*};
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
    /// In an `extern` block: what that says, by its number in `calls::ABIS`.
    pub abi: u8,
}
/// What an `extern` block says of all fns in it: bits for `Fun::tr`, and `Fun::abi`.
#[derive(Clone, Copy)]
struct Extern {
    tr: u32,
    abi: u8,
}
const NOCONST: [&str; 2] =
    ["functions in traits cannot be declared const", "functions in trait impls cannot be declared const"];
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
/// modules from that of the chunk. `inh`: number of items in inherent impls. `hc`: see
/// `G::hc`.
#[derive(Default)]
pub struct Piece {
    /// What the trait that is being read is to the compiler, by one of its fns.
    pub lang: LangBits,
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
    /// How long its lists are.
    fn lengths(&self) -> [usize; 15] {
        [
            self.names.len(),
            self.fns.len(),
            self.consts.len(),
            self.adts.len(),
            self.variants.len(),
            self.aliases.len(),
            self.traits.len(),
            self.atys.len(),
            self.titems.len(),
            self.impls.len(),
            self.assoc.len(),
            self.exports.len(),
            self.imports.len(),
            self.steps.len(),
            self.macros.len(),
        ]
    }
    /// Takes back what came after they were as long as this.
    fn cut_to(&mut self, lengths: [usize; 15]) {
        let [names, fns, consts, adts, variants, aliases, traits, atys, titems, impls, assoc, exports, imports, steps, macros] =
            lengths;
        self.names.truncate(names);
        self.fns.truncate(fns);
        self.consts.truncate(consts);
        self.adts.truncate(adts);
        self.variants.truncate(variants);
        self.aliases.truncate(aliases);
        self.traits.truncate(traits);
        self.atys.truncate(atys);
        self.titems.truncate(titems);
        self.impls.truncate(impls);
        self.assoc.truncate(assoc);
        self.exports.truncate(exports);
        self.imports.truncate(imports);
        self.steps.truncate(steps);
        self.macros.truncate(macros);
    }
    /// How many entries of `Names` its items will ever have: here, by imports (without the scopes of traits), and by
    /// impls.
    pub fn entries(&self) -> usize {
        self.names.len()
            + self.traits.len()
            + self.variants.len()
            + self.titems.len()
            + self.imports.len()
            + self.xcrates
            + (self.inh + self.ntimpls) as usize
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
/// `Start`: a file, from this position on; with `#![macro_use]`?
pub enum Mark {
    Open(bool),
    Close(u32),
    Macro(&'static Macro, u32),
    Hole,
    Start(u32, bool),
    Uses(MacroUses),
}
/// `#[macro_use] extern crate krate;`, or `#[macro_use(a, b)]`: where the names of the only ones are.
pub struct MacroUses {
    pub krate: u32,
    pub only: Option<Vec<u32>>,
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
    /// It is the start of a file with `#![no_implicit_prelude]`.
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
    pub uses: Vec<MacroUses>,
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
/// What the attributes of a fn mean for `Fun::tr`.
fn fn_bits(attributes: &Attributes) -> u32 {
    let tracked = if attributes.has(Attribute::TrackCaller) {
        TRACKED
    } else {
        0
    };
    tracked
        | if attributes.has(Attribute::TargetFeature) {
            FEATF
        } else {
            0
        }
}
/// And for `Func::inl`.
fn inline_bits(attributes: &Attributes) -> u8 {
    attributes.iter().fold(0, |bits, a| {
        bits | match a {
            Attribute::Inline(Inline::Hint) => crate::inline::HINT_,
            Attribute::Inline(Inline::Always) => crate::inline::HINT_ | crate::inline::ALWAYS,
            Attribute::Inline(Inline::Never) => crate::inline::NEVER,
            Attribute::Looked => crate::inline::LOOK,
            _ => 0,
        }
    })
}
/// What stands in front of the name of an item.
struct Head {
    /// Where its attributes begin, and where they end.
    first: u32,
    start: u32,
    /// Behind the keyword, `word`; of a union that is `struct`, of an `unsafe extern "C" fn` it is `unsafe`.
    at: u32,
    word: u32,
    attributes: Attributes,
    vis: u32,
    /// `default impl`; `const impl` or `const trait`; `unsafe` before these two; `auto trait`; a union; `const fn`.
    part: bool,
    ctr: bool,
    uns: bool,
    auto: bool,
    uni: bool,
    konst: bool,
}
/// An associated type of trait `tr`, at `tok`: one that an `impl Trait` in the result of a fn stands for.
fn bare_aty(tr: TraitId, tok: u32) -> AType {
    AType {
        name: s::IMPL,
        of: Told::new(Giver::Trait(tr).into()),
        tok,
        b0: BoundId::default(),
        nb: 0,
        hid: Told::new(None),
        defines: Maybe::NONE,
        end: Told::new(None),
        gt: 0,
        np: 0,
        w0: BoundId::default(),
        nw: 0,
        rlx: false,
        sized: false,
        has_size: false,
        stands: StandsBits::RESULT,
        alias: Maybe::NONE,
    }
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
        (c.p, r) = g.with_attributes(p, || inner(g, p));
        if r.cut_out() {
            return vec![Chunk { end: UP, off: true, pieces: vec![Piece::default()], ..Default::default() }];
        }
        bare = r.has(Attribute::NoPrelude);
        if start == FILE {
            c.marks.push(Mark::Start(p, r.uses_macros()));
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
            self.g.needs(self.p, Feature::GenBlocks);
            self.p += 1;
        }
        r
    }
    /// Is there an `async` behind the visibility at `q`?
    #[cold]
    fn asyn(&self, q: u32) -> bool {
        (q..q + 9)
            .map(|q| self.g.tok(q))
            .take_while(|t| !matches!(t.kind(), k::LC | k::SEMI | k::EOF) && *t != kw(s::FN))
            .any(|t| t == kw(s::ASYNC))
    }
    fn want(&mut self, t: u32, what: &str) {
        if !self.eat(t) {
            if self.t().kind() == k::RC && self.g.tok(self.p - 1).kind() == k::RB {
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
            if matches!(t.kind(), k::LC | k::LP | k::LB) {
                q += t.payload();
            }
            q += 1;
            if t.kind() == k::LC && self.g.tok(q) == k::COMMA {
                fail(q, crate::fx::say::left_over(self.g, q, "expected item, found `,`"));
            }
        }
        let start = crate::attr::head_of(self.g, sig - 1);
        let of_impl = crate::spans::item_around(self.g, start) == Some(s::IMPL);
        let msg = if of_impl {
            "associated function in `impl` without body"
        } else {
            "free function without a body"
        };
        fail(start, msg)
    }
    /// Behind what may stand before a `fn` there is none.
    #[cold]
    fn no_fn(&self) -> ! {
        let g = self.g;
        let (t, next) = (self.t(), g.tok(self.p + 1));
        if self.asyn(self.p) {
            fail(self.p, "expected `extern` or `fn`, found `async`");
        }
        if t.kind() != k::IDENT {
            fail(self.p, crate::fx::say::left_over(g, self.p, "expected `fn`"));
        }
        if g.name(t.payload()) == "async" && (next == kw(s::FN) || next == kw(s::UNSAFE)) {
            fail(self.p, "`async fn` is not permitted in Rust 2015");
        }
        if next.kind() == k::LP || next == k::LT {
            fail(self.p, "missing `fn` for function definition");
        }
        fail(self.p + 1, "expected one of `!` or `::`")
    }
    /// Over a `where` in front of the `=` of a type.
    fn to_eq(&mut self) {
        if self.t() == kw(s::WHERE) {
            while !matches!(self.t().kind(), k::EQ | k::GE | k::SHREQ | k::SEMI | k::EOF | k::RC) {
                match self.t().kind() {
                    k::LP | k::LB | k::LC => self.p += self.t().payload() + 1,
                    // The `=` of `Iterator<Item = u8>` is not the one.
                    k::LT | k::SHL => self.p = self.g.skip_angles(self.p),
                    _ => self.p += 1,
                }
            }
        }
    }
    /// The `=` of a `type` whose name ends at `name`. In `type A<T>= ..` the lexer has read `>=`.
    fn want_eq(&mut self, name: u32) {
        self.to_eq();
        if matches!(self.t(), k::GE | k::SHREQ) && self.g.ends_in_eq(name, self.p) {
            self.p += 1;
        } else {
            self.want(k::EQ, "`=`");
        }
    }
    fn ident(&mut self) -> u32 {
        let t = self.t();
        if t.kind() != k::IDENT {
            fail(self.p, "expected identifier");
        }
        self.p += 1;
        t.payload()
    }
    /// Skips `! (..)`, or the type `!`.
    #[cold]
    fn skip_call(&mut self) {
        if self.g.tok(self.p - 1).kind() == k::MACID {
            self.p += 1;
            self.skip_group();
        } else {
            self.p += 1;
        }
    }
    pub fn skip_group(&mut self) {
        self.p += self.t().payload() + 1;
    }
    /// Reads the attributes in front of an item.
    fn attrs(&mut self) -> Attributes {
        self.inl = 0;
        if self.t() != k::HASH {
            return Attributes::default();
        }
        let first = self.p;
        let (start, mut attributes) = item_attrs(self.g, first);
        self.p = start;
        self.inl = inline_bits(&attributes);
        if !self.g.mac.attrs.is_empty() && self.twins(first) {
            attributes.add(Attribute::Foreign);
        }
        attributes
    }
    /// Is one of the attributes from `p` to the cursor named like a macro?
    #[cold]
    #[inline(never)]
    fn twins(&self, mut p: u32) -> bool {
        while p < self.p {
            if twin(self.g, p + 2) {
                return true;
            }
            p += self.g.tok(p + 1).payload() + 2;
        }
        false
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
        if self.t().kind() != k::LP {
            return AT;
        }
        let (a, one) = (self.g.tok(self.p + 1), self.t().payload() == 2);
        let r = if (a == kw(s::CRATE) || self.g.is_root(a)) && one {
            AT | self.g.root.peek()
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
    /// Where the list of parameters here is, if there are lifetimes in it.
    #[inline]
    fn lt(&self) -> u32 {
        if self.t() == k::LT && matches!(self.g.tok(self.p + 1).kind(), k::LIFE | k::HASH) {
            self.p
        } else {
            0
        }
    }
    /// Skips `<...>` if present: (token of `<` or 0, number of type parameters).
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
        self.t().kind() == k::LC
            && !matches!(self.g.tok(self.p + self.t().payload() + 1).kind(), k::COMMA | k::GT | k::SHR | k::RB)
    }
    fn skip_where(&mut self) {
        if self.t() == kw(s::WHERE) {
            while !self.at_body() && self.t().kind() != k::SEMI {
                if self.t() == k::EOF {
                    fail(self.p, "expected `{`");
                }
                if self.t().kind() == k::LC {
                    self.skip_group();
                    continue;
                }
                if matches!(self.t().kind(), k::LP | k::LB) {
                    self.p += self.t().payload();
                }
                self.p += 1;
            }
        }
    }
    fn skip_to_semi(&mut self) {
        let q = self.p;
        loop {
            match self.t().kind() {
                k::SEMI => break,
                k::LP | k::LB | k::LC => self.skip_group(),
                // Behind that is what others read.
                k::EOF | k::RC => fail(q, crate::blame::NO_SEMI),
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
            } else if self.g.lenient.on {
                self.item_alone();
            } else {
                self.item();
            }
        }
    }
    /// The same in a lenient go: a wrong attribute is taken away and the item is read again, any other error is that of
    /// the item, which is left out.
    #[cold]
    #[inline(never)]
    fn item_alone(&mut self) {
        let (g, at, module, mods, marks) = (self.g, self.p, self.m, self.mods.len(), self.marks.len());
        let (done, ended, before) = (self.done.len(), self.ended.len(), self.o.lengths());
        while let Err(e) = guard(|| self.item()) {
            // What stands before a macro call is no longer at hand then.
            if (self.done.len(), self.ended.len()) != (done, ended) {
                e.raise();
            }
            (self.p, self.m) = (at, module);
            self.mods.truncate(mods);
            self.marks.truncate(marks);
            self.bodies.clear();
            self.o.cut_to(before);
            let attribute = g.attribute_around(at, e.tok);
            g.keep(e);
            if let Some((from, to)) = attribute {
                g.put_away(from, to);
                continue;
            }
            g.lose_item(at);
            self.p = g.skip_item(at);
            return;
        }
    }
    fn leave(&mut self) {
        self.p += 1;
        self.m = outer(self.g, &self.mods, self.m);
        self.leave_module(self.p);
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
        if g.tok(self.p).kind() != k::EOF {
            let mut a = at;
            while g.tok(a) == k::HASH {
                a += g.tok(a + 1).payload() + 2;
            }
            while self.p < g.skip_item(a) {
                let e = g.skip_item(a);
                self.items(e);
            }
        }
    }
    /// Reads one item, or one that waits becomes a hole.
    fn item1(&mut self) {
        let first = self.p;
        let mut attributes = self.attrs();
        let start = self.p;
        if start != first {
            self.g.attributed(start, NONE);
            if attributes.cut_out() {
                self.p = self.cut_out(start, Around::Module);
                return;
            }
        }
        if self.name_waits(&attributes) || attributes.foreign() && self.x.is_none() {
            return self.wait(first, start);
        }
        if attributes.foreign() {
            match self.foreign(first, start, &mut |c, e| c.items(e)) {
                Foreign::Done => return,
                Foreign::Later => return self.wait(first, start),
                Foreign::Rest(derives) => attributes.add(Attribute::Derive(derives)),
                Foreign::CutOut => {
                    self.p = self.cut_out(start, Around::Module);
                    return;
                }
            }
        }
        // After its attributes: what is in a `#[test]` that is not there may name macros that are not there, either.
        if (!self.force.is_empty() || self.x.is_some() && !self.g.mac.no_items()) && self.must_wait(start) {
            return self.wait(first, start);
        }
        let Some(h) = self.head(first, start, attributes) else {
            return;
        };
        match h.word {
            s::EXTERN if self.t() == kw(s::CRATE) => self.extern_crate(&h),
            s::MOD => self.module(&h),
            s::MACRO => self.decl(&h),
            s::USE => {
                self.use_tree(0, h.vis);
                self.want(k::SEMI, "`;`");
            }
            s::UNSAFE | s::EXTERN if h.word == s::EXTERN || self.t() == kw(s::EXTERN) => self.extern_item(&h),
            s::UNSAFE => {
                self.want(kw(s::FN), "`fn`");
                self.plain_fn(&h, UNSAFE);
            }
            s::FN => self.plain_fn(&h, 0),
            s::STRUCT | s::ENUM => self.adt(&h),
            s::IMPL => self.impl_block(&h),
            s::TRAIT => self.trait_block(&h),
            s::CONST => {
                attr::no_symbol(self.g, &h.attributes, self.p - 1);
                let (n, c) = self.konst(0);
                if n != s::UNDERSCORE {
                    self.define(n, Def::NONE, c, h.vis, h.at);
                }
            }
            s::STATIC => self.static_item(&h),
            s::TYPE => self.alias(&h),
            _ => {
                self.p = start;
                if at_mac(self.g, start) {
                    return self.mac(&h.attributes, true, &mut |c, e| c.items(e));
                }
                if self.asyn(start) {
                    fail(start, "expected `extern` or `fn`, found `async`");
                }
                crate::fx::say::no_item(self.g, start)
            }
        }
    }
    /// Leaves the item at `start`, whose attributes are at `first`, as a hole.
    fn wait(&mut self, first: u32, start: u32) {
        self.p = self.g.skip_item(start);
        self.hole(first, false);
    }
    /// Is the `impl` here, with a `(` behind it, one of `impl(crate) trait`, and not that of a tuple?
    #[cold]
    fn is_restriction(&self) -> bool {
        let g = self.g;
        let behind = g.tok(self.p + 2 + g.tok(self.p + 1).payload());
        g.tok(self.p + 2) == kw(s::IN)
            || [s::TRAIT, s::CONST, s::UNSAFE].iter().any(|word| behind == kw(*word))
            || behind == tok(k::IDENT, s::AUTO)
    }
    /// Reads what is in front of the name of an item: visibility, qualifiers, keyword. `None`: it was a call of a
    /// macro, which has been read.
    #[inline]
    fn head(&mut self, first: u32, start: u32, attributes: Attributes) -> Option<Head> {
        let vis = self.vis();
        let g = self.g;
        let mut t = self.t();
        // `impl(crate) trait`: see `may_impl`.
        if t == kw(s::IMPL) && g.tok(self.p + 1).kind() == k::LP && self.is_restriction() {
            g.needs(self.p, Feature::ImplRestriction);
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
        let part = t.kind() == k::IDENT
            && crate::cfg::default_item(g, self.p)
            && (g.tok(self.p + 1) == kw(s::IMPL)
                || g.tok(self.p + 1) == kw(s::UNSAFE) && g.tok(self.p + 2) == kw(s::IMPL));
        if part {
            g.needs(self.p, Feature::Specialization);
            self.p += 1;
            t = self.t();
        }
        let ctr = t.kind() == k::KW && g.const_trait(self.p);
        if ctr {
            g.needs(self.p, Feature::ConstTraitImpl);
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
        let uni = t == UNI && g.tok(self.p + 1).kind() == k::IDENT;
        if uni {
            t = kw(s::STRUCT);
        }
        if t.kind() == k::IDENT && crate::cfg::default_item(g, self.p) {
            fail(self.p, "an item cannot be `default`");
        }
        if self.gen_() {
            t = self.t();
        }
        if t.kind() != k::KW {
            if self.p == start && at_mac(g, self.p) {
                self.mac(&attributes, true, &mut |c, e| c.items(e));
                return None;
            }
            crate::fx::say::no_item(g, start);
        }
        if g.tok(start) == kw(s::PUB) && t == kw(s::IMPL) {
            definitions::no_visibility(g, start, definitions::OF_ITEMS);
        }
        if !attributes.derives().is_empty() && t != kw(s::STRUCT) && t != kw(s::ENUM) {
            fail(start, NODERIVE);
        }
        // `const fn` and the like: the same without the `const`.
        let konst = g.const_fn(self.p);
        if konst {
            self.p += 1;
            t = self.t();
        }
        if t == kw(s::ASYNC) {
            self.p += 1;
            self.gen_();
            t = self.t();
            if !matches!(t.payload(), s::FN | s::UNSAFE | s::EXTERN) {
                fail(self.p, "expected `fn`");
            }
        }
        self.p += 1;
        if attributes.has_repr() && !matches!(t.payload(), s::STRUCT | s::ENUM) {
            fail(first, "attribute `repr` can only be used on structs, enums and unions");
        }
        Some(Head {
            first,
            start,
            at: self.p,
            attributes,
            vis,
            word: t.payload(),
            part,
            ctr,
            uns,
            auto,
            uni,
            konst,
        })
    }
    /// `mod name {`: goes into it, see `items`. Or `mod name;`.
    fn module(&mut self, h: &Head) {
        let g = self.g;
        let name = self.ident();
        if matches!(g.name(name), "rustfmt" | "clippy" | "diagnostic" | "miri" | "rust_analyzer")
            || g.feat(Feature::RegisterTool)
        {
            crate::attrform::hidden_tool(g, h.at);
        }
        if self.t().kind() != k::LC {
            return self.file(h, name);
        }
        let open = self.p;
        let (p, r) = inner(g, open + 1);
        if r.cut_out() {
            if self.t().payload() == 0 {
                fail(self.p, "unclosed bracket");
            }
            return self.skip_group();
        }
        self.p = p;
        let path = h.attributes.path().or(r.path());
        let bare = h.attributes.has(Attribute::NoPrelude) || r.has(Attribute::NoPrelude);
        let id = self.new_module(Module { name, parent: self.m, bare, tok: h.at, ..Default::default() });
        self.define(name, mkdef(d::MOD, id), Def::NONE, h.vis, h.at);
        self.m = id;
        if let Some(path) = path {
            if self.x.is_none() {
                self.paths.push((id, path));
            } else {
                g.note_path(id, path);
            }
        }
        self.enter_module(h.attributes.uses_macros() || r.uses_macros());
    }
    /// The number of a new module: in this chunk, or the final one.
    pub fn new_module(&mut self, m: Module) -> u32 {
        if self.x.is_none() {
            self.mods.push(m);
            self.mods.len() as u32 - 1
        } else {
            self.g.modules.extend(&[m])
        }
    }
    /// The textual scope of macros at the start of a module or block. `used`: with `#[macro_use]`.
    pub fn enter_module(&mut self, used: bool) {
        if self.x.is_none() {
            self.marks.push(Mark::Open(used));
        } else {
            self.sc.enter(used);
        }
    }
    /// And at its end, after `p`.
    pub fn leave_module(&mut self, p: u32) {
        if self.x.is_none() {
            self.marks.push(Mark::Close(p));
        } else {
            self.sc.leave(p);
        }
    }
    /// `extern "C" fn` or `extern "C" { .. }`, both also `unsafe`.
    fn extern_item(&mut self, h: &Head) {
        let g = self.g;
        let uns = h.word == s::UNSAFE;
        self.eat(kw(s::EXTERN));
        let win = if g.is_win(self.p) { WIN } else { 0 };
        // Is it an ABI of C?
        let (word, c);
        word = self.p;
        (self.p, c) = g.abi(word);
        if h.konst && self.t() != kw(s::FN) {
            fail(self.p, "expected `fn`");
        }
        if self.eat(kw(s::FN)) {
            return self.fn_item(h, 0, if c { CDEF | win } else { 0 } | if uns { UNSAFE } else { 0 });
        }
        if g.tok(h.start) == kw(s::PUB) {
            definitions::no_visibility(g, h.start, definitions::OF_FOREIGN);
        }
        if !uns && g.edition_of(h.at - 1) >= "2024" {
            CompileError::new(h.at - 1, "extern blocks must be unsafe")
                .label("help: needs `unsafe` before the extern keyword: `unsafe`")
                .marking(crate::marks::Extent::Item)
                .raise();
        }
        if g.target.arch == crate::target::Arch::Wasm32 {
            self.from = attr::import_module(g, &h.attributes);
        }
        let of = Extern { tr: if c { win } else { RUST }, abi: (g.abi_no(word) / 8) as u8 };
        self.block(h.first, |x, e| x.extern_items(e, uns, of));
        self.from = None;
    }
    /// One that is not `extern`. An intrinsic may be without a body.
    fn plain_fn(&mut self, h: &Head, bits: u32) {
        self.fn_item(h, if h.attributes.has(Attribute::Intrinsic) { 3 } else { 0 }, bits);
    }
    /// A fn, with the cursor at its name. `kind`: see `func`. `bits`: for `Fun::tr`.
    fn fn_item(&mut self, h: &Head, kind: u32, mut bits: u32) {
        let at = self.p;
        let (n, f) = self.func(kind);
        if self.cut {
            return self.uncollect();
        }
        bits |= fn_bits(&h.attributes);
        if h.konst {
            bits |= KONST;
        }
        if h.attributes.has(Attribute::Intrinsic) && h.word != s::EXTERN {
            bits |= INTRF;
        }
        self.o.fns[di(f)].tr |= bits;
        self.symbol(&h.attributes, f, false);
        self.define(n, Def::NONE, f, h.vis, at);
    }
    /// A struct, an enum or a union.
    fn adt(&mut self, h: &Head) {
        let g = self.g;
        let name = self.ident();
        let lt = self.lt();
        let (gt, np) = self.skip_generics();
        let wh = if gt != 0
            || self.t() == kw(s::WHERE)
            || self.t().kind() == k::LP && g.tok(self.p + self.t().payload() + 1) == kw(s::WHERE)
        {
            g.find_where(self.p)
        } else {
            0
        };
        self.skip_where();
        let id = AdtId::new(self.o.adts.len());
        let derives = h.attributes.derives();
        let mut a = Adt {
            kind: Form::Enum,
            lang: h.attributes.lang(),
            der: derives.others()
                | if h.attributes.has(Attribute::NonExhaustive) {
                    attr::OPEN
                } else {
                    0
                },
            derive: derives.copy_and_clone(),
            gt,
            lt,
            np,
            wh,
            ..self.bare_adt(name, h.vis)
        };
        if h.word == s::ENUM {
            self.variants(h, id, &mut a);
        } else {
            self.fields(h, &mut a);
        }
        a.thin = if a.repr & attr::TRANSPARENT != 0 {
            Thin::Transparent
        } else if a.is_enum()
            && a.nvariants == 2
            && a.repr == 0
            && self.o.variants[a.variants.row()..].iter().any(|v| v.kind != Form::Unit)
        {
            Thin::LikeOption
        } else if a.is(La::BOX) {
            Thin::Box
        } else {
            Thin::No
        };
        // The name of a tuple or unit struct is also a value.
        let ctor = if matches!(a.kind, Form::Tuple | Form::Unit) {
            id.def()
        } else {
            Def::NONE
        };
        // In a piece a type has the number of its struct or enum: see `enter::Base::name`.
        self.define(name, mkdef(d::TYPE, id.bits()), ctor, h.vis, h.at);
        self.o.hc |= a.derive == 1 << COPY.bits();
        self.o.adts.push(a);
    }
    /// A type `name`, whose fields are at the cursor, as long as no more is known of it.
    fn bare_adt(&self, name: u32, vis: u32) -> Adt {
        Adt {
            module: self.m,
            tok: self.p,
            variants: VariantId::new(self.o.variants.len()),
            vis,
            ..Adt::unit(name)
        }
    }
    /// The variants of enum `id`, which is `a`, with the cursor at the `{`.
    fn variants(&mut self, h: &Head, id: AdtId, a: &mut Adt) {
        let g = self.g;
        if self.t().kind() != k::LC {
            fail(self.p, "expected `{`");
        }
        self.heads(h.start);
        let end = self.p + self.t().payload();
        self.p += 1;
        // Does it derive `Default`, and has a variant been marked as that?
        let derived = a.der >> DEFAULT & 1 != 0;
        let mut given = false;
        while self.p < end {
            let (at, mut r) = (self.p, Attributes::of_variant());
            if self.t() == k::HASH {
                (self.p, r) = variant_attrs(g, at);
            }
            if r.cut_out() {
                self.p = g.skip_variant(self.p);
                continue;
            }
            let dflt = r.has(Attribute::DefaultVariant);
            if dflt && !derived {
                fail(at, "cannot find attribute `default` in this scope: the enum does not derive `Default`");
            }
            if dflt && std::mem::replace(&mut given, true) {
                fail(attr::default_at(g, at), "multiple declared defaults");
            }
            if self.p == end {
                break;
            }
            if self.t() == kw(s::PUB) {
                definitions::no_visibility(g, self.p, definitions::OF_ENUM);
            }
            let name = self.ident();
            let kind = match self.t().kind() {
                k::LP => Form::Tuple,
                k::LC => Form::Named,
                _ => Form::Unit,
            };
            if kind != Form::Unit {
                let q = self.p;
                self.skip_group();
                self.heads(q);
            }
            // The discriminant.
            let mut tok = 0;
            if self.eat(k::EQ) {
                tok = self.p;
                self.p = g.skip_expr(tok);
                self.body(tok - 1, 0);
            }
            if self.p != end && self.t() != k::COMMA {
                fail(self.p, "expected one of `,` or `}`");
            }
            if dflt && kind != Form::Unit {
                fail(at, "the `#[default]` attribute may only be used on unit enum variants");
            }
            self.o.variants.push(Variant {
                name,
                adt: id,
                disc: Told::new(0),
                fields: FieldId::default(),
                nfields: 0,
                tok,
                kind,
                state: Told::new(DiscIs::Unknown),
                dflt,
                open: r.has(Attribute::NonExhaustive),
            });
            self.p += 1;
            a.nvariants += 1;
        }
        self.p = end + 1;
        if derived && !given {
            fail(h.start, "`#[derive(Default)]` on enum with no `#[default]`");
        }
        if h.attributes.has_repr() {
            a.repr = attr::repr(g, h.first, &h.attributes, a);
        }
        let l = &self.o.variants[a.variants.row()..];
        if a.int_type().is_none() && l.iter().any(|v| v.kind != Form::Unit) && l.iter().any(|v| v.tok != 0) {
            fail(
                a.tok - 1,
                "`#[repr(inttype)]` must be specified for enums with explicit discriminants and non-unit variants",
            );
        }
    }
    /// Skips the fields of a struct or union, which is `a`.
    fn fields(&mut self, h: &Head, a: &mut Adt) {
        let g = self.g;
        if h.uni {
            if self.t().kind() != k::LC {
                fail(self.p, "expected `where`, or `{` after the name of a union");
            }
            // Only `Eq` may be derived. The top bit is no derive, see `attr::OPEN`.
            let odd = a.der & 0b0111_1101;
            if odd != 0 {
                let sym = g.syms.find(DERIVES[odd.trailing_zeros() as usize].0).unwrap();
                fail(attr::derive_at(g, h.start, sym), "this trait cannot be derived for unions");
            }
        }
        a.kind = match self.t().kind() {
            k::LC => Form::Named,
            k::LP => Form::Tuple,
            _ => Form::Unit,
        };
        if a.kind != Form::Unit {
            self.skip_group();
        }
        self.skip_where();
        if a.kind != Form::Named {
            self.want(k::SEMI, "`;`");
        }
        self.heads(h.start);
        if h.attributes.has_repr() {
            a.repr = attr::repr(g, h.first, &h.attributes, a);
        }
        if h.attributes.has(Attribute::Fundamental) {
            a.repr |= attr::LIKEREF;
        }
        if h.uni {
            if a.repr & attr::TRANSPARENT != 0 {
                g.needs(h.start, Feature::TransparentUnions);
            }
            a.repr |= attr::UNION;
            g.unions.store(true, Relaxed);
        }
    }
    /// An impl, with the cursor behind the keyword.
    fn impl_block(&mut self, h: &Head) {
        let g = self.g;
        let lt = self.lt();
        // `impl <T as Tr>::X {`: a type.
        let ty = self.t() == k::LT
            && g.tok(self.p + 1).kind() == k::IDENT
            && !matches!(g.tok(self.p + 2), k::GT | k::COMMA | k::COLON | k::EQ);
        let (gt, _) = if ty { (0, 0) } else { self.skip_generics() };
        let neg = self.t() == k::BANG
            && !matches!(g.tok(self.p + 1), x if x.kind() == k::LC || x == kw(s::FOR))
            && self.eat(k::BANG);
        if neg {
            g.gate(self.p - 1, "negative_impls");
        }
        let ty_tok = self.p;
        let for_tok = self.impl_for();
        self.heads(h.start);
        let wrong = match (for_tok != 0, neg) {
            (_, true) if h.part => "negative impls cannot be default impls",
            (false, false) if h.part => "inherent impls cannot be default",
            (false, true) => "inherent impls cannot be negative",
            (false, false) if h.uns => "inherent impls cannot be unsafe",
            _ => "",
        };
        if !wrong.is_empty() {
            fail(ty_tok, wrong);
        }
        let items = self.o.assoc.len() as u32;
        let f0 = self.o.fns.len();
        if !self.block(h.first, |c, e| c.impl_items(e, for_tok != 0, h.ctr)) {
            return;
        }
        if h.ctr {
            for f in &mut self.o.fns[f0..] {
                f.tr |= KONST;
            }
        }
        let n = self.o.assoc.len() as u32 - items;
        let id = TImplId::at(self.o.ntimpls);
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
            part: h.part,
            uns: h.uns,
            konst: h.ctr,
        });
    }
    /// Moves to the `{` of an impl. Where its `for` is, or 0.
    fn impl_for(&mut self) -> u32 {
        let g = self.g;
        let mut at = 0;
        while !self.at_body() {
            if self.t() == k::EOF {
                fail(self.p, "expected `{`");
            }
            if matches!(self.t().kind(), k::LC | k::LP | k::LB) {
                self.skip_group();
                continue;
            }
            // That of `for<'a>` is another one.
            if self.t() == kw(s::FOR)
                && at == 0
                && !(g.tok(self.p + 1) == k::LT && (g.tok(self.p + 2).kind() == k::LIFE || g.tok(self.p + 2) == k::GT))
            {
                at = self.p;
            }
            if self.t() == k::BANG {
                self.skip_call();
            } else {
                self.p += 1;
            }
        }
        at
    }
    /// A trait, with the cursor at its name.
    fn trait_block(&mut self, h: &Head) {
        let (g, at) = (self.g, h.at);
        let says = |a: Attribute| h.attributes.has(a) as u8;
        let name = self.ident();
        let lt = self.lt();
        let (gt, n) = self.skip_generics();
        let id = self.o.traits.len() as u32;
        let mut a = Trait {
            lang: h.attributes.lang(),
            name,
            module: self.m,
            gt,
            lt,
            tok: self.p,
            np: n + 1,
            f0: FnId::new(self.o.fns.len()),
            nf: 0,
            c0: ConstId::new(self.o.consts.len()),
            nc: 0,
            t0: ATyId::new(self.o.atys.len()),
            nt: 0,
            b0: BoundId::default(),
            ns: 0,
            na: 0,
            nb: 0,
            state: BoundsAre::Unread,
            sized: false,
            auto: h.auto || h.attributes.lang().is(La::FNPTR),
            uns: h.uns,
            konst: h.ctr,
            spec: says(Attribute::SpecializationMarker)
                | says(Attribute::SpecializationTrait) << 1
                | says(Attribute::Marker) << 2
                | says(Attribute::Coinductive) << 3,
        };
        if h.auto && h.ctr {
            fail(at, "auto traits cannot be const");
        }
        if h.auto && (n != 0 || lt != 0) {
            fail(at, "auto traits cannot have generic parameters");
        }
        if h.auto && self.t().kind() != k::LC {
            fail(self.p, "auto traits cannot have super traits or lifetime bounds");
        }
        if matches!(self.t(), k::EQ | k::GE | k::SHREQ) {
            g.needs(at, Feature::TraitAlias);
            if h.uns {
                fail(at, "trait aliases cannot be `unsafe`");
            }
            a.spec = 3;
            self.skip_to_semi();
            self.heads(h.start);
            self.o.traits.push(a);
            return self.define(name, mkdef(d::TRAIT, id), Def::NONE, h.vis, at);
        }
        while !self.at_body() {
            if self.t() == k::EOF {
                fail(self.p, "expected `{`");
            }
            if self.t().kind() == k::LC {
                self.skip_group();
                continue;
            }
            self.p += 1;
        }
        self.heads(h.start);
        self.o.lang = LangBits::NONE;
        if !self.block(h.first, |c, e| c.trait_items(e, TraitId::at(id))) {
            return;
        }
        // Some are known by an attribute of one of their fns.
        if a.lang.is_none() {
            a.lang = self.o.lang;
        }
        if h.ctr {
            for f in &mut self.o.fns[a.f0.row()..] {
                f.tr |= KONST;
            }
        }
        a.nf = self.o.fns.len() as u32 - a.f0.bits();
        a.nc = self.o.consts.len() as u32 - a.c0.bits();
        a.nt = self.o.atys.len() as u32 - a.t0.bits();
        if a.nf + a.nc + a.nt != 0 {
            self.no_items(h, &a);
        }
        self.o.traits.push(a);
        self.define(name, mkdef(d::TRAIT, id), Def::NONE, h.vis, at);
    }
    /// Trait `a` has items: rejects those that must not.
    fn no_items(&self, h: &Head, a: &Trait) {
        if h.auto {
            let f = self.o.fns.get(a.f0.row()).map(|f| f.sig - 1);
            let c = self.o.consts.get(a.c0.row()).map(|c| c.tok);
            let t = self.o.atys.get(a.t0.row()).map(|t| t.tok);
            let first = [f, c, t].into_iter().flatten().min().unwrap();
            fail(first, "auto traits cannot have associated items");
        }
        if a.is_mark() || a.may_overlap() {
            let q = (h.at..).find(|q| self.g.tok(*q).kind() == k::LC).unwrap() + 1;
            fail(attrs(self.g, q).0, "marker traits cannot have associated items");
        }
    }
    /// A static, with the cursor behind the keyword.
    fn static_item(&mut self, h: &Head) {
        let m = self.eat(kw(s::MUT));
        let at = self.p;
        let (n, c) = self.konst(1 + m as u8 | h.attributes.has(Attribute::ThreadLocal) as u8 * WEAK);
        self.symbol(&h.attributes, c, false);
        self.special(&h.attributes, c);
        self.define(n, Def::NONE, c, h.vis, at);
    }
    /// `type name = ..;`, with the cursor at the name.
    fn alias(&mut self, h: &Head) {
        let name = self.ident();
        let end = self.p;
        let lt = self.lt();
        let (gt, np) = self.skip_generics();
        self.want_eq(end);
        let id = self.o.aliases.len() as u32;
        self.o.aliases.push(Alias {
            module: self.m,
            tok: self.p,
            ty: Told::new(t::UNIT),
            state: Told::new(AliasIs::Unread),
            gt,
            lt,
            np,
            bad: Told::new(t::UNIT),
            dy: Told::new(false),
        });
        self.define(name, mkdef(d::ALIAS, id), Def::NONE, h.vis, h.at);
        let q = self.p;
        self.skip_to_semi();
        self.heads(h.start);
        if let Some(q) = (q..self.p).find(|q| self.g.tok(*q) == kw(s::WHERE)) {
            fail(q, "where clauses are not allowed after the type for type aliases");
        }
    }
    /// `extern crate name as other;`, with the cursor at `crate`.
    #[cold]
    fn extern_crate(&mut self, h: &Head) {
        self.p += 1;
        let (g, tk, own) = (self.g, self.p, self.t() == kw(s::SELF));
        let sym = if own {
            self.p += 1;
            s::CRATE
        } else {
            self.ident()
        };
        let name = match self.renamed() {
            Some(n) => n,
            None if own => fail(tk, "`extern crate self;` requires renaming"),
            None => sym,
        };
        self.want(k::SEMI, "`;`");
        if sym == s::ALLOC {
            g.allocs.store(true, Relaxed);
            if name == s::ALLOC {
                g.alloc.store(true, Relaxed);
            }
        }
        if sym == s::STD {
            g.std.store(true, Relaxed);
            g.mac.feats.add(Feature::ExternStd);
        }
        // What there is of the library needs no crate yet.
        if !own && matches!(g.name(sym), "core" | "std" | "alloc") && g.krate(g.root.peek(), sym).is_none() {
            if name != sym && name != s::UNDERSCORE {
                fail(tk, "unsupported: another name for a crate of the library");
            }
            return;
        }
        if h.attributes.uses_macros() {
            if if self.x.is_some() {
                self.m != g.root.peek()
            } else {
                self.m & UP == 0
            } {
                fail(h.start, "an `extern crate` loading macros into the current crate must be at the crate root");
            }
            let uses = MacroUses { krate: sym, only: attr::uses(g, &h.attributes) };
            if self.x.is_some() {
                self.uses.push(uses);
            } else {
                self.marks.push(Mark::Uses(uses));
            }
        }
        if !own {
            self.step(0, s::UNDERSCORE, tk);
        }
        let up = if own { 0 } else { self.o.steps.len() as u32 };
        self.o
            .imports
            .push(Import { module: self.m, up, sym, tok: tk, name, vis: h.vis, flags: TYPE_ONLY | XCRATE });
        self.o.xcrates += 1;
    }
    /// Notes the name for the linker of `f`, a fn or a static, if the attributes give one.
    #[inline]
    fn symbol(&mut self, attributes: &Attributes, f: Def, ext: bool) {
        if attributes.has_symbol() {
            self.symbol1(attributes, f, ext);
        }
    }
    #[cold]
    fn symbol1(&mut self, attributes: &Attributes, f: Def, ext: bool) {
        if dk(f) == d::FN && self.g.name(self.o.fns[di(f)].name) == "global_asm_" {
            return self.global_asm(di(f));
        }
        let (f, st) = (di(f) as u32, dk(f) == d::CONST);
        let (g, m, scope, until) = (self.g, self.m, self.sc.head, self.order);
        let x = &mut self.x;
        let n = attr::symbol(g, attributes, ext, &mut |q| {
            let (x, mut b) = (x.as_mut()?, vec![]);
            (x.module, x.scope, x.until) = (m, Some(scope), until);
            x.piece(q, true, &mut b);
            Some(g.new_text(format!("{:?}", String::from_utf8_lossy(&b)).as_bytes()))
        });
        let Some(n) = n else { return };
        if st {
            self.o.exports.push((f | crate::linknames::OWN, n));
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
        let end = q + g.tok(q).payload();
        q += 1;
        let mut text = vec![];
        while q < end && matches!(g.tok(q).kind(), k::STR | k::MACID | k::NTO) {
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
                g.name(g.tok(q - 2).payload()).to_string()
            } else {
                n += 1;
                (n - 1).to_string()
            };
            let sym = g.tok(q).kind() == k::IDENT && g.name(g.tok(q).payload()) == "sym";
            while q < end && g.tok(q) != k::COMMA {
                q += if matches!(g.tok(q).kind(), k::LP | k::LB | k::LC | k::NTO) {
                    g.tok(q).payload() + 1
                } else {
                    1
                };
            }
            if sym && g.tok(q - 1).kind() == k::IDENT {
                l.push((own, g.name(g.tok(q - 1).payload())));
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
    /// Notes if static `c` is the global allocator, or in a section that may matter.
    fn special(&mut self, attributes: &Attributes, c: Def) {
        let c = di(c) as u32 | crate::linknames::OWN;
        if attributes.has(Attribute::GlobalAllocator) {
            self.o.exports.push((c, crate::linknames::ALLOCATOR));
        }
        if let Some(name) = attributes.section() {
            self.o.exports.push((c, crate::linknames::early_rank(self.g, name)));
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
    /// `mod name;`, with the cursor behind the name.
    #[cold]
    fn file(&mut self, h: &Head, name: u32) {
        self.want(k::SEMI, "`;` or `{`");
        let (at, vis) = (h.at, h.vis);
        let kid = Kid { tok: at, name, path: h.attributes.path().unwrap_or(NONE) };
        let bare = h.attributes.has(Attribute::NoPrelude);
        let new = Module { name, parent: self.m, bare, tok: at, ..Default::default() };
        let used = h.attributes.uses_macros();
        if self.x.is_none() {
            let id = self.new_module(new);
            self.define(name, mkdef(d::MOD, id), Def::NONE, vis, at);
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
            return self.leave();
        }
        self.late_file(kid, new, vis, used);
    }
    /// The same if a macro made it: the file is read now. `used`: with `#[macro_use]`.
    #[cold]
    fn late_file(&mut self, kid: Kid, new: Module, vis: u32, used: bool) {
        let (g, at, name) = (self.g, kid.tok, kid.name);
        let (up, after) = (self.m, self.p);
        // The expansion is made again if a call in it must wait. Its file is not: answers of macros belong to places in
        // it.
        let place = if g.mac.procs.peek() {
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
        if r.cut_out() {
            return;
        }
        if r.has(Attribute::NoPrelude) {
            g.modules.at(id as usize).bare = true;
        }
        self.define(name, mkdef(d::MOD, id), Def::NONE, vis, at);
        self.sc.enter(used || r.uses_macros());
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
        if self.t().kind() != k::LC {
            fail(
                (self.p.saturating_sub(2)..self.p + 3)
                    .find(|q| self.g.tok(*q) == odd::SUFFIX)
                    .unwrap_or(self.p),
                "expected `{`",
            );
        }
        let end = self.p + self.t().payload();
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
                off = r.cut_out();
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
    /// Must the item with these attributes wait until macros can be called, as one gives its name for the linker?
    fn name_waits(&self, attributes: &Attributes) -> bool {
        self.x.is_none() && attributes.has_symbol() && attr::named_by_macro(self.g, attributes)
    }
    /// At `safe fn` or `safe static`?
    fn safety(&self) -> bool {
        self.t().kind() == k::IDENT
            && matches!(self.g.tok(self.p + 1), x if x == kw(s::FN) || x == kw(s::STATIC))
            && self.g.name(self.t().payload()) == "safe"
    }
    /// The linker gets the name of an item in an `extern` block.
    fn plain_name(&self, p: u32, n: u32) {
        if !self.g.name(n).is_ascii() {
            fail(p, "items in `extern` blocks cannot use non-ascii identifiers");
        }
    }
    /// `un`: of an `unsafe extern` block, whose items may say `safe` or `unsafe`.
    fn extern_items(&mut self, end: u32, un: bool, of: Extern) -> bool {
        while self.p < end {
            let first = self.p;
            let attributes = self.attrs();
            if attributes.cut_out() {
                self.p = self.cut_out(self.p, Around::Extern);
                continue;
            }
            if self.name_waits(&attributes) {
                return false;
            }
            if attributes.foreign() {
                if !self.foreign_in(first, &mut |c, e| c.extern_items(e, un, of)) {
                    return false;
                }
                continue;
            }
            if (self.t().kind() != k::KW || self.g.tok(self.p + 1) == k::PATH)
                && !self.safety()
                && at_mac(self.g, self.p)
            {
                if !self.mac_in(&attributes, &mut |c, e| c.extern_items(e, un, of)) {
                    return false;
                }
                continue;
            }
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
                let (n, c) =
                    self.konst(5 + m as u8 | (safe as u8) << 3 | attributes.has(Attribute::ExternWeak) as u8 * WEAK);
                self.plain_name(at, n);
                self.symbol(&attributes, c, true);
                self.define(n, Def::NONE, c, vis, at);
                continue;
            }
            if self.t() == kw(s::TYPE) {
                self.extern_type(vis);
                continue;
            }
            if self.t() == kw(s::CONST)
                && matches!(self.g.tok(self.p + 1), t if t.kind() == k::IDENT || t == kw(s::UNDERSCORE))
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
            self.o.fns[di(f)].abi = of.abi;
            self.o.fns[di(f)].tr |= if safe { 0 } else { UNSAFE }
                | of.tr
                | if attributes.has(Attribute::TrackCaller) {
                    TRACKED
                } else {
                    0
                };
            self.symbol(&attributes, f, true);
            if let Some(m) = self.from {
                self.import_from(m, f, n);
            }
            self.define(n, Def::NONE, f, vis, at);
        }
        true
    }
    /// `type T;`: a struct without fields, but nothing that needs its size may use it.
    #[cold]
    fn extern_type(&mut self, vis: u32) {
        let g = self.g;
        g.needs(self.p, Feature::ExternTypes);
        self.p += 1;
        let at = self.p;
        let name = self.ident();
        self.plain_name(at, name);
        match self.t().kind() {
            k::LT => fail(self.p, "`type`s inside `extern` blocks cannot have generic parameters"),
            k::COLON => fail(self.p, "bounds on `type`s in `extern` blocks have no effect"),
            k::EQ => fail(self.p, "incorrect `type` inside `extern` block"),
            _ if self.t() == kw(s::WHERE) => fail(self.p, "`type`s inside `extern` blocks cannot have `where` clauses"),
            _ => {}
        }
        let id = AdtId::new(self.o.adts.len());
        self.define(name, mkdef(d::TYPE, id.bits()), Def::NONE, vis, at);
        let a = Adt { repr: attr::FOREIGN, ..self.bare_adt(name, vis) };
        self.o.adts.push(a);
        self.want(k::SEMI, "`;`");
    }
    /// `tr`: of a trait; `ctr`: of a `const impl`.
    fn impl_items(&mut self, end: u32, tr: bool, ctr: bool) -> bool {
        while self.p < end {
            let first = self.p;
            let attributes = self.attrs();
            let start = self.p;
            if attributes.cut_out() {
                self.p = self.cut_out(self.p, Around::Impl);
                continue;
            }
            if !attributes.derives().is_empty() {
                fail(self.p, NODERIVE);
            }
            if self.name_waits(&attributes) {
                return false;
            }
            if attributes.foreign() {
                if !self.foreign_in(first, &mut |c, e| c.impl_items(e, tr, ctr)) {
                    return false;
                }
                continue;
            }
            if tr && self.t() == kw(s::PUB) {
                definitions::no_visibility(self.g, self.p, definitions::OF_TRAIT);
            }
            let vis = self.vis();
            let dflt = self.t().kind() == k::IDENT && crate::cfg::default_item(self.g, self.p);
            // In an impl without a trait it says nothing.
            if dflt {
                self.p += 1;
            }
            let konst = self.g.const_fn(self.p);
            if konst {
                if tr {
                    fail(self.p, NOCONST[1]);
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
                self.want_eq(q);
                self.skip_to_semi();
                self.heads(q);
                (n, mkdef(d::ATYPE, self.g.type_at.extend(&[q])))
            } else if self.eat(kw(s::CONST)) {
                self.assoc_const()
            } else if !matches!(self.t(), x if x == kw(s::UNSAFE) || x == kw(s::EXTERN)) && at_mac(self.g, self.p) {
                if self.g.tok(start) == kw(s::PUB) {
                    fail(start, "can't qualify macro invocation with `pub`");
                }
                if !self.mac_in(&attributes, &mut |c, e| c.impl_items(e, tr, ctr)) {
                    return false;
                }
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
            if dk(x.1) == d::FN {
                self.o.fns[di(x.1)].tr |= fn_bits(&attributes);
            }
            if dflt {
                self.g.needs(
                    start,
                    if dk(x.1) == d::FN {
                        Feature::MinSpecialization
                    } else {
                        Feature::Specialization
                    },
                );
                self.g.dflts.lock().unwrap().push(match dk(x.1) {
                    d::FN => self.o.fns[di(x.1)].sig,
                    d::CONST => self.o.consts[di(x.1)].tok,
                    _ => self.g.type_at[di(x.1)],
                });
            }
            if dk(x.1) == d::FN {
                self.symbol(&attributes, x.1, false);
            }
            self.o.assoc.push((x.0, x.1, vis));
        }
        true
    }
    /// The items of trait `id`.
    fn trait_items(&mut self, end: u32, id: TraitId) -> bool {
        while self.p < end {
            let first = self.p;
            let attributes = self.attrs();
            if attributes.cut_out() {
                self.p = self.cut_out(self.p, Around::Trait);
                continue;
            }
            let lang = attributes.lang();
            if lang.is_some() && !attributes.has(Attribute::Looked) {
                self.o.lang = lang;
            }
            if !attributes.derives().is_empty() {
                fail(self.p, NODERIVE);
            }
            if attributes.foreign() {
                if !self.foreign_in(first, &mut |c, e| c.trait_items(e, id)) {
                    return false;
                }
                continue;
            }
            let (nm, x);
            if self.t() == kw(s::FINAL)
                && matches!(self.g.tok(self.p + 1), x if x == kw(s::FN) || x == kw(s::UNSAFE) || x == kw(s::EXTERN))
            {
                self.g.needs(self.p, Feature::FinalAssociatedFunctions);
                self.p += 1;
                let mut q = self.p;
                while !matches!(self.g.tok(q).kind(), k::LC | k::SEMI | k::EOF) {
                    q += 1;
                }
                if self.g.tok(q).kind() != k::LC {
                    fail(self.p, "`final` is only allowed on associated functions with a body");
                }
            }
            if self.g.const_fn(self.p) {
                fail(self.p, NOCONST[0]);
            }
            if self.t() == kw(s::ASYNC) && self.g.item_at(self.p) {
                self.p += 1;
            }
            self.gen_();
            if self.eat(kw(s::TYPE)) {
                nm = self.ident();
                let end = self.p;
                let (gt, np) = self.skip_generics();
                x = mkdef(d::ATYPE, self.o.atys.len() as u32);
                self.o.atys.push(AType { name: nm, gt, np, ..bare_aty(id, self.p) });
                let glued = matches!(self.t(), k::GE | k::SHREQ) && self.g.ends_in_eq(end, self.p);
                if !glued && !matches!(self.t(), k::COLON | k::SEMI | k::EQ) && self.t() != kw(s::WHERE) {
                    fail(self.p, "expected `:` or `;`");
                }
                self.skip_to_semi();
            } else if self.eat(kw(s::CONST)) {
                (nm, x) = self.assoc_const();
                self.o.consts[di(x)].tr = id.bits() + 1;
            } else if !matches!(self.t(), x if x == kw(s::UNSAFE) || x == kw(s::EXTERN)) && at_mac(self.g, self.p) {
                if !self.mac_in(&attributes, &mut |c, e| c.trait_items(e, id)) {
                    return false;
                }
                continue;
            } else {
                (nm, x) = self.qualified(2);
                self.o.fns[di(x)].tr |= id.bits() + 1 | fn_bits(&attributes);
                let q = self.o.fns[di(x)].sig;
                if self.o.fns[di(x)].tr & ASYNC != 0 {
                    self.o.atys.push(bare_aty(id, q));
                }
                let q = q + self.g.tok(q).payload() + 1;
                if self.g.tok(q) == k::ARROW {
                    self.rets(q, id);
                }
            }
            self.o.titems.push(TItem { def: x, tr: id, name: nm, n: 0 });
        }
        true
    }
    /// Each `impl` in the result at `q` of a fn of trait `id` stands for an associated type without a name
    /// (`Fx::opaque_ret`), and so does the future of an `async fn`, by the place of its parameters.
    fn rets(&mut self, mut q: u32, id: TraitId) {
        loop {
            let t = self.g.tok(q);
            if matches!(t.kind(), k::LC | k::SEMI | k::EOF) || t == kw(s::WHERE) {
                return;
            }
            if t.kind() == k::MACID {
                q = past_call(self.g, q);
                continue;
            }
            if t == kw(s::IMPL) {
                self.o.atys.push(bare_aty(id, q));
            }
            q += 1;
        }
    }
    /// Rejects attributes at the end of a block of items.
    fn no_item(&self) {
        if self.t().kind() == k::RC && self.g.tok(self.p - 1) == k::RB {
            fail(self.p - 1, "expected item after attributes");
        }
    }
    /// `unsafe extern "C" fn ..`, see `func`.
    fn qualified(&mut self, kind: u32) -> (u32, Def) {
        if kind == 2 && self.t() == kw(s::PUB) {
            definitions::no_visibility(self.g, self.p, definitions::OF_TRAIT);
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
    /// A constant of a trait or an impl.
    fn assoc_const(&mut self) -> (u32, Def) {
        if self.t() == kw(s::UNDERSCORE) {
            fail(self.p, "`const` items in this context need a name");
        }
        self.konst(0)
    }
    /// A constant or static, with the cursor behind the keyword. `kind`: that of `Konst`, and 4 in an `extern` block, 8
    /// if it is safe there, `WEAK`, which else is one with `#[thread_local]`.
    fn konst(&mut self, kind: u8) -> (u32, Def) {
        if self.t().kind() == k::LC {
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
            && (at..self.p).any(|q| {
                self.g.tok(q).kind() == k::IDENT && self.g.name(self.g.tok(q).payload()) == "rustc_panics_when_zero"
            })
        {
            inl |= crate::inline::LOOK;
        }
        if kind == 1 && np != 0 {
            fail(at, "foreign items may not have type parameters");
        }
        if self.t().kind() != k::LP {
            fail(self.p, "expected `(`");
        }
        let sig = self.p;
        self.skip_group();
        let body = if kind == 1 {
            loop {
                match self.t().kind() {
                    k::SEMI => break,
                    k::LC if self.at_body() => fail(at, "incorrect function inside `extern` block"),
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
                match self.t().kind() {
                    k::LC if self.at_body() => break,
                    k::LC | k::LB | k::LP => self.skip_group(),
                    k::BANG => self.skip_call(),
                    k::SEMI if kind >= 2 => break,
                    k::SEMI | k::EOF | k::RC => self.no_body(sig),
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
            abi: 0,
        });
        (name, mkdef(d::FN, self.o.fns.len() as u32 - 1))
    }
    /// The fn that was read last is not there: `fn f() { #![cfg(off)] .. }`.
    #[cold]
    fn uncollect(&mut self) {
        self.cut = false;
        self.o.fns.pop();
    }
    /// `as name`, if it is there.
    fn renamed(&mut self) -> Option<u32> {
        if !self.eat(kw(s::AS)) {
            return None;
        }
        Some(if self.eat(kw(s::UNDERSCORE)) {
            s::UNDERSCORE
        } else {
            self.ident()
        })
    }
    /// One more step, `sym`, of a path in a `use`, after step `up`: its number.
    #[inline]
    fn step(&mut self, up: u32, sym: u32, tok: u32) -> u32 {
        self.o.steps.push(Step { up, sym, tok });
        self.o.steps.len() as u32
    }
    /// What follows in a `use` after the path that ends with step `up`.
    fn use_tree(&mut self, mut up: u32, vis: u32) {
        let from = self.p;
        loop {
            let tk = self.p;
            let t = self.t();
            match t.kind() {
                // `::`: a step of its own, see `imports::first`.
                k::PATH if up == 0 => {
                    self.p += 1;
                    let root = self.g.e15.0 && self.t() == k::STAR;
                    up = self.step(up, if root { s::CRATE } else { s::UNDERSCORE }, tk);
                    if self.t() == k::STAR && !root {
                        fail(tk, "cannot glob-import all possible crates");
                    }
                    if self.t().kind() != k::LC {
                        continue;
                    }
                }
                k::STAR => {
                    self.p += 1;
                    if up == 0 {
                        if !self.g.e15.0 {
                            fail(tk, "bare glob");
                        }
                        up = self.step(up, s::CRATE, tk);
                    }
                    return self.import(up, 0, vis, GLOB);
                }
                k::LC => {
                    let end = self.p + t.payload();
                    self.p += 1;
                    // `a::{}`: there must be an `a`.
                    if self.p == end && up != 0 && self.g.tok(self.o.steps[up as usize - 1].tok).kind() == k::IDENT {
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
                    let sym = t.payload();
                    let only = sym == s::SELF && up != 0;
                    let more = self.t() == k::PATH;
                    if !only {
                        up = self.step(up, sym, tk);
                    }
                    if more {
                        self.p += 1;
                        continue;
                    }
                    let name = self.renamed().unwrap_or_else(|| {
                        let l = self.o.steps[up as usize - 1];
                        if self.g.tok(l.tok).kind() == k::KW {
                            fail(tk, "imports need to be explicitly named");
                        }
                        l.sym
                    });
                    return self.import(up, name, vis, if only || name == s::UNDERSCORE { TYPE_ONLY } else { 0 });
                }
                // Where a tree begins, also one in the braces of another, but not behind a `::`.
                k::NTO if tk == from => {
                    up = self.use_fragment(up);
                    if self.eat(k::PATH) {
                        continue;
                    }
                    let name = self.renamed().unwrap_or_else(|| self.o.steps[up as usize - 1].sym);
                    return self.import(up, name, vis, if name == s::UNDERSCORE { TYPE_ONLY } else { 0 });
                }
                k::PATH => fail(tk, "the crate root in paths can only be used in start position"),
                _ => fail(tk, "expected path"),
            }
        }
    }
    /// A `$p:path` in a `use`, behind the step `up`: its last step.
    #[cold]
    fn use_fragment(&mut self, mut up: u32) -> u32 {
        let end = self.p + self.t().payload();
        self.p += 1;
        if self.t() == k::PATH && up == 0 {
            up = self.step(up, s::UNDERSCORE, self.p);
            self.p += 1;
        }
        loop {
            let t = self.t();
            if self.p >= end || !matches!(t.kind(), k::IDENT | k::KW) {
                fail(self.p, "expected identifier");
            }
            up = self.step(up, t.payload(), self.p);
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
        up
    }
    fn import(&mut self, up: u32, name: u32, vis: u32, flags: u8) {
        let l = self.o.steps[up as usize - 1];
        self.o
            .imports
            .push(Import { module: self.m, up: l.up, sym: l.sym, tok: l.tok, name, vis, flags });
    }
    /// `macro name(..) { .. }` or `macro name { (..) => { .. } .. }`, with the cursor behind the keyword: an item like
    /// others, found by path and not by where it is.
    #[cold]
    fn decl(&mut self, h: &Head) {
        let (g, p) = (self.g, h.at - 1);
        let Definition { name, open, after } = decl(g, p);
        g.needs(p, Feature::DeclMacro);
        g.syms.macs.store(true, Relaxed);
        let m = if h.attributes.builtin_macro() {
            Macro::builtin(name, 0)
        } else {
            define(g, name, open, GLOBAL, self.x.as_ref().map_or(0, |x| x.depth))
        };
        // Until its module is known: is it to have the hygiene of a `macro`?
        if m.native == Native::No && !h.attributes.has(Attribute::SemiOpaque) {
            m.at.store(HYGIENIC, Relaxed);
        }
        self.o.macros.push((Box::leak(Box::new(m)), self.m, h.vis, p + 1));
        self.p = after;
    }
}
