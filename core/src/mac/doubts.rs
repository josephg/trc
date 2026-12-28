//! Uses of a macro that rustc refuses although the name leads somewhere: two macros may be meant, or the one that is
//! meant may not be used there.
use super::*;

impl<'g> X<'g> {
    /// The start of a path must not come from a glob import if a crate or another module has the name too.
    pub(super) fn apart_first(&self, m: u32, a: u32) {
        if crate::imports::doubtful_in(self.g, None, m, self.g.tok(a).payload(), 0, a, false) {
            fail(a, format!("`{}` is ambiguous", self.g.name(self.g.tok(a).payload())));
        }
    }
    /// Rejects the use at `q` of macro `m` if it is one of a library that needs a feature.
    #[inline]
    pub(super) fn steady(&self, m: &Macro, q: u32) {
        if self.module >= self.g.root.peek()
            && (m.native == Native::Item || m.open != 0 && !m.native.foreign() && !self.g.mine(m.open))
        {
            self.steady1(m, q);
        }
    }
    #[cold]
    #[inline(never)]
    fn steady1(&self, m: &Macro, q: u32) {
        let g = self.g;
        let n = g.name(m.name);
        if m.open == 0 {
            if matches!(n, "const_format_args" | "format_args_nl") && !g.feature(n) && crate::collect::by_hand(g, q) {
                fail(q, format!("use of unstable library feature `{n}`"));
            }
            return;
        }
        if in_prelude(m.open) || !crate::collect::by_hand(g, q) {
            return;
        }
        // `macro_rules! name {` or `macro name(..) {`
        let Some(at) = (m.open - 4..m.open).rev().find(|q| {
            g.tok(*q) == kw(s::MACRO)
                || matches!(g.tok(*q).kind(), k::IDENT | k::MACID) && g.name(g.tok(*q).payload()) == "macro_rules"
        }) else {
            return;
        };
        crate::collect::refuse_at(g, crate::collect::item_attr(g, at, "unstable"), q);
    }
    /// Macro `x` is named `sym` by a path from the root: rustc denies that for a `#[macro_export]` that a macro has
    /// made.
    #[cold]
    pub(super) fn made_export(&self, x: Def, sym: u32, q: u32) {
        let g = self.g;
        if dk(x) != d::MACRO || di(x) < g.base.macs as usize {
            return;
        }
        let m = g.mac_of(di(x));
        if m.exported && m.name == sym && m.open >= X0 {
            crate::fx::denied::found(
                g,
                q,
                crate::lint::l::macro_expanded_macro_exports_accessed_by_absolute_paths,
                "macro-expanded `macro_export` macros from the current crate cannot be referred to by absolute paths",
            );
        }
    }
    /// `m`, a `macro_rules` seen because of where it is in the text, must not hide one that a module has, unless it is
    /// within that module.
    pub(super) fn apart(&self, sym: u32, q: u32, m: &Macro) {
        let (g, mut at) = (self.g, self.module);
        loop {
            let k = &g.modules[at as usize];
            let mut x = g.names.get(at, MACSYM | sym).ty;
            if x.is_none() && k.globs != 0 {
                x = g.lookup_globs::<false, false>(at, MACSYM | sym, 0, at).0;
            }
            if x.is_some()
                && dk(x) == d::MACRO
                && m.open < X0
                && !std::ptr::eq(g.mac_of(di(x)), m)
                && g.mac_of(di(x)).open != m.open
                && !is_in_module(g, m.open, at)
            {
                fail(
                    q,
                    format!(
                        "`{}` is ambiguous: a `macro_rules` and a macro of another module have this name",
                        g.name(sym)
                    ),
                );
            }
            if !k.block {
                return;
            }
            at = k.parent;
        }
    }
    /// The macro that every module has: by `#[macro_use]`, of the prelude, or built in.
    #[cold]
    pub(super) fn around(&self, sym: u32) -> Def {
        let g = self.g;
        let mut x = g.names.get(g.root.peek(), EXT | MACSYM | sym).ty;
        if x.is_none() {
            let p = g.prel_in(self.module);
            if p != 0 && p != NONE {
                x = g.lookup(p, MACSYM | sym, 0);
            }
        }
        if x.is_none() {
            x = g.names.get(CORE, MACSYM | sym).ty;
        }
        x
    }
    /// Is `m` what the library has under the name `sym`?
    #[cold]
    fn of_library(&self, sym: u32, m: &Macro) -> bool {
        m.name == sym && !m.native.foreign() && (m.open == 0 || self.g.in_lib(self.g.crate_at(m.open).root))
    }
    /// A crate of macros cannot use its own.
    #[cold]
    #[inline(never)]
    pub(super) fn own_proc(&self, q: u32) {
        let g = self.g;
        let from = if g.tok(q - 1) == k::PATH {
            g.root.peek()
        } else {
            self.module
        };
        let x = g.lexical(from, g.tok(q).payload(), 1);
        if dk(x) == d::FN && crate::collect::fn_attr(g, FnId::of(x), "proc_macro").is_some() {
            fail(q, "can't use a procedural macro from the same crate that defines it");
        }
    }
    /// A macro from a glob import must not hide another one.
    #[cold]
    pub(super) fn sure(&self, sym: u32, q: u32) {
        let (g, mut m, mut found) = (self.g, self.module, Def::NONE);
        loop {
            let own = g.names.get(m, MACSYM | sym).ty;
            // One that a macro has made, by an import or as it is, counts as little as one from a glob.
            if own.is_some()
                && found.is_none()
                && (dk(own) != d::MACRO
                    || q >= X0
                    || match (0..g.imports.len()).find(|i| g.imports[*i].module == m && g.imports[*i].name == sym) {
                        Some(i) => g.imports[i].tok,
                        None => g.mac_of(di(own)).open,
                    } < X0)
            {
                return;
            }
            if own.is_some() && found.is_none() && g.modules[m as usize].globs != 0 {
                let y = g.lookup_globs::<false, false>(m, MACSYM | sym, 0, m).0;
                if y.is_some() && y != own {
                    fail(q, format!("`{}` is ambiguous", g.name(sym)));
                }
            }
            let x = if own.is_some() {
                own
            } else {
                g.lookup(m, MACSYM | sym, 0)
            };
            if own.is_none() && x.is_some() && g.modules[m as usize].globs != 0 && g.clash_of(m, MACSYM | sym, 0) {
                fail(q, format!("`{}` is ambiguous", g.name(sym)));
            }
            if dk(x) == d::MACRO {
                if found.is_none() {
                    found = x;
                } else if x != found {
                    fail(q, format!("`{}` is ambiguous", g.name(sym)));
                }
            }
            if !g.modules[m as usize].block {
                break;
            }
            m = g.modules[m as usize].parent;
        }
        // The library has some of its macros more than once.
        if found.is_none() {
            return;
        }
        let x = self.around(sym);
        if di(found) < g.base.macs as usize && self.of_library(sym, g.mac_of(di(found))) {
            // Those of core and std differ, so that it matters which one it is.
            if dk(x) == d::MACRO && x != found && q < X0 && g.name(sym) == "panic" {
                let msg = "`panic` is ambiguous";
                crate::fx::denied::found(g, q, crate::lint::l::ambiguous_panic_imports, msg);
            }
            return;
        }
        if dk(x) == d::MACRO && x != found {
            fail(q, format!("`{}` is ambiguous", g.name(sym)));
        }
    }
    /// May the name at `q`, which is not qualified, be a macro of the library, whatever `#![no_implicit_prelude]` says?
    /// Those that are built in are, and in edition 2015 all.
    #[cold]
    pub(super) fn in_bare(&self, q: u32) -> bool {
        let g = self.g;
        q >= X0
            || !g.bare(self.module)
            || g.root15(self.module).is_some()
            || matches!(
                g.name(g.tok(q).payload()),
                "assert"
                    | "cfg"
                    | "column"
                    | "compile_error"
                    | "concat"
                    | "env"
                    | "file"
                    | "format_args"
                    | "include"
                    | "include_bytes"
                    | "include_str"
                    | "line"
                    | "module_path"
                    | "option_env"
                    | "stringify"
            )
    }
}
