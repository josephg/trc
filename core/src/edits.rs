//! After an edit that only changed what is within the bodies of fns of a library, in a process that stays: these bodies
//! are read and checked again, and nothing else. docs/design/engine.md.
//!
//! The file is lexed again and its tokens compared with the old ones. Those outside of bodies must be the same. A fn
//! whose body has changed gets the new tokens, of its head too. All others keep theirs, and the old stretch of source
//! is told where its tokens are now (`Cut::is_now`), for lines in messages and panics.
//!
//! What cannot be done this way is `None` here, and the crate is compiled again as a whole. That is always right, so
//! when in doubt it is done.
use crate::{glob::*, ir, lex::*, load, mac::opens, project::Left, types::*};
use std::collections::{BTreeMap, HashSet};

/// What an edit has changed in a crate.
#[derive(Default)]
pub struct Edit {
    /// These have other bodies.
    pub fns: Vec<u32>,
    /// The lines of these have changed, and it matters to their code.
    pub moved: Vec<u32>,
}
/// How a file has changed, before anything is done about it.
pub struct Plan {
    pub old: &'static load::Cut,
    pub new: &'static load::Cut,
    /// Tokens that are the same: from which old one on, which new one, and how many.
    pub same: Vec<(u32, u32, u32)>,
    pub fns: Vec<u32>,
    /// All fns of the file, by where their body is in `old`.
    pub all: Vec<(u32, u32)>,
}

impl Plan {
    /// Where the new text is.
    pub fn text(&self) -> (usize, usize) {
        (self.new.file.s, self.new.file.e)
    }
}

