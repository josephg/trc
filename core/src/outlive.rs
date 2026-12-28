//! Bounds on lifetimes that an impl has and what it implements has not: `where 'a: 'b` of a method whose trait does not
//! say so, and `T: 'static` of an impl of `Drop` for a type that takes others. Read from the text, as types have no
//! lifetimes here. What is not plain there is accepted.
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};

const STRICTER: &str = "impl has stricter requirements than trait";

/// `a: b` for names of lifetimes and type parameters, as tokens.
#[derive(Default)]
struct Known {
    l: Vec<(u32, u32)>,
    /// Something is there that is not understood.
    odd: bool,
}

impl Known {
    /// Does it follow that `a` lives as long as `b`?
    fn holds(&self, a: u32, b: u32) -> bool {
        let (mut todo, mut seen) = (vec![a], vec![]);
        while let Some(x) = todo.pop() {
            if x == b || x == STATIC {
                return true;
            }
            if seen.contains(&x) {
                continue;
            }
            seen.push(x);
            todo.extend(self.l.iter().filter(|p| p.0 == x).map(|p| p.1));
        }
        false
    }
    /// The names in `a..b`.
    fn named(g: &G, names: &[u32], a: u32, b: u32) -> Vec<u32> {
        let mut l: Vec<u32> = (a..b).map(|q| g.tok(q)).filter(|t| names.contains(t) || *t == STATIC).collect();
        l.sort_unstable();
        l.dedup();
        l
    }
    /// What the type at `a..b` needs to be well-formed: what a reference is to lives as long as it, and the arguments
    /// of a path may need anything of each other.
    fn formed(&mut self, g: &G, names: &[u32], a: u32, b: u32) {
        let mut q = a;
        while q < b {
            let (t, next) = (g.tok(q), after(g, q));
            if matches!(t, k::AND | k::ANDAND) && is_life(g.tok(next)) {
                for x in Self::named(g, names, next + 1, b) {
                    self.l.push((x, g.tok(next)));
                }
            } else if matches!(t.kind(), k::LP | k::LB | k::LC) {
                for (a, b) in parts(g, q + 1, next - 1) {
                    self.formed(g, names, a, b);
                }
            } else if t == k::LT {
                for (a, b) in entries(g, q) {
                    self.formed(g, names, a, b);
                }
                let l = Self::named(g, names, q + 1, next);
                for x in &l {
                    for y in &l {
                        if x != y {
                            self.l.push((*x, *y));
                        }
                    }
                }
            }
            q = next;
        }
    }
}
const STATIC: u32 = s::STATIC << 6 | k::LIFE;

