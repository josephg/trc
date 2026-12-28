//! After an edit that adds fns to a library, takes some away or changes their signatures, in a process that stays:
//! only the bodies that name one of them are read again, in whatever crate they are. docs/design/engine.md.
//!
//! The library is read once more by itself, up to its signatures, in rows of its own that nobody else ever sees. So all
//! errors are found, and told, as in a clean build. If there are none, the two versions are compared: of the tokens
//! outside of fns all must be the same (`units`), and so must be the number of rows in all other tables. Then what
//! has changed is put into the old tables, where all else keeps its number. A fn with another signature is a new one:
//! what is known of the old one, as the closures and impls that its type is asked for, does not hold for it.
//!
//! A body is affected if a token in it has the name of such a fn, or calls a macro whose definition has that
//! (`Names`). A name outside of bodies may stand for anything: then all of that crate is compiled again, unless it is
//! clear that it has nothing to do with it (`Scan::outside`).
use crate::{
    decls,
    edits::{self, Plan},
    fx::Fx,
    glob::*,
    ids::TYOWN,
    impls,
    lex::*,
    load, shared,
};
use std::collections::{HashMap, HashSet};

/// A fn with a body in a file: its first token, the `{`, what comes behind it, its row, and how many tokens outside
/// of fns are before it.
struct Unit {
    from: u32,
    body: u32,
    end: u32,
    f: u32,
    gap: usize,
}
/// A file as `G` has it, to compare.
struct View {
    g: &'static G,
    cut: &'static load::Cut,
    at: Vec<usize>,
}
impl View {
    fn new(g: &'static G, cut: &'static load::Cut) -> Option<Self> {
        let at: Vec<usize> = g.offsets_in(cut).iter().map(|o| *o as usize).collect();
        (at.len() == cut.n as usize).then_some(View { g, cut, at })
    }
    /// Where a token begins, also one behind the last.
    fn start(&self, q: u32) -> usize {
        self.at.get((q - self.cut.base) as usize).copied().unwrap_or(self.cut.e)
    }
    fn end(&self, q: u32) -> usize {
        self.start(q) + self.g.len_at(self.g.tok(q), &self.g.src[self.start(q)..])
    }
    fn raw(&self, q: u32) -> &'static [u8] {
        &self.g.src[self.start(q)..self.end(q)]
    }
    /// Is token `q` here as `p` is in `o`? Brackets have how far it is to the other one, which may differ.
    fn is_as(&self, q: u32, o: &View, p: u32) -> bool {
        let (a, b) = (self.g.tok(q), o.g.tok(p));
        a & 63 == b & 63
            && (matches!(a & 63, k::LP | k::LB | k::LC | k::RP | k::RB | k::RC) || a == b && self.raw(q) == o.raw(p))
    }
    /// The fns in it, and the tokens outside of them. `fns`: by their `{`.
    fn units(&self, fns: &HashMap<u32, u32>) -> (Vec<Unit>, Vec<u32>) {
        let (mut q, end) = (self.cut.base, self.cut.base + self.cut.n);
        let (mut l, mut gaps, mut from) = (vec![], vec![], q);
        while q < end {
            let t = self.g.tok(q);
            if let Some(f) = fns.get(&q) {
                gaps.truncate(gaps.len() - (q - from) as usize);
                let e = q + (t >> 6) + 1;
                l.push(Unit { from, body: q, end: e, f: *f, gap: gaps.len() });
                (q, from) = (e, e);
                continue;
            }
            gaps.push(q);
            match t & 63 {
                k::LP | k::LB => {
                    let e = q + (t >> 6) + 1;
                    gaps.extend(q + 1..e);
                    q = e;
                    continue;
                }
                k::LC | k::RC => from = q + 1,
                _ if t == k::SEMI => from = q + 1,
                _ => {}
            }
            q += 1;
        }
        (l, gaps)
    }
    /// Attributes that say something of the fn alone.
    fn has_plain_head(&self, u: &Unit) -> bool {
        let mut q = u.from;
        while q < u.body {
            if self.g.tok(q) == k::HASH {
                if self.g.tok(q + 1) & 63 != k::LB || self.g.tok(q + 2) & 63 != k::IDENT {
                    return false;
                }
                let name = self.g.name(self.g.tok(q + 2) >> 6);
                if !matches!(
                    name,
                    "inline"
                        | "must_use"
                        | "doc"
                        | "allow"
                        | "expect"
                        | "warn"
                        | "deny"
                        | "cfg"
                        | "cold"
                        | "deprecated"
                ) {
                    return false;
                }
                q += 1 + (self.g.tok(q + 1) >> 6);
            }
            q += 1;
        }
        true
    }
}