/// Was fn `f` ever run for a constant? What came out may be in types and values anywhere.
fn was_run(g: &G, f: u32) -> bool {
    let l = g.cbodies.lock().unwrap();
    l.contains_key(&(f, false)) || l.contains_key(&(f, true))
}
/// May the body of fn `n` be replaced? Not if others know more of it than its signature.
pub fn is_plain(g: &G, n: u32) -> bool {
    !g.fns[n as usize].inner && is_open(g, n)
}
/// May the body of fn `n` be read again, if its text is the same?
pub fn is_open(g: &G, n: u32) -> bool {
    let f = &g.fns[n as usize];
    f.body != 0
        && !(f.konst && was_run(g, n))
        && f.opaques == 0
        && !f.asyn
        && f.intr == 0
        && !f.derived()
        && f.import == 0
        && g.tok(f.body) & 63 == k::LC
}
/// Are there items at the tokens `a..b`, a body, or may there be?
pub fn has_items(g: &G, a: u32, b: u32) -> bool {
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
        match t & 63 {
            k::KW => item(t >> 6),
            k::MACID => t >> 6 == s::MACRO_RULES || t >> 6 == s::INCLUDE || g.mac.makes(t >> 6),
            // `union`, `macro` and the like are names elsewhere.
            k::IDENT => matches!(g.name(t >> 6), "union" | "macro" | "auto"),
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
pub fn plan(g: &'static G, path: &str, text: &[u8]) -> Option<Plan> {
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
    let mut all: Vec<(u32, u32)> = (g.base.fns..g.fns.len() as u32)
        .filter(|f| {
            let x = &g.fns[*f as usize];
            // One that is derived has the place of its type.
            x.body != 0 && x.body < load::X0 && !x.derived()
        })
        .map(|f| (g.newest(g.fns[f as usize].body), f))
        .filter(|x| x.0.wrapping_sub(old.base) < old.n)
        .collect();
    all.sort_unstable();
    let at: BTreeMap<u32, u32> = all.iter().copied().collect();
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
        if a & 63 != b & 63 {
            return no(g, path, 3);
        }
        if let Some(f) = at.get(&p).filter(|f| p >= exact && is_plain(g, **f)) {
            let (n, m) = (a >> 6, b >> 6);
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
        if !matches!(a & 63, k::LP | k::LB | k::LC | k::RP | k::RB | k::RC) && (a != b || raw(p) != raw(q)) {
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
        if a & 63 == k::MACID || a == k::HASH {
            let open = (p + 1..(p + 4).min(pe)).find(|i| opens(g.tok(*i)));
            exact = exact.max(open.map_or(p, |i| i + (g.tok(i) >> 6)));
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
        i > 0 && q < all[i - 1].0 + (g.tok(all[i - 1].0) >> 6)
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
pub fn carry_out(g: &'static G, left: &'static Left, plan: Plan, edit: &mut Edit) {
    let Plan { old, new, same, fns, all } = plan;
    let to = |q: u32| {
        let i = same.partition_point(|x| x.0 <= q);
        i.checked_sub(1)
            .map(|i| same[i])
            .filter(|x| q - x.0 < x.2)
            .map(|x| x.1 + (q - x.0))
    };
    // Where a scope of macros begins, or ends, in the new tokens too.
    let last = g.scope_at(old.base);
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
        let x = g.fns.at(*f as usize);
        // Its head is outside of bodies, so it has a place.
        let place = |q: u32| if q == 0 { Some(0) } else { to(g.newest(q)) };
        let gt = place(x.gt & !GC).map(|q| q | x.gt & GC);
        let body = to(g.newest(x.body) - 1).map(|q| q + 1);
        match (place(x.sig), gt, body) {
            (Some(sig), Some(gt), Some(body)) => (x.sig, x.gt, x.body) = (sig, gt, body),
            _ => panic!("a fn without a head"),
        }
    }
    // Those that stay may be on other lines now.
    let line = |q: u32| g.place(q).0;
    let before: Vec<(u32, usize)> = all.iter().filter(|x| !fns.contains(&x.1)).map(|x| (x.1, line(x.0))).collect();
    // Those that a macro has made are on the line of its call.
    let made: Vec<(u32, u32, usize)> = (g.base.fns..g.fns.len() as u32)
        .filter(|f| g.fns[*f as usize].body >= load::X0)
        .map(|f| (f, g.newest(g.srcpos(g.fns[f as usize].body))))
        .filter(|x| x.1.wrapping_sub(old.base) < old.n)
        .map(|x| (x.0, x.1, line(x.1)))
        .collect();
    old.is_now(same.clone());
    let changed: HashSet<u32> = before
        .iter()
        .filter(|x| line(g.fns[x.0 as usize].body) != x.1)
        .map(|x| x.0)
        .collect();
    if g.lines_wanted() {
        edit.moved.extend(made.iter().filter(|x| line(x.1) != x.2).map(|x| x.0));
    }
    if g.lines_wanted() && !changed.is_empty() {
        edit.moved.extend(&changed);
        // What a macro of this file has made is on its lines, wherever that is.
        if (old.base..old.base + old.n).any(|q| g.tok(q) == tok(k::MACID, s::MACRO_RULES)) {
            edit.moved.extend(g.base.fns..g.fns.len() as u32);
        }
    }
    // What knows its line has to be read again.
    let lined: Vec<u32> = g.lined.lock().unwrap().iter().map(|q| g.newest(*q)).collect();
    for f in changed {
        let b = g.newest(g.fns[f as usize].body);
        if lined.iter().any(|q| (b..b + (g.tok(b) >> 6)).contains(q)) {
            edit.fns.push(f);
        }
    }
    edit.fns.extend(fns);
    crate::places::follow(g, |q| q.wrapping_sub(old.base) < old.n || g.newest(q) != q);
}

/// `p`: an address of a body, or up to 2.
pub fn give_back(g: &G, p: usize) {
    if p > 2 {
        ir::give_back(g, p as *const ir::Kept);
    }
}
/// Gives back what was made of the bodies in `edit`: their IR, and the code of all instances that have some of them in
/// it. No thread may be at work. Closures whose types nobody will ask for again go to `dead`.
pub fn forget(g: &'static G, edit: &Edit, dead: &mut HashSet<u32>) {
    if edit.fns.is_empty() && edit.moved.is_empty() {
        return;
    }
    for f in &edit.fns {
        give_back(g, g.gbodies.raw_get(*f) as usize);
        g.gbodies.set(*f as usize, std::ptr::null());
        let mut l = g.wbodies.lock().unwrap();
        for k in 0..4 {
            if let Some(p) = l.remove(&(f | k << 30)) {
                give_back(g, p.get().copied().unwrap_or(0));
            }
        }
    }
    let of: HashSet<u32> = edit.fns.iter().chain(&edit.moved).copied().collect();
    let read: HashSet<u32> = edit.fns.iter().copied().collect();
    // The closures in them have code of their own. Of a body that is read again these are others, with other types.
    let mut closures = vec![];
    for c in g.base.clos..g.clos.len() as u32 {
        let x = g.clos.at(c as usize);
        if of.contains(&x.own) {
            closures.push(c | CLOF);
        }
        if read.contains(&x.own) && !x.kept.is_null() {
            give_back(g, std::mem::replace(&mut x.kept, std::ptr::null()) as usize);
            dead.insert(c);
        }
    }
    let stale = g.taken.with(of.iter().copied().chain(closures));
    drop_code(g, |f| stale.contains(&f), &Gone::default());
}
/// Forgets the code of all instances of fns that are `stale`, or for types that are `gone`.
pub fn drop_code(g: &'static G, stale: impl Fn(u32) -> bool, gone: &Gone) {
    for i in g.base.insts..g.insts.len() as u32 {
        let m = g.made.at(i as usize);
        let x = &g.insts[i as usize];
        if m.state != 0 && (stale(x.f) || gone.has(x.args)) {
            m.state = 0;
        }
    }
    g.done.iter().for_each(|d| d.forget(g, |f, t| stale(f) || gone.has(t)));
}

/// The types in which something occurs that is no more.
#[derive(Default)]
pub struct Gone(Vec<bool>);
impl Gone {
    /// Closures by number, and versions of crates.
    pub fn new(g: &G, closures: &HashSet<u32>, crates: &HashSet<u16>) -> Self {
        // A type comes after those that it consists of.
        let n = g.tys.len();
        let mut l = vec![false; n];
        let row = |i: u32| !crates.is_empty() && crates.contains(&crate::shared::crate_of_row(i));
        for t in 0..n {
            let of = |t: Ty| l.get((t & BASE) as usize).is_some_and(|x| *x);
            let list = |a: u32, n: u32| g.tylist.slice(a as usize, n as usize).iter().any(|e| of(*e));
            l[t] = match g.tys[t] {
                Tk::Closure(c, a) => closures.contains(&c) || of(a),
                Tk::Array(e, n) => of(e) || n >= LEN && of(n & !LEN),
                Tk::FnPtr(a, b) => of(a) || of(b),
                Tk::Dyn(d, a, b) => of(a) || of(b) || g.shape(d).0 != NONE && row(g.shape(d).0),
                Tk::Slice(e) | Tk::Ptr(e) => of(e),
                Tk::FnDef(f, e) => f >= NBF && row(f) || of(e),
                Tk::Proj(i, e) => row(i) || of(e),
                Tk::Struct(a) | Tk::Enum(a) => row(a),
                Tk::App(a, i, n) => row(a) || list(i, n),
                Tk::Tuple(i, n) => list(i, n),
                _ => false,
            };
        }
        Gone(l)
    }
    fn has(&self, t: Ty) -> bool {
        !self.0.is_empty() && self.0.get((t & BASE) as usize).is_some_and(|x| *x)
    }
}

/// Gives back the buffers in which no code is that somebody may need. Where little is left, it is forgotten too, and
/// made again elsewhere if it is asked for: up to so many bytes each time.
pub fn sweep<C: crate::cg::Gen + 'static>(g: &'static G) {
    const AGAIN: usize = 128 << 10;
    let first = g.old.parts.len() + 1;
    let n = g.codes.count();
    // Bytes that are needed, and instances.
    let mut left = vec![(0usize, 0u32); n];
    let here = (g.base.insts as usize..g.insts.len()).filter(|i| g.made.raw_get(*i as u32).state == 2);
    for i in here.clone() {
        let b = &g.pbatch[i];
        let x = &mut left[b.worker as usize];
        *x = (x.0 + b.size(), x.1 + 1);
    }
    let mut again = 0;
    let few: Vec<bool> = (0..n)
        .map(|i| {
            let few = i >= first
                && g.codes.is_sealed(i)
                && left[i].1 != 0
                && left[i].0 * 4 < g.codes.all::<C>()[i].code().n
                && again + left[i].0 <= AGAIN;
            again += if few { left[i].0 } else { 0 };
            few
        })
        .collect();
    if again != 0 {
        for i in here.filter(|i| few[g.pbatch[*i].worker as usize]) {
            g.made.at(i).state = 0;
        }
    }
    for i in (first..n).filter(|i| (left[*i].1 == 0 || few[*i]) && g.codes.is_sealed(*i)) {
        g.codes.free::<C>(i);
    }
}
