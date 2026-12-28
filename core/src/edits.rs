//! After an edit that only changed what is within the bodies of fns of a library, in a process that stays: these bodies
//! are read and checked again, and nothing else. docs/design/engine.md.
//!
//! The file is lexed again and its tokens compared with the old ones. Those outside of bodies must be the same. A fn
//! whose body has changed gets the new tokens, of its head too. All others keep theirs, and the old stretch of source
//! is told where its tokens are now (`Cut::is_now`), for lines in messages and panics.
//!
//! What cannot be done this way is `None` here, and the crate is compiled again as a whole. That is always right, so
//! when in doubt it is done.
use crate::{glob::*, lex::*, load, mac::opens, project::Left};
use std::collections::{BTreeMap, HashSet};

/// What an edit has changed in a crate.
#[derive(Default)]
pub struct Edit {
    /// These have other bodies.
    pub fns: Vec<FnId>,
    /// The lines of these have changed, and it matters to their code.
    pub moved: Vec<FnId>,
}
/// How a file has changed, before anything is done about it.
pub struct Plan {
    old: &'static load::Cut,
    new: &'static load::Cut,
    /// Tokens that are the same: from which old one on, which new one, and how many.
    same: Vec<(u32, u32, u32)>,
    fns: Vec<FnId>,
    /// All fns of the file, by where their body is in `old`.
    all: Vec<(u32, FnId)>,
}

impl Plan {
    /// Where the new text is.
    pub fn text(&self) -> (usize, usize) {
        (self.new.file.s, self.new.file.e)
    }
}

/// Was fn `f` ever run for a constant? What came out may be in types and values anywhere.
fn was_run(g: &G, f: FnId) -> bool {
    let l = g.cbodies.lock().unwrap();
    l.contains_key(&(f.into(), false)) || l.contains_key(&(f.into(), true))
}
/// May the body of fn `n` be replaced? Not if others know more of it than its signature.
fn is_plain(g: &G, n: FnId) -> bool {
    let f = &g.fns[n];
    f.has_body()
        && !(f.konst && was_run(g, n))
        && !f.inner
        && f.opaques.is_none()
        && !f.asyn
        && f.intr == 0
        && !f.derived()
        && f.code.is_text()
        && g.tok(f.body()).kind() == k::LC
}
/// Are there items at the tokens `a..b`, a body, or may there be?
fn has_items(g: &G, a: u32, b: u32) -> bool {
    let item = |w: u32| {
        matches!(
            w,
            s::FN
                | s::STRUCT
                | s::ENUM
                | s::IMPL
                | s::MOD
                | s::USE
                | s::STATIC
                | s::TRAIT
                | s::TYPE
                | s::CONST
                | s::EXTERN
                | s::ASYNC
        )
    };
    (a..b).any(|q| {
        let t = g.tok(q);
        match t.kind() {
            k::KW => item(t.payload()),
            k::MACID => t.payload() == s::MACRO_RULES || t.payload() == s::INCLUDE || g.mac.makes(t.payload()),
            // `union`, `macro` and the like are names elsewhere.
            k::IDENT => matches!(g.name(t.payload()), "union" | "macro" | "auto"),
            _ => false,
        }
    })
}

/// With `PROJECT_LOG=1`: why it cannot be done in part.
fn no(_: &G, path: &str, why: u32) -> Option<Plan> {
    if std::env::var_os("PROJECT_LOG").is_some() {
        eprintln!("log all of the crate again: {path}: reason {why}");
    }
    None
}