/// What has changed in a file of a library.
pub struct Items {
    plan: Plan,
    path: &'static str,
    /// Rows of the version that is read for this alone; each with the one that it replaces.
    added: Vec<(u32, Option<u32>)>,
    removed: Vec<u32>,
}
impl Items {
    /// Where the new text is.
    pub fn text(&self) -> (usize, usize) {
        self.plan.text()
    }
}
/// With `PROJECT_LOG=1`: why it cannot be done.
fn no<T>(why: &str) -> Option<T> {
    if std::env::var_os("PROJECT_LOG").is_some() {
        eprintln!("log all of the crate again: {why}");
    }
    None
}
/// A row that is no fn any more.
fn is_dead(f: &Func) -> bool {
    f.sig == NONE
}
fn fns_of(g: &G) -> impl Iterator<Item = u32> + '_ {
    (g.base.fns..g.fns.len() as u32).filter(|f| !is_dead(&g.fns[*f as usize]))
}
/// The fns whose body is in `cut`, by its `{`; `at`: where that is now.
fn bodies_in(g: &G, cut: &load::Cut, at: impl Fn(u32) -> u32) -> HashMap<u32, u32> {
    fns_of(g)
        .filter(|f| {
            let x = &g.fns[*f as usize];
            x.body != 0 && x.body < load::X0 && !x.derived()
        })
        .map(|f| (at(g.fns[f as usize].body), f))
        .filter(|x| x.0.wrapping_sub(cut.base) < cut.n)
        .collect()
}