fn is_life(t: u32) -> bool {
    t.kind() == k::LIFE
}
/// Behind the group, list or token at `q`.
fn after(g: &G, q: u32) -> u32 {
    match g.tok(q).kind() {
        k::LP | k::LB | k::LC => q + g.tok(q).payload() + 1,
        k::LT => g.skip_angles(q),
        _ => q + 1,
    }
}
/// Where the text of a head from `q` on has a body or ends.
fn head_end(g: &G, mut q: u32) -> u32 {
    while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) {
        q = after(g, q);
    }
    q
}
/// The parts of `a..b` that commas separate.
fn parts(g: &G, a: u32, b: u32) -> Vec<(u32, u32)> {
    let (mut l, mut from, mut q) = (vec![], a, a);
    while q < b {
        let e = after(g, q);
        if g.tok(q) == k::COMMA {
            l.push((from, q));
            from = e;
        }
        q = e;
    }
    if from < b {
        l.push((from, b));
    }
    l
}
/// The entries of the list of parameters or arguments at `q`: without one, none.
fn entries(g: &G, q: u32) -> Vec<(u32, u32)> {
    if g.tok(q) == k::LT {
        parts(g, q + 1, g.skip_angles(q) - 1)
    } else {
        vec![]
    }
}
/// The names that the list at `q` declares: lifetimes, and types.
fn declared(g: &G, q: u32) -> (Vec<u32>, Vec<u32>) {
    let l = entries(g, q);
    (
        l.iter().map(|x| g.tok(x.0)).filter(|t| is_life(*t)).collect(),
        l.iter().map(|x| g.tok(x.0)).filter(|t| t.kind() == k::IDENT).collect(),
    )
}
/// The bounds that are lifetimes, in the list at `list` and the `where` behind it up to `end`: the name before the `:`
/// and where the lifetime is.
fn asks(g: &G, list: u32, end: u32, odd: &mut bool) -> Vec<(u32, u32)> {
    let mut l = entries(g, list);
    let mut q = if g.tok(list) == k::LT {
        g.skip_angles(list)
    } else {
        list
    };
    while q < end && g.tok(q) != kw(s::WHERE) {
        q = after(g, q);
    }
    if q < end {
        l.extend(parts(g, q + 1, end));
    }
    let mut found = vec![];
    for (a, b) in l {
        let who = g.tok(a);
        let simple = (matches!(who.kind(), k::LIFE | k::IDENT) || who == kw(s::SELFTY)) && g.tok(a + 1) == k::COLON;
        let mut q = a;
        while q < b {
            if is_life(g.tok(q)) && matches!(g.tok(q - 1), k::COLON | k::PLUS) {
                if simple {
                    found.push((who, q));
                } else {
                    *odd = true;
                }
            }
            q = after(g, q);
        }
    }
    found
}
/// Does a trait above one of `l` say something of lifetimes, as `Any: 'static`?
fn lasting(g: &G, l: &[Bound]) -> bool {
    let mut todo: Vec<TraitId> = l.iter().filter_map(|b| b.tr.as_trait()).collect();
    let mut seen = vec![];
    while let Some(tr) = todo.pop() {
        if seen.contains(&tr) {
            continue;
        }
        seen.push(tr);
        let t = &g.traits[tr];
        if (t.tok..head_end(g, t.tok)).any(|q| is_life(g.tok(q)) && matches!(g.tok(q - 1), k::COLON | k::PLUS)) {
            return true;
        }
        todo.extend(
            g.bounds
                .slice(t.b0 as usize, t.ns as usize)
                .iter()
                .filter_map(|b| b.tr.as_trait()),
        );
    }
    false
}
/// The list of arguments of the path that ends before `end`, or `end`.
fn last_list(g: &G, mut q: u32, end: u32) -> u32 {
    let mut l = end;
    while q < end {
        if g.tok(q) == k::LT {
            l = q;
        }
        q = after(g, q);
    }
    if l != end && g.skip_angles(l) == end {
        l
    } else {
        end
    }
}
/// From the names of a trait or type to what an impl has in their places.
struct Places {
    l: Vec<(u32, Vec<u32>)>,
}
impl Places {
    /// `names`: those of the parameters at `list`; the arguments are at `args`. `None` if lifetimes are left out.
    fn new(g: &G, list: u32, args: u32) -> Option<Self> {
        let ((lives, types), l) = (declared(g, list), entries(g, args));
        let given: Vec<u32> = l.iter().map(|x| g.tok(x.0)).filter(|t| is_life(*t)).collect();
        if given.len() != lives.len() || given.contains(&(s::UNDERSCORE << 6 | k::LIFE)) {
            return None;
        }
        let mut r: Vec<(u32, Vec<u32>)> = lives.into_iter().zip(given.iter().map(|t| vec![*t])).collect();
        for (n, (a, b)) in types.into_iter().zip(&l[given.len()..]) {
            r.push((n, Self::parts(g, *a, *b)));
        }
        Some(Places { l: r })
    }
    /// The names that a type at `a..b` is made of: if it outlives something, so do these. That says nothing of `T` in
    /// `T::Item`.
    fn parts(g: &G, a: u32, b: u32) -> Vec<u32> {
        (a..b)
            .filter(|q| {
                matches!(g.tok(*q).kind(), k::IDENT | k::LIFE) && g.tok(q + 1) != k::PATH && g.tok(q - 1) != k::PATH
            })
            .map(|q| g.tok(q))
            .collect()
    }
    /// What stands for `t`, if it is known.
    fn of(&self, t: u32) -> Option<Vec<u32>> {
        if t == STATIC {
            return Some(vec![t]);
        }
        self.l.iter().find(|x| x.0 == t).map(|x| x.1.clone())
    }
    fn tell(&self, g: &G, l: &[(u32, u32)], to: &mut Known) {
        for (who, q) in l {
            let (Some(a), Some(b)) = (self.of(*who), self.of(g.tok(*q))) else {
                to.odd = true;
                continue;
            };
            for x in &a {
                for y in &b {
                    to.l.push((*x, *y));
                }
            }
        }
    }
}
/// The token of `impl` for the impl whose `for` is at `q`.
fn head(g: &G, mut q: u32) -> u32 {
    while q > 0 && g.tok(q) != kw(s::IMPL) {
        q -= 1;
    }
    q
}

