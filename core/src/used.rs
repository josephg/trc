//! The lint `unused_imports`, from the tokens of the program: only read if something asks for it, see lint.rs. An
//! import is used if its name occurs where it can be seen, or a name that a trait gives. So one may be missed whose
//! name also means something else, but none is reported that is used. Nothing is said of what others can see, and of
//! `*` only if there is nothing to import.
use crate::{
    glob::*,
    lex::{k, kw, s},
    lint::{close, regions},
};
use std::collections::{HashMap, HashSet};

/// One name that a `use` brings.
struct Leaf {
    /// Where its path within the innermost braces begins, and that path.
    at: u32,
    text: String,
    /// The name it has from here on, and the one it had; 0 for `{}`.
    name: u32,
    old: u32,
    /// The last name of the path.
    tok: u32,
}
/// `extern crate old as name;`
struct Crate {
    at: u32,
    name: u32,
    old: u32,
    renamed: bool,
    attributes: bool,
    public: bool,
    /// Whether it has `#[macro_use]`.
    macros: bool,
    from: u32,
    to: u32,
    root: bool,
}
struct Import {
    leaves: Vec<Leaf>,
    public: bool,
    /// `pub(crate)` and the like: others in this crate can see it.
    shared: bool,
    /// Where it can be seen.
    from: u32,
    to: u32,
}
/// `use of::*`, with what is around it.
struct Star {
    of: u32,
    public: bool,
    from: u32,
    to: u32,
}

struct Scan<'a> {
    g: &'a G,
    imports: Vec<Import>,
    crates: Vec<Crate>,
    stars: Vec<Star>,
    /// What each `use` names, the last name of the path, where that is, and the name before it. Both lists are sorted
    /// if something was imported with `pub(crate)` or the like.
    leaves: Vec<(u32, u32, u32)>,
    /// Names in the middle of the path of a `use`.
    through: Vec<u32>,
    /// Where names occur: as the first of a path, and any other way.
    first: HashMap<u32, Vec<u32>>,
    other: HashMap<u32, Vec<u32>>,
    /// The names in what macros have made. Where these belong is not looked at.
    made: HashSet<u32>,
    modules: HashSet<u32>,
    /// By the place of the name of a method: the names of the traits that gave it, `NONE` for the type itself.
    methods: HashMap<u32, HashSet<u32>>,
    /// The names, by where they are, that a `pub use` brings to what only this crate can name.
    hidden: HashSet<u32>,
}

