//! Calls of macros where items are due, which the walk of a chunk leaves as holes: what they make, and the attributes
//! and derives that are macros.
use crate::{attr, attributes::*, collect::*, glob::*, lex::*, mac::*};
use std::sync::atomic::Ordering::*;

/// What became of a hole. `leaks`: it changes what macros the code after it sees.
pub struct Filled {
    pub pieces: Vec<Piece>,
    pub log: Vec<(u32, u32)>,
    // the scope behind it
    head: u32,
    pub exports: Vec<(u32, u32, u32)>,
    // see `Mark::Uses`
    pub uses: Vec<MacroUses>,
    // see `Shared::made`
    pub made: Vec<(u32, u32, u32)>,
    leaks: bool,
}
impl<'g> Collect<'g> {
    /// The rest of the items goes into a new piece, after what is at `p`.
    pub fn hole(&mut self, p: u32, rules: bool) {
        let depth = self.x.as_ref().map_or(0, |x| x.depth);
        // It has a place in the scope already if it waited before.
        let own = self.x.is_some() && (self.g.mac.procs.peek() || at_mac(self.g, p));
        let scope = if own && p == self.again.0 {
            self.again.1
        } else {
            if own {
                self.sc.wait(self.g, p);
            }
            self.sc.head
        };
        self.o.hole = Some(Hole { p, m: self.m, scope, depth, order: self.order, rules, own });
        self.done.push(std::mem::take(&mut self.o));
        if self.x.is_none() {
            self.marks.push(Mark::Hole);
        }
    }

