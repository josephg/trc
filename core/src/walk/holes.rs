//! Calls of macros where items are due: `macro_rules!`, holes, and what is read once a hole is filled.
use super::*;
use crate::lex::*;

/// What became of a hole.
pub struct Filled {
    pub pieces: Vec<Piece>,
    /// See `Shared::log`.
    pub log: Vec<(u32, u32)>,
    /// The scope behind it.
    pub head: TextScope,
    pub exports: Vec<ExportedMacro>,
    pub uses: Vec<MacroUses>,
    pub made: Vec<Made>,
    /// Does it change what macros the code after it sees?
    pub leaks: bool,
}
/// Macro number `id` is `name` at the root of the crate, for others. `at`: where its name is.
#[derive(Clone, Copy)]
pub struct ExportedMacro {
    pub name: u32,
    pub id: u32,
    pub at: u32,
}

impl<'g> Collect<'g> {
    /// In how many expansions the cursor is.
    pub(super) fn depth(&self) -> u32 {
        match &self.what {
            Walks::Chunk(_) => 0,
            Walks::Hole(walk) => walk.x.depth,
        }
    }
    /// The rest of the items goes into a new piece, after what is at `p`.
    pub(super) fn leave_hole(&mut self, p: u32, has_rules: bool) {
        let g = self.g;
        let mut hole = Hole {
            p,
            module: self.m,
            scope: TextScope::EMPTY,
            order: 0,
            depth: self.depth(),
            has_rules,
            has_entry: false,
        };
        match &mut self.what {
            Walks::Chunk(walk) => walk.marks.push(Mark::Hole),
            Walks::Hole(walk) => {
                let now = &mut walk.now;
                hole.order = now.order;
                hole.has_entry = g.mac.procs.peek() || at_mac(g, p);
                // It has a place in the scope already if it waited before.
                let again = now.again.filter(|(at, _)| hole.has_entry && *at == p);
                hole.scope = again.map_or_else(
                    || {
                        if hole.has_entry {
                            now.scope.wait(g, p);
                        }
                        now.scope.head
                    },
                    |(_, entry)| entry,
                );
            }
        }
        self.found.hole = Some(hole);
        self.done.push(std::mem::take(&mut self.found));
    }

