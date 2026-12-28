//! Which macros may make items, by name: what has a call of one in a body must wait until macros are known.
use super::*;
use crate::lex::*;
use std::ops::Range;

/// Is `name!` at `q` a call? Among the arguments of a macro it may be a mere word, before a fragment for instance:
/// `fill!(slice! $t)`.
pub fn called(g: &G, q: u32) -> bool {
    matches!(g.tok(call_group(g, q)).kind(), k::LP | k::LB | k::LC)
}
/// May the call of the macro named at `q` make items, going by its name or its arguments?
pub(super) fn may_make_items(g: &G, q: u32) -> bool {
    // All at once: every call in every body is read here.
    let tells = |q: u32| {
        let t = g.tok(q);
        g.item_kw(q) || matches!(t.kind(), k::MACID | k::IDENT) && g.mac.makes(t.payload())
    };
    let open = call_group(g, q);
    called(g, q) && (makes_items(g, q) || (open..open + g.tok(open).payload()).any(tells))
}
/// Is the name of a macro that makes items an argument of the call at `q`? In `each_code!(kinds)` it is `each_code`
/// that calls `kinds`.
fn is_given_maker(g: &G, q: u32) -> bool {
    let open = call_group(g, q);
    (open..open + g.tok(open).payload()).any(|q| g.tok(q).kind() == k::IDENT && g.mac.makes(g.tok(q).payload()))
}
/// Is there the name of a macro at `q` that makes items?
pub(super) fn makes_items(g: &G, q: u32) -> bool {
    let t = g.tok(q);
    t.kind() == k::MACID && g.mac.makes(t.payload())
}
/// The bracket after the name of a macro at `q`, and that of a new one for `macro_rules`.
pub fn call_group(g: &G, q: u32) -> u32 {
    q + 2 + (g.tok(q + 2).kind() == k::IDENT) as u32
}
/// The token behind the call `m!(..)` of a macro at `q`.
pub fn past_call(g: &G, q: u32) -> u32 {
    let open = call_group(g, q);
    if called(g, q) {
        open + 1 + g.tok(open).payload()
    } else {
        open + 1
    }
}
/// The arguments of the call at `q` of a macro, brackets and all but the last, if it has some.
fn arguments(g: &G, q: u32) -> Option<Range<u32>> {
    let open = call_group(g, q);
    opens(g.tok(open)).then(|| open..open + g.tok(open).payload())
}
/// Which macros of the file at `p..end`, that another one has asked for, make items?
#[cold]
pub(super) fn late_macros(g: &G, p: u32, end: u32) {
    let is_rules = |q: &u32| g.tok(*q) == tok(k::MACID, s::MACRO_RULES) && g.tok(q + 2).kind() == k::IDENT;
    let mut left: Vec<u32> = (p..end).filter(is_rules).collect();
    loop {
        let before = left.len();
        left.retain(|q| {
            let sym = g.tok(q + 2).payload();
            if g.mac.makes(sym) {
                return false;
            }
            let makes = arguments(g, *q).is_some_and(|mut rules| rules.any(|q| g.item_kw(q) || makes_items(g, q)));
            if makes {
                g.mac.more.lock().unwrap().push(sym);
                g.mac.grown.store(true, Relaxed);
            }
            !makes
        });
        if left.len() == before {
            break;
        }
    }
}
/// Is there a `$name` in `rules` that they do not declare?
#[cold]
fn lends(g: &G, rules: Range<u32>) -> bool {
    let is_variable = |q: &u32| g.tok(*q) == odd::DOLLAR && g.tok(q + 1).kind() == k::IDENT;
    let is_declared = |q: &u32| g.tok(q + 2) == k::COLON;
    let variables = rules.filter(is_variable);
    let own: Vec<u32> = variables.clone().filter(is_declared).map(|q| g.tok(q + 1)).collect();
    let mut others = variables.filter(|q| !is_declared(q)).map(|q| g.tok(q + 1));
    others.any(|name| name != tok(k::IDENT, s::CRATE) && !own.contains(&name))
}

