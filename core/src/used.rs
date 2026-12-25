//! The lint `unused_imports`, from the tokens of the program: only read if something asks for it, see lint.rs.
//! An import is used if its name occurs where it can be seen, or a name that a trait gives. So one may be missed whose name also means
//! something else, but none is reported that is used. Nothing is said of `*` and of what others can see.
use crate::{glob::*, lex::{k, kw, s}, lint::{close, regions}};
use std::collections::{HashMap, HashSet};

/// One name that a `use` brings.
struct Leaf {
    /// Where its path within the innermost braces begins, and that path.
    at: u32,
    text: String,
    /// The name it has from here on, and the one it had; 0 for `{}`.
    name: u32,
    old: u32,
}
struct Import { leaves: Vec<Leaf>, public: bool, /** Where it can be seen. */ from: u32, to: u32 }

struct Scan<'a> {
    g: &'a G,
    imports: Vec<Import>,
    /// Where names occur: as the first of a path, and any other way.
    first: HashMap<u32, Vec<u32>>,
    other: HashMap<u32, Vec<u32>>,
    /// The names in what macros have made. Where these belong is not looked at.
    made: HashSet<u32>,
    modules: HashSet<u32>,
}

/// The first place in each `use`, and the message.
pub fn unused(g: &G) -> Vec<(u32, String)> {
    let mut s = Scan { g, imports: vec![], first: HashMap::new(), other: HashMap::new(), made: HashSet::new(), modules: HashSet::new() };
    let files = regions(g, false);
    for &(a, b) in &files { s.modules_of(a, b); }
    for &(a, b) in &files { s.file(a, b); }
    for &(a, b) in regions(g, true).iter().skip(files.len()) { s.expansions(a, b); }
    s.imports.iter().filter_map(|i| s.report(i)).collect()
}