    /// A macro where an item is due: `macro_rules!`, or a call, whose expansion `f` reads up to its end. `attributes`:
    /// in front of it. `late`: may it wait until it is known?
    #[cold]
    #[inline(never)]
    pub fn mac(&mut self, attributes: &Attributes, late: bool, f: &mut dyn FnMut(&mut Self, u32)) {
        let g = self.g;
        let p = self.p;
        if g.tok(p) == tok(k::MACID, s::MACRO_RULES) && g.tok(p + 2).kind() == k::IDENT {
            if !late {
                fail(p, "macro definition is not supported in `trait`s or `impl`s");
            }
            let Definition { name, open, after } = rules(g, p);
            let depth = self.x.as_ref().map_or(0, |x| x.depth);
            if attributes.has(Attribute::BuiltinMacro { is_named: false })
                && !crate::inside()
                && g.core.peek().0 != g.root.peek()
                && g.names.get(CORE, MACSYM | name).ty.is_none()
            {
                fail(p, format!("cannot find a built-in macro with name `{}`", g.name(name)));
            }
            let mut m = Box::new(if attributes.builtin_macro() {
                Macro::builtin(name, depth)
            } else {
                define(g, name, open, GLOBAL, depth)
            });
            m.exported = attributes.exports_macro();
            m.inner = attributes.has(Attribute::MacroExport { local_inner: true });
            m.order = self.order.into();
            let m: &Macro = Box::leak(m);
            self.p = after;
            if self.x.is_none() {
                return self.marks.push(Mark::Macro(m, after));
            }
            let id = g.mac.add(m);
            if attributes.exports_macro() {
                self.exports.push((name, id, p + 2));
            }
            return self.sc.define(g, name, id, after);
        }
        let mut q = p;
        while g.tok(q).kind() != k::MACID {
            q += 1;
        }
        let open = q + 2;
        if !matches!(g.tok(open).kind(), k::LP | k::LB | k::LC) {
            fail(open, "expected one of `(`, `[`, or `{`");
        }
        let after = open + g.tok(open).payload() + 1;
        let end = if g.tok(open).kind() == k::LC {
            after
        } else {
            if g.tok(after) != k::SEMI {
                crate::follow::call_without_semicolon(g, open).raise();
            }
            after + 1
        };
        self.p = end;
        let Some(x) = &mut self.x else {
            return self.hole(p, (open..after).any(|q| g.tok(q) == tok(k::MACID, s::MACRO_RULES)));
        };
        (x.module, x.scope, x.until) = (self.m, Some(self.sc.head), self.order);
        if x.waits(p) {
            if late {
                return self.hole(p, false);
            }
            // Another macro in this impl or trait has made the call: all of it once more, later.
            if g.mac.last.load(Relaxed) {
                x.missing(q);
            }
            return self.unsure = true;
        }
        let (s, e, _) = x.call(p);
        x.depth += 1;
        self.p = s;
        self.sc.log(s);
        self.within(e, |c| f(c, e));
        self.x.as_mut().unwrap().depth -= 1;
        self.p = end;
        self.sc.log(end);
    }
    /// The same in a block of items, such as an impl, which `f` reads. False: all of it must wait.
    pub fn mac_in(&mut self, attributes: &Attributes, f: &mut dyn FnMut(&mut Self, u32) -> bool) -> bool {
        if self.x.is_none() {
            return false;
        }
        self.mac(attributes, false, &mut |c, e| {
            if !f(c, e) {
                c.nobody()
            }
        });
        true
    }
    /// The item at the cursor in such a block has macros among its attributes, from `first` on: see `foreign`. False:
    /// all of the block must wait.
    pub fn foreign_in(&mut self, first: u32, f: &mut dyn FnMut(&mut Self, u32) -> bool) -> bool {
        if self.x.is_none() {
            return false;
        }
        let r = self.foreign(first, self.p, &mut |c, e| {
            if !f(c, e) {
                c.nobody()
            }
        });
        if let Foreign::Later = r {
            self.p = first;
            return false;
        }
        true
    }
    /// The attribute at the cursor, in an expansion in an impl or a trait, may be a macro that is not known yet: all of
    /// it once more, later.
    #[cold]
    pub fn nobody(&mut self) {
        if !self.g.mac.last.load(Relaxed) {
            return self.unsure = true;
        }
        unknown(self.g, self.p, false);
        fail(self.p, "expected item")
    }
    /// The item at `start` has foreign derives or attributes, from `first` on: calls the macros, up to the first
    /// attribute that is one, and reads what they make with `f`.
    #[cold]
    #[inline(never)]
    pub fn foreign(&mut self, first: u32, start: u32, f: &mut dyn FnMut(&mut Self, u32)) -> Foreign {
        let g = self.g;
        let last = g.mac.last.load(Relaxed);
        let end = g.skip_item(start);
        let x = self.x.as_mut().unwrap();
        // Comments that say what something is are attributes for a macro.
        let docs = x.docs(first, end);
        let l = held(g, first, start, &docs);
        let docs: Vec<(u32, u32)> = docs.into_iter().filter(|d| d.0 > start).collect();
        (x.module, x.scope, x.until) = (self.m, Some(self.sc.head), self.order);
        let mut ds = self.foreign_derives(&l);
        let am = match self.attr_macro(&l, &mut ds) {
            Ok(am) => am,
            Err(CutOut) => {
                self.p = start;
                return Foreign::CutOut;
            }
        };
        let n = am.as_ref().map_or(l.len(), |x| x.i);
        if let Some((_, q, what)) = ds.lost.filter(|x| x.0 <= n) {
            if !last {
                return Foreign::Later;
            }
            fail(q, format!("cannot find {what} `{}` in this scope", g.name(g.tok(q).payload())));
        }
        ds.run.retain(|d| d.0 < n);
        // Programs that are macros have an order, see order.rs: here only their answers are taken.
        let x = self.x.as_ref().unwrap();
        if !last
            && !x.first
            && ds
                .run
                .iter()
                .map(|d| (d.1, d.2))
                .chain(am.as_ref().map(|a| (a.name, a.mac)))
                .any(|(q, m)| !crate::pm::answered(m, x.place(q)))
        {
            return Foreign::Later;
        }
        // Once its derives have run, an item cannot wait as a whole: they would run again.
        if am.is_none() && !ds.run.is_empty() && !g.mac.no_items() && self.must_wait(start) {
            return Foreign::Later;
        }
        let mut item = vec![];
        for (j, (i, q, m)) in ds.run.iter().enumerate() {
            // The attributes but for the derives up to this one.
            if j == 0 || ds.run[j - 1].0 != *i {
                item.clear();
                for (k, x) in l.iter().enumerate() {
                    if k > *i || g.tok(x.from) != tok(k::IDENT, s::DERIVE) {
                        x.write(g, &mut item);
                    }
                }
                strip(g, start, end, &docs, &mut item);
            }
            let r = self.x.as_mut().unwrap().foreign(m, *q, &[], &item, None);
            self.read(r, start, f);
        }
        let Some(am) = am else {
            self.p = start;
            return Foreign::Rest(ds.own);
        };
        let q = am.name;
        let args: Vec<u32> = if q + 1 == am.end {
            vec![]
        } else if opens(g.tok(q + 1)) {
            (q + 2..q + 1 + g.tok(q + 1).payload()).collect()
        } else {
            fail(am.path, "key-value macro attributes are not supported")
        };
        let (front, mut item) = around_macro(g, &l, &ds, am.i);
        for q in start..end {
            for d in docs.iter().filter(|d| d.0 == q) {
                item.extend(d.1..d.1 + 6);
            }
            item.push(q);
        }
        let r = self.x.as_mut().unwrap().foreign(am.mac, q, &args, &item, Some((start, &front)));
        // The derives that have run left the attributes that are theirs: `derive_where` has one macro of its name, too.
        let mut before = g.mac.helped(start);
        before.extend(ds.run.iter().map(|d| d.2));
        if !before.is_empty() {
            g.mac.helped.lock().unwrap().push((r.0, r.1, before));
        }
        self.read(r, end, f);
        self.p = end;
        Foreign::Done
    }
    /// Which of the derives among the attributes `l` are macros?
    fn foreign_derives(&mut self, l: &[Held]) -> ForeignDerives {
        let g = self.g;
        let x = self.x.as_mut().unwrap();
        let mut ds = ForeignDerives { run: vec![], own: Derives::default(), lost: None };
        for (i, h) in l.iter().enumerate() {
            let (a, e) = (h.from, h.to);
            if g.tok(a) != tok(k::IDENT, s::DERIVE) || g.tok(a + 1).kind() != k::LP || no_plain_derive(g, a, e) {
                continue;
            }
            let mut next = a + 2;
            while next < e - 1 {
                let q = next;
                let mut n = q;
                while n < e - 1 && g.tok(n) != k::COMMA {
                    n += 1;
                }
                next = n + 1;
                if n == q || attr::lib_path(g, q, n).is_some() {
                    continue;
                }
                let at = path_end(g, q, n);
                let bit = if at == q {
                    derive_bit(g, g.tok(q).payload())
                } else {
                    None
                };
                // That of the library, as nobody hides it.
                if bit.is_some_and(|b| g.mac.shadow.peek() >> b & 1 == 0)
                    || at == q && g.name(g.tok(q).payload()) == "ConstParamTy"
                {
                    continue;
                }
                match (x.named(q, at), bit) {
                    (Some(m), _) if m.native == Native::Derive => ds.run.push((i, at, m)),
                    (m, Some(b)) if m.is_some() || !x.may_import(q) => ds.own.add(b),
                    _ => {
                        if let Some(b) = renamed_derive(g, at) {
                            ds.own.add(b);
                        } else {
                            ds.lost.get_or_insert((i, at, "derive macro"));
                        }
                    }
                }
            }
        }
        ds
    }
    /// The first of the attributes `l` that is a macro. One that is not known is noted in `ds.lost`.
    fn attr_macro(&mut self, l: &[Held], ds: &mut ForeignDerives) -> Result<Option<AttrMacro>, CutOut> {
        let g = self.g;
        let last = g.mac.last.load(Relaxed);
        let x = self.x.as_mut().unwrap();
        let is_attr = |m: &'static Macro| m.native == Native::Attribute;
        for (i, h) in l.iter().enumerate() {
            let (a, e) = (h.from, h.to);
            if no_plain_derive(g, a, e) {
                if let Some(mac) = x.named(a, a).filter(|m| is_attr(m)) {
                    return Ok(Some(AttrMacro { i, path: a, name: a, end: e, mac }));
                }
                if last {
                    let q = (a..e).find(|q| g.tok(*q) == k::BANG).unwrap();
                    fail(q, "expected one of `(`, `,`, `::`, or `=`, found `!`");
                }
                ds.lost.get_or_insert((i, a, "attribute"));
                return Ok(None);
            }
            let ident = g.tok(a).kind() == k::IDENT;
            // Of a path that begins with `::` nothing here asks for it.
            let name = if ident { g.name(g.tok(a).payload()) } else { "" };
            if ident && matches!(name, "derive" | "doc" | "link") {
                continue;
            }
            let mut r = Attributes::default();
            attr(g, a, e, &mut r);
            // Before the derive that has it, a helper could also be a macro.
            let helps = |d: &(usize, u32, &'static Macro)| g.is_helper(d.2, name);
            if a + 1 == e
                && ds.run.iter().any(helps)
                && !ds.run.iter().any(|d| d.0 < i && helps(d))
                && x.named(a, a).is_some_and(is_attr)
            {
                fail(a, format!("`{name}` is ambiguous: an attribute macro and a derive helper attribute"));
            }
            if !r.foreign() {
                if twin(g, a) {
                    if x.named(a, path_end(g, a, e)).is_some_and(is_attr) {
                        fail(a, format!("`{name}` is ambiguous: a macro and a builtin attribute"));
                    }
                    if !last {
                        ds.lost.get_or_insert((i, a, "attribute"));
                    }
                }
                continue;
            }
            let q = path_end(g, a, e);
            if q == a && (ds.run.iter().any(helps) || g.mac.helped(a).iter().any(|m| g.is_helper(m, name))) {
                continue;
            }
            let m = x.named(a, q);
            if let Some(mac) = m.filter(|m| is_attr(m)) {
                return Ok(Some(AttrMacro { i, path: a, name: q, end: e, mac }));
            }
            // That of the library.
            if attr::hidden(g, a) && (m.is_some() || !x.may_import(a)) {
                let mut r = Attributes::default();
                attr::plain(g, a, e, name, &mut r);
                if r.cut_out() {
                    return Err(CutOut);
                }
                continue;
            }
            if ds.lost.is_none_or(|x| x.0 > i) {
                ds.lost = Some((i, q, "attribute"));
            }
            return Ok(None);
        }
        Ok(None)
    }
    /// Reads the expansion `r` with `f`; what comes then is at `after`.
    fn read(&mut self, r: (u32, u32), after: u32, f: &mut dyn FnMut(&mut Self, u32)) {
        self.x.as_mut().unwrap().depth += 1;
        self.p = r.0;
        self.sc.log(r.0);
        self.within(r.1, |c| f(c, r.1));
        self.x.as_mut().unwrap().depth -= 1;
        self.sc.log(after);
    }
    /// Must the item with the body at the cursor wait until the macros called in it are known?
    pub fn waits(&mut self) -> bool {
        let g = self.g;
        let x = self.x.as_mut().unwrap();
        (x.module, x.scope, x.until) = (self.m, Some(self.sc.head), self.order);
        let end = self.p + g.tok(self.p).payload();
        let mut q = self.p + 1;
        while q < end {
            let t = g.tok(q);
            // What `cfg` leaves out is not called.
            if t == k::HASH && g.tok(q + 1).kind() == k::LB {
                let (start, r) = item_attrs(g, q);
                q = if r.cut_out() { g.skip_item(start) } else { start };
                if r.cut_out() {
                    continue;
                }
            }
            let t = g.tok(q);
            if matches!(g.tok(q - 1).kind(), k::LC | k::RC | k::RB | k::SEMI)
                && at_mac(g, q)
                && t != tok(k::MACID, s::MACRO_RULES)
            {
                let f = x.find(q);
                if x.held(&f) {
                    return true;
                }
                q = f.2;
                continue;
            }
            q += if opens(t) { t.payload() } else { 0 } + 1;
        }
        false
    }
    /// Expands what is at `h` and reads the items that this gives.
    fn fill(&mut self, h: &Hole) -> Filled {
        (self.p, self.m, self.order) = (h.p, h.m, h.order);
        let before = h.before(self.g);
        self.again = if h.own { (h.p, h.scope) } else { (0, 0) };
        self.sc = Scope::at(before);
        self.x.as_mut().unwrap().depth = h.depth;
        self.whole(h.p);
        self.done.push(std::mem::take(&mut self.o));
        // An expansion in a body has a call of a macro that is not known yet: once more, later.
        if std::mem::take(&mut self.unsure) && !self.g.mac.last.load(Relaxed) {
            *self = Collect::new(self.g, 0, 0, self.x.take());
            return Filled {
                pieces: vec![Piece { hole: Some(*h), ..Default::default() }],
                log: vec![],
                exports: vec![],
                uses: vec![],
                made: vec![],
                head: before,
                leaks: false,
            };
        }
        let leaks = !self.exports.is_empty()
            || !self.uses.is_empty()
            || if h.own {
                Scope::real(self.g, self.sc.head) != Scope::real(self.g, before)
            } else {
                self.sc.head != before
            };
        Filled {
            pieces: std::mem::take(&mut self.done),
            log: std::mem::take(&mut self.sc.log),
            made: std::mem::take(&mut self.made),
            head: self.sc.head,
            leaks,
            exports: std::mem::take(&mut self.exports),
            uses: std::mem::take(&mut self.uses),
        }
    }
}
/// What became of an item with foreign macros: it is read, or some are not known yet, or an attribute such as
/// `#[test]` takes it away, or it is to be read as it is, and these traits of the library are derived.
pub enum Foreign {
    Done,
    Later,
    CutOut,
    Rest(Derives),
}
/// An attribute that holds: its tokens without the brackets, and the `#` of the one that it is written in, which is
/// another one for those in a `cfg_attr`.
struct Held {
    from: u32,
    to: u32,
    hash: u32,
}
impl Held {
    /// Writes it as an attribute of its own.
    fn write(&self, g: &G, o: &mut Vec<u32>) {
        let mut a = self.from;
        while g.tok(a - 1) == k::PATH {
            a -= 1 + (g.tok(a - 2).kind() == k::IDENT) as u32;
        }
        o.extend([self.hash, self.hash + 1]);
        o.extend(a..self.to);
        o.push(self.closing(g));
    }
    /// The `]`.
    fn closing(&self, g: &G) -> u32 {
        self.hash + 1 + g.tok(self.hash + 1).payload()
    }
}
/// What is foreign among the derives of an item.
struct ForeignDerives {
    /// The macros to be called: in which attribute, where the name is.
    run: Vec<(usize, u32, &'static Macro)>,
    /// Those of the library that others have the name of.
    own: Derives,
    /// The first name that is not known (yet): in which attribute, where, and what it should be.
    lost: Option<(usize, u32, &'static str)>,
}
/// An attribute that is a macro: which one, its path, the last name in that, its end.
struct AttrMacro {
    i: usize,
    path: u32,
    name: u32,
    end: u32,
    mac: &'static Macro,
}
/// An attribute such as `#[test]` takes the item away.
struct CutOut;
/// The attributes at `first..start` that hold, and `docs` in between, see `X::docs`.
fn held(g: &G, first: u32, start: u32, docs: &[(u32, u32)]) -> Vec<Held> {
    fn one(g: &G, a: u32, e: u32, hash: u32, l: &mut Vec<Held>) {
        if g.tok(a) == tok(k::IDENT, s::CFG_ATTR) {
            return each_cfg_attr(g, a, |a, e| one(g, a, e, hash, l));
        }
        if g.tok(a) == tok(k::IDENT, s::CFG) {
            return;
        }
        // `::core::prelude::v1::derive` is the derive from its name on.
        let from = attr::lib_path(g, a, e)
            .filter(|x| g.tok(x.0) == tok(k::IDENT, s::DERIVE) && x.1.starts_with("prelude"))
            .map_or(a, |x| x.0);
        l.push(Held { from, to: e, hash });
    }
    let doc = |q: u32, l: &mut Vec<Held>| {
        for d in docs.iter().filter(|d| d.0 == q) {
            l.push(Held { from: d.1 + 2, to: d.1 + 5, hash: d.1 });
        }
    };
    let (mut l, mut p) = (vec![], first);
    while p < start {
        doc(p, &mut l);
        let e = p + 1 + g.tok(p + 1).payload();
        one(g, p + 2, e, p, &mut l);
        p = e + 1;
    }
    doc(start, &mut l);
    l
}
/// Where the name at the end of the path at `a` is, which ends before `e`.
fn path_end(g: &G, a: u32, e: u32) -> u32 {
    let mut q = a + (g.tok(a) == k::PATH) as u32;
    while q + 2 < e && g.tok(q + 1) == k::PATH {
        q += 2;
    }
    q
}
/// What is left of the attributes `l` when number `i` is called, a macro. Derives of the library and `#[test]` have run
/// as well if they come before. Here they go in front of what the macro makes of the item (first result), the others
/// into what it is given (second).
fn around_macro(g: &G, l: &[Held], ds: &ForeignDerives, i: usize) -> (Vec<u32>, Vec<u32>) {
    let (mut front, mut item) = (vec![], vec![]);
    for (j, x) in l.iter().enumerate().filter(|x| x.0 != i) {
        let derive = g.tok(x.from) == tok(k::IDENT, s::DERIVE);
        let test = x.from + 1 == x.to && g.tok(x.from).kind() == k::IDENT && g.name(g.tok(x.from).payload()) == "test";
        if j > i || !derive && !test {
            x.write(g, &mut item);
            continue;
        }
        if !derive || !ds.run.iter().any(|d| d.0 == j) {
            x.write(g, &mut front);
            continue;
        }
        // Without those that are macros.
        let own: Vec<u32> = (x.from + 2..x.to - 1)
            .filter(|q| {
                derive_bit(g, g.tok(*q).payload()).is_some()
                    && g.tok(*q).kind() == k::IDENT
                    && !ds.run.iter().any(|d| d.1 == *q)
            })
            .collect();
        if own.is_empty() {
            continue;
        }
        front.extend([x.hash, x.hash + 1, x.from, x.from + 1]);
        for q in own {
            front.push(q);
            if g.tok(q + 1) == k::COMMA {
                front.push(q + 1);
            }
        }
        front.extend([x.to - 1, x.closing(g)]);
    }
    (front, item)
}
/// The tokens at `q..end` of a struct, enum or union without what a `cfg` cuts out, as derives see them. `docs`: see
/// `X::docs`.
fn strip(g: &G, mut q: u32, end: u32, docs: &[(u32, u32)], o: &mut Vec<u32>) {
    fn one(g: &G, a: u32, e: u32, h: u32, o: &mut Vec<u32>) {
        if g.tok(a) == tok(k::IDENT, s::CFG_ATTR) {
            return each_cfg_attr(g, a, |a, e| one(g, a, e, h, o));
        }
        if g.tok(a) == tok(k::IDENT, s::CFG) {
            return;
        }
        o.extend([h, h + 1]);
        o.extend(a..e);
        o.push(h + 1 + g.tok(h + 1).payload());
    }
    let doc = |q: u32, o: &mut Vec<u32>| {
        for d in docs.iter().filter(|d| d.0 == q) {
            o.extend(d.1..d.1 + 6);
        }
    };
    while q < end {
        let t = g.tok(q);
        if t == k::HASH && g.tok(q + 1).kind() == k::LB {
            let n = o.len();
            let mut on = true;
            while q < end && g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
                doc(q, o);
                let e = q + 1 + g.tok(q + 1).payload();
                if g.tok(q + 2) == tok(k::IDENT, s::CFG) && g.tok(q + 3).kind() == k::LP {
                    on = on && g.cfg(&mut (q + 4));
                }
                one(g, q + 2, e, q, o);
                q = e + 1;
            }
            if !on {
                o.truncate(n);
                q = g.skip_field(q, end);
            }
            continue;
        }
        doc(q, o);
        o.push(q);
        if opens(t) {
            let e = q + t.payload();
            strip(g, q + 1, e, docs, o);
            o.push(e);
            q = e;
        }
        q += 1;
    }
}
/// The code behind `h`, which had a place in the scope, sees what it defined. Between the rounds, so that nothing
/// depends on who is first.
pub fn link(g: &G, h: &Hole, r: &Filled) -> bool {
    if h.own && h.before(g) != r.head {
        g.mac.scopes.at(h.scope as usize - 1).2 = r.head;
    }
    h.own
}
/// What was still to be expanded before a call must not have made another macro of its name.
pub fn passed(g: &G) {
    let mut l = std::mem::take(&mut *g.mac.passed.lock().unwrap());
    l.sort_unstable();
    for (q, sym, mut h, open) in l {
        while h != 0 {
            let x = g.mac.scopes[h as usize - 1];
            if x.0 == sym {
                if g.mac_of(x.1 as usize).open != open {
                    fail(q, format!("`{}` is ambiguous", g.name(sym)));
                }
                break;
            }
            h = x.2;
        }
    }
}
/// Takes the entries without a name out of the way: each derive of a foreign macro has one, and most define no macro.
#[cold]
pub fn shorten(g: &G) {
    // Others have done that with theirs.
    let first = if g.win.no == 0 { 0 } else { g.win.rows.0 };
    for i in first..g.mac.scopes.len() as u32 {
        let to = Scope::real(g, g.mac.scopes[i as usize].2);
        g.mac.scopes.at(i as usize).2 = to;
    }
    for x in g.mac.log.get_mut() {
        x.1 = Scope::real(g, x.1);
    }
}
/// Fills holes.
pub fn expand(g: &G, holes: &[Hole]) -> Vec<Result<Filled, CompileError>> {
    let new = || Collect::new(g, 0, 0, Some(Box::new(X::new(g))));
    let mut c = new();
    let mut fill = |hole| {
        let r = guard(|| c.fill(hole));
        if r.is_err() {
            c = new();
        }
        r
    };
    holes.iter().map(&mut fill).collect()
}

/// What `in_order` has found: the scopes so far (`Shared::log`), for each hole what it became, or `None` for those that
/// are to be filled later, `holes`; the names of the macros that it has exported.
struct Ordered {
    log: Vec<(u32, u32)>,
    found: Vec<Option<Filled>>,
    holes: Vec<Hole>,
    exports: Vec<u32>,
}
/// The part of `scopes` that has an order. `ids`: numbers of the macros in the marks. `serial`: fill all holes.
fn in_order(g: &G, chunks: &[Chunk], mods: &[Mods], ids: &[u32], serial: bool) -> Ordered {
    let mut sc = Scope::default();
    let mut c = Collect::new(g, 0, 0, Some(Box::new(X::new(g))));
    let mut o = Ordered { log: vec![], found: vec![], holes: vec![], exports: vec![] };
    let (mut id, mut order) = (ids.iter(), 0);
    // Names of macros that make macros, as far as that shows in their rules; and of all so far.
    let mut makes = vec![false; g.syms.count()];
    let mut known = makes.clone();
    for (ch, md) in chunks.iter().zip(mods) {
        let mut hole = ch.pieces.iter().filter_map(|p| p.hole.as_ref());
        for m in &ch.marks {
            order += 1;
            match m {
                Mark::Open(used) => sc.enter(*used),
                Mark::Start(p, used) => sc.start(*p, *used),
                Mark::Close(p) => sc.leave(*p),
                Mark::Uses(..) => {}
                Mark::Macro(m, after) => {
                    let id = *id.next().unwrap();
                    m.order.store(order, Relaxed);
                    makes[m.name as usize] = m.makes(&makes);
                    known[m.name as usize] = true;
                    if m.exported {
                        export(g, m.name, id, *after);
                        o.exports.push(m.name);
                    }
                    sc.define(g, m.name, id, *after);
                }
                Mark::Hole => {
                    let h = hole.next().unwrap();
                    let mut h = Hole { m: md.get(g, h.m, 0), scope: sc.head, order, ..*h };
                    let mut q = h.p;
                    let at = at_mac(g, q);
                    while at && g.tok(q).kind() != k::MACID {
                        q += 1;
                    }
                    let sym = g.tok(q).payload();
                    if at && (serial || h.rules || makes[sym as usize]) {
                        let r = c.fill(&h);
                        for &(name, id, at) in &r.exports {
                            export(g, name, id, at);
                            o.exports.push(name);
                        }
                        for u in &r.uses {
                            macro_uses(g, u);
                        }
                        sc.log.extend(&r.log);
                        sc.head = r.head;
                        o.found.push(Some(r));
                        continue;
                    }
                    // Perhaps an import names it.
                    let open = if at {
                        q != h.p || !known[sym as usize] && g.names.get(CORE, MACSYM | sym).ty.is_none()
                    } else {
                        g.mac.procs.peek()
                    };
                    if open {
                        sc.wait(g, h.p);
                        (h.scope, h.own) = (sc.head, true);
                    }
                    o.holes.push(h);
                    o.found.push(None);
                }
            }
        }
    }
    o.log = sc.log;
    o
}
/// Goes through definitions and calls of macros in the order of the source, which gives the textual scope of each call,
/// and fills the holes: those that may define macros at once, the others in parallel afterwards. That is a guess. If
/// one of the others does define a macro, all are done one after the other.
pub fn scopes(g: &G, chunks: &[Chunk], mods: &[Mods]) -> Vec<Vec<Piece>> {
    let mut ids: Vec<u32> = vec![];
    for m in chunks.iter().flat_map(|c| &c.marks) {
        if let Mark::Macro(m, _) = m {
            ids.push(g.mac.add(m));
        }
    }
    for (c, md) in chunks.iter().zip(mods) {
        for p in &c.pieces {
            decls(g, p, md);
        }
    }
    for serial in [false, true] {
        let Ordered { mut log, found, holes, exports } = in_order(g, chunks, mods, &ids, serial);
        let rest = expand(g, &holes);
        // An error before it counts first.
        let first = rest.iter().find(|r| r.as_ref().map_or(true, |r| r.leaks));
        if !serial && matches!(first, Some(Ok(_))) {
            for n in exports {
                g.names.set(g.root.peek(), MACSYM | n, 0, Def::NONE);
            }
            continue;
        }
        for (h, r) in holes.iter().zip(&rest) {
            if let Ok(r) = r {
                link(g, h, r);
            }
        }
        let mut rest = rest.into_iter();
        let all = g.mac.log.get_mut();
        all.append(&mut log);
        return found
            .into_iter()
            .map(|r| {
                r.unwrap_or_else(|| {
                    let r = rest.next().unwrap().unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)));
                    all.extend(&r.log);
                    r
                })
            })
            .map(|r| {
                g.mac.made.get_mut().extend(r.made);
                r.pieces
            })
            .collect();
    }
    unreachable!()
}
