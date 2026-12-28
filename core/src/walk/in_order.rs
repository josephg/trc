//! All holes of a crate, once its chunks are in a row: which macros each of them sees, and filling them.
use super::*;
use crate::lex::*;

/// The code behind `h`, which has an entry in the scope, sees what it defined. Between the rounds, so that nothing
/// depends on who is first.
pub fn link(g: &G, h: &Hole, r: &Filled) -> bool {
    if h.has_entry && h.before(g) != r.head {
        h.scope.set_before(g, r.head);
    }
    h.has_entry
}
/// What was still to be expanded before a call must not have made another macro of its name.
pub fn passed(g: &G) {
    let mut calls = std::mem::take(&mut *g.mac.passed.lock().unwrap());
    calls.sort_unstable();
    for passed in calls {
        let last = passed.scope.find(g, passed.name);
        if last.is_some_and(|id| g.mac_of(id).open != passed.open) {
            fail(passed.call, format!("`{}` is ambiguous", g.name(passed.name)));
        }
    }
}
/// Takes the entries without a name out of the way: each derive of a foreign macro has one, and most define no macro.
#[cold]
pub fn shorten(g: &G) {
    // Others have done that with theirs.
    let first = if g.win.no == 0 { 0 } else { g.win.rows.0 };
    TextScope::shorten(g, first);
    for entry in g.mac.log.get_mut() {
        entry.1 = TextScope::of_bits(entry.1).real(g).bits();
    }
}
/// Fills holes.
pub fn expand(g: &G, holes: &[Hole]) -> Vec<Result<Filled, CompileError>> {
    let new = || Collect::of_holes(g, X::new(g));
    let mut c = new();
    let mut fill = |hole| {
        let r = guard(|| c.fill(hole));
        if r.is_err() {
            c = new();
        }
        r
    };
    holes.iter().map(&mut fill).collect()
}

/// The walk through the marks of all chunks.
struct InOrder<'g> {
    g: &'g G,
    c: Collect<'g>,
    /// The scope at the mark, and the log of the scopes so far.
    scope: Scope,
    /// The number of the mark: `Macro::order`.
    order: u32,
    /// By symbol: macros that make macros, as far as that shows in their rules; and all so far.
    makes: Vec<bool>,
    known: Vec<bool>,
    found: Ordered,
}
/// What it finds.
#[derive(Default)]
struct Ordered {
    /// See `Shared::log`.
    log: Vec<(u32, u32)>,
    /// What became of each hole, or `None` for those that are to be filled later, `left`.
    filled: Vec<Option<Filled>>,
    left: Vec<Hole>,
    /// The names of the macros that were exported.
    exports: Vec<u32>,
}

