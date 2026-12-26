//! Lints about what other crates can see: `missing_docs`, `missing_debug_implementations` and
//! `missing_copy_implementations`, from the same list of items as `dead_code`. Only read if something asks for one of
//! them, see lint.rs.
use super::*;
use crate::{
    attr,
    glob::{d, di, dk, Adt, Def, La, COPY},
    lint::l,
    load::X0,
};

/// The largest type for which rustc says that it could be `Copy`.
const LARGEST: u32 = 256;

pub fn read(g: &G, items: &mut Items) -> Vec<(u32, u8, String)> {
    let s = &mut items.0;
    let reach = Reach::new(s.g);
    let mut found = vec![];
    if g.lint.wants(l::missing_docs) {
        s.undocumented(&reach, &mut found);
    }
    if g.lint.wants(l::async_fn_in_trait) {
        s.async_traits(&reach, &mut found);
    }
    let bare = g.lint.wants(l::missing_debug_implementations) || g.lint.wants(l::missing_copy_implementations);
    if !bare && !g.lint.wants(l::unnameable_types) {
        return found;
    }
    s.find_reachable(&reach);
    if bare {
        s.without_impl(&reach, &mut found);
    }
    if g.lint.wants(l::unnameable_types) {
        s.unnameable(&reach, &mut found);
    }
    found
}

/// What another crate can name, by a path through public modules and imports.
pub struct Reach {
    given: HashSet<Def>,
    /// The modules by the token of their name.
    modules: HashMap<u32, u32>,
    root: u32,
}
impl Reach {
    pub fn new(g: &G) -> Reach {
        let root = *g.root;
        let mut names: HashMap<u32, Vec<u32>> = HashMap::new();
        for e in g.names.new_ones() {
            names.entry((e.key >> 32) as u32).or_default().push(e.key as u32 - 1);
        }
        let modules = (root..g.modules.len() as u32).map(|m| (g.modules[m as usize].tok, m)).collect();
        let mut reach = Reach { given: HashSet::new(), modules, root };
        let mut open = vec![root];
        let mut seen = HashSet::from([root]);
        while let Some(m) = open.pop() {
            // A name of its own hides what a `*` brings.
            for name in given_names(g, m, &names) {
                for ns in 0..2 {
                    let (x, vis) = g.lookup_vis(m, name, ns, 0);
                    if x == 0 || vis != 0 {
                        continue;
                    }
                    reach.given.insert(x);
                    if dk(x) == d::MOD && di(x) as u32 >= root && seen.insert(di(x) as u32) {
                        open.push(di(x) as u32);
                    }
                }
            }
        }
        reach
    }
    /// Can others name the module `m`?
    pub fn gives(&self, m: u32) -> bool {
        m == self.root || self.given.contains(&mkdef(d::MOD, m))
    }
    fn module(&self, s: &Scan, x: &Item) -> Option<u32> {
        if x.module == 0 || x.module == NONE {
            Some(self.root)
        } else {
            self.modules.get(&s.items[x.module as usize].tok).copied()
        }
    }
    /// Is the item in a module, no part of another one, in there?
    fn has(&self, s: &Scan, x: &Item) -> bool {
        // What cannot be found is not told.
        let Some(m) = self.module(s, x) else { return false };
        let e = s.g.names.get(m, x.name);
        // The value that is there under the name of a struct is only its constructor.
        let x = if matches!(x.kind, Kind::Fn | Kind::Const | Kind::Static) {
            e.val
        } else {
            e.ty
        };
        x != 0 && self.given.contains(&x)
    }
}
/// The names in module `m` and in those of this crate that it takes all from.
fn given_names(g: &G, m: u32, names: &HashMap<u32, Vec<u32>>) -> HashSet<u32> {
    let (mut from, mut i) = (vec![m], 0);
    while i < from.len() {
        let mut next = g.modules[from[i] as usize].globs;
        i += 1;
        while next != 0 {
            let glob = g.globs[next as usize - 1];
            next = glob.next;
            let of = di(glob.target) as u32;
            if dk(glob.target) == d::MOD && of >= *g.root && !from.contains(&of) {
                from.push(of);
            }
        }
    }
    from.iter().filter_map(|m| names.get(m)).flatten().copied().collect()
}