/// The tokens of the walks that `chunks` are of.
fn walked(chunks: &[Chunk]) -> impl Iterator<Item = Range<u32>> + '_ {
    chunks.iter().filter_map(|c| Some(c.walk_from..c.args?.end))
}
/// `f` for each token within brackets in what `chunks` are of.
fn in_brackets(g: &G, chunks: &[Chunk], mut f: impl FnMut(u32)) {
    for Range { start: mut p, end } in walked(chunks) {
        while p < end {
            if opens(g.tok(p)) {
                (p + 1..p + g.tok(p).payload()).for_each(&mut f);
                p += g.tok(p).payload();
            }
            p += 1;
        }
    }
}
/// Each `macro_rules` within brackets in what `chunks` are of. The lexer has noted them, as they are rare: to look for
/// them is a loop over all tokens, on one thread.
fn rules_at(g: &G, chunks: &[Chunk]) -> Vec<u32> {
    let is_rules = |q: u32| g.tok(q) == tok(k::MACID, s::MACRO_RULES);
    let is_inside = |q: u32| walked(chunks).any(|tokens| tokens.contains(&q));
    let spots = g.syms.spots.lock().unwrap();
    let mut found: Vec<u32> = spots
        .iter()
        .filter_map(|p| u32::try_from(p.checked_sub(g.toks.address())? / 4).ok())
        .filter(|q| is_inside(*q) && is_rules(*q))
        .collect();
    found.sort_unstable();
    found.dedup();
    if cfg!(debug_assertions) {
        in_brackets(g, chunks, |q| {
            assert!(
                !is_rules(q) || !is_inside(q) || found.binary_search(&q).is_ok(),
                "a `macro_rules` that was not noted"
            );
        });
    }
    found
}