/// The first place in each `use`, and the message.
/// `methods`: where methods are named, and the traits they were found in.
pub fn unused(g: &G, methods: &[(u32, u32)]) -> Vec<(u32, String)> {
    let mut s = scan(g);
    for (q, t) in methods {
        s.methods
            .entry(*q)
            .or_default()
            .insert(if *t == NONE { NONE } else { g.traits[*t as usize].name });
    }
    s.imports
        .iter()
        .filter_map(|i| s.report(i))
        .chain(nothing(g))
        .chain(s.idle_macros())
        .collect()
}
/// Each `use m::*` of a module that has nothing to be seen from there.
fn nothing(g: &G) -> Vec<(u32, String)> {
    let modules = |m: u32| {
        let mut next = g.modules[m as usize].globs;
        std::iter::from_fn(move || {
            if next == 0 {
                return None;
            }
            let x = g.globs[next as usize - 1];
            next = x.next;
            Some(x.target)
        })
    };
    // Where the `*` is told of, the module with the `use`, and the one that it names.
    let mut l: Vec<(u32, u32, u32)> = vec![];
    for im in (0..g.imports.len())
        .map(|i| &g.imports[i])
        .filter(|im| im.flags & GLOB != 0 && g.mine(im.tok))
    {
        let target = modules(im.module)
            .find(|x| dk(*x) == d::MOD && g.modules[di(*x)].name == im.sym)
            .map(|x| di(x) as u32);
        if let Some(m) = target.filter(|m| g.own(g.modules[*m as usize].tok) && g.modules[*m as usize].globs == 0) {
            l.push((im.tok, im.module, m));
        }
    }
    if l.is_empty() {
        return vec![];
    }
    g.names.each(|e| {
        let m = (e.key >> 32) as u32;
        l.retain(|x| x.2 != m || !(e.ty != 0 && g.sees(e.tvis, x.1) || e.val != 0 && g.sees(e.vvis, x.1)));
    });
    l.into_iter()
        .map(|x| (x.0, format!("unused import: `{}::*`", g.name(g.modules[x.2 as usize].name))))
        .collect()
}
/// Imports of what their names mean without them.
pub fn redundant(g: &G) -> Vec<(u32, String)> {
    let s = scan(g);
    let mut found = vec![];
    for i in s.imports.iter().filter(|i| !i.public) {
        for l in &i.leaves {
            if l.name == l.old && l.name != 0 && s.used(l, i) && !s.by_path(l.name, i) && s.known_anyway(l) {
                found.push((l.at, format!("the item `{}` is imported redundantly", g.name(l.name))));
            }
        }
    }
    found
}
/// `extern crate` that does nothing, or that a `use` could replace.
pub fn crates(g: &G) -> Vec<(u32, String)> {
    let s = scan(g);
    let mut found = vec![];
    for c in s.crates.iter().filter(|c| !c.public && !c.macros) {
        if s.needless(c) {
            found.push((c.at, "unused extern crate".into()));
        }
    }
    for c in s.crates.iter().filter(|c| c.public || c.macros || !s.needless(c)) {
        if !c.attributes && !c.renamed && s.by_option(c.old) && g.edition_of(c.at) >= "2018" {
            found.push((c.at, "`extern crate` is not idiomatic in the new edition".into()));
        }
    }
    found.sort();
    found
}
/// See `Scan::hidden`.
fn hidden(g: &G) -> HashSet<u32> {
    let reach = crate::dead::public::Reach::new(g);
    (0..g.imports.len())
        .map(|i| &g.imports[i])
        .filter(|i| g.mine(i.tok) && !reach.gives(i.module))
        .map(|i| i.tok)
        .collect()
}
fn scan(g: &G) -> Scan<'_> {
    let mut s = Scan {
        g,
        imports: vec![],
        crates: vec![],
        stars: vec![],
        leaves: vec![],
        through: vec![],
        first: HashMap::new(),
        other: HashMap::new(),
        made: HashSet::new(),
        modules: HashSet::new(),
        methods: HashMap::new(),
        hidden: hidden(g),
    };
    let files = regions(g, false);
    for &(a, b) in &files {
        s.modules_of(a, b);
    }
    for &(a, b) in &files {
        s.file(a, b);
    }
    for &(a, b) in regions(g, true).iter().skip(files.len()) {
        s.expansions(a, b);
    }
    if s.imports.iter().any(|i| i.shared || i.public) {
        s.leaves.sort_unstable();
        s.through.sort_unstable();
    }
    s
}

