//! Which fns of a program nobody calls: they are only checked, as rustc does, which makes code for what `main` leads to
//! and for nothing else. In `cargo test` that is `main` with all below it.
//!  This is known before bodies are read, from the names in them: a fn may be called if its name stands in the body of
//! one that may be called, or outside of all bodies. Two fns with one name are called together, and those of impls of
//! traits always. A name that nobody sees here, as what a macro of another crate puts there, does no harm: if
//! `link::order` then comes to such a fn, its code is made at that point, see `Walk::made_late`. That is only slower,
//! `--time` shows how often.
use crate::{
    glob::*,
    inline::Mix,
    lex::{k, kw, s},
    lint::{angles, close, regions},
};
use std::{collections::HashSet, hash::BuildHasherDefault};

struct Names<'g> {
    g: &'g G,
    /// By symbol: the last fn with that name, less `G::base.fns`, + 1; 0 also if the name was seen.
    of: Vec<u32>,
    /// By fn: the one before it with the same name, like that.
    before: Vec<u32>,
    idle: Vec<bool>,
    todo: Vec<u32>,
    /// `Func::sig` of all fns: where the `(` is.
    known: HashSet<u32, BuildHasherDefault<Mix>>,
}

impl Names<'_> {
    /// Notes the names in a body. All bodies are read here, so what most tokens are goes first.
    fn read_body(&mut self, mut p: u32, end: u32) {
        let g = self.g;
        while p < end {
            let t = g.tok(p);
            match t & 63 {
                // Most names are of no fn.
                k::IDENT if self.of.get((t >> 6) as usize).is_some_and(|i| *i != 0) => {
                    if g.tok(p - 1) != kw(s::FN) {
                        self.name(t >> 6);
                    }
                }
                k::GAP => p += (t >> 6).max(1) - 1,
                _ if t == k::HASH && g.tok(p + 1) & 63 == k::LB => p = close(g, p + 1),
                _ => {}
            }
            p += 1;
        }
    }
    /// Notes the names from `p` to `end`, without those between `{` and `}` of `skip`, which is sorted.
    fn read_outside(&mut self, mut p: u32, end: u32, skip: &[(u32, u32)]) {
        let g = self.g;
        let mut skip = skip[skip.partition_point(|x| x.0 < p)..].iter().peekable();
        while p < end {
            if let Some(x) = skip.next_if(|x| x.0 <= p) {
                p = p.max(x.1);
                continue;
            }
            let t = g.tok(p);
            match t & 63 {
                k::GAP => {
                    p += (t >> 6).max(1);
                    continue;
                }
                // `#[tokio::main]` is no call of `main`.
                _ if t == k::HASH && g.tok(p + 1) & 63 == k::LB => p = close(g, p + 1),
                // What is no fn of the crate is the text that an attribute like `#[tokio::main]` was given, or cut out.
                k::KW
                    if t == kw(s::FN)
                        && g.tok(p + 1) & 63 == k::IDENT
                        && !self
                            .known
                            .contains(&if g.tok(p + 2) == k::LT { angles(g, p + 2) } else { p + 2 }) =>
                {
                    while !matches!(g.tok(p) & 63, k::LC | k::SEMI | k::RC | k::EOF) && p < end {
                        p = if g.tok(p) & 63 == k::LP { close(g, p) } else { p } + 1;
                    }
                    if g.tok(p) & 63 == k::LC {
                        p = close(g, p);
                    }
                }
                k::IDENT if g.tok(p - 1) != kw(s::FN) => self.name(t >> 6),
                _ => {}
            }
            p += 1;
        }
    }
    fn name(&mut self, n: u32) {
        let mut i = self.of.get_mut(n as usize).map_or(0, std::mem::take);
        while i != 0 {
            self.call(i - 1);
            i = self.before[i as usize - 1];
        }
    }
    fn call(&mut self, i: u32) {
        if std::mem::take(&mut self.idle[i as usize]) {
            self.todo.push(i);
        }
    }
}

/// By fn from `G::base.fns` to `end`: is it one that nobody calls?
pub fn find(g: &G, end: u32) -> Vec<bool> {
    let lo = g.base.fns;
    let body = |i: usize| {
        let b = g.fns[lo as usize + i].body;
        (b, b + (g.tok(b) >> 6))
    };
    let may = |i: &usize| {
        let f = &g.fns[lo as usize + i];
        f.body != 0 && f.import == 0 && f.tr == 0 && !g.is_short(lo + *i as u32)
    };
    let mut idle = vec![false; (end - lo) as usize];
    let list: Vec<usize> = (0..idle.len()).filter(may).collect();
    if list.is_empty() {
        return idle;
    }
    let mut n = Names {
        g,
        of: vec![0; g.syms.count()],
        before: vec![0; idle.len()],
        idle: vec![],
        todo: vec![],
        known: (lo as usize..g.fns.len()).map(|f| g.fns[f].sig).collect(),
    };
    for &i in &list {
        idle[i] = true;
        let name = g.fns[lo as usize + i].name as usize;
        if let Some(x) = n.of.get_mut(name) {
            n.before[i] = std::mem::replace(x, i as u32 + 1);
        } else {
            idle[i] = false;
        }
    }
    n.idle = idle;
    let mut bodies: Vec<(u32, u32)> = list.iter().map(|i| body(*i)).collect();
    bodies.sort_unstable();
    for (a, b) in regions(g, true) {
        n.read_outside(a.max(1), b, &bodies);
    }
    let tests = if *g.testing {
        g.test_fns().iter().map(|t| t.f).collect()
    } else {
        vec![]
    };
    // The compiler calls these, by the `main` that it makes.
    let macros: Vec<u32> = if *g.procmac {
        g.mac_fns().iter().map(|m| m.f).collect()
    } else {
        vec![]
    };
    // A C library may ask for what has a name for the linker.
    let named: Vec<u32> = g
        .exports
        .lock()
        .unwrap()
        .iter()
        .map(|x| x.0)
        .filter(|f| f & crate::attr::OWN == 0)
        .collect();
    // What the system starts is a fn made around `main`, with the same signature.
    let main: Vec<u32> = if *g.main == NONE || *g.testing {
        vec![]
    } else {
        let sig = g.fns[*g.main as usize].sig;
        list.iter()
            .map(|i| lo + *i as u32)
            .filter(|f| g.fns[*f as usize].sig == sig)
            .collect()
    };
    for f in g.roots().into_iter().chain(main).chain(named).chain(tests).chain(macros) {
        if (lo..end).contains(&f) {
            n.call(f - lo);
        }
    }
    while let Some(i) = n.todo.pop() {
        let (a, b) = body(i as usize);
        n.read_body(a, b);
    }
    n.idle
}