/// A fn or an associated type: where the list of its own parameters begins, if it has one, and where its head ends.
#[derive(Clone, Copy)]
struct Item {
    at: u32,
    end: u32,
}
impl Item {
    fn func(g: &G, f: &Func) -> Option<Self> {
        // Behind the name.
        Some(Item { at: g.fn_word(f)? + 2, end: head_end(g, f.sig) })
    }
    fn assoc(g: &G, at: u32) -> Self {
        let mut end = at;
        while !matches!(g.tok(end).kind(), k::SEMI | k::EOF) {
            end = after(g, end);
        }
        Item { at, end }
    }
}
/// How many `&` leave out their lifetime in the types of fn `f`, or `None` if its head writes a lifetime or is not
/// plain. `method`: its `&self` does not count.
pub fn refs_that_leave_out(g: &G, f: &Func, method: bool) -> Option<u32> {
    let x = Item::func(g, f)?;
    if (x.at..x.end).any(|q| is_life(g.tok(q))) {
        return None;
    }
    let close = f.sig + g.tok(f.sig).payload();
    let from = if method {
        (f.sig..close).find(|q| g.tok(*q) == kw(s::SELF))?
    } else {
        f.sig
    };
    let end = (close..x.end).find(|q| g.tok(*q) == kw(s::WHERE)).unwrap_or(x.end);
    let mut n = 0;
    for q in from..end {
        match g.tok(q) {
            k::AND => n += 1,
            k::ANDAND => n += 2,
            // An attribute, or the length of an array, may have others.
            k::HASH | k::SEMI => return None,
            _ => {}
        }
    }
    Some(n)
}
/// Is the first parameter of fn `f` a `self` or `&self` without a type?
pub fn plain_self(g: &G, f: &Func) -> bool {
    f.has_self
        && (f.sig + 1..f.sig + 6)
            .find(|q| g.tok(*q) == kw(s::SELF))
            .is_some_and(|q| g.tok(q + 1) != k::COLON)
}
/// The bounds on lifetimes that the text of fn `f` has: the name that one is on, and where the lifetime is.
#[cold]
pub fn asks_of(g: &G, f: &Func) -> Vec<(u32, u32)> {
    Item::func(g, f).map_or(vec![], |x| asks(g, x.at, x.end, &mut false))
}
/// The associated type of impl `im` whose name is before `at`.
#[cold]
pub fn assoc(g: &G, im: &Impl, at: u32) {
    let mine = Item::assoc(g, at);
    if !mine.asks_some(g) {
        return;
    }
    let t = &g.traits[g.timpls[im.id].tr];
    let Some(x) = g
        .atys
        .slice(t.t0, t.nt as usize)
        .iter()
        .find(|x| crate::lex::tok(k::IDENT, x.name) == g.tok(at - 1))
    else {
        return;
    };
    let mut q = x.tok;
    while g.tok(q - 1) != g.tok(at - 1) {
        q -= 1;
    }
    stricter(g, im, mine, Item::assoc(g, q), vec![], g.bounds.slice(x.w0 as usize, x.nw as usize));
}
impl Item {
    fn asks_some(self, g: &G) -> bool {
        (self.at..self.end).any(|q| is_life(g.tok(q)) && matches!(g.tok(q - 1), k::COLON | k::PLUS))
    }
}
/// Fails if item `mine` of impl `im` has a bound on a lifetime that does not follow from what `theirs`, that of the
/// trait, says, nor from the types in its signature, at `types`. `bounds` are those of `theirs`.
fn stricter(g: &G, im: &Impl, mine: Item, theirs: Item, mut types: Vec<(u32, u32)>, bounds: &[Bound]) {
    let mut known = Known::default();
    let wants = asks(g, mine.at, mine.end, &mut known.odd);
    if wants.is_empty() || known.odd {
        return;
    }
    let x = &g.timpls[im.id];
    let t = &g.traits[x.tr];
    let list = |lt: u32, gt: u32| lt.max(gt & !GC);
    // The names of the trait, and those of the item there, which it has in the same order.
    let first = head(g, im.for_tok) + 1;
    let first = if g.tok(first) == k::LT {
        g.skip_angles(first)
    } else {
        first
    };
    let Some(mut names) = Places::new(g, list(t.lt, t.gt), last_list(g, first, im.for_tok)) else {
        return;
    };
    let (a, own) = (declared(g, theirs.at), declared(g, mine.at));
    if a.0.len() != own.0.len() || a.1.len() != own.1.len() {
        return;
    }
    for (a, b) in a.0.iter().zip(&own.0).chain(a.1.iter().zip(&own.1)) {
        names.l.push((*a, vec![*b]));
    }
    let (from, to) = (im.for_tok + 1, head_end(g, im.for_tok));
    let to = (from..to).find(|q| g.tok(*q) == kw(s::WHERE)).unwrap_or(to);
    names.l.push((kw(s::SELFTY), Places::parts(g, from, to)));
    let mut said = asks(g, theirs.at, theirs.end, &mut known.odd);
    if t.tok != 0 {
        said.extend(asks(
            g,
            match list(t.lt, t.gt) {
                0 => t.tok,
                q => q,
            },
            head_end(g, t.tok),
            &mut known.odd,
        ));
    }
    names.tell(g, &said, &mut known);
    let around = list(im.lt, im.gt);
    let mut all: Vec<u32> = [own.0, own.1].concat();
    if around != 0 {
        known.l.extend(
            asks(g, around, head_end(g, im.for_tok), &mut known.odd)
                .iter()
                .map(|x| (x.0, g.tok(x.1))),
        );
        let l = declared(g, around);
        all.extend(l.0);
        all.extend(l.1);
    }
    if known.odd
        || lasting(g, bounds)
        || lasting(g, g.bounds.slice(x.b0 as usize, x.nb as usize))
        || lasting(g, &[Bound { tr: x.tr.into(), args: t::UNIT }])
    {
        return;
    }
    // What the types in the signature and the head need of each other.
    types.push((from, to));
    types.extend(entries(g, last_list(g, first, im.for_tok)));
    if types.iter().any(|x| (x.0..x.1).any(|q| g.tok(q) == kw(s::SELFTY))) {
        return;
    }
    for (a, b) in types {
        known.formed(g, &all, a, b);
    }
    for (who, q) in wants {
        if all.contains(&who) && !known.holds(who, g.tok(q)) {
            crate::glob::fail(q, STRICTER);
        }
    }
}
/// The error of an impl of `Drop` for type `a` that asks for more than that, `asked`, which is at `place`.
#[cold]
pub fn drop_asks_more(g: &G, a: &Adt, place: u32, asked: &str) -> CompileError {
    let kind = crate::wording::adt_kind(a);
    let text = format!("`Drop` impl requires `{asked}` but the {kind} it is implemented for does not");
    let head = crate::fail::Labelled {
        tok: crate::attr::head_of(g, crate::attr::name_at(g, a) - 1),
        extent: crate::marks::Extent::Definition,
        label: String::new(),
    };
    CompileError::new(place, text)
        .with_code(367)
        .marking(crate::marks::Extent::Type)
        .remark(crate::fail::Remark {
            level: "note",
            text: "the implementor must specify the same requirement".into(),
            places: vec![head],
            ..crate::fail::Remark::default()
        })
}