/// Reads the file at `path`, of which `text` is what it has now. Nothing is changed yet.
pub fn plan(g: &G, path: &str, text: &[u8]) -> Option<Plan> {
    // The latest version of it, all in one stretch.
    let of_file: Vec<_> = g.files.cuts.iter().copied().filter(|c| c.file.path == path).collect();
    let Some(&old) = of_file.last() else {
        return no(g, path, 90);
    };
    if of_file.iter().filter(|c| std::ptr::eq(c.file, old.file)).count() != 1
        || !old.file.items()
        || !old.file.is_module()
    {
        return no(g, path, 1);
    }
    let Ok(Ok(new)) = guard(|| load::again(g, old, text)) else {
        return no(g, path, 91);
    };
    // Where the bodies are in `old`, those outside of others.
    let mut all: Vec<(u32, FnId)> = g
        .own_fns()
        .filter(|f| {
            let x = &g.fns[*f];
            // One that is derived has the place of its type.
            x.has_body() && x.body() < load::X0 && !x.derived()
        })
        .map(|f| (g.newest(g.fns[f].body()), f))
        .filter(|x| x.0.wrapping_sub(old.base) < old.n)
        .collect();
    all.sort_unstable();
    let at: BTreeMap<u32, FnId> = all.iter().copied().collect();
    if at.len() != all.len() {
        return no(g, path, 2);
    }
    let (before, after) = (g.offsets_in(old), g.offsets_in(new));
    if (before.len(), after.len()) != (old.n as usize, new.n as usize) {
        return no(g, path, 10);
    }
    // Where a token begins, also one behind the last.
    let start = |q: u32| {
        if q >= new.base && q <= new.base + new.n {
            after.get((q - new.base) as usize).map_or(new.e, |o| *o as usize)
        } else {
            before.get((q - old.base) as usize).map_or(old.e, |o| *o as usize)
        }
    };
    let len = |q: u32| g.len_at(g.tok(q), &g.src[start(q)..]);
    let raw = |q: u32| &g.src[start(q)..start(q) + len(q)];
    let (mut p, mut q) = (old.base, new.base);
    let (pe, qe) = (old.base + old.n, new.base + new.n);
    let mut plan = Plan { old, new, same: vec![], fns: vec![], all: all.clone() };
    let mut from = (p, q);
    // Up to here what is written counts, not only the tokens: within an attribute or the arguments of a macro.
    let mut exact = p;
    while p < pe && q < qe {
        let (a, b) = (g.tok(p), g.tok(q));
        if a.kind() != b.kind() {
            return no(g, path, 3);
        }
        if let Some(f) = at.get(&p).filter(|f| p >= exact && is_plain(g, **f)) {
            let (n, m) = (a.payload(), b.payload());
            let (o, w) = (start(p), start(q));
            if g.src[o..start(p + n)] != g.src[w..start(q + m)] {
                if has_items(g, q + 1, q + m) {
                    return no(g, path, 4);
                }
                plan.fns.push(*f);
                plan.same.push((from.0, from.1, p - from.0));
                (p, q) = (p + n + 1, q + m + 1);
                from = (p, q);
                continue;
            }
        }
        // Brackets have how far it is to the other one, which changes with the bodies in them.
        if !matches!(a.kind(), k::LP | k::LB | k::LC | k::RP | k::RB | k::RC) && (a != b || raw(p) != raw(q)) {
            if std::env::var_os("PROJECT_LOG").is_some() {
                eprintln!(
                    "log token {} of {}: {a:#x} {b:#x}, {:?} and {:?}",
                    p - old.base,
                    old.n,
                    String::from_utf8_lossy(raw(p)),
                    String::from_utf8_lossy(raw(q))
                );
            }
            return no(g, path, 5);
        }
        if a.kind() == k::MACID || a == k::HASH {
            let open = (p + 1..(p + 4).min(pe)).find(|i| opens(g.tok(*i)));
            exact = exact.max(open.map_or(p, |i| i + g.tok(i).payload()));
        }
        if p < exact && p + 1 < pe && q + 1 < qe {
            let gap = |q: u32| start(q + 1) > start(q) + len(q);
            if gap(p) != gap(q) {
                return no(g, path, 6);
            }
        }
        (p, q) = (p + 1, q + 1);
    }
    if p != pe || q != qe {
        return no(g, path, 7);
    }
    plan.same.push((from.0, from.1, p - from.0));
    // `line!()` and the like outside of bodies are in a value that is known by now.
    let is_in_body = |q: u32| {
        let i = all.partition_point(|x| x.0 <= q);
        i > 0 && q < all[i - 1].0 + g.tok(all[i - 1].0).payload()
    };
    let lined = g.lined.lock().unwrap();
    if lined
        .iter()
        .map(|q| g.newest(*q))
        .any(|q| q.wrapping_sub(old.base) < old.n && !is_in_body(q))
    {
        return no(g, path, 8);
    }
    Some(plan)
}