/// What the attributes before an item say about its documentation.
#[derive(PartialEq)]
enum Docs {
    None,
    There,
    Hidden,
}

/// Is there a documentation comment in the text `from..to`, which is `inner` if it begins with `//!`? Comments are no
/// tokens: only what is in the arguments of a macro has them as attributes. Up to `to` the text has nothing but
/// attributes, comments and words.
fn commented(g: &G, from: usize, to: usize, inner: bool) -> bool {
    let text = &g.src[from.min(to)..to];
    let mark = if inner { b'!' } else { b'/' };
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        if rest.starts_with(b"//") {
            if rest.get(2) == Some(&mark) && (inner || rest.get(3) != Some(&b'/')) {
                return true;
            }
            i += rest.iter().position(|c| *c == b'\n').unwrap_or(rest.len());
        } else if rest.starts_with(b"/*") {
            let doc = if inner {
                rest.get(2) == Some(&b'!')
            } else {
                rest.get(2) == Some(&b'*') && !matches!(rest.get(3), Some(b'*' | b'/'))
            };
            if doc {
                return true;
            }
            i += end_of_comment(rest);
        } else if rest[0] == b'"' {
            i += 1;
            while i < text.len() && text[i] != b'"' {
                i += 1 + (text[i] == b'\\') as usize;
            }
            i += 1;
        } else {
            i += 1;
        }
    }
    false
}
/// The length of the comment with `/*` that `text` begins with. There may be others in it.
fn end_of_comment(text: &[u8]) -> usize {
    let (mut i, mut depth) = (2, 1);
    while i < text.len() && depth > 0 {
        match &text[i..] {
            [b'/', b'*', ..] => {
                depth += 1;
                i += 2;
            }
            [b'*', b'/', ..] => {
                depth -= 1;
                i += 2;
            }
            _ => i += 1,
        }
    }
    i
}
/// Where the text behind the token before `q` begins, in the same file.
fn text_before(g: &G, q: u32) -> usize {
    let Some(cut) = g.cut(q) else { return 0 };
    if q == cut.base {
        cut.s
    } else {
        g.offset(q - 1)
    }
}

/// Those of the item whose name, or for a field the first token, is at `q`.
fn docs(g: &G, mut q: u32) -> Docs {
    let (name, mut docs) = (q, Docs::None);
    // What may stand between the attributes and the name.
    loop {
        let t = g.tok(q - 1);
        if t & 63 == k::RP && g.tok(crate::lint::open(g, q - 1) - 1) == kw(s::PUB) {
            q = crate::lint::open(g, q - 1) - 1;
            continue;
        }
        let word = t & 63 == k::IDENT && matches!(g.name(t >> 6), "union" | "auto" | "safe" | "gen" | "default");
        if t & 63 != k::KW
            && t & 63 != k::STR
            && !word
            && g.tok(q - 2) != kw(s::PUB)
            && !(t == k::BANG && g.tok(q - 2) & 63 == k::MACID)
            && t & 63 != k::MACID
        {
            break;
        }
        q -= 1;
    }
    while g.tok(q - 1) & 63 == k::RB {
        let at = crate::lint::open(g, q - 1);
        if g.tok(at - 1) != k::HASH {
            break;
        }
        if g.tok(at + 1) == tok(k::IDENT, s::DOC) {
            if g.tok(at + 2) == k::EQ {
                docs = Docs::There;
            }
            if (at + 2..q).any(|q| g.name_at(q) == Some("hidden")) {
                return Docs::Hidden;
            }
        }
        q = at - 1;
    }
    if docs == Docs::None && q < X0 && commented(g, text_before(g, q), g.offset(name), false) {
        return Docs::There;
    }
    docs
}

