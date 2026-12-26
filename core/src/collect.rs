//! From tokens to tables: finds all items, gives them numbers and enters their names. Design: docs/design/collect.md.
//!
//! 1. `walk`: whoever lexed a chunk lists the items in it, with numbers that count from its start. In parallel.
//! 2. `collect` puts the chunks in a row, which settles modules and, in `scopes`, the textual scopes of macros. Short
//!    and serial.
//! 3. `expand`: calls of macros between items, each a small walk of its own. In parallel.
//! 4. `enter`: copies the lists into the tables of `G`, now that all numbers are known, and enters names. In parallel.
//! 5. `imports::resolve`. What waited for a macro that is imported goes through 3 and 4 afterwards.
pub use crate::walk::CRATE;
use crate::{attr, glob::*, imports, lex::*, mac::*};
pub use crate::{
    attr::{BARE, OFF, PROC},
    enter::*,
    holes::*,
    itemattrs::*,
    nested::*,
    stability::*,
    visible::*,
    walk::*,
};
use std::sync::atomic::Ordering::*;
/// In edition 2015 the root has an `extern crate std;`, or `core`, unless it is another's name there.
#[cold]
fn old_root(g: &G, root: u32) {
    let sym = if g.feat(crate::mac::NOSTD) { s::CORE } else { s::STD };
    let x = g.outside(root, sym);
    if x == 0 || dk(x) != d::MOD || g.names.get(root, sym).ty != 0 {
        return;
    }
    g.names.get_mut().reserve(1);
    g.names.at(root, sym).define(0, x, root);
}
/// `#![no_std]`, on the real library: what is of alloc and std is out of reach unless something here names them, or a
/// crate that this one uses has them.
#[cold]
fn no_std(g: &G) {
    let root = |sym| di(g.names.get(0, sym).ty) as u32;
    let (alloc, std) = (root(s::ALLOC), root(s::STD));
    if std == 0 || std == g.core.0 || !g.feat(crate::mac::NOSTD) || g.std.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let n = g.crates.len() - 1;
    let k = g.crates.iter().position(|c| c.root == std).unwrap();
    let used = g.crates[k + 1..n]
        .iter()
        .any(|c| c.feats & (crate::mac::NOSTD | crate::mac::WITHSTD) != crate::mac::NOSTD);
    *g.unseen.get_mut() = Unseen {
        name: true,
        alloc: if g.allocs.load(std::sync::atomic::Ordering::Relaxed) || k + 1 < n {
            NONE
        } else {
            alloc
        },
        std: if used { NONE } else { std },
    };
}

