//! `use`, `extern crate` and `macro`.
use super::{items::Head, *};
use crate::{attr, lex::*};

/// Where a path in a `use` has come to: its last step, as `Step::up` has it, or 0 if there is none yet.
type Last = u32;

impl Collect<'_> {
    /// `use a::{b, c as d};`, with the cursor behind the keyword.
    pub(super) fn use_item(&mut self, h: &Head) {
        self.use_tree(0, h.vis);
        self.want(k::SEMI, "`;`");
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
    /// One more step, `sym`, behind step `up`: its number.
    #[inline]
    fn step(&mut self, up: Last, sym: u32, tok: u32) -> Last {
        self.found.steps.push(Step { up, sym, tok });
        self.found.steps.len() as u32
    }
    fn step_at(&self, last: Last) -> Step {
        self.found.steps[last as usize - 1]
    }
    /// What follows in a `use` after the path that ends with step `up`.
    fn use_tree(&mut self, mut up: Last, vis: VisRef) {
        let from = self.p;
        loop {
            let at = self.p;
            let t = self.t();
            match t.kind() {
                k::PATH if up == 0 => up = self.leading_path(),
                k::STAR => return self.glob(up, vis),
                k::LC => return self.use_group(up, vis),
                k::IDENT | k::KW => {
                    self.p += 1;
                    let sym = t.payload();
                    let is_self = sym == s::SELF && up != 0;
                    let goes_on = self.t() == k::PATH;
                    if !is_self {
                        up = self.step(up, sym, at);
                    }
                    if goes_on {
                        self.p += 1;
                        continue;
                    }
                    let name = self.renamed().unwrap_or_else(|| {
                        let last = self.step_at(up);
                        if self.g.tok(last.tok).kind() == k::KW {
                            fail(at, "imports need to be explicitly named");
                        }
                        last.sym
                    });
                    return self.import(up, name, vis, if is_self { TYPE_ONLY } else { only_types(name) });
                }
                // Where a tree begins, also one in the braces of another, but not behind a `::`.
                k::NTO if at == from => {
                    up = self.use_fragment(up);
                    if self.eat(k::PATH) {
                        continue;
                    }
                    let name = self.renamed().unwrap_or_else(|| self.step_at(up).sym);
                    return self.import(up, name, vis, only_types(name));
                }
                k::PATH => fail(at, "the crate root in paths can only be used in start position"),
                _ => crate::fail::syntax(at, "expected path"),
            }
        }
    }
    /// The `::` that a path begins with: a step of its own, see `imports::first`.
    fn leading_path(&mut self) -> Last {
        let at = self.p;
        self.p += 1;
        let is_glob = self.t() == k::STAR;
        // In edition 2015 it is the root of this crate.
        let is_root = self.g.e15.0 && is_glob;
        if is_glob && !is_root {
            fail(at, "cannot glob-import all possible crates");
        }
        self.step(0, if is_root { s::CRATE } else { s::UNDERSCORE }, at)
    }
    /// The `*` behind step `up`.
    fn glob(&mut self, mut up: Last, vis: VisRef) {
        let at = self.p;
        self.p += 1;
        if up == 0 {
            if !self.g.e15.0 {
                fail(at, "bare glob");
            }
            up = self.step(up, s::CRATE, at);
        }
        self.import(up, 0, vis, GLOB);
    }
    /// The trees in braces behind step `up`.
    fn use_group(&mut self, up: Last, vis: VisRef) {
        let end = self.p + self.t().payload();
        self.p += 1;
        // `a::{}`: there must be an `a`.
        if self.p == end && up != 0 && self.g.tok(self.step_at(up).tok).kind() == k::IDENT {
            self.import(up, s::UNDERSCORE, VisRef::within(self.m), TYPE_ONLY);
        }
        while self.p < end {
            self.use_tree(up, vis);
            if self.p < end {
                self.want(k::COMMA, "`,`");
            }
        }
        self.p = end + 1;
    }
    /// A `$p:path` in a `use`, behind the step `up`: its last step.
    #[cold]
    fn use_fragment(&mut self, mut up: Last) -> Last {
        let end = self.p + self.t().payload();
        self.p += 1;
        if self.t() == k::PATH && up == 0 {
            up = self.step(up, s::UNDERSCORE, self.p);
            self.p += 1;
        }
        loop {
            let t = self.t();
            if self.p >= end || !matches!(t.kind(), k::IDENT | k::KW) {
                crate::fail::syntax(self.p, "expected identifier");
            }
            up = self.step(up, t.payload(), self.p);
            self.p += 1;
            if self.p >= end || self.t() != k::PATH {
                break;
            }
            self.p += 1;
        }
        if self.p < end {
            crate::fail::syntax(self.p, "unexpected generic arguments in path");
        }
        self.p = end + 1;
        up
    }
    /// Imports what the path that ends with step `up` names, as `name`.
    fn import(&mut self, up: Last, name: u32, vis: VisRef, flags: u8) {
        let last = self.step_at(up);
        self.found.imports.push(Import {
            module: self.m.in_row(),
            up: last.up,
            sym: last.sym,
            tok: last.tok,
            name,
            vis: vis.in_row(),
            flags,
        });
    }

    /// `extern crate name as other;`, with the cursor at `crate`.
    #[cold]
    pub(super) fn extern_crate(&mut self, h: &Head) {
        self.p += 1;
        let (g, tok, is_own) = (self.g, self.p, self.t() == kw(s::SELF));
        let sym = if is_own {
            self.p += 1;
            s::CRATE
        } else {
            self.ident()
        };
        let name = match self.renamed() {
            Some(name) => name,
            None if is_own => fail(tok, "`extern crate self;` requires renaming"),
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
        if !is_own && matches!(g.name(sym), "core" | "std" | "alloc") && g.krate(g.root.peek(), sym).is_none() {
            if name != sym && name != s::UNDERSCORE {
                crate::fail::unsupported(tok, "unsupported: another name for a crate of the library");
            }
            return;
        }
        if h.attributes.uses_macros() {
            self.macros_of_crate(h, sym);
        }
        let up = if is_own { 0 } else { self.step(0, s::UNDERSCORE, tok) };
        self.found.imports.push(Import {
            module: self.m.in_row(),
            up,
            sym,
            tok,
            name,
            vis: h.vis.in_row(),
            flags: TYPE_ONLY | XCRATE,
        });
        self.found.xcrates += 1;
    }
    /// `#[macro_use]` at the `extern crate` of `krate`.
    fn macros_of_crate(&mut self, h: &Head, krate: u32) {
        let g = self.g;
        let is_at_root = match self.m.get() {
            Near::Own(number) => !self.in_chunk() && ModId::at(number) == g.root.peek(),
            _ => true,
        };
        if !is_at_root {
            fail(h.start, "an `extern crate` loading macros into the current crate must be at the crate root");
        }
        let uses = MacroUses { krate, only: attr::uses(g, &h.attributes) };
        match &mut self.what {
            Walks::Chunk(walk) => walk.marks.push(Mark::Uses(uses)),
            Walks::Hole(walk) => walk.now.uses.push(uses),
        }
    }

    /// `macro name(..) { .. }` or `macro name { (..) => { .. } .. }`, with the cursor behind the keyword: an item like
    /// others, found by path and not by where it is.
    #[cold]
    pub(super) fn macro_item(&mut self, h: &Head) {
        let (g, p) = (self.g, h.at - 1);
        let Definition { name, open, after } = decl(g, p);
        g.needs(p, Feature::DeclMacro);
        g.syms.macs.store(true, Relaxed);
        let m = if h.attributes.builtin_macro() {
            Macro::builtin(name, 0)
        } else {
            define(g, name, open, DefinedIn::Items, self.depth())
        };
        // Until its module is known: is it to have the hygiene of a `macro`?
        if m.native == Native::No && !h.attributes.has(Attribute::SemiOpaque) {
            m.set_defined_in(DefinedIn::Module(ModId::TOP));
        }
        self.found
            .macros
            .push(FoundMacro { is: Box::leak(Box::new(m)), module: self.m, vis: h.vis, tok: p + 1 });
        self.p = after;
    }
}

/// `use a as _` brings no name for a value.
fn only_types(name: u32) -> u8 {
    if name == s::UNDERSCORE {
        TYPE_ONLY
    } else {
        0
    }
}