impl Scan<'_> {
    fn modules_of(&mut self, a: u32, b: u32) {
        let g = self.g;
        for q in a..b {
            if g.tok(q) == kw(s::MOD) && g.tok(q + 1) & 63 == k::IDENT {
                self.modules.insert(g.tok(q + 1) >> 6);
            }
        }
    }
    fn expansions(&mut self, a: u32, b: u32) {
        for q in a..b {
            let t = self.g.tok(q);
            if matches!(t & 63, k::IDENT | k::MACID) {
                self.made.insert(t >> 6);
            }
        }
    }
    fn file(&mut self, a: u32, b: u32) {
        let g = self.g;
        // The braces around, with their ends.
        let mut around = vec![(a, b)];
        let mut q = a;
        // The end of what a macro is given or made of: a `use` in there may be for others.
        let mut inside = a;
        while q < b {
            while around.len() > 1 && around.last().unwrap().1 <= q {
                around.pop();
            }
            let t = g.tok(q);
            match t & 63 {
                k::GAP => {
                    q += t >> 6;
                    continue;
                }
                k::HASH if g.tok(q + 1) & 63 == k::LB => {
                    if let Some(e) = crate::lint::cut_out(g, q, around.last().unwrap().1) {
                        q = e.max(q + 1);
                        continue;
                    }
                }
                k::LC if q >= inside && crate::lint::hollow(g, q) => {
                    q = close(g, q) + 1;
                    continue;
                }
                k::LC => around.push((q, close(g, q))),
                k::IDENT | k::MACID => {
                    self.name(t >> 6, q);
                    if t & 63 == k::MACID && g.tok(q + 1) == k::BANG {
                        let p = crate::collect::call_group(g, q);
                        if matches!(g.tok(p) & 63, k::LP | k::LB | k::LC) {
                            inside = inside.max(close(g, p));
                        }
                    }
                }
                k::STR => self.text(t, q),
                k::KW if t >> 6 == s::USE && q >= inside && g.item_at(q) => {
                    q = self.import(q, *around.last().unwrap());
                    continue;
                }
                k::KW if t >> 6 == s::EXTERN && g.tok(q + 1) == kw(s::CRATE) && q >= inside => {
                    q = self.extern_crate(q, *around.last().unwrap(), around.len() == 1);
                    continue;
                }
                _ => {}
            }
            q += 1;
        }
    }
    /// Reads the `extern crate` at `q`. Returns where it ends.
    fn extern_crate(&mut self, q: u32, (from, to): (u32, u32), outer: bool) -> u32 {
        let g = self.g;
        let old = g.tok(q + 2) >> 6;
        let renamed = g.tok(q + 3) == kw(s::AS);
        let name = if renamed { g.tok(q + 4) >> 6 } else { old };
        let mut at = q;
        let mut public = g.tok(q - 1) == kw(s::PUB);
        if public {
            at = q - 1;
        } else if g.tok(q - 1) & 63 == k::RP {
            let o = crate::lint::open(g, q - 1);
            if g.tok(o - 1) == kw(s::PUB) {
                at = o - 1;
                public = false;
            }
        }
        let attributes = g.tok(at - 1) & 63 == k::RB;
        let macros = attributes && crate::collect::item_attr(g, q, "macro_use").is_some();
        let root = outer && g.cut(q).is_none_or(|c| c.file.at == 0);
        self.crates
            .push(Crate { at, name, old, renamed, attributes, public, macros, from, to, root });
        q + if renamed { 5 } else { 3 }
    }
    fn name(&mut self, n: u32, q: u32) {
        let g = self.g;
        let prev = g.tok(q - 1);
        let before = g.tok(q - 2);
        // `super::x` and `m::x` may be an import of that module.
        let first = prev != k::DOT
            && (prev & 63 != k::PATH
                || !matches!(before & 63, k::IDENT | k::GT)
                || before & 63 == k::IDENT && self.modules.contains(&(before >> 6)));
        let list = if first { &mut self.first } else { &mut self.other };
        list.entry(n).or_default().push(q);
        // This macro calls a method.
        if g.tok(q) & 63 == k::MACID && matches!(g.name(n), "write" | "writeln") {
            if let Some(f) = g.syms.find("write_fmt") {
                self.other.entry(f).or_default().push(q);
            }
        }
    }
    /// What `{x}` names in a text that a macro may read.
    fn text(&mut self, t: u32, q: u32) {
        let g = self.g;
        let b = crate::lex::str_bytes(g.lit(t >> 6), 0);
        for (i, _) in b.iter().enumerate().filter(|x| *x.1 == b'{') {
            let n = b[i + 1..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_')
                .count();
            let Some(n) = std::str::from_utf8(&b[i + 1..i + 1 + n])
                .ok()
                .filter(|x| !x.is_empty())
                .and_then(|x| g.syms.find(x))
            else {
                continue;
            };
            self.first.entry(n).or_default().push(q);
        }
    }

    /// Reads the `use` at `q`. Returns where it ends.
    fn import(&mut self, q: u32, (from, to): (u32, u32)) -> u32 {
        let g = self.g;
        let mut a = q - 1;
        let limited = g.tok(a) & 63 == k::RP;
        if limited {
            a = crate::lint::open(g, a) - 1;
        }
        let any = g.tok(a) == kw(s::PUB);
        let (public, shared) = (any && !limited, any && limited);
        let mut leaves = vec![];
        // The first name of the path may itself be an import.
        let mut p = q + 1;
        if g.tok(p) == k::PATH {
            p += 1;
        }
        let start = p;
        while matches!(g.tok(p), x if x == kw(s::SELF) || x == kw(s::SUPER) || x == kw(s::CRATE))
            && g.tok(p + 1) == k::PATH
        {
            p += 2;
        }
        if g.tok(p) & 63 == k::IDENT && (p == start || g.tok(p + 1) == k::PATH) {
            self.first.entry(g.tok(p) >> 6).or_default().push(p);
        }
        let stars = self.stars.len();
        let end = self.tree(q + 1, 0, &mut leaves);
        for s in &mut self.stars[stars..] {
            (s.public, s.from, s.to) = (any, from, to);
        }
        self.imports.push(Import { leaves, public, shared, from, to });
        end
    }
    /// Reads one tree of a `use`, behind a path that ends with the name `up`.
    fn tree(&mut self, at: u32, up: u32, leaves: &mut Vec<Leaf>) -> u32 {
        let g = self.g;
        let (mut q, mut text, mut last) = (at, String::new(), up);
        let (mut named, mut of) = (0, 0);
        loop {
            let t = g.tok(q);
            match t & 63 {
                k::IDENT | k::KW if t != kw(s::AS) => {
                    text += g.name(t >> 6);
                    if t != kw(s::SELF) || q != at {
                        (of, last) = (last, t >> 6);
                    }
                    named = q;
                }
                k::PATH => {
                    text += "::";
                    self.through.push(last);
                }
                k::STAR => {
                    self.stars.push(Star { of: last, public: false, from: 0, to: 0 });
                    return q + 1;
                }
                k::LC => {
                    let end = close(g, q);
                    if end == q + 1 {
                        leaves.push(Leaf { at, text: text + "{}", name: 0, old: 0, tok: 0 });
                    }
                    let mut p = q + 1;
                    while p < end {
                        p = self.tree(p, last, leaves);
                        if g.tok(p) & 63 == k::COMMA {
                            p += 1;
                        }
                    }
                    return end + 1;
                }
                _ => break,
            }
            q += 1;
        }
        let old = last;
        if g.tok(q) == kw(s::AS) {
            last = g.tok(q + 1) >> 6;
            text = format!("{text} as {}", g.name(last));
            q += 2;
        }
        // Not to be understood: then nothing is said, and the reading goes on.
        if q == at {
            return q + 1;
        }
        self.leaves.push((old, named, of));
        leaves.push(Leaf { at, text, name: last, old, tok: named });
        q
    }

    fn report(&self, i: &Import) -> Option<(u32, String)> {
        let idle: Vec<&Leaf> = i.leaves.iter().filter(|l| !self.used(l, i)).collect();
        let mut names: Vec<String> = idle.iter().map(|l| format!("`{}`", l.text)).collect();
        names.sort();
        let at = idle.first()?.at;
        let last = names.pop()?;
        Some((
            at,
            match names.len() {
                0 => format!("unused import: {last}"),
                1 => format!("unused imports: {} and {last}", names[0]),
                _ => format!("unused imports: {}, and {last}", names.join(", ")),
            },
        ))
    }
    fn used(&self, l: &Leaf, i: &Import) -> bool {
        if l.name == 0 {
            return false;
        }
        let g = self.g;
        let traits = || (0..g.traits.len()).map(|t| &g.traits[t]).filter(|t| t.name == l.old);
        // Without a name others can only use a trait.
        if i.public && !self.hidden.contains(&l.tok) {
            return l.name != s::UNDERSCORE || traits().next().is_some();
        }
        // The `main` of a program may come from a module.
        if g.name(l.name) == "main" {
            return true;
        }
        if l.name != s::UNDERSCORE && (self.made.contains(&l.name) || self.seen(&self.first, l.name, i)) {
            return true;
        }
        let shared = i.shared || i.public;
        if shared && self.used_elsewhere(l, i) {
            return true;
        }
        // A name of a macro and the like is not known here, so any trait of that name counts. A `*` elsewhere may bring
        // a shared one.
        let elsewhere = shared && !self.stars.is_empty();
        traits().any(|t| self.gives(t, i) || elsewhere && self.names_of(t).any(|n| self.occurs(n)))
    }
    /// May another module of this crate use the import `i`, which it can see: by a path to it, or by a `*`?
    fn used_elsewhere(&self, l: &Leaf, i: &Import) -> bool {
        let g = self.g;
        let word = |n: u32| [0, s::CRATE, s::SELF, s::SUPER].contains(&n);
        // The module it is in, which is also in a file of its own.
        let home = if g.tok(i.from) & 63 == k::LC {
            g.tok(i.from - 1)
        } else {
            g.cut(i.from).map_or(0, |c| g.tok(c.file.at))
        } >> 6;
        // The path of another `use` leads here, or it cannot be told.
        let leads = |tok: u32, of: u32| {
            if word(of) {
                self.within(tok, i)
            } else {
                of == home || !self.modules.contains(&of)
            }
        };
        if self.through.binary_search(&l.name).is_ok()
            || self.leaves[self.leaves.partition_point(|y| y.0 < l.name)..]
                .iter()
                .take_while(|y| y.0 == l.name)
                .any(|y| y.1 != l.tok && leads(y.1, y.2))
        {
            return true;
        }
        let brings = |s: &&Star| {
            if word(s.of) {
                s.public
            } else {
                s.of == home || !self.modules.contains(&s.of)
            }
        };
        let here = |q: u32| {
            g.tok(q - 1) == k::PATH || self.stars.iter().filter(brings).any(|s| s.public || self.lies(q, s.from, s.to))
        };
        [&self.first, &self.other]
            .iter()
            .filter_map(|x| x.get(&l.name))
            .flatten()
            .any(|q| here(*q))
    }
    /// Is it named anywhere, but where a fn or constant of that name begins?
    fn occurs(&self, n: u32) -> bool {
        let begins = |q: u32| matches!(self.g.tok(q - 1), x if x == kw(s::FN) || x == kw(s::CONST));
        self.made.contains(&n)
            || [&self.first, &self.other]
                .iter()
                .filter_map(|x| x.get(&n))
                .flatten()
                .any(|q| !begins(*q))
    }
    fn names_of<'b>(&'b self, t: &Trait) -> impl Iterator<Item = u32> + 'b {
        let g = self.g;
        let fns = (t.f0..t.f0 + t.nf).map(|f| g.fns[f as usize].name);
        fns.chain((t.c0..t.c0 + t.nc).map(|c| g.consts[c as usize].name))
    }
    /// Does a name occur that the trait gives?
    fn gives(&self, t: &Trait, i: &Import) -> bool {
        self.names_of(t)
            .any(|n| self.made.contains(&n) || self.seen(&self.first, n, i) || self.called(n, t.name, i))
    }
    fn seen(&self, names: &HashMap<u32, Vec<u32>>, n: u32, i: &Import) -> bool {
        names.get(&n).is_some_and(|l| l.iter().any(|q| self.within(*q, i)))
    }
    /// Does `n` occur where a method of the trait `of` may be meant?
    fn called(&self, n: u32, of: u32, i: &Import) -> bool {
        let may = |q: &u32| self.methods.get(q).is_none_or(|l| l.contains(&of));
        self.other
            .get(&n)
            .is_some_and(|l| l.iter().any(|q| may(q) && self.within(*q, i)))
    }
    /// Is the name used behind a path, as `self::name`? Then it is needed there.
    fn by_path(&self, n: u32, i: &Import) -> bool {
        self.first
            .get(&n)
            .is_some_and(|l| l.iter().any(|q| self.g.tok(q - 1) == k::PATH && self.within(*q, i)))
    }
    /// Would the name that `l` brings mean the same without it?
    fn known_anyway(&self, l: &Leaf) -> bool {
        let g = self.g;
        let Some(m) = (0..g.imports.len())
            .map(|i| &g.imports[i])
            .find(|i| i.tok == l.tok && i.name == l.name && i.flags & GLOB == 0)
            .map(|i| i.module)
        else {
            return false;
        };
        // Of macros nothing is known here.
        if g.names.get(m, crate::mac::MACSYM | l.name).val != 0 || g.names.get(m, crate::mac::MACSYM | l.name).ty != 0 {
            return false;
        }
        let e = g.names.get(m, l.name);
        let own: Vec<(usize, Def)> = [e.ty, e.val]
            .into_iter()
            .enumerate()
            .filter(|x| x.1 != 0 && dk(x.1) != d::IMPORT)
            .collect();
        !own.is_empty() && own.iter().all(|(ns, d)| self.without(m, l.name, *ns, *d) == *d)
    }
    /// What the name `sym` means in module `m` if that does not say so itself, `it` being what it says.
    fn without(&self, m: u32, sym: u32, ns: usize, it: Def) -> Def {
        let g = self.g;
        let x = &g.modules[m as usize];
        let mut r = if x.globs != 0 {
            g.lookup_globs::<false, false>(m, sym, ns, m).0
        } else {
            0
        };
        if r == 0 && x.block {
            r = g.lexical(x.parent, sym, ns);
        }
        if r == 0 && ns == 0 {
            r = g.other_crate(m, sym);
        }
        if r == 0 {
            r = g.in_prel(m, sym, ns);
        }
        // `u8` and the like need no import at all.
        if r == 0
            && ns == 0
            && dk(it) == d::TYPE
            && di(it) < t::NPRIM as usize
            && g.tyname(di(it) as u32) == g.name(sym)
        {
            r = it;
        }
        r
    }
    /// Was the crate given by an option, or is it always there?
    fn by_option(&self, name: u32) -> bool {
        let n = self.g.name(name);
        n == "core"
            || n == "std" && !self.g.feat(crate::mac::NOSTD)
            || self.g.crates.last().is_some_and(|c| c.externs.iter().any(|x| x.0 == n))
    }
    /// `#[macro_use]` of an `extern crate` of whose macros none is named, or those named in it that nothing else names.
    fn idle_macros(&self) -> Vec<(u32, String)> {
        let g = self.g;
        let attributes: Vec<(u32, u32, &Crate)> = self
            .crates
            .iter()
            .filter(|c| c.macros)
            .filter_map(|c| crate::collect::item_attr(g, c.at, "macro_use").map(|(a, b)| (a, b, c)))
            .collect();
        let used = |n: u32| {
            let other = |l: &Vec<u32>| l.iter().any(|q| !attributes.iter().any(|a| a.0 <= *q && *q < a.1));
            self.made.contains(&n) || [&self.first, &self.other].iter().any(|x| x.get(&n).is_some_and(other))
        };
        let mut idle = vec![];
        for &(a, b, c) in &attributes {
            let listed: Vec<u32> = (a + 1..b).filter(|q| g.tok(*q) & 63 == k::IDENT).collect();
            if !listed.is_empty() {
                idle.extend(listed.into_iter().filter(|q| !used(g.tok(*q) >> 6)));
                continue;
            }
            let krate = g.outside(*g.root, c.old);
            let macros = if krate == 0 {
                vec![]
            } else {
                crate::collect::macros_of(g, di(krate) as u32)
            };
            // Those of a proc macro crate are not known here.
            if !macros.is_empty() && !macros.iter().any(|m| used(m.0 & !crate::mac::MACSYM)) {
                idle.push(a);
            }
        }
        idle.into_iter().map(|q| (q, "unused `#[macro_use]` import".into())).collect()
    }
    /// Is an `extern crate` that others cannot see never used?
    fn needless(&self, c: &Crate) -> bool {
        let g = self.g;
        if g.name(c.name).starts_with('_') || self.made.contains(&c.name) {
            return false;
        }
        // A path that only begins with the name of the crate finds it without the item, too.
        let anyway = c.root && !c.renamed && self.by_option(c.old);
        let i = Import { leaves: vec![], public: false, shared: false, from: c.from, to: c.to };
        let explicit =
            |q: u32| g.tok(q - 1) == k::PATH && [s::CRATE, s::SELF, s::SUPER].iter().any(|w| g.tok(q - 2) == kw(*w));
        !self
            .first
            .get(&c.name)
            .is_some_and(|l| l.iter().any(|q| (c.root || self.within(*q, &i)) && (!anyway || explicit(*q))))
    }
    /// Also from modules in files of their own, which lie where `mod x;` names them.
    fn within(&self, q: u32, i: &Import) -> bool {
        self.lies(q, i.from, i.to)
    }
    fn lies(&self, mut q: u32, from: u32, to: u32) -> bool {
        loop {
            if from <= q && q < to {
                return true;
            }
            match self.g.cut(q) {
                Some(c) if c.file.at != 0 => q = c.file.at,
                _ => return false,
            }
        }
    }
}