/// Compares the file at `path`, which has `text` now, with that in `s`, the version of `g` that was just read.
pub fn plan(g: &'static G, s: &'static G, path: &str, text: &[u8]) -> Option<Items> {
    let only = |g: &'static G| {
        let l: Vec<&'static load::Cut> = g.files.cuts.iter().copied().filter(|c| c.file.path == path).collect();
        let last = *l.last()?;
        let one = l.iter().filter(|c| std::ptr::eq(c.file, last.file)).count() == 1;
        (one && last.file.items() && last.file.is_module()).then_some(last)
    };
    let (Some(old), Some(other)) = (only(g), only(s)) else {
        return no("a file is in several parts");
    };
    let Ok(Ok(new)) = guard(|| load::again(g, old, text)) else {
        return no("a file cannot be read");
    };
    if (new.n, new.e - new.s) != (other.n, other.e - other.s) {
        return no("a file was changed meanwhile");
    }
    let (Some(a), Some(b)) = (View::new(g, old), View::new(g, new)) else {
        return no("tokens without a place");
    };
    let before = bodies_in(g, old, |q| g.newest(q));
    let now = bodies_in(s, new, |q| {
        if q.wrapping_sub(other.base) < other.n {
            q - other.base + new.base
        } else {
            0
        }
    });
    let ((old_units, x), (new_units, y)) = (a.units(&before), b.units(&now));
    if old_units.len() != before.len() || new_units.len() != now.len() {
        return no("a fn in a fn");
    }
    let mut plan = Plan { old, new, same: vec![], fns: vec![], all: vec![] };
    let show = |v: &View, q: u32| {
        let e = (q + 4).min(v.cut.base + v.cut.n - 1);
        String::from_utf8_lossy(&g.src[v.start(q)..v.end(e)]).into_owned()
    };
    let differ = |i: usize| {
        if std::env::var_os("PROJECT_LOG").is_some() {
            eprintln!("log token {i} of {} and {}: {:?} and {:?}", x.len(), y.len(), show(&a, x[i]), show(&b, y[i]));
        }
        no("something else than fns has changed")
    };
    if x.len() != y.len() {
        return differ((0..x.len().min(y.len())).find(|i| !b.is_as(y[*i], &a, x[*i])).unwrap_or(0));
    }
    // The same outside of fns, also where there is space: that counts within macros.
    let mut run: Option<(u32, u32, u32)> = None;
    for (i, (p, q)) in x.iter().zip(&y).enumerate() {
        let next = i + 1 < x.len() && x[i + 1] == p + 1 && y[i + 1] == q + 1;
        if !b.is_as(*q, &a, *p) || next && (a.start(p + 1) > a.end(*p)) != (b.start(q + 1) > b.end(*q)) {
            return differ(i);
        }
        match &mut run {
            Some(r) if r.0 + r.2 == *p && r.1 + r.2 == *q => r.2 += 1,
            _ => plan.same.extend(run.replace((*p, *q, 1))),
        }
    }
    plan.same.extend(run);
    // By place and name.
    let mut by: HashMap<(usize, u32), [Vec<&Unit>; 2]> = HashMap::new();
    let name = |g: &G, u: &Unit| g.fns[u.f as usize].name;
    for u in &old_units {
        by.entry((u.gap, name(g, u))).or_default()[0].push(u);
    }
    for u in &new_units {
        // Symbols are those of all crates.
        by.entry((u.gap, name(s, u))).or_default()[1].push(u);
    }
    let (mut added, mut removed) = (vec![], vec![]);
    for [o, n] in by.values() {
        match (&o[..], &n[..]) {
            ([o], [n]) => {
                let text = |v: &View, u: &Unit| &g.src[v.start(u.from)..v.end(u.end - 1)];
                if text(&a, o) == text(&b, n) {
                    plan.same.push((o.from, n.from, o.end - o.from));
                    plan.all.push((o.body, o.f));
                    continue;
                }
                let head = o.body - o.from;
                if n.body - n.from == head
                    && (0..head).all(|i| b.is_as(n.from + i, &a, o.from + i))
                    && edits::is_plain(g, o.f)
                    && !edits::has_items(g, n.body + 1, n.end)
                {
                    plan.same.push((o.from, n.from, head));
                    plan.all.push((o.body, o.f));
                    plan.fns.push(o.f);
                    continue;
                }
                if !is_simple(g, &a, o) || !is_simple(s, &b, n) {
                    return no("a fn has changed that is more than a fn");
                }
                added.push((n.f, Some(o.f)));
                removed.push(o.f);
            }
            ([o], []) if is_simple(g, &a, o) => removed.push(o.f),
            ([], [n]) if is_simple(s, &b, n) => added.push((n.f, None)),
            _ => return no("a fn has come or gone that is more than a fn"),
        }
    }
    plan.same.sort_unstable();
    plan.all.sort_unstable();
    added.sort_unstable();
    // `line!()` and the like outside of bodies are in a value that is known by now.
    let lined = g.lined.lock().unwrap();
    let outside = |q: u32| x.binary_search(&q).is_ok();
    if lined.iter().map(|q| g.newest(*q)).any(outside) {
        return no("the line of something is known");
    }
    Some(Items { plan, path: old.file.path, added, removed })
}
/// A fn of a module or an impl without a trait, that nothing but its name leads to.
fn is_simple(g: &G, v: &View, u: &Unit) -> bool {
    let f = &g.fns[u.f as usize];
    let taken = |other: u32| {
        let y = &g.fns[other as usize];
        other != u.f && y.name == f.name && y.self_ty != NONE && g.owner(y.self_ty) == g.owner(f.self_ty)
    };
    edits::is_plain(g, u.f)
        && f.tr == 0
        && !f.cabi
        && v.has_plain_head(u)
        && if f.imp == 0 {
            g.names.get(f.module, f.name).val == mkdef(d::FN, u.f)
        } else {
            f.self_ty != NONE && !fns_of(g).any(taken)
        }
}
/// Do the two versions differ in nothing but the fns of `l`?
pub fn fits(g: &G, s: &G, l: &[Items]) -> bool {
    let first = |g: &G| g.win.rows.0 as usize;
    let mut other = vec![];
    macro_rules! same { ($($t:ident)*) => { $(if g.$t.len() - first(g) != s.$t.len() - first(s) {
        other.push(stringify!($t));
    })* } }
    same! { modules globs adts variants fields aliases traits atys timpls titems }
    let left = |g: &G| crate::project::left(g.win.no).unwrap();
    if left(g).ends[1] - g.win.rows.0 != left(s).ends[1] - s.win.rows.0 {
        other.push("consts");
    }
    // Those that were declared, and not what bodies have brought.
    let declared = |g: &G| {
        let later = left(g).later.lock().unwrap();
        fns_of(g).filter(|f| *f < left(g).ends[0] || later.contains(f)).count()
    };
    if (g.impls.len(), g.imports.len(), g.steps.len()) != (s.impls.len(), s.imports.len(), s.steps.len()) {
        other.push("impls or imports");
    }
    if g.mac.defs.len() - g.base.macs as usize != s.mac.defs.len() - s.base.macs as usize {
        other.push("macros");
    }
    let (more, less) = l.iter().fold((0, 0), |n, x| (n.0 + x.added.len(), n.1 + x.removed.len()));
    let room = g.fns.len() + more < g.fns.cap();
    if declared(g) + more != declared(s) + less {
        other.push("fns");
    }
    room && other.is_empty() || no::<()>(&format!("other rows have changed: {other:?}")).is_some()
}