/// A macro that is defined in a body. It is not known by more than its tokens.
struct LocalRules {
    name: u32,
    rules: Range<u32>,
}
/// Which macros may make items, by symbol, as far as that is known or feared.
struct Makers {
    names: Vec<bool>,
    /// Is any of them set?
    has_any: bool,
    local: Vec<LocalRules>,
}
impl Makers {
    /// Was it not there?
    fn add(&mut self, name: u32) -> bool {
        self.has_any = true;
        !std::mem::replace(&mut self.names[name as usize], true)
    }
    fn has(&self, name: u32) -> bool {
        self.names[name as usize]
    }
    /// Those of other crates, and the ones of the compiler.
    fn outside(g: &G) -> Self {
        let mut makers = Makers { names: vec![false; g.syms.count()], has_any: false, local: vec![] };
        // A `macro_rules!` that its crate keeps to itself is not meant here; a `macro` may be, by its path.
        for m in g.macs_below().map(|i| &g.mac.defs[i]) {
            if m.items && (m.exported || g.core.peek().0 == 0 || m.path) {
                makers.add(m.name);
            }
        }
        for x in g.mac.renamed.iter() {
            makers.add(x.0);
        }
        // The expression in such a file may be a block with items.
        if g.syms.includes.load(Relaxed) {
            makers.add(s::INCLUDE);
        }
        makers
    }
    /// Finds the macros defined in bodies.
    fn find_local(&mut self, g: &G, chunks: &[Chunk]) {
        if g.syms.rules.load(Relaxed) {
            for q in rules_at(g, chunks) {
                if let Some(rules) = arguments(g, q).filter(|_| g.tok(q + 2).kind() == k::IDENT) {
                    self.local.push(LocalRules { name: g.tok(q + 2).payload(), rules });
                }
            }
        }
        if g.feat(Feature::DeclMacro) {
            in_brackets(g, chunks, |q| {
                if g.tok(q) == kw(s::MACRO) && g.tok(q + 1).kind() == k::IDENT {
                    let rules = q + 2..g.skip_item(q);
                    self.local.push(LocalRules { name: g.tok(q + 1).payload(), rules });
                }
            });
        }
    }
    /// Macros of files or of foreign macros are not known yet. Any that is called and not known may be one of them.
    fn guess(&mut self, g: &G, chunks: &[Chunk]) {
        let mut known = vec![false; self.names.len()];
        let mut guess = vec![false; self.names.len()];
        let others = g.macs_below().map(|i| g.mac.defs[i].name);
        let local = self.local.iter().map(|m| m.name);
        let own = macros(chunks).map(|m| m.name);
        for name in others.chain(local).chain(own).chain([s::MACRO_RULES]) {
            known[name as usize] = true;
        }
        let mut may_be = |makers: &mut Self, name: u32| {
            if !known[name as usize] && makers.add(name) {
                guess[name as usize] = true;
            }
        };
        let callers = self.callers_of_given(g, chunks);
        for q in walked(chunks).flatten().filter(|q| g.tok(*q).kind() == k::MACID) {
            let name = g.tok(q).payload();
            may_be(self, name);
            if callers.contains(&name) {
                names_given(g, q).for_each(|name| may_be(self, name));
            }
        }
        g.mac.guess.tell(guess);
    }
    /// The macros of this crate with `$name!(..)` in their rules: any name that a call of one has may be that of a
    /// macro that makes items.
    fn callers_of_given(&self, g: &G, chunks: &[Chunk]) -> Vec<u32> {
        let calls_named = |rules: &Range<u32>| {
            rules
                .clone()
                .any(|q| g.tok(q) == odd::DOLLAR && g.tok(q + 1).kind() == k::MACID)
        };
        let local = self.local.iter().filter(|m| calls_named(&m.rules)).map(|m| m.name);
        local.chain(macros(chunks).filter(|m| m.calls_named).map(|m| m.name)).collect()
    }
    /// Adds the macros of this crate that make items, or call one that does, until there are no more.
    fn spread(&mut self, g: &G, chunks: &[Chunk]) {
        let mut renamed = vec![];
        loop {
            // As it was before this round.
            let had_any = self.has_any;
            let mut has_more = false;
            for m in macros(chunks) {
                if !self.has(m.name) && m.makes_items(&self.names) {
                    has_more |= self.add(m.name);
                }
            }
            for i in 0..self.local.len() {
                let LocalRules { name, ref rules } = self.local[i];
                let makes = |q| g.item_kw(q) || g.tok(q).kind() == k::MACID && self.has(g.tok(q).payload());
                if !self.has(name) && (rules.clone().any(makes) || had_any && lends(g, rules.clone())) {
                    has_more |= self.add(name);
                }
            }
            // `use a as b;`
            if self.has_any {
                for i in imports(chunks).filter(|i| i.name != i.sym) {
                    if self.has(i.sym) && self.add(i.name) {
                        has_more = true;
                        if VisRef::of_bits(i.vis) == VisRef::EVERYWHERE {
                            renamed.push((i.name, g.root.peek()));
                        }
                    }
                }
            }
            if !has_more {
                break;
            }
        }
        if !renamed.is_empty() {
            g.mac.renamed.get_mut().append(&mut renamed);
        }
    }
    /// `macro_rules! $name` in the rules of a macro: what its calls name may be a macro that makes items.
    fn add_given(&mut self, g: &G, chunks: &[Chunk]) {
        let names_new = |open: u32| {
            (open..open + g.tok(open).payload())
                .any(|q| g.tok(q) == tok(k::MACID, s::MACRO_RULES) && g.tok(q + 2) == odd::DOLLAR)
        };
        let local = self.local.iter().filter(|m| names_new(m.rules.start)).map(|m| m.name);
        let marked = marked(chunks).filter(|m| m.defines() && names_new(m.open)).map(|m| m.name);
        let definers: Vec<u32> = local.chain(marked).collect();
        if definers.is_empty() {
            return;
        }
        for q in walked(chunks).flatten().filter(|q| g.tok(*q).kind() == k::MACID) {
            let name = g.tok(q).payload();
            if definers.contains(&name) && self.has(name) {
                names_given(g, q).for_each(|name| {
                    self.add(name);
                });
            }
        }
    }
}
/// The names in the arguments of the call at `q`.
fn names_given(g: &G, q: u32) -> impl Iterator<Item = u32> + '_ {
    let names = arguments(g, q).into_iter().flatten().filter(|q| g.tok(*q).kind() == k::IDENT);
    names.map(|q| g.tok(q).payload())
}
/// The `macro_rules!` between the items of `chunks`.
pub(super) fn marked(chunks: &[Chunk]) -> impl Iterator<Item = &'static Macro> + '_ {
    let marks = chunks.iter().flat_map(|c| &c.marks);
    marks.filter_map(|m| if let Mark::Macro(m, _) = m { Some(*m) } else { None })
}
/// These and the `macro`s.
fn macros(chunks: &[Chunk]) -> impl Iterator<Item = &'static Macro> + '_ {
    marked(chunks).chain(
        chunks
            .iter()
            .flat_map(|c| &c.pieces)
            .flat_map(|p| p.macros.iter().map(|m| m.is)),
    )
}
fn imports(chunks: &[Chunk]) -> impl Iterator<Item = &Import> {
    chunks.iter().flat_map(|c| &c.pieces).flat_map(|p| &p.imports)
}