/// Enters all items of the crate, given what the walks of its chunks have found.
pub fn collect(g: &G, mut chunks: Vec<Chunk>, threads: usize) {
    if g.syms.macs.load(Relaxed) {
        in_bodies(g, &mut chunks);
    }
    if *g.mac.procs {
        for i in chunks.iter().flat_map(|c| &c.pieces).flat_map(|p| &p.imports) {
            if i.name != i.sym && i.flags & GLOB == 0 {
                g.renames(i.name);
            }
        }
    }
    // Modules, in the order of the source.
    let root = *g.root;
    let mut cur = root;
    let mut mods = vec![];
    for c in &chunks {
        if c.bare {
            g.modules.at(cur as usize).bare = true;
        }
        let mut m = Mods { base: g.modules.len() as u32, up: vec![cur] };
        while cur != root {
            cur = g.modules[cur as usize].parent;
            m.up.push(cur);
        }
        for x in &c.mods {
            let parent = m.get(g, x.parent, 0);
            assert!(parent < g.modules.len() as u32, "module inside itself");
            g.modules.push(Module { parent, ..*x });
        }
        g.note_dirs(c, m.up[0], |x| m.get(g, x, 0));
        cur = m.get(g, c.end, 0);
        mods.push(m);
        if let Some(k) = &c.kid {
            assert!(g.modules[cur as usize].name == k.name, "file for another module");
        }
    }
    if g.syms.macs.load(Relaxed) {
        *g.mac.decls.get_mut() = (0..g.base.macs as usize).any(|i| (HYGIENIC..GLOBAL).contains(&g.mac.defs[i].at));
    }
    for m in chunks.iter().flat_map(|c| &c.marks) {
        if let Mark::Uses(sym, first, start) = m {
            macro_uses(g, (*sym, *first, *start));
        }
    }
    // The files of modules, for `order`.
    let mut files = vec![];
    if *g.mac.procs {
        for (c, m) in chunks.iter().zip(&mods) {
            for x in &c.marks {
                if let Mark::Start(p, _) = x {
                    files.push((m.up[0], *p));
                }
            }
        }
        // A crate that a `#![cfg(..)]` cuts out has none.
        if let Some(i) = mods
            .iter()
            .position(|m| m.up[..] == [root])
            .filter(|i| g.own(chunks[*i].from.0))
        {
            files.push((root, chunks[i].from.0));
        }
    }
    let own = chunks.len();
    mods.push(Mods::default());
    let mut filled = if g.syms.macs.load(Relaxed) {
        scopes(g, &chunks, &mods, threads)
    } else {
        vec![]
    }
    .into_iter();
    crate::subt(" macros");
    let mut list = vec![];
    for (i, c) in chunks.into_iter().enumerate() {
        for p in c.pieces {
            let h = p.hole.is_some();
            list.push((i, p));
            if h {
                list.extend(filled.next().unwrap().into_iter().map(|p| (own, p)));
            }
        }
    }
    let mut late = enter(g, &list, &mods, threads);
    g.mac.entered.store(true, Relaxed);
    if !crate::inside() && g.crates.last().unwrap().edition == "2015" && !crate::attrform::coreless(g) {
        old_root(g, root);
    }
    if crate::inside() || g.feat(crate::mac::NOSTD) {
        crate::prelude_of(g, &g.crates.last().unwrap().edition);
        if !crate::inside() {
            no_std(g);
        }
    }
    crate::subt(" enter");
    // Imports, and what waits for macros by path, which in turn may make items and imports.
    let mut im = imports::Imports::default();
    let mut walked = 0;
    let mut walk = if *g.mac.procs {
        Some(crate::order::Walk::new(g, files))
    } else {
        None
    };
    loop {
        im.resolve(g, late.is_empty(), threads);
        if !g.syms.macs.load(Relaxed) {
            break;
        }
        let any = macro_imports(g)
            | walk.as_mut().is_some_and(|w| {
                let t = std::time::Instant::now();
                let r = w.step();
                walked += t.elapsed().as_micros() as u64;
                r
            });
        let old: Vec<u32> = late.iter().map(|h| h.p).collect();
        let mut list = vec![];
        let (new, nfiles) = (g.mac.xnext.0.load(Relaxed) as u32, g.files.late.lock().unwrap().len());
        let filled = expand(g, &late, threads);
        let mut files: Vec<(u32, u32)> = g.files.late.lock().unwrap()[nfiles..]
            .iter()
            .map(|c| (c.base, c.base + c.n))
            .collect();
        files.append(&mut g.files.reused.lock().unwrap());
        for (h, r) in late.iter().zip(filled) {
            let r = r.unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)));
            // The entries around it are there, and hold behind it.
            let l = link(g, h, &r);
            g.mac.log.get_mut().extend(
                r.log
                    .iter()
                    .filter(|x| !l || x.0 >= new || files.iter().any(|c| (c.0..=c.1).contains(&x.0))),
            );
            g.mac.made.get_mut().extend(r.made);
            for (name, id, at) in r.exports {
                export(g, name, id, at);
            }
            for u in r.uses {
                macro_uses(g, u);
            }
            list.extend(r.pieces.into_iter().map(|p| (own, p)));
        }
        late = enter(g, &list, &mods, threads);
        if !any && late.iter().map(|h| h.p).eq(old) {
            if late.is_empty() || g.mac.last.swap(true, Relaxed) {
                break;
            }
        }
    }
    if walk.is_some() {
        let n = [0, 1, 2].map(|i| crate::pm::SPENT[i].load(Relaxed));
        crate::subt(&format!(
            " imports, macros ({} calls: walk {walked} us, {} of them for answers, {} in macros)",
            n[0], n[1], n[2]
        ));
    }
    if let Some(h) = late.first() {
        let mut x = X::new(g);
        (x.module, x.scope) = (h.m, Some(h.scope));
        let mut q = h.p;
        loop {
            while g.tok(q) & 63 != k::MACID {
                q += 1;
            }
            if at_mac(g, h.p)
                || g.tok(q) & 63 == k::EOF
                || g.tok(q) >> 6 != s::MACRO_RULES && opens(g.tok(q + 2)) && x.find(call_start(g, q)).0.is_null()
            {
                x.missing(q);
            }
            q += 1;
        }
    }
    im.check(g);
    let mut f = g.names.get(root, s::MAIN).val;
    if f == 0 && g.modules[root as usize].globs != 0 {
        f = g.lookup(root, s::MAIN, 1);
        if f != 0 && g.clash(root, s::MAIN, 1) {
            f = 0;
        }
    }
    if let (false, Some(x)) = (*g.testing, crate::attrform::marked_main(g)) {
        f = x;
    }
    // The program has one for the linker.
    if g.feat(NOMAIN) {
        f = g.symbol_fn("main").map_or(0, |f| mkdef(d::FN, f));
    }
    if *g.testing || *g.procmac {
        // It calls the tests, see `Fx::tests`; a `main` is one fn of many.
        let m = g.fns[FCLONE as usize];
        let sig = g.crates.last().unwrap().tok;
        let f = g.fns.push(Func {
            name: s::MAIN,
            module: root,
            self_ty: NONE,
            sig,
            body: 0,
            params: 0,
            nparams: 0,
            ret: t::UNIT,
            import: 3,
            nig: 0,
            nib: 0,
            np: 0,
            tr: 0,
            has_self: false,
            sized: false,
            ..m
        });
        (*g.main.get_mut(), *g.start.get_mut()) = (f, f);
    } else if dk(f) == d::FN && g.fns[di(f)].body != 0 {
        *g.main.get_mut() = di(f) as u32;
        // Room for the fn that calls it and does what comes before and after, see `Fx::start`.
        let m = g.fns[di(f)];
        if !g.feat(NOMAIN) && g.real_std("rt", "lang_start", 1).is_some() {
            *g.start.get_mut() = g.fns.push(Func { import: 3, body: 0, ..m });
        }
    }
    passed(g);
    if *g.mac.procs {
        shorten(g);
    }
    let log = g.mac.log.get_mut();
    if !log.is_sorted_by_key(|x| x.0) {
        log.sort_by_key(|x| x.0);
    }
    g.mac.made.get_mut().sort_unstable();
    g.check_features();
    g.mac.xitems.store(g.mac.xnext.0.load(Relaxed) as u32, Relaxed);
}
/// The macros that the crate with this root offers: `MACSYM` | name, what it is, and how far from the root.
pub fn macros_of(g: &G, root: u32) -> Vec<(u32, Def, usize)> {
    // Its root, and what that hands on by `pub use m::*`: a name nearer to the root counts.
    let mut mods = vec![root];
    let mut i = 0;
    while i < mods.len() {
        let mut n = g.modules[mods[i] as usize].globs;
        while n != 0 {
            let b = g.globs[n as usize - 1];
            if b.vis == 0 && dk(b.target) == d::MOD && !mods.contains(&(di(b.target) as u32)) {
                mods.push(di(b.target) as u32);
            }
            n = b.next;
        }
        i += 1;
    }
    let mut l = vec![];
    g.names.each(|e| {
        let sym = e.key as u32 - 1;
        if sym & (EXT | SCOPE | MACSYM) != MACSYM || e.tvis != 0 {
            return;
        }
        if let Some(i) = mods.iter().position(|m| *m == (e.key >> 32) as u32) {
            l.push((sym, e.ty, i));
        }
    });
    l.sort_unstable_by_key(|x| (x.0, x.2));
    l.dedup_by_key(|x| x.0);
    l
}
/// Enters the macros of a `#[macro_use] extern crate`, see `Mark::Uses`.
pub fn macro_uses(g: &G, (sym, first, start): (u32, u32, u32)) {
    let x = g.outside(*g.root, sym);
    if x == 0 {
        return;
    }
    let mut l = macros_of(g, di(x) as u32);
    // `#[macro_use(a, b)]` takes these only.
    if let Some(only) = attr::uses(g, first, start) {
        if let Some(q) = only.iter().find(|q| !l.iter().any(|x| x.0 == MACSYM | g.tok(**q) >> 6)) {
            fail(*q, "imported macro not found");
        }
        l.retain(|x| only.iter().any(|q| x.0 == MACSYM | g.tok(*q) >> 6));
    }
    g.names.get_mut().reserve(l.len());
    for (s, x, _) in l {
        g.names.set(*g.root, EXT | s, 0, x);
    }
    *g.mac.uses.get_mut() = true;
}
pub fn export(g: &G, name: u32, id: u32, at: u32) {
    g.names.get_mut().reserve(1);
    g.mac.paths.set(name as usize, 1);
    if !g.names.at(*g.root, MACSYM | name).define(0, mkdef(d::MACRO, id), 0) {
        let open = g.mac_of(id as usize).open;
        fail(if open == 0 { at } else { open - 1 }, format!("the name `{}` is defined multiple times", g.name(name)));
    }
}