/// An impl of `Drop` for type `a`.
#[cold]
pub fn dropped(g: &G, im: &Impl, a: &Adt) {
    let (around, list) = (im.lt.max(im.gt & !GC), a.lt.max(a.gt & !GC));
    if around == 0 || list == 0 {
        return;
    }
    let mut known = Known::default();
    let wants = asks(g, around, head_end(g, im.for_tok), &mut known.odd);
    if wants.is_empty() || known.odd || lasting(g, g.bounds.slice(a.b0 as usize, a.nb as usize)) {
        return;
    }
    let end = head_end(g, im.for_tok);
    let end = (im.for_tok..end).find(|q| g.tok(*q) == kw(s::WHERE)).unwrap_or(end);
    // From the names in the impl to those of the type.
    let args: Vec<u32> = entries(g, last_list(g, im.for_tok + 1, end))
        .iter()
        .map(|x| g.tok(x.0))
        .collect();
    let (lives, types) = declared(g, list);
    let names = [&lives[..], &types[..]].concat();
    if args.len() < names.len() || !names.iter().zip(&args).all(|(n, a)| n.kind() == a.kind()) {
        return;
    }
    let to = |t: u32| {
        if t == STATIC {
            Some(t)
        } else {
            args.iter().position(|a| *a == t).and_then(|i| names.get(i)).copied()
        }
    };
    // The fields, in `(..)` or `{..}`; in an enum all of a variant.
    let mut body = g.skip_angles(list);
    while !matches!(g.tok(body).kind(), k::LP | k::LC | k::SEMI | k::EOF) {
        body = after(g, body);
        if g.tok(body - 1).kind() == k::IDENT && g.tok(body).kind() == k::LP {
            body = after(g, body);
        }
    }
    let stop = body + g.tok(body).payload();
    let said = asks(
        g,
        list,
        if g.tok(body).kind() == k::LP {
            head_end(g, stop)
        } else {
            body
        },
        &mut known.odd,
    );
    if known.odd {
        return;
    }
    known.l.extend(said.iter().map(|x| (x.0, g.tok(x.1))));
    for (a, b) in parts(g, body + 1, stop) {
        known.formed(g, &names, a, b);
    }
    for (who, q) in wants {
        let (Some(from), Some(upto)) = (to(who), to(g.tok(q))) else {
            continue;
        };
        if !known.holds(from, upto) {
            let place = if g.tok(q) == STATIC || who.kind() != k::LIFE {
                q
            } else {
                im.ty_tok
            };
            drop_asks_more(g, a, place, &format!("{}: {}", g.tok_text(who), g.tok_text(g.tok(q)))).raise();
        }
    }
}
