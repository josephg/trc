//! Imports of macros by `use`.
use super::*;

/// Resolves imports of macros; is there progress? Those of the prelude, as in `use format_args as f`, stand behind all
/// others.
pub fn macro_imports(g: &G) -> bool {
    imports_of(g, false) || imports_of(g, true)
}

fn imports_of(g: &G, prel: bool) -> bool {
    let mut any = false;
    let macs = &g.mac;
    for i in 0..g.imports.len() {
        let im = &g.imports[i];
        let (sym, tk) = (im.sym, im.tok);
        if im.flags & GLOB != 0
            || im.name == s::UNDERSCORE
            || im.up != 0 && macs.paths.row(sym as usize).get() == 0
            || prel && im.up != 0
        {
            continue;
        }
        let (mut v, mut new) = (0, false);
        let x = if im.up == 0 {
            let mut x;
            (x, v) = g.lookup_vis(im.module, MACSYM | sym, 0, im.module);
            new = x.is_some();
            if x.is_none() {
                let mut h = macs
                    .log
                    .iter()
                    .filter(|l| l.0 <= tk && (l.0 >= X0) == (tk >= X0) && g.mine(l.0))
                    .max_by_key(|l| l.0)
                    .map_or(0, |l| l.1);
                while h != 0 {
                    let y = macs.scopes[h as usize - 1];
                    if y.0 == sym {
                        x = mkdef(d::MACRO, y.1);
                        break;
                    }
                    h = y.2;
                }
            }
            // One that a block sees, and one that every module has.
            if x.is_none()
                && prel
                && g.root15(im.module).is_none()
                && (macs.uses.peek() || macs.paths.row(sym as usize).get() != 0)
                && !g.in_core(im.module)
                && !g.bare(im.module)
            {
                x = g.lexical(im.module, MACSYM | sym, 0);
                if x.is_none() {
                    x = g.global_mac(im.module, sym);
                } else if !g.modules[im.module as usize].block {
                    x = Def::NONE;
                }
                if x.is_some() {
                    (v, new) = (0, true);
                }
            }
            x
        } else {
            let cur = crate::imports::path(g, im.module, im.up, false);
            if dk(cur) == d::MOD {
                let mut x;
                (x, v) = g.mac_at(di(cur) as u32, sym, im.module, tk);
                if x.is_none()
                    && g.core.peek().0 != 0
                    && di(cur) as u32 == g.core.peek().0
                    && !(crate::inside() && g.core.peek().0 == g.root.peek())
                {
                    x = g.names.get(CORE, MACSYM | sym).ty;
                }
                x
            } else {
                Def::NONE
            }
        };
        if x.is_none() {
            continue;
        }
        let old = g.names.get(im.module, MACSYM | im.name).ty;
        // At the root an exported macro has its name already.
        if old == x {
            if im.name == sym && im.module == g.root.peek() && im.up != 0 {
                let m = g.mac_of(di(x));
                if m.exported && m.name == sym && m.at.load(Relaxed) == GLOBAL && g.own(m.open) {
                    fail(tk.max(m.open), format!("the name `{}` is defined multiple times", g.name(im.name)));
                }
            }
            continue;
        }
        if old.is_some() {
            let q = g.mac_of(di(old)).open;
            fail(
                if g.own(q) { tk.max(q) } else { tk },
                format!("the name `{}` is defined multiple times", g.name(im.name)),
            );
        }
        // `macro_rules!` without `#[macro_export]` is `pub(crate)`.
        let own = if im.up != 0 || new {
            v
        } else if g.mac_of(di(x)).exported {
            0
        } else {
            g.root.peek()
        };
        let vis = if g.is_visible(own, im.vis) { im.vis } else { own };
        g.names.get_mut().reserve(1);
        g.names.at(im.module, MACSYM | im.name).define(0, x, vis);
        macs.paths.row(im.name as usize).set(1);
        any = true;
    }
    any
}
