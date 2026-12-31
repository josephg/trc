//! Attributes and derives that are macros of other crates.
use super::*;
use crate::{attr, lex::*};

/// What became of an item with foreign macros.
pub enum Foreign {
    /// It is read.
    Done,
    /// Some are not known yet.
    Later,
    /// An attribute such as `#[test]` takes it away.
    CutOut,
    /// It is to be read as it is, and these traits of the library are derived.
    Rest(Derives),
}

/// A comment that documents something, for a macro.
#[derive(Clone, Copy)]
struct Doc {
    /// The token behind it.
    before: u32,
    /// Where the tokens of an attribute that says the same are.
    attribute: u32,
}
impl Doc {
    /// `#[doc = ".."]`
    const LEN: u32 = 6;
    fn tokens(self) -> std::ops::Range<u32> {
        self.attribute..self.attribute + Self::LEN
    }
}
fn docs_at(docs: &[Doc], q: u32) -> impl Iterator<Item = Doc> + '_ {
    docs.iter().copied().filter(move |doc| doc.before == q)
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
        let mut from = self.from;
        while g.tok(from - 1) == k::PATH {
            from -= 1 + (g.tok(from - 2).kind() == k::IDENT) as u32;
        }
        o.extend([self.hash, self.hash + 1]);
        o.extend(from..self.to);
        o.push(self.closing(g));
    }
    /// The `]`.
    fn closing(&self, g: &G) -> u32 {
        self.hash + 1 + g.tok(self.hash + 1).payload()
    }
    fn is_derive(&self, g: &G) -> bool {
        g.tok(self.from) == tok(k::IDENT, s::DERIVE)
    }
}
/// A derive that is a macro to be called.
struct DeriveCall {
    /// The number of the attribute that it is in.
    attribute: usize,
    /// Where its name is.
    name: u32,
    mac: &'static Macro,
}
/// A name that is not known (yet).
#[derive(Clone, Copy)]
struct Unknown {
    /// The number of the attribute that it is in.
    attribute: usize,
    at: u32,
    /// What it should be.
    what: &'static str,
}
/// What is foreign among the derives of an item.
struct ForeignDerives {
    run: Vec<DeriveCall>,
    /// Those of the library that others have the name of.
    own: Derives,
    /// The first one, attributes included.
    unknown: Option<Unknown>,
}
/// An attribute that is a macro.
struct AttrMacro {
    /// Its number.
    attribute: usize,
    path: u32,
    /// The last name in the path.
    name: u32,
    end: u32,
    mac: &'static Macro,
}
/// What an attribute is that may be a macro.
enum IsMacro {
    No,
    Yes(AttrMacro),
    /// Not known: those behind it do not matter yet.
    Unknown,
    /// It takes the item away.
    CutsOut,
}

