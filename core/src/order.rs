//! Calls of macros that are programs of their own, one after the other as rustc makes them: a macro may count, or read
//! a file. Design: docs/design/proc-macros.md.
//!  rustc has one queue for all of a crate, items and bodies alike: it goes through the source, and what a call makes
//! comes right after it. A call whose macro is not known yet goes to the end; those are looked at again once imports
//! have been resolved anew. Here a walk over the tokens does the same and keeps the answers; everybody else, on any
//! thread and as often as they like, takes them from there (`pm::call`). Only macros that may lead to such a call are
//! expanded for it. No other program comes here.
use crate::{
    collect::*,
    glob::*,
    lex::*,
    mac::{at_mac, call_start, dollar, opens, Native, CORE, MACSYM, USED, X},
};

/// The module, and names of modules in it that are not entered yet.
#[derive(Clone, Default)]
struct Place {
    m: u32,
    new: Vec<u32>,
}
/// A call at `p` whose macro is not known yet, or attributes there of the item at `start`. `blocks`: those around it.
struct Todo {
    p: u32,
    start: u32,
    items: bool,
    place: Place,
    live: u32,
    depth: u32,
    blocks: Vec<(u32, u32)>,
}
pub struct Walk<'g> {
    g: &'g G,
    c: Option<Collect<'g>>,
    begun: bool,
    idle: bool,
    todo: Vec<Todo>,
    /// By symbol: does the name lead to such a macro? One in the rules of a macro, or an import, is enough.
    names: Vec<bool>,
    /// By symbol: does it occur in what is read here, or in the rules of a macro that such a name leads to? Only for
    /// these is `names` right: a program may stand on a hundred crates with thousands of macros. So `seen_in` comes
    /// before all that is read.
    seen: Vec<bool>,
    /// The macros that no name has led to yet, by number and name, how many are known, and how many cuts have been
    /// seen; name and rules of the others.
    left: Vec<(usize, u32)>,
    known: usize,
    cuts: usize,
    found: Vec<(usize, u32, u32)>,
    /// First and last position of the files of modules; see `Shared::log`, sorted.
    files: Vec<(u32, u32)>,
    log: Vec<(u32, u32)>,
    place: Place,
    live: u32,
    blocks: Vec<(u32, u32)>,
    /// What this round has made starts here: imports in it hold from the next one on. The names of those in blocks.
    fresh: u32,
    unsure: Vec<u32>,
}
/// The name that `e` gives to a macro that is a program of its own.
pub fn foreign(g: &G, e: &NameSlot) -> Option<u32> {
    let sym = e.sym();
    let is = sym & (EXT | SCOPE | MACSYM) == MACSYM
        && dk(e.ty) == d::MACRO
        && di(e.ty) < g.mac.defs.len()
        && g.mac.defs[di(e.ty)].native.foreign();
    is.then_some(sym & !MACSYM)
}
/// Was it not there?
fn set(l: &mut Vec<bool>, s: u32) -> bool {
    let s = s as usize;
    if s >= l.len() {
        l.resize(s + 1, false);
    }
    !std::mem::replace(&mut l[s], true)
}
impl<'g> Walk<'g> {
    /// `files`: modules and where their files start.
    pub fn new(g: &'g G, files: Vec<(u32, u32)>) -> Self {
        Walk {
            g,
            c: None,
            begun: false,
            idle: false,
            todo: vec![],
            names: vec![],
            seen: vec![],
            left: vec![],
            known: 0,
            cuts: 0,
            found: vec![],
            files,
            log: vec![],
            place: Place::default(),
            live: 0,
            blocks: vec![],
            fresh: 0,
            unsure: vec![],
        }
    }
    /// Calls what can be called now. Did it get on?
    pub fn step(&mut self) -> bool {
        let g = self.g;
        // Threads have read them.
        let mut named = std::mem::take(&mut *g.files.named.lock().unwrap());
        if self.idle && named.is_empty() {
            return false;
        }
        named.sort_by_key(|x| x.1.file.path);
        for (_, x) in &named {
            self.note(x.base, x.base + x.n);
        }
        self.leads();
        self.log = g.mac.log.to_vec();
        self.log.sort_by_key(|x| x.0);
        let mut c = self.c.take().unwrap_or_else(|| {
            let mut x = X::new(g);
            x.first = true;
            Collect::new(g, 0, 0, Some(Box::new(x)))
        });
        self.fresh = c.x.as_ref().unwrap().pos().max(crate::load::X0);
        let old = std::mem::take(&mut self.todo);
        let n = old.len();
        if !std::mem::replace(&mut self.begun, true) {
            // Often a macro crate is named and not used here.
            let mut own = g.files.cuts.iter().filter(|c| g.own(c.base) && c.base < crate::load::X0);
            self.idle = !own.any(|c| self.used(c));
            if !self.idle {
                self.file(&mut c, g.root.peek());
            }
        }
        let some = !named.is_empty();
        for (m, x) in named {
            if self.used(x) {
                self.idle = false;
                self.live = 0;
                self.files.push((m, x.base));
                self.file(&mut c, m);
            }
        }
        if self.idle {
            return false;
        }
        // rustc takes them from the end of its list.
        for mut t in old.into_iter().rev() {
            while let Some(s) = t.place.new.first() {
                let x = g.names.get(t.place.m, *s).ty;
                if dk(x) != d::MOD {
                    break;
                }
                t.place.m = di(x) as u32;
                t.place.new.remove(0);
            }
            (self.place, self.live, self.blocks) = (t.place, t.live, t.blocks);
            let x = c.x.as_mut().unwrap();
            x.depth = t.depth;
            x.uses.clear();
            self.unsure.clear();
            for (a, e) in self.blocks.clone() {
                self.uses(&mut c, a, e);
            }
            if t.start == 0 {
                self.call(&mut c, t.p, t.items);
            } else if self.attributes(&mut c, t.p, t.start, t.items).is_none() {
                let e = g.skip_item(t.start);
                if t.items {
                    self.items(&mut c, t.start, e);
                } else {
                    self.body(&mut c, t.start, e);
                }
            }
        }
        c.forget();
        self.c = Some(c);
        some || self.todo.len() != n
    }
    fn led(&self, t: u32) -> bool {
        matches!(t.kind(), k::IDENT | k::MACID) && self.names.get(t.payload() as usize) == Some(&true)
    }
    fn used(&self, c: &crate::load::Cut) -> bool {
        (c.base..c.base + c.n).any(|q| self.led(self.g.tok(q)) || self.g.tok(q) == tok(k::MACID, s::INCLUDE))
    }
    /// The library has no foreign ones and its macros name none, as they say `$crate`: it is not read. Its crates come
    /// first.
    fn lib(&self) -> &'g crate::Crate {
        let l = &self.g.crates;
        l.iter().find(|c| c.metadata != "std").unwrap_or(l.last().unwrap())
    }
    /// The other names that crates give to foreign ones.
    fn renamed(&self, mut f: impl FnMut(u32)) {
        let g = self.g;
        if g.win.no != 0 {
            // Each crate of a project has noted its own.
            g.sees
                .list
                .iter()
                .filter_map(|c| crate::project::left(*c))
                .flat_map(|l| &l.foreign)
                .for_each(|s| f(*s));
            return;
        }
        g.names
            .each_above(self.lib().root, |e| foreign(g, e).into_iter().for_each(&mut f));
    }
    /// Of macro `i`, if it has rules that are to be read: its name, and where they are.
    fn rules(&self, i: usize) -> Option<(usize, u32, u32)> {
        let (g, lib) = (self.g, self.lib());
        let (name, open, native) = if i < g.mac.defs.len() {
            let m = &g.mac.defs[i];
            (m.name, m.open, m.native)
        } else {
            let m = g.mac_of(i);
            (m.name, m.open, m.native)
        };
        if native != Native::No
            || open == 0
            || crate::mac::in_prelude(open)
            || match g.win.no {
                0 => open < if open >= crate::load::X0 { lib.xtok } else { lib.tok },
                _ => crate::shared::crate_of_piece(open) == 0,
            }
        {
            return None;
        }
        let mut end = open + g.tok(open).payload();
        // `macro m(..) { .. }`
        if g.tok(end + 1).kind() == k::LC {
            end += 1 + g.tok(end + 1).payload();
        }
        Some((name as usize, open, end))
    }
    /// Before a round: there may be new files, macros and imports.
    fn leads(&mut self) {
        let g = self.g;
        let known = self.known;
        for i in g.all(&g.mac.list).filter(|i| *i >= known) {
            self.left.push((
                i,
                if i < g.mac.defs.len() {
                    g.mac.defs[i].name
                } else {
                    g.mac_of(i).name
                },
            ));
        }
        for d in g.all(&g.mac.defs).filter(|i| *i >= known).map(|i| &g.mac.defs[i]) {
            if d.native.foreign() {
                set(&mut self.names, d.name);
            }
        }
        if !self.begun {
            let mut l = vec![];
            self.renamed(|n| l.push(n));
            for n in l {
                set(&mut self.names, n);
            }
        }
        self.known = g.mac.list.len();
        for c in &g.files.cuts[std::mem::replace(&mut self.cuts, g.files.cuts.len())..] {
            if g.own(c.base) {
                self.note(c.base, c.base + c.n);
            }
        }
        self.follow();
    }
    /// Notes the names at `a..e`. Was there a new one?
    fn note(&mut self, a: u32, e: u32) -> bool {
        let mut new = false;
        for q in a..e {
            let t = self.g.tok(q);
            if matches!(t.kind(), k::IDENT | k::MACID) {
                new |= set(&mut self.seen, t.payload());
            }
        }
        new
    }
    /// The same for what a macro has made.
    fn seen_in(&mut self, a: u32, e: u32) {
        if self.note(a, e) {
            self.follow();
        }
    }
    /// Where the names lead that have been seen.
    fn follow(&mut self) {
        let g = self.g;
        let has = |l: &[bool], s: u32| l.get(s as usize) == Some(&true);
        let imports: Vec<(u32, u32)> = (0..g.imports.len())
            .map(|i| (g.imports[i].name, g.imports[i].sym))
            .filter(|i| i.0 != i.1)
            .collect();
        loop {
            let mut more = false;
            for i in &imports {
                if has(&self.seen, i.0) && set(&mut self.seen, i.1) {
                    more = true;
                }
            }
            let (now, left): (Vec<_>, _) =
                std::mem::take(&mut self.left).into_iter().partition(|m| has(&self.seen, m.1));
            self.left = left;
            for m in now {
                if let Some(m) = self.rules(m.0) {
                    self.found.push(m);
                    more |= self.note(m.1, m.2);
                }
            }
            if !more {
                break;
            }
        }
        loop {
            let mut more = false;
            for i in &imports {
                if has(&self.names, i.1) && set(&mut self.names, i.0) {
                    more = true;
                }
            }
            for i in 0..self.found.len() {
                let (name, a, e) = self.found[i];
                // One that defines macros is to be called as well: they may be given names of foreign ones. And one
                // that includes a file: what that has is only known then.
                let opens_more = |q: u32| {
                    matches!(g.tok(q), t if t.kind() == k::MACID
                    && matches!(t.payload(), s::MACRO_RULES | s::INCLUDE))
                };
                if !has(&self.names, name as u32) && (self.any(a, e) || (a..e).any(opens_more)) {
                    set(&mut self.names, name as u32);
                    more = true;
                }
            }
            if !more {
                return;
            }
        }
    }
    fn any(&self, a: u32, e: u32) -> bool {
        (a..e).any(|q| self.led(self.g.tok(q)))
    }
    /// The items in the file of module `m`, if it has one of its own.
    fn file(&mut self, c: &mut Collect<'g>, m: u32) {
        let g = self.g;
        // Once each.
        let Some(i) = self.files.iter().position(|x| x.0 == m) else {
            return;
        };
        let p = self.files.swap_remove(i).1;
        let Some(&crate::load::Cut { file: f, base, n, .. }) = g.cut(p) else {
            return;
        };
        let e = g
            .files
            .cuts
            .iter()
            .filter(|c| std::ptr::eq(c.file, f))
            .map(|c| c.base + c.n)
            .max()
            .unwrap_or(base + n);
        let old = std::mem::replace(&mut self.place, Place { m, new: vec![] });
        let (p, r) = inner(g, p);
        if r & OFF == 0 {
            self.items(c, p, e);
        }
        self.place = old;
    }
    /// Items at `q..end`.
    fn items(&mut self, c: &mut Collect<'g>, mut q: u32, end: u32) {
        let g = self.g;
        while q < end {
            let mut flags = 0;
            if g.tok(q) == k::HASH {
                let (start, r) = item_attrs(g, q);
                if r & OFF != 0 {
                    q = g.skip_item(start);
                    continue;
                }
                if r & PROC != 0 {
                    if let Some(e) = self.attributes(c, q, start, true) {
                        q = e;
                        continue;
                    }
                }
                (q, flags) = (start, r);
            }
            if at_mac(g, q) {
                while g.tok(q).kind() != k::MACID {
                    q += 1;
                }
                q = if g.tok(q).payload() == s::MACRO_RULES {
                    self.define(c, q, q >= crate::load::X0)
                } else {
                    self.call(c, q, true)
                };
                if q < end && g.tok(q) == k::SEMI {
                    q += 1;
                }
                continue;
            }
            let a = self.vis(q);
            let after = g.skip_item(q);
            if g.tok(a) == kw(s::USE) {
                self.renames(a);
                q = after;
                continue;
            }
            if g.tok(a) == kw(s::MACRO) {
                q = after;
                continue;
            }
            if g.tok(a) == kw(s::MOD) && g.tok(a + 1).kind() == k::IDENT {
                let (name, open, live) = (g.tok(a + 1).payload(), a + 2, self.live);
                let known = if self.place.new.is_empty() {
                    Some(g.names.get(self.place.m, name).ty)
                        .filter(|x| dk(*x) == d::MOD)
                        .map(|x| di(x) as u32)
                } else {
                    None
                };
                if g.tok(open).kind() == k::LC {
                    let (p, r) = inner(g, open + 1);
                    flags |= r;
                    if r & OFF == 0 {
                        let old = self.place.clone();
                        match known {
                            Some(m) => self.place.m = m,
                            None => self.place.new.push(name),
                        }
                        self.items(c, p, open + g.tok(open).payload());
                        self.place = old;
                    }
                } else if let Some(m) = known {
                    self.file(c, m);
                }
                if flags & USED == 0 {
                    self.live = live;
                }
            } else {
                let l = self.here(c);
                self.body(c, q, after);
                self.back(c, l);
            }
            q = after;
        }
    }
    fn here(&self, c: &Collect<'g>) -> [usize; 4] {
        [self.live as usize, self.blocks.len(), self.unsure.len(), c.x.as_ref().unwrap().uses.len()]
    }
    fn back(&mut self, c: &mut Collect<'g>, l: [usize; 4]) {
        self.live = l[0] as u32;
        self.blocks.truncate(l[1]);
        self.unsure.truncate(l[2]);
        c.x.as_mut().unwrap().uses.truncate(l[3]);
    }
    /// Anything else at `q..end`: an item, or what is in one.
    fn body(&mut self, c: &mut Collect<'g>, mut q: u32, end: u32) {
        let g = self.g;
        // Where blocks end, and what to go back to. What is at the top holds for what is behind, too: this may be what
        // a macro in a block makes.
        let mut open: Vec<(u32, [usize; 4])> = vec![];
        self.blocks.push((q, end));
        self.uses(c, q, end);
        while q < end {
            while let Some(&(e, l)) = open.last() {
                if q < e {
                    break;
                }
                open.pop();
                self.back(c, l);
            }
            let t = g.tok(q);
            match t.kind() {
                k::HASH if g.tok(q + 1).kind() == k::LB => {
                    let mut start = q;
                    while g.tok(start) == k::HASH && g.tok(start + 1).kind() == k::LB {
                        start += g.tok(start + 1).payload() + 2;
                    }
                    // `pub` may also be before a field.
                    if g.item_at(self.vis(start)) {
                        let r = item_attrs(g, q).1;
                        if r & OFF != 0 {
                            q = g.skip_item(start);
                            continue;
                        }
                        if r & PROC != 0 {
                            if let Some(e) = self.attributes(c, q, start, false) {
                                q = e;
                                continue;
                            }
                        }
                    } else if let Some(e) = cut_out(g, q, end) {
                        q = e;
                        continue;
                    }
                    q = start;
                }
                k::LC if hollow(g, q) => q += t.payload() + 1,
                k::LC => {
                    let e = q + t.payload();
                    open.push((e, self.here(c)));
                    self.blocks.push((q + 1, e));
                    self.uses(c, q + 1, e);
                    q += 1;
                }
                // Its rules.
                k::KW if t == kw(s::MACRO) && g.tok(q + 1).kind() == k::IDENT => q = g.skip_item(q),
                k::MACID if g.tok(q + 1) == k::BANG => {
                    q = if t.payload() == s::MACRO_RULES {
                        self.define(c, q, true)
                    } else {
                        self.call(c, q, false)
                    }
                }
                _ => q += 1,
            }
        }
    }
    fn vis(&self, q: u32) -> u32 {
        let g = self.g;
        if g.tok(q) != kw(s::PUB) {
            q
        } else if g.tok(q + 1).kind() == k::LP {
            q + 2 + g.tok(q + 1).payload()
        } else {
            q + 1
        }
    }
    /// `use a as b`: what goes for `a` goes for `b`.
    fn renames(&mut self, mut q: u32) {
        let g = self.g;
        while !matches!(g.tok(q).kind(), k::SEMI | k::EOF) {
            if g.tok(q) == kw(s::AS) && self.led(g.tok(q - 1)) {
                set(&mut self.names, g.tok(q + 1).payload());
            }
            q += 1;
        }
    }
    /// The macros that the `use`s of the block at `q..end` name.
    fn uses(&mut self, c: &mut Collect<'g>, mut q: u32, end: u32) {
        let g = self.g;
        let from = q;
        while q < end {
            let t = g.tok(q);
            if t == kw(s::USE) && (q == from || matches!(g.tok(q - 1).kind(), k::LC | k::RC | k::RB | k::SEMI)) {
                self.renames(q);
                if q >= self.fresh {
                    let mut a = q;
                    while a < end && g.tok(a) != k::SEMI {
                        if g.tok(a).kind() == k::IDENT {
                            self.unsure.push(g.tok(a).payload());
                        }
                        a += 1;
                    }
                } else {
                    let x = c.x.as_mut().unwrap();
                    x.scope = Some(0);
                    x.note_use(self.place.m, q + 1, Def::NONE);
                }
            }
            q += if opens(t) { t.payload() } else { 0 } + 1;
        }
    }
    /// The `macro_rules!` at `q`: returns the position after it. Those between the items of the source are known
    /// (`new`: this is no such one).
    fn define(&mut self, c: &mut Collect<'g>, q: u32, new: bool) -> u32 {
        let g = self.g;
        let open = q + 3;
        if g.tok(q + 2).kind() != k::IDENT || !opens(g.tok(open)) {
            return q + 2;
        }
        let after = open + g.tok(open).payload() + 1;
        if !new {
            return after;
        }
        if self.any(open, after) {
            set(&mut self.names, g.tok(q + 2).payload());
        }
        let x = c.x.as_mut().unwrap();
        x.live = self.live;
        self.live = x.local(q, 0, 0).0;
        after
    }
    /// Says where names are looked up for what is at `p`.
    fn at(&self, c: &mut Collect<'g>, p: u32, sym: Option<u32>) -> bool {
        let r = self.g.srcpos(p);
        let i = self.log.partition_point(|x| x.0 <= r);
        let h = if i == 0 { 0 } else { self.log[i - 1].1 };
        c.at(self.place.m, h);
        let x = c.x.as_mut().unwrap();
        (x.module, x.live, x.until, x.scope) = (self.place.m, self.live, NONE, Some(h));
        // What this walk has defined may be entered elsewhere, too.
        let Some(sym) = sym else { return false };
        if x.textual(sym, 0) {
            x.scope = Some(0);
            return true;
        }
        x.textual(sym, h)
    }
    /// In a module that is not entered yet: is the path at `p` one that does not start there?
    fn outside(&self, p: u32) -> bool {
        let (g, t) = (self.g, self.g.tok(p));
        t == k::PATH
            || t == kw(s::CRATE)
            || dollar(t)
            || t.kind() == k::IDENT && g.outside(g.root.peek(), t.payload()).is_some()
    }
    fn wait(&mut self, c: &Collect<'g>, p: u32, start: u32, items: bool) {
        self.todo.push(Todo {
            p,
            start,
            items,
            place: self.place.clone(),
            live: self.live,
            depth: c.x.as_ref().unwrap().depth,
            blocks: self.blocks.clone(),
        });
    }
    /// The call of the macro named at `q`: returns the position after it.
    fn call(&mut self, c: &mut Collect<'g>, q: u32, items: bool) -> u32 {
        let g = self.g;
        let open = q + 2;
        if !opens(g.tok(open)) {
            return open;
        }
        let after = open + g.tok(open).payload() + 1;
        let name = g.tok(q).payload();
        if !self.led(g.tok(q)) && name != s::INCLUDE && !self.any(open, after) {
            return after;
        }
        let p = call_start(g, q);
        let near = self.at(c, p, Some(name).filter(|_| p == q));
        let x = c.x.as_mut().unwrap();
        let sure = near
            || if p == q {
                !self.unsure.contains(&name)
                    && (self.place.new.is_empty()
                        || g.names.get(CORE, MACSYM | name).ty.is_some()
                        || g.mac.uses.peek() && g.names.get(g.crate_of(self.place.m), EXT | MACSYM | name).ty.is_some())
            } else {
                self.place.new.is_empty() || self.outside(p)
            };
        if !sure || x.find(p).0.is_none() {
            self.wait(c, q, 0, items);
            return after;
        }
        x.expr = !items;
        let (s, e, _) = x.call(p);
        x.expr = false;
        self.seen_in(s, e);
        let x = c.x.as_mut().unwrap();
        x.depth += 1;
        if items {
            self.items(c, s, e);
        } else {
            self.body(c, s, e);
        }
        c.x.as_mut().unwrap().depth -= 1;
        after
    }
    /// The attributes at `p` of the item at `start`, one of which is a macro or derives with one. Returns the position
    /// after the item if that is done with, or must wait.
    fn attributes(&mut self, c: &mut Collect<'g>, p: u32, start: u32, items: bool) -> Option<u32> {
        self.at(c, p, None);
        let one = |q: u32| self.led(self.g.tok(q)) && self.g.tok(q - 1) != k::PATH && self.g.tok(q + 1) != k::PATH;
        if if self.place.new.is_empty() {
            !(p..start).any(|q| one(q) && self.unsure.contains(&self.g.tok(q).payload()))
        } else {
            !(p..start).any(one)
        } {
            match c.foreign(p, start, &mut |c, e| {
                let q = c.p;
                self.seen_in(q, e);
                if items {
                    self.items(c, q, e)
                } else {
                    self.body(c, q, e)
                }
            }) {
                Foreign::Done => return Some(c.p),
                Foreign::Rest(_) => return None,
                Foreign::Later => {}
            }
        }
        self.wait(c, p, start, items);
        Some(self.g.skip_item(start))
    }
}
