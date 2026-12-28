//! Imports of macros by `use`.
use super::*;

/// Resolves imports of macros; is there progress? Those of the prelude, as in `use format_args as f`, stand behind all
/// others.
pub fn macro_imports(g: &G) -> bool {
    imports_of(g, false) || imports_of(g, true)
}

/// `of_prelude`: only what every module sees is asked for.
fn imports_of(g: &G, of_prelude: bool) -> bool {
    let mut any = false;
    for i in 0..g.imports.len() {
        let import = &g.imports[i];
        let is_path = import.up != 0;
        if import.flags & GLOB != 0
            || import.name == s::UNDERSCORE
            || is_path && (of_prelude || !has_macro(g, import.sym))
        {
            continue;
        }
        let found = if is_path {
            found_by_path(g, import)
        } else {
            found_by_name(g, import, of_prelude)
        };
        if let Some((x, visible_in)) = found {
            any |= enter(g, import, x, visible_in);
        }
    }
    any
}

/// Is some macro imported or exported under this name?
fn has_macro(g: &G, sym: u32) -> bool {
    g.mac.paths.row(sym as usize).get() != 0
}

/// The macro at the end of the path of `import`, and the module that sees it.
fn found_by_path(g: &G, import: &Import) -> Option<(Def, ModId)> {
    let from = crate::imports::path(g, import.module, import.up, false);
    if dk(from) != d::MOD {
        return None;
    }
    let from = ModId::of(from);
    let (x, visible_in) = g.mac_at(from, import.sym, import.module, import.tok);
    if x.is_some() {
        return Some((x, visible_in));
    }
    let core = g.core.peek().first;
    if !g.has_our_core() || from != core || crate::inside() && g.is_core() {
        return None;
    }
    let x = g.names.get(CORE, MACSYM | import.sym).ty;
    x.is_some().then_some((x, visible_in))
}

/// The same for `use name as other;`.
fn found_by_name(g: &G, import: &Import, of_prelude: bool) -> Option<(Def, ModId)> {
    let (sym, m, at) = (import.sym, import.module, import.tok);
    let (x, visible_in) = g.lookup_vis(m, MACSYM | sym, 0, m);
    if x.is_some() {
        return Some((x, visible_in));
    }
    // A `macro_rules!` before it. The log is not sorted yet.
    let before = g.mac.log.iter();
    let scope = before
        .filter(|l| l.0 <= at && (l.0 >= X0) == (at >= X0) && g.mine(l.0))
        .max_by_key(|l| l.0)
        .map_or(TextScope::EMPTY, |l| TextScope::of_bits(l.1));
    if let Some(id) = scope.find(g, sym) {
        // Without `#[macro_export]` it is `pub(crate)`.
        let visible_in = if g.mac_of(id).exported {
            ModId::TOP
        } else {
            g.root.peek()
        };
        return Some((mkdef(d::MACRO, id as u32), visible_in));
    }
    // One that a block sees, and one that every module has.
    let may_see =
        of_prelude && g.root15(m).is_none() && (g.mac.uses.peek() || has_macro(g, sym)) && !g.in_core(m) && !g.bare(m);
    if !may_see {
        return None;
    }
    let near = g.lexical(m, MACSYM | sym, 0);
    let x = if near.is_none() {
        g.global_mac(m, sym)
    } else if g.modules[m].block {
        near
    } else {
        Def::NONE
    };
    x.is_some().then_some((x, ModId::TOP))
}

/// Gives `x`, which is seen in module `visible_in`, the name that `import` has for it. False if it has that already.
fn enter(g: &G, import: &Import, x: Def, visible_in: ModId) -> bool {
    let (name, m, at) = (import.name, import.module, import.tok);
    let twice = || format!("the name `{}` is defined multiple times", g.name(name));
    let old = g.names.get(m, MACSYM | name).ty;
    // At the root an exported macro has its name already.
    if old == x {
        if name == import.sym && m == g.root.peek() && import.up != 0 {
            let of = g.mac_of(di(x));
            if of.exported && of.name == name && of.defined_in() == DefinedIn::Items && g.own(of.open) {
                fail(at.max(of.open), twice());
            }
        }
        return false;
    }
    if old.is_some() {
        let open = g.mac_of(di(old)).open;
        fail(if g.own(open) { at.max(open) } else { at }, twice());
    }
    let vis = if g.is_visible(visible_in, import.vis) {
        import.vis
    } else {
        visible_in
    };
    g.names.get_mut().reserve(1);
    g.names.at(m, MACSYM | name).define(0, x, vis);
    g.mac.paths.row(name as usize).set(1);
    true
}