impl Collect<'_> {
    /// The item at the cursor in a block of items has macros among its attributes, from `first` on: see `foreign`.
    /// False: all of the block must wait.
    pub(super) fn foreign_in(&mut self, first: u32, f: &mut dyn FnMut(&mut Self, u32) -> bool) -> bool {
        if self.in_chunk() {
            return false;
        }
        let r = self.foreign(first, self.p, &mut |c, end| {
            if !f(c, end) {
                c.not_known()
            }
        });
        if let Foreign::Later = r {
            self.p = first;
            return false;
        }
        true
    }
    /// The item at `start` has foreign derives or attributes, from `first` on: calls the macros, up to the first
    /// attribute that is one, and reads what they make with `f`.
    #[cold]
    #[inline(never)]
    pub fn foreign(&mut self, first: u32, start: u32, f: &mut dyn FnMut(&mut Self, u32)) -> Foreign {
        let g = self.g;
        let is_last = g.mac.last.load(Relaxed);
        let end = g.skip_item(start);
        // Comments that say what something is are attributes for a macro.
        let docs = self.hole().x.docs(first, end);
        let docs: Vec<Doc> = docs.into_iter().map(|(before, attribute)| Doc { before, attribute }).collect();
        let held = held(g, first, start, &docs);
        let docs: Vec<Doc> = docs.into_iter().filter(|doc| doc.before > start).collect();
        let mut derives = self.foreign_derives(&held);
        let attribute = match self.attr_macro(&held, &mut derives) {
            Ok(attribute) => attribute,
            Err(CutOut) => {
                self.p = start;
                return Foreign::CutOut;
            }
        };
        let n = attribute.as_ref().map_or(held.len(), |a| a.attribute);
        if let Some(unknown) = derives.unknown.filter(|unknown| unknown.attribute <= n) {
            if !is_last {
                return Foreign::Later;
            }
            let name = g.name(g.tok(unknown.at).payload());
            fail(unknown.at, format!("cannot find {} `{name}` in this scope", unknown.what));
        }
        derives.run.retain(|d| d.attribute < n);
        if !is_last && self.lacks_answers(&derives, attribute.as_ref()) {
            return Foreign::Later;
        }
        // Once its derives have run, an item cannot wait as a whole: they would run again.
        if attribute.is_none() && !derives.run.is_empty() && self.must_wait(start) {
            return Foreign::Later;
        }
        self.run_derives(&held, &derives, &docs, start..end, f);
        let Some(attribute) = attribute else {
            self.p = start;
            return Foreign::Rest(derives.own);
        };
        self.run_attribute(&held, &derives, &docs, attribute, start..end, f);
        self.p = end;
        Foreign::Done
    }
    /// Programs that are macros have an order, see order.rs: only their answers are taken here. Is one of these not
    /// there yet?
    fn lacks_answers(&mut self, derives: &ForeignDerives, attribute: Option<&AttrMacro>) -> bool {
        let x = &self.hole().x;
        let derives = derives.run.iter().map(|d| (d.name, d.mac));
        let mut calls = derives.chain(attribute.map(|a| (a.name, a.mac)));
        !x.calls_foreign && calls.any(|(name, m)| !crate::pm::answered(m, x.place(name)))
    }
    /// Calls the derives of `item`, and reads what they make with `f`.
    fn run_derives(
        &mut self,
        held: &[Held],
        derives: &ForeignDerives,
        docs: &[Doc],
        item: std::ops::Range<u32>,
        f: &mut dyn FnMut(&mut Self, u32),
    ) {
        let g = self.g;
        // The attribute that the last one was in, and what those in it are given: the item with its attributes but for
        // the derives up to this one.
        let mut given: Option<(usize, Vec<u32>)> = None;
        for d in &derives.run {
            if given.as_ref().is_none_or(|(attribute, _)| *attribute != d.attribute) {
                let mut tokens = vec![];
                for (i, a) in held.iter().enumerate() {
                    if i > d.attribute || !a.is_derive(g) {
                        a.write(g, &mut tokens);
                    }
                }
                strip(g, item.start, item.end, docs, &mut tokens);
                given = Some((d.attribute, tokens));
            }
            let (_, tokens) = given.as_ref().unwrap();
            let (first, end) = self.hole().x.foreign(d.mac, d.name, &[], tokens, None);
            self.read(first..end, item.start, f);
        }
    }
    /// Calls macro `a`, which is in front of `item`, and reads what it makes with `f`.
    fn run_attribute(
        &mut self,
        held: &[Held],
        derives: &ForeignDerives,
        docs: &[Doc],
        a: AttrMacro,
        item: std::ops::Range<u32>,
        f: &mut dyn FnMut(&mut Self, u32),
    ) {
        let g = self.g;
        let behind = a.name + 1;
        let args: Vec<u32> = if behind == a.end {
            vec![]
        } else if opens(g.tok(behind)) {
            (behind + 1..behind + g.tok(behind).payload()).collect()
        } else {
            fail(a.path, "key-value macro attributes are not supported")
        };
        let (front, mut tokens) = around_macro(g, held, derives, a.attribute);
        for q in item.clone() {
            docs_at(docs, q).for_each(|doc| tokens.extend(doc.tokens()));
            tokens.push(q);
        }
        let (first, end) = self.hole().x.foreign(a.mac, a.name, &args, &tokens, Some((item.start, &front)));
        // The derives that have run left the attributes that are theirs: `derive_where` has one macro of its name, too.
        let mut before = g.mac.helped(item.start);
        before.extend(derives.run.iter().map(|d| d.mac));
        if !before.is_empty() {
            g.mac.helped.lock().unwrap().push((first, end, before));
        }
        self.read(first..end, item.end, f);
    }

    /// Which of the derives among the attributes `held` are macros?
    fn foreign_derives(&mut self, held: &[Held]) -> ForeignDerives {
        let g = self.g;
        let x = self.expander();
        let mut derives = ForeignDerives { run: vec![], own: Derives::default(), unknown: None };
        for (attribute, a) in held.iter().enumerate() {
            if !a.is_derive(g) || g.tok(a.from + 1).kind() != k::LP || no_plain_derive(g, a.from, a.to) {
                continue;
            }
            let end = a.to - 1;
            let mut next = a.from + 2;
            while next < end {
                let path = next;
                let path_end = (path..end).find(|q| g.tok(*q) == k::COMMA).unwrap_or(end);
                next = path_end + 1;
                if path_end == path || attr::lib_path(g, path, path_end).is_some() {
                    continue;
                }
                let name = name_of_path(g, path, path_end);
                let bit = if name == path {
                    derive_bit(g, g.tok(path).payload())
                } else {
                    None
                };
                // That of the library, as nobody hides it.
                if bit.is_some_and(|b| g.mac.shadow.peek() >> b & 1 == 0)
                    || name == path && g.name(g.tok(path).payload()) == "ConstParamTy"
                {
                    continue;
                }
                match (x.named(path, name), bit) {
                    (Some(mac), _) if mac.native == Native::Derive => {
                        derives.run.push(DeriveCall { attribute, name, mac })
                    }
                    (m, Some(bit)) if m.is_some() || !x.may_import(path) => derives.own.add(bit),
                    _ => match renamed_derive(g, name) {
                        Some(bit) => derives.own.add(bit),
                        None => {
                            derives
                                .unknown
                                .get_or_insert(Unknown { attribute, at: name, what: "derive macro" });
                        }
                    },
                }
            }
        }
        derives
    }
    /// The first of the attributes `held` that is a macro. One that is not known is noted in `derives.unknown`.
    fn attr_macro(&mut self, held: &[Held], derives: &mut ForeignDerives) -> Result<Option<AttrMacro>, CutOut> {
        let g = self.g;
        let x = self.expander();
        for attribute in 0..held.len() {
            match is_macro(g, x, held, attribute, derives) {
                IsMacro::No => {}
                IsMacro::Yes(a) => return Ok(Some(a)),
                IsMacro::Unknown => return Ok(None),
                IsMacro::CutsOut => return Err(CutOut),
            }
        }
        Ok(None)
    }
}
/// An attribute such as `#[test]` takes the item away.
struct CutOut;