impl Scan<'_> {
    fn undocumented(&self, reach: &Reach, found: &mut Vec<(u32, u8, String)>) {
        let g = self.g;
        let mut tell =
            |q: u32, what: &str| found.push((q, l::missing_docs, format!("missing documentation for {what}")));
        let first = g.crates.last().unwrap().tok;
        // With an attribute of its first item before all else the crate has none itself.
        let bare = g.tok(first) == k::HASH && g.tok(first + 1) != k::BANG;
        if !bare && !documented_inside(g, first) {
            tell(first, "the crate");
        }
        for (i, x) in self.items.iter().enumerate().skip(1) {
            // Told with the trait.
            let member = x.up != 0 && self.items[x.up as usize].kind == Kind::Trait;
            let unnamed = matches!(x.kind, Kind::Impl | Kind::Use | Kind::Place);
            if member || unnamed || !self.exported(reach, i) || self.is_hidden(i) {
                continue;
            }
            if docs(g, x.tok) == Docs::None && !(matches!(x.kind, Kind::Mod | Kind::Fn) && self.documented_within(x)) {
                tell(x.tok, self.kind_of(i));
            }
            if x.kind == Kind::Trait {
                self.members(x.tok, &mut tell);
            }
        }
    }
    /// An `async fn` in a trait that others can use: they cannot say that its future is `Send`.
    fn async_traits(&self, reach: &Reach, found: &mut Vec<(u32, u8, String)>) {
        let g = self.g;
        for (i, x) in self.items.iter().enumerate().filter(|x| x.1.kind == Kind::Trait) {
            if !self.exported(reach, i) {
                continue;
            }
            let open = self.until(x.tok, |t| t & 63 == k::LC || t == k::SEMI);
            if g.tok(open) & 63 != k::LC {
                continue;
            }
            let (mut p, end) = (open + 1, close(g, open));
            while p < end {
                let t = g.tok(p);
                if t == k::HASH {
                    if let Some(e) = cut_out(g, p, end) {
                        p = e.max(p + 1);
                        continue;
                    }
                }
                if t == kw(s::ASYNC) {
                    found.push((
                        p,
                        l::async_fn_in_trait,
                        "use of `async fn` in public traits is discouraged as auto trait bounds cannot be specified"
                            .into(),
                    ));
                }
                p = if matches!(t & 63, k::LP | k::LB | k::LC) {
                    close(g, p)
                } else {
                    p
                } + 1;
            }
        }
    }
    /// Does the module or fn have documentation in its braces or its file?
    fn documented_within(&self, x: &Item) -> bool {
        let open = self.until(x.tok, |t| t & 63 == k::LC);
        if self.g.tok(open) & 63 == k::LC {
            return documented_inside(self.g, open + 1);
        }
        x.kind == Kind::Mod && documented_in_file(self.g, x.tok)
    }
    /// Is it a module that says `#![doc(hidden)]` in its braces or its file?
    fn hidden_within(&self, x: &Item) -> bool {
        let g = self.g;
        let open = self.until(x.tok, |t| t & 63 == k::LC || t == k::SEMI);
        if g.tok(open) & 63 == k::LC {
            return hides(g, open + 1);
        }
        g.files
            .mine()
            .any(|c| c.file.at == x.tok && c.s == c.file.s && hides(g, c.base))
    }
    /// Can others name it? Not known of what is in the arguments of a macro.
    fn exported(&self, reach: &Reach, i: usize) -> bool {
        let x = &self.items[i];
        if !x.public || x.tok >= X0 || x.root && !matches!(x.kind, Kind::Variant | Kind::Macro) {
            return false;
        }
        if x.kind == Kind::Macro {
            return self.seen_outside(i);
        }
        if x.up == 0 {
            return reach.has(self, x);
        }
        let up = &self.items[x.up as usize];
        match up.kind {
            // What it is for may be another type of the same name: then both must be there.
            Kind::Impl => self
                .items
                .iter()
                .filter(|y| {
                    y.name == up.name && matches!(y.kind, Kind::Struct | Kind::Enum | Kind::Union | Kind::Trait)
                })
                .all(|y| y.public && y.up == 0 && reach.has(self, y)),
            Kind::Fn => false,
            _ => self.exported(reach, x.up as usize),
        }
    }
    /// Is it, or something around it, `#[doc(hidden)]`?
    fn is_hidden(&self, i: usize) -> bool {
        let (mut i, mut depth) = (i as u32, 0);
        while i != 0 && i != NONE && depth < 1000 {
            let x = &self.items[i as usize];
            let of = if x.kind == Kind::Impl {
                self.items
                    .iter()
                    .find(|y| y.name == x.name && matches!(y.kind, Kind::Struct | Kind::Enum | Kind::Union))
                    .map_or(x.tok, |y| y.tok)
            } else {
                x.tok
            };
            if docs(self.g, of) == Docs::Hidden
                || of != x.tok && docs(self.g, x.tok) == Docs::Hidden
                || x.kind == Kind::Mod && self.hidden_within(x)
            {
                return true;
            }
            i = if x.up != 0 && x.up != NONE { x.up } else { x.module };
            depth += 1;
        }
        false
    }
    fn kind_of(&self, i: usize) -> &'static str {
        let (g, x) = (self.g, &self.items[i]);
        let part = x.up != NONE && self.items[x.up as usize].kind == Kind::Impl;
        match x.kind {
            Kind::Macro => "a macro",
            Kind::Fn if part => {
                if has_self(g, x.tok) {
                    "a method"
                } else {
                    "an associated function"
                }
            }
            Kind::Const if part => "an associated constant",
            Kind::Fn => "a function",
            Kind::Const => "a constant",
            Kind::Static => "a static",
            Kind::Alias if g.tok(x.tok + 1) == k::SEMI => "a foreign type",
            Kind::Alias => "a type alias",
            Kind::Trait if g.tok(x.tok + 1) == k::EQ => "a trait alias",
            Kind::Trait => "a trait",
            Kind::Struct => "a struct",
            Kind::Enum => "an enum",
            Kind::Union => "a union",
            Kind::Variant => "a variant",
            Kind::Mod => "a module",
            _ => "a struct field",
        }
    }
    /// What is in the trait whose name is at `q`.
    fn members(&self, q: u32, tell: &mut dyn FnMut(u32, &str)) {
        let g = self.g;
        let open = self.until(q, |t| t & 63 == k::LC);
        if g.tok(open) & 63 != k::LC {
            return;
        }
        let (mut p, end) = (open + 1, close(g, open));
        while p < end {
            let t = g.tok(p);
            if t == k::HASH {
                if let Some(e) = cut_out(g, p, end) {
                    p = e.max(p + 1);
                    continue;
                }
            }
            if matches!(t & 63, k::LP | k::LB | k::LC) {
                p = close(g, p) + 1;
                continue;
            }
            if g.tok(p + 1) & 63 == k::IDENT && t & 63 == k::KW {
                let what = match t >> 6 {
                    s::FN if has_self(g, p + 1) => "a method",
                    s::FN => "an associated function",
                    s::TYPE => "an associated type",
                    s::CONST if g.tok(p + 2) == k::COLON => "an associated constant",
                    _ => "",
                };
                if !what.is_empty() {
                    if docs(g, p + 1) == Docs::None {
                        tell(p + 1, what);
                    }
                    p = self.until(p, |t| t & 63 == k::LC);
                    continue;
                }
            }
            p += 1;
        }
    }

    /// Finds what other crates can get from what they can name.
    fn find_reachable(&mut self, reach: &Reach) {
        self.open = self
            .items
            .iter()
            .filter(|x| x.public && x.up == 0 && x.kind != Kind::Mod && reach.has(self, x))
            .map(|x| x.name)
            .collect();
        let own: HashSet<u32> = self
            .items
            .iter()
            .filter(|x| {
                x.up == 0 && matches!(x.kind, Kind::Struct | Kind::Enum | Kind::Union | Kind::Trait | Kind::Alias)
            })
            .map(|x| x.name)
            .collect();
        // Each is read once, when it is found to be there.
        let mut left: Vec<usize> = (1..self.items.len())
            .filter(|i| {
                let x = &self.items[*i];
                x.kind == Kind::Impl || x.public && x.kind != Kind::Mod
            })
            .collect();
        loop {
            let before = left.len();
            left.retain(|i| {
                let x = &self.items[*i];
                let known = |n: &u32| self.open.contains(n) || !own.contains(n);
                let there = match x.kind {
                    // Others can use one of a trait if they know the trait and the outermost type.
                    Kind::Impl => {
                        !x.parts.is_empty() && x.name != NONE && known(&x.name) && x.parts.first().is_some_and(known)
                    }
                    Kind::Fn | Kind::Const if x.up != 0 => self
                        .items
                        .get(x.up as usize)
                        .is_some_and(|y| y.kind == Kind::Impl && self.open.contains(&y.name)),
                    _ => x.up == 0 && self.open.contains(&x.name),
                };
                if there {
                    let names = self.shown(x);
                    self.open.extend(names);
                }
                !there
            });
            if left.len() == before {
                return;
            }
        }
    }
    /// The names in what others see of an item: not those in the body of a fn or the value of a constant.
    fn shown(&self, x: &Item) -> Vec<u32> {
        let g = self.g;
        let end = match x.kind {
            Kind::Fn | Kind::Impl => self.until(x.tok, |t| t & 63 == k::LC || t == k::SEMI),
            Kind::Const | Kind::Static => self.until(x.tok, |t| t == k::EQ || t == k::SEMI),
            _ => return x.uses.clone(),
        };
        (x.tok + 1..end)
            .filter(|q| g.tok(*q) & 63 == k::IDENT)
            .map(|q| g.tok(q) >> 6)
            .collect()
    }
    /// Types and traits that others get values of, or the methods of, but have no path to.
    fn unnameable(&self, reach: &Reach, found: &mut Vec<(u32, u8, String)>) {
        let named = |x: &&Item| x.up == 0 && matches!(x.kind, Kind::Struct | Kind::Enum | Kind::Union | Kind::Trait);
        let mut count: HashMap<u32, u32> = HashMap::new();
        for x in self.items.iter().filter(named) {
            *count.entry(x.name).or_default() += 1;
        }
        for x in self.items.iter().filter(named) {
            // Of several with one name it is not known which is meant.
            if !x.public
                || x.tok >= X0
                || count[&x.name] > 1
                || !self.open.contains(&x.name)
                || reach.module(self, x).is_none()
                || reach.has(self, x)
            {
                continue;
            }
            let what = match x.kind {
                Kind::Struct => "struct",
                Kind::Enum => "enum",
                Kind::Union => "union",
                _ => "trait",
            };
            found.push((
                x.tok,
                l::unnameable_types,
                format!("{what} `{}` is reachable but cannot be named", self.g.name(x.name)),
            ));
        }
    }
    fn without_impl(&self, reach: &Reach, found: &mut Vec<(u32, u8, String)>) {
        let g = self.g;
        let ours = &g.adts.slice(g.base.adts as usize, g.adts.len() - g.base.adts as usize);
        let by_name: HashMap<u32, &Adt> = ours
            .iter()
            .filter(|a| g.mine(a.tok) && a.tok < X0 && a.repr & attr::FOREIGN == 0)
            .map(|a| (attr::name_at(g, a), a))
            .collect();
        for (i, x) in self.items.iter().enumerate() {
            if !matches!(x.kind, Kind::Struct | Kind::Enum | Kind::Union)
                || !self.exported(reach, i)
                    && !(x.public && x.up == 0 && !x.root && x.tok < X0 && self.open.contains(&x.name))
            {
                continue;
            }
            let Some(a) = by_name.get(&x.tok) else { continue };
            if g.lint.wants(l::missing_debug_implementations)
                && !derives_debug(a)
                && !has_impl(g, a, g.lang[La::DEBUG as usize])
            {
                found.push((
                    x.tok,
                    l::missing_debug_implementations,
                    "type does not implement `Debug`; consider adding `#[derive(Debug)]` or a manual implementation"
                        .into(),
                ));
            }
            if g.lint.wants(l::missing_copy_implementations) && could_be_copy(g, a, x.tok) {
                found.push((
                    x.tok,
                    l::missing_copy_implementations,
                    "type could implement `Copy`; consider adding `impl Copy`".into(),
                ));
            }
        }
    }
}

