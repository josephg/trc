//! Items in bodies, and which calls of macros in bodies may make some: then what is around them must wait until these
//! macros are known.
use crate::{collect::*, glob::*, lex::*, mac::*, walk::INNER};
use std::sync::atomic::Ordering::*;

/// A statement that is an item; one that defines a macro; a call that may make items.
const ITEM: u8 = 0;
const DEFINES: u8 = 1;
const CALL: u8 = 2;
/// What a body says of names, for `Collect::unknown`.
#[derive(Default)]
struct BodyNames {
    /// Those that it defines or imports.
    local: Vec<u32>,
    /// Those in a `use` of which nobody knows yet what they are.
    ahead: Vec<u32>,
    /// Is there a glob of a module of this crate? And the modules of others that have one.
    globs: bool,
    libs: Vec<u32>,
}
/// What is still to be read of an expansion: where it ends, and its `uses_behind`, once a call of a macro has asked for
/// them. It is asked for each call, so it is kept.
#[derive(Default)]
pub struct Rest {
    end: u32,
    uses: Option<Vec<(u32, u32)>>,
}
/// The names in each `use` at `q..end`, sorted, and the last place of each.
fn uses_behind(g: &G, q: u32, end: u32) -> Vec<(u32, u32)> {
    let (mut on, mut l) = (false, vec![]);
    for q in q..end {
        let t = g.tok(q);
        if t == kw(s::USE) {
            on = true;
        } else if t == k::SEMI {
            on = false;
        }
        if on && t & 63 == k::IDENT {
            l.push((t >> 6, q));
        }
    }
    l.sort_unstable_by_key(|u| (u.0, !u.1));
    l.dedup_by_key(|u| u.0);
    l
}
impl<'g> Collect<'g> {
    /// Notes the body from `b` to the cursor, of fn `f` - 1 if not 0, if there may be items in it.
    #[inline]
    pub fn body(&mut self, b: u32, f: u32) {
        let t = unsafe {
            std::slice::from_raw_parts(
                self.g.toks.add(b as usize + 1) as *const u32,
                (self.p - b).saturating_sub(1) as usize,
            )
        };
        let (l, rest) = t.as_chunks::<16>();
        if self.x.is_some()
            || l.iter().any(|c| c.iter().fold(false, |a, t| a | crate::lex::itemlike(*t)))
            || rest.iter().any(|t| crate::lex::itemlike(*t))
        {
            self.body1(b, f);
        }
    }
    /// The same for blocks that are constants in types, in the tokens from `a` to the cursor: `[u8; { .. }]`, `A<{ ..
    /// }>`. (Discriminants are bodies.)
    #[inline]
    pub fn heads(&mut self, a: u32) {
        let t = unsafe { std::slice::from_raw_parts(self.g.toks.add(a as usize) as *const u32, (self.p - a) as usize) };
        const PRE: u64 = 1 << k::SEMI | 1 << k::EQ | 1 << k::LT | 1 << k::COMMA;
        if t.windows(2).any(|w| w[1] & 63 == k::LC && PRE >> (w[0] & 63) & 1 != 0) {
            self.heads1(a);
        }
    }
    #[cold]
    #[inline(never)]
    fn heads1(&mut self, a: u32) {
        let end = self.p;
        self.p = a + 1;
        while self.p < end {
            let q = self.p;
            // `where T: X, {` is no argument.
            if self.t() & 63 == k::LC
                && match self.g.tok(q - 1) & 63 {
                    k::SEMI | k::EQ | k::LT => true,
                    k::COMMA => {
                        matches!(self.g.tok(q + (self.t() >> 6) + 1) & 63, k::COMMA | k::GT | k::SHR | k::GE | k::SHREQ)
                    }
                    _ => false,
                }
            {
                self.skip_group();
                self.body(q, 0);
            } else {
                self.p += 1;
            }
        }
        self.p = end;
    }
    #[cold]
    #[inline(never)]
    fn body1(&mut self, b: u32, f: u32) {
        let (g, end) = (self.g, self.p);
        if (b + 1..end).any(|q| g.item_kw(q) || self.x.is_some() && named(g, q)) {
            self.bodies.push((b, end, f));
        }
    }
    /// Must the item at `start` become a hole for the macros called in bodies in it: because they make items, or since
    /// they are not known yet?
    #[cold]
    #[inline(never)]
    pub fn must_wait(&mut self, start: u32) -> bool {
        let g = self.g;
        if !g.item_at(start) || matches!(g.tok(start) & 63, k::MACID | k::PATH) {
            return false;
        }
        let mut q = start;
        if g.tok(q) == kw(s::PUB) {
            q += 1;
            if g.tok(q) & 63 == k::LP {
                q += (g.tok(q) >> 6) + 1;
            }
        }
        if g.tok(q) == kw(s::MOD) || g.tok(q) == kw(s::MACRO) {
            return false;
        }
        let end = g.skip_item(start);
        if self.x.is_none() {
            let i = self.force.partition_point(|q| *q < start);
            return self.force.get(i).is_some_and(|q| *q < end);
        }
        let noted = self.x.as_ref().unwrap().uses.len();
        let waits = self.unknown(q, end);
        self.x.as_mut().unwrap().uses.truncate(noted);
        waits
    }
    /// Is there a call at `q..end` of a macro that may make items and is not known yet? The modules that a `use` there
    /// names stay in `X::uses`.
    #[cold]
    #[inline(never)]
    pub fn unknown(&mut self, start: u32, end: u32) -> bool {
        let g = self.g;
        let last = g.mac.last.load(Relaxed);
        let mut b = self.body_names(start, end);
        let mut q = start;
        // What is in the arguments of a call may be cut out, by `cfg_select!` say, and what `in_bodies` only guesses to
        // come from a file may be defined by another macro of the body: in the end nothing waits for these.
        let mut args = 0;
        // Was there a call of a macro that defines others? They are found when the body is read.
        let mut makes = false;
        while q < end {
            if g.tok(q) == k::HASH {
                if let Some(e) = cut_out(g, q, end) {
                    q = e;
                    continue;
                }
            }
            if q >= args && hollow(g, q) {
                q += g.tok(q) >> 6;
                continue;
            }
            if g.tok(q) & 63 != k::MACID {
                q += 1;
                continue;
            }
            let sym = g.tok(q) >> 6;
            // Is it called by its mere name?
            let bare = g.tok(q - 1) != k::PATH;
            let open = call_group(g, q);
            let group = opens(g.tok(open));
            if sym == s::MACRO_RULES {
                b.local.push(g.tok(q + 2) >> 6);
            } else if hot(g, q) && !(bare && self.settled(sym, &b)) {
                let x = self.x.as_mut().unwrap();
                (x.module, x.scope, x.until) = (self.m, Some(self.sc.head), self.order);
                let m = x.find(call_start(g, q));
                let held = x.held(m);
                makes |= !m.0.is_null() && unsafe { &*m.0 }.rules();
                if bare && !last && self.brings(sym, end) {
                    return true;
                }
                makes = makes || bare && held && self.maker(start, q);
                if bare && b.ahead.contains(&sym)
                    || held
                        && !((b.globs || makes) && bare)
                        && !(last && (q < args || g.mac.guess.get(sym as usize) == Some(&true)))
                {
                    if !m.0.is_null() || !bare || !self.maker(start, q) {
                        return true;
                    }
                    makes = true;
                }
            }
            // It may define macros by the names that it is given.
            else if group && bare && b.local.contains(&sym) {
                for q in open..open + (g.tok(open) >> 6) {
                    if g.tok(q) & 63 == k::IDENT {
                        b.local.push(g.tok(q) >> 6);
                    }
                }
            }
            // There may be more of them in the arguments.
            q = open;
            if group {
                args = args.max(open + (g.tok(open) >> 6));
                if sym == s::MACRO_RULES {
                    q += g.tok(open) >> 6;
                }
            }
        }
        false
    }
    /// Does the body itself, or a glob of a library in it, say what macro `sym` is?
    fn settled(&self, sym: u32, b: &BodyNames) -> bool {
        b.local.contains(&sym) || b.libs.iter().any(|m| self.g.lookup_vis(*m, MACSYM | sym, 0, self.m).0 != 0)
    }
    /// What the imports and `macro`s in the body at `q..end` say of names.
    fn body_names(&mut self, mut q: u32, end: u32) -> BodyNames {
        let g = self.g;
        let mut b = BodyNames::default();
        while q < end {
            if g.tok(q) == k::HASH {
                if let Some(e) = cut_out(g, q, end) {
                    q = e;
                    continue;
                }
            }
            if hollow(g, q) {
                q += g.tok(q) >> 6;
                continue;
            }
            // Imports in the body, also those behind a call, are not resolved before the items there are known. As if
            // they were around it, for now.
            if g.tok(q) == kw(s::USE) {
                let x = self.x.as_mut().unwrap();
                let n = x.uses.len();
                x.note_use(self.m, q + 1, 0);
                // The modules stay: paths of the next ones may begin with them.
                let (mods, new): (Vec<_>, Vec<_>) =
                    x.uses.split_off(n).into_iter().partition(|u| u.1 != NONE && u.1 & IS_MOD != 0);
                x.uses.extend(mods);
                // What is in modules of other crates is known.
                let globs = new.iter().filter(|x| x.1 == NONE);
                let lib = |x: &&(u32, u32, Def)| x.2 != 0 && di(x.2) < *g.root as usize;
                b.libs.extend(globs.clone().filter(lib).map(|x| di(x.2) as u32));
                let any = globs.clone().any(|x| di(x.2) >= *g.root as usize) || g.mac.last.load(Relaxed);
                b.globs |= any;
                while q < end && g.tok(q) != k::SEMI {
                    if g.tok(q) & 63 == k::IDENT {
                        let s = g.tok(q) >> 6;
                        if any || new.iter().any(|x| x.1 == s) {
                            b.local.push(s);
                        } else {
                            b.ahead.push(s);
                        }
                    }
                    q += 1;
                }
                b.local.extend(new.iter().map(|x| x.1));
            }
            if g.tok(q) == kw(s::MACRO) && g.tok(q + 1) & 63 == k::IDENT {
                b.local.push(g.tok(q + 1) >> 6);
            }
            q += 1;
        }
        b
    }
    /// Is there a call at `q..end` of a macro that defines others, also one of which nobody would think that it makes
    /// items?
    #[cold]
    fn maker(&mut self, q: u32, end: u32) -> bool {
        let g = self.g;
        let x = self.x.as_mut().unwrap();
        tokens(g, q, end)
            .filter(|q| at_mac(g, *q) && called(g, *q) && g.tok(*q) != tok(k::MACID, s::MACRO_RULES))
            .any(|q| {
                let m = x.find(q).0;
                !m.is_null() && unsafe { &*m }.rules()
            })
    }
    /// Does the expansion that is read import `sym`, before the item that ends at `q` or behind it? That is not
    /// resolved yet, and must not leave the call to the library's macro.
    #[cold]
    #[inline(never)]
    fn brings(&mut self, sym: u32, q: u32) -> bool {
        if self
            .done
            .iter()
            .chain([&self.o])
            .any(|p| p.imports.iter().any(|i| i.name == sym))
        {
            return true;
        }
        if self.rest.uses.is_none() {
            self.rest.uses = Some(uses_behind(self.g, q, self.rest.end));
        }
        let l = self.rest.uses.as_ref().unwrap();
        l.binary_search_by_key(&sym, |u| u.0).is_ok_and(|i| l[i].1 >= q)
    }
    /// Reads with `f` what ends at `end`: an expansion, or the file that a `mod x;` in one asks for. Tables lie between
    /// the text of files and of expansions, so `end` must be the end of the same text.
    pub fn within<R>(&mut self, end: u32, f: impl FnOnce(&mut Self) -> R) -> R {
        let rest = std::mem::replace(&mut self.rest, Rest { end, uses: None });
        let r = f(self);
        self.rest = rest;
        r
    }
    /// Lists the items in the bodies of the item just read. A block with items is a module without a name, in which
    /// names are looked up before those in the module around it.
    #[cold]
    #[inline(never)]
    pub fn nested(&mut self) {
        let (m, after, n, k) = (self.m, self.p, self.ended.len(), self.done.len());
        for (b, end, f) in std::mem::take(&mut self.bodies) {
            self.stretch(b, end, Some((f, n, k)), false);
        }
        if self.ended.len() == n {
            self.m = m;
        }
        self.p = after;
    }
    /// The call of a macro at `p` in a body: the items in what it makes.
    fn made(&mut self, p: u32) {
        let x = self.x.as_mut().unwrap();
        (x.module, x.scope, x.until) = (self.m, Some(self.sc.head), self.order);
        // What reads the body says that there is none. In the first round no import is there yet, so that nobody knows.
        let f = x.find(p);
        if f.0.is_null() {
            self.unsure |= p >= crate::load::X0 || !self.g.mac.entered.load(Relaxed);
            return;
        }
        // The walk in order.rs has not come there yet.
        if x.held(f) || !self.g.mac.last.load(Relaxed) && x.hides(f, p) {
            self.unsure = true;
            return;
        }
        let file = unsafe { &*f.0 }.native == Native::Include;
        // Macros in the name of the file: those that are not known yet, by an import, are when the body is read, which
        // takes an expression.
        let own =
            |q: u32| self.g.tok(q) & 63 == k::MACID && !(s::STRINGIFY..=s::OPTION_ENV).contains(&(self.g.tok(q) >> 6));
        if file && (f.2..f.2 + (self.g.tok(f.2) >> 6)).any(|q| own(q) && x.find(q).0.is_null()) {
            return;
        }
        x.expr = file;
        let (s, e, after) = x.call(p);
        x.expr = false;
        x.depth += 1;
        let n = self.made.len();
        self.made.push((p, s, e));
        self.sc.log(s);
        // In a file there is nothing around it that is asked.
        let end = if self.rest.end == 0 { 0 } else { e };
        if !self.within(end, |c| c.stretch(s, e, None, true)) {
            self.made.truncate(n);
        }
        self.x.as_mut().unwrap().depth -= 1;
        self.sc.log(after);
    }
    /// The body, of fn `f` - 1 if not 0 (and how many chunks, and pieces of the next one, had ended before it), or the
    /// expansion in one, at `b..end`. Are there items in it?
    fn stretch(&mut self, b: u32, end: u32, f: Option<(u32, usize, usize)>, exp: bool) -> bool {
        let g = self.g;
        let mut l = self.item_statements(b, end, exp);
        // Macros that an expansion defines are seen by the calls behind it, which may make items.
        if !l.iter().any(|x| x.2 != DEFINES) {
            if exp {
                l.retain(|x| x.0 == NONE);
            }
            if !exp || l.is_empty() {
                return false;
            }
        }
        let n = self.made.len();
        let items = l.iter().any(|x| x.2 == ITEM) || !l.iter().any(|x| x.2 != DEFINES);
        // A `mod x;` in a body before may have ended the chunk that the fn is in, and an item that has to wait the
        // piece.
        if let Some((f @ 1.., n, k)) = f {
            let o = if let Some(c) = self.ended.get_mut(n) {
                &mut c.pieces[k]
            } else {
                self.done.get_mut(k).unwrap_or(&mut self.o)
            };
            o.fns[f as usize - 1].tr |= INNER;
        }
        // The blocks that this opens: where it ends, the module around it.
        let mut open: Vec<(u32, u32)> = vec![];
        let mut blocks: Vec<u32> = l.iter().map(|x| x.0).filter(|x| *x != NONE).collect();
        blocks.sort_unstable();
        blocks.dedup();
        let mut blocks = blocks.into_iter().peekable();
        let all = l;
        let mut l = all.iter().peekable();
        if exp {
            self.note_uses(NONE, &all);
        }
        loop {
            let at = l.peek().map_or(NONE, |x| x.1).min(blocks.peek().copied().unwrap_or(NONE));
            while open.last().is_some_and(|o| o.0 < at) {
                let o = open.pop().unwrap();
                self.m = if self.x.is_none() {
                    outer(g, &self.mods, self.m)
                } else {
                    o.1
                };
                self.leave_module(o.0 + 1);
            }
            if at == NONE {
                return items || self.made.len() > n;
            }
            if blocks.peek() == Some(&at) {
                blocks.next();
                let new = Module { block: true, parent: self.m, tok: at, ..Default::default() };
                let id = self.new_module(new);
                self.o
                    .names
                    .push(Name { m: AT, sym: BLOCK | at, ty: mkdef(d::MOD, id), val: 0, vis: AT, tok: at });
                open.push((at + (g.tok(at) >> 6), self.m));
                self.m = id;
                if self.x.is_some() {
                    self.note_uses(at, &all);
                }
                self.enter_module(false);
                continue;
            }
            if l.next().unwrap().2 == CALL {
                self.made(at);
                continue;
            }
            self.p = at;
            let mut m = NONE;
            if exp && *g.mac.decls && open.is_empty() {
                if let Some(w) = scribe_of(g, at) {
                    m = self.m;
                    self.m = self.veiled(w);
                }
            }
            self.whole(at);
            if m != NONE {
                self.m = m;
            }
        }
    }
    /// The statements at `b..end` that matter for items, each with the `{` around it and `ITEM`, `DEFINES` or `CALL`.
    /// `exp`: it is an expansion, which may begin with one. In the walk of a chunk calls are noted in `calls`.
    fn item_statements(&mut self, b: u32, end: u32, exp: bool) -> Vec<(u32, u32, u8)> {
        let g = self.g;
        let (mut l, mut open, mut q) = (vec![], vec![], b);
        // Behind the `#![..]` of a block.
        let mut inner = NONE;
        while q < end {
            while open.last().is_some_and(|o| o + (g.tok(*o) >> 6) <= q) {
                open.pop();
            }
            let t = g.tok(q);
            let block = open.last().copied().unwrap_or(NONE);
            let starts = if q == b {
                exp
            } else {
                matches!(g.tok(q - 1) & 63, k::LC | k::RC | k::SEMI) || q == inner
            };
            if starts && (exp || block != NONE) {
                let mut a = q;
                while g.tok(a) == k::HASH && g.tok(a + 1) & 63 == k::LB {
                    a += (g.tok(a + 1) >> 6) + 2;
                }
                if g.item_at(a) && !(q == b && fn_type(g, a)) {
                    l.push((block, q, ITEM));
                    q = g.skip_item(a);
                    continue;
                }
                if g.tok(a) == tok(k::MACID, s::MACRO_RULES) {
                    l.push((block, q, DEFINES));
                }
            }
            if t == k::HASH {
                if let Some(e) = cut_out(g, q, end) {
                    q = e;
                    continue;
                }
            }
            if t & 63 == k::MACID && g.tok(q + 1) == k::BANG {
                if t >> 6 != s::MACRO_RULES && hot(g, q) {
                    if self.x.is_none() {
                        self.calls.push(q);
                    } else {
                        l.push((block, call_start(g, q), CALL));
                    }
                }
                q = call_group(g, q);
                if opens(g.tok(q)) {
                    q += g.tok(q) >> 6;
                }
                q += 1;
                continue;
            }
            if t & 63 == k::LC {
                open.push(q);
                while g.tok(q + 1) == k::HASH && g.tok(q + 2) == k::BANG && g.tok(q + 3) & 63 == k::LB {
                    q += (g.tok(q + 3) >> 6) + 3;
                    inner = q + 1;
                }
            }
            q += 1;
        }
        l
    }
    /// The module for items of a block that a `macro` has named itself, which wrote the context `w`: only what it wrote
    /// there sees them.
    #[cold]
    fn veiled(&mut self, w: u32) -> u32 {
        let key = BLOCK | w & !CTX;
        if let Some(n) = self.o.names.iter().rev().find(|n| n.m == AT && n.sym == key) {
            return di(n.ty) as u32;
        }
        let id = self.g.modules.extend(&[Module {
            block: true,
            veiled: true,
            parent: self.m,
            tok: w & !CTX,
            ..Default::default()
        }]);
        self.o
            .names
            .push(Name { m: AT, sym: key, ty: mkdef(d::MOD, id), val: 0, vis: AT, tok: w & !CTX });
        id
    }
    /// Macros that a `use` in the block at `b` names, or that are defined there, may make items there.
    fn note_uses(&mut self, b: u32, l: &[(u32, u32, u8)]) {
        // A path may begin with what a `use` further down names.
        let g = self.g;
        let is_use = |x: &&(u32, u32, u8)| x.0 == b && x.2 == ITEM && g.tok(x.1) == kw(s::USE);
        if l.iter().filter(is_use).count() > 1 {
            let (x, m) = (self.x.as_mut().unwrap(), self.m);
            let n = x.uses.len();
            for u in l.iter().filter(is_use) {
                x.note_use(m, u.1 + 1, 0);
            }
            let mods: Vec<_> = x.uses.drain(n..).filter(|u| u.1 != NONE && u.1 & IS_MOD != 0).collect();
            x.uses.extend(mods);
        }
        for x in l.iter().filter(|x| x.0 == b && x.2 == ITEM) {
            let mut q = x.1;
            while self.g.tok(q) == k::HASH {
                q += (self.g.tok(q + 1) >> 6) + 2;
            }
            if self.g.tok(q) == kw(s::USE) {
                self.x.as_mut().unwrap().note_use(self.m, q + 1, 0);
            }
            // Those that a `macro` in it defines. It is defined once more with the other items.
            if self.g.tok(q) == kw(s::MACRO) {
                let (name, open, _) = decl(self.g, q);
                let m = define(self.g, name, open, HYGIENIC + self.m, self.x.as_ref().unwrap().depth);
                *self.g.mac.decls.get_mut() = true;
                let id = self.g.mac.add(Box::leak(Box::new(m)));
                self.x.as_mut().unwrap().uses.push((self.m, name, mkdef(d::MACRO, id)));
            }
        }
    }
}
/// Is `name!` at `q` a call? Among the arguments of a macro it may be a mere word, before a fragment for instance:
/// `fill!(slice! $t)`.
pub fn called(g: &G, q: u32) -> bool {
    matches!(g.tok(call_group(g, q)) & 63, k::LP | k::LB | k::LC)
}
/// May the call of the macro named at `q` make items, going by its name or its arguments?
fn hot(g: &G, q: u32) -> bool {
    // All at once: every call in every body is read here.
    let tells = |q: u32| {
        let t = g.tok(q);
        g.item_kw(q) || matches!(t & 63, k::MACID | k::IDENT) && g.mac.makes(t >> 6)
    };
    let o = call_group(g, q);
    called(g, q) && (named(g, q) || (o..o + (g.tok(o) >> 6)).any(tells))
}
/// Is the name of a macro that makes items an argument of the call at `q`? In `each_code!(kinds)` it is `each_code`
/// that calls `kinds`.
fn given_maker(g: &G, q: u32) -> bool {
    let open = call_group(g, q);
    (open..open + (g.tok(open) >> 6)).any(|q| g.tok(q) & 63 == k::IDENT && g.mac.makes(g.tok(q) >> 6))
}
fn named(g: &G, q: u32) -> bool {
    let t = g.tok(q);
    t & 63 == k::MACID && g.mac.makes(t >> 6)
}
/// The bracket after the name of a macro at `q`, and that of a new one for `macro_rules`.
pub fn call_group(g: &G, q: u32) -> u32 {
    q + 2 + (g.tok(q + 2) & 63 == k::IDENT) as u32
}
/// Where the call `m!(..)` of a macro at `q` ends.
pub fn past_call(g: &G, q: u32) -> u32 {
    let o = call_group(g, q);
    o + 1
        + if matches!(g.tok(o) & 63, k::LP | k::LB | k::LC) {
            g.tok(o) >> 6
        } else {
            0
        }
}
/// Is `unsafe extern "C" fn(..)` at `q`, a type?
fn fn_type(g: &G, mut q: u32) -> bool {
    while matches!(g.tok(q), x if x == kw(s::UNSAFE) || x == kw(s::EXTERN) || x & 63 == k::STR) {
        q += 1;
    }
    g.tok(q) == kw(s::FN) && g.tok(q + 1) & 63 == k::LP
}
/// Which macros of the file at `p..end`, that another one has asked for, make items?
#[cold]
pub fn late_macros(g: &G, p: u32, end: u32) {
    let mut l: Vec<u32> = (p..end)
        .filter(|q| g.tok(*q) == tok(k::MACID, s::MACRO_RULES) && g.tok(q + 2) & 63 == k::IDENT)
        .collect();
    loop {
        let n = l.len();
        l.retain(|q| {
            let (sym, o) = (g.tok(q + 2) >> 6, call_group(g, *q));
            if g.mac.makes(sym) {
                return false;
            }
            let yes = opens(g.tok(o)) && (o..o + (g.tok(o) >> 6)).any(|q| g.item_kw(q) || named(g, q));
            if yes {
                g.mac.more.lock().unwrap().push(sym);
                g.mac.grown.store(true, Relaxed);
            }
            !yes
        });
        if l.len() == n {
            break;
        }
    }
}
/// Is there a `$name` in the rules `a..b` that they do not declare?
#[cold]
fn lends(g: &G, a: u32, b: u32) -> bool {
    let dollar = |q: u32| g.tok(q) == crate::lex::odd::DOLLAR && g.tok(q + 1) & 63 == k::IDENT;
    let own: Vec<u32> = tokens(g, a, b)
        .filter(|q| dollar(*q) && g.tok(q + 2) == k::COLON)
        .map(|q| g.tok(q + 1))
        .collect();
    tokens(g, a, b).any(|q| {
        dollar(q) && g.tok(q + 2) != k::COLON && g.tok(q + 1) != tok(k::IDENT, s::CRATE) && !own.contains(&g.tok(q + 1))
    })
}
/// The tokens from `p` to `end`, without the unused room between the chunks of the lexer. That is several times as much
/// as there are tokens, and each page of it that is read has to be made.
fn tokens(g: &G, mut p: u32, end: u32) -> impl Iterator<Item = u32> + '_ {
    std::iter::from_fn(move || {
        if p < end && g.tok(p) & 63 == k::GAP {
            p += g.tok(p) >> 6;
        }
        (p < end).then(|| {
            p += 1;
            p - 1
        })
    })
}
/// `f` for each token within brackets in what `chunks` are of.
fn in_brackets(g: &G, chunks: &[Chunk], mut f: impl FnMut(u32)) {
    for (mut p, a) in chunks.iter().filter_map(|c| Some((c.from.0, c.args?))) {
        while p < a.0 {
            if opens(g.tok(p)) {
                tokens(g, p + 1, p + (g.tok(p) >> 6)).for_each(&mut f);
                p += g.tok(p) >> 6;
            }
            p += if g.tok(p) & 63 == k::GAP { g.tok(p) >> 6 } else { 1 };
        }
    }
}
/// Each `macro_rules` within brackets in what `chunks` are of. The lexer has noted them, as they are rare: to look for
/// them is a loop over all tokens, on one thread.
fn rules_at(g: &G, chunks: &[Chunk]) -> Vec<u32> {
    let is = |q: u32| g.tok(q) == tok(k::MACID, s::MACRO_RULES);
    let inside = |q: u32| chunks.iter().any(|c| c.args.is_some_and(|a| (c.from.0..a.0).contains(&q)));
    let mut l: Vec<u32> = g
        .syms
        .spots
        .lock()
        .unwrap()
        .iter()
        .filter_map(|p| u32::try_from(p.checked_sub(g.toks as usize)? / 4).ok())
        .filter(|q| inside(*q) && is(*q))
        .collect();
    l.sort_unstable();
    l.dedup();
    if cfg!(debug_assertions) {
        in_brackets(g, chunks, |q| {
            assert!(!is(q) || !inside(q) || l.binary_search(&q).is_ok(), "a `macro_rules` that was not noted");
        });
    }
    l
}
/// Which macros may make items, by name, as far as that is known or feared.
struct Makers {
    names: Vec<bool>,
    /// Is any of them set?
    any: bool,
    /// The macros defined in bodies: name, and from where to where their rules are.
    local: Vec<(u32, u32, u32)>,
}
impl Makers {
    fn add(&mut self, name: u32) {
        self.names[name as usize] = true;
        self.any = true;
    }
    /// Those of other crates, and the ones of the compiler.
    fn outside(g: &G) -> Self {
        let mut r = Makers { names: vec![false; g.syms.count()], any: false, local: vec![] };
        // A `macro_rules!` that its crate keeps to itself is not meant here; a `macro` may be, by its path.
        for m in (0..g.base.macs as usize).map(|i| &g.mac.defs[i]) {
            if m.items && (m.exported || g.core.0 == 0 || m.path) {
                r.add(m.name);
            }
        }
        for x in g.mac.renamed.iter() {
            r.add(x.0);
        }
        // The expression in such a file may be a block with items.
        if g.syms.includes.load(Relaxed) {
            r.add(s::INCLUDE);
        }
        r
    }
    /// Finds the macros defined in bodies. They are not known by more than their tokens.
    fn find_local(&mut self, g: &G, chunks: &[Chunk]) {
        if g.syms.rules.load(Relaxed) {
            for q in rules_at(g, chunks) {
                let o = call_group(g, q);
                if g.tok(q + 2) & 63 == k::IDENT && opens(g.tok(o)) {
                    self.local.push((g.tok(q + 2) >> 6, o, o + (g.tok(o) >> 6)));
                }
            }
        }
        if g.mac.feats.load(Relaxed) & DECL != 0 {
            in_brackets(g, chunks, |q| {
                if g.tok(q) == kw(s::MACRO) && g.tok(q + 1) & 63 == k::IDENT {
                    self.local.push((g.tok(q + 1) >> 6, q + 2, g.skip_item(q)));
                }
            });
        }
    }
    /// Macros of files or of foreign macros are not known yet. Any that is called and not known may be one of them.
    fn guess(&mut self, g: &G, chunks: &[Chunk]) {
        let mut known = vec![false; self.names.len()];
        let mut guess = vec![false; self.names.len()];
        let others = (0..g.base.macs as usize).map(|i| g.mac.defs[i].name);
        let local = self.local.iter().map(|l| l.0);
        for n in others
            .chain(local)
            .chain(macros(chunks).map(|m| m.name))
            .chain([s::MACRO_RULES])
        {
            known[n as usize] = true;
        }
        let mut may_be = |me: &mut Self, name: u32| {
            if !known[name as usize] {
                guess[name as usize] |= !me.names[name as usize];
                me.add(name);
            }
        };
        let callers = self.callers_of_given(g, chunks);
        for q in chunks.iter().filter_map(|c| Some(tokens(g, c.from.0, c.args?.0))).flatten() {
            let t = g.tok(q);
            if t & 63 != k::MACID {
                continue;
            }
            may_be(self, t >> 6);
            let o = call_group(g, q);
            if callers.contains(&(t >> 6)) && opens(g.tok(o)) {
                for q in tokens(g, o + 1, o + (g.tok(o) >> 6)).filter(|q| g.tok(*q) & 63 == k::IDENT) {
                    may_be(self, g.tok(q) >> 6);
                }
            }
        }
        *g.mac.guess.get_mut() = guess;
    }
    /// The macros of this crate with `$name!(..)` in their rules: any name that a call of one has may be that of a
    /// macro that makes items.
    fn callers_of_given(&self, g: &G, chunks: &[Chunk]) -> Vec<u32> {
        let calls_named = |a: u32, b: u32| {
            tokens(g, a, b).any(|q| g.tok(q) == crate::lex::odd::DOLLAR && g.tok(q + 1) & 63 == k::MACID)
        };
        let local = self.local.iter().filter(|l| calls_named(l.1, l.2)).map(|l| l.0);
        local.chain(macros(chunks).filter(|m| m.calls_named).map(|m| m.name)).collect()
    }
    /// Adds the macros of this crate that make items, or call one that does, until there are no more.
    fn spread(&mut self, g: &G, chunks: &[Chunk]) {
        let mut renamed = vec![];
        loop {
            let mut more = false;
            for m in macros(chunks) {
                if !self.names[m.name as usize] && m.makes_items(&self.names) {
                    self.names[m.name as usize] = true;
                    more = true;
                }
            }
            for l in &self.local {
                let makes = |q| g.item_kw(q) || g.tok(q) & 63 == k::MACID && self.names[(g.tok(q) >> 6) as usize];
                if !self.names[l.0 as usize] && (tokens(g, l.1, l.2).any(makes) || self.any && lends(g, l.1, l.2)) {
                    self.names[l.0 as usize] = true;
                    more = true;
                }
            }
            // `use a as b;`
            if self.any || more {
                for i in imports(chunks).filter(|i| i.name != i.sym) {
                    if self.names[i.sym as usize] && !std::mem::replace(&mut self.names[i.name as usize], true) {
                        more = true;
                        if i.vis == AT {
                            renamed.push((i.name, *g.root));
                        }
                    }
                }
            }
            if !more {
                break;
            }
            self.any = true;
        }
        if !renamed.is_empty() {
            g.mac.renamed.get_mut().append(&mut renamed);
        }
    }
    /// `macro_rules! $name` in the rules of a macro: what its calls name may be a macro that makes items.
    fn given(&mut self, g: &G, chunks: &[Chunk]) {
        let namer = |o: u32| {
            tokens(g, o, o + (g.tok(o) >> 6))
                .any(|q| g.tok(q) == tok(k::MACID, s::MACRO_RULES) && g.tok(q + 2) == crate::lex::odd::DOLLAR)
        };
        let local = self.local.iter().filter(|l| namer(l.1)).map(|l| l.0);
        let marked = marked(chunks).filter(|m| m.rules() && namer(m.open)).map(|m| m.name);
        let made: Vec<u32> = local.chain(marked).collect();
        if made.is_empty() {
            return;
        }
        for q in chunks.iter().filter_map(|c| Some(tokens(g, c.from.0, c.args?.0))).flatten() {
            let t = g.tok(q);
            if t & 63 != k::MACID || !made.contains(&(t >> 6)) || !self.names[(t >> 6) as usize] {
                continue;
            }
            let o = call_group(g, q);
            if !opens(g.tok(o)) {
                continue;
            }
            for q in o..o + (g.tok(o) >> 6) {
                if g.tok(q) & 63 == k::IDENT {
                    self.names[(g.tok(q) >> 6) as usize] = true;
                }
            }
        }
    }
}
/// The `macro_rules!` between the items of `chunks`.
fn marked(chunks: &[Chunk]) -> impl Iterator<Item = &'static Macro> + '_ {
    let marks = chunks.iter().flat_map(|c| &c.marks);
    marks.filter_map(|m| if let Mark::Macro(m, _) = m { Some(*m) } else { None })
}
/// These and the `macro`s.
fn macros(chunks: &[Chunk]) -> impl Iterator<Item = &'static Macro> + '_ {
    marked(chunks).chain(chunks.iter().flat_map(|c| &c.pieces).flat_map(|p| p.macros.iter().map(|m| m.0)))
}
fn imports(chunks: &[Chunk]) -> impl Iterator<Item = &Import> {
    chunks.iter().flat_map(|c| &c.pieces).flat_map(|p| &p.imports)
}
/// The items and calls that are holes, from .. to, in the order of the source.
fn waiting(g: &G, chunks: &[Chunk]) -> Vec<(u32, u32)> {
    let mut l: Vec<(u32, u32)> = vec![];
    for h in chunks.iter().flat_map(|c| &c.pieces).filter_map(|p| p.hole.as_ref()) {
        let mut q = h.p;
        while g.tok(q) == k::HASH {
            q += (g.tok(q + 1) >> 6) + 2;
        }
        let end = if at_mac(g, q) {
            while g.tok(q) & 63 != k::MACID {
                q += 1;
            }
            let o = call_group(g, q);
            o + (g.tok(o) >> 6)
        } else {
            g.skip_item(q)
        };
        l.push((h.p, end));
    }
    l.sort_unstable();
    l
}
/// The calls in `p..end` of macros that may make items, by their name or one they are given.
fn calls_in(g: &G, p: u32, end: u32) -> Vec<u32> {
    let (mut l, mut q) = (vec![], p);
    // Few blocks have a call at all.
    const N: u32 = 32;
    while q < end {
        let e = (q + N).min(end);
        if g.toks_at(q, e)
            .iter()
            .fold(false, |r, t| r | (t & 63 == k::MACID) | (t & 63 == k::GAP))
        {
            l.extend(
                tokens(g, q, e)
                    .filter(|q| g.tok(*q) & 63 == k::MACID && called(g, *q) && (named(g, *q) || given_maker(g, *q))),
            );
            if let Some(p) = (q..e).find(|p| g.tok(*p) & 63 == k::GAP) {
                q = p + (g.tok(p) >> 6);
                continue;
            }
        }
        q = e;
    }
    l
}
/// Calls in bodies of macros that make items: what is around them must wait until macros are known. That is rare, so
/// the walk of a chunk does not look at calls; here the chunks with some are walked once more.
pub fn in_bodies(g: &G, chunks: &mut [Chunk]) {
    let mut makers = Makers::outside(g);
    makers.find_local(g, chunks);
    // Calls between items, and impls that are holes, wait anyway.
    let holes = waiting(g, chunks);
    // The arguments of one may have `mod a;`.
    let file = |h: &(u32, u32)| {
        tokens(g, h.0, h.1).any(|q| g.tok(q) == kw(s::MOD) && g.tok(q + 1) & 63 == k::IDENT && g.tok(q + 2) == k::SEMI)
    };
    if *g.mac.procs && !holes.is_empty() || holes.iter().any(file) {
        makers.guess(g, chunks);
    }
    makers.spread(g, chunks);
    let any = makers.any;
    if any {
        *g.mac.covers.get_mut() = imports(chunks)
            .map(|i| i.name)
            .filter(|n| makers.names.get(*n as usize) == Some(&true))
            .collect();
        makers.given(g, chunks);
    }
    if !any && chunks.iter().all(|c| c.calls.is_empty()) {
        return;
    }
    *g.mac.items.get_mut() = makers.names;
    for i in 0..chunks.len() {
        let Some((end, start)) = chunks[i].args else { continue };
        let p = chunks[i].from.0;
        let same = chunks.iter().filter(|c| c.from.0 == p);
        let mut l: Vec<u32> = same.flat_map(|c| c.calls.iter().copied()).collect();
        if any {
            l.extend(calls_in(g, p, end));
        }
        l.retain(|q| {
            let i = holes.partition_point(|h| h.0 <= *q);
            i == 0 || holes[i - 1].1 <= *q
        });
        if l.is_empty() {
            continue;
        }
        l.sort_unstable();
        chunks[i].args = None;
        let mut new = walk1(g, p, end, start, l);
        for c in chunks.iter_mut().filter(|c| c.from.0 == p) {
            let n = std::mem::take(&mut new[c.from.1 as usize]);
            // There may be more modules now, so what counts them is new too.
            (c.mods, c.end, c.paths, c.marks, c.pieces) = (n.mods, n.end, n.paths, n.marks, n.pieces);
            if c.unnamed {
                c.unname();
            }
        }
    }
}
/// What `G::scribe` says of the name of the item at `q`, if it defines one that is no macro. A `use` counts if all of
/// it is of one context.
#[cold]
fn scribe_of(g: &G, mut q: u32) -> Option<u32> {
    while g.tok(q) == k::HASH {
        q += (g.tok(q + 1) >> 6) + 2;
    }
    if g.tok(q) == kw(s::PUB) {
        q += 1;
        if g.tok(q) & 63 == k::LP {
            q += (g.tok(q) >> 6) + 1;
        }
    }
    loop {
        let t = g.tok(q);
        if t & 63 == k::IDENT && t != tok(k::IDENT, s::AUTO) && t != UNI {
            return g.scribe(q);
        }
        if t == kw(s::USE) {
            let w = g.scribe(q)?;
            while g.tok(q) != k::SEMI {
                q += 1;
                if g.scribe(q) != Some(w) || g.tok(q) == kw(s::UNDERSCORE) {
                    return None;
                }
            }
            return Some(w);
        }
        if t == kw(s::UNDERSCORE)
            || t != UNI
                && t != tok(k::IDENT, s::AUTO)
                && t & 63 != k::STR
                && (t & 63 != k::KW || matches!(t >> 6, s::IMPL | s::MACRO | s::CRATE))
        {
            return None;
        }
        q += 1;
    }
}