impl<'g> InOrder<'g> {
    fn new(g: &'g G) -> Self {
        InOrder {
            g,
            c: Collect::of_holes(g, X::new(g)),
            scope: Scope::default(),
            order: 0,
            makes: vec![false; g.syms.count()],
            known: vec![false; g.syms.count()],
            found: Ordered::default(),
        }
    }
    /// `ids`: numbers of the macros in the marks. `fill_all`: also the holes that seem to define no macro.
    fn go(mut self, chunks: &[Chunk], mods: &[Mods], ids: &[u32], fill_all: bool) -> Ordered {
        let mut ids = ids.iter();
        for (chunk, mods) in chunks.iter().zip(mods) {
            let mut left = chunk.pieces.iter().filter_map(|p| p.hole.as_ref());
            for mark in &chunk.marks {
                self.order += 1;
                match mark {
                    Mark::Open { macro_use } => self.scope.enter(*macro_use),
                    Mark::Start { at, macro_use } => self.scope.start(*at, *macro_use),
                    Mark::Close(p) => self.scope.leave(*p),
                    Mark::Uses(_) => {}
                    Mark::Macro(m, after) => self.define(m, *ids.next().unwrap(), *after),
                    Mark::Hole => {
                        let hole = left.next().unwrap();
                        let module = ModuleRef::own(mods.module(hole.module));
                        self.fill(Hole { module, ..*hole }, fill_all);
                    }
                }
            }
        }
        self.found.log = self.scope.log;
        self.found
    }
    fn define(&mut self, m: &'static Macro, id: u32, after: u32) {
        m.order.store(self.order, Relaxed);
        self.makes[m.name as usize] = m.makes(&self.makes);
        self.known[m.name as usize] = true;
        if m.exported {
            self.export(ExportedMacro { name: m.name, id, at: after });
        }
        self.scope.define(self.g, m.name, id, after);
    }
    fn export(&mut self, m: ExportedMacro) {
        export(self.g, m);
        self.found.exports.push(m.name);
    }
    /// Fills `hole` if it may define macros, or leaves it for later.
    fn fill(&mut self, hole: Hole, fill_all: bool) {
        let g = self.g;
        let mut hole = Hole { scope: self.scope.head, order: self.order, ..hole };
        // The macro, if it is a call.
        let name = at_mac(g, hole.p).then(|| (hole.p..).find(|q| g.tok(*q).kind() == k::MACID).unwrap());
        let sym = name.map(|q| g.tok(q).payload());
        if sym.is_some_and(|sym| fill_all || hole.has_rules || self.makes[sym as usize]) {
            let filled = self.c.fill(&hole);
            filled.exports.iter().for_each(|m| self.export(*m));
            filled.uses.iter().for_each(|uses| macro_uses(g, uses));
            self.scope.log.extend(&filled.log);
            self.scope.head = filled.head;
            self.found.filled.push(Some(filled));
            return;
        }
        // Perhaps an import names it.
        let may_be_import = match sym {
            Some(sym) => {
                name != Some(hole.p) || !self.known[sym as usize] && g.names.get(CORE, MACSYM | sym).ty.is_none()
            }
            None => g.mac.procs.peek(),
        };
        if may_be_import {
            self.scope.wait(g, hole.p);
            (hole.scope, hole.has_entry) = (self.scope.head, true);
        }
        self.found.left.push(hole);
        self.found.filled.push(None);
    }
}

/// Goes through definitions and calls of macros in the order of the source, which gives the textual scope of each call,
/// and fills the holes: those that may define macros at once, the others afterwards. That is a guess. If one of the
/// others does define a macro, all are done one after the other.
pub fn scopes(g: &G, chunks: &[Chunk], mods: &[Mods]) -> Vec<Vec<Piece>> {
    let ids: Vec<u32> = marked(chunks).map(|m| g.mac.add(m)).collect();
    for (chunk, mods) in chunks.iter().zip(mods) {
        for piece in &chunk.pieces {
            decls(g, piece, mods);
        }
    }
    let in_order = |fill_all| {
        let ordered = InOrder::new(g).go(chunks, mods, &ids, fill_all);
        let rest = expand(g, &ordered.left);
        (ordered, rest)
    };
    let (mut ordered, mut rest) = in_order(false);
    // An error before it counts first.
    let first = rest.iter().find(|r| r.as_ref().map_or(true, |r| r.leaks));
    if matches!(first, Some(Ok(_))) {
        for name in &ordered.exports {
            g.names.set(g.root.peek(), MACSYM | *name, 0, Def::NONE);
        }
        (ordered, rest) = in_order(true);
    }
    for (hole, filled) in ordered.left.iter().zip(&rest) {
        if let Ok(filled) = filled {
            link(g, hole, filled);
        }
    }
    let log = g.mac.log.get_mut();
    log.append(&mut ordered.log);
    let mut rest = rest.into_iter();
    let mut pieces = vec![];
    for filled in ordered.filled {
        let filled = filled.unwrap_or_else(|| {
            let filled = rest.next().unwrap().unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)));
            log.extend(&filled.log);
            filled
        });
        g.mac
            .made
            .get_mut()
            .extend(filled.made.into_iter().map(<(u32, u32, u32)>::from));
        pieces.push(filled.pieces);
    }
    pieces
}
