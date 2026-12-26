//! From tokens to tables: finds all items, gives them numbers and enters their names. Design: docs/design/collect.md.
//!
//! 1. `walk`: whoever lexed a chunk lists the items in it, with numbers that count from its start. In parallel.
//! 2. `collect` puts the chunks in a row, which settles modules and, in `scopes`, the textual scopes of macros. Short
//!    and serial.
//! 3. `expand`: calls of macros between items, each a small walk of its own. In parallel.
//! 4. `enter`: copies the lists into the tables of `G`, now that all numbers are known, and enters names. In parallel.
//! 5. `imports::resolve`. What waited for a macro that is imported goes through 3 and 4 afterwards.
use crate::mac::syntax::Around;
use crate::{attr, glob::*, imports, lex::*, mac::*, par, util::all_used};
use std::sync::atomic::Ordering::*;

/// A module as the walk of a chunk knows it: a number that counts from the start of the chunk, or, by the top two bits:
/// `UP | n`, `n` levels out from where the chunk starts; and for visibilities `AT | m`, module `m`, or `IN | p`, what
/// the path at token `p` names.
const UP: u32 = 1 << 30;
const AT: u32 = 2 << 30;
const IN: u32 = 3 << 30;

/// A name that an item defines in module `m`. `tok`: where it is written.
#[derive(Clone, Copy)]
struct Name {
    m: u32,
    sym: u32,
    ty: Def,
    val: Def,
    vis: u32,
    tok: u32,
}
/// What the walk knows of a fn and of a const: a third of `Func` and `Konst`, as writing to fresh memory is most of the
/// work here.
#[derive(Clone, Copy)]
struct Fun {
    name: u32,
    module: u32,
    sig: u32,
    body: u32,
    gt: u32,
    tr: u32,
    inl: u8,
}
const NOCONST: &str = "functions in traits and their impls cannot be declared const";
/// In `Fun::tr`: an `extern "C" fn`, not in an `extern` block; there are items in the body; a `const fn`; an intrinsic;
/// an `unsafe fn`.
const CDEF: u32 = 1 << 31;
const INNER: u32 = 1 << 30;
const KONST: u32 = 1 << 29;
const INTRF: u32 = 1 << 28;
const UNSAFE: u32 = 1 << 27;
const ASYNC: u32 = 1 << 25;
/// In a block that is `extern "Rust"`.
const RUST: u32 = 1 << 26;
const TRACKED: u32 = 1 << 24;
/// `#[target_feature]`.
const FEATF: u32 = 1 << 23;
/// `Func::win`.
const WIN: u32 = 1 << 22;
/// In `Func::inl`, next to those of inline.rs: a fn of a library that may need a feature, see `mark`.
pub const NEWFN: u8 = 16;
const _: () = assert!(attr::apart(&[CDEF, INNER, KONST, INTRF, UNSAFE, RUST, ASYNC, TRACKED, FEATF, WIN]));
#[derive(Clone, Copy)]
struct Con {
    name: u32,
    module: u32,
    tok: u32,
    tr: u32,
    kind: u8,
}
/// The items in a stretch of tokens, in the order of the source. All numbers in it count from its start, those of
/// modules from that of the chunk. `titems`: `next` is the name. `inh`: number of items in inherent impls. `hc`: see
/// `G::hc`.
#[derive(Default)]
struct Piece {
    /// What the trait that is being read is to the compiler, by one of its fns.
    lang: u8,
    names: Vec<Name>,
    fns: Vec<Fun>,
    consts: Vec<Con>,
    adts: Vec<Adt>,
    variants: Vec<Variant>,
    aliases: Vec<Alias>,
    traits: Vec<Trait>,
    atys: Vec<AType>,
    titems: Vec<TItem>,
    impls: Vec<Impl>,
    assoc: Vec<(u32, Def, u32)>,
    exports: Vec<(u32, u32)>,
    imports: Vec<Import>,
    steps: Vec<Step>,
    xcrates: usize,
    inh: u32,
    ntimpls: u32,
    hc: bool,
    /// Those that are `macro`: the definition, module, visibility, where the name is.
    macros: Vec<(&'static Macro, u32, u32, u32)>,
    /// The macro call that comes next.
    hole: Option<Hole>,
    /// Those that a `cfg` cuts out: see `Shared::cut`.
    cuts: Vec<(u32, Around)>,
}
impl Piece {
    /// With room for `n` fns: growing the lists step by step costs more than all else that a small macro does.
    fn new(n: usize) -> Self {
        Piece { names: Vec::with_capacity(n), fns: Vec::with_capacity(n), ..Default::default() }
    }
}
/// The name of what waits at `p`, attributes first, if it is an item that a path can name.
fn waiting_name(g: &G, p: u32) -> Option<u32> {
    let mut q = p;
    while g.tok(q) == k::HASH {
        q += 2 + (g.tok(q + 1) >> 6);
    }
    if g.tok(q) == kw(s::PUB) {
        q += 1;
        if g.tok(q) & 63 == k::LP {
            q += (g.tok(q) >> 6) + 1;
        }
    }
    let names = [s::STRUCT, s::ENUM, s::TRAIT, s::TYPE, s::FN, s::CONST, s::STATIC, s::MOD];
    let named = names.iter().any(|n| g.tok(q) == kw(*n)) && g.tok(q + 1) & 63 == k::IDENT;
    named.then(|| g.tok(q + 1) >> 6)
}
/// A macro call between items, or an impl or trait with one inside, at token `p` in module `m`; where macros are looked
/// up from there (see `Scope`), in how many expansions it is, and is there a `macro_rules` in its arguments?
#[derive(Clone, Copy)]
struct Hole {
    p: u32,
    m: u32,
    scope: u32,
    depth: u32,
    order: u32,
    rules: bool,
    // is `scope` an entry for itself? See `Scope::wait`
    own: bool,
}
impl Hole {
    /// What was in scope before it.
    fn before(&self, g: &G) -> u32 {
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
enum Mark {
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
    mods: Vec<Module>,
    end: u32,
    marks: Vec<Mark>,
    pieces: Vec<Piece>,
    pub kid: Option<Kid>,
    /// `#[path]` of modules that are not files: (module, symbol).
    pub paths: Vec<(u32, u32)>,
    /// It is the start of a file that `#![cfg]` takes away.
    pub off: bool,
    /// It is the start of a file with `BARE`.
    bare: bool,
    /// It is the start of this one.
    pub file: Option<&'static crate::load::File>,
    /// The walk that found it: where that began, and how many it had found before. What the first one was called with.
    from: (u32, u32),
    args: Option<(u32, u8)>,
    /// Calls of macros in bodies with what may be items in the arguments. Has `unname` been called?
    calls: Vec<u32>,
    unnamed: bool,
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
/// What became of a hole. `leaks`: it changes what macros the code after it sees.
struct Filled {
    pieces: Vec<Piece>,
    log: Vec<(u32, u32)>,
    // the scope behind it
    head: u32,
    exports: Vec<(u32, u32, u32)>,
    // see `Mark::Uses`
    uses: Vec<(u32, u32, u32)>,
    // see `Shared::made`
    made: Vec<(u32, u32, u32)>,
    leaks: bool,
}

/// What is still to be read of an expansion: where it ends, and its `uses_behind`, once a call of a macro has asked for
/// them. It is asked for each call, so it is kept.
#[derive(Default)]
struct Rest {
    end: u32,
    uses: Option<Vec<(u32, u32)>>,
}
/// The names in each `use` at `q..end`, sorted, and the last place of each.
fn uses_behind(g: &G, q: u32, end: u32) -> Vec<(u32, u32)> {
    let (mut on, mut l) = (false, vec![]);
    for q in q..end {
        let t = g.tok(q);
        if t == kw(s::USE) {
            on = true;
        } else if t == k::SEMI {
            on = false;
        }
        if on && t & 63 == k::IDENT {
            l.push((t >> 6, q));
        }
    }
    l.sort_unstable_by_key(|u| (u.0, !u.1));
    l.dedup_by_key(|u| u.0);
    l
}

/// Walks item tokens, skipping bodies via bracket partners. Without `x` this is the walk of a chunk: macros stay holes,
/// and nothing outside of it is written.
pub struct Collect<'g> {
    g: &'g G,
    // the fn just read has `#![cfg(..)]` in its body that cuts it out
    cut: bool,
    // levels out of the start of the chunk up to which there are blocks
    blocks: u32,
    pub p: u32,
    m: u32,
    o: Piece,
    done: Vec<Piece>,
    mods: Vec<Module>,
    marks: Vec<Mark>,
    pub x: Option<Box<X<'g>>>,
    sc: Scope,
    // see `fill`
    unsure: bool,
    // of the expansion being read
    rest: Rest,
    // the call that waited before, and its place in the scope
    again: (u32, u32),
    exports: Vec<(u32, u32, u32)>,
    uses: Vec<(u32, u32, u32)>,
    order: u32,
    ended: Vec<Chunk>,
    paths: Vec<(u32, u32)>,
    // bodies of the item being read: from .. to, fn + 1 or 0
    bodies: Vec<(u32, u32, u32)>,
    // see `Chunk::calls`
    calls: Vec<u32>,
    // calls in bodies that make items: what has them becomes a hole
    force: Vec<u32>,
    made: Vec<(u32, u32, u32)>,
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
const WEAK: u8 = 16;
fn walk1(g: &G, p: u32, end: u32, start: u8, force: Vec<u32>) -> Vec<Chunk> {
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
fn outer(g: &G, mods: &[Module], m: u32) -> u32 {
    if m & UP != 0 {
        m + 1
    } else if mods.is_empty() {
        g.modules[m as usize].parent
    } else {
        mods[m as usize].parent
    }
}

pub use attr::{BARE, OFF, PROC};
use attr::{DERIVED, HINT, NEVER};
/// The file that `q` is in, as far as it is read: other files are not known yet.
fn around(g: &G, q: u32) -> (u32, u32) {
    let ends = |i: &u32| *i == 0 || g.tok(*i) & 63 == k::EOF;
    ((0..q).rev().find(ends).unwrap(), (q..).find(ends).unwrap())
}
/// The bit of the trait of the library that a `use` in this file gives the name in the `derive` at `q`.
#[cold]
fn renamed_derive(g: &G, q: u32) -> Option<u32> {
    let (from, to) = around(g, q);
    let i = (from + 3..to).find(|&i| {
        g.tok(i) == g.tok(q)
            && g.tok(i - 1) == kw(s::AS)
            && g.tok(i - 2) & 63 == k::IDENT
            && (g.tok(i - 3) & 63 == k::LC || matches!(g.tok(i - 3), k::PATH | k::COMMA) || g.tok(i - 3) == kw(s::USE))
    })?;
    derive_bit(g, g.tok(i - 2) >> 6)
}
/// Says what is wrong with the entry of a `derive` at `q`.
#[cold]
fn no_derive(g: &G, q: u32) -> ! {
    let t = g.tok(q);
    if t & 63 == k::STR {
        fail(q, "expected path to a trait, found literal");
    }
    if t & 63 == k::LP {
        fail(q, "traits in `#[derive(...)]` don't accept arguments");
    }
    if t == k::EQ {
        fail(q, "traits in `#[derive(...)]` don't accept values");
    }
    if t & 63 == k::KW {
        fail(q, format!("expected identifier, found keyword `{}`", g.name(t >> 6)));
    }
    if t & 63 != k::IDENT {
        fail(q, "expected identifier");
    }
    let name = g.name(t >> 6);
    let (from, to) = around(g, q);
    let written = |after: u32| (from + 1..to).any(|i| i != q && g.tok(i) == t && g.tok(i - 1) == after);
    if let Some(f) = [
        ("From", "derive_from"),
        ("CoercePointee", "derive_coerce_pointee"),
        ("Reborrow", "reborrow"),
        ("CoerceShared", "reborrow"),
    ]
    .iter()
    .find(|x| x.0 == name)
    {
        if !g.feature(f.1) && (g.tok(q - 1) == k::PATH || written(k::PATH)) {
            fail(q, format!("use of unstable library feature `{}`", f.1));
        }
        fail(q, "unsupported derive");
    }
    if g.tok(q - 1) == k::PATH
        && matches!(g.name(g.tok(q - 2) >> 6), "core" | "std")
        && g.tok(q - 3) != k::PATH
        && !DERIVES.iter().any(|x| x.0 == name)
        && !matches!(name, "Clone" | "Copy")
    {
        fail(q, format!("cannot find derive macro `{name}` in `{}`", g.name(g.tok(q - 2) >> 6)));
    }
    // Another name for one that we have, perhaps, or one of another crate.
    if DERIVES.iter().any(|x| x.0 == name)
        || matches!(name, "Clone" | "Copy" | "ConstParamTy")
        || name == "UnsizedConstParamTy"
        || written(kw(s::AS))
        || g.crates.iter().any(|c| !g.in_lib(c.root)) && (written(k::PATH) || written(k::LC) || written(k::COMMA))
    {
        fail(q, "unsupported derive");
    }
    fail(q, format!("cannot find derive macro `{name}` in this scope"))
}
/// Of a trait of the library that can be derived: its bit.
pub fn derive_bit(g: &G, sym: u32) -> Option<u32> {
    match sym {
        s::CLONE => Some(CLONE),
        s::COPY => Some(COPY),
        _ => DERIVES.iter().position(|x| x.0 == g.name(sym)).map(|i| 8 + i as u32),
    }
}
const NODERIVE: &str = "`derive` may only be applied to `struct`s, `enum`s and `union`s";
/// Skips attributes at `p`; returns the position after them, the traits derived, as in `Adt::derive`, and `USED`,
/// `EXPORTED` or `OFF`.
pub fn attrs(g: &G, p: u32) -> (u32, u32) {
    let (q, r) = item_attrs(g, p);
    if r & PROC != 0 {
        unknown(g, p, 0);
    }
    (q, r & !(HINT | NEVER))
}
/// The same before an item, where there may be `PROC`.
pub fn item_attrs(g: &G, p: u32) -> (u32, u32) {
    if g.tok(p + 1) == k::BANG {
        misplaced(p);
    }
    attrs1(g, p, 1, 0)
}
/// The same before a statement.
pub fn stmt_attrs(g: &G, p: u32) -> (u32, u32) {
    let r = item_attrs(g, p);
    if r.1 & PROC != 0 && !g.item_at(r.0) {
        unknown(g, p, 0);
    }
    r
}
/// The same before a variant, where there may be `#[default]`.
pub fn variant_attrs(g: &G, p: u32) -> (u32, u32) {
    if g.tok(p + 1) == k::BANG {
        misplaced(p);
    }
    let r = attrs1(g, p, 1, attr::HELPER);
    if r.1 & PROC != 0 {
        unknown(g, p, attr::HELPER);
    }
    r
}
/// The same for those like `#![..]`, where a file or a block starts.
pub fn inner(g: &G, p: u32) -> (u32, u32) {
    let r = attrs1(g, p, 2, 0);
    if r.1 & PROC != 0 {
        unknown(g, p, 0);
    }
    r
}
/// Is there a `{` at `q` with `#![cfg(..)]` behind it that cuts out the fn or module? Not if a macro is given it, for
/// which `#![..]` may mean anything.
#[inline]
pub fn hollow(g: &G, q: u32) -> bool {
    g.tok(q) & 63 == k::LC
        && g.tok(q + 1) == k::HASH
        && g.tok(q + 2) == k::BANG
        && g.tok(q - 1) != k::BANG
        && hollow1(g, q + 1)
}
#[cold]
fn hollow1(g: &G, mut q: u32) -> bool {
    let mut r = false;
    while g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG && g.tok(q + 2) & 63 == k::LB {
        cuts(g, q + 3, &mut r);
        q += (g.tok(q + 2) >> 6) + 3;
    }
    r
}
/// Sets `r` if the attribute at `a` is a `cfg` that does not hold, or a `cfg_attr` that gives one.
fn cuts(g: &G, a: u32, r: &mut bool) {
    if *r {
        return;
    }
    if g.tok(a) == tok(k::IDENT, s::CFG_ATTR) {
        if g.tok(a + 1) & 63 == k::LP && plain(g, a + 2, first_in(g, a + 1)) {
            each_cfg_attr(g, a, |a, _| cuts(g, a, r));
        }
    } else if g.tok(a) == tok(k::IDENT, s::CFG)
        && g.tok(a + 1) & 63 == k::LP
        && plain(g, a + 1, a + 1 + (g.tok(a + 1) >> 6))
    {
        *r |= !g.cfg_ahead(&mut (a + 2));
    }
}
// Not in a macro's rule or in the arguments of `quote!`.
fn plain(g: &G, a: u32, e: u32) -> bool {
    (a..e).all(|q| {
        matches!(g.tok(q) & 63, k::IDENT | k::KW | k::LP | k::RP | k::EQ | k::COMMA | k::STR | k::NTO | k::NTC)
    })
}
// Where the first of what is in the parentheses at `a` ends.
fn first_in(g: &G, a: u32) -> u32 {
    let (mut q, e) = (a + 1, a + (g.tok(a) >> 6));
    while q < e && g.tok(q) != k::COMMA {
        q += if opens(g.tok(q)) { g.tok(q) >> 6 } else { 0 } + 1;
    }
    q
}
/// If the attributes at `q` cut out what is behind them: where that begins.
pub fn cut_from(g: &G, mut q: u32) -> Option<u32> {
    let mut r = false;
    while g.tok(q) == k::HASH && g.tok(q + 1) & 63 == k::LB {
        cuts(g, q + 2, &mut r);
        q += (g.tok(q + 1) >> 6) + 2;
    }
    r.then_some(q)
}
/// If the attributes at `q` in a body cut out what is behind them, a statement, an arm, a field or an element: where
/// that ends.
#[cold]
pub fn cut_out(g: &G, first: u32, end: u32) -> Option<u32> {
    let q = cut_from(g, first)?;
    // A statement that ends with its block.
    let t = g.tok(q);
    if (t & 63 == k::LC
        || t & 63 == k::KW && matches!(t >> 6, s::IF | s::MATCH | s::WHILE | s::FOR | s::LOOP | s::UNSAFE))
        && matches!(g.tok(first - 1) & 63, k::LC | k::RC | k::SEMI)
    {
        let e = g.stmt_end(q);
        if g.tok(e) == k::SEMI {
            return Some(e + 1);
        }
        if g.tok(e) & 63 == k::RC || g.tok(e - 1) & 63 == k::RC && g.tok(e) != k::COMMA {
            return Some(e);
        }
    }
    if matches!(g.tok(first - 1) & 63, k::LC | k::RC | k::SEMI) && g.item_at(q) {
        return guard(|| g.skip_stmt(q, end)).ok();
    }
    // Up to the first comma that is not one between arguments of a type, or the `>` of generic parameters. A `<` may
    // also compare, but what is behind a comma then starts like a field. Not beyond the block around it, and nothing
    // behind that end is read: a block may have thousands of these.
    let (mut a, mut d) = (q, 0);
    while a < end && !closes(g.tok(a)) {
        let n = g.tok(a + 1);
        match g.tok(a) & 63 {
            k::COMMA
                if d <= 0
                    || a + 1 == end
                    || closes(n)
                    || matches!(n & 63, k::HASH | k::DOT2)
                    || n == kw(s::PUB)
                    || n & 63 == k::IDENT && g.tok(a + 2) == k::COLON =>
            {
                return Some(a + 1)
            }
            k::FATARROW => return Some(g.skip_arm(q, end)),
            k::SEMI => break,
            k::LP | k::LB | k::LC | k::NTO => a += g.tok(a) >> 6,
            k::LT => d += 1,
            k::SHL => d += 2,
            k::GT if d <= 0 && matches!(g.tok(first - 1) & 63, k::LT | k::COMMA) => return Some(a),
            k::GT => d -= 1,
            k::SHR => d -= 2,
            _ => {}
        }
        a += 1;
    }
    if matches!(g.tok(first - 1) & 63, k::LP | k::LB | k::COMMA)
        || g.tok(q) & 63 == k::IDENT && g.tok(q + 1) == k::COLON
    {
        return Some(a);
    }
    // In the arguments of a macro there may be anything.
    guard(|| g.skip_stmt(q, end)).ok()
}
#[cold]
fn misplaced(p: u32) -> ! {
    fail(p, "an inner attribute is not permitted in this context")
}
/// Fails at the one of the attributes at `p` that nobody knows, if there is one (`place`: `HELPER` before a variant): a
/// macro and a helper may have the same name, and no macro is called here.
#[cold]
fn unknown(g: &G, mut p: u32, place: u32) {
    fn one(g: &G, a: u32, e: u32, place: u32) {
        if g.tok(a) == tok(k::IDENT, s::CFG_ATTR) {
            return each_cfg_attr(g, a, |a, e| one(g, a, e, place));
        }
        let mut r = place;
        attr(g, a, e, &mut r);
        let n = g.name(g.tok(a) >> 6);
        if r & PROC != 0 && (g.tok(a + 1) == k::PATH || !g.mac.helpers.iter().any(|h| h == n)) {
            fail(a, format!("cannot find attribute `{n}` in this scope"));
        }
    }
    while g.tok(p) == k::HASH {
        let a = p + 1 + (g.tok(p + 1) == k::BANG) as u32;
        let e = a + (g.tok(a) >> 6);
        one(g, a + 1, e, place);
        p = e + 1;
    }
}
/// Is the attribute in `a..e` a `derive(A!)`? That is no derive but an attribute macro with its name.
fn no_plain_derive(g: &G, a: u32, e: u32) -> bool {
    g.tok(a) == tok(k::IDENT, s::DERIVE) && (a + 2..e - 1).any(|q| g.tok(q) == k::BANG)
}
/// Is the attribute at `a` named like one of a crate of macros? `test` and `bench` are macros themselves, which others
/// may hide.
#[cold]
#[inline(never)]
fn twin(g: &G, a: u32) -> bool {
    g.tok(a + 1) != k::PATH && g.tok(a) & 63 == k::IDENT && {
        let n = g.name(g.tok(a) >> 6);
        !matches!(n, "test" | "bench" | "test_case" | "derive") && g.mac.attrs.iter().any(|x| x == n)
    }
}
/// `n`: 2 with `!`, or 1.
fn attrs1(g: &G, mut p: u32, n: u32, mut r: u32) -> (u32, u32) {
    let first = p;
    while g.tok(p) == k::HASH && (g.tok(p + 1) == k::BANG) as u32 == n - 1 {
        p += n;
        if g.tok(p) & 63 != k::LB {
            fail(p, "expected `[`");
        }
        let end = p + (g.tok(p) >> 6);
        let old = r;
        attr(g, p + 1, end, &mut r);
        if n == 2 {
            unstable_inner(g, first, p + 1, (r & !old) & PROC != 0);
        }
        p = end + 1;
    }
    (p, r)
}
/// Inner attributes of tools, and those that are macros (`proc`: of another crate), need a feature. `first`: where the
/// attributes start.
#[cold]
#[inline(never)]
fn unstable_inner(g: &G, first: u32, a: u32, proc: bool) {
    let mut q = a;
    while g.tok(q + 1) == k::PATH {
        q += 2;
    }
    let name = |q: u32| {
        if g.tok(q) & 63 == k::IDENT {
            g.name(g.tok(q) >> 6)
        } else {
            ""
        }
    };
    let tool = q != a && matches!(name(a), "rustfmt" | "clippy" | "miri" | "rust_analyzer");
    if !tool && !proc && !matches!(name(q), "test" | "bench") || !g.own(a) || g.feature("custom_inner_attributes") {
        return;
    }
    let mut p = first;
    while p < a {
        if g.tok(p + 3) == tok(k::IDENT, s::CFG) && !g.cfg_ahead(&mut (p + 5)) {
            return;
        }
        p += 3 + (g.tok(p + 2) >> 6);
    }
    fail(
        a,
        if tool {
            "custom inner attributes are unstable"
        } else {
            "inner macro attributes are unstable"
        },
    );
}
/// The attribute at `p`, which ends before `end`.
pub fn attr(g: &G, p: u32, end: u32, r: &mut u32) {
    if g.tok(p) & 63 != k::IDENT {
        if *r & OFF == 0 {
            attr::other(g, p, end, r);
        }
        return;
    }
    attr_as(g, p, end, r, g.tok(p) >> 6)
}
/// The same for one that stands for `sym`.
pub fn attr_as(g: &G, p: u32, end: u32, r: &mut u32, sym: u32) {
    match sym {
        s::REPR | s::INLINE if *r & attr::HELPER != 0 && !crate::inside() => {
            crate::attrform::check(g, p, end, g.name(g.tok(p) >> 6), true)
        }
        s::REPR if g.tok(p - 2) == k::BANG && !crate::inside() => {
            attr::refuse(g, end, p, "`repr` attribute cannot be used here: it belongs before a struct, enum or union")
        }
        s::REPR => {
            if g.tok(end + 1) == kw(s::FN) && !crate::inside() && crate::attrform::required(g, p, end) {
                fail(p, "the `repr` attribute cannot be used on required trait methods");
            }
            attr::placed(g, p, end, attr::NO_MACRO);
            *r |= attr::REPR;
        }
        s::INLINE if p + 1 != end => {
            if g.tok(p + 1) & 63 != k::LP
                || p + 4 != end && (p + 5 != end || g.tok(p + 3) != k::COMMA)
                || !matches!(g.name(g.tok(p + 2) >> 6), "always" | "never")
            {
                attr::malformed(g, p, end);
            } else {
                attr::placed(g, p, end, attr::FNS);
                *r |= if g.name(g.tok(p + 2) >> 6) == "never" {
                    NEVER
                } else {
                    HINT
                };
            }
        }
        s::INLINE => {
            attr::placed(g, p, end, attr::FNS);
            *r |= HINT;
        }
        s::ALLOW | s::WARN | s::DENY | s::EXPECT => attr::lints(g, p, end),
        s::DOC => {
            if *r & OFF == 0
                && !crate::inside()
                && !(g.tok(p + 1) == k::EQ && g.tok(p + 2) & 63 == k::STR && p + 3 == end)
            {
                crate::attrform::doc(g, p, end);
            }
        }
        s::COLD if p + 1 == end => {
            if *r & attr::HELPER == 0 {
                *r |= NEVER;
            }
        }
        s::MUST_USE if p + 1 == end => {}
        s::LANG if g.tok(p + 1) == k::EQ && g.tok(p + 2) & 63 == k::STR => {
            g.needs(p, LANGI);
            if !crate::inside() && g.own(p) {
                crate::attrform::check(g, p, end, "lang", false);
                if crate::attrform::coreless(g) {
                    return;
                }
            }
            let l = str_bytes(g.lit(g.tok(p + 2) >> 6), 0); // `eq` there is `PartialEq`, see `attr::other`

            if crate::inside() && l == b"eq" {
                return;
            }
            if let Some(i) = LANGS.iter().position(|x| x.as_bytes() == l) {
                *r |= (i as u32 + 1) << 16;
            }
        }
        s::FR_PATH => {
            if *r & OFF == 0 {
                path_lit(g, p, end);
            }
        }
        s::MACRO_USE if g.tok(p + 1) != k::PATH => {
            if p + 1 != end {
                attr::macro_use(g, p, end);
            }
            *r |= USED;
        }
        s::MACRO_EXPORT => {
            if p + 1 != end
                && (g.tok(p + 1) & 63 != k::LP || !(p + 4 == end && g.name(g.tok(p + 2) >> 6) == "local_inner_macros"))
            {
                if g.tok(p + 1) & 63 != k::LP {
                    attr::malformed(g, p, end);
                }
                g.lint.note(
                    p,
                    crate::lint::l::invalid_macro_export_arguments,
                    "valid forms for the attribute are `macro_export` and `macro_export(local_inner_macros)`".into(),
                );
            }
            *r |= EXPORTED;
            if p + 1 != end && g.tok(p + 1) & 63 == k::LP && g.name(g.tok(p + 2) >> 6) == "local_inner_macros" {
                *r |= crate::mac::LOCAL_INNER;
            }
        }
        s::DERIVE_CONST
            if {
                g.needs(p + 1, DERIVEC);
                false
            } => {}
        s::DERIVE | s::DERIVE_CONST if g.tok(p + 1) & 63 != k::LP || p + 1 == end => attr::malformed(g, p, end),
        s::DERIVE if g.tok(p - 2) == k::BANG => fail(p, "`derive` attribute cannot be used at crate level"),
        s::DERIVE | s::DERIVE_CONST => {
            attr::placed(g, p, end, attr::ADTS);
            let mut q = p + 1;
            while q + 2 < end {
                q += 1;
                if *r & OFF != 0 {
                    continue;
                }
                if g.tok(q) == k::COMMA {
                    if q == p + 2 || g.tok(q - 1) == k::COMMA {
                        fail(q, "expected identifier, found `,`");
                    }
                    continue;
                }
                if g.tok(q) & 63 == k::IDENT && g.tok(q - 1) & 63 == k::IDENT {
                    fail(q, format!("expected one of `(`, `,`, `::`, or `=`, found `{}`", g.name(g.tok(q) >> 6)));
                }
                if *g.mac.procs && matches!(g.tok(q) & 63, k::IDENT | k::MACID) && g.tok(q + 1) == k::BANG {
                    *r |= PROC;
                    q += 1;
                    continue;
                }
                let mut lib = false;
                if g.tok(q) == k::PATH || g.tok(q + 1) == k::PATH {
                    const AT: [(&str, &str); 10] = [
                        ("marker", "ConstParamTy"),
                        ("clone", "Clone"),
                        ("marker", "Copy"),
                        ("cmp", "PartialEq"),
                        ("cmp", "Eq"),
                        ("cmp", "PartialOrd"),
                        ("cmp", "Ord"),
                        ("hash", "Hash"),
                        ("default", "Default"),
                        ("fmt", "Debug"),
                    ];
                    match attr::lib_path(g, q, end - 1) {
                        Some((e, m))
                            if AT
                                .iter()
                                .any(|x| x.1 == g.name(g.tok(e) >> 6) && (x.0 == m || m.starts_with("prelude::"))) =>
                        {
                            (q, lib) = (e, true)
                        }
                        _ if *g.mac.procs => {
                            *r |= PROC;
                            while g.tok(q + 1) & 63 != k::COMMA && q + 2 < end {
                                q += 1;
                            }
                            continue;
                        }
                        _ => {
                            while g.tok(q) == k::PATH || g.tok(q + 1) == k::PATH {
                                q += 1;
                            }
                            no_derive(g, q)
                        }
                    }
                }
                let t = g.tok(q);
                let bit = match (t & 63 == k::IDENT).then(|| derive_bit(g, t >> 6)).flatten() {
                    Some(i) => i,
                    None if t & 63 == k::IDENT && g.name(t >> 6) == "ConstParamTy" => continue,
                    None if *g.mac.procs && t & 63 == k::IDENT => {
                        *r |= PROC;
                        continue;
                    }
                    _ => renamed_derive(g, q).unwrap_or_else(|| no_derive(g, q)),
                };
                // It may be a foreign one with the same name.
                if !lib && *g.mac.shadow >> bit & 1 != 0 {
                    *r |= PROC;
                    continue;
                }
                if *r >> bit & 1 != 0 {
                    fail(q, format!("conflicting implementations of trait `{}`: it is derived twice", g.name(t >> 6)));
                }
                *r |= 1 << bit;
            }
        }
        // What is behind a `cfg` that does not hold is not looked at.
        s::CFG | s::CFG_ATTR if *r & OFF != 0 => {}
        s::CFG | s::CFG_ATTR => {
            if g.tok(p + 1) & 63 != k::LP {
                fail(p + 1, "expected `(`");
            }
            let (mut q, e) = (p + 2, p + 1 + (g.tok(p + 1) >> 6));
            let on = g.cfg(&mut q);
            if g.tok(p) >> 6 == s::CFG {
                if q != e {
                    fail(q, "malformed `cfg`: it takes one predicate, such as `any(a, b)` or `all(a, b)`");
                }
                if !on {
                    *r |= OFF;
                }
            } else if g.tok(q) != k::COMMA {
                fail(q, "expected `,`");
            }
            // `q` is at a comma.
            else if on {
                each_cfg_attr(g, p, |a, q| {
                    if q == a {
                        fail(q, "expected an attribute");
                    }
                    attr(g, a, q, r)
                });
            }
        }
        // What is cut out may have any.
        _ => {
            if *r & OFF == 0 {
                attr::other(g, p, end, r)
            }
        }
    }
}
/// `f(start, end)` for the attributes in the `cfg_attr` at `p`, if they hold.
pub fn each_cfg_attr(g: &G, p: u32, mut f: impl FnMut(u32, u32)) {
    let (mut q, e) = (p + 2, p + 1 + (g.tok(p + 1) >> 6));
    if !g.cfg_ahead(&mut q) {
        return;
    }
    while q + 1 < e {
        let a = q + 1;
        q = a;
        while q < e && g.tok(q) != k::COMMA {
            q += if opens(g.tok(q)) { g.tok(q) >> 6 } else { 0 } + 1;
        }
        f(a, q);
    }
}

/// The literal of `path = ".."` at `p`.
fn path_lit(g: &G, p: u32, end: u32) -> u32 {
    let mut q = p + 2;
    while g.tok(q) & 63 == k::NTO {
        q += 1;
    }
    if g.tok(p + 1) != k::EQ || g.tok(q) & 63 != k::STR || q >= end {
        fail(p, "malformed `path` attribute input");
    }
    g.tok(q) >> 6
}
/// The first `path` among the attributes at `p..end`, also in a `cfg_attr`: symbol, or `NONE`.
#[cold]
fn path_attr(g: &G, mut p: u32, end: u32) -> u32 {
    fn one(g: &G, p: u32, end: u32) -> u32 {
        match g.tok(p) >> 6 {
            s::FR_PATH => path_lit(g, p, end),
            s::CFG_ATTR => {
                let mut r = NONE;
                each_cfg_attr(g, p, |a, e| {
                    if r == NONE {
                        r = one(g, a, e)
                    }
                });
                r
            }
            _ => NONE,
        }
    }
    while p < end && g.tok(p) == k::HASH {
        p += (g.tok(p + 1) == k::BANG) as u32;
        let e = p + 1 + (g.tok(p + 1) >> 6);
        let r = one(g, p + 2, e);
        if r != NONE {
            return r;
        }
        p = e + 1;
    }
    NONE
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
    fn t(&self) -> u32 {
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
    fn skip_group(&mut self) {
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
    fn whole(&mut self, at: u32) {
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
        // After its attributes: what is in a `#[test]` that is not there may name macros that are not there, either.
        if !self.force.is_empty() || self.x.is_some() && !self.g.mac.no_items() {
            if self.must_wait(start) {
                self.p = self.g.skip_item(start);
                return self.hole(first, false);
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
    /// The rest of the items goes into a new piece, after what is at `p`.
    fn hole(&mut self, p: u32, rules: bool) {
        let depth = self.x.as_ref().map_or(0, |x| x.depth);
        // It has a place in the scope already if it waited before.
        let own = self.x.is_some() && (*self.g.mac.procs || at_mac(self.g, p));
        let scope = if own && p == self.again.0 {
            self.again.1
        } else {
            if own {
                self.sc.wait(self.g, p);
            }
            self.sc.head
        };
        self.o.hole = Some(Hole { p, m: self.m, scope, depth, order: self.order, rules, own });
        self.done.push(std::mem::take(&mut self.o));
        if self.x.is_none() {
            self.marks.push(Mark::Hole);
        }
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
    /// Notes the body from `b` to the cursor, of fn `f` - 1 if not 0, if there may be items in it.
    #[inline]
    fn body(&mut self, b: u32, f: u32) {
        let t = unsafe {
            std::slice::from_raw_parts(
                self.g.toks.add(b as usize + 1) as *const u32,
                (self.p - b).saturating_sub(1) as usize,
            )
        };
        let (l, rest) = t.as_chunks::<16>();
        if self.x.is_some()
            || l.iter().any(|c| c.iter().fold(false, |a, t| a | crate::lex::itemlike(*t)))
            || rest.iter().any(|t| crate::lex::itemlike(*t))
        {
            self.body1(b, f);
        }
    }
    /// The same for blocks that are constants in types, in the tokens from `a` to the cursor: `[u8; { .. }]`, `A<{ ..
    /// }>`. (Discriminants are bodies.)
    #[inline]
    fn heads(&mut self, a: u32) {
        let t = unsafe { std::slice::from_raw_parts(self.g.toks.add(a as usize) as *const u32, (self.p - a) as usize) };
        const PRE: u64 = 1 << k::SEMI | 1 << k::EQ | 1 << k::LT | 1 << k::COMMA;
        if t.windows(2).any(|w| w[1] & 63 == k::LC && PRE >> (w[0] & 63) & 1 != 0) {
            self.heads1(a);
        }
    }
    #[cold]
    #[inline(never)]
    fn heads1(&mut self, a: u32) {
        let end = self.p;
        self.p = a + 1;
        while self.p < end {
            let q = self.p;
            // `where T: X, {` is no argument.
            if self.t() & 63 == k::LC
                && match self.g.tok(q - 1) & 63 {
                    k::SEMI | k::EQ | k::LT => true,
                    k::COMMA => {
                        matches!(self.g.tok(q + (self.t() >> 6) + 1) & 63, k::COMMA | k::GT | k::SHR | k::GE | k::SHREQ)
                    }
                    _ => false,
                }
            {
                self.skip_group();
                self.body(q, 0);
            } else {
                self.p += 1;
            }
        }
        self.p = end;
    }
    #[cold]
    #[inline(never)]
    fn body1(&mut self, b: u32, f: u32) {
        let (g, end) = (self.g, self.p);
        if (b + 1..end).any(|q| g.item_kw(q) || self.x.is_some() && named(g, q)) {
            self.bodies.push((b, end, f));
        }
    }
    /// Must the item at `start` become a hole for the macros called in bodies in it: because they make items, or since
    /// they are not known yet?
    #[cold]
    #[inline(never)]
    fn must_wait(&mut self, start: u32) -> bool {
        let g = self.g;
        if !g.item_at(start) || matches!(g.tok(start) & 63, k::MACID | k::PATH) {
            return false;
        }
        let mut q = start;
        if g.tok(q) == kw(s::PUB) {
            q += 1;
            if g.tok(q) & 63 == k::LP {
                q += (g.tok(q) >> 6) + 1;
            }
        }
        if g.tok(q) == kw(s::MOD) || g.tok(q) == kw(s::MACRO) {
            return false;
        }
        let end = g.skip_item(start);
        if self.x.is_none() {
            let i = self.force.partition_point(|q| *q < start);
            return self.force.get(i).is_some_and(|q| *q < end);
        }
        let noted = self.x.as_ref().unwrap().uses.len();
        let waits = self.unknown(q, end);
        self.x.as_mut().unwrap().uses.truncate(noted);
        waits
    }
    /// Is there a call at `q..end` of a macro that may make items and is not known yet? The modules that a `use` there
    /// names stay in `X::uses`.
    #[cold]
    #[inline(never)]
    fn unknown(&mut self, mut q: u32, end: u32) -> bool {
        let g = self.g;
        let (mut local, mut ahead, mut globs, mut libs) = (vec![], vec![], false, vec![]);
        let start = q;
        while q < end {
            if g.tok(q) == k::HASH {
                if let Some(e) = cut_out(g, q, end) {
                    q = e;
                    continue;
                }
            }
            if hollow(g, q) {
                q += g.tok(q) >> 6;
                continue;
            }
            // Imports in the body, also those behind a call, are not resolved before the items there are known. As if
            // they were around it, for now.
            if g.tok(q) == kw(s::USE) {
                let x = self.x.as_mut().unwrap();
                let n = x.uses.len();
                x.note_use(self.m, q + 1, 0);
                // The modules stay: paths of the next ones may begin with them.
                let (mods, new): (Vec<_>, Vec<_>) =
                    x.uses.split_off(n).into_iter().partition(|u| u.1 != NONE && u.1 & IS_MOD != 0);
                x.uses.extend(mods);
                // What is in modules of other crates is known.
                libs.extend(
                    new.iter()
                        .filter(|x| x.1 == NONE && x.2 != 0 && di(x.2) < *g.root as usize)
                        .map(|x| di(x.2) as u32),
                );
                let (glob, last) =
                    (new.iter().any(|x| x.1 == NONE && di(x.2) >= *g.root as usize), g.mac.last.load(Relaxed));
                globs |= glob || last;
                while q < end && g.tok(q) != k::SEMI {
                    if g.tok(q) & 63 == k::IDENT {
                        let s = g.tok(q) >> 6;
                        if new.iter().any(|x| x.1 == s) || glob || last {
                            local.push(s);
                        } else {
                            ahead.push(s);
                        }
                    }
                    q += 1;
                }
                local.extend(new.iter().map(|x| x.1));
            }
            if g.tok(q) == kw(s::MACRO) && g.tok(q + 1) & 63 == k::IDENT {
                local.push(g.tok(q + 1) >> 6);
            }
            q += 1;
        }
        q = start;
        // What is in the arguments of a call may be cut out, by `cfg_select!` say, and what `in_bodies` only guesses to
        // come from a file may be defined by another macro of the body: in the end nothing waits for these.
        let mut args = 0;
        // Was there a call of a macro that defines others? They are found when the body is read.
        let mut makes = false;
        while q < end {
            if g.tok(q) == k::HASH {
                if let Some(e) = cut_out(g, q, end) {
                    q = e;
                    continue;
                }
            }
            if q >= args && hollow(g, q) {
                q += g.tok(q) >> 6;
                continue;
            }
            if g.tok(q) & 63 != k::MACID {
                q += 1;
                continue;
            }
            let sym = g.tok(q) >> 6;
            let open = call_group(g, q);
            if sym == s::MACRO_RULES {
                local.push(g.tok(q + 2) >> 6);
            } else if matches!(g.tok(open) & 63, k::LP | k::LB | k::LC)
                && hot(g, q)
                && !(g.tok(q - 1) != k::PATH
                    && (local.contains(&sym) || libs.iter().any(|m| g.lookup_vis(*m, MACSYM | sym, 0, self.m).0 != 0)))
            {
                let x = self.x.as_mut().unwrap();
                (x.module, x.scope, x.until) = (self.m, Some(self.sc.head), self.order);
                let m = x.find(call_start(g, q));
                makes |= !m.0.is_null() && unsafe { &*m.0 }.rules();
                if g.tok(q - 1) != k::PATH && !g.mac.last.load(Relaxed) && self.brings(sym, end) {
                    return true;
                }
                makes = makes || g.tok(q - 1) != k::PATH && self.x.as_ref().unwrap().held(m) && self.maker(start, q);
                let x = self.x.as_ref().unwrap();
                if g.tok(q - 1) != k::PATH && ahead.contains(&sym)
                    || x.held(m)
                        && !((globs || makes) && g.tok(q - 1) != k::PATH)
                        && !(g.mac.last.load(Relaxed) && (q < args || g.mac.guess.get(sym as usize) == Some(&true)))
                {
                    if !m.0.is_null() || g.tok(q - 1) == k::PATH || !self.maker(start, q) {
                        return true;
                    }
                    makes = true;
                }
            }
            // It may define macros by the names that it is given.
            else if opens(g.tok(open)) && g.tok(q - 1) != k::PATH && local.contains(&sym) {
                for q in open..open + (g.tok(open) >> 6) {
                    if g.tok(q) & 63 == k::IDENT {
                        local.push(g.tok(q) >> 6);
                    }
                }
            }
            // There may be more of them in the arguments.
            if opens(g.tok(open)) {
                args = args.max(open + (g.tok(open) >> 6));
            }
            q = open
                + if opens(g.tok(open)) && sym == s::MACRO_RULES {
                    g.tok(open) >> 6
                } else {
                    0
                };
        }
        false
    }
    /// Is there a call at `q..end` of a macro that defines others, also one of which nobody would think that it makes
    /// items?
    #[cold]
    fn maker(&mut self, q: u32, end: u32) -> bool {
        let g = self.g;
        let x = self.x.as_mut().unwrap();
        tokens(g, q, end)
            .filter(|q| at_mac(g, *q) && called(g, *q) && g.tok(*q) != tok(k::MACID, s::MACRO_RULES))
            .any(|q| {
                let m = x.find(q).0;
                !m.is_null() && unsafe { &*m }.rules()
            })
    }
    /// Does the expansion that is read import `sym`, before the item that ends at `q` or behind it? That is not
    /// resolved yet, and must not leave the call to the library's macro.
    #[cold]
    #[inline(never)]
    fn brings(&mut self, sym: u32, q: u32) -> bool {
        if self
            .done
            .iter()
            .chain([&self.o])
            .any(|p| p.imports.iter().any(|i| i.name == sym))
        {
            return true;
        }
        if self.rest.uses.is_none() {
            self.rest.uses = Some(uses_behind(self.g, q, self.rest.end));
        }
        let l = self.rest.uses.as_ref().unwrap();
        l.binary_search_by_key(&sym, |u| u.0).is_ok_and(|i| l[i].1 >= q)
    }
    /// Reads with `f` what ends at `end`: an expansion, or the file that a `mod x;` in one asks for. Tables lie between
    /// the text of files and of expansions, so `end` must be the end of the same text.
    fn within<R>(&mut self, end: u32, f: impl FnOnce(&mut Self) -> R) -> R {
        let rest = std::mem::replace(&mut self.rest, Rest { end, uses: None });
        let r = f(self);
        self.rest = rest;
        r
    }
    /// Lists the items in the bodies of the item just read. A block with items is a module without a name, in which
    /// names are looked up before those in the module around it.
    #[cold]
    #[inline(never)]
    fn nested(&mut self) {
        let (m, after, n, k) = (self.m, self.p, self.ended.len(), self.done.len());
        for (b, end, f) in std::mem::take(&mut self.bodies) {
            self.stretch(b, end, Some((f, n, k)), false);
        }
        if self.ended.len() == n {
            self.m = m;
        }
        self.p = after;
    }
    /// The call of a macro at `p` in a body: the items in what it makes.
    fn made(&mut self, p: u32) {
        let x = self.x.as_mut().unwrap();
        (x.module, x.scope, x.until) = (self.m, Some(self.sc.head), self.order);
        // What reads the body says that there is none. In the first round no import is there yet, so that nobody knows.
        let f = x.find(p);
        if f.0.is_null() {
            self.unsure |= p >= crate::load::X0 || !self.g.mac.entered.load(Relaxed);
            return;
        }
        // The walk in order.rs has not come there yet.
        if x.held(f) || !self.g.mac.last.load(Relaxed) && x.hides(f, p) {
            self.unsure = true;
            return;
        }
        let file = unsafe { &*f.0 }.native == Native::Include;
        // Macros in the name of the file: those that are not known yet, by an import, are when the body is read, which
        // takes an expression.
        let own =
            |q: u32| self.g.tok(q) & 63 == k::MACID && !(s::STRINGIFY..=s::OPTION_ENV).contains(&(self.g.tok(q) >> 6));
        if file && (f.2..f.2 + (self.g.tok(f.2) >> 6)).any(|q| own(q) && x.find(q).0.is_null()) {
            return;
        }
        x.expr = file;
        let (s, e, after) = x.call(p);
        x.expr = false;
        x.depth += 1;
        let n = self.made.len();
        self.made.push((p, s, e));
        self.sc.log(s);
        // In a file there is nothing around it that is asked.
        let end = if self.rest.end == 0 { 0 } else { e };
        if !self.within(end, |c| c.stretch(s, e, None, true)) {
            self.made.truncate(n);
        }
        self.x.as_mut().unwrap().depth -= 1;
        self.sc.log(after);
    }
    /// The body, of fn `f` - 1 if not 0 (and how many chunks, and pieces of the next one, had ended before it), or the
    /// expansion in one, at `b..end`. Are there items in it?
    fn stretch(&mut self, b: u32, end: u32, f: Option<(u32, usize, usize)>, exp: bool) -> bool {
        let g = self.g;
        // Statements that are items (0), define macros (1), or calls that may make items (2), each with the `{` around
        // it.
        let (mut l, mut open, mut q) = (vec![], vec![], b);
        // Behind the `#![..]` of a block.
        let mut inner = NONE;
        while q < end {
            while open.last().is_some_and(|o| o + (g.tok(*o) >> 6) <= q) {
                open.pop();
            }
            let t = g.tok(q);
            let block = open.last().copied().unwrap_or(NONE);
            if if q == b {
                exp
            } else {
                matches!(g.tok(q - 1) & 63, k::LC | k::RC | k::SEMI) || q == inner
            } && (exp || block != NONE)
            {
                let mut a = q;
                while g.tok(a) == k::HASH && g.tok(a + 1) & 63 == k::LB {
                    a += (g.tok(a + 1) >> 6) + 2;
                }
                if g.item_at(a) && !(q == b && fn_type(g, a)) {
                    l.push((block, q, 0));
                    q = g.skip_item(a);
                    continue;
                }
                if g.tok(a) == tok(k::MACID, s::MACRO_RULES) {
                    l.push((block, q, 1));
                }
            }
            if t == k::HASH {
                if let Some(e) = cut_out(g, q, end) {
                    q = e;
                    continue;
                }
            }
            if t & 63 == k::MACID && g.tok(q + 1) == k::BANG {
                if t >> 6 != s::MACRO_RULES && hot(g, q) {
                    if self.x.is_none() {
                        self.calls.push(q);
                    } else {
                        l.push((block, call_start(g, q), 2));
                    }
                }
                q = call_group(g, q);
                if opens(g.tok(q)) {
                    q += g.tok(q) >> 6;
                }
                q += 1;
                continue;
            }
            if t & 63 == k::LC {
                open.push(q);
                while g.tok(q + 1) == k::HASH && g.tok(q + 2) == k::BANG && g.tok(q + 3) & 63 == k::LB {
                    q += (g.tok(q + 3) >> 6) + 3;
                    inner = q + 1;
                }
            }
            q += 1;
        }
        // Macros that an expansion defines are seen by the calls behind it, which may make items.
        if !l.iter().any(|x| x.2 != 1) {
            if exp {
                l.retain(|x| x.0 == NONE);
            }
            if !exp || l.is_empty() {
                return false;
            }
        }
        let (n, items) = (self.made.len(), l.iter().any(|x| x.2 == 0) || !l.iter().any(|x| x.2 != 1));
        // A `mod x;` in a body before may have ended the chunk that the fn is in, and an item that has to wait the
        // piece.
        if let Some((f @ 1.., n, k)) = f {
            let o = if let Some(c) = self.ended.get_mut(n) {
                &mut c.pieces[k]
            } else {
                self.done.get_mut(k).unwrap_or(&mut self.o)
            };
            o.fns[f as usize - 1].tr |= INNER;
        }
        // The blocks that this opens: where it ends, the module around it.
        let mut open: Vec<(u32, u32)> = vec![];
        let mut blocks: Vec<u32> = l.iter().map(|x| x.0).filter(|x| *x != NONE).collect();
        blocks.sort_unstable();
        blocks.dedup();
        let mut blocks = blocks.into_iter().peekable();
        let all = l;
        let mut l = all.iter().peekable();
        if exp {
            self.note_uses(NONE, &all);
        }
        loop {
            let at = l.peek().map_or(NONE, |x| x.1).min(blocks.peek().copied().unwrap_or(NONE));
            while open.last().is_some_and(|o| o.0 < at) {
                let o = open.pop().unwrap();
                self.m = if self.x.is_none() {
                    outer(g, &self.mods, self.m)
                } else {
                    o.1
                };
                if self.x.is_none() {
                    self.marks.push(Mark::Close(o.0 + 1));
                } else {
                    self.sc.leave(o.0 + 1);
                }
            }
            if at == NONE {
                return items || self.made.len() > n;
            }
            if blocks.peek() == Some(&at) {
                blocks.next();
                let new = Module { block: true, parent: self.m, tok: at, ..Default::default() };
                let id = if self.x.is_none() {
                    self.mods.push(new);
                    self.mods.len() as u32 - 1
                } else {
                    g.modules.extend(&[new])
                };
                self.o
                    .names
                    .push(Name { m: AT, sym: BLOCK | at, ty: mkdef(d::MOD, id), val: 0, vis: AT, tok: at });
                open.push((at + (g.tok(at) >> 6), self.m));
                self.m = id;
                if self.x.is_some() {
                    self.note_uses(at, &all);
                }
                if self.x.is_none() {
                    self.marks.push(Mark::Open(false));
                } else {
                    self.sc.enter(false);
                }
                continue;
            }
            if l.next().unwrap().2 == 2 {
                self.made(at);
                continue;
            }
            self.p = at;
            let mut m = NONE;
            if exp && *g.mac.decls && open.is_empty() {
                if let Some(w) = scribe_of(g, at) {
                    m = self.m;
                    self.m = self.veiled(w);
                }
            }
            self.whole(at);
            if m != NONE {
                self.m = m;
            }
        }
    }
    /// The module for items of a block that a `macro` has named itself, which wrote the context `w`: only what it wrote
    /// there sees them.
    #[cold]
    fn veiled(&mut self, w: u32) -> u32 {
        let key = BLOCK | w & !CTX;
        if let Some(n) = self.o.names.iter().rev().find(|n| n.m == AT && n.sym == key) {
            return di(n.ty) as u32;
        }
        let id = self.g.modules.extend(&[Module {
            block: true,
            veiled: true,
            parent: self.m,
            tok: w & !CTX,
            ..Default::default()
        }]);
        self.o
            .names
            .push(Name { m: AT, sym: key, ty: mkdef(d::MOD, id), val: 0, vis: AT, tok: w & !CTX });
        id
    }
    /// Macros that a `use` in the block at `b` names, or that are defined there, may make items there.
    fn note_uses(&mut self, b: u32, l: &[(u32, u32, u8)]) {
        // A path may begin with what a `use` further down names.
        let g = self.g;
        let is_use = |x: &&(u32, u32, u8)| x.0 == b && x.2 == 0 && g.tok(x.1) == kw(s::USE);
        if l.iter().filter(is_use).count() > 1 {
            let (x, m) = (self.x.as_mut().unwrap(), self.m);
            let n = x.uses.len();
            for u in l.iter().filter(is_use) {
                x.note_use(m, u.1 + 1, 0);
            }
            let mods: Vec<_> = x.uses.drain(n..).filter(|u| u.1 != NONE && u.1 & IS_MOD != 0).collect();
            x.uses.extend(mods);
        }
        for x in l.iter().filter(|x| x.0 == b && x.2 == 0) {
            let mut q = x.1;
            while self.g.tok(q) == k::HASH {
                q += (self.g.tok(q + 1) >> 6) + 2;
            }
            if self.g.tok(q) == kw(s::USE) {
                self.x.as_mut().unwrap().note_use(self.m, q + 1, 0);
            }
            // Those that a `macro` in it defines. It is defined once more with the other items.
            if self.g.tok(q) == kw(s::MACRO) {
                let (name, open, _) = decl(self.g, q);
                let m = define(self.g, name, open, HYGIENIC + self.m, self.x.as_ref().unwrap().depth);
                *self.g.mac.decls.get_mut() = true;
                let id = self.g.mac.add(Box::leak(Box::new(m)));
                self.x.as_mut().unwrap().uses.push((self.m, name, mkdef(d::MACRO, id)));
            }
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

    /// A macro where an item is due: `macro_rules!`, or a call, whose expansion `f` reads up to its end. `flags`: from
    /// `attrs`. `late`: may it wait until it is known?
    #[cold]
    #[inline(never)]
    fn mac(&mut self, flags: u32, late: bool, f: &mut dyn FnMut(&mut Self, u32)) {
        let g = self.g;
        let p = self.p;
        if g.tok(p) == tok(k::MACID, s::MACRO_RULES) && g.tok(p + 2) & 63 == k::IDENT {
            if !late {
                fail(p, "macro definition is not supported in `trait`s or `impl`s");
            }
            let (name, open, after) = rules(g, p);
            let depth = self.x.as_ref().map_or(0, |x| x.depth);
            if flags & BUILTIN != 0
                && !crate::inside()
                && g.core.0 != *g.root
                && g.names.get(CORE, crate::mac::MACSYM | name).ty == 0
            {
                let mut q = p;
                while g.tok(q) & 63 != k::IDENT || g.name(g.tok(q) >> 6) != "rustc_builtin_macro" {
                    q -= 1;
                }
                if g.tok(q + 1) & 63 != k::LP {
                    fail(p, format!("cannot find a built-in macro with name `{}`", g.name(name)));
                }
            }
            let mut m = Box::new(if flags & BUILTIN != 0 {
                Macro::builtin(name, depth)
            } else {
                define(g, name, open, GLOBAL, depth)
            });
            (m.exported, m.inner, m.order) =
                (flags & EXPORTED != 0, flags & crate::mac::LOCAL_INNER != 0, self.order.into());
            let m: &Macro = Box::leak(m);
            self.p = after;
            if self.x.is_none() {
                return self.marks.push(Mark::Macro(m, after));
            }
            let id = g.mac.add(m);
            if flags & EXPORTED != 0 {
                self.exports.push((name, id, p + 2));
            }
            return self.sc.define(g, name, id, after);
        }
        let mut q = p;
        while g.tok(q) & 63 != k::MACID {
            q += 1;
        }
        let open = q + 2;
        if !matches!(g.tok(open) & 63, k::LP | k::LB | k::LC) {
            fail(open, "expected one of `(`, `[`, or `{`");
        }
        let after = open + (g.tok(open) >> 6) + 1;
        let end = if g.tok(open) & 63 == k::LC {
            after
        } else {
            if g.tok(after) != k::SEMI {
                fail(after, "macros that expand to items must be delimited with braces or followed by a semicolon");
            }
            after + 1
        };
        self.p = end;
        let Some(x) = &mut self.x else {
            return self.hole(p, (open..after).any(|q| g.tok(q) == tok(k::MACID, s::MACRO_RULES)));
        };
        (x.module, x.scope, x.until) = (self.m, Some(self.sc.head), self.order);
        if x.waits(p) {
            if late {
                return self.hole(p, false);
            }
            // Another macro in this impl or trait has made the call: all of it once more, later.
            if g.mac.last.load(Relaxed) {
                x.missing(q);
            }
            return self.unsure = true;
        }
        let (s, e, _) = x.call(p);
        x.depth += 1;
        self.p = s;
        self.sc.log(s);
        self.within(e, |c| f(c, e));
        self.x.as_mut().unwrap().depth -= 1;
        self.p = end;
        self.sc.log(end);
    }
    /// The attribute at the cursor, in an expansion in an impl or a trait, may be a macro that is not known yet: all of
    /// it once more, later.
    #[cold]
    fn nobody(&mut self) {
        if !self.g.mac.last.load(Relaxed) {
            return self.unsure = true;
        }
        unknown(self.g, self.p, 0);
        fail(self.p, "expected item")
    }
    /// The item at `start` has foreign derives or attributes, from `first` on: calls the macros, up to the first
    /// attribute that is one, and reads what they make with `f`.
    #[cold]
    #[inline(never)]
    pub fn foreign(&mut self, first: u32, start: u32, f: &mut dyn FnMut(&mut Self, u32)) -> Foreign {
        let g = self.g;
        let last = g.mac.last.load(Relaxed);
        // The attributes that hold: from, to, and the `#` of what they are in.
        fn one(g: &G, a: u32, e: u32, h: u32, l: &mut Vec<(u32, u32, u32)>) {
            if g.tok(a) == tok(k::IDENT, s::CFG_ATTR) {
                return each_cfg_attr(g, a, |a, e| one(g, a, e, h, l));
            }
            if g.tok(a) == tok(k::IDENT, s::CFG) {
                return;
            }
            // `::core::prelude::v1::derive` is the derive from its name on.
            let q = attr::lib_path(g, a, e)
                .filter(|x| g.tok(x.0) == tok(k::IDENT, s::DERIVE) && x.1.starts_with("prelude"))
                .map_or(a, |x| x.0);
            l.push((q, e, h));
        }
        let mut l = vec![];
        let mut p = first;
        let end = g.skip_item(start);
        let x = self.x.as_mut().unwrap();
        // Comments that say what something is are attributes for a macro.
        let docs = x.docs(first, end);
        let doc = |q: u32, l: &mut Vec<(u32, u32, u32)>| {
            for d in docs.iter().filter(|d| d.0 == q) {
                l.push((d.1 + 2, d.1 + 5, d.1));
            }
        };
        while p < start {
            doc(p, &mut l);
            let e = p + 1 + (g.tok(p + 1) >> 6);
            one(g, p + 2, e, p, &mut l);
            p = e + 1;
        }
        doc(start, &mut l);
        let docs: Vec<(u32, u32)> = docs.into_iter().filter(|d| d.0 > start).collect();
        (x.module, x.scope, x.until) = (self.m, Some(self.sc.head), self.order);
        // Where the name at the end of a path is.
        let name = |a: u32, e: u32| {
            let mut q = a + (g.tok(a) == k::PATH) as u32;
            while q + 2 < e && g.tok(q + 1) == k::PATH {
                q += 2;
            }
            q
        };
        // Derives: number of the attribute, path and name, macro. `bits`: those of the library that others have the
        // name of.
        let (mut ds, mut bits, mut lost) = (vec![], 0, None);
        for (i, &(a, e, _)) in l.iter().enumerate().filter(|x| {
            g.tok(x.1 .0) == tok(k::IDENT, s::DERIVE)
                && g.tok(x.1 .0 + 1) & 63 == k::LP
                && !no_plain_derive(g, x.1 .0, x.1 .1)
        }) {
            let mut q = a + 2;
            while q < e - 1 {
                let mut n = q;
                while n < e - 1 && g.tok(n) != k::COMMA {
                    n += 1;
                }
                if n > q && attr::lib_path(g, q, n).is_none() {
                    let at = name(q, n);
                    let bit = if at == q { derive_bit(g, g.tok(q) >> 6) } else { None };
                    if bit.is_none_or(|b| *g.mac.shadow >> b & 1 != 0)
                        && !(at == q && g.name(g.tok(q) >> 6) == "ConstParamTy")
                    {
                        match (x.named(q, at), bit) {
                            (Some(m), _) if m.native == crate::mac::Native::Derive => ds.push((i, at, m)),
                            (m, Some(b)) if m.is_some() || !x.may_import(q) => bits |= 1 << b,
                            _ => {
                                if let Some(b) = renamed_derive(g, at) {
                                    bits |= 1 << b;
                                } else {
                                    lost.get_or_insert((i, at, "derive macro"));
                                }
                            }
                        }
                    }
                }
                q = n + 1;
            }
        }
        // The first attribute that is a macro.
        let mut am = None;
        for (i, &(a, e, _)) in l.iter().enumerate() {
            let mut r = 0;
            if no_plain_derive(g, a, e) {
                match x.named(a, a) {
                    Some(m) if m.native == crate::mac::Native::Attribute => {
                        am = Some((i, a, a, e, m));
                        break;
                    }
                    _ if !last => {
                        lost.get_or_insert((i, a, "attribute"));
                        break;
                    }
                    _ => fail(
                        (a..e).find(|q| g.tok(*q) == k::BANG).unwrap(),
                        "expected one of `(`, `,`, `::`, or `=`, found `!`",
                    ),
                }
            }
            if g.tok(a) & 63 == k::IDENT && matches!(g.tok(a) >> 6, s::DERIVE | s::DOC)
                || g.tok(a) & 63 == k::IDENT && g.name(g.tok(a) >> 6) == "link"
            {
                continue;
            }
            attr(g, a, e, &mut r);
            // Before the derive that has it, a helper could also be a macro.
            let helps = |d: &(usize, u32, &'static crate::mac::Macro)| g.is_helper(d.2, g.name(g.tok(a) >> 6));
            if a + 1 == e
                && ds.iter().any(helps)
                && !ds.iter().any(|d| d.0 < i && helps(d))
                && x.named(a, a).is_some_and(|m| m.native == crate::mac::Native::Attribute)
            {
                fail(
                    a,
                    format!(
                        "`{}` is ambiguous: an attribute macro and a derive helper attribute",
                        g.name(g.tok(a) >> 6)
                    ),
                );
            }
            if r & PROC == 0 && twin(g, a) {
                if x.named(a, name(a, e))
                    .is_some_and(|m| m.native == crate::mac::Native::Attribute)
                {
                    fail(a, format!("`{}` is ambiguous: a macro and a builtin attribute", g.name(g.tok(a) >> 6)));
                }
                if !last {
                    lost.get_or_insert((i, a, "attribute"));
                }
            }
            if r & PROC == 0 {
                continue;
            }
            let q = name(a, e);
            if q == a
                && (ds.iter().any(|d| g.is_helper(d.2, g.name(g.tok(a) >> 6)))
                    || g.mac.helped(a).iter().any(|m| g.is_helper(m, g.name(g.tok(a) >> 6))))
            {
                continue;
            }
            match x.named(a, q) {
                Some(m) if m.native == crate::mac::Native::Attribute => am = Some((i, a, q, e, m)),
                m if attr::hidden(g, a) && (m.is_some() || !x.may_import(a)) => {
                    // That of the library.
                    let mut r = 0;
                    attr::plain(g, a, e, g.name(g.tok(a) >> 6), &mut r);
                    if r & OFF != 0 {
                        self.p = start;
                        return Foreign::Rest(OFF);
                    }
                    continue;
                }
                _ => {
                    if lost.is_none_or(|x| x.0 > i) {
                        lost = Some((i, q, "attribute"));
                    }
                }
            }
            break;
        }
        let n = am.as_ref().map_or(l.len(), |x| x.0);
        if let Some((_, q, what)) = lost.filter(|x| x.0 <= n) {
            if !last {
                return Foreign::Later;
            }
            fail(q, format!("cannot find {what} `{}` in this scope", g.name(g.tok(q) >> 6)));
        }
        let write = |o: &mut Vec<u32>, x: &(u32, u32, u32)| {
            let mut a = x.0;
            while g.tok(a - 1) == k::PATH {
                a -= 1 + (g.tok(a - 2) & 63 == k::IDENT) as u32;
            }
            o.extend([x.2, x.2 + 1]);
            o.extend(a..x.1);
            o.push(x.2 + 1 + (g.tok(x.2 + 1) >> 6));
        };
        if !last
            && !self.x.as_ref().unwrap().first
            && ds
                .iter()
                .filter(|d| d.0 < n)
                .map(|d| (d.1, d.2))
                .chain(am.as_ref().map(|a| (a.2, a.4)))
                .any(|(q, m)| !crate::pm::answered(m, self.x.as_ref().unwrap().place(q)))
        {
            return Foreign::Later;
        }
        ds.retain(|d| d.0 < n);
        // Once its derives have run, an item cannot wait as a whole: they would run again.
        if am.is_none() && !ds.is_empty() && !g.mac.no_items() && self.must_wait(start) {
            return Foreign::Later;
        }
        let mut item = vec![];
        for (j, (i, q, m)) in ds.iter().enumerate() {
            // The attributes but for the derives up to this one.
            if j == 0 || ds[j - 1].0 != *i {
                item.clear();
                for x in l
                    .iter()
                    .enumerate()
                    .filter(|x| x.0 > *i || g.tok(x.1 .0) != tok(k::IDENT, s::DERIVE))
                {
                    write(&mut item, x.1);
                }
                strip(g, start, end, &docs, &mut item);
            }
            let r = self.x.as_mut().unwrap().foreign(m, *q, &[], &item, None);
            self.read(r, start, f);
        }
        let Some((i, a, q, e, m)) = am else {
            self.p = start;
            return Foreign::Rest(bits);
        };
        let args: Vec<u32> = if q + 1 == e {
            vec![]
        } else if opens(g.tok(q + 1)) {
            (q + 2..q + 1 + (g.tok(q + 1) >> 6)).collect()
        } else {
            fail(a, "key-value macro attributes are not supported")
        };
        item.clear();
        // Derives of the library and `#[test]` have run as well if they come before. Here they go in front of what the
        // macro makes of the item.
        let mut front = vec![];
        for (j, x) in l.iter().enumerate().filter(|x| x.0 != i) {
            let derive = g.tok(x.0) == tok(k::IDENT, s::DERIVE);
            let early =
                j < i && (derive || x.0 + 1 == x.1 && g.tok(x.0) & 63 == k::IDENT && g.name(g.tok(x.0) >> 6) == "test");
            let item = if early { &mut front } else { &mut item };
            if early && derive && ds.iter().any(|d| d.0 == j) {
                let own: Vec<u32> = (x.0 + 2..x.1 - 1)
                    .filter(|q| {
                        derive_bit(g, g.tok(*q) >> 6).is_some()
                            && g.tok(*q) & 63 == k::IDENT
                            && !ds.iter().any(|d| d.1 == *q)
                    })
                    .collect();
                if own.is_empty() {
                    continue;
                }
                item.extend([x.2, x.2 + 1, x.0, x.0 + 1]);
                for q in own {
                    item.push(q);
                    if g.tok(q + 1) == k::COMMA {
                        item.push(q + 1);
                    }
                }
                item.extend([x.1 - 1, x.2 + 1 + (g.tok(x.2 + 1) >> 6)]);
                continue;
            }
            write(item, x);
        }
        for q in start..end {
            for d in docs.iter().filter(|d| d.0 == q) {
                item.extend(d.1..d.1 + 6);
            }
            item.push(q);
        }
        let r = self.x.as_mut().unwrap().foreign(m, q, &args, &item, Some((start, &front)));
        // The derives that have run left the attributes that are theirs: `derive_where` has one macro of its name, too.
        let mut before = g.mac.helped(start);
        before.extend(ds.iter().map(|d| d.2));
        if !before.is_empty() {
            g.mac.helped.lock().unwrap().push((r.0, r.1, before));
        }
        self.read(r, end, f);
        self.p = end;
        Foreign::Done
    }
    /// Reads the expansion `r` with `f`; what comes then is at `after`.
    fn read(&mut self, r: (u32, u32), after: u32, f: &mut dyn FnMut(&mut Self, u32)) {
        self.x.as_mut().unwrap().depth += 1;
        self.p = r.0;
        self.sc.log(r.0);
        self.within(r.1, |c| f(c, r.1));
        self.x.as_mut().unwrap().depth -= 1;
        self.sc.log(after);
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
    /// Must the item with the body at the cursor wait until the macros called in it are known?
    fn waits(&mut self) -> bool {
        let g = self.g;
        let x = self.x.as_mut().unwrap();
        (x.module, x.scope, x.until) = (self.m, Some(self.sc.head), self.order);
        let end = self.p + (g.tok(self.p) >> 6);
        let mut q = self.p + 1;
        while q < end {
            let t = g.tok(q);
            // What `cfg` leaves out is not called.
            if t == k::HASH && g.tok(q + 1) & 63 == k::LB {
                let (start, r) = item_attrs(g, q);
                q = if r & OFF != 0 { g.skip_item(start) } else { start };
                if r & OFF != 0 {
                    continue;
                }
            }
            let t = g.tok(q);
            if matches!(g.tok(q - 1) & 63, k::LC | k::RC | k::RB | k::SEMI)
                && at_mac(g, q)
                && t != tok(k::MACID, s::MACRO_RULES)
            {
                let f = x.find(q);
                if x.held(f) {
                    return true;
                }
                q = f.2;
                continue;
            }
            q += if opens(t) { t >> 6 } else { 0 } + 1;
        }
        false
    }
    /// Expands what is at `h` and reads the items that this gives.
    fn fill(&mut self, h: &Hole) -> Filled {
        (self.p, self.m, self.order) = (h.p, h.m, h.order);
        let before = h.before(self.g);
        self.again = if h.own { (h.p, h.scope) } else { (0, 0) };
        self.sc = Scope::at(before);
        self.x.as_mut().unwrap().depth = h.depth;
        self.whole(h.p);
        self.done.push(std::mem::take(&mut self.o));
        // An expansion in a body has a call of a macro that is not known yet: once more, later.
        if std::mem::take(&mut self.unsure) && !self.g.mac.last.load(Relaxed) {
            *self = Collect::new(self.g, 0, 0, self.x.take());
            return Filled {
                pieces: vec![Piece { hole: Some(*h), ..Default::default() }],
                log: vec![],
                exports: vec![],
                uses: vec![],
                made: vec![],
                head: before,
                leaks: false,
            };
        }
        let leaks = !self.exports.is_empty()
            || !self.uses.is_empty()
            || if h.own {
                Scope::real(self.g, self.sc.head) != Scope::real(self.g, before)
            } else {
                self.sc.head != before
            };
        Filled {
            pieces: std::mem::take(&mut self.done),
            log: std::mem::take(&mut self.sc.log),
            made: std::mem::take(&mut self.made),
            head: self.sc.head,
            leaks,
            exports: std::mem::take(&mut self.exports),
            uses: std::mem::take(&mut self.uses),
        }
    }
}
/// What became of an item with foreign macros: it is read, or some are not known yet, or it is to be read as it is, and
/// these traits of the library are derived.
pub enum Foreign {
    Done,
    Later,
    Rest(u32),
}
/// The tokens at `q..end` of a struct, enum or union without what a `cfg` cuts out, as derives see them. `docs`: see
/// `X::docs`.
fn strip(g: &G, mut q: u32, end: u32, docs: &[(u32, u32)], o: &mut Vec<u32>) {
    fn one(g: &G, a: u32, e: u32, h: u32, o: &mut Vec<u32>) {
        if g.tok(a) == tok(k::IDENT, s::CFG_ATTR) {
            return each_cfg_attr(g, a, |a, e| one(g, a, e, h, o));
        }
        if g.tok(a) == tok(k::IDENT, s::CFG) {
            return;
        }
        o.extend([h, h + 1]);
        o.extend(a..e);
        o.push(h + 1 + (g.tok(h + 1) >> 6));
    }
    let doc = |q: u32, o: &mut Vec<u32>| {
        for d in docs.iter().filter(|d| d.0 == q) {
            o.extend(d.1..d.1 + 6);
        }
    };
    while q < end {
        let t = g.tok(q);
        if t == k::HASH && g.tok(q + 1) & 63 == k::LB {
            let n = o.len();
            let mut on = true;
            while q < end && g.tok(q) == k::HASH && g.tok(q + 1) & 63 == k::LB {
                doc(q, o);
                let e = q + 1 + (g.tok(q + 1) >> 6);
                if g.tok(q + 2) == tok(k::IDENT, s::CFG) && g.tok(q + 3) & 63 == k::LP {
                    on = on && g.cfg(&mut (q + 4));
                }
                one(g, q + 2, e, q, o);
                q = e + 1;
            }
            if !on {
                o.truncate(n);
                q = g.skip_field(q, end);
            }
            continue;
        }
        doc(q, o);
        o.push(q);
        if opens(t) {
            let e = q + (t >> 6);
            strip(g, q + 1, e, docs, o);
            o.push(e);
            q = e;
        }
        q += 1;
    }
}
/// The code behind `h`, which had a place in the scope, sees what it defined. Between the rounds, so that nothing
/// depends on who is first.
fn link(g: &G, h: &Hole, r: &Filled) -> bool {
    if h.own && h.before(g) != r.head {
        g.mac.scopes.at(h.scope as usize - 1).2 = r.head;
    }
    h.own
}
/// What was still to be expanded before a call must not have made another macro of its name.
fn passed(g: &G) {
    let mut l = std::mem::take(&mut *g.mac.passed.lock().unwrap());
    l.sort_unstable();
    for (q, sym, mut h, open) in l {
        while h != 0 {
            let x = g.mac.scopes[h as usize - 1];
            if x.0 == sym {
                if g.mac_of(x.1 as usize).open != open {
                    fail(q, format!("`{}` is ambiguous", g.name(sym)));
                }
                break;
            }
            h = x.2;
        }
    }
}
/// Takes the entries without a name out of the way: each derive of a foreign macro has one, and most define no macro.
#[cold]
fn shorten(g: &G) {
    for i in 0..g.mac.scopes.len() as u32 {
        let to = Scope::real(g, g.mac.scopes[i as usize].2);
        g.mac.scopes.at(i as usize).2 = to;
    }
    for x in g.mac.log.get_mut() {
        x.1 = Scope::real(g, x.1);
    }
}
/// Fills holes. Where the tokens of the expansions go depends on who makes them, the items in them do not.
fn expand(g: &G, holes: &[Hole], threads: usize) -> Vec<Result<Filled, CompileError>> {
    let new = || Collect::new(g, 0, 0, Some(Box::new(X::new(g))));
    par::map(
        threads.min(holes.len() / 16 + 1),
        holes.len(),
        |_| new(),
        |c, i| {
            let r = guard(|| c.fill(&holes[i]));
            if r.is_err() {
                *c = new();
            }
            r
        },
    )
}

/// Where the numbers in a piece start, by table and by kind of definition (`shift`).
#[derive(Clone, Copy, Default)]
struct Base {
    fns: u32,
    consts: u32,
    adts: u32,
    ty: u32,
    variants: u32,
    aliases: u32,
    traits: u32,
    atys: u32,
    titems: u32,
    impls: u32,
    timpls: u32,
    assoc: u32,
    imports: u32,
    steps: u32,
}
/// Numbers of modules in a chunk: what to add, and the modules around its start, from the inside out. For expansions,
/// which know the final numbers, 0 and none.
#[derive(Default)]
struct Mods {
    base: u32,
    up: Vec<u32>,
}
impl Mods {
    /// The number of module or visibility `m`, for an item in module `of`.
    #[inline]
    fn get(&self, g: &G, m: u32, of: u32) -> u32 {
        match m & IN {
            0 => self.base + m,
            UP => *self.up.get((m & !IN) as usize).unwrap_or_else(|| fail(0, "expected item")),
            AT => m & !IN,
            _ => within(g, of, m & !IN),
        }
    }
}
/// The module that the path of a `pub(in ..)` or `pub(super)` at `q` in module `m` names: one of those around it.
fn within(g: &G, m: u32, mut q: u32) -> u32 {
    if g.tok(q) == kw(s::SUPER) && g.tok(q + 1) != k::PATH && g.real(m) != *g.root {
        return g.real(g.modules[g.real(m) as usize].parent);
    }
    let mut up = vec![g.real(m)];
    while *up.last().unwrap() != *g.root {
        up.push(g.real(g.modules[*up.last().unwrap() as usize].parent));
    }
    let mut i = match g.tok(q) >> 6 {
        s::CRATE => up.len() - 1,
        s::SELF => 0,
        s::SUPER => 1,
        _ if g.is_root(g.tok(q)) => up.len() - 1,
        _ if g.e15.0 => up.len(),
        _ => fail(q, "relative paths are not supported in visibilities"),
    };
    let mut rel = i == up.len();
    if rel {
        i -= 1;
    }
    while std::mem::take(&mut rel)
        || g.tok(q + 1) == k::PATH && {
            q += 2;
            true
        }
    {
        let sym = g.tok(q) >> 6;
        if sym == s::SUPER {
            i += 1;
            continue;
        }
        if i >= up.len() {
            fail(q, NOTAROUND);
        }
        // The name may be an import. Those are not resolved yet, so the first module inwards of this name is taken, and
        // looked at again in `within_check`.
        let Some(j) = up[..i].iter().rposition(|m| g.modules[*m as usize].name == sym) else {
            fail(q, NOTAROUND)
        };
        if j + 1 != i {
            g.vispaths.lock().unwrap().push((q, up[i], up[j]));
        }
        i = j;
    }
    up.get(i)
        .copied()
        .unwrap_or_else(|| fail(q, "there are too many leading `super` keywords"))
}

const NOTAROUND: &str = "visibilities can only be restricted to ancestor modules";
/// Were the guesses of `within` right?
/// `extern crate a as b;` from a macro must not take the name of a crate that is there without it.
#[cold]
fn shadows(g: &G, x: &Import) {
    let n = g.name(x.name);
    let named = (x.tok - 1..x.tok + 4)
        .take_while(|q| *q < x.tok || g.tok(*q) != k::SEMI)
        .any(|q| g.tok(q) == kw(s::AS));
    if named
        && g.own(x.tok)
        && (matches!(n, "core" | "std")
            || g.crates
                .last()
                .is_some_and(|c| c.externs.iter().any(|e| e.0 == n) && !matches!(n, "alloc" | "proc_macro" | "test")))
    {
        fail(x.tok, "macro-expanded `extern crate` items cannot shadow names passed with `--extern`");
    }
}
pub fn within_check(g: &G) {
    let mut l = std::mem::take(&mut *g.vispaths.lock().unwrap());
    l.sort_by_key(|x| g.order(x.0));
    for (q, m, r) in l {
        if g.lookup(m, g.tok(q) >> 6, 0) != mkdef(d::MOD, r) {
            fail(q, NOTAROUND);
        }
    }
    // Where the traits may be implemented is also a path.
    if g.feat(IMPLR) {
        for t in g.base.traits as usize..g.traits.len() {
            may_impl(g, &g.traits[t], *g.root);
        }
    }
}

/// May module `m` implement trait `t` of this crate? `impl(in a::b) trait`.
pub fn may_impl(g: &G, t: &Trait, m: u32) -> bool {
    let mut q = t.tok;
    while g.tok(q) != kw(s::TRAIT) {
        q -= 1;
    }
    while matches!(g.tok(q - 1), x if x == kw(s::UNSAFE) || x == kw(s::CONST) || x == tok(k::IDENT, s::AUTO)) {
        q -= 1;
    }
    if g.tok(q - 1) != k::RP {
        return true;
    }
    let mut a = q - 2;
    while g.tok(a) & 63 != k::LP {
        a -= 1;
    }
    if g.tok(a - 1) != kw(s::IMPL) {
        return true;
    }
    a += 1;
    let of = if g.tok(a) == kw(s::CRATE) || g.is_root(g.tok(a)) {
        *g.root
    } else {
        within(g, t.module, a + (g.tok(a) == kw(s::IN)) as u32)
    };
    g.sees(of, g.real(m))
}
/// Is the fn of a trait whose parameters are at `sig` a `final fn`?
pub fn is_final(g: &G, sig: u32) -> bool {
    // The compiler's own have no text.
    if sig == 0 {
        return false;
    }
    let mut q = sig;
    while g.tok(q) != kw(s::FN) {
        q -= 1;
    }
    while matches!(g.tok(q - 1) & 63, k::STR) || matches!(g.tok(q - 1), x if x == kw(s::EXTERN) || x == kw(s::UNSAFE)) {
        q -= 1;
    }
    g.tok(q - 1) == kw(s::FINAL)
}
/// In edition 2015 the root has an `extern crate std;`, or `core`, unless it is another's name there.
#[cold]
fn old_root(g: &G, root: u32) {
    let sym = if g.feat(crate::mac::NOSTD) { s::CORE } else { s::STD };
    let x = g.outside(root, sym);
    if x == 0 || dk(x) != d::MOD || g.names.get(root, sym).ty != 0 {
        return;
    }
    g.names.get_mut().reserve(1);
    g.names.at(root, sym).define(0, x, root);
}
/// `#![no_std]`, on the real library: what is of alloc and std is out of reach unless something here names them, or a
/// crate that this one uses has them.
#[cold]
fn no_std(g: &G) {
    let root = |sym| di(g.names.get(0, sym).ty) as u32;
    let (alloc, std) = (root(s::ALLOC), root(s::STD));
    if std == 0 || std == g.core.0 || !g.feat(crate::mac::NOSTD) || g.std.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let n = g.crates.len() - 1;
    let k = g.crates.iter().position(|c| c.root == std).unwrap();
    let used = g.crates[k + 1..n]
        .iter()
        .any(|c| c.feats & (crate::mac::NOSTD | crate::mac::WITHSTD) != crate::mac::NOSTD);
    *g.unseen.get_mut() = Unseen {
        name: true,
        alloc: if g.allocs.load(std::sync::atomic::Ordering::Relaxed) || k + 1 < n {
            NONE
        } else {
            alloc
        },
        std: if used { NONE } else { std },
    };
}
/// Is fn `f` of the library one that the crate of token `p` needs a feature for which it does not have? In the library
/// itself, all may be called.
#[cold]
#[inline(never)]
pub fn is_unstable(g: &G, f: u32, p: u32) -> bool {
    lacks(g, p, fn_attr(g, f, "unstable"))
}
/// The same for constant `c` of a trait.
#[cold]
pub fn unstable_const(g: &G, c: u32, p: u32) -> bool {
    let mut q = g.consts[c as usize].tok;
    if c >= g.base.consts || q == 0 {
        return false;
    }
    while g.tok(q) != kw(s::CONST) {
        q -= 1;
    }
    lacks(g, p, item_attr(g, q, "unstable"))
}
/// Is `x` an item of another crate?
#[inline]
pub fn older(g: &G, x: Def) -> bool {
    let (i, b) = (di(x) as u32, &g.base);
    match dk(x) {
        d::FN => i < b.fns,
        d::MOD => i < *g.staged,
        d::TYPE => i >= t::NPRIM && i < b.tys,
        d::CONST => i < b.consts,
        d::TRAIT => i < b.traits,
        d::ALIAS => i < b.aliases,
        d::CTOR => i < b.adts,
        d::VARIANT => g.variants[i as usize].adt < b.adts,
        _ => false,
    }
}
/// Where item `x` of another crate is: at its keyword, or at the name of a variant.
#[cold]
pub fn def_at(g: &G, x: Def) -> Option<u32> {
    let i = di(x);
    let back = |mut q: u32, w: u32| {
        while q != 0 && g.tok(q) != kw(w) {
            q -= 1;
        }
        q
    };
    let q = match dk(x) {
        d::FN => back(g.fns[i].sig, s::FN),
        d::TYPE => {
            let a = g.adt(i as Ty)?;
            if a.tok == 0 {
                return None;
            }
            attr::name_at(g, a) - 1
        }
        d::VARIANT => {
            let v = &g.variants[i];
            let a = &g.adts[v.adt as usize];
            if a.tok == 0 {
                return None;
            }
            variant_at(g, attr::name_at(g, a), v.name)?
        }
        d::ALIAS => back(g.aliases[i].tok, s::TYPE),
        d::TRAIT => back(g.traits[i].tok, s::TRAIT),
        d::CONST => back(g.consts[i].tok, if g.consts[i].kind == 0 { s::CONST } else { s::STATIC }),
        d::MOD => back(g.modules[i].tok, s::MOD),
        _ => return None,
    };
    (q != 0).then_some(q)
}
/// The attribute `unstable` of item `x` of another crate, or else that of the trait or the file it is in.
#[cold]
fn mark(g: &G, x: Def) -> Option<(u32, u32)> {
    if dk(x) == d::MOD && di(x) as u32 >= g.old.modules {
        if let Some(c) = g.crates.iter().find(|c| c.root == di(x) as u32) {
            return mark_inside(g, c.tok);
        }
    }
    let q = def_at(g, x)?;
    let r = item_attr(g, q, "unstable");
    if r.is_some() || dk(x) == d::MOD || item_attr(g, q, "stable").is_some() {
        return r;
    }
    if dk(x) == d::FN {
        if let Some(t) = g.fns[di(x)].of_trait() {
            return mark(g, mkdef(d::TRAIT, t));
        }
    }
    let mut c = g.cut(q)?;
    while c.s > c.file.s {
        c = g.cut(c.base - 1).filter(|b| b.base < c.base && std::ptr::eq(b.file, c.file))?;
    }
    mark_inside(g, c.base)
}
/// `#![unstable(..)]` of the file that begins at `q`.
fn mark_inside(g: &G, mut q: u32) -> Option<(u32, u32)> {
    while g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG && g.tok(q + 2) & 63 == k::LB {
        let end = q + 2 + (g.tok(q + 2) >> 6);
        if g.tok(q + 3) & 63 == k::IDENT && g.name(g.tok(q + 3) >> 6) == "unstable" {
            return Some((q + 3, end));
        }
        q = end + 1;
    }
    None
}
/// Where the variant `name` of the enum whose name is at `q` is.
fn variant_at(g: &G, mut q: u32, name: u32) -> Option<u32> {
    while g.tok(q) & 63 != k::LC {
        q += 1;
    }
    let end = q + (g.tok(q) >> 6);
    q += 1;
    while q < end {
        let t = g.tok(q);
        if t == tok(k::IDENT, name) && matches!(g.tok(q - 1) & 63, k::LC | k::COMMA | k::RB) {
            return Some(q);
        }
        q += if opens(t) { t >> 6 } else { 0 } + 1;
    }
    None
}
/// Does item `x` of a library need a feature that the crate of token `p` does not have?
#[cold]
#[inline(never)]
pub fn unstable_item(g: &G, x: Def, p: u32) -> bool {
    lacks(g, p, mark(g, x))
}
/// Did the text of this crate write the token at `q`, not a macro of a library? Those may use what they like.
#[cold]
pub fn by_hand(g: &G, q: u32) -> bool {
    if crate::inside() || g.core.1 == u32::MAX || !g.own(q) {
        return false;
    }
    let mut w = q;
    while w >= crate::load::X0 {
        // A crate of macros has no text here. Its macros may have been given features by `allow_internal_unstable`, as
        // `proc_macro::quote!` has, which is one of the library. What it says is from the call itself is noted as the
        // first token there, and differs from it.
        let c = g.ctx(w);
        if if c != 0 {
            g.sidew((c & !crate::mac::CTX) + 1) & !crate::mac::INNER == 0
        } else {
            g.tok(g.sidew(w)) != g.tok(w)
        } {
            return false;
        }
        w = g.writer(w);
    }
    g.mine(w) && !crate::mac::in_prelude(w)
}
/// The feature that the attribute at `at` names.
fn feature_at(g: &G, at: (u32, u32)) -> String {
    (at.0..at.1).find(|q| g.tok(*q) & 63 == k::STR).map_or(String::new(), |q| {
        String::from_utf8_lossy(&crate::lex::str_bytes(g.lit(g.tok(q) >> 6), 0)).into_owned()
    })
}
/// Rejects the use at `q` of `x`, an item of a library, if it needs a feature that this crate does not have.
#[cold]
#[inline(never)]
pub fn stable(g: &G, x: Def, q: u32) {
    // `core::intrinsics` has rules of its own, see `G::gated`.
    if x == mkdef(d::MOD, *g.intrm) || !by_hand(g, q) {
        return;
    }
    refuse_at(g, mark(g, x), q);
}
/// May item `x` of a library be used by a path through modules that are unstable?
#[cold]
pub fn through(g: &G, x: Def) -> bool {
    def_at(g, x).is_some_and(|q| item_attr(g, q, "rustc_allowed_through_unstable_modules").is_some())
}
/// The fns of trait `tr` of a library of which each impl must have one, by `rustc_must_implement_one_of(a, b)`.
#[cold]
pub fn one_of(g: &G, tr: u32) -> Option<Vec<u32>> {
    let (a, end) = item_attr(g, def_at(g, mkdef(d::TRAIT, tr))?, "rustc_must_implement_one_of")?;
    Some(
        (a + 2..end - 1)
            .filter(|q| g.tok(*q) & 63 == k::IDENT)
            .map(|q| g.tok(q) >> 6)
            .collect(),
    )
}
/// Has fn or constant `x` of a trait of a library a body that only those have who ask for a feature?
#[cold]
pub fn bodiless(g: &G, x: Def, q: u32) -> bool {
    *g.staged > g.old.modules
        && older(g, x)
        && by_hand(g, q)
        && lacks(g, q, def_at(g, x).and_then(|at| item_attr(g, at, "rustc_default_body_unstable")))
}
/// The same for the attribute `unstable` at `at`.
#[cold]
pub fn refuse_at(g: &G, at: Option<(u32, u32)>, q: u32) {
    if let Some(a) = at {
        if lacks(g, q, at) {
            fail(q, format!("use of unstable library feature `{}`", feature_at(g, a)));
        }
    }
}
/// Is fn `f` of a library `const` only with a feature that the crate of token `p` does not have?
#[cold]
#[inline(never)]
pub fn const_unstable(g: &G, f: u32, p: u32) -> bool {
    lacks(g, p, fn_attr(g, f, "rustc_const_unstable"))
}
/// Does the crate of token `p` lack the feature that the attribute `unstable` at `at` names?
fn lacks(g: &G, p: u32, at: Option<(u32, u32)>) -> bool {
    let (own, a) = (g.own(p), crate::image::away());
    // What a macro makes has numbers of this run.
    let c = if a != 0 {
        g.crates.iter().find(|c| c.root == a).unwrap_or_else(|| g.crate_at(p))
    } else {
        g.crate_at(p)
    };
    if !own && c.feats & crate::mac::STAGED != 0 {
        return false;
    }
    let Some((q, end)) = at else { return false };
    let on = |x: u32| {
        let n = crate::lex::str_bytes(g.lit(g.tok(x + 2) >> 6), 0);
        if own {
            g.mac.named.lock().unwrap().iter().any(|f| g.name(*f).as_bytes() == n)
        } else {
            c.named.lines().any(|f| f.as_bytes() == n)
        }
    };
    let mut l = (q + 2..end)
        .filter(|x| {
            g.tok(*x) & 63 == k::IDENT
                && matches!(g.name(g.tok(*x) >> 6), "feature" | "implied_by")
                && g.tok(*x + 2) & 63 == k::STR
        })
        .peekable();
    l.peek().is_some() && !l.any(on)
}
/// Where attribute `name` of fn `f` is, and its end.
#[cold]
pub fn fn_attr(g: &G, f: u32, name: &str) -> Option<(u32, u32)> {
    let mut q = g.fns[f as usize].sig;
    if q == 0 {
        return None;
    }
    while g.tok(q) != kw(s::FN) {
        q -= 1;
    }
    item_attr(g, q, name)
}
/// The same for the item whose keyword is at `q`.
#[cold]
pub fn item_attr(g: &G, q: u32, name: &str) -> Option<(u32, u32)> {
    find_attr(g, q, |a| g.tok(a) & 63 == k::IDENT && g.name(g.tok(a) >> 6) == name)
}
/// The same for a path that ends in `name`, as `::core::prelude::v1::derive`.
pub fn item_attr_path(g: &G, q: u32, name: &str) -> Option<(u32, u32)> {
    find_attr(g, q, |mut a| {
        while g.tok(a) == k::PATH || g.tok(a + 1) == k::PATH {
            a += 1;
        }
        g.tok(a) & 63 == k::IDENT && g.name(g.tok(a) >> 6) == name
    })
}
/// The attribute of the item at `q` for whose first token `is` holds, and its end.
fn find_attr(g: &G, mut q: u32, is: impl Fn(u32) -> bool) -> Option<(u32, u32)> {
    let head = |t: u32| {
        t & 63 == k::STR || t & 63 == k::KW && matches!(t >> 6, s::EXTERN | s::UNSAFE | s::CONST | s::ASYNC | s::PUB)
    };
    loop {
        if head(g.tok(q - 1)) {
            q -= 1;
            continue;
        }
        // `pub(crate)`
        if g.tok(q - 1) & 63 != k::RP {
            break;
        }
        let mut a = q - 2;
        while a > 1 && !matches!(g.tok(a) & 63, k::LP | k::SEMI | k::RC) {
            a -= 1;
        }
        if g.tok(a) & 63 != k::LP || g.tok(a - 1) != kw(s::PUB) {
            break;
        }
        q = a - 1;
    }
    while g.tok(q - 1) & 63 == k::RB {
        let (end, mut d) = (q - 1, 0);
        loop {
            q -= 1;
            match g.tok(q) & 63 {
                k::RB => d += 1,
                k::LB => d -= 1,
                _ => {}
            }
            if d == 0 {
                break;
            }
        }
        if g.tok(q - 1) != k::HASH {
            return None;
        }
        if is(q + 1) {
            return Some((q + 1, end));
        }
        q -= 1;
    }
    None
}
/// Moves past the visibility at `*q`, also in the text of another crate, where `vis_at` would look for the modules of
/// this one.
pub fn past_vis(g: &G, q: &mut u32) {
    if g.tok(*q) != kw(s::PUB) {
        return;
    }
    *q += 1;
    let (t, x) = (g.tok(*q), g.tok(*q + 1));
    if t & 63 == k::LP
        && (x == kw(s::IN)
            || t >> 6 == 2 && (x == kw(s::CRATE) || x == kw(s::SELF) || x == kw(s::SUPER) || crate::mac::dollar(x)))
    {
        *q += (t >> 6) + 1;
    }
}
/// The visibility at `*q` of something in module `m`, and moves past it.
pub fn vis_at(g: &G, m: u32, q: &mut u32) -> u32 {
    // What a `macro` makes in a block is seen there only: outside its tokens are elsewhere.
    if g.tok(*q) != kw(s::PUB) {
        return if g.modules[m as usize].block && g.site(*q, m) != m {
            m
        } else {
            g.real(m)
        };
    }
    *q += 1;
    let t = g.tok(*q);
    if t & 63 != k::LP {
        return 0;
    }
    // `pub (T)` in a tuple struct is not a restriction.
    let (a, one) = (*q + 1, t >> 6 == 2);
    let r = match g.tok(a) {
        x if (x == kw(s::CRATE) || g.is_root(x)) && one => *g.root,
        x if x == kw(s::SELF) && one => g.real(m),
        x if x == kw(s::SUPER) && one => within(g, m, a),
        x if x == kw(s::IN) => within(g, m, a + 1),
        _ => return 0,
    };
    *q += (g.tok(*q) >> 6) + 1;
    r
}
/// Where the constructor of a tuple or unit struct is visible: where the struct and all of its fields are.
fn ctor_vis(g: &G, a: &Adt) -> u32 {
    let mut v = if a.der & attr::OPEN != 0 {
        g.narrower(a.vis, *g.root)
    } else {
        a.vis
    };
    if a.kind != 1 {
        return v;
    }
    let (mut p, end) = (a.tok + 1, a.tok + (g.tok(a.tok) >> 6));
    loop {
        p = g.present(p, end, |q| g.skip_field(q, end));
        if p >= end || v == a.module {
            return v;
        }
        v = g.narrower(v, vis_at(g, a.module, &mut p));
        p = g.skip_field(p, end);
    }
}

/// Enters all items of the crate, given what the walks of its chunks have found.
pub fn collect(g: &G, mut chunks: Vec<Chunk>, threads: usize) {
    if g.syms.macs.load(Relaxed) {
        in_bodies(g, &mut chunks);
    }
    if *g.mac.procs {
        for i in chunks.iter().flat_map(|c| &c.pieces).flat_map(|p| &p.imports) {
            if i.name != i.sym && i.flags & GLOB == 0 {
                g.renames(i.name);
            }
        }
    }
    // Modules, in the order of the source.
    let root = *g.root;
    let mut cur = root;
    let mut mods = vec![];
    for c in &chunks {
        if c.bare {
            g.modules.at(cur as usize).bare = true;
        }
        let mut m = Mods { base: g.modules.len() as u32, up: vec![cur] };
        while cur != root {
            cur = g.modules[cur as usize].parent;
            m.up.push(cur);
        }
        for x in &c.mods {
            let parent = m.get(g, x.parent, 0);
            assert!(parent < g.modules.len() as u32, "module inside itself");
            g.modules.push(Module { parent, ..*x });
        }
        g.note_dirs(c, m.up[0], |x| m.get(g, x, 0));
        cur = m.get(g, c.end, 0);
        mods.push(m);
        if let Some(k) = &c.kid {
            assert!(g.modules[cur as usize].name == k.name, "file for another module");
        }
    }
    if g.syms.macs.load(Relaxed) {
        *g.mac.decls.get_mut() = (0..g.base.macs as usize).any(|i| (HYGIENIC..GLOBAL).contains(&g.mac.defs[i].at));
    }
    for m in chunks.iter().flat_map(|c| &c.marks) {
        if let Mark::Uses(sym, first, start) = m {
            macro_uses(g, (*sym, *first, *start));
        }
    }
    // The files of modules, for `order`.
    let mut files = vec![];
    if *g.mac.procs {
        for (c, m) in chunks.iter().zip(&mods) {
            for x in &c.marks {
                if let Mark::Start(p, _) = x {
                    files.push((m.up[0], *p));
                }
            }
        }
        // A crate that a `#![cfg(..)]` cuts out has none.
        if let Some(i) = mods
            .iter()
            .position(|m| m.up[..] == [root])
            .filter(|i| g.own(chunks[*i].from.0))
        {
            files.push((root, chunks[i].from.0));
        }
    }
    let own = chunks.len();
    mods.push(Mods::default());
    let mut filled = if g.syms.macs.load(Relaxed) {
        scopes(g, &chunks, &mods, threads)
    } else {
        vec![]
    }
    .into_iter();
    crate::subt(" macros");
    let mut list = vec![];
    for (i, c) in chunks.into_iter().enumerate() {
        for p in c.pieces {
            let h = p.hole.is_some();
            list.push((i, p));
            if h {
                list.extend(filled.next().unwrap().into_iter().map(|p| (own, p)));
            }
        }
    }
    let mut late = enter(g, &list, &mods, threads);
    g.mac.entered.store(true, Relaxed);
    if !crate::inside() && g.crates.last().unwrap().edition == "2015" && !crate::attrform::coreless(g) {
        old_root(g, root);
    }
    if crate::inside() || g.feat(crate::mac::NOSTD) {
        crate::prelude_of(g, &g.crates.last().unwrap().edition);
        if !crate::inside() {
            no_std(g);
        }
    }
    crate::subt(" enter");
    // Imports, and what waits for macros by path, which in turn may make items and imports.
    let mut im = imports::Imports::default();
    let mut walked = 0;
    let mut walk = if *g.mac.procs {
        Some(crate::order::Walk::new(g, files))
    } else {
        None
    };
    loop {
        *g.mac.awaited.get_mut() = late.iter().filter_map(|h| Some((h.m, waiting_name(g, h.p)?))).collect();
        im.resolve(g, late.is_empty(), threads);
        if !g.syms.macs.load(Relaxed) {
            break;
        }
        let any = macro_imports(g)
            | walk.as_mut().is_some_and(|w| {
                let t = std::time::Instant::now();
                let r = w.step();
                walked += t.elapsed().as_micros() as u64;
                r
            });
        let old: Vec<u32> = late.iter().map(|h| h.p).collect();
        let mut list = vec![];
        let (new, nfiles) = (g.mac.xnext.0.load(Relaxed) as u32, g.files.late.lock().unwrap().len());
        let filled = expand(g, &late, threads);
        let mut files: Vec<(u32, u32)> = g.files.late.lock().unwrap()[nfiles..]
            .iter()
            .map(|c| (c.base, c.base + c.n))
            .collect();
        files.append(&mut g.files.reused.lock().unwrap());
        for (h, r) in late.iter().zip(filled) {
            let r = r.unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)));
            // The entries around it are there, and hold behind it.
            let l = link(g, h, &r);
            g.mac.log.get_mut().extend(
                r.log
                    .iter()
                    .filter(|x| !l || x.0 >= new || files.iter().any(|c| (c.0..=c.1).contains(&x.0))),
            );
            g.mac.made.get_mut().extend(r.made);
            for (name, id, at) in r.exports {
                export(g, name, id, at);
            }
            for u in r.uses {
                macro_uses(g, u);
            }
            list.extend(r.pieces.into_iter().map(|p| (own, p)));
        }
        late = enter(g, &list, &mods, threads);
        if !any && late.iter().map(|h| h.p).eq(old) {
            if late.is_empty() || g.mac.last.swap(true, Relaxed) {
                break;
            }
        }
    }
    if walk.is_some() {
        let n = [0, 1, 2].map(|i| crate::pm::SPENT[i].load(Relaxed));
        crate::subt(&format!(
            " imports, macros ({} calls: walk {walked} us, {} of them for answers, {} in macros)",
            n[0], n[1], n[2]
        ));
    }
    if let Some(h) = late.first() {
        let mut x = X::new(g);
        (x.module, x.scope) = (h.m, Some(h.scope));
        let mut q = h.p;
        loop {
            while g.tok(q) & 63 != k::MACID {
                q += 1;
            }
            if at_mac(g, h.p)
                || g.tok(q) & 63 == k::EOF
                || g.tok(q) >> 6 != s::MACRO_RULES && opens(g.tok(q + 2)) && x.find(call_start(g, q)).0.is_null()
            {
                x.missing(q);
            }
            q += 1;
        }
    }
    im.check(g);
    let mut f = g.names.get(root, s::MAIN).val;
    if f == 0 && g.modules[root as usize].globs != 0 {
        f = g.lookup(root, s::MAIN, 1);
        if f != 0 && g.clash(root, s::MAIN, 1) {
            f = 0;
        }
    }
    if let (false, Some(x)) = (*g.testing, crate::attrform::marked_main(g)) {
        f = x;
    }
    // The program has one for the linker.
    if g.feat(NOMAIN) {
        f = g.symbol_fn("main").map_or(0, |f| mkdef(d::FN, f));
    }
    if *g.testing || *g.procmac {
        // It calls the tests, see `Fx::tests`; a `main` is one fn of many.
        let m = g.fns[FCLONE as usize];
        let sig = g.crates.last().unwrap().tok;
        let f = g.fns.push(Func {
            name: s::MAIN,
            module: root,
            self_ty: NONE,
            sig,
            body: 0,
            params: 0,
            nparams: 0,
            ret: t::UNIT,
            import: 3,
            nig: 0,
            nib: 0,
            np: 0,
            tr: 0,
            has_self: false,
            sized: false,
            ..m
        });
        (*g.main.get_mut(), *g.start.get_mut()) = (f, f);
    } else if dk(f) == d::FN && g.fns[di(f)].body != 0 {
        *g.main.get_mut() = di(f) as u32;
        // Room for the fn that calls it and does what comes before and after, see `Fx::start`.
        let m = g.fns[di(f)];
        if !g.feat(NOMAIN) && g.real_std("rt", "lang_start", 1).is_some() {
            *g.start.get_mut() = g.fns.push(Func { import: 3, body: 0, ..m });
        }
    }
    passed(g);
    if *g.mac.procs {
        shorten(g);
    }
    let log = g.mac.log.get_mut();
    if !log.is_sorted_by_key(|x| x.0) {
        log.sort_by_key(|x| x.0);
    }
    g.mac.made.get_mut().sort_unstable();
    g.check_features();
    g.mac.xitems.store(g.mac.xnext.0.load(Relaxed) as u32, Relaxed);
}
/// `#[rustc_intrinsic] fn name(..);`: such a name means the intrinsic of core that has a body or, in core itself, the
/// fn of that name in `crate::intrinsics_`, for the real core lib/intrins.rs. What then still has none can be called
/// only where the compiler makes instructions of the call. Those of a program must be known and look like the real
/// ones: `intrinsics.txt` has their safety and numbers of types, constants, parameters and results.
fn intrinsics(g: &G) {
    let l = std::mem::take(&mut *g.bare.lock().unwrap());
    if l.is_empty() {
        return;
    }
    let look = |x: &Func| {
        let (mut ty, mut c, mut q) = (0, 0, x.sig);
        if x.gt != 0 {
            q = g
                .generics(x.gt, |_, q| if g.tok(q - 1) == kw(s::CONST) { c += 1 } else { ty += 1 })
                .1;
        }
        let end = q + (g.tok(q) >> 6);
        let (mut n, mut i) = (0, q + 1);
        let mut d = 0;
        while i < end {
            let t = g.tok(i);
            match t & 63 {
                k::LP | k::LB | k::LC => i += t >> 6,
                k::LT => d += 1,
                k::GT => d -= 1,
                k::SHR => d -= 2,
                _ => {}
            }
            i += 1;
            if d == 0 && (g.tok(i) == k::COMMA || i == end) {
                n += 1;
                i += 1;
            }
        }
        let r = g.tok(end + 1) == k::ARROW && !(g.tok(end + 2) & 63 == k::LP && g.tok(end + 2) >> 6 == 1);
        format!("{}{ty}{c}{n}{}", if x.unsaf { 'u' } else { 's' }, r as u8)
    };
    // Also those that alloc and std declare for themselves.
    let own = g
        .syms
        .find("intrinsics_")
        .map(|s| g.names.get(g.core.0, s).ty)
        .filter(|d| dk(*d) == d::MOD)
        .map_or(NONE, |d| di(d) as u32);
    for f in l {
        let x = g.fns.at(f as usize);
        // One of the real core with a body has another here only where that is for run time alone, as `type_id_eq`.
        // A program may give a body, for a compiler that does not know the intrinsic. Ours does.
        if x.body != 0 && !g.in_core(x.module) && !crate::inside() && *g.intrm != NONE {
            let n = g.name(x.name);
            // `#[rustc_intrinsic(llvm = "..")]` is one of LLVM, whatever its name: its body it is.
            let mut q = x.sig;
            while g.tok(q) & 63 != k::IDENT || g.name(g.tok(q) >> 6) != "rustc_intrinsic" {
                q -= 1;
            }
            let known = g.tok(q + 1) & 63 != k::LP
                && include_str!("intrinsics.txt")
                    .lines()
                    .any(|l| l.split(' ').skip(1).any(|w| w == n) && l[..5] == look(x));
            let t = g.names.get(*g.intrm, x.name).val;
            if known && dk(t) == d::FN && g.fns[di(t)].body != 0 {
                g.names.at(x.module, x.name).mean(1, t);
            }
            continue;
        }
        if x.body != 0 {
            if g.in_core(x.module) && g.name(x.name) == "const_eval_select" {
                x.intr = intr::CHOOSE;
            }
            if g.in_core(x.module) && own != NONE && x.module != own {
                let t = g.names.get(own, x.name).val;
                if dk(t) == d::FN && g.fns[di(t)].body != 0 {
                    g.names.at(x.module, x.name).mean(1, t);
                }
            }
            continue;
        }
        if !g.in_core(x.module) && !crate::inside() {
            g.owned.store(true, Relaxed);
            // The other gates are looked at later.
            if !g.feature("intrinsics") {
                let at = (1..x.sig)
                    .rev()
                    .find(|q| g.tok(*q) & 63 == k::IDENT && g.name(g.tok(*q) >> 6) == "rustc_intrinsic")
                    .unwrap_or(x.sig);
                fail(
                    at,
                    "the `rustc_intrinsic` attribute is used to declare intrinsics as function items: it needs \
                    `#![feature(intrinsics)]`",
                );
            }
            let n = g.name(x.name);
            let Some(l) = include_str!("intrinsics.txt").lines().find(|l| l.split(' ').any(|w| w == n)) else {
                fail(x.sig, format!("unrecognized intrinsic function: `{n}`"))
            };
            let (a, b) = (&l[..5], look(x));
            if a[1..3] != b[1..3] {
                fail(
                    x.sig,
                    format!(
                        "intrinsic has wrong number of generic parameters: found {} and {}, expected {} and {}",
                        &b[1..2],
                        &b[2..3],
                        &a[1..2],
                        &a[2..3]
                    ),
                );
            }
            if a != b {
                fail(x.sig, format!("intrinsic `{n}` has another signature in core"));
            }
        }
        // Nothing for the linker.
        (x.import, x.cabi) = (attr::OWN, false);
        if x.intr == 0 {
            x.intr = match g.name(x.name) {
                "in_const" => intr::CONSTS,
                "number_of" => intr::NUMBER,
                "lanes_of" => intr::LANES,
                _ => intr::OTHER,
            };
        }
        let m = if !g.in_core(x.module) && !crate::inside() {
            *g.intrm
        } else {
            own
        };
        if m == NONE {
            continue;
        }
        let mut t = g.names.get(m, x.name).val;
        // The other module of ours, lib/simd.rs.
        if t == 0 && g.name(x.name).starts_with("simd_") {
            if let Some(m) = g
                .syms
                .find("simd_")
                .map(|s| g.names.get(*g.root, s).ty)
                .filter(|m| dk(*m) == d::MOD)
            {
                t = g.names.get(di(m) as u32, x.name).val;
            }
        }
        // Its types say more here: see `intr::TWIN`.
        if dk(t) == d::FN && g.fns[di(t)].body != 0 && !g.in_core(x.module) && crate::inside() {
            x.konst |= g.fns[di(t)].konst;
            (x.intr, x.import) = (intr::TWIN, attr::OWN | di(t) as u32);
            continue;
        }
        if dk(t) == d::FN && g.fns[di(t)].body != 0 {
            g.names.at(x.module, x.name).mean(1, t);
        }
    }
}
/// Is `name!` at `q` a call? Among the arguments of a macro it may be a mere word, before a fragment for instance:
/// `fill!(slice! $t)`.
pub fn called(g: &G, q: u32) -> bool {
    matches!(g.tok(call_group(g, q)) & 63, k::LP | k::LB | k::LC)
}
/// May the call of the macro named at `q` make items, going by its name or its arguments?
fn hot(g: &G, q: u32) -> bool {
    // All at once: every call in every body is read here.
    let tells = |q: u32| {
        let t = g.tok(q);
        g.item_kw(q) || matches!(t & 63, k::MACID | k::IDENT) && g.mac.makes(t >> 6)
    };
    let o = call_group(g, q);
    called(g, q) && (named(g, q) || (o..o + (g.tok(o) >> 6)).any(tells))
}
/// Is the name of a macro that makes items an argument of the call at `q`? In `each_code!(kinds)` it is `each_code`
/// that calls `kinds`.
fn given_maker(g: &G, q: u32) -> bool {
    let open = call_group(g, q);
    (open..open + (g.tok(open) >> 6)).any(|q| g.tok(q) & 63 == k::IDENT && g.mac.makes(g.tok(q) >> 6))
}
fn named(g: &G, q: u32) -> bool {
    let t = g.tok(q);
    t & 63 == k::MACID && g.mac.makes(t >> 6)
}
/// The bracket after the name of a macro at `q`, and that of a new one for `macro_rules`.
pub fn call_group(g: &G, q: u32) -> u32 {
    q + 2 + (g.tok(q + 2) & 63 == k::IDENT) as u32
}
/// Where the call `m!(..)` of a macro at `q` ends.
pub fn past_call(g: &G, q: u32) -> u32 {
    let o = call_group(g, q);
    o + 1
        + if matches!(g.tok(o) & 63, k::LP | k::LB | k::LC) {
            g.tok(o) >> 6
        } else {
            0
        }
}
/// Is `unsafe extern "C" fn(..)` at `q`, a type?
fn fn_type(g: &G, mut q: u32) -> bool {
    while matches!(g.tok(q), x if x == kw(s::UNSAFE) || x == kw(s::EXTERN) || x & 63 == k::STR) {
        q += 1;
    }
    g.tok(q) == kw(s::FN) && g.tok(q + 1) & 63 == k::LP
}
/// Which macros of the file at `p..end`, that another one has asked for, make items?
#[cold]
fn late_macros(g: &G, p: u32, end: u32) {
    let mut l: Vec<u32> = (p..end)
        .filter(|q| g.tok(*q) == tok(k::MACID, s::MACRO_RULES) && g.tok(q + 2) & 63 == k::IDENT)
        .collect();
    loop {
        let n = l.len();
        l.retain(|q| {
            let (sym, o) = (g.tok(q + 2) >> 6, call_group(g, *q));
            if g.mac.makes(sym) {
                return false;
            }
            let yes = opens(g.tok(o)) && (o..o + (g.tok(o) >> 6)).any(|q| g.item_kw(q) || named(g, q));
            if yes {
                g.mac.more.lock().unwrap().push(sym);
                g.mac.grown.store(true, Relaxed);
            }
            !yes
        });
        if l.len() == n {
            break;
        }
    }
}
/// Is there a `$name` in the rules `a..b` that they do not declare?
#[cold]
fn lends(g: &G, a: u32, b: u32) -> bool {
    let dollar = |q: u32| g.tok(q) == crate::lex::odd::DOLLAR && g.tok(q + 1) & 63 == k::IDENT;
    let own: Vec<u32> = tokens(g, a, b)
        .filter(|q| dollar(*q) && g.tok(q + 2) == k::COLON)
        .map(|q| g.tok(q + 1))
        .collect();
    tokens(g, a, b).any(|q| {
        dollar(q) && g.tok(q + 2) != k::COLON && g.tok(q + 1) != tok(k::IDENT, s::CRATE) && !own.contains(&g.tok(q + 1))
    })
}
/// The tokens from `p` to `end`, without the unused room between the chunks of the lexer. That is several times as much
/// as there are tokens, and each page of it that is read has to be made.
fn tokens(g: &G, mut p: u32, end: u32) -> impl Iterator<Item = u32> + '_ {
    std::iter::from_fn(move || {
        if p < end && g.tok(p) & 63 == k::GAP {
            p += g.tok(p) >> 6;
        }
        (p < end).then(|| {
            p += 1;
            p - 1
        })
    })
}
/// Each `macro_rules` within brackets in what `chunks` are of. The lexer has noted them, as they are rare: to look for
/// them is a loop over all tokens, on one thread.
fn rules_at(g: &G, chunks: &[Chunk]) -> Vec<u32> {
    let is = |q: u32| g.tok(q) == tok(k::MACID, s::MACRO_RULES);
    let inside = |q: u32| chunks.iter().any(|c| c.args.is_some_and(|a| (c.from.0..a.0).contains(&q)));
    let mut l: Vec<u32> = g
        .syms
        .spots
        .lock()
        .unwrap()
        .iter()
        .filter_map(|p| u32::try_from(p.checked_sub(g.toks as usize)? / 4).ok())
        .filter(|q| inside(*q) && is(*q))
        .collect();
    l.sort_unstable();
    l.dedup();
    if cfg!(debug_assertions) {
        for (mut p, a) in chunks.iter().filter_map(|c| Some((c.from.0, c.args?))) {
            while p < a.0 {
                if opens(g.tok(p)) {
                    for q in tokens(g, p + 1, p + (g.tok(p) >> 6)) {
                        assert!(
                            !is(q) || !inside(q) || l.binary_search(&q).is_ok(),
                            "a `macro_rules` that was not noted"
                        );
                    }
                    p += g.tok(p) >> 6;
                }
                p += if g.tok(p) & 63 == k::GAP { g.tok(p) >> 6 } else { 1 };
            }
        }
    }
    l
}
/// Calls in bodies of macros that make items: what is around them must wait until macros are known. That is rare, so
/// the walk of a chunk does not look at calls; here the chunks with some are walked once more.
fn in_bodies(g: &G, chunks: &mut [Chunk]) {
    let mut names = vec![false; g.syms.count()];
    let mut any = false;
    // A `macro_rules!` that its crate keeps to itself is not meant here; a `macro` may be, by its path.
    for m in (0..g.base.macs as usize).map(|i| &g.mac.defs[i]) {
        if m.items && (m.exported || g.core.0 == 0 || m.path) {
            names[m.name as usize] = true;
            any = true;
        }
    }
    for x in g.mac.renamed.iter() {
        names[x.0 as usize] = true;
        any = true;
    }
    // The expression in such a file may be a block with items.
    if g.syms.includes.load(Relaxed) {
        names[s::INCLUDE as usize] = true;
        any = true;
    }
    // Those in bodies are not known by more than their tokens.
    let mut local = vec![];
    let decl_macro = g.mac.feats.load(Relaxed) & DECL != 0;
    if g.syms.rules.load(Relaxed) {
        for q in rules_at(g, chunks) {
            let o = call_group(g, q);
            if g.tok(q + 2) & 63 == k::IDENT && opens(g.tok(o)) {
                local.push((g.tok(q + 2) >> 6, o, o + (g.tok(o) >> 6)));
            }
        }
    }
    if decl_macro {
        for (mut p, a) in chunks.iter().filter_map(|c| Some((c.from.0, c.args?))) {
            while p < a.0 {
                if opens(g.tok(p)) {
                    for q in tokens(g, p + 1, p + (g.tok(p) >> 6)) {
                        if g.tok(q) == kw(s::MACRO) && g.tok(q + 1) & 63 == k::IDENT {
                            local.push((g.tok(q + 1) >> 6, q + 2, g.skip_item(q)));
                        }
                    }
                    p += g.tok(p) >> 6;
                }
                p += if g.tok(p) & 63 == k::GAP { g.tok(p) >> 6 } else { 1 };
            }
        }
    }
    // Calls between items, and impls that are holes, wait anyway.
    let mut holes: Vec<(u32, u32)> = vec![];
    for h in chunks.iter().flat_map(|c| &c.pieces).filter_map(|p| p.hole.as_ref()) {
        let mut q = h.p;
        while g.tok(q) == k::HASH {
            q += (g.tok(q + 1) >> 6) + 2;
        }
        holes.push((
            h.p,
            if at_mac(g, q) {
                while g.tok(q) & 63 != k::MACID {
                    q += 1;
                }
                let o = call_group(g, q);
                o + (g.tok(o) >> 6)
            } else {
                g.skip_item(q)
            },
        ));
    }
    holes.sort_unstable();
    // The arguments of one have `mod a;`: the macros in that file are not known yet. Any that is called and not known
    // may be one of them. So may one that a macro of another kind makes.
    if *g.mac.procs && !holes.is_empty()
        || holes.iter().any(|h| {
            tokens(g, h.0, h.1)
                .any(|q| g.tok(q) == kw(s::MOD) && g.tok(q + 1) & 63 == k::IDENT && g.tok(q + 2) == k::SEMI)
        })
    {
        let mut known = vec![false; names.len()];
        let mut guess = vec![false; names.len()];
        for n in (0..g.base.macs as usize)
            .map(|i| g.mac.defs[i].name)
            .chain(local.iter().map(|l| l.0))
            .chain(chunks.iter().flat_map(|c| {
                c.marks
                    .iter()
                    .filter_map(|m| if let Mark::Macro(m, _) = m { Some(m.name) } else { None })
                    .chain(c.pieces.iter().flat_map(|p| p.macros.iter().map(|m| m.0.name)))
            }))
        {
            known[n as usize] = true;
        }
        known[s::MACRO_RULES as usize] = true;
        let mut may_be = |name: u32| {
            let n = name as usize;
            if !known[n] {
                guess[n] |= !names[n];
                names[n] = true;
                any = true;
            }
        };
        // `$name!(..)` in the rules of one: any name that a call of it has may be that of such a macro.
        let calls_named = |a: u32, b: u32| {
            tokens(g, a, b).any(|q| g.tok(q) == crate::lex::odd::DOLLAR && g.tok(q + 1) & 63 == k::MACID)
        };
        let callers: Vec<u32> = local
            .iter()
            .filter(|l| calls_named(l.1, l.2))
            .map(|l| l.0)
            .chain(
                chunks
                    .iter()
                    .flat_map(|c| &c.marks)
                    .filter_map(|m| if let Mark::Macro(m, _) = m { Some(m) } else { None })
                    .filter(|m| m.calls_named)
                    .map(|m| m.name),
            )
            .collect();
        for q in chunks.iter().filter_map(|c| Some(tokens(g, c.from.0, c.args?.0))).flatten() {
            let t = g.tok(q);
            if t & 63 != k::MACID {
                continue;
            }
            may_be(t >> 6);
            if callers.contains(&(t >> 6)) {
                let o = call_group(g, q);
                if opens(g.tok(o)) {
                    tokens(g, o + 1, o + (g.tok(o) >> 6))
                        .filter(|q| g.tok(*q) & 63 == k::IDENT)
                        .for_each(|q| may_be(g.tok(q) >> 6));
                }
            }
        }
        *g.mac.guess.get_mut() = guess;
    }
    let mut renamed = vec![];
    loop {
        let mut more = false;
        for m in chunks.iter().flat_map(|c| {
            c.marks
                .iter()
                .filter_map(|m| if let Mark::Macro(m, _) = m { Some(m) } else { None })
                .chain(c.pieces.iter().flat_map(|p| p.macros.iter().map(|m| &m.0)))
        }) {
            if !names[m.name as usize] && m.makes_items(&names) {
                names[m.name as usize] = true;
                more = true;
            }
        }
        for l in &local {
            if !names[l.0 as usize]
                && (tokens(g, l.1, l.2)
                    .any(|q| g.item_kw(q) || g.tok(q) & 63 == k::MACID && names[(g.tok(q) >> 6) as usize])
                    || any && lends(g, l.1, l.2))
            {
                names[l.0 as usize] = true;
                more = true;
            }
        }
        if any || more {
            for i in chunks.iter().flat_map(|c| &c.pieces).flat_map(|p| &p.imports) {
                if i.name != i.sym && names[i.sym as usize] && !std::mem::replace(&mut names[i.name as usize], true) {
                    more = true;
                    if i.vis == AT {
                        renamed.push((i.name, *g.root));
                    }
                }
            }
        }
        if !more {
            break;
        }
        any = true;
    }
    if !renamed.is_empty() {
        g.mac.renamed.get_mut().append(&mut renamed);
    }
    if any {
        *g.mac.covers.get_mut() = chunks
            .iter()
            .flat_map(|c| &c.pieces)
            .flat_map(|p| &p.imports)
            .map(|i| i.name)
            .filter(|n| names.get(*n as usize) == Some(&true))
            .collect();
    }
    // `macro_rules! $name` in the rules of one: what its calls name may be a macro that makes items.
    let namer = |o: u32| {
        tokens(g, o, o + (g.tok(o) >> 6))
            .any(|q| g.tok(q) == tok(k::MACID, s::MACRO_RULES) && g.tok(q + 2) == crate::lex::odd::DOLLAR)
    };
    let made: Vec<u32> = if !any {
        vec![]
    } else {
        local
            .iter()
            .filter(|l| namer(l.1))
            .map(|l| l.0)
            .chain(
                chunks
                    .iter()
                    .flat_map(|c| &c.marks)
                    .filter_map(|m| if let Mark::Macro(m, _) = m { Some(m) } else { None })
                    .filter(|m| m.rules() && namer(m.open))
                    .map(|m| m.name),
            )
            .collect()
    };
    if !made.is_empty() {
        for c in chunks.iter() {
            let Some(a) = c.args else { continue };
            for q in tokens(g, c.from.0, a.0) {
                let t = g.tok(q);
                if t & 63 == k::MACID && made.contains(&(t >> 6)) && names[(t >> 6) as usize] {
                    let o = call_group(g, q);
                    if opens(g.tok(o)) {
                        for q in o..o + (g.tok(o) >> 6) {
                            if g.tok(q) & 63 == k::IDENT {
                                names[(g.tok(q) >> 6) as usize] = true;
                            }
                        }
                    }
                }
            }
        }
    }
    let calls = chunks.iter().any(|c| !c.calls.is_empty());
    if !any && !calls {
        return;
    }
    *g.mac.items.get_mut() = names;
    for i in 0..chunks.len() {
        let Some(a) = &chunks[i].args else { continue };
        let p = chunks[i].from.0;
        let mut l: Vec<u32> = chunks
            .iter()
            .filter(|c| c.from.0 == p)
            .flat_map(|c| c.calls.iter().copied())
            .collect();
        if any {
            // Few blocks have a call at all.
            const N: u32 = 32;
            let mut q = p;
            while q < a.0 {
                let e = (q + N).min(a.0);
                if g.toks_at(q, e)
                    .iter()
                    .fold(false, |r, t| r | (t & 63 == k::MACID) | (t & 63 == k::GAP))
                {
                    l.extend(tokens(g, q, e).filter(|q| {
                        g.tok(*q) & 63 == k::MACID && called(g, *q) && (named(g, *q) || given_maker(g, *q))
                    }));
                    if let Some(p) = (q..e).find(|p| g.tok(*p) & 63 == k::GAP) {
                        q = p + (g.tok(p) >> 6);
                        continue;
                    }
                }
                q = e;
            }
        }
        l.retain(|q| {
            let i = holes.partition_point(|h| h.0 <= *q);
            i == 0 || holes[i - 1].1 <= *q
        });
        if l.is_empty() {
            continue;
        }
        l.sort_unstable();
        let a = chunks[i].args.take().unwrap();
        let mut new = walk1(g, p, a.0, a.1, l);
        for c in chunks.iter_mut().filter(|c| c.from.0 == p) {
            let n = &mut new[c.from.1 as usize];
            // There may be more modules now, so what counts them is new too.
            (c.mods, c.end, c.paths, c.marks, c.pieces) = (
                std::mem::take(&mut n.mods),
                n.end,
                std::mem::take(&mut n.paths),
                std::mem::take(&mut n.marks),
                std::mem::take(&mut n.pieces),
            );
            if c.unnamed {
                c.unname();
            }
        }
    }
}
/// The macros that the crate with this root offers: `MACSYM` | name, what it is, and how far from the root.
pub fn macros_of(g: &G, root: u32) -> Vec<(u32, Def, usize)> {
    // Its root, and what that hands on by `pub use m::*`: a name nearer to the root counts.
    let mut mods = vec![root];
    let mut i = 0;
    while i < mods.len() {
        let mut n = g.modules[mods[i] as usize].globs;
        while n != 0 {
            let b = g.globs[n as usize - 1];
            if b.vis == 0 && dk(b.target) == d::MOD && !mods.contains(&(di(b.target) as u32)) {
                mods.push(di(b.target) as u32);
            }
            n = b.next;
        }
        i += 1;
    }
    let mut l = vec![];
    g.names.each(|e| {
        let sym = e.key as u32 - 1;
        if sym & (EXT | SCOPE | MACSYM) != MACSYM || e.tvis != 0 {
            return;
        }
        if let Some(i) = mods.iter().position(|m| *m == (e.key >> 32) as u32) {
            l.push((sym, e.ty, i));
        }
    });
    l.sort_unstable_by_key(|x| (x.0, x.2));
    l.dedup_by_key(|x| x.0);
    l
}
/// Enters the macros of a `#[macro_use] extern crate`, see `Mark::Uses`.
fn macro_uses(g: &G, (sym, first, start): (u32, u32, u32)) {
    let x = g.outside(*g.root, sym);
    if x == 0 {
        return;
    }
    let mut l = macros_of(g, di(x) as u32);
    // `#[macro_use(a, b)]` takes these only.
    if let Some(only) = attr::uses(g, first, start) {
        if let Some(q) = only.iter().find(|q| !l.iter().any(|x| x.0 == MACSYM | g.tok(**q) >> 6)) {
            fail(*q, "imported macro not found");
        }
        l.retain(|x| only.iter().any(|q| x.0 == MACSYM | g.tok(*q) >> 6));
    }
    g.names.get_mut().reserve(l.len());
    for (s, x, _) in l {
        g.names.set(*g.root, EXT | s, 0, x);
    }
    *g.mac.uses.get_mut() = true;
}
fn export(g: &G, name: u32, id: u32, at: u32) {
    g.names.get_mut().reserve(1);
    g.mac.paths.set(name as usize, 1);
    if !g.names.at(*g.root, MACSYM | name).define(0, mkdef(d::MACRO, id), 0) {
        let open = g.mac_of(id as usize).open;
        fail(if open == 0 { at } else { open - 1 }, format!("the name `{}` is defined multiple times", g.name(name)));
    }
}

/// Goes through definitions and calls of macros in the order of the source, which gives the textual scope of each call,
/// and fills the holes: those that may define macros at once, the others in parallel afterwards. That is a guess. If
/// one of the others does define a macro, all are done one after the other.
fn scopes(g: &G, chunks: &[Chunk], mods: &[Mods], threads: usize) -> Vec<Vec<Piece>> {
    let mut ids: Vec<u32> = vec![];
    for m in chunks.iter().flat_map(|c| &c.marks) {
        if let Mark::Macro(m, _) = m {
            ids.push(g.mac.add(m));
        }
    }
    for (c, md) in chunks.iter().zip(mods) {
        for p in &c.pieces {
            decls(g, p, md);
        }
    }
    for serial in [false, true] {
        let mut sc = Scope::default();
        let mut c = Collect::new(g, 0, 0, Some(Box::new(X::new(g))));
        let (mut holes, mut found, mut exports, mut id, mut order) = (vec![], vec![], vec![], ids.iter(), 0);
        // Names of macros that make macros, as far as that shows in their rules.
        let mut makes = vec![false; g.syms.count()];
        let mut known = makes.clone();
        for (ch, md) in chunks.iter().zip(mods) {
            let mut hole = ch.pieces.iter().filter_map(|p| p.hole.as_ref());
            for m in &ch.marks {
                order += 1;
                match m {
                    Mark::Open(used) => sc.enter(*used),
                    Mark::Start(p, used) => sc.start(*p, *used),
                    Mark::Close(p) => sc.leave(*p),
                    Mark::Uses(..) => {}
                    Mark::Macro(m, after) => {
                        let id = *id.next().unwrap();
                        m.order.store(order, Relaxed);
                        makes[m.name as usize] = m.makes(&makes);
                        known[m.name as usize] = true;
                        if m.exported {
                            export(g, m.name, id, *after);
                            exports.push(m.name);
                        }
                        sc.define(g, m.name, id, *after);
                    }
                    Mark::Hole => {
                        let h = hole.next().unwrap();
                        let h = Hole { m: md.get(g, h.m, 0), scope: sc.head, order, ..*h };
                        let mut q = h.p;
                        let at = at_mac(g, q);
                        while at && g.tok(q) & 63 != k::MACID {
                            q += 1;
                        }
                        if at && (serial || h.rules || makes[(g.tok(q) >> 6) as usize]) {
                            let r = c.fill(&h);
                            for &(name, id, at) in &r.exports {
                                export(g, name, id, at);
                                exports.push(name);
                            }
                            for u in &r.uses {
                                macro_uses(g, *u);
                            }
                            sc.log.extend(&r.log);
                            sc.head = r.head;
                            found.push(Some(r));
                        } else {
                            let mut h = h;
                            // Perhaps an import names it.
                            if !at && *g.mac.procs
                                || at
                                    && (q != h.p
                                        || !known[(g.tok(q) >> 6) as usize]
                                            && g.names.get(crate::mac::CORE, MACSYM | g.tok(q) >> 6).ty == 0)
                            {
                                sc.wait(g, h.p);
                                (h.scope, h.own) = (sc.head, true);
                            }
                            holes.push(h);
                            found.push(None);
                        }
                    }
                }
            }
        }
        let rest = expand(g, &holes, threads);
        if !serial
            && rest.iter().find_map(|r| match r {
                Err(_) => Some(false),
                Ok(r) if r.leaks => Some(true),
                _ => None,
            }) == Some(true)
        {
            for n in exports {
                g.names.set(*g.root, MACSYM | n, 0, 0);
            }
            continue;
        }
        for (h, r) in holes.iter().zip(&rest) {
            if let Ok(r) = r {
                link(g, h, r);
            }
        }
        let mut rest = rest.into_iter();
        let log = g.mac.log.get_mut();
        log.append(&mut sc.log);
        return found
            .into_iter()
            .map(|r| {
                r.unwrap_or_else(|| {
                    let r = rest.next().unwrap().unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)));
                    log.extend(&r.log);
                    r
                })
            })
            .map(|r| {
                g.mac.made.get_mut().extend(r.made);
                r.pieces
            })
            .collect();
    }
    unreachable!()
}

/// Enters the `macro`s of a piece.
fn decls(g: &G, p: &Piece, mods: &Mods) {
    for &(m, at, vis, tok) in &p.macros {
        let at = mods.get(g, at, 0);
        let vis = mods.get(g, vis, at);
        if m.at.load(Relaxed) != GLOBAL {
            m.at.store(HYGIENIC + at, Relaxed);
            *g.mac.decls.get_mut() = true;
        }
        g.names.get_mut().reserve(1);
        g.mac.paths.set(m.name as usize, 1);
        if !g.names.at(at, MACSYM | m.name).define(0, mkdef(d::MACRO, g.mac.add(m)), vis) {
            fail(tok, format!("the name `{}` is defined multiple times", g.name(m.name)));
        }
    }
}
/// Gives the items of `list`, pairs of a chunk and a piece, their numbers and enters them in the tables. Returns the
/// holes left.
fn enter(g: &G, list: &[(usize, Piece)], mods: &[Mods], threads: usize) -> Vec<Hole> {
    if list.iter().any(|p| !p.1.cuts.is_empty()) {
        g.mac.cut.lock().unwrap().extend(list.iter().flat_map(|p| &p.1.cuts));
    }
    if list.is_empty() {
        return vec![];
    }
    let mut b = Base {
        fns: g.fns.len() as u32,
        consts: g.consts.len() as u32,
        adts: g.adts.len() as u32,
        ty: g.tys.len() as u32,
        variants: g.variants.len() as u32,
        aliases: g.aliases.len() as u32,
        traits: g.traits.len() as u32,
        atys: g.atys.len() as u32,
        titems: g.titems.len() as u32,
        impls: g.impls.len() as u32,
        timpls: g.timpls.len() as u32,
        assoc: g.assoc.len() as u32,
        imports: g.imports.len() as u32,
        steps: g.steps.len() as u32,
    };
    let (mut names, t0) = (0, b.titems);
    let bases: Vec<Base> = list
        .iter()
        .map(|(_, p)| {
            let r = b;
            b.fns += p.fns.len() as u32;
            b.consts += p.consts.len() as u32;
            b.adts += p.adts.len() as u32;
            b.ty += p.adts.len() as u32;
            b.variants += p.variants.len() as u32;
            b.aliases += p.aliases.len() as u32;
            b.traits += p.traits.len() as u32;
            b.atys += p.atys.len() as u32;
            b.titems += p.titems.len() as u32;
            b.impls += p.impls.len() as u32;
            b.timpls += p.ntimpls;
            b.assoc += p.assoc.len() as u32;
            b.imports += p.imports.len() as u32;
            b.steps += p.steps.len() as u32;
            // All that will ever be entered for these items, here, by imports (without the scopes of traits), and by
            // impls.
            if p.hc {
                *g.hc.get_mut() = true;
            }
            names += p.names.len()
                + p.traits.len()
                + p.variants.len()
                + p.titems.len()
                + p.imports.len()
                + p.xcrates
                + (p.inh + p.ntimpls) as usize;
            r
        })
        .collect();
    // Those of the chunks are known since `scopes`.
    for (_, p) in list.iter().filter(|p| p.0 + 1 == mods.len()) {
        let md = &mods[mods.len() - 1];
        decls(g, p, md);
        if *g.mac.decls {
            let own = p
                .names
                .iter()
                .map(|x| (x.m, x.sym, x.tok))
                .chain(
                    p.imports
                        .iter()
                        .map(|x| (x.module, if x.flags & GLOB != 0 { 0 } else { x.name }, x.tok)),
                )
                .chain(p.macros.iter().map(|x| (x.1, x.0.name, x.3)));
            for (m, sym, tok) in own {
                if tok != NONE && g.site(tok, NONE) != NONE {
                    g.mac.own.get_mut().insert((md.get(g, m, 0), sym));
                }
            }
        }
    }
    let slots = g.names.get_mut().reserve(names);
    let mem = [
        g.fns.lengthen(b.fns as usize),
        g.consts.lengthen(b.consts as usize),
        g.adts.lengthen(b.adts as usize),
        g.tys.lengthen(b.ty as usize),
        g.variants.lengthen(b.variants as usize),
        g.aliases.lengthen(b.aliases as usize),
        g.traits.lengthen(b.traits as usize),
        g.atys.lengthen(b.atys as usize),
        g.titems.lengthen(b.titems as usize),
        g.impls.lengthen(b.impls as usize),
        g.timpls.lengthen(b.timpls as usize),
        g.assoc.lengthen(b.assoc as usize),
        g.imports.lengthen(b.imports as usize),
        g.steps.lengthen(b.steps as usize),
        slots,
    ];
    if b.ty >= LOCAL - 1 {
        fail(0, "too many types");
    }
    let threads = threads.min(names / 256 + 1);
    all_used(threads, &mem);
    let r = par::map(threads, list.len(), |_| (), |_, i| guard(|| put(g, &list[i].1, &bases[i], &mods[list[i].0])));
    let bad: Vec<(u32, u32)> = r
        .into_iter()
        .flat_map(|r| r.unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e))))
        .collect();
    if !bad.is_empty() {
        twice(g, list, &bases, mods, &bad);
    }
    if g.core.0 == *g.root {
        adopt(g, bases[0].traits, t0);
    }
    intrinsics(g);
    // The lists of trait items by name.
    for i in t0..b.titems {
        g.list_item(g.titems[i as usize].next, i);
    }
    list.iter()
        .filter_map(|p| p.1.hole.filter(|_| p.0 + 1 == mods.len()).map(|h| Hole { order: NONE, ..h }))
        .collect()
}
/// Traits of core that the compiler knows by a fixed number take that, with all that belongs to them. What was entered
/// under their own number stays unused. From trait `i0` and trait item `t0` on, whose `next` is still the name.
fn adopt(g: &G, i0: u32, t0: u32) {
    for i in i0..g.traits.len() as u32 {
        let t = g.traits[i as usize];
        // Asked about like an auto trait: see `G::auto`.
        if t.is(La::TSIZED) || g.innate(i).is_some() {
            g.traits.at(i as usize).auto = true;
        }
        let Some(&(_, to)) = ADOPTED.iter().find(|x| x.0 as u8 + 1 == t.lang) else {
            continue;
        };
        let e = g.names.get(t.module, t.name);
        if e.ty == mkdef(d::TRAIT, i) {
            g.names.set(t.module, t.name, 0, mkdef(d::TRAIT, to));
        }
        g.traits.set(to as usize, Trait { lang: 0, ..t });
        g.traits
            .set(i as usize, Trait { lang: 0, nf: 0, nc: 0, nt: 0, ns: 0, na: 0, nb: 0, state: 2, ..t });
        for f in t.f0..t.f0 + t.nf {
            g.fns.at(f as usize).tr -= i - to;
        }
        for a in t.t0..t.t0 + t.nt {
            g.atys.at(a as usize).tr = to;
        }
        g.names.get_mut().reserve(t.nf as usize + t.nt as usize);
        // `Output` has a fixed number too.
        if to == FNONCE {
            let a = g.atys[t.t0 as usize];
            g.atys.set(OUTPUT as usize, a);
            g.traits.at(to as usize).t0 = OUTPUT;
        }
        if to == CLONE {
            g.tsym.set(s::FCLONE as usize, 0);
        }
        for k in t0..g.titems.len() as u32 {
            let x = g.titems.at(k as usize);
            if x.tr != i {
                continue;
            }
            x.tr = to;
            if to == FNONCE && dk(x.def) == d::ATYPE {
                x.def = mkdef(d::ATYPE, OUTPUT);
            }
            g.names.set(TROWN | to, x.next, (dk(x.def) != d::ATYPE) as usize, x.def);
            // `drop` is only entered in programs where something has one, see `signatures`.
            if to == DROP {
                x.next = s::DERIVE;
            }
        }
    }
}
/// Copies a piece into the tables. Returns names (owner, symbol) that were taken.
fn put(g: &G, p: &Piece, b: &Base, mods: &Mods) -> Vec<(u32, u32)> {
    let mut bad = vec![];
    let staged = g.feat(crate::mac::STAGED);
    let md = |m: u32| mods.get(g, m, 0);
    // Items of a trait have its parameters, `Self` first.
    let of = |tr: u32| {
        if tr == 0 {
            (0, NONE, 0, 0)
        } else {
            let t = &p.traits[tr as usize - 1];
            (tr + b.traits, t::PARAM0, t.gt, t.np)
        }
    };
    for (i, x) in p.fns.iter().enumerate() {
        let c = x.tr & CDEF != 0;
        let (tr, self_ty, igt, _) =
            of(x.tr & !(CDEF | INNER | KONST | INTRF | UNSAFE | RUST | ASYNC | TRACKED | FEATF | WIN));
        let feat = x.tr & (FEATF | UNSAFE) == FEATF && x.body != 0;
        let has = |n| {
            let mut q = x.sig;
            while g.tok(q) != kw(s::FN) {
                q -= 1;
            }
            item_attr(g, q, n).is_some()
        };
        let new = staged && x.sig != 0 && (!has("stable") || has("rustc_const_unstable"));
        if feat && tr != 0 {
            fail(
                crate::attr::attr_of(g, x.sig - 1, "target_feature"),
                "cannot be applied to safe trait method: `#[target_feature(..)]`",
            );
        }
        g.fns.set(
            b.fns as usize + i,
            Func {
                name: x.name,
                module: md(x.module),
                self_ty,
                sig: x.sig,
                body: x.body,
                params: 0,
                nparams: 0,
                ret: 0,
                has_self: false,
                sized: false,
                cabi: c || tr == 0 && x.body == 0 && x.tr & RUST == 0,
                win: x.tr & WIN != 0,
                vari: false,
                unsaf: x.tr & UNSAFE != 0 || feat,
                feat,
                asyn: x.tr & ASYNC != 0,
                inner: x.tr & INNER != 0,
                konst: x.tr & KONST != 0,
                track: x.tr & TRACKED != 0,
                anon: false,
                opaques: 0,
                imp: 0,
                forever: false,
                still: false,
                gives: false,
                inl: x.inl | if new { NEWFN } else { 0 },
                intr: if x.tr & INTRF != 0 {
                    INTRINSICS.iter().position(|n| *n == g.name(x.name)).map_or(0, |i| i as u8 + 1)
                } else {
                    0
                },
                import: 0,
                igt,
                gt: x.gt,
                tr,
                b0: 0,
                nb: 0,
                nig: 0,
                nib: 0,
                np: 0,
                vis: 0,
            },
        );
    }
    let bare = |x: &Fun| x.tr & (INTRF | CDEF) == INTRF;
    if p.fns.iter().any(bare) {
        g.bare
            .lock()
            .unwrap()
            .extend((0..p.fns.len()).filter(|&i| bare(&p.fns[i])).map(|i| b.fns + i as u32));
    }
    if !p.exports.is_empty() {
        let early = |x: &(u32, u32)| (attr::FIRST..attr::HANDLER).contains(&x.1) || x.1 & 15 << 28 == attr::SECTION;
        g.firsts.lock().unwrap().extend(
            p.exports
                .iter()
                .filter(|x| early(x))
                .map(|x| ((x.0 & !attr::OWN) + b.consts, x.1)),
        );
        g.exports.lock().unwrap().extend(
            p.exports
                .iter()
                .filter(|x| !early(x) && !attr::llvm(g, **x, b.fns))
                .map(|x| (x.0 + if x.0 & attr::OWN != 0 { b.consts } else { b.fns }, x.1)),
        );
    }
    for (i, x) in p.consts.iter().enumerate() {
        let (tr, self_ty, igt, np) = of(x.tr);
        g.consts.set(
            b.consts as usize + i,
            Konst {
                name: x.name,
                module: md(x.module),
                self_ty,
                tok: x.tok,
                import: if x.kind & 4 != 0 { attr::EXT } else { 0 },
                ty: NONE,
                state: 0,
                kind: x.kind & 3,
                unsaf: x.kind & 3 == 2 || x.kind & 12 == 4,
                val: (x.kind & (WEAK | 4) == WEAK | 4) as i64,
                obj: 0,
                scalar: false,
                holds: 0,
                igt,
                tr,
                np,
                b0: 0,
                nb: 0,
                vis: 0,
                tls: x.kind & (WEAK | 4) == WEAK,
            },
        );
    }
    for (i, x) in p.adts.iter().enumerate() {
        let (id, ty) = (b.adts + i as u32, b.ty + i as u32);
        let m = md(x.module);
        let vis = mods.get(g, x.vis, m);
        g.adts
            .set(id as usize, Adt { module: m, ty, variants: x.variants + b.variants, vis, ..*x });
        g.new_adt(ty, id, x.is_enum(), vis);
        if matches!(x.kind, 1 | 2) {
            g.mark(x.name, 1);
        }
    }
    for (i, x) in p.variants.iter().enumerate() {
        g.variants.set(b.variants as usize + i, Variant { adt: x.adt + b.adts, ..*x });
        if matches!(x.kind, 1 | 2) {
            g.mark(x.name, 1);
        }
        if !g
            .names
            .at(TYOWN | b.ty + x.adt, x.name)
            .define(1, mkdef(d::VARIANT, b.variants + i as u32), 0)
        {
            bad.push((TYOWN | b.ty + x.adt, x.name));
        }
    }
    for (i, x) in p.aliases.iter().enumerate() {
        g.aliases.set(b.aliases as usize + i, Alias { module: md(x.module), ..*x });
    }
    for (i, x) in p.traits.iter().enumerate() {
        g.traits.set(
            b.traits as usize + i,
            Trait {
                module: md(x.module),
                f0: x.f0 + b.fns,
                c0: x.c0 + b.consts,
                t0: x.t0 + b.atys,
                ..*x
            },
        );
    }
    for (i, x) in p.atys.iter().enumerate() {
        g.atys.set(b.atys as usize + i, AType { tr: x.tr + b.traits, ..*x });
    }
    for (i, x) in p.titems.iter().enumerate() {
        let (def, tr) = (b.item(x.def) + if dk(x.def) == d::ATYPE { b.atys } else { 0 }, x.tr + b.traits);
        g.titems.set(b.titems as usize + i, TItem { def, tr, next: x.next, n: 0 });
        if !g.names.at(TROWN | tr, x.next).define((dk(def) != d::ATYPE) as usize, def, 0) {
            bad.push((TROWN | tr, x.next));
        }
    }
    for (i, x) in p.impls.iter().enumerate() {
        let module = md(x.module);
        for y in &p.assoc[x.items as usize..(x.items + x.n) as usize] {
            if dk(y.1) == d::FN {
                g.fns.at(di(b.item(y.1))).imp = g.base.impls + b.impls + i as u32 + 1;
            }
        }
        g.impls
            .set(b.impls as usize + i, Impl { module, items: x.items + b.assoc, id: x.id + b.timpls, ..*x });
        for j in x.items as usize..(x.items + x.n) as usize {
            let (n, y, v) = p.assoc[j];
            g.assoc
                .set(b.assoc as usize + j, (n, b.item(y), if v == x.module { module } else { mods.get(g, v, module) }));
        }
    }
    for x in &p.names {
        let n = b.name(g, mods, x);
        if dk(n.val) == d::CONST {
            g.mark(n.sym, 1);
        }
        let e = g.names.at(n.m, n.sym);
        let vis = if dk(n.val) == d::CTOR {
            ctor_vis(g, &g.adts[di(n.val)])
        } else {
            n.vis
        };
        if (n.ty != 0 && !e.define(0, n.ty, n.vis)) | (n.val != 0 && !e.define(1, n.val, vis)) {
            bad.push((n.m, n.sym));
        }
        if dk(n.ty) == d::TRAIT {
            g.names.at(n.m, SCOPE | di(n.ty) as u32).widen(g, 0, n.ty, n.vis);
        }
    }
    for (i, x) in p.steps.iter().enumerate() {
        g.steps
            .set(b.steps as usize + i, Step { up: if x.up != 0 { x.up + b.steps } else { 0 }, ..*x });
    }
    for (i, x) in p.imports.iter().enumerate() {
        let m = md(x.module);
        g.imports.set(
            b.imports as usize + i,
            Import {
                module: m,
                up: if x.up != 0 { x.up + b.steps } else { 0 },
                vis: mods.get(g, x.vis, m),
                ..*x
            },
        );
        // In the root, it is a name for all of the crate.
        if x.flags & XCRATE != 0 && m == *g.root && x.name != s::UNDERSCORE {
            if x.tok >= crate::load::X0 {
                shadows(g, x);
            }
            let t = if x.up == 0 { mkdef(d::MOD, m) } else { g.krate(m, x.sym) };
            if t != 0 {
                g.names.set(m, EXT | x.name, 0, t);
            }
        }
        if x.flags & GLOB == 0 && x.name != s::UNDERSCORE {
            let e = g.names.at(m, x.name);
            e.hold(0);
            if x.flags & TYPE_ONLY == 0 {
                e.hold(1);
            }
        }
    }
    bad
}
impl Base {
    /// The final number of a definition in a list of associated items; those of types are tokens.
    #[inline]
    fn item(&self, x: Def) -> Def {
        x + match dk(x) {
            d::FN => self.fns,
            d::CONST => self.consts,
            _ => 0,
        }
    }
    fn name(&self, g: &G, mods: &Mods, x: &Name) -> Name {
        let m = mods.get(g, x.m, 0);
        let ty = x.ty
            + match dk(x.ty) {
                d::MOD => mods.base,
                d::TYPE => self.ty,
                d::ALIAS => self.aliases,
                d::TRAIT => self.traits,
                _ => 0,
            };
        let val = x.val
            + match dk(x.val) {
                d::FN => self.fns,
                d::CONST => self.consts,
                d::CTOR => self.adts,
                _ => 0,
            };
        Name { m, ty, val, vis: mods.get(g, x.vis, m), ..*x }
    }
}
/// What `G::scribe` says of the name of the item at `q`, if it defines one that is no macro. A `use` counts if all of
/// it is of one context.
#[cold]
fn scribe_of(g: &G, mut q: u32) -> Option<u32> {
    while g.tok(q) == k::HASH {
        q += (g.tok(q + 1) >> 6) + 2;
    }
    if g.tok(q) == kw(s::PUB) {
        q += 1;
        if g.tok(q) & 63 == k::LP {
            q += (g.tok(q) >> 6) + 1;
        }
    }
    loop {
        let t = g.tok(q);
        if t & 63 == k::IDENT && t != tok(k::IDENT, s::AUTO) && t != UNI {
            return g.scribe(q);
        }
        if t == kw(s::USE) {
            let w = g.scribe(q)?;
            while g.tok(q) != k::SEMI {
                q += 1;
                if g.scribe(q) != Some(w) || g.tok(q) == kw(s::UNDERSCORE) {
                    return None;
                }
            }
            return Some(w);
        }
        if t == kw(s::UNDERSCORE)
            || t != UNI
                && t != tok(k::IDENT, s::AUTO)
                && t & 63 != k::STR
                && (t & 63 != k::KW || matches!(t >> 6, s::IMPL | s::MACRO | s::CRATE))
        {
            return None;
        }
        q += 1;
    }
}
/// Reports the first of the names in `bad` that is defined twice. Which of its definitions came first is not known:
/// that depended on the threads.
#[cold]
fn twice(g: &G, list: &[(usize, Piece)], bases: &[Base], mods: &[Mods], bad: &[(u32, u32)]) -> ! {
    let mut all: Vec<((u32, u32, usize), Def, u32)> = vec![];
    for ((c, p), b) in list.iter().zip(bases) {
        for x in &p.names {
            let n = b.name(g, &mods[*c], x);
            for (ns, x) in [n.ty, n.val].into_iter().enumerate() {
                if x != 0 {
                    all.push(((n.m, n.sym, ns), x, n.tok));
                }
            }
        }
        for i in 0..p.variants.len() as u32 {
            // The last such name that is not within brackets.
            let v = g.variants[(b.variants + i) as usize];
            let a = &g.adts[v.adt as usize];
            let (mut q, mut at) = (a.tok + 1, a.tok);
            while g.tok(q) & 63 != k::RC {
                let t = g.tok(q);
                if t == tok(k::IDENT, v.name) {
                    at = q;
                }
                q += if opens(t) { t >> 6 } else { 0 } + 1;
            }
            all.push(((TYOWN | a.ty, v.name, 1), mkdef(d::VARIANT, b.variants + i), at));
        }
        for x in &p.titems {
            let y = b.item(x.def) + if dk(x.def) == d::ATYPE { b.atys } else { 0 };
            all.push((
                (TROWN | x.tr + b.traits, x.next, (dk(y) != d::ATYPE) as usize),
                y,
                match dk(y) {
                    d::FN => g.fns[di(y)].sig,
                    d::CONST => g.consts[di(y)].tok,
                    _ => g.atys[di(y)].tok,
                } - 1,
            ));
        }
    }
    let mut worst = ((u32::MAX, "", u32::MAX), String::new(), 0);
    for &(o, sym) in bad {
        for ns in 0..2 {
            let l: Vec<_> = all.iter().filter(|x| x.0 == (o, sym, ns)).collect();
            let e = g.names.get(o, sym);
            // One from an earlier round stays.
            let old = !l.iter().any(|x| x.1 == if ns == 0 { e.ty } else { e.val });
            if let Some(x) = l.get(1 - old as usize) {
                let q = g.srcpos(x.2);
                worst = worst.min((g.order(q), format!("`{}` is defined multiple times", g.name(sym)), x.2));
            }
        }
    }
    if worst.1.is_empty() {
        let (o, sym) = bad[0];
        let q = all.iter().find(|x| (x.0 .0, x.0 .1) == (o, sym)).map_or(0, |x| x.2);
        fail(q, format!("`{}` is defined multiple times", g.name(sym)))
    }
    // rustc shows the whole head, with `pub`.
    fail(
        if g.tok(worst.2 - 1) & 63 == k::KW {
            crate::attr::head_of(g, worst.2)
        } else {
            worst.2
        },
        worst.1,
    )
}