impl Scan<'_> {
    fn modules_of(&mut self, a: u32, b: u32) {
        let g = self.g;
        for q in a..b { if g.tok(q) == kw(s::MOD) && g.tok(q + 1) & 63 == k::IDENT { self.modules.insert(g.tok(q + 1) >> 6); } }
    }
    fn expansions(&mut self, a: u32, b: u32) {
        for q in a..b { let t = self.g.tok(q); if matches!(t & 63, k::IDENT | k::MACID) { self.made.insert(t >> 6); } }
    }
    fn file(&mut self, a: u32, b: u32) {
        let g = self.g;
        // The braces around, with their ends.
        let mut around = vec![(a, b)];
        let mut q = a;
        // The end of what a macro is given or made of: a `use` in there may be for others.
        let mut inside = a;
        while q < b {
            while around.len() > 1 && around.last().unwrap().1 <= q { around.pop(); }
            let t = g.tok(q);
            match t & 63 {
                k::GAP => { q += t >> 6; continue; }
                k::HASH if g.tok(q + 1) & 63 == k::LB => {
                    if let Some(e) = crate::lint::cut_out(g, q, around.last().unwrap().1) { q = e.max(q + 1); continue; }
                }
                k::LC if q >= inside && crate::lint::hollow(g, q) => { q = close(g, q) + 1; continue; }
                k::LC => around.push((q, close(g, q))),
                k::IDENT | k::MACID => {
                    self.name(t >> 6, q);
                    if t & 63 == k::MACID && g.tok(q + 1) == k::BANG {
                        let p = crate::collect::call_group(g, q);
                        if matches!(g.tok(p) & 63, k::LP | k::LB | k::LC) { inside = inside.max(close(g, p)); }
                    }
                }
                k::STR => self.text(t, q),
                k::KW if t >> 6 == s::USE && q >= inside && g.item_at(q) => { q = self.import(q, *around.last().unwrap()); continue; }
                _ => {}
            }
            q += 1;
        }
    }
    fn name(&mut self, n: u32, q: u32) {
        let g = self.g;
        let prev = g.tok(q - 1);
        let before = g.tok(q - 2);
        // `super::x` and `m::x` may be an import of that module.
        let first = prev != k::DOT && (prev & 63 != k::PATH || before & 63 == k::KW || before & 63 == k::IDENT && self.modules.contains(&(before >> 6)));
        let list = if first { &mut self.first } else { &mut self.other };
        list.entry(n).or_default().push(q);
        // This macro calls a method.
        if g.tok(q) & 63 == k::MACID && matches!(g.name(n), "write" | "writeln") {
            if let Some(f) = g.syms.find("write_fmt") { self.other.entry(f).or_default().push(q); }
        }
    }
    /// What `{x}` names in a text that a macro may read.
    fn text(&mut self, t: u32, q: u32) {
        let g = self.g;
        let b = crate::lex::str_bytes(g.lit(t >> 6), 0);
        for (i, _) in b.iter().enumerate().filter(|x| *x.1 == b'{') {
            let n = b[i + 1..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count();
            let Some(n) = std::str::from_utf8(&b[i + 1..i + 1 + n]).ok().filter(|x| !x.is_empty()).and_then(|x| g.syms.find(x)) else { continue };
            self.first.entry(n).or_default().push(q);
        }
    }

    /// Reads the `use` at `q`. Returns where it ends.
    fn import(&mut self, q: u32, (from, to): (u32, u32)) -> u32 {
        let g = self.g;
        let mut a = q - 1;
        if g.tok(a) & 63 == k::RP { a = crate::lint::open(g, a) - 1; }
        let public = g.tok(a) == kw(s::PUB);
        let mut leaves = vec![];
        // The first name of the path may itself be an import.
        let mut p = q + 1;
        while matches!(g.tok(p), x if x == kw(s::SELF) || x == kw(s::SUPER) || x == kw(s::CRATE)) && g.tok(p + 1) == k::PATH { p += 2; }
        if g.tok(p) & 63 == k::IDENT && (p == q + 1 || g.tok(p + 1) == k::PATH) { self.first.entry(g.tok(p) >> 6).or_default().push(p); }
        let end = self.tree(q + 1, 0, &mut leaves);
        self.imports.push(Import { leaves, public, from, to });
        end
    }
    /// Reads one tree of a `use`, behind a path that ends with the name `up`.
    fn tree(&mut self, at: u32, up: u32, leaves: &mut Vec<Leaf>) -> u32 {
        let g = self.g;
        let (mut q, mut text, mut last) = (at, String::new(), up);
        loop {
            let t = g.tok(q);
            match t & 63 {
                k::IDENT | k::KW if t != kw(s::AS) => {
                    text += g.name(t >> 6);
                    if t != kw(s::SELF) || q != at { last = t >> 6; }
                }
                k::PATH => text += "::",
                k::STAR => return q + 1,
                k::LC => {
                    let end = close(g, q);
                    if end == q + 1 { leaves.push(Leaf { at, text: text + "{}", name: 0, old: 0 }); }
                    let mut p = q + 1;
                    while p < end { p = self.tree(p, last, leaves); if g.tok(p) & 63 == k::COMMA { p += 1; } }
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
        if q == at { return q + 1; }
        leaves.push(Leaf { at, text, name: last, old });
        q
    }

    fn report(&self, i: &Import) -> Option<(u32, String)> {
        let idle: Vec<&Leaf> = i.leaves.iter().filter(|l| !self.used(l, i)).collect();
        let mut names: Vec<String> = idle.iter().map(|l| format!("`{}`", l.text)).collect();
        names.sort();
        let at = idle.first()?.at;
        let last = names.pop()?;
        Some((at, match names.len() {
            0 => format!("unused import: {last}"),
            1 => format!("unused imports: {} and {last}", names[0]),
            _ => format!("unused imports: {}, and {last}", names.join(", ")),
        }))
    }
    fn used(&self, l: &Leaf, i: &Import) -> bool {
        if l.name == 0 { return false; }
        let g = self.g;
        let traits = || (0..g.traits.len()).map(|t| &g.traits[t]).filter(|t| t.name == l.old);
        // Without a name others can only use a trait.
        if i.public { return l.name != s::UNDERSCORE || traits().next().is_some(); }
        if l.name != s::UNDERSCORE && (self.made.contains(&l.name) || self.seen(&self.first, l.name, i)) { return true; }
        // A name of a macro and the like is not known here, so any trait of that name counts.
        traits().any(|t| self.gives(t, i))
    }
    /// Does a name occur that the trait gives?
    fn gives(&self, t: &Trait, i: &Import) -> bool {
        let g = self.g;
        let fns = (t.f0..t.f0 + t.nf).map(|f| g.fns[f as usize].name);
        let consts = (t.c0..t.c0 + t.nc).map(|c| g.consts[c as usize].name);
        fns.chain(consts).any(|n| self.made.contains(&n) || self.seen(&self.first, n, i) || self.seen(&self.other, n, i))
    }
    fn seen(&self, names: &HashMap<u32, Vec<u32>>, n: u32, i: &Import) -> bool {
        names.get(&n).is_some_and(|l| l.iter().any(|q| self.within(*q, i)))
    }
    /// Also from modules in files of their own, which lie where `mod x;` names them.
    fn within(&self, mut q: u32, i: &Import) -> bool {
        loop {
            if i.from <= q && q < i.to { return true; }
            match self.g.cut(q) { Some(c) if c.file.at != 0 => q = c.file.at, _ => return false }
        }
    }
}
