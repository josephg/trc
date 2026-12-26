//! Calls of macros where items are due, which the walk of a chunk leaves as holes: what they make, and the attributes
//! and derives that are macros.
use crate::{
    attr,
    attr::{OFF, PROC},
    collect::*,
    glob::*,
    lex::*,
    mac::*,
    par,
};
use std::sync::atomic::Ordering::*;

/// What became of a hole. `leaks`: it changes what macros the code after it sees.
pub struct Filled {
    pub pieces: Vec<Piece>,
    pub log: Vec<(u32, u32)>,
    // the scope behind it
    head: u32,
    pub exports: Vec<(u32, u32, u32)>,
    // see `Mark::Uses`
    pub uses: Vec<(u32, u32, u32)>,
    // see `Shared::made`
    pub made: Vec<(u32, u32, u32)>,
    leaks: bool,
}
impl<'g> Collect<'g> {
    /// The rest of the items goes into a new piece, after what is at `p`.
    pub fn hole(&mut self, p: u32, rules: bool) {
        let depth = self.x.as_ref().map_or(0, |x| x.depth);
        // It has a place in the scope already if it waited before.
        let own = self.x.is_some() && (*self.g.mac.procs || at_mac(self.g, p));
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

    /// A macro where an item is due: `macro_rules!`, or a call, whose expansion `f` reads up to its end. `flags`: from
    /// `attrs`. `late`: may it wait until it is known?
    #[cold]
    #[inline(never)]
    pub fn mac(&mut self, flags: u32, late: bool, f: &mut dyn FnMut(&mut Self, u32)) {
        let g = self.g;
        let p = self.p;
        if g.tok(p) == tok(k::MACID, s::MACRO_RULES) && g.tok(p + 2) & 63 == k::IDENT {
            if !late {
                fail(p, "macro definition is not supported in `trait`s or `impl`s");
            }
            let (name, open, after) = rules(g, p);
            let depth = self.x.as_ref().map_or(0, |x| x.depth);
            if flags & BUILTIN != 0
                && !crate::inside()
                && g.core.0 != *g.root
                && g.names.get(CORE, crate::mac::MACSYM | name).ty == 0
            {
                let mut q = p;
                while g.tok(q) & 63 != k::IDENT || g.name(g.tok(q) >> 6) != "rustc_builtin_macro" {
                    q -= 1;
                }
                if g.tok(q + 1) & 63 != k::LP {
                    fail(p, format!("cannot find a built-in macro with name `{}`", g.name(name)));
                }
            }
            let mut m = Box::new(if flags & BUILTIN != 0 {
                Macro::builtin(name, depth)
            } else {
                define(g, name, open, GLOBAL, depth)
            });
            (m.exported, m.inner, m.order) =
                (flags & EXPORTED != 0, flags & crate::mac::LOCAL_INNER != 0, self.order.into());
            let m: &Macro = Box::leak(m);
            self.p = after;
            if self.x.is_none() {
                return self.marks.push(Mark::Macro(m, after));
            }
            let id = g.mac.add(m);
            if flags & EXPORTED != 0 {
                self.exports.push((name, id, p + 2));
            }
            return self.sc.define(g, name, id, after);
        }
        let mut q = p;
        while g.tok(q) & 63 != k::MACID {
            q += 1;
        }
        let open = q + 2;
        if !matches!(g.tok(open) & 63, k::LP | k::LB | k::LC) {
            fail(open, "expected one of `(`, `[`, or `{`");
        }
        let after = open + (g.tok(open) >> 6) + 1;
        let end = if g.tok(open) & 63 == k::LC {
            after
        } else {
            if g.tok(after) != k::SEMI {
                fail(after, "macros that expand to items must be delimited with braces or followed by a semicolon");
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
    pub fn mac_in(&mut self, flags: u32, f: &mut dyn FnMut(&mut Self, u32) -> bool) -> bool {
        if self.x.is_none() {
            return false;
        }
        self.mac(flags, false, &mut |c, e| {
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
        unknown(self.g, self.p, 0);
        fail(self.p, "expected item")
    }
    /// The item at `start` has foreign derives or attributes, from `first` on: calls the macros, up to the first
    /// attribute that is one, and reads what they make with `f`.
    #[cold]
    #[inline(never)]
    pub fn foreign(&mut self, first: u32, start: u32, f: &mut dyn FnMut(&mut Self, u32)) -> Foreign {
        let g = self.g;
        let last = g.mac.last.load(Relaxed);
        // The attributes that hold: from, to, and the `#` of what they are in.
        fn one(g: &G, a: u32, e: u32, h: u32, l: &mut Vec<(u32, u32, u32)>) {
            if g.tok(a) == tok(k::IDENT, s::CFG_ATTR) {
                return each_cfg_attr(g, a, |a, e| one(g, a, e, h, l));
            }
            if g.tok(a) == tok(k::IDENT, s::CFG) {
                return;
            }
            // `::core::prelude::v1::derive` is the derive from its name on.
            let q = attr::lib_path(g, a, e)
                .filter(|x| g.tok(x.0) == tok(k::IDENT, s::DERIVE) && x.1.starts_with("prelude"))
                .map_or(a, |x| x.0);
            l.push((q, e, h));
        }
        let mut l = vec![];
        let mut p = first;
        let end = g.skip_item(start);
        let x = self.x.as_mut().unwrap();
        // Comments that say what something is are attributes for a macro.
        let docs = x.docs(first, end);
        let doc = |q: u32, l: &mut Vec<(u32, u32, u32)>| {
            for d in docs.iter().filter(|d| d.0 == q) {
                l.push((d.1 + 2, d.1 + 5, d.1));
            }
        };
        while p < start {
            doc(p, &mut l);
            let e = p + 1 + (g.tok(p + 1) >> 6);
            one(g, p + 2, e, p, &mut l);
            p = e + 1;
        }
        doc(start, &mut l);
        let docs: Vec<(u32, u32)> = docs.into_iter().filter(|d| d.0 > start).collect();
        (x.module, x.scope, x.until) = (self.m, Some(self.sc.head), self.order);
        // Where the name at the end of a path is.
        let name = |a: u32, e: u32| {
            let mut q = a + (g.tok(a) == k::PATH) as u32;
            while q + 2 < e && g.tok(q + 1) == k::PATH {
                q += 2;
            }
            q
        };
        // Derives: number of the attribute, path and name, macro. `bits`: those of the library that others have the
        // name of.
        let (mut ds, mut bits, mut lost) = (vec![], 0, None);
        for (i, &(a, e, _)) in l.iter().enumerate().filter(|x| {
            g.tok(x.1 .0) == tok(k::IDENT, s::DERIVE)
                && g.tok(x.1 .0 + 1) & 63 == k::LP
                && !no_plain_derive(g, x.1 .0, x.1 .1)
        }) {
            let mut q = a + 2;
            while q < e - 1 {
                let mut n = q;
                while n < e - 1 && g.tok(n) != k::COMMA {
                    n += 1;
                }
                if n > q && attr::lib_path(g, q, n).is_none() {
                    let at = name(q, n);
                    let bit = if at == q { derive_bit(g, g.tok(q) >> 6) } else { None };
                    if bit.is_none_or(|b| *g.mac.shadow >> b & 1 != 0)
                        && !(at == q && g.name(g.tok(q) >> 6) == "ConstParamTy")
                    {
                        match (x.named(q, at), bit) {
                            (Some(m), _) if m.native == crate::mac::Native::Derive => ds.push((i, at, m)),
                            (m, Some(b)) if m.is_some() || !x.may_import(q) => bits |= 1 << b,
                            _ => {
                                if let Some(b) = renamed_derive(g, at) {
                                    bits |= 1 << b;
                                } else {
                                    lost.get_or_insert((i, at, "derive macro"));
                                }
                            }
                        }
                    }
                }
                q = n + 1;
            }
        }
        // The first attribute that is a macro.
        let mut am = None;
        for (i, &(a, e, _)) in l.iter().enumerate() {
            let mut r = 0;
            if no_plain_derive(g, a, e) {
                match x.named(a, a) {
                    Some(m) if m.native == crate::mac::Native::Attribute => {
                        am = Some((i, a, a, e, m));
                        break;
                    }
                    _ if !last => {
                        lost.get_or_insert((i, a, "attribute"));
                        break;
                    }
                    _ => fail(
                        (a..e).find(|q| g.tok(*q) == k::BANG).unwrap(),
                        "expected one of `(`, `,`, `::`, or `=`, found `!`",
                    ),
                }
            }
            if g.tok(a) & 63 == k::IDENT && matches!(g.tok(a) >> 6, s::DERIVE | s::DOC)
                || g.tok(a) & 63 == k::IDENT && g.name(g.tok(a) >> 6) == "link"
            {
                continue;
            }
            attr(g, a, e, &mut r);
            // Before the derive that has it, a helper could also be a macro.
            let helps = |d: &(usize, u32, &'static crate::mac::Macro)| g.is_helper(d.2, g.name(g.tok(a) >> 6));
            if a + 1 == e
                && ds.iter().any(helps)
                && !ds.iter().any(|d| d.0 < i && helps(d))
                && x.named(a, a).is_some_and(|m| m.native == crate::mac::Native::Attribute)
            {
                fail(
                    a,
                    format!(
                        "`{}` is ambiguous: an attribute macro and a derive helper attribute",
                        g.name(g.tok(a) >> 6)
                    ),
                );
            }
            if r & PROC == 0 && twin(g, a) {
                if x.named(a, name(a, e))
                    .is_some_and(|m| m.native == crate::mac::Native::Attribute)
                {
                    fail(a, format!("`{}` is ambiguous: a macro and a builtin attribute", g.name(g.tok(a) >> 6)));
                }
                if !last {
                    lost.get_or_insert((i, a, "attribute"));
                }
            }
            if r & PROC == 0 {
                continue;
            }
            let q = name(a, e);
            if q == a
                && (ds.iter().any(|d| g.is_helper(d.2, g.name(g.tok(a) >> 6)))
                    || g.mac.helped(a).iter().any(|m| g.is_helper(m, g.name(g.tok(a) >> 6))))
            {
                continue;
            }
            match x.named(a, q) {
                Some(m) if m.native == crate::mac::Native::Attribute => am = Some((i, a, q, e, m)),
                m if attr::hidden(g, a) && (m.is_some() || !x.may_import(a)) => {
                    // That of the library.
                    let mut r = 0;
                    attr::plain(g, a, e, g.name(g.tok(a) >> 6), &mut r);
                    if r & OFF != 0 {
                        self.p = start;
                        return Foreign::Rest(OFF);
                    }
                    continue;
                }
                _ => {
                    if lost.is_none_or(|x| x.0 > i) {
                        lost = Some((i, q, "attribute"));
                    }
                }
            }
            break;
        }
        let n = am.as_ref().map_or(l.len(), |x| x.0);
        if let Some((_, q, what)) = lost.filter(|x| x.0 <= n) {
            if !last {
                return Foreign::Later;
            }
            fail(q, format!("cannot find {what} `{}` in this scope", g.name(g.tok(q) >> 6)));
        }
        let write = |o: &mut Vec<u32>, x: &(u32, u32, u32)| {
            let mut a = x.0;
            while g.tok(a - 1) == k::PATH {
                a -= 1 + (g.tok(a - 2) & 63 == k::IDENT) as u32;
            }
            o.extend([x.2, x.2 + 1]);
            o.extend(a..x.1);
            o.push(x.2 + 1 + (g.tok(x.2 + 1) >> 6));
        };
        if !last
            && !self.x.as_ref().unwrap().first
            && ds
                .iter()
                .filter(|d| d.0 < n)
                .map(|d| (d.1, d.2))
                .chain(am.as_ref().map(|a| (a.2, a.4)))
                .any(|(q, m)| !crate::pm::answered(m, self.x.as_ref().unwrap().place(q)))
        {
            return Foreign::Later;
        }
        ds.retain(|d| d.0 < n);
        let mut item = vec![];
        for (j, (i, q, m)) in ds.iter().enumerate() {
            // The attributes but for the derives up to this one.
            if j == 0 || ds[j - 1].0 != *i {
                item.clear();
                for x in l
                    .iter()
                    .enumerate()
                    .filter(|x| x.0 > *i || g.tok(x.1 .0) != tok(k::IDENT, s::DERIVE))
                {
                    write(&mut item, x.1);
                }
                strip(g, start, end, &docs, &mut item);
            }
            let r = self.x.as_mut().unwrap().foreign(m, *q, &[], &item, None);
            self.read(r, start, f);
        }
        let Some((i, a, q, e, m)) = am else {
            self.p = start;
            return Foreign::Rest(bits);
        };
        let args: Vec<u32> = if q + 1 == e {
            vec![]
        } else if opens(g.tok(q + 1)) {
            (q + 2..q + 1 + (g.tok(q + 1) >> 6)).collect()
        } else {
            fail(a, "key-value macro attributes are not supported")
        };
        item.clear();
        // Derives of the library and `#[test]` have run as well if they come before. Here they go in front of what the
        // macro makes of the item.
        let mut front = vec![];
        for (j, x) in l.iter().enumerate().filter(|x| x.0 != i) {
            let derive = g.tok(x.0) == tok(k::IDENT, s::DERIVE);
            let early =
                j < i && (derive || x.0 + 1 == x.1 && g.tok(x.0) & 63 == k::IDENT && g.name(g.tok(x.0) >> 6) == "test");
            let item = if early { &mut front } else { &mut item };
            if early && derive && ds.iter().any(|d| d.0 == j) {
                let own: Vec<u32> = (x.0 + 2..x.1 - 1)
                    .filter(|q| {
                        derive_bit(g, g.tok(*q) >> 6).is_some()
                            && g.tok(*q) & 63 == k::IDENT
                            && !ds.iter().any(|d| d.1 == *q)
                    })
                    .collect();
                if own.is_empty() {
                    continue;
                }
                item.extend([x.2, x.2 + 1, x.0, x.0 + 1]);
                for q in own {
                    item.push(q);
                    if g.tok(q + 1) == k::COMMA {
                        item.push(q + 1);
                    }
                }
                item.extend([x.1 - 1, x.2 + 1 + (g.tok(x.2 + 1) >> 6)]);
                continue;
            }
            write(item, x);
        }
        for q in start..end {
            for d in docs.iter().filter(|d| d.0 == q) {
                item.extend(d.1..d.1 + 6);
            }
            item.push(q);
        }
        let r = self.x.as_mut().unwrap().foreign(m, q, &args, &item, Some((start, &front)));
        // The derives that have run left the attributes that are theirs: `derive_where` has one macro of its name, too.
        let mut before = g.mac.helped(start);
        before.extend(ds.iter().map(|d| d.2));
        if !before.is_empty() {
            g.mac.helped.lock().unwrap().push((r.0, r.1, before));
        }
        self.read(r, end, f);
        self.p = end;
        Foreign::Done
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
        let end = self.p + (g.tok(self.p) >> 6);
        let mut q = self.p + 1;
        while q < end {
            let t = g.tok(q);
            // What `cfg` leaves out is not called.
            if t == k::HASH && g.tok(q + 1) & 63 == k::LB {
                let (start, r) = item_attrs(g, q);
                q = if r & OFF != 0 { g.skip_item(start) } else { start };
                if r & OFF != 0 {
                    continue;
                }
            }
            let t = g.tok(q);
            if matches!(g.tok(q - 1) & 63, k::LC | k::RC | k::RB | k::SEMI)
                && at_mac(g, q)
                && t != tok(k::MACID, s::MACRO_RULES)
            {
                let f = x.find(q);
                if x.held(f) {
                    return true;
                }
                q = f.2;
                continue;
            }
            q += if opens(t) { t >> 6 } else { 0 } + 1;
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
/// What became of an item with foreign macros: it is read, or some are not known yet, or it is to be read as it is, and
/// these traits of the library are derived.
pub enum Foreign {
    Done,
    Later,
    Rest(u32),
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
        o.push(h + 1 + (g.tok(h + 1) >> 6));
    }
    let doc = |q: u32, o: &mut Vec<u32>| {
        for d in docs.iter().filter(|d| d.0 == q) {
            o.extend(d.1..d.1 + 6);
        }
    };
    while q < end {
        let t = g.tok(q);
        if t == k::HASH && g.tok(q + 1) & 63 == k::LB {
            let n = o.len();
            let mut on = true;
            while q < end && g.tok(q) == k::HASH && g.tok(q + 1) & 63 == k::LB {
                doc(q, o);
                let e = q + 1 + (g.tok(q + 1) >> 6);
                if g.tok(q + 2) == tok(k::IDENT, s::CFG) && g.tok(q + 3) & 63 == k::LP {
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
            let e = q + (t >> 6);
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
    for i in 0..g.mac.scopes.len() as u32 {
        let to = Scope::real(g, g.mac.scopes[i as usize].2);
        g.mac.scopes.at(i as usize).2 = to;
    }
    for x in g.mac.log.get_mut() {
        x.1 = Scope::real(g, x.1);
    }
}
/// Fills holes. Where the tokens of the expansions go depends on who makes them, the items in them do not.
pub fn expand(g: &G, holes: &[Hole], threads: usize) -> Vec<Result<Filled, CompileError>> {
    let new = || Collect::new(g, 0, 0, Some(Box::new(X::new(g))));
    par::map(
        threads.min(holes.len() / 16 + 1),
        holes.len(),
        |_| new(),
        |c, i| {
            let r = guard(|| c.fill(&holes[i]));
            if r.is_err() {
                *c = new();
            }
            r
        },
    )
}

/// Goes through definitions and calls of macros in the order of the source, which gives the textual scope of each call,
/// and fills the holes: those that may define macros at once, the others in parallel afterwards. That is a guess. If
/// one of the others does define a macro, all are done one after the other.
pub fn scopes(g: &G, chunks: &[Chunk], mods: &[Mods], threads: usize) -> Vec<Vec<Piece>> {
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
        let mut sc = Scope::default();
        let mut c = Collect::new(g, 0, 0, Some(Box::new(X::new(g))));
        let (mut holes, mut found, mut exports, mut id, mut order) = (vec![], vec![], vec![], ids.iter(), 0);
        // Names of macros that make macros, as far as that shows in their rules.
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
                            exports.push(m.name);
                        }
                        sc.define(g, m.name, id, *after);
                    }
                    Mark::Hole => {
                        let h = hole.next().unwrap();
                        let h = Hole { m: md.get(g, h.m, 0), scope: sc.head, order, ..*h };
                        let mut q = h.p;
                        let at = at_mac(g, q);
                        while at && g.tok(q) & 63 != k::MACID {
                            q += 1;
                        }
                        if at && (serial || h.rules || makes[(g.tok(q) >> 6) as usize]) {
                            let r = c.fill(&h);
                            for &(name, id, at) in &r.exports {
                                export(g, name, id, at);
                                exports.push(name);
                            }
                            for u in &r.uses {
                                macro_uses(g, *u);
                            }
                            sc.log.extend(&r.log);
                            sc.head = r.head;
                            found.push(Some(r));
                        } else {
                            let mut h = h;
                            // Perhaps an import names it.
                            if !at && *g.mac.procs
                                || at
                                    && (q != h.p
                                        || !known[(g.tok(q) >> 6) as usize]
                                            && g.names.get(crate::mac::CORE, MACSYM | g.tok(q) >> 6).ty == 0)
                            {
                                sc.wait(g, h.p);
                                (h.scope, h.own) = (sc.head, true);
                            }
                            holes.push(h);
                            found.push(None);
                        }
                    }
                }
            }
        }
        let rest = expand(g, &holes, threads);
        if !serial
            && rest.iter().find_map(|r| match r {
                Err(_) => Some(false),
                Ok(r) if r.leaks => Some(true),
                _ => None,
            }) == Some(true)
        {
            for n in exports {
                g.names.set(*g.root, MACSYM | n, 0, 0);
            }
            continue;
        }
        for (h, r) in holes.iter().zip(&rest) {
            if let Ok(r) = r {
                link(g, h, r);
            }
        }
        let mut rest = rest.into_iter();
        let log = g.mac.log.get_mut();
        log.append(&mut sc.log);
        return found
            .into_iter()
            .map(|r| {
                r.unwrap_or_else(|| {
                    let r = rest.next().unwrap().unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)));
                    log.extend(&r.log);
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
