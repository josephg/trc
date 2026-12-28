//! Which macro a call means.
use super::*;

/// In a name in `X::uses`: it is that of a module.
pub const IS_MOD: u32 = 1 << 31;
/// `MACSYM | name` in the names table: macros by path. The definition is `d::MACRO` with an index in `Shared::list`.
pub const MACSYM: u32 = 1 << 27;
/// Owner of the names of the macros of `core`.
pub const CORE: u32 = 0;

/// A macro that is called.
#[derive(Clone)]
pub enum Found {
    /// Of a crate: these stay.
    Shared(&'static Macro),
    /// One in `X::locals`, which may go while it is expanded.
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
/// What `X::find` says of a call: the macro, if there is one, and the positions of its name and its opening bracket.
pub type Call = (Option<Found>, u32, u32);

impl<'g> X<'g> {
    /// Is there a `macro_rules!` of this name in a fn, or in the textual scope `h`?
    pub fn textual(&self, sym: u32, mut h: u32) -> bool {
        let mut l = self.live;
        while l != 0 {
            let x = &self.locals[l as usize - 1];
            if x.m.name == sym {
                return true;
            }
            l = x.prev;
        }
        while h != 0 {
            let x = self.g.mac.scopes[h as usize - 1];
            if x.0 == sym {
                return true;
            }
            h = x.2;
        }
        false
    }
    /// Must the call at `p` wait? Its macro is not known, or one that has not been called there yet.
    pub fn waits(&self, p: u32) -> bool {
        self.held(&self.find(p))
    }
    pub fn held(&self, (m, q, _): &Call) -> bool {
        m.as_deref().is_none_or(|m| {
            !self.first
                && m.native.foreign()
                && !self.g.mac.last.load(Relaxed)
                && !crate::pm::answered(m, self.place(*q))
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
        let macs = &g.mac;
        let mut q = p;
        while g.tok(q).kind() != k::MACID {
            if g.tok(q) != k::PATH && !matches!(g.tok(q).kind(), k::IDENT | k::KW) {
                fail(q, "expected identifier");
            }
            q += 1;
        }
        let sym = g.tok(q).payload();
        let global = |x: Def| {
            if dk(x) == d::MACRO {
                let m = g.mac_of(di(x));
                if di(x) < g.base.macs as usize || m.order.load(Relaxed) <= self.until {
                    Some(Found::Shared(m))
                } else {
                    None
                }
            } else {
                None
            }
        };
        let core = || global(g.names.get(CORE, MACSYM | sym).ty);
        if !matches!(g.tok(q + 2).kind(), k::LP | k::LB | k::LC) {
            fail(q + 2, "expected one of `(`, `[`, or `{`");
        }
        if macs.decls.peek() && p >= X0 {
            let m = g.near(p, self.module, sym);
            if m != self.module && q == p {
                let m = global(g.lexical(m, MACSYM | sym, 0));
                if m.is_some() {
                    return self.real(m, q);
                }
            }
        }
        let inner = Some(p)
            .filter(|p| *p == q)
            .and_then(|p| g.ctx(p))
            .map(|c| g.body_of(c))
            .filter(|b| b.inner);
        let m = if let Some(body) = inner {
            let r = g.crate_at(body.open).root;
            global(g.mac_at(r, sym, r, q).0)
        } else if q == p {
            let mut l = self.live;
            // What another macro made must not hide anything from code outside of it.
            // One that an expansion in this fn defines may be on both lists. The first walk over a crate has read an
            // included file by itself, so that its macros are other ones than those of the crate.
            let twice = |m: &Option<Found>, n: &Macro| {
                if !self.first && m.as_deref().is_some_and(|m| m.open != n.open) {
                    fail(q, format!("`{}` is ambiguous", g.name(sym)));
                }
            };
            let mut found: Option<Found> = None;
            while l != 0 {
                let x = &self.locals[l as usize - 1];
                if x.m.name == sym {
                    twice(&found, &x.m);
                    found = Some(Found::Local(x.m.clone()));
                    if x.m.depth <= self.depth {
                        if q < X0 && self.module >= g.root.peek() {
                            self.apart(sym, q, &x.m);
                        }
                        return (found, q, q + 2);
                    }
                }
                l = x.prev;
            }
            let (mut h, depth) = match self.scope {
                Some(h) => (h, self.depth),
                None => {
                    // The same everywhere in a fn.
                    if self.home.get().0 == NONE {
                        let r = g.root(p, g.mac.xitems.load(Relaxed));
                        self.home.set((self.g.scope_at(r), r < X0));
                    }
                    let (h, src) = self.home.get();
                    (h, if src { self.depth } else { NONE })
                }
            };
            let key = (h, sym, self.module);
            let c = &self.known[(sym ^ h.wrapping_mul(37)) as usize % KNOWN];
            if found.is_none() && c.get().0 == key {
                return self.real(c.get().1.map(Found::Shared), q);
            }
            let (h0, mut passed) = (h, false);
            while h != 0 {
                let x = macs.scopes[h as usize - 1];
                passed |= x.0 == NONE;
                if x.0 == sym {
                    let m = g.mac_of(x.1 as usize);
                    twice(&found, m);
                    found = Some(Found::Shared(m));
                    if m.depth <= depth {
                        if q < X0 && self.module >= g.root.peek() {
                            self.apart(sym, q, m);
                        }
                        break;
                    }
                }
                h = x.2;
            }
            // Only one that a macro has made: that must not hide anything.
            if h == 0 && found.is_some() && self.module >= g.root.peek() {
                let mut m = self.module;
                loop {
                    if let Some(n) = global(g.names.get(m, MACSYM | sym).ty) {
                        twice(&found, &n);
                    }
                    if !g.modules[m as usize].block {
                        break;
                    }
                    m = g.modules[m as usize].parent;
                }
                if let Some(n) = global(self.around(sym)) {
                    twice(&found, &n);
                }
            }
            if found.is_none() && !self.uses.is_empty() {
                found = global(self.by_use(sym));
            }
            if found.is_none() {
                found = global(g.lexical(self.module, MACSYM | sym, 0));
                let near = found.is_some();
                if near && self.module >= g.root.peek() {
                    self.sure(sym, q);
                }
                if g.procmac.peek() {
                    self.own_proc(q);
                }
                if found.is_none() && (macs.uses.peek() || self.module < g.root.peek()) {
                    found = global(g.names.get(g.crate_of(self.module), EXT | MACSYM | sym).ty);
                }
                if found.is_none() {
                    let p = g.prel_in(self.module);
                    if p != 0 && p != NONE {
                        found = global(g.lookup(p, MACSYM | sym, 0));
                    }
                }
                if found.is_none() && (q >= X0 || !g.name(sym).starts_with("__") || crate::inside()) {
                    found = core();
                }
                if !near && g.feat(Feature::NoImplicitPrelude) && !self.in_bare(q) {
                    found = None;
                }
            }
            // While items are collected, more may become known; and whether one made by a macro may be meant depends on
            // where.
            if let Some(m) = &found {
                self.steady(m, q);
                match m {
                    // One of the body is found again each time.
                    Found::Shared(m) if self.scope.is_none() && m.depth == 0 => c.set((key, Some(*m))),
                    _ => {}
                }
                if passed && self.scope.is_some() {
                    macs.passed.lock().unwrap().push((q, sym, h0, m.open));
                }
            }
            found
        } else {
            let mut a = p + (g.tok(p) == k::PATH) as u32;
            if matches!(g.tok(a), x if x == tok(k::IDENT, s::CORE) || x == tok(k::IDENT, s::STD)
                || x == tok(k::IDENT, s::ALLOC))
            {
                let own = || {
                    let x = g.names.get(0, g.tok(a).payload()).ty;
                    x.is_none() || x == mkdef(d::MOD, g.core.peek().0)
                };
                if a + 2 == q
                    && (a != p && own() || {
                        let x = g.first(self.module, g.tok(a).payload(), 0);
                        x.is_none() && g.tok(a) != tok(k::IDENT, s::ALLOC) || x == mkdef(d::MOD, g.core.peek().0)
                    })
                {
                    let m = core();
                    if m.is_some() {
                        return (m, q, q + 2);
                    }
                }
            }
            let from = g.near(a, self.module, g.tok(a).payload());
            if a < q && a == p && self.module >= g.root.peek() {
                self.apart_first(from, a);
            }
            let mut x = if a == q {
                g.root15(from).map_or(Def::NONE, |r| mkdef(d::MOD, r))
            } else if a != p {
                g.colons(from, a, g.tok(a).payload(), 0)
            } else {
                self.first(from, g.tok(a).payload())
            };
            a += 2;
            while a < q {
                let t = g.tok(a);
                x = if x.is_none() {
                    Def::NONE
                } else if t == kw(s::SUPER) {
                    g.up(x)
                } else {
                    g.member(x, t.payload(), 0, from)
                };
                a += 2;
            }
            if dk(x) == d::MOD {
                let y = g.mac_at(di(x) as u32, sym, from, q).0;
                if di(x) as u32 == g.root.peek() {
                    self.made_export(y, sym, q);
                }
                let m = global(y);
                if let Some(m) = &m {
                    self.steady(m, q);
                }
                m
            } else {
                None
            }
        };
        self.real(m, q)
    }
    #[cold]
    fn by_use(&self, sym: u32) -> Def {
        let (g, mut m) = (self.g, self.module);
        loop {
            if let Some(x) = self.uses.iter().find(|x| x.0 == m && x.1 == sym) {
                return x.2;
            }
            for x in self.uses.iter().filter(|x| x.0 == m && x.1 == NONE) {
                let (r, v) = g.lookup_vis(di(x.2) as u32, MACSYM | sym, 0, m);
                if r.is_some() && g.sees(v, m) {
                    return r;
                }
            }
            if !g.modules[m as usize].block {
                return Def::NONE;
            }
            m = g.modules[m as usize].parent;
        }
    }
    /// Notes the macros that the `use` in block `m` names, whose tree starts at `q`, in `x` if that is not 0. What
    /// cannot be found yet is left out.
    pub fn note_use(&mut self, m: u32, mut q: u32, mut x: Def) -> u32 {
        let g = self.g;
        let mut any = x.is_some();
        if g.tok(q) == k::PATH && !any {
            q += 1;
            if g.tok(q).kind() == k::IDENT {
                x = g.colons(m, q, g.tok(q).payload(), 0);
                q += 1;
            }
            any = true;
            if g.tok(q) == k::PATH {
                q += 1;
            }
        }
        loop {
            let t = g.tok(q);
            match t.kind() {
                k::STAR => {
                    if dk(x) == d::MOD {
                        self.uses.push((m, NONE, x));
                    }
                    return q + 1;
                }
                k::LC => {
                    let (open, end) = (q, q + t.payload());
                    q += 1;
                    while q < end {
                        if g.tok(q) == kw(s::SELF) && any {
                            self.note_mod(
                                m,
                                if g.tok(q + 1) == kw(s::AS) {
                                    g.tok(q + 2)
                                } else {
                                    g.tok(open - 2)
                                } >> 6,
                                x,
                            );
                        }
                        let n = if any && x.is_none() {
                            end
                        } else {
                            self.note_use(m, q, x)
                        };
                        q = if n > q { n + 1 } else { end };
                    }
                    return end + 1;
                }
                k::IDENT | k::KW if g.tok(q + 1) == k::PATH => {
                    x = if !any {
                        self.first(m, t.payload())
                    } else if x.is_none() {
                        Def::NONE
                    } else if t == kw(s::SUPER) {
                        g.up(x)
                    } else {
                        g.member(x, t.payload(), 0, m)
                    };
                    any = true;
                    q += 2;
                }
                k::IDENT | k::KW if t.kind() == k::IDENT || !any && g.tok(q + 1) == kw(s::AS) => {
                    let (name, end) = if g.tok(q + 1) == kw(s::AS) {
                        (g.tok(q + 2).payload(), q + 3)
                    } else {
                        (t.payload(), q + 1)
                    };
                    if dk(x) == d::MOD {
                        self.note_mod(m, name, g.member(x, t.payload(), 0, m));
                        let (r, v) = g.lookup_vis(di(x) as u32, MACSYM | t.payload(), 0, m);
                        if r.is_some() && g.sees(v, m) {
                            self.uses.push((m, name, r));
                        }
                    } else if !any && name != t.payload() {
                        // `use dep as other;`, then `other::mac!()`.
                        self.note_mod(m, name, self.first(m, t.payload()));
                        if !g.bare(m) && g.lexical(m, MACSYM | t.payload(), 0).is_none() {
                            let r = g.global_mac(m, t.payload());
                            if r.is_some() {
                                self.uses.push((m, name, r));
                            }
                        }
                    }
                    return end;
                }
                _ => return q + if g.tok(q + 1) == kw(s::AS) { 3 } else { 1 },
            }
        }
    }
    /// A `use` in block `m` names module `x`, by which the path of another one there may begin.
    fn note_mod(&mut self, m: u32, name: u32, x: Def) {
        if dk(x) == d::MOD {
            self.uses.push((m, IS_MOD | name, x));
        }
    }
    /// What `sym` is at the start of a path in module or block `m`. What a `use` in a block names is not among the
    /// names of that block yet while its items are being found.
    fn first(&self, m: u32, sym: u32) -> Def {
        let noted = if self.uses.is_empty() {
            Def::NONE
        } else {
            self.noted_mod(m, sym)
        };
        if noted.is_some() {
            noted
        } else {
            self.g.first(m, sym, 0)
        }
    }
    fn noted_mod(&self, mut m: u32, name: u32) -> Def {
        loop {
            if let Some(x) = self.uses.iter().find(|x| x.0 == m && x.1 == IS_MOD | name) {
                return x.2;
            }
            if !self.g.modules[m as usize].block {
                return Def::NONE;
            }
            m = self.g.modules[m as usize].parent;
        }
    }
    fn real(&self, m: Option<Found>, q: u32) -> Call {
        let m = m.map(|m| match m.native {
            Native::Item if self.g.name(m.name) != "iter" => Found::Shared(self.builtin(q, m.name)),
            _ => m,
        });
        (m, q, q + 2)
    }
    #[cold]
    fn builtin(&self, q: u32, name: u32) -> &'static Macro {
        match self
            .g
            .names
            .get(
                CORE,
                MACSYM
                    | match self.g.name(name) {
                        "const_format_args" => self.g.syms.find("format_args").unwrap(),
                        "asm" => self.g.syms.find("__asm").unwrap(),
                        "naked_asm" => self.g.syms.find("__naked_asm").unwrap(),
                        "global_asm" => self.g.syms.find("__global_asm").unwrap(),
                        _ => name,
                    },
            )
            .ty
        {
            Def::NONE => {
                if self.g.name(name) == "quote" {
                    crate::realstd::want("<quote>");
                }
                self.no_macro(q, self.g.name(name))
            }
            x => self.g.mac_of(di(x)),
        }
    }
    /// The macro called at `p`, by its name at `q`, that is defined in the body of a fn or in a constant: with
    /// `#[macro_export]` it is one of the root as well. The root is that of the crate which wrote the call: a library's
    /// bodies are compiled here, too.
    #[cold]
    #[inline(never)]
    pub(super) fn tucked(&self, p: u32, q: u32) -> &'static Macro {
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
        Box::leak(Box::new(define(g, sym, rules(g, i).open, GLOBAL, 0)))
    }
    pub fn missing(&self, q: u32) -> ! {
        let n = self.g.name(self.g.tok(q).payload());
        if matches!(n, "format" | "vec" | "thread_local" | "offset_of" | "addr_of" | "addr_of_mut" | "pin" | "ready") {
            fail(q, format!("unsupported: macro `{n}!`"));
        }
        if self.g.procmac.peek() {
            self.own_proc(q);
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
            fail(call, format!("unsupported: macro `{name}`"));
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
        let mut r = Def::NONE;
        if p == q {
            if !self.uses.is_empty() {
                r = self.by_use(sym);
            }
            if r.is_none() {
                r = g.lexical(m, MACSYM | sym, 0);
            }
            if r.is_none() && g.mac.uses.peek() {
                r = g.names.get(g.crate_of(m), EXT | MACSYM | sym).ty;
            }
        } else {
            let mut a = p + (g.tok(p) == k::PATH) as u32;
            let mut x = if a != p {
                g.colons(m, a, g.tok(a).payload(), 0)
            } else {
                self.first(m, g.tok(a).payload())
            };
            a += 2;
            while a < q {
                let t = g.tok(a);
                x = if x.is_none() {
                    Def::NONE
                } else if t == kw(s::SUPER) {
                    g.up(x)
                } else {
                    g.member(x, t.payload(), 0, m)
                };
                a += 2;
            }
            if dk(x) == d::MOD {
                r = g.mac_at(di(x) as u32, sym, m, q).0;
            }
        }
        if dk(r) == d::MACRO {
            Some(g.mac_of(di(r)))
        } else {
            None
        }
    }
    /// `named` has not found the name at `q`: may an import here give it later, or is it certain that there is none?
    #[cold]
    pub fn may_import(&self, q: u32) -> bool {
        let (g, mut m) = (self.g, self.module);
        if g.mac.last.load(Relaxed) {
            return false;
        }
        // Before the first ones are entered nobody knows.
        if g.imports.len() == 0 {
            return true;
        }
        loop {
            if (0..g.imports.len()).any(|i| g.imports[i].module == m && g.imports[i].name == g.tok(q).payload()) {
                return true;
            }
            if !g.modules[m as usize].block {
                return false;
            }
            m = g.modules[m as usize].parent;
        }
    }
}

impl G {
    /// The macro `sym` that module `m` has without a `use`: by `#[macro_use] extern crate`, of the prelude or built in.
    pub(super) fn global_mac(&self, m: u32, sym: u32) -> Def {
        if self.mac.uses.peek() {
            let x = self.names.get(self.root.peek(), EXT | MACSYM | sym).ty;
            if x.is_some() {
                return x;
            }
        }
        let p = self.prel_in(m);
        let x = if p != 0 && p != NONE {
            self.lookup(p, MACSYM | sym, 0)
        } else {
            Def::NONE
        };
        if x.is_some() {
            x
        } else {
            self.names.get(CORE, MACSYM | sym).ty
        }
    }
    /// The macro `sym` of module `x`, named in module `m` at `q`.
    pub(super) fn mac_at(&self, x: u32, sym: u32, m: u32, q: u32) -> (Def, u32) {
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
    pub fn near(&self, q: u32, m: u32, sym: u32) -> u32 {
        if q < X0 || !self.mac.decls.peek() {
            m
        } else {
            self.near1(q, m, sym)
        }
    }
    #[cold]
    fn near1(&self, q: u32, m: u32, sym: u32) -> u32 {
        if let Some(w) = self.scribe(q) {
            let h = self.names.get(0, crate::glob::BLOCK | w.0).ty;
            if h.is_some() {
                let h = di(h) as u32;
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
        let mut x = m;
        loop {
            if self.mac.own.contains(&(x, sym)) || self.mac.own.contains(&(x, 0)) {
                return m;
            }
            if !self.modules[x as usize].block {
                return s;
            }
            x = self.modules[x as usize].parent;
        }
    }
}
