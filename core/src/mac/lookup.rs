//! Which macro a call means.
use super::*;

/// `MACSYM | name` in the names table: macros by path. The definition is `d::MACRO` with an index in `Shared::list`.
pub const MACSYM: u32 = 1 << 27;
/// Owner of the names of the macros of `core`.
pub const CORE: ModId = ModId::TOP;

/// A macro that is called.
#[derive(Clone)]
pub enum Found {
    /// Of a crate: these stay.
    Shared(&'static Macro),
    /// One of a body, as those in `X::locals`: it may go while it is expanded.
    Local(Rc<Macro>),
}

impl Deref for Found {
    type Target = Macro;
    #[inline]
    fn deref(&self) -> &Macro {
        match self {
            Found::Shared(m) => m,
            Found::Local(m) => m,
        }
    }
}

/// A call, and the macro that it means as far as that is known.
pub struct Call {
    pub found: Option<Found>,
    /// Where the last name of its path is.
    pub name: u32,
    /// The bracket that opens its arguments.
    pub open: u32,
}

/// What a `use` in a body brings, while the items there are collected.
pub struct NotedUse {
    /// The block it is in.
    pub block: ModId,
    pub brings: Brings,
    /// The macro, or the module.
    pub def: Def,
}

impl NotedUse {
    pub fn is_module(&self) -> bool {
        matches!(self.brings, Brings::Module(_))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Brings {
    /// The macro of this name.
    Macro(u32),
    /// The module of this name.
    Module(u32),
    /// All that is in the module.
    All,
}

/// What the meaning of a name depends on, for `X::known`.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Question {
    scope: TextScope,
    name: u32,
    module: ModId,
}

impl<'g> X<'g> {
    /// From now on names are looked up in this module, or block, and textual scope, as they are for macro number
    /// `until` in the order of the source: see `X::until`.
    pub fn look_from(&mut self, module: ModId, scope: TextScope, until: u32) {
        (self.module, self.scope, self.until) = (module, Some(scope), until);
    }
    /// The macros of the fn that are in scope, from the last one on.
    fn locals_in_scope(&self) -> impl Iterator<Item = &LocalMac> {
        let mut next = self.live;
        std::iter::from_fn(move || {
            let local = &self.locals[(next as usize).checked_sub(1)?];
            next = local.prev;
            Some(local)
        })
    }
    /// Is there a `macro_rules!` of this name in the fn that is in scope?
    pub fn is_local(&self, sym: u32) -> bool {
        self.locals_in_scope().any(|local| local.m.name == sym)
    }
    /// Must the call at `p` wait? Its macro is not known, or one that has not been called there yet.
    pub fn waits(&self, p: u32) -> bool {
        self.held(&self.find(p))
    }
    pub fn held(&self, call: &Call) -> bool {
        call.found.as_deref().is_none_or(|m| {
            !self.calls_foreign
                && m.native.foreign()
                && !self.g.mac.last.load(Relaxed)
                && !crate::pm::answered(m, self.place(call.name))
        })
    }
    /// Is `m`, called at `p`, one of the library, though an import that is not known yet has its name? One in the body
    /// that is being read is known, see `note_use`.
    pub fn hides(&self, m: &Macro, q: u32, p: u32) -> bool {
        let g = self.g;
        let open = m.open;
        if q != p || open != 0 && !in_prelude(open) && g.mine(open) {
            return false;
        }
        let sym = g.tok(q).payload();
        g.mac.covers.contains(&sym) && g.lexical(self.module, MACSYM | sym, 0).is_none() && self.by_use(sym).is_none()
    }
    /// The macro called at `p`.
    pub fn find(&self, p: u32) -> Call {
        let g = self.g;
        let mut name = p;
        while g.tok(name).kind() != k::MACID {
            if g.tok(name) != k::PATH && !matches!(g.tok(name).kind(), k::IDENT | k::KW) {
                crate::fail::syntax(name, "expected identifier");
            }
            name += 1;
        }
        let open = name + 2;
        if !is_bracket(g.tok(open)) {
            crate::fail::syntax(open, "expected one of `(`, `[`, or `{`");
        }
        let found = if name != p {
            self.find_by_path(p, name)
        } else {
            self.find_where_written(p).or_else(|| match g.ctx(p).map(|c| g.body_of(c)) {
                Some(body) if body.inner => {
                    let root = g.crate_at(body.open).root;
                    self.known(g.mac_at(root, g.tok(p).payload(), root, p).0)
                }
                _ => self.find_by_name(p),
            })
        };
        Call { found: found.map(|m| self.real(m, name)), name, open }
    }
    /// The macro that `x` is, unless it comes later in the source.
    pub(super) fn known(&self, x: Def) -> Option<Found> {
        if dk(x) != d::MACRO {
            return None;
        }
        let m = self.g.mac_of(di(x));
        let is_before = di(x) < self.g.base.macs as usize || m.order.load(Relaxed) <= self.until;
        is_before.then_some(Found::Shared(m))
    }
    /// The one that the compiler has under this name.
    fn of_core(&self, sym: u32) -> Option<Found> {
        self.known(self.g.names.get(CORE, MACSYM | sym).ty)
    }
    /// If a `macro` wrote the name at `p`: what it means in the module of that.
    fn find_where_written(&self, p: u32) -> Option<Found> {
        let g = self.g;
        if p < X0 || !g.mac.decls.peek() {
            return None;
        }
        let sym = g.tok(p).payload();
        let module = g.near(p, self.module, sym);
        if module == self.module {
            return None;
        }
        self.known(g.lexical(module, MACSYM | sym, 0))
    }
    /// The macro called at `q` by its mere name: the last `macro_rules!` before it, else what the modules have.
    fn find_by_name(&self, q: u32) -> Option<Found> {
        let g = self.g;
        let sym = g.tok(q).payload();
        let checks = self.module >= g.root.peek();
        // What another macro made must not hide anything from code outside of it: so the search goes on behind it.
        let mut found: Option<Found> = None;
        for local in self.locals_in_scope().filter(|local| local.m.name == sym) {
            self.check_same(&found, &local.m, q);
            found = Some(Found::Local(local.m.clone()));
            if local.m.depth <= self.depth {
                if q < X0 && checks {
                    self.check_modules(q, &local.m);
                }
                return found;
            }
        }
        let (scope, depth) = self.text_scope(q);
        let question = Question { scope, name: sym, module: self.module };
        let place = &self.known[(sym ^ scope.bits().wrapping_mul(37)) as usize % KNOWN];
        if let (None, Some((_, m))) = (&found, place.get().filter(|(asked, _)| *asked == question)) {
            return Some(Found::Shared(m));
        }
        // Was there a call that may still turn out to define something?
        let mut passed = false;
        let mut is_sure = false;
        for (_, entry) in scope.entries(g) {
            let Some((name, id)) = entry.defines() else {
                passed = true;
                continue;
            };
            if name != sym {
                continue;
            }
            let m = g.mac_of(id);
            self.check_same(&found, m, q);
            found = Some(Found::Shared(m));
            if m.depth <= depth {
                if q < X0 && checks {
                    self.check_modules(q, m);
                }
                is_sure = true;
                break;
            }
        }
        if !is_sure && found.is_some() && checks {
            self.check_made(&found, q);
        }
        if found.is_none() && !self.uses.is_empty() {
            found = self.known(self.by_use(sym));
        }
        let found = found.or_else(|| self.find_by_module(q))?;
        self.check_stable(&found, q);
        // While items are collected, more may become known; and whether one made by a macro may be meant depends on
        // where. One of the body is found again each time.
        if let Found::Shared(m) = found {
            if self.scope.is_none() && m.depth == 0 {
                place.set(Some((question, m)));
            }
        }
        if passed && self.scope.is_some() {
            let passed = Passed { call: q, name: sym, scope, open: found.open };
            g.mac.passed.lock().unwrap().push(passed);
        }
        Some(found)
    }
    /// The textual scope at `q`, and in how many expansions a definition may be to hide others there.
    fn text_scope(&self, q: u32) -> (TextScope, u32) {
        if let Some(scope) = self.scope {
            return (scope, self.depth);
        }
        // The same everywhere in a fn.
        let home = self.home.get().unwrap_or_else(|| {
            let g = self.g;
            let root = g.root(q, g.mac.xitems.load(Relaxed));
            BodyScope { scope: g.scope_at(root), is_in_source: root < X0 }
        });
        self.home.set(Some(home));
        (home.scope, if home.is_in_source { self.depth } else { NONE })
    }
    /// The textual scope with which the fn around `q` begins.
    pub fn scope_around(&self, q: u32) -> TextScope {
        self.text_scope(q).0
    }
    /// The macro named at `q` that a module around it has, or every module.
    fn find_by_module(&self, q: u32) -> Option<Found> {
        let g = self.g;
        let sym = g.tok(q).payload();
        let mut found = self.known(g.lexical(self.module, MACSYM | sym, 0));
        let is_near = found.is_some();
        if is_near && self.module >= g.root.peek() {
            self.check_glob(q);
        }
        if g.procmac.peek() {
            self.check_own_proc(q);
        }
        if found.is_none() && (g.mac.uses.peek() || self.module < g.root.peek()) {
            found = self.known(g.names.get(g.crate_of(self.module), EXT | MACSYM | sym).ty);
        }
        if found.is_none() {
            if let Some(prelude) = g.prel_in(self.module) {
                found = self.known(g.lookup(prelude, MACSYM | sym, 0));
            }
        }
        if found.is_none() && (q >= X0 || !g.name(sym).starts_with("__") || crate::inside()) {
            found = self.of_core(sym);
        }
        found.filter(|_| is_near || !g.feat(Feature::NoImplicitPrelude) || self.in_bare(q))
    }
    /// The macro that the path from `p` to the name at `q` means.
    fn find_by_path(&self, p: u32, q: u32) -> Option<Found> {
        let g = self.g;
        let sym = g.tok(q).payload();
        let is_global = g.tok(p) == k::PATH;
        let first = p + is_global as u32;
        let (word, name) = (g.tok(first), g.tok(first).payload());
        if word.kind() == k::IDENT && matches!(name, s::CORE | s::STD | s::ALLOC) && first + 2 == q {
            // The library, or its crate `core`.
            let is_core = |x: Def| x == g.core.peek().first.def();
            let own = g.names.get(ModId::TOP, name).ty;
            let is_library = is_global && (own.is_none() || is_core(own)) || {
                let near = g.first(self.module, name, 0);
                near.is_none() && name != s::ALLOC || is_core(near)
            };
            if let Some(m) = is_library.then(|| self.of_core(sym)).flatten() {
                return Some(m);
            }
        }
        let from = g.near(first, self.module, name);
        if first < q && !is_global && self.module >= g.root.peek() {
            self.check_first(from, first);
        }
        let start = if first == q {
            g.root15(from).map_or(Def::NONE, |r| r.def())
        } else if is_global {
            g.colons(from, first, name, 0)
        } else {
            self.first(from, name)
        };
        let module = self.go_on(start, first + 2, q, from);
        if dk(module) != d::MOD {
            return None;
        }
        let x = g.mac_at(ModId::of(module), sym, from, q).0;
        if ModId::of(module) == g.root.peek() {
            self.check_made_export(x, q);
        }
        let found = self.known(x)?;
        self.check_stable(&found, q);
        Some(found)
    }
    /// Where the names of a path from the one at `q` up to `end` lead from `x`, for code in module `m`.
    fn go_on(&self, mut x: Def, mut q: u32, end: u32, m: ModId) -> Def {
        while q < end && x.is_some() {
            x = self.step(x, self.g.tok(q), m);
            q += 2;
        }
        x
    }
    /// What the name `t` means in `x`.
    fn step(&self, x: Def, t: u32, m: ModId) -> Def {
        if t == kw(s::SUPER) {
            self.g.up(x)
        } else {
            self.g.member(x, t.payload(), 0, m)
        }
    }
    /// The macro `sym` that a `use` around the body brings.
    #[cold]
    pub(super) fn by_use(&self, sym: u32) -> Def {
        let g = self.g;
        for m in g.blocks_around(self.module) {
            let here = || self.uses.iter().filter(move |noted| noted.block == m);
            if let Some(noted) = here().find(|noted| noted.brings == Brings::Macro(sym)) {
                return noted.def;
            }
            for noted in here().filter(|noted| noted.brings == Brings::All) {
                let (x, vis) = g.lookup_vis(ModId::of(noted.def), MACSYM | sym, 0, m);
                if x.is_some() && g.sees(vis, m) {
                    return x;
                }
            }
        }
        Def::NONE
    }
    /// Notes what the `use` in block `m` names whose tree starts at `q`; returns the token behind that. What cannot be
    /// found yet is left out.
    pub fn note_use(&mut self, m: ModId, mut q: u32) -> u32 {
        let g = self.g;
        if g.tok(q) != k::PATH {
            return self.note_tree(m, q, None);
        }
        q += 1;
        let mut from = Def::NONE;
        if g.tok(q).kind() == k::IDENT {
            from = g.colons(m, q, g.tok(q).payload(), 0);
            q += 1;
        }
        if g.tok(q) == k::PATH {
            q += 1;
        }
        self.note_tree(m, q, Some(from))
    }
    /// The same for a part of the tree, behind a path that means `from`, if there is one.
    fn note_tree(&mut self, m: ModId, mut q: u32, mut from: Option<Def>) -> u32 {
        let g = self.g;
        while matches!(g.tok(q).kind(), k::IDENT | k::KW) && g.tok(q + 1) == k::PATH {
            let t = g.tok(q);
            from = Some(match from {
                None => self.first(m, t.payload()),
                Some(x) if x.is_none() => x,
                Some(x) => self.step(x, t, m),
            });
            q += 2;
        }
        let t = g.tok(q);
        let is_renamed = g.tok(q + 1) == kw(s::AS);
        match t.kind() {
            k::STAR => {
                self.note(m, Brings::All, from.unwrap_or(Def::NONE));
                q + 1
            }
            k::LC => self.note_group(m, q, from),
            k::IDENT | k::KW if t.kind() == k::IDENT || from.is_none() && is_renamed => {
                let (name, behind) = if is_renamed {
                    (g.tok(q + 2).payload(), q + 3)
                } else {
                    (t.payload(), q + 1)
                };
                self.note_name(m, t.payload(), name, from);
                behind
            }
            _ => q + if is_renamed { 3 } else { 1 },
        }
    }
    /// The same for the braces at `open`.
    fn note_group(&mut self, m: ModId, open: u32, from: Option<Def>) -> u32 {
        let g = self.g;
        let close = open + g.tok(open).payload();
        // Nothing is known of what is in something unknown.
        let mut q = if from.is_some_and(Def::is_none) {
            close
        } else {
            open + 1
        };
        while q < close {
            if let (Some(x), true) = (from, g.tok(q) == kw(s::SELF)) {
                let name = if g.tok(q + 1) == kw(s::AS) { q + 2 } else { open - 2 };
                self.note(m, Brings::Module(g.tok(name).payload()), x);
            }
            let behind = if g.tok(q) == k::PATH && from.is_none() {
                self.note_use(m, q)
            } else {
                self.note_tree(m, q, from)
            };
            q = behind + 1;
        }
        close + 1
    }
    /// A `use` in block `m` brings `sym` of `from` as `name`.
    fn note_name(&mut self, m: ModId, sym: u32, name: u32, from: Option<Def>) {
        let g = self.g;
        match from {
            Some(x) if dk(x) == d::MOD => {
                self.note(m, Brings::Module(name), g.member(x, sym, 0, m));
                let (x, vis) = g.lookup_vis(ModId::of(x), MACSYM | sym, 0, m);
                if g.sees(vis, m) {
                    self.note(m, Brings::Macro(name), x);
                }
            }
            // `use dep as other;`, then `other::mac!()`.
            None if name != sym => {
                self.note(m, Brings::Module(name), self.first(m, sym));
                if !g.bare(m) && g.lexical(m, MACSYM | sym, 0).is_none() {
                    self.note(m, Brings::Macro(name), g.global_mac(m, sym));
                }
            }
            _ => {}
        }
    }
    /// Notes `def` if it can be what is brought.
    fn note(&mut self, block: ModId, brings: Brings, def: Def) {
        let is_right = match brings {
            Brings::Macro(_) => def.is_some(),
            Brings::Module(_) | Brings::All => dk(def) == d::MOD,
        };
        if is_right {
            self.uses.push(NotedUse { block, brings, def });
        }
    }
    /// What `sym` is at the start of a path in module or block `m`. What a `use` in a block names is not among the
    /// names of that block yet while its items are being found.
    fn first(&self, m: ModId, sym: u32) -> Def {
        let noted = |m: ModId| {
            self.uses
                .iter()
                .find(|noted| noted.block == m && noted.brings == Brings::Module(sym))
        };
        if !self.uses.is_empty() {
            if let Some(noted) = self.g.blocks_around(m).find_map(noted) {
                return noted.def;
            }
        }
        self.g.first(m, sym, 0)
    }
    /// The macro to expand for `m`, called by the name at `q`: of one that is only a name, what the compiler has.
    fn real(&self, m: Found, q: u32) -> Found {
        match m.native {
            Native::StdPanic => {
                let panic = self.g.syms.find("__std_panic").expect("the prelude has it");
                Found::Shared(self.builtin(q, panic))
            }
            Native::Item if self.g.name(m.name) != "iter" => Found::Shared(self.builtin(q, m.name)),
            _ => m,
        }
    }
    #[cold]
    fn builtin(&self, q: u32, sym: u32) -> &'static Macro {
        let g = self.g;
        let name = g.name(sym);
        let of_prelude = |name: &str| g.syms.find(name).unwrap();
        let known = match name {
            "const_format_args" => of_prelude("format_args"),
            "asm" => of_prelude("__asm"),
            "naked_asm" => of_prelude("__naked_asm"),
            "global_asm" => of_prelude("__global_asm"),
            _ => sym,
        };
        let x = g.names.get(CORE, MACSYM | known).ty;
        if x.is_none() {
            if name == "quote" {
                crate::realstd::want(g, "<quote>");
            }
            self.no_macro(q, name);
        }
        g.mac_of(di(x))
    }
    /// The macro called at `p`, by its name at `q`, that is defined in the body of a fn or in a constant: with
    /// `#[macro_export]` it is one of the root as well. The root is that of the crate which wrote the call: a library's
    /// bodies are compiled here, too.
    #[cold]
    #[inline(never)]
    pub(super) fn tucked(&self, p: u32, q: u32) -> Found {
        let g = self.g;
        let sym = g.tok(q).payload();
        let ours = p == q || p + 2 == q && g.tok(p) == kw(s::CRATE);
        let is = |i: u32| g.tok(i) == tok(k::MACID, s::MACRO_RULES) && g.tok(i + 2) == tok(k::IDENT, sym);
        let own = g.crate_at(q).root;
        let mut at = g
            .files
            .all()
            .into_iter()
            .filter(|c| ours && g.crate_at(c.base).root == own)
            .flat_map(|c| c.base..c.base + c.n)
            .filter(|i| is(*i) && crate::collect::item_attr(g, *i, "macro_export").is_some());
        let Some(i) = at.next() else { self.missing(q) };
        Found::Local(Rc::new(define(g, sym, rules(g, i).open, DefinedIn::Items, 0)))
    }
    pub fn missing(&self, q: u32) -> ! {
        let n = self.g.name(self.g.tok(q).payload());
        if matches!(n, "format" | "vec" | "thread_local" | "offset_of" | "addr_of" | "addr_of_mut" | "pin" | "ready") {
            crate::fail::unsupported(q, format!("unsupported: macro `{n}!`"));
        }
        if self.g.procmac.peek() {
            self.check_own_proc(q);
        }
        fail(q, format!("cannot find macro `{n}` in this scope"))
    }
    /// The macro `name` of the library, called or named at `call`, is one that we do not have.
    #[cold]
    pub(super) fn no_macro(&self, call: u32, name: &str) -> ! {
        if matches!(
            name,
            "bench"
                | "cfg_accessible"
                | "cfg_eval"
                | "derive"
                | "derive_const"
                | "global_allocator"
                | "test"
                | "test_case"
        ) {
            fail(call, format!("cannot find macro `{name}` in this scope"));
        }
        let feature = match name {
            "log_syntax" | "trace_macros" | "test_binder_constraints" => name,
            "gca" => "gca_min_const_items",
            "view_type" => "view_type_macro",
            _ => "",
        };
        if feature.is_empty() || self.g.feature(feature) {
            crate::fail::unsupported(call, format!("unsupported: macro `{name}`"));
        }
        let why = match name {
            "log_syntax" => ": `log_syntax!` is not stable enough for use and is subject to change",
            "trace_macros" => ": `trace_macros` is not stable enough for use and is subject to change",
            _ => "",
        };
        fail(call, format!("use of unstable library feature `{feature}`{why}"))
    }
}

impl X<'_> {
    /// The macro that the path at `p`, whose last name is at `q`, means for a derive or an attribute.
    #[cold]
    pub fn named(&self, p: u32, q: u32) -> Option<&'static Macro> {
        let (g, m) = (self.g, self.module);
        let sym = g.tok(q).payload();
        let x = if p == q {
            let mut x = self.by_use(sym);
            if x.is_none() {
                x = g.lexical(m, MACSYM | sym, 0);
            }
            if x.is_none() && g.mac.uses.peek() {
                x = g.names.get(g.crate_of(m), EXT | MACSYM | sym).ty;
            }
            x
        } else {
            let is_global = g.tok(p) == k::PATH;
            let first = p + is_global as u32;
            let name = g.tok(first).payload();
            let start = if is_global {
                g.colons(m, first, name, 0)
            } else {
                self.first(m, name)
            };
            let module = self.go_on(start, first + 2, q, m);
            if dk(module) == d::MOD {
                g.mac_at(ModId::of(module), sym, m, q).0
            } else {
                Def::NONE
            }
        };
        (dk(x) == d::MACRO).then(|| g.mac_of(di(x)))
    }
    /// `named` has not found the name at `q`: may an import here give it later, or is it certain that there is none?
    #[cold]
    pub fn may_import(&self, q: u32) -> bool {
        let g = self.g;
        if g.mac.last.load(Relaxed) {
            return false;
        }
        // Before the first ones are entered nobody knows.
        if g.imports.len() == 0 {
            return true;
        }
        let name = g.tok(q).payload();
        g.blocks_around(self.module)
            .any(|m| (0..g.imports.len()).any(|i| g.imports[i].module == m && g.imports[i].name == name))
    }
}