    /// A macro where an item is due: `macro_rules!`, or a call, whose expansion `f` reads up to its end. `attributes`:
    /// in front of it. `may_wait`: until it is known.
    #[cold]
    #[inline(never)]
    pub fn mac(&mut self, attributes: &Attributes, may_wait: bool, f: &mut dyn FnMut(&mut Self, u32)) {
        let (g, p) = (self.g, self.p);
        if g.tok(p) == tok(k::MACID, s::MACRO_RULES) && g.tok(p + 2).kind() == k::IDENT {
            if !may_wait {
                fail(p, "macro definition is not supported in `trait`s or `impl`s");
            }
            return self.rules(attributes);
        }
        let name = (p..).find(|q| g.tok(*q).kind() == k::MACID).unwrap();
        let open = name + 2;
        if !matches!(g.tok(open).kind(), k::LP | k::LB | k::LC) {
            crate::fail::syntax(open, "expected one of `(`, `[`, or `{`");
        }
        let after = open + g.tok(open).payload() + 1;
        let end = if g.tok(open).kind() == k::LC {
            after
        } else {
            if g.tok(after) != k::SEMI {
                crate::follow::call_without_semicolon(g, open).raise();
            }
            after + 1
        };
        self.p = end;
        if self.in_chunk() {
            return self.leave_hole(p, (open..after).any(|q| g.tok(q) == tok(k::MACID, s::MACRO_RULES)));
        }
        let x = self.expander();
        if x.waits(p) {
            if may_wait {
                return self.leave_hole(p, false);
            }
            // Another macro in this impl or trait has made the call: all of it once more, later.
            if g.mac.last.load(Relaxed) {
                x.missing(name);
            }
            self.hole().now.is_unsure = true;
            return;
        }
        let made = x.call(p);
        self.read(made.tokens(), end, f);
        self.p = end;
    }
    /// The definition of a macro at the cursor.
    fn rules(&mut self, attributes: &Attributes) {
        let (g, p) = (self.g, self.p);
        let Definition { name, open, after } = rules(g, p);
        let depth = self.depth();
        if attributes.has(Attribute::BuiltinMacro { is_named: false })
            && !crate::inside()
            && !g.is_core()
            && g.names.get(CORE, MACSYM | name).ty.is_none()
        {
            fail(p, format!("cannot find a built-in macro with name `{}`", g.name(name)));
        }
        let mut m = if attributes.builtin_macro() {
            let mut m = Macro::builtin(name, depth);
            if crate::inside() && !g.is_core() && g.name(name) == "panic" {
                m.native = Native::StdPanic
            }
            m
        } else {
            define(g, name, open, DefinedIn::Items, depth)
        };
        m.exported = attributes.exports_macro();
        m.inner = attributes.has(Attribute::MacroExport { local_inner: true });
        self.p = after;
        match &mut self.what {
            Walks::Chunk(walk) => walk.marks.push(Mark::Macro(Box::leak(Box::new(m)), after)),
            Walks::Hole(walk) => {
                let now = &mut walk.now;
                m.order = now.order.into();
                let id = g.mac.add(Box::leak(Box::new(m)));
                if attributes.exports_macro() {
                    now.exports.push(ExportedMacro { name, id, at: p + 2 });
                }
                now.scope.define(g, name, id, after);
            }
        }
    }
    /// The same in a block of items, such as an impl, which `f` reads. False: all of it must wait.
    pub(super) fn mac_in(&mut self, attributes: &Attributes, f: &mut dyn FnMut(&mut Self, u32) -> bool) -> bool {
        if self.in_chunk() {
            return false;
        }
        self.mac(attributes, false, &mut |c, end| {
            if !f(c, end) {
                c.not_known()
            }
        });
        true
    }
    /// The attribute at the cursor, in an expansion in an impl or a trait, may be a macro that is not known yet: all of
    /// it once more, later.
    #[cold]
    pub(super) fn not_known(&mut self) {
        if !self.g.mac.last.load(Relaxed) {
            self.hole().now.is_unsure = true;
            return;
        }
        unknown(self.g, self.p, false);
        crate::fail::syntax(self.p, "expected item")
    }
    /// Reads an expansion with `f`; what comes then is at `after`.
    pub(super) fn read(&mut self, made: std::ops::Range<u32>, after: u32, f: &mut dyn FnMut(&mut Self, u32)) {
        self.hole().x.depth += 1;
        self.p = made.start;
        self.log_scope(made.start);
        self.within(made.end, |c| f(c, made.end));
        self.hole().x.depth -= 1;
        self.log_scope(after);
    }

    /// Expands what is at `hole` and reads the items that this gives.
    pub(super) fn fill(&mut self, hole: &Hole) -> Filled {
        let g = self.g;
        let before = hole.before(g);
        (self.p, self.m) = (hole.p, hole.module);
        self.found = Piece::default();
        self.done.clear();
        self.bodies.clear();
        let walk = self.hole();
        walk.x.depth = hole.depth;
        walk.now = Filling {
            scope: Scope::at(before),
            order: hole.order,
            again: hole.has_entry.then_some((hole.p, hole.scope)),
            ..Default::default()
        };
        self.whole_item(hole.p);
        self.done.push(std::mem::take(&mut self.found));
        let now = std::mem::take(&mut self.hole().now);
        // An expansion in a body has a call of a macro that is not known yet: once more, later.
        if now.is_unsure && !g.mac.last.load(Relaxed) {
            return Filled {
                pieces: vec![Piece { hole: Some(*hole), ..Default::default() }],
                log: vec![],
                head: before,
                exports: vec![],
                uses: vec![],
                made: vec![],
                leaks: false,
            };
        }
        let head = now.scope.head;
        let defines = if hole.has_entry {
            head.real(g) != before.real(g)
        } else {
            head != before
        };
        Filled {
            pieces: std::mem::take(&mut self.done),
            leaks: defines || !now.exports.is_empty() || !now.uses.is_empty(),
            log: now.scope.log,
            head,
            exports: now.exports,
            uses: now.uses,
            made: now.made,
        }
    }
}
