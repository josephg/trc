//! From tokens to tables: finds all items, gives them numbers and enters their names. Design: docs/design/collect.md.
//!
//! One thread does all of this; only files are read, lexed and walked (1) by several.
//!
//! 1. `walk`: whoever lexed a file lists the items in it, in chunks that end at each `mod x;`, with numbers that count
//!    from the start of the chunk.
//! 2. `collect` puts the chunks in a row, which settles modules and, in `scopes`, the textual scopes of macros. Short
//!    and serial.
//! 3. `expand`: calls of macros between items, each a small walk of its own.
//! 4. `enter`: copies the lists into the tables of `G`, now that all numbers are known, and enters names.
//! 5. `imports::resolve`. What waited for a macro that is imported goes through 3 and 4 afterwards.
//!
//! | Module | What is there |
//! |---|---|
//! | walk.rs | the walk (1, 3) and its lists: `Chunk`, made of `Piece`s, with a `Hole` where a call of a macro is |
//! | itemattrs.rs, attributes.rs | attributes in front of items: reading them, and the list of what they say; `cfg` |
//! | nested.rs | items in bodies, and macros called in bodies that may make some |
//! | holes.rs | calls of macros between items, macros as attributes and derives, `expand` and `scopes` |
//! | enter.rs | the lists into the tables (4), names that are defined twice, intrinsics |
//! | visible.rs, stability.rs | asked later, of the text of an item: who sees it, which feature it needs |
pub use crate::walk::CRATE;
pub use crate::{enter::*, holes::*, itemattrs::*, nested::*, stability::*, visible::*, walk::*};
use crate::{glob::*, imports, lex::*, mac::*};
use std::sync::atomic::Ordering::*;
/// In edition 2015 the root has an `extern crate std;`, or `core`, unless it is another's name there.
#[cold]
fn old_root(g: &G, root: u32) {
    let sym = if g.feat(Feature::NoStd) { s::CORE } else { s::STD };
    let x = g.outside(root, sym);
    if x.is_none() || dk(x) != d::MOD || g.names.get(root, sym).ty.is_some() {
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
    if std == 0 || std == g.core.peek().0 || !g.feat(Feature::NoStd) || g.std.load(Relaxed) {
        return;
    }
    let n = g.crates.len() - 1;
    let k = g.crates.iter().position(|c| c.root == std).unwrap();
    let used = g.crates[k + 1..n]
        .iter()
        .any(|c| !c.feats.has(Feature::NoStd) || c.feats.has(Feature::ExternStd));
    g.unseen.tell(Unseen {
        name: true,
        alloc: if g.allocs.load(Relaxed) || k + 1 < n {
            NONE
        } else {
            alloc
        },
        std: if used { NONE } else { std },
    });
}

/// Enters all items of the crate, given what the walks of its chunks have found.
pub fn collect(g: &G, mut chunks: Vec<Chunk>) {
    let macros = g.syms.macs.load(Relaxed);
    if macros {
        in_bodies(g, &mut chunks);
    }
    if g.mac.procs.peek() {
        for i in chunks.iter().flat_map(|c| &c.pieces).flat_map(|p| &p.imports) {
            if i.name != i.sym && i.flags & GLOB == 0 {
                g.renames(i.name);
            }
        }
    }
    let root = g.root.peek();
    let mut mods = number_modules(g, &chunks);
    if macros {
        g.mac.decls.put(
            g.macs_below()
                .any(|i| matches!(DefinedIn::read(g.mac.defs[i].defined_in), DefinedIn::Module(_))),
        );
    }
    for m in chunks.iter().flat_map(|c| &c.marks) {
        if let Mark::Uses(uses) = m {
            macro_uses(g, uses);
        }
    }
    let files = if g.mac.procs.peek() {
        files_of(g, &chunks, &mods)
    } else {
        vec![]
    };
    mods.push(Mods::default());
    let filled = if macros { scopes(g, &chunks, &mods) } else { vec![] };
    crate::subt(" macros");
    // The pieces in the order of the source, those of expansions with the last entry of `mods`.
    let mut filled = filled.into_iter();
    let mut list = vec![];
    for (i, c) in chunks.into_iter().enumerate() {
        for p in c.pieces {
            let h = p.hole.is_some();
            list.push((i, p));
            if h {
                list.extend(filled.next().unwrap().into_iter().map(|p| (mods.len() - 1, p)));
            }
        }
    }
    let late = enter(g, &list, &mods);
    g.mac.entered.store(true, Relaxed);
    if !crate::inside() && g.crates.last().unwrap().edition == "2015" && !crate::attrform::coreless(g) {
        old_root(g, root);
    }
    if crate::inside() || g.feat(Feature::NoStd) {
        crate::prelude_of(g, &g.crates.last().unwrap().edition);
        if !crate::inside() {
            no_std(g);
        }
    }
    crate::subt(" enter");
    rounds(g, late, &mods, files);
    find_main(g);
    passed(g);
    if g.mac.procs.peek() {
        shorten(g);
    }
    let log = g.mac.log.get_mut();
    if !log.is_sorted_by_key(|x| x.0) {
        log.sort_by_key(|x| x.0);
    }
    g.mac.made.get_mut().sort_unstable();
    g.check_features();
    g.mac.xitems.store(g.mac.space.mark(), Relaxed);
}
/// Enters the modules of the chunks in the order of the source. What the numbers of modules in each chunk mean.
fn number_modules(g: &G, chunks: &[Chunk]) -> Vec<Mods> {
    let root = g.root.peek();
    let mut cur = root;
    let mut mods = vec![];
    for c in chunks {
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
    mods
}
/// The files of modules, for order.rs: the module, and where its items begin.
fn files_of(g: &G, chunks: &[Chunk], mods: &[Mods]) -> Vec<(u32, u32)> {
    let mut files = vec![];
    for (c, m) in chunks.iter().zip(mods) {
        for x in &c.marks {
            if let Mark::Start(p, _) = x {
                files.push((m.up[0], *p));
            }
        }
    }
    // A crate that a `#![cfg(..)]` cuts out has none.
    let first = mods.iter().position(|m| m.up[..] == [g.root.peek()]);
    if let Some(i) = first.filter(|i| g.own(chunks[*i].from.0)) {
        files.push((g.root.peek(), chunks[i].from.0));
    }
    files
}
/// Resolves imports, and what waits for macros by path (`late`), which in turn may make items and imports.
fn rounds(g: &G, mut late: Vec<Hole>, mods: &[Mods], files: Vec<(u32, u32)>) {
    let mut im = imports::Imports::default();
    let mut walked = 0;
    let mut walk = (g.mac.procs.peek()).then(|| crate::order::Walk::new(g, files));
    loop {
        *g.mac.awaited.write().unwrap() = late.iter().filter_map(|h| Some((h.m, waiting_name(g, h.p)?))).collect();
        im.resolve(g, late.is_empty());
        if !g.syms.macs.load(Relaxed) {
            break;
        }
        let mut any = macro_imports(g);
        if let Some(w) = &mut walk {
            let t = std::time::Instant::now();
            any |= w.step();
            walked += t.elapsed().as_micros() as u64;
        }
        let old: Vec<u32> = late.iter().map(|h| h.p).collect();
        let list: Vec<_> = expand_late(g, &late).into_iter().map(|p| (mods.len() - 1, p)).collect();
        late = enter(g, &list, mods);
        // When nothing changes any more there is one more round, with `last`, in which nothing may wait.
        if !any && late.iter().map(|h| h.p).eq(old) && (late.is_empty() || g.mac.last.swap(true, Relaxed)) {
            break;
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
        not_found(g, h);
    }
    im.check(g);
}
/// The name of what waits at `p`, attributes first, if it is an item that a path can name.
fn waiting_name(g: &G, p: u32) -> Option<u32> {
    let mut q = p;
    while g.tok(q) == k::HASH {
        q += 2 + g.tok(q + 1).payload();
    }
    if g.tok(q) == kw(s::PUB) {
        q += 1;
        if g.tok(q).kind() == k::LP {
            q += g.tok(q).payload() + 1;
        }
    }
    let names = [s::STRUCT, s::ENUM, s::TRAIT, s::TYPE, s::FN, s::CONST, s::STATIC, s::MOD];
    let named = names.iter().any(|n| g.tok(q) == kw(*n)) && g.tok(q + 1).kind() == k::IDENT;
    named.then(|| g.tok(q + 1).payload())
}
/// Expands the holes `late` as far as their macros are known by now, and enters the macros that this defines.
fn expand_late(g: &G, late: &[Hole]) -> Vec<Piece> {
    let (new, nfiles) = (g.mac.space.mark(), g.files.late.lock().unwrap().len());
    let filled = expand(g, late);
    let mut files: Vec<(u32, u32)> = g.files.late.lock().unwrap()[nfiles..]
        .iter()
        .map(|c| (c.base, c.base + c.n))
        .collect();
    files.append(&mut g.files.reused.lock().unwrap());
    let mut pieces = vec![];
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
        for u in &r.uses {
            macro_uses(g, u);
        }
        pieces.extend(r.pieces);
    }
    pieces
}
/// Says which macro hole `h` still waits for, now that all is known.
#[cold]
fn not_found(g: &G, h: &Hole) {
    let mut x = X::new(g);
    (x.module, x.scope) = (h.m, Some(h.scope));
    let mut q = h.p;
    loop {
        while g.tok(q).kind() != k::MACID {
            q += 1;
        }
        if at_mac(g, h.p)
            || g.tok(q).kind() == k::EOF
            || g.tok(q).payload() != s::MACRO_RULES && opens(g.tok(q + 2)) && x.find(call_start(g, q)).found.is_none()
        {
            x.missing(q);
        }
        q += 1;
    }
}
/// Finds the program's `main`, and makes room for the fns around it: `G::main`, `G::start`.
fn find_main(g: &G) {
    let root = g.root.peek();
    let mut f = g.names.get(root, s::MAIN).val;
    if f.is_none() && g.modules[root as usize].globs != 0 {
        f = g.lookup(root, s::MAIN, 1);
        if f.is_some() && g.clash(root, s::MAIN, 1) {
            f = Def::NONE;
        }
    }
    if let (false, Some(x)) = (g.testing.peek(), crate::attrform::marked_main(g)) {
        f = x;
    }
    // The program has one for the linker.
    if g.feat(Feature::NoMain) {
        f = g.symbol_fn("main").map_or(Def::NONE, FnId::def);
    }
    // With `#![no_main]` the program starts as it says itself, with `--test` too: nobody calls the tests then.
    let makes_main = if g.testing.peek() {
        !g.feat(Feature::NoMain)
    } else {
        g.procmac.peek()
    };
    if makes_main {
        // It calls the tests, see `Fx::tests`; a `main` is one fn of many.
        let m = g.fns[FCLONE];
        let sig = g.crates.last().unwrap().tok;
        let f = g.fns.push(Func {
            name: s::MAIN,
            module: root,
            self_ty: Ty::NONE,
            sig,
            code: FnCode::Start(0).into(),
            params: List::EMPTY,
            ret: t::UNIT,
            nig: 0,
            nib: 0,
            np: 0,
            home: HomeBits::OWN,
            has_self: false,
            sized: false,
            ..m
        });
        g.main.put(Some(f));
        g.start.put(Some(f));
    } else if dk(f) == d::FN && g.fns[FnId::of(f)].has_body() {
        g.main.put(Some(FnId::of(f)));
        // Room for the fn that calls it and does what comes before and after, see `Fx::start`.
        let m = g.fns[FnId::of(f)];
        if !g.feat(Feature::NoMain) && g.real_std("rt", "lang_start", 1).is_some() {
            g.start.put(Some(g.fns.push(Func { code: FnCode::Start(0).into(), ..m })));
        }
    }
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
        let sym = e.sym();
        if sym & (EXT | SCOPE | MACSYM) != MACSYM || e.tvis != 0 {
            return;
        }
        if let Some(i) = mods.iter().position(|m| Owner::from(*m) == e.owner()) {
            l.push((sym, e.ty, i));
        }
    });
    l.sort_unstable_by_key(|x| (x.0, x.2));
    l.dedup_by_key(|x| x.0);
    l
}
/// Enters the macros of a `#[macro_use] extern crate`, see `Mark::Uses`.
pub fn macro_uses(g: &G, uses: &MacroUses) {
    let x = g.krate(g.root.peek(), uses.krate);
    if x.is_none() {
        return;
    }
    let mut l = macros_of(g, di(x) as u32);
    // `#[macro_use(a, b)]` takes these only.
    if let Some(only) = &uses.only {
        if let Some(q) = only.iter().find(|q| !l.iter().any(|x| x.0 == MACSYM | g.tok(**q).payload())) {
            fail(*q, "imported macro not found");
        }
        l.retain(|x| only.iter().any(|q| x.0 == MACSYM | g.tok(*q).payload()));
    }
    g.names.get_mut().reserve(l.len());
    for (s, x, _) in l {
        g.names.set(g.root.peek(), EXT | s, 0, x);
    }
    g.mac.uses.put(true);
}
pub fn export(g: &G, name: u32, id: u32, at: u32) {
    g.names.get_mut().reserve(1);
    g.mac.paths.row(name as usize).set(1);
    if !g.names.at(g.root.peek(), MACSYM | name).define(0, mkdef(d::MACRO, id), 0) {
        let open = g.mac_of(id as usize).open;
        fail(if open == 0 { at } else { open - 1 }, format!("the name `{}` is defined multiple times", g.name(name)));
    }
}