impl G {
    /// The macro `sym` that module `m` has without a `use`: by `#[macro_use] extern crate`, of the prelude or built in.
    pub(super) fn global_mac(&self, m: ModId, sym: u32) -> Def {
        if self.mac.uses.peek() {
            let x = self.names.get(self.root.peek(), EXT | MACSYM | sym).ty;
            if x.is_some() {
                return x;
            }
        }
        let x = self.prel_in(m).map_or(Def::NONE, |p| self.lookup(p, MACSYM | sym, 0));
        if x.is_some() {
            x
        } else {
            self.names.get(CORE, MACSYM | sym).ty
        }
    }
    /// The macro `sym` of module `x`, named in module `m` at `q`.
    pub(super) fn mac_at(&self, x: ModId, sym: u32, m: ModId, q: u32) -> (Def, ModId) {
        let (r, v) = self.lookup_vis(x, MACSYM | sym, 0, m);
        // A `use` may still mean the fn or type of that name.
        if !self.sees(v, m)
            && [0, 1].iter().any(|n| {
                let (d, v) = self.lookup_vis(x, sym, *n, m);
                d.is_some() && self.sees(v, m)
            })
        {
            return (Def::NONE, v);
        }
        // An item that waits for its derives may have the name, too.
        if !self.sees(v, m) && self.mac.procs.peek() && !self.mac.last.load(Relaxed) {
            return (Def::NONE, v);
        }
        if !self.sees(v, m) {
            fail(q, format!("macro import `{}` is private", self.name(sym)));
        }
        (r, v)
    }
    /// The module in which to look up `sym` at `q`, for code in module `m`: if a `macro` wrote it, that of the `macro`,
    /// unless there is no such name in it but one around the call that a `macro` wrote, too. Items have no other
    /// hygiene.
    #[inline]
    pub fn near(&self, q: u32, m: ModId, sym: u32) -> ModId {
        if q < X0 || !self.mac.decls.peek() {
            m
        } else {
            self.near1(q, m, sym)
        }
    }
    #[cold]
    fn near1(&self, q: u32, m: ModId, sym: u32) -> ModId {
        if let Some(w) = self.scribe(q) {
            let h = self.names.get(ModId::TOP, crate::glob::BLOCK | w.0).ty;
            if h.is_some() {
                let h = ModId::of(h);
                if [(sym, 0), (sym, 1), (MACSYM | sym, 0)]
                    .into_iter()
                    .any(|(sym, ns)| self.lookup(h, sym, ns).is_some())
                {
                    return h;
                }
            }
        }
        let s = self.site(q, m);
        if s == m
            || matches!(sym, s::CRATE | s::SELF | s::SUPER)
            || self.first(s, sym, 0).is_some()
            || self.scoped(s, sym, 1).is_some()
            || self.scoped(s, MACSYM | sym, 0).is_some()
        {
            return s;
        }
        // Code of a library: that has looked at it.
        if m < self.root.peek() {
            return m;
        }
        let has_own = |m: ModId| self.mac.own.contains(&(m, sym)) || self.mac.own.contains(&(m, 0));
        if self.blocks_around(m).any(has_own) {
            m
        } else {
            s
        }
    }
    /// Module `m`; if that is a block the one around it too, and so on.
    pub(super) fn blocks_around(&self, m: ModId) -> impl Iterator<Item = ModId> + '_ {
        std::iter::successors(Some(m), |m| {
            let module = &self.modules[*m];
            module.block.then_some(module.parent)
        })
    }
}