/// The items and calls that are holes, but for the last token of each, in the order of the source.
struct Waiting(Vec<Range<u32>>);
impl Waiting {
    fn of(g: &G, chunks: &[Chunk]) -> Self {
        let holes = chunks.iter().flat_map(|c| &c.pieces).filter_map(|p| p.hole.as_ref());
        let mut all: Vec<Range<u32>> = holes
            .map(|hole| {
                let q = behind_attributes(g, hole.p);
                let end = if at_mac(g, q) {
                    let name = (q..).find(|q| g.tok(*q).kind() == k::MACID).unwrap();
                    let open = call_group(g, name);
                    open + g.tok(open).payload()
                } else {
                    g.skip_item(q)
                };
                hole.p..end
            })
            .collect();
        all.sort_unstable_by_key(|hole| (hole.start, hole.end));
        Waiting(all)
    }
    fn has(&self, q: u32) -> bool {
        let next = self.0.partition_point(|hole| hole.start <= q);
        self.0[..next].last().is_some_and(|hole| q < hole.end)
    }
    /// May one of them ask for a file? The arguments of a call may have `mod a;`.
    fn may_have_file(&self, g: &G) -> bool {
        let is_file = |q: u32| g.tok(q) == kw(s::MOD) && g.tok(q + 1).kind() == k::IDENT && g.tok(q + 2) == k::SEMI;
        self.0.iter().any(|hole| hole.clone().any(is_file))
    }
}
/// The calls in `tokens` of macros that may make items, by their name or one they are given.
fn calls_in(g: &G, tokens: Range<u32>) -> Vec<u32> {
    // Few blocks have a call at all.
    const BLOCK: usize = 32;
    let is_call =
        |q: &u32| g.tok(*q).kind() == k::MACID && called(g, *q) && (makes_items(g, *q) || is_given_maker(g, *q));
    let mut calls = vec![];
    for from in tokens.clone().step_by(BLOCK) {
        let end = (from + BLOCK as u32).min(tokens.end);
        if g.toks_at(from, end).any(|t| t.kind() == k::MACID) {
            calls.extend((from..end).filter(is_call));
        }
    }
    calls
}
/// Calls in bodies of macros that make items: what is around them must wait until macros are known. That is rare, so
/// the walk of a chunk does not look at calls; here the chunks with some are walked once more.
pub fn in_bodies(g: &G, chunks: &mut [Chunk]) {
    let mut makers = Makers::outside(g);
    makers.find_local(g, chunks);
    // Calls between items, and impls that are holes, wait anyway.
    let waiting = Waiting::of(g, chunks);
    if g.mac.procs.peek() && !waiting.0.is_empty() || waiting.may_have_file(g) {
        makers.guess(g, chunks);
    }
    makers.spread(g, chunks);
    let has_any = makers.has_any;
    if has_any {
        let imported = imports(chunks).map(|i| i.name);
        g.mac.covers.tell(
            imported
                .filter(|name| makers.names.get(*name as usize) == Some(&true))
                .collect(),
        );
        makers.add_given(g, chunks);
    }
    if !has_any && chunks.iter().all(|c| c.calls.is_empty()) {
        return;
    }
    g.mac.items.tell(makers.names);
    for i in 0..chunks.len() {
        let Some(args) = chunks[i].args else { continue };
        let from = chunks[i].walk_from;
        let of_walk = chunks.iter().filter(|c| c.walk_from == from);
        let mut calls: Vec<u32> = of_walk.flat_map(|c| c.calls.iter().copied()).collect();
        if has_any {
            calls.extend(calls_in(g, from..args.end));
        }
        calls.retain(|q| !waiting.has(*q));
        if calls.is_empty() {
            continue;
        }
        calls.sort_unstable();
        chunks[i].args = None;
        let mut new = walk_again(g, from, args, calls);
        for c in chunks.iter_mut().filter(|c| c.walk_from == from) {
            let new = std::mem::take(&mut new[c.nth]);
            // There may be more modules now, so what counts them is new too.
            (c.mods, c.end, c.paths, c.marks, c.pieces) = (new.mods, new.end, new.paths, new.marks, new.pieces);
            if c.is_unnamed {
                c.unname();
            }
        }
    }
}