/// Is number `attribute` of `held` a macro, as `x` sees it?
fn is_macro(g: &G, x: &X, held: &[Held], attribute: usize, derives: &mut ForeignDerives) -> IsMacro {
    let is_last = g.mac.last.load(Relaxed);
    let Held { from, to, .. } = held[attribute];
    let named = |name: u32| x.named(from, name).filter(|m| m.native == Native::Attribute);
    let found = |name: u32, mac| IsMacro::Yes(AttrMacro { attribute, path: from, name, end: to, mac });
    let unknown = |at: u32| Unknown { attribute, at, what: "attribute" };
    if no_plain_derive(g, from, to) {
        if let Some(mac) = named(from) {
            return found(from, mac);
        }
        if is_last {
            let q = (from..to).find(|q| g.tok(*q) == k::BANG).unwrap();
            crate::fail::syntax(q, "expected one of `(`, `,`, `::`, or `=`, found `!`");
        }
        derives.unknown.get_or_insert(unknown(from));
        return IsMacro::Unknown;
    }
    let is_ident = g.tok(from).kind() == k::IDENT;
    // Of a path that begins with `::` nothing here asks for it.
    let ident = if is_ident { g.name(g.tok(from).payload()) } else { "" };
    if is_ident && matches!(ident, "derive" | "doc" | "link") {
        return IsMacro::No;
    }
    let mut says = Attributes::default();
    attr(g, from, to, &mut says);
    // Before the derive that has it, a helper could also be a macro.
    let helps = |d: &DeriveCall| g.is_helper(d.mac, ident);
    if from + 1 == to
        && derives.run.iter().any(helps)
        && !derives.run.iter().any(|d| d.attribute < attribute && helps(d))
        && named(from).is_some()
    {
        fail(from, format!("`{ident}` is ambiguous: an attribute macro and a derive helper attribute"));
    }
    let name = name_of_path(g, from, to);
    if !says.foreign() {
        if twin(g, from) {
            if named(name).is_some() {
                fail(from, format!("`{ident}` is ambiguous: a macro and a builtin attribute"));
            }
            if !is_last {
                derives.unknown.get_or_insert(unknown(from));
            }
        }
        return IsMacro::No;
    }
    if name == from && (derives.run.iter().any(helps) || g.mac.helped(from).iter().any(|m| g.is_helper(m, ident))) {
        return IsMacro::No;
    }
    let m = x.named(from, name);
    if let Some(mac) = m.filter(|m| m.native == Native::Attribute) {
        return found(name, mac);
    }
    // That of the library.
    if attr::hidden(g, from) && (m.is_some() || !x.may_import(from)) {
        let mut says = Attributes::default();
        attr::plain(g, from, to, ident, &mut says);
        return if says.cut_out() { IsMacro::CutsOut } else { IsMacro::No };
    }
    if derives.unknown.is_none_or(|first| first.attribute > attribute) {
        derives.unknown = Some(unknown(name));
    }
    IsMacro::Unknown
}

