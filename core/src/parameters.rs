//! Generic parameters whose name a parameter of the same item or of the one around it has already.
use crate::around;
use crate::fail::CompileError;
use crate::glob::*;
use crate::keys::*;
use crate::unstable::Feature;

/// The errors in what this crate declares. Of lifetimes they are told where the lists are read, see heads.rs.
pub fn repeated(g: &G) -> Vec<CompileError> {
    // There `$T` of a macro and a `T` beside it are two.
    if g.feat(Feature::DeclMacro) {
        return vec![];
    }
    let mut found = vec![];
    let mut names: Vec<u32> = vec![];
    // `outer` and `own`: the tokens of `<`, or 0.
    let mut look = |outer: u32, own: u32| {
        names.clear();
        if own & !GC == 0 {
            return;
        }
        if outer & !GC != 0 {
            g.generics(outer, |name, _| names.push(name));
        }
        g.generics(own, |name, at| {
            if names.contains(&name) {
                let name = g.name(name);
                let msg = format!("the name `{name}` is already used for a generic parameter in this item's generic parameters");
                found.push(CompileError::new(at, msg).with_code(403))
            }
            names.push(name)
        });
    };
    for f in around::own_fns(g).filter(|f| f.igt != f.gt) {
        look(f.igt, f.gt)
    }
    for a in around::own_adts(g) {
        look(0, a.gt)
    }
    for t in g.own_traits().map(|id| &g.traits[id]) {
        look(0, t.gt)
    }
    for im in g.impls.slice(ImplId::new(0), g.impls.len()) {
        look(0, im.gt)
    }
    found
}