/// Puts what has changed in place.
pub fn carry_out(g: &G, left: &Left, plan: Plan, edit: &mut Edit) {
    let Plan { old, new, same, fns, all } = plan;
    let to = |q: u32| {
        let i = same.partition_point(|x| x.0 <= q);
        i.checked_sub(1)
            .map(|i| same[i])
            .filter(|x| q - x.0 < x.2)
            .map(|x| x.1 + (q - x.0))
    };
    // Where a scope of macros begins, or ends, in the new tokens too.
    let last = g.scope_at(old.base).bits();
    let scopes = |l: &[(u32, u32)]| {
        let mut more = vec![(new.base, last)];
        more.extend(
            l.iter()
                .filter(|x| x.0 >= old.base && x.0 - old.base <= old.n)
                .filter_map(|x| Some((to(x.0)?, x.1))),
        );
        more.sort_by_key(|x| x.0);
        more
    };
    let more = scopes(&g.mac.log);
    {
        let l = g.mac.log.get_mut();
        let i = l.partition_point(|x| x.0 < load::X0);
        l.splice(i..i, more.iter().copied());
    }
    left.more_scopes(&more);
    g.files.cuts.get_mut().push(new);
    left.more_files(new);

    for f in &fns {
        let x = g.fns.at(*f);
        // Its head is outside of bodies, so it has a place.
        let place = |q: u32| if q == 0 { Some(0) } else { to(g.newest(q)) };
        let gt = place(x.gt & !GC).map(|q| q | x.gt & GC);
        let body = to(g.newest(x.body()) - 1).map(|q| q + 1);
        match (place(x.sig), gt, body) {
            (Some(sig), Some(gt), Some(body)) => (x.sig, x.gt, x.code) = (sig, gt, FnCode::Text(body).into()),
            _ => panic!("a fn without a head"),
        }
    }
    // Those that stay may be on other lines now.
    let line = |q: u32| g.place(q).0;
    let before: Vec<(FnId, usize)> = all.iter().filter(|x| !fns.contains(&x.1)).map(|x| (x.1, line(x.0))).collect();
    // Those that a macro has made are on the line of its call.
    let made: Vec<(FnId, u32, usize)> = g
        .own_fns()
        .filter(|f| g.fns[*f].body() >= load::X0)
        .map(|f| (f, g.newest(g.srcpos(g.fns[f].body()))))
        .filter(|x| x.1.wrapping_sub(old.base) < old.n)
        .map(|x| (x.0, x.1, line(x.1)))
        .collect();
    old.is_now(same.clone());
    let changed: HashSet<FnId> = before.iter().filter(|x| line(g.fns[x.0].body()) != x.1).map(|x| x.0).collect();
    if g.lines_wanted() {
        edit.moved.extend(made.iter().filter(|x| line(x.1) != x.2).map(|x| x.0));
    }
    if g.lines_wanted() && !changed.is_empty() {
        edit.moved.extend(&changed);
        // What a macro of this file has made is on its lines, wherever that is.
        if (old.base..old.base + old.n).any(|q| g.tok(q) == tok(k::MACID, s::MACRO_RULES)) {
            edit.moved.extend(g.own_fns());
        }
    }
    // What knows its line has to be read again.
    let lined: Vec<u32> = g.lined.lock().unwrap().iter().map(|q| g.newest(*q)).collect();
    for f in changed {
        let b = g.newest(g.fns[f].body());
        if lined.iter().any(|q| (b..b + g.tok(b).payload()).contains(q)) {
            edit.fns.push(f);
        }
    }
    edit.fns.extend(fns);
    crate::places::follow(g, |q| q.wrapping_sub(old.base) < old.n || g.newest(q) != q);
}

/// Forgets what was made of the bodies in `edit`: their IR, and the code of all instances that have some of them in it.
pub fn forget(g: &G, edit: &Edit) {
    for f in &edit.fns {
        crate::instances::body_slot(g, *f).clear();
        let mut l = g.wbodies.lock().unwrap();
        for k in 0..4 {
            l.remove(&(f.bits() | k << 30));
        }
    }
    // The closures in them have code of their own.
    let of: HashSet<FnId> = edit.fns.iter().chain(&edit.moved).copied().collect();
    let closures = g
        .own_clos()
        .filter(|c| g.clos[*c].within.peek().as_fn().is_some_and(|f| of.contains(&f)));
    let changed: Vec<CallableBits> = of
        .iter()
        .map(|f| (*f).into())
        .chain(closures.map(CallableBits::closure))
        .collect();
    let all = crate::project::Code::all();
    let stale: Vec<HashSet<CallableBits>> = all.iter().map(|c| c.taken.with(changed.iter().copied())).collect();
    for (code, stale) in all.iter().zip(&stale) {
        forget_code(g, code, stale);
    }
    // An error of a constant is that of the instance that asked for it, and belongs to all ways of making code: who has
    // no such instance any more makes it again, too.
    g.unsure.lock().unwrap().retain(|(of, _)| {
        let is_stale = |f: CallableBits| stale.iter().any(|l| l.contains(&f));
        match of.as_instance() {
            Some(i) if is_stale(g.inst(i as usize).f) => {
                all.iter().for_each(|code| code.made.forget(i));
                false
            }
            Some(_) => true,
            None => !of.as_fn().is_some_and(|f| is_stale(f.into())),
        }
    });
}
/// The code of all instances of the fns in `stale` is to be made again.
fn forget_code(g: &G, code: &crate::project::Code, stale: &HashSet<CallableBits>) {
    for i in g.base.insts..g.insts.len() as u32 {
        if stale.contains(&g.inst(i as usize).f) {
            code.made.forget(i);
        }
    }
    code.done.iter().for_each(|d| d.forget(stale));
}
/// A build that failed has ended while bodies were put into others. Those that it gave up are noted as such that nobody
/// takes in: forgets that, and what was made of others which counted on it.
pub fn forget_failed(g: &G) {
    for code in crate::project::Code::all() {
        let given_up: Vec<CallableBits> = code.done.iter().flat_map(|d| d.given_up()).collect();
        if !given_up.is_empty() {
            forget_code(g, code, &code.taken.with(given_up.into_iter()));
        }
    }
}