/// Does the module whose name is at `q` have documentation in a file of its own?
fn documented_in_file(g: &G, q: u32) -> bool {
    g.files
        .mine()
        .any(|c| c.file.at == q && c.s == c.file.s && (documented_inside(g, c.base) || allows_none(g, c.base)))
}
/// Do the attributes at `q`, the first in the file of a module, say that nothing in it needs documentation? That is
/// also for the module.
fn allows_none(g: &G, mut q: u32) -> bool {
    while g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG && g.tok(q + 2) & 63 == k::LB {
        let end = close(g, q + 2);
        if matches!(g.name_at(q + 3), Some("allow" | "expect"))
            && (q + 4..end).any(|q| g.name_at(q) == Some("missing_docs"))
        {
            return true;
        }
        q = end + 1;
    }
    false
}
/// Is `#![doc(hidden)]` among the attributes at `q`, the first in a module?
fn hides(g: &G, mut q: u32) -> bool {
    while g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG && g.tok(q + 2) & 63 == k::LB {
        let end = close(g, q + 2);
        if g.name_at(q + 3) == Some("doc") && (q + 4..end).any(|q| g.name_at(q) == Some("hidden")) {
            return true;
        }
        q = end + 1;
    }
    false
}
/// Does the crate or module whose tokens begin at `q` have documentation there?
fn documented_inside(g: &G, mut q: u32) -> bool {
    let from = text_before(g, q);
    while g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG && g.tok(q + 2) & 63 == k::LB {
        let doc = g.tok(q + 3) == tok(k::IDENT, s::DOC);
        if doc && (g.tok(q + 4) == k::EQ || (q + 4..close(g, q + 2)).any(|q| g.name_at(q) == Some("hidden"))) {
            return true;
        }
        q = close(g, q + 2) + 1;
    }
    commented(g, from, g.offset(q), true)
}
fn derives_debug(a: &Adt) -> bool {
    let bit = crate::glob::DERIVES.iter().position(|x| x.0 == "Debug").unwrap();
    a.der >> bit & 1 != 0
}
/// Is there an impl of trait `tr`, also one that says it is not implemented, for the type `a` with any arguments?
fn has_impl(g: &G, a: &Adt, tr: u32) -> bool {
    let list = g.timpls.slice(g.base.timpls as usize, g.timpls.len() - g.base.timpls as usize);
    tr != 0
        && list.iter().any(|im| {
            if im.tr != tr {
                return false;
            }
            let of = g.trargs(im.tr, &im.args)[0];
            mods(of) == 0 && g.adt(of).is_some_and(|x| std::ptr::eq(x, a))
        })
}
/// Is there an `impl !Tr` for the type `a`?
fn refused(g: &G, a: &Adt, tr: u32) -> bool {
    let name = g.traits[tr as usize].name;
    let list = g.impls.slice(0, g.impls.len());
    list.iter().any(|im| {
        im.neg && g.mine(im.ty_tok) && g.tok(im.for_tok - 1) >> 6 == name && g.tok(im.for_tok + 1) >> 6 == a.name
    })
}
/// Would `impl Copy` be right for the type `a`, whose name is at `q`? As in rustc not if a pointer in it may mean
/// something, or if it is large.
fn could_be_copy(g: &G, a: &Adt, q: u32) -> bool {
    if g.tok(q + 1) == k::LT
        || a.drop != 0
        || refused(g, a, COPY)
        || g.builtin(COPY, a.ty)
        || has_impl(g, a, COPY)
        || has_impl(g, a, g.lang[La::ITERATOR as usize])
    {
        return false;
    }
    let open = collect::item_attr(g, q - 1, "non_exhaustive").is_some()
        || g.variants
            .slice(a.variants as usize, a.nvariants as usize)
            .iter()
            .any(|v| v.open);
    let fields = g.fields.slice(a.f0 as usize, a.nf as usize);
    let pointer = |ty: Ty| mods(ty) != 0 && g.deref(ty).0 > MUTREF;
    !open
        && fields.iter().all(|f| !pointer(f.ty) && g.builtin(COPY, f.ty))
        && !g.no_size(a.ty)
        && g.layout(a.ty).size <= LARGEST
}
