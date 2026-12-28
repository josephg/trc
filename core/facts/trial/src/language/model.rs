//! What engine and yardstick know of a crate: items with numbers, what stands in which scope, and views of both.
use super::syntax::*;
use derust_facts::{FactId, Question};
use std::sync::Arc;

/// 11 bits crate, 21 bits item within it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct ItemId(pub u32);
pub const NO_ITEM: ItemId = ItemId(u32::MAX);
impl ItemId {
    pub fn new(krate: usize, ix: usize) -> ItemId {
        assert!(krate < 2047 && ix < 1 << 21, "too many crates or items");
        ItemId((krate as u32) << 21 | ix as u32)
    }
    pub fn krate(self) -> usize {
        (self.0 >> 21) as usize
    }
    pub fn ix(self) -> usize {
        (self.0 & 0x1f_ffff) as usize
    }
}
/// An item, or something of an opaque crate: its last name and a hash of its whole path.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Def(u64);
impl Def {
    pub fn item(i: ItemId) -> Def {
        Def(i.0 as u64)
    }
    // 1 bit, 4 bits: how many names, 27 bits of hash, 32 bits: the last name
    pub fn ext_root(s: Sym, syms: &Symbols) -> Def {
        Def(1 << 63 | text_hash(0, syms.text(s)) >> 37 << 32 | s.0 as u64)
    }
    /// `None`: longer than any real path. `use x::x` could go on for ever otherwise.
    pub fn join(self, s: Sym, syms: &Symbols) -> Option<Def> {
        let deep = self.0 >> 59 & 15;
        (deep < 15).then(|| {
            Def(1 << 63
                | (deep + 1) << 59
                | text_hash(self.0 >> 32 & 0x7ff_ffff, syms.text(s)) >> 37 << 32
                | s.0 as u64)
        })
    }
    pub fn as_item(self) -> Option<ItemId> {
        (self.0 >> 63 == 0).then_some(ItemId(self.0 as u32))
    }
    pub fn as_ext(self) -> Option<(Sym, u32)> {
        (self.0 >> 63 == 1).then_some((Sym(self.0 as u32), (self.0 >> 32) as u32 & 0x7ff_ffff))
    }
}
/// Types, values, macros; and names given by a `use`, which are looked up in all three.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Ns {
    T,
    V,
    M,
    Import,
}
pub type Key = (ItemId, Ns, Sym);
/// One leaf of one `use`.
pub type LeafId = (ItemId, u16);
/// Who may see it: everybody, or what is in this module.
pub const PUBLIC: ItemId = NO_ITEM;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum Tag {
    Own,
    Named,
    /// out of a macro
    Made,
    Glob,
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Cand {
    pub tag: Tag,
    pub def: Def,
    pub vis: ItemId,
}

/// Questions to the texts.
pub type Ask32 = Question;
fn ask(kind: u32, a: u32, b: u32) -> Ask32 {
    Question::new((kind, a, b))
}
pub mod q {
    use super::*;
    pub fn cell(k: Key) -> Ask32 {
        ask(k.1 as u32, k.0 .0, k.2 .0)
    }
    pub fn globs(m: ItemId) -> Ask32 {
        ask(10, m.0, 0)
    }
    pub fn decls(m: ItemId) -> Ask32 {
        ask(11, m.0, 0)
    }
    pub fn defs(krate: usize, n: Sym) -> Ask32 {
        ask(12, krate as u32, n.0)
    }
    pub fn text(i: ItemId) -> Ask32 {
        ask(13, i.0, 0)
    }
    pub fn place(i: ItemId) -> Ask32 {
        ask(14, i.0, 0)
    }
    pub fn extern_(krate: usize, n: Sym) -> Ask32 {
        ask(15, krate as u32, n.0)
    }
    pub fn cfg(krate: usize) -> Ask32 {
        ask(16, krate as u32, 0)
    }
    pub fn env(n: &str) -> Ask32 {
        ask(17, text_hash(0, n) as u32, 0)
    }
    pub fn file(n: &str) -> Ask32 {
        ask(18, text_hash(0, n) as u32, 0)
    }
    pub fn impls(t: Def, h: Head32) -> Ask32 {
        ask(19, fx(t) as u32, h.0)
    }
    pub fn ring(t: Def) -> Ask32 {
        ask(21, fx(t) as u32, 0)
    }
    pub fn inherent(d: Def, n: Sym) -> Ask32 {
        ask(20, fx(d) as u32, n.0)
    }
}
/// The outermost part of a type, as a hash: which box of implementations it belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Head32(pub u32);

pub struct Src {
    pub toks: Vec<Token>,
    /// empty for what macros made
    pub lines: Vec<u32>,
    /// without the stubs for derives
    pub plain: u32,
    pub syms: Box<[Sym]>,
}
#[derive(Default)]
pub struct Names {
    pub raw: Map<(Ns, Sym), Vec<LeafId>>,
    pub globs: Vec<LeafId>,
    /// Names that come from elsewhere, solved. Only with `Names::Tables`; what is written here is not repeated.
    pub table: Map<(Ns, Sym), Box<[Cand]>>,
}
/// Of a module: where its files are looked for.
pub struct Place {
    pub dir: String,
    pub file_dir: String,
    pub file: Option<Arc<str>>,
    pub wanted: Vec<Arc<str>>,
    pub problem: Option<&'static str>,
    /// the tokens of the file
    pub src: u32,
}
pub struct Item {
    pub kind: Kind,
    pub name: Sym,
    pub vis: Vis,
    pub flags: u8,
    /// The module, block, enum, trait or impl it belongs to; and the list it stands in, which is the same or a macro's.
    pub scope: ItemId,
    pub list: ItemId,
    pub pos: u32,
    pub src: u32,
    pub whole: Range,
    pub head: Range,
    pub body: Range,
    pub kids: Vec<ItemId>,
    pub leaves: Vec<Leaf>,
    pub path: Option<Sym>,
    pub names: Option<Box<Names>>,
    pub place: Option<Box<Place>>,
    /// Its facts: signature, body or fields, constant.
    pub facts: [Option<FactId>; 3],
    /// Of an `Exp`: the macro, whether it counts at the moment, whether it failed.
    pub def: Def,
    pub live: bool,
    pub problem: Option<&'static str>,
    /// how many calls stand in what was made
    pub calls: u32,
}
pub struct Crate {
    pub id: usize,
    pub name: Sym,
    pub root_file: Arc<str>,
    pub root: ItemId,
    pub items: Vec<Option<Item>>,
    pub free: Vec<u32>,
    pub srcs: Vec<Option<Src>>,
    pub free_srcs: Vec<u32>,
    pub cfg: Cfg,
    /// `None`: opaque
    pub externs: Map<Sym, Option<ItemId>>,
    /// Who wanted a file, found or not.
    pub files: Map<Arc<str>, Vec<ItemId>>,
    pub defs: Map<Sym, Vec<ItemId>>,
    pub calls: Set<ItemId>,
    pub roots: Set<ItemId>,
    /// What the last solution of all macro calls looked at.
    pub calls_read: Set<Ask32>,
    pub solving: bool,
    // for `Names::Tables` with edits
    pub globbers: Map<ItemId, Vec<LeafId>>,
    pub watch: Map<Key, Vec<LeafId>>,
    pub watched: Map<LeafId, Vec<Key>>,
    pub glob_targets: Map<LeafId, Vec<ItemId>>,
}

#[derive(Clone, Copy)]
pub struct View<'a> {
    pub crates: &'a [Option<Box<Crate>>],
    pub me: Option<&'a Crate>,
}
impl<'a> View<'a> {
    #[inline]
    pub fn krate(&self, k: usize) -> &'a Crate {
        match self.me {
            Some(c) if c.id == k => c,
            _ => self.crates[k].as_ref().expect("a crate that is gone or not ready"),
        }
    }
    #[inline]
    pub fn get(&self, i: ItemId) -> Option<&'a Item> {
        let c = match self.me {
            Some(c) if c.id == i.krate() => c,
            _ => self.crates.get(i.krate())?.as_ref()?,
        };
        c.items.get(i.ix())?.as_ref()
    }
    pub fn all_items(self) -> impl Iterator<Item = ItemId> + 'a {
        self.crates.iter().flatten().flat_map(|c| {
            (0..c.items.len())
                .filter(|ix| c.items[*ix].is_some())
                .map(|ix| ItemId::new(c.id, ix))
        })
    }
    #[inline]
    pub fn item(&self, i: ItemId) -> &'a Item {
        self.get(i).expect("the number of an item that is gone")
    }
    pub fn names(&self, i: ItemId) -> Option<&'a Names> {
        self.item(i).names.as_deref()
    }
    pub fn raw(&self, k: Key) -> &'a [LeafId] {
        self.names(k.0).and_then(|n| n.raw.get(&(k.1, k.2))).map_or(&[], |v| v)
    }
    pub fn toks(&self, i: ItemId, r: Range) -> &'a [Token] {
        &self.krate(i.krate()).srcs[self.item(i).src as usize].as_ref().unwrap().toks[r.0 as usize..r.1 as usize]
    }
    pub fn head(&self, i: ItemId) -> &'a [Token] {
        self.toks(i, self.item(i).head)
    }
    pub fn body(&self, i: ItemId) -> &'a [Token] {
        self.toks(i, self.item(i).body)
    }
    /// The module it is in; a module is in itself.
    pub fn module(&self, mut i: ItemId) -> ItemId {
        while self.item(i).kind != Kind::Mod {
            i = self.item(i).scope
        }
        i
    }
    pub fn parent_module(&self, m: ItemId) -> Option<ItemId> {
        let s = self.item(m).scope;
        (s != NO_ITEM).then(|| self.module(s))
    }
    /// The next scope outwards in which plain names are looked up; none after a module.
    pub fn outer(&self, s: ItemId) -> Option<ItemId> {
        let mut i = s;
        loop {
            let it = self.item(i);
            if it.kind == Kind::Mod {
                return None;
            }
            i = it.scope;
            if matches!(self.item(i).kind, Kind::Mod | Kind::Block) {
                return Some(i);
            }
        }
    }
    /// The innermost scope for plain names around something in `s`.
    pub fn lexical(&self, mut s: ItemId) -> ItemId {
        while !matches!(self.item(s).kind, Kind::Mod | Kind::Block) {
            s = self.item(s).scope
        }
        s
    }
    pub fn sees(&self, from: ItemId, vis: ItemId) -> bool {
        if vis == PUBLIC {
            return true;
        }
        let mut i = from;
        loop {
            if i == vis {
                return true;
            }
            i = self.item(i).scope;
            if i == NO_ITEM {
                return false;
            }
        }
    }
    pub fn vis(&self, i: ItemId) -> ItemId {
        let it = self.item(i);
        if it.kind == Kind::MacroDef {
            return PUBLIC;
        }
        if it.scope != NO_ITEM && matches!(self.item(it.scope).kind, Kind::Enum | Kind::Trait) {
            return PUBLIC;
        }
        match it.vis {
            Vis::Pub => PUBLIC,
            Vis::Crate => self.krate(i.krate()).root,
            Vis::Private => self.module(it.scope),
            Vis::Super => {
                let m = self.module(it.scope);
                self.parent_module(m).unwrap_or(m)
            }
        }
    }
    /// The macros it came out of, from the inside, up to the scope `up_to`.
    pub fn makers(&self, i: ItemId, up_to: ItemId) -> impl Iterator<Item = &'a Item> {
        let v = *self;
        let mut i = i;
        std::iter::from_fn(move || loop {
            if i == up_to || i == NO_ITEM {
                return None;
            }
            let it = v.item(i);
            i = it.list;
            if it.kind == Kind::Exp {
                return Some(it);
            }
        })
    }
    /// While the calls of a crate are being solved, only what follows from calls solved so far exists.
    pub fn counts(&self, i: ItemId, up_to: ItemId) -> bool {
        !self.krate(i.krate()).solving || self.makers(i, up_to).all(|e| e.live)
    }
    /// How many expansions a call may still lead to: what it came out of shares its own among the calls it made. So
    /// macros that make macros come to an end, and where does not depend on the order. A file begins anew.
    pub fn budget(&self, call: ItemId) -> u32 {
        let (mut b, mut i) = (MOST_EXPANSIONS, call);
        while i != NO_ITEM {
            let it = self.item(i);
            if it.kind == Kind::Exp {
                b /= it.calls.max(1)
            }
            if it.kind == Kind::Mod && it.flags & flag::FILE != 0 {
                break;
            }
            i = it.list
        }
        b
    }
    /// Before or after in the text, by crate name first.
    pub fn order(&self, a: ItemId, b: ItemId, syms: &Symbols) -> std::cmp::Ordering {
        if a.krate() != b.krate() {
            return syms.text(self.krate(a.krate()).name).cmp(syms.text(self.krate(b.krate()).name));
        }
        let up = |mut i: ItemId| {
            let mut v = vec![];
            while i != NO_ITEM {
                let it = self.item(i);
                v.push(it.pos);
                i = it.list
            }
            v.reverse();
            v
        };
        up(a).cmp(&up(b))
    }
    /// The line of a token of an item; for something out of a macro the line of the outermost call.
    pub fn line(&self, i: ItemId, tok_in_src: u32) -> (Arc<str>, u32) {
        let c = self.krate(i.krate());
        let (mut i, mut tok) = (i, tok_in_src);
        loop {
            let it = self.item(i);
            let s = c.srcs[it.src as usize].as_ref().unwrap();
            if !s.lines.is_empty() || s.toks.is_empty() {
                let mut m = i;
                let file = loop {
                    let x = self.item(m);
                    if m != i
                        && let Some(f) = x.place.as_ref().and_then(|p| p.file.clone())
                    {
                        break f;
                    }
                    if x.list == NO_ITEM {
                        break c.root_file.clone();
                    }
                    m = x.list
                };
                return (file, s.lines.get(tok as usize).copied().unwrap_or(0));
            }
            while self.item(i).kind != Kind::Exp {
                i = self.item(i).list
            }
            i = self.item(i).list;
            tok = self.item(i).whole.0;
        }
    }
}
/// Where code begins: public functions and those of implementations, if there is nothing left to choose in them.
pub fn is_root(v: &View, i: ItemId) -> bool {
    let it = v.item(i);
    let s = v.item(it.scope);
    it.kind == Kind::Fn
        && it.flags & flag::HAS_BODY != 0
        && it.flags & flag::GENERIC == 0
        && (s.kind == Kind::Mod && (it.vis == Vis::Pub || it.name == kw::MAIN)
            || s.kind == Kind::Impl && s.flags & flag::GENERIC == 0)
}
pub const MOST_EXPANSIONS: u32 = 1 << 14;
/// In which spaces an item is known by its name.
pub fn spaces(kind: Kind, flags: u8) -> &'static [Ns] {
    match kind {
        Kind::Mod | Kind::Enum | Kind::Union | Kind::Trait | Kind::Type => &[Ns::T],
        Kind::Struct if flags & flag::VALUE == 0 => &[Ns::T],
        Kind::Struct | Kind::Variant => &[Ns::T, Ns::V],
        Kind::Fn | Kind::Const | Kind::Static => &[Ns::V],
        _ => &[],
    }
}
/// What a lookup after all macros are done finds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pick {
    None,
    One(Def),
    Many,
}
/// What a macro made hides what a glob brings; to macros and imports themselves that is ambiguous.
pub fn pick(c: &[Cand], sees: impl Fn(ItemId) -> bool) -> Pick {
    let best = if c.iter().any(|c| c.tag != Tag::Glob && sees(c.vis)) {
        Tag::Made
    } else {
        Tag::Glob
    };
    let mut r = Pick::None;
    for c in c {
        if c.tag <= best && sees(c.vis) {
            r = match r {
                Pick::None => Pick::One(c.def),
                Pick::One(d) if d == c.def => r,
                _ => Pick::Many,
            }
        }
    }
    r
}