/// The fns that are new, by row, and what they replace; those that are gone.
#[derive(Default)]
pub struct Changed {
    pub new: Vec<(u32, Option<u32>)>,
    pub gone: Vec<u32>,
    /// Names of these.
    pub names: HashSet<u32>,
    /// Names of which only the signature has changed.
    pub kept: HashSet<u32>,
}

/// Puts what has changed in the tables of `g`. No thread may be at work.
pub fn carry_out(
    g: &'static G,
    s: &'static G,
    left: &'static crate::project::Left,
    l: Vec<Items>,
    edit: &mut edits::Edit,
) -> Changed {
    let mut c = Changed::default();
    let mut coming = vec![];
    for x in l {
        let (new, other) = (x.plan.new, s.files.cuts.iter().copied().rfind(|c| c.file.path == x.path).unwrap());
        edits::carry_out(g, left, x.plan, edit);
        for f in x.removed {
            let y = *g.fns.at(f as usize);
            let owner = if y.imp == 0 {
                y.module
            } else {
                TYOWN | g.owner(y.self_ty)
            };
            g.names.set(owner, y.name, 1, 0);
            c.names.insert(y.name);
            c.gone.push(f);
        }
        coming.extend(x.added.into_iter().map(|a| (a, new, other)));
    }
    if g.names.get_mut().reserve(coming.len()).1 != 0 {
        shared::publish_names(g.win.no, g.names.memory());
    }
    let mut fx = Fx::new(g);
    let moved = |m: u32| {
        if shared::crate_of_row(m) == s.win.no {
            m - s.win.rows.0 + g.win.rows.0
        } else {
            m
        }
    };
    for ((n, instead), new, other) in coming {
        let x = s.fns[n as usize];
        let at = |q: u32| {
            if q & !GC == 0 {
                q
            } else {
                ((q & !GC) - other.base + new.base) | q & GC
            }
        };
        let f = g.fns.push(Func {
            module: moved(x.module),
            self_ty: NONE,
            sig: at(x.sig),
            body: at(x.body),
            gt: at(x.gt),
            igt: 0,
            imp: if x.imp == 0 {
                0
            } else {
                x.imp - s.base.impls + g.base.impls
            },
            params: 0,
            nparams: 0,
            ret: 0,
            has_self: false,
            sized: false,
            vari: false,
            anon: false,
            forever: false,
            still: false,
            b0: 0,
            nb: 0,
            nig: 0,
            nib: 0,
            np: 0,
            vis: 0,
            ..x
        });
        left.later.lock().unwrap().push(f);
        c.names.insert(x.name);
        if x.imp == 0 {
            let vis = s.names.get(x.module, x.name).vvis;
            g.names.at(moved(x.module), x.name).define(1, mkdef(d::FN, f), moved(vis));
        } else {
            let im = g.impls[(x.imp - 1 - s.base.impls) as usize];
            let items = g.assoc.push((x.name, mkdef(d::FN, f), moved(x.vis & !LEAK)));
            // As if it stood in an impl of its own.
            impls::inherent_impl(g, &mut fx, &Impl { items, n: 1, ..im }, &mut vec![]);
        }
        for f in decls::sig_batch(g, &mut fx, f as usize..f as usize + 1, true) {
            decls::sig_batch(g, &mut fx, f..f + 1, false);
        }
        if let Some(old) = instead {
            c.kept.insert(x.name);
            let (old, new) = (mkdef(d::FN, old), mkdef(d::FN, f));
            // Imports have found it already.
            for k in shared::with_names() {
                shared::means(k, old, new);
            }
        }
        c.new.push((f, instead));
    }
    for (n, _) in &c.new {
        let name = g.fns[*n as usize].name;
        if !c.gone.iter().any(|f| g.fns[*f as usize].name == name) {
            c.kept.remove(&name);
        }
    }
    c
}
/// The rows of these are no fns any more. Before that `edits::forget` needs them.
pub fn bury(g: &G, c: &Changed) {
    for f in &c.gone {
        let x = g.fns.at(*f as usize);
        (x.sig, x.body, x.name, x.gt, x.igt, x.imp) = (NONE, 0, 0, 0, 0, 0);
    }
}