/// The attributes at `first..start` that hold, and `docs` in between.
fn held(g: &G, first: u32, start: u32, docs: &[Doc]) -> Vec<Held> {
    fn one(g: &G, from: u32, to: u32, hash: u32, held: &mut Vec<Held>) {
        if g.tok(from) == tok(k::IDENT, s::CFG_ATTR) {
            return each_cfg_attr(g, from, |from, to| one(g, from, to, hash, held));
        }
        if g.tok(from) == tok(k::IDENT, s::CFG) {
            return;
        }
        // `::core::prelude::v1::derive` is the derive from its name on.
        let from = attr::lib_path(g, from, to)
            .filter(|x| g.tok(x.0) == tok(k::IDENT, s::DERIVE) && x.1.starts_with("prelude"))
            .map_or(from, |x| x.0);
        held.push(Held { from, to, hash });
    }
    let note_docs = |q: u32, held: &mut Vec<Held>| {
        held.extend(docs_at(docs, q).map(|doc| {
            let hash = doc.attribute;
            Held { from: hash + 2, to: hash + Doc::LEN - 1, hash }
        }));
    };
    let (mut held, mut p) = (vec![], first);
    while p < start {
        note_docs(p, &mut held);
        let end = p + 1 + g.tok(p + 1).payload();
        one(g, p + 2, end, p, &mut held);
        p = end + 1;
    }
    note_docs(start, &mut held);
    held
}
/// Where the name at the end of the path at `path` is, which ends before `end`.
fn name_of_path(g: &G, path: u32, end: u32) -> u32 {
    let mut q = path + (g.tok(path) == k::PATH) as u32;
    while q + 2 < end && g.tok(q + 1) == k::PATH {
        q += 2;
    }
    q
}
/// What is left of the attributes `held` when number `called` is called, a macro. Derives of the library and `#[test]`
/// have run as well if they come before. Here they go in front of what the macro makes of the item (first result), the
/// others into what it is given (second).
fn around_macro(g: &G, held: &[Held], derives: &ForeignDerives, called: usize) -> (Vec<u32>, Vec<u32>) {
    let (mut front, mut item) = (vec![], vec![]);
    for (i, a) in held.iter().enumerate().filter(|(i, _)| *i != called) {
        let is_test =
            a.from + 1 == a.to && g.tok(a.from).kind() == k::IDENT && g.name(g.tok(a.from).payload()) == "test";
        if i > called || !a.is_derive(g) && !is_test {
            a.write(g, &mut item);
        } else if !derives.run.iter().any(|d| d.attribute == i) {
            a.write(g, &mut front);
        } else {
            without_macros(g, a, derives, &mut front);
        }
    }
    (front, item)
}
/// Writes the `derive(..)` `a` without those that are macros.
fn without_macros(g: &G, a: &Held, derives: &ForeignDerives, o: &mut Vec<u32>) {
    let is_own = |q: &u32| {
        derive_bit(g, g.tok(*q).payload()).is_some()
            && g.tok(*q).kind() == k::IDENT
            && !derives.run.iter().any(|d| d.name == *q)
    };
    let own: Vec<u32> = (a.from + 2..a.to - 1).filter(is_own).collect();
    if own.is_empty() {
        return;
    }
    o.extend([a.hash, a.hash + 1, a.from, a.from + 1]);
    for q in own {
        o.push(q);
        if g.tok(q + 1) == k::COMMA {
            o.push(q + 1);
        }
    }
    o.extend([a.to - 1, a.closing(g)]);
}
/// The tokens at `q..end` of a struct, enum or union without what a `cfg` cuts out, as derives see them.
fn strip(g: &G, mut q: u32, end: u32, docs: &[Doc], o: &mut Vec<u32>) {
    fn one(g: &G, from: u32, to: u32, hash: u32, o: &mut Vec<u32>) {
        if g.tok(from) == tok(k::IDENT, s::CFG_ATTR) {
            return each_cfg_attr(g, from, |from, to| one(g, from, to, hash, o));
        }
        if g.tok(from) == tok(k::IDENT, s::CFG) {
            return;
        }
        o.extend([hash, hash + 1]);
        o.extend(from..to);
        o.push(hash + 1 + g.tok(hash + 1).payload());
    }
    let is_attribute = |q: u32| g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB;
    let write_docs = |q: u32, o: &mut Vec<u32>| docs_at(docs, q).for_each(|doc| o.extend(doc.tokens()));
    while q < end {
        if is_attribute(q) {
            let written = o.len();
            let mut holds = true;
            while q < end && is_attribute(q) {
                write_docs(q, o);
                let to = q + 1 + g.tok(q + 1).payload();
                if g.tok(q + 2) == tok(k::IDENT, s::CFG) && g.tok(q + 3).kind() == k::LP {
                    holds = holds && g.cfg(&mut (q + 4));
                }
                one(g, q + 2, to, q, o);
                q = to + 1;
            }
            if !holds {
                o.truncate(written);
                q = g.skip_field(q, end);
            }
            continue;
        }
        write_docs(q, o);
        o.push(q);
        if opens(g.tok(q)) {
            let close = q + g.tok(q).payload();
            strip(g, q + 1, close, docs, o);
            o.push(close);
            q = close;
        }
        q += 1;
    }
}