/// Which bodies name something that has changed.
pub struct Scan<'a> {
    c: &'a Changed,
    /// Macros that lead to such a name, or that are programs: what these make in a body is not known.
    macros: HashSet<u32>,
}
/// What a crate has to do with the names.
pub enum Found {
    /// These bodies have to be read again.
    In(Vec<u32>),
    /// All of it has.
    All,
}
impl Scan<'_> {
    /// `l`: all crates that may have something to do with it.
    pub fn new<'a>(c: &'a Changed, l: &[&'static G]) -> Scan<'a> {
        let mut x = Scan { c, macros: HashSet::new() };
        // One may call the other, in any order.
        loop {
            let n = x.macros.len();
            l.iter().for_each(|g| x.definitions(g));
            // What programs have written in a body so far, they write again.
            if crate::pm::have_named(&c.names) || crate::pm::have_named(&x.macros) {
                for g in l {
                    let own = g.names.new_ones().filter_map(|e| crate::order::foreign(g, e));
                    let below = g.sees.list.iter().filter_map(|c| crate::project::left(*c));
                    x.macros.extend(own.chain(below.flat_map(|l| l.foreign.iter().copied())));
                }
            }
            if x.macros.len() == n {
                return x;
            }
        }
    }
    fn has(&self, t: u32) -> bool {
        match t & 63 {
            k::IDENT => self.c.names.contains(&(t >> 6)),
            k::MACID => self.macros.contains(&(t >> 6)),
            _ => false,
        }
    }
    /// The parts of the token space that have what crate `g` consists of now.
    fn parts(g: &G) -> Vec<(u32, u32)> {
        // Of a file that was changed, only the last version.
        let own = g.files.own();
        let last: HashMap<&str, &load::Cut> =
            own.iter().filter(|c| c.file.is_module()).map(|c| (c.file.path, *c)).collect();
        let is_now = |c: &load::Cut| last.get(c.file.path).is_none_or(|x| std::ptr::eq(x.file, c.file));
        let mut l: Vec<_> = own.into_iter().filter(|c| is_now(c)).map(|c| (c.base, c.base + c.n)).collect();
        // Of the expansions those that have made items. What is behind them was made while bodies were read.
        let items = g.mac.xitems.load(std::sync::atomic::Ordering::Relaxed);
        l.extend(g.expansions().into_iter().map(|x| (x.0, x.1.min(items))).filter(|x| x.0 < x.1));
        l
    }
    /// Is that the start of `macro_rules! name { .. }`? Then its end.
    fn rules(g: &G, q: u32) -> Option<u32> {
        (g.tok(q) == tok(k::MACID, s::MACRO_RULES) && matches!(g.tok(q + 2) & 63, k::LP | k::LB | k::LC))
            .then(|| q + 3 + (g.tok(q + 2) >> 6))
    }
    /// Adds the macros of `g` whose definition has one of the names.
    fn definitions(&mut self, g: &G) {
        for (a, b) in Self::parts(g) {
            let mut q = a;
            while q < b {
                if let Some(e) = Self::rules(g, q) {
                    if (q + 3..e).any(|p| self.has(g.tok(p))) {
                        self.macros.insert(g.tok(q + 1) >> 6);
                    }
                    q = e;
                } else {
                    q += 1;
                }
            }
        }
    }
    /// Has token `q`, outside of all bodies, nothing to do with it? `importing`: it is in a `use`. What a macro makes
    /// there is looked at by itself.
    fn outside(&self, g: &G, q: u32, importing: bool) -> bool {
        g.tok(q) & 63 == k::MACID
            || g.tok(q - 1) == kw(s::FN)
            || g.tok(q + 1) == k::COLON
            || importing && self.c.kept.contains(&(g.tok(q) >> 6))
    }
    /// Is token `q` one that is read with the body `x`, from `{` to `}`, of a fn? The items in that are not.
    fn within(&self, g: &G, &(from, to, f): &(u32, u32, u32), q: u32, importing: bool) -> bool {
        if !edits::is_open(g, f) {
            return false;
        }
        if !g.fns[f as usize].inner {
            return true;
        }
        if importing {
            return self.c.kept.contains(&(g.tok(q) >> 6));
        }
        // What may have a value or a type: `use` and `fn` have none, and an inner fn has a body of its own.
        let has_none = |p: u32| {
            let t = g.tok(p);
            t & 63 != k::KW
                || !matches!(
                    t >> 6,
                    s::STRUCT | s::ENUM | s::IMPL | s::MOD | s::STATIC | s::TRAIT | s::TYPE | s::EXTERN | s::CONST
                )
                || t >> 6 == s::CONST && g.tok(p - 1) & 63 == k::STAR
        };
        // A macro that makes items may put its arguments in them.
        let in_call = |p: u32| {
            let open = g.tok(p + 2);
            g.tok(p) & 63 == k::MACID
                && matches!(open & 63, k::LP | k::LB | k::LC)
                && p <= q
                && q <= p + 2 + (open >> 6)
                && g.mac.makes(g.tok(p) >> 6)
        };
        (from..to).all(|p| has_none(p) && !in_call(p))
    }
    /// What `g` has to do with it.
    pub fn look(&self, g: &'static G) -> Found {
        let mut bodies: Vec<(u32, u32, u32)> = fns_of(g)
            .filter(|f| g.fns[*f as usize].body != 0)
            .map(|f| {
                let b = g.newest(g.fns[f as usize].body);
                (b, b + (g.tok(b) >> 6), f)
            })
            .collect();
        bodies.sort_unstable();
        let mut found = HashSet::new();
        for (a, b) in Self::parts(g) {
            let (mut q, mut importing) = (a, false);
            while q < b {
                let t = g.tok(q);
                // Attributes and definitions of macros do nothing by themselves.
                if t == k::HASH && g.tok(q + 1) & 63 == k::LB {
                    // What a `cfg` leaves out, as the tests in it, is only text.
                    q = crate::lint::cut_out(g, q, b).unwrap_or(q + 2 + (g.tok(q + 1) >> 6));
                    continue;
                }
                if let Some(e) = Self::rules(g, q) {
                    q = e;
                    continue;
                }
                if t == kw(s::USE) {
                    importing = true;
                } else if t == k::SEMI {
                    importing = false;
                }
                if self.has(t) {
                    // Behind the last one that begins before it, few can be around it.
                    let i = bodies.partition_point(|x| x.0 <= q);
                    let l: Vec<_> = bodies[..i].iter().rev().take(64).filter(|x| q <= x.1).collect();
                    match l[..] {
                        [] if self.outside(g, q, importing) => {}
                        // The innermost one.
                        [x, ..] if self.within(g, x, q, importing) => {
                            found.insert(x.2);
                        }
                        _ => {
                            if std::env::var_os("PROJECT_LOG").is_some() {
                                let of = l.first().map(|x| &g.fns[x.2 as usize]);
                                eprintln!(
                                    "log all of `{}`: it has `{}` in line {}, {:?}, after {:?}",
                                    g.crates.last().map_or("", |c| &c.name),
                                    g.name(t >> 6),
                                    g.place(q).0,
                                    of.map(|x| (g.name(x.name), x.asyn, x.opaques != 0, x.konst, x.inner, x.derived())),
                                    (q.saturating_sub(4)..q + 3).map(|p| (g.tok(p) & 63, g.tok(p) >> 6)).collect::<Vec<_>>()
                                );
                            }
                            return Found::All;
                        }
                    }
                }
                q += 1;
            }
        }
        let mut l: Vec<u32> = found.into_iter().collect();
        l.sort_unstable();
        Found::In(l)
    }
}
