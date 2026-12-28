//! The lint `dead_code`, from the tokens of the program: only read if something asks for it, see lint.rs. Every item
//! has the names that occur in it. From the roots (`main`, what others can see, tests, what `allow` is said of) one
//! gets to all items with a name that occurs in one that is reached. Two items with one name are used together: so an
//! unused one may be missed, but none is reported that is used.
use crate::lex::Token;
use crate::{
    collect,
    glob::*,
    lex::{k, kw, s, tok, UNI},
    lint::{angles, close, cut_out, extent, hollow, open, regions},
    mac,
};

// Nearly all keys are numbers of this program.
type HashMap<K, V> = std::collections::HashMap<K, V, crate::glob::Bh>;
type HashSet<K> = std::collections::HashSet<K, crate::glob::Bh>;

#[path = "olds.rs"]
pub mod olds;
#[path = "public.rs"]
pub mod public;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Macro,
    Fn,
    Struct,
    Enum,
    Union,
    Variant,
    Field,
    Place,
    Const,
    Static,
    Alias,
    Trait,
    Impl,
    Mod,
    Use,
}

/// How a `pub use` names something.
#[derive(Clone, Copy)]
enum Given {
    /// All that is `pub` in it, `m::*`.
    All,
    Itself,
    /// On the way to something else.
    Way,
}

struct Item {
    kind: Kind,
    /// The name, and where it is. For an impl: that of the type.
    name: u32,
    tok: u32,
    /// The item it is a part of or lies in, and the module.
    up: u32,
    module: ModId,
    public: bool,
    root: bool,
    /// The names that occur in it. For a trait, also those of its parts are its names.
    uses: Vec<u32>,
    /// What else it uses, by the places of its names: see `Scan::known`.
    calls: Vec<u32>,
    parts: Vec<u32>,
    /// Of a field or variant: it is only the name of one if what it is a part of is used.
    live: bool,
    /// A type that is only live because `dead_code` is allowed for it: that says nothing of the impls of traits for it.
    idle: bool,
}

/// What a group of tokens is.
#[derive(Clone, Copy, PartialEq)]
enum In {
    Else,
    Fields(u32),
    Places(u32),
    Variants(u32),
    Members(u32),
    Methods(u32),
    Mod,
    Arms,
    Macro,
}

struct Group {
    end: u32,
    what: In,
    owner: u32,
    module: ModId,
}

struct Scan<'a> {
    g: &'a G,
    items: Vec<Item>,
    groups: Vec<Group>,
    /// Up to here the tokens are those of a pattern.
    pattern: u32,
    /// Where the parameters of the last closure end.
    bar: u32,
    /// Fields that are read, of any struct: by name, and by number.
    read: HashSet<u32>,
    /// Where the type is known: the same by name and `Adt::tok`; and of which structs the names at these places are.
    read_of: HashMap<u32, HashSet<u32>>,
    typed: HashMap<u32, Vec<u32>>,
    /// Which fns the names at these places call: by where the names of those are declared.
    known: HashMap<u32, Vec<u32>>,
    /// Structs of which something is taken over with `..`, or that a pattern looks at.
    places: HashSet<((u32, u32), u32)>,
    numbers: HashSet<u32>,
    /// Variants that are named where a value is made.
    made: HashSet<u32>,
    whole: bool,
    /// All names that occur in expressions and patterns.
    named: HashSet<u32>,
    /// Names in a `pub use`, and all that other crates may get at.
    given: HashSet<u32>,
    /// What each `pub use` names, the module it is in, and how: as long as nobody knows whether other crates get there.
    exports: Vec<(u32, u32, Given)>,
    open: HashSet<u32>,
    /// The name `main`.
    main: Option<u32>,
    /// Where paths end, and in which module; see olds.rs.
    paths: Vec<(u32, u32)>,
    with_paths: bool,
}

/// What the lints of this file, public.rs and olds.rs look at, read once for all of them.
pub struct Items<'a>(Scan<'a>);
/// `fields`: names of fields in bodies, by their places, with the `Adt::tok` of the struct they are of. `paths`: also
/// where paths are, for olds.rs. `called`: fns that are called, by the places of their names, and `NONE`
/// for variables.
pub fn items<'a>(g: &'a G, fields: &[(u32, u32)], called: &[(u32, Option<FnId>)], paths: bool) -> Items<'a> {
    Items(scan(g, fields, called, paths))
}
/// The names of what the call of `f` uses, by where they are declared: that of the fn, and the trait it is of. `None`
/// if the items are read elsewhere, as those of an included file: then what counts is the name.
fn declared(g: &G, f: Option<FnId>) -> Option<Vec<u32>> {
    // A variable.
    let Some(f) = f else { return Some(vec![]) };
    if crate::stability::def_at(g, f.def()).is_some_and(|q| q >= crate::X0) {
        return None;
    }
    let fun = &g.fns[f];
    let at = |x: Def| crate::stability::def_at(g, x).filter(|q| g.mine(*q)).map(|q| q + 1);
    if fun.home.is_impl() {
        let im = &g.timpls[fun.home.expect_impl()];
        let t = &g.traits[im.tr];
        let of_trait = (t.f0.run(t.nf)).find(|i| g.fns[*i].of_trait() == Some(im.tr) && g.fns[*i].name == fun.name);
        let used = [at(mkdef(d::TRAIT, im.tr.bits())), of_trait.and_then(|f| at(f.def()))];
        return Some(used.into_iter().flatten().collect());
    }
    let of = fun.of_trait().and_then(|t| at(mkdef(d::TRAIT, t.bits())));
    Some([at(f.def()), of].into_iter().flatten().collect())
}
/// All items of the program.
fn scan<'a>(g: &'a G, fields: &[(u32, u32)], called: &[(u32, Option<FnId>)], paths: bool) -> Scan<'a> {
    let mut typed: HashMap<u32, Vec<u32>> = HashMap::default();
    for (q, adt) in fields {
        let l = typed.entry(*q).or_default();
        if !l.contains(adt) {
            l.push(*adt);
        }
    }
    let mut known: HashMap<u32, Vec<u32>> = HashMap::default();
    let mut of_fn: HashMap<Option<FnId>, Option<Vec<u32>>> = HashMap::default();
    let mut open = vec![];
    for (q, f) in called {
        if let Some(q) = g.given(*q) {
            match of_fn.entry(*f).or_insert_with(|| declared(g, *f)) {
                Some(names) => known.entry(q).or_default().extend(&*names),
                None => open.push(q),
            }
        }
    }
    for q in open {
        known.remove(&q);
    }
    let mut s = Scan {
        g,
        known,
        items: vec![],
        groups: vec![],
        pattern: 0,
        bar: 0,
        read: HashSet::default(),
        places: HashSet::default(),
        typed,
        read_of: HashMap::default(),
        numbers: HashSet::default(),
        made: HashSet::default(),
        whole: false,
        named: HashSet::default(),
        given: HashSet::default(),
        exports: vec![],
        open: HashSet::default(),
        main: g.syms.find("main"),
        paths: vec![],
        with_paths: paths,
    };
    // What lies in no item is always used.
    s.add(Kind::Mod, 0, 0, NONE, NONE);
    s.items[0].root = true;
    for (a, b) in regions(g, false) {
        s.file(a, b);
    }
    s.settle_modules();
    s
}

/// What is dead: where, what, and whether it is only so because this is a program and nobody else can use it.
/// `filled`: names of fields that unions are made by. Last, as it takes the items.
pub fn dead(
    g: &G,
    items: Items,
    library: bool,
    filled: &[(u32, u32)],
    allowed: &dyn Fn(u32) -> bool,
) -> Vec<(u32, String, bool)> {
    // Nobody knows what these make.
    if g.mac.procs.peek() {
        return vec![];
    }
    let mut s = items.0;
    s.open.clear();
    for (name, adt) in filled {
        s.read_of.entry(*name).or_default().insert(*adt);
    }
    s.roots(&|_| false);
    let roots: Vec<bool> = s.items.iter().map(|x| x.root).collect();
    s.roots(allowed);
    let mut found = vec![];
    s.find_open();
    let seeds: Vec<bool> = (0..s.items.len()).map(|i| s.items[i].public && s.seen_outside(i)).collect();
    s.reach(|i| seeds[i]);
    let first = s.report(&seeds);
    let known: HashSet<u32> = first.iter().map(|x| x.at).collect();
    found.extend(together(first).into_iter().map(|(q, m)| (q, m, false)));
    if !library {
        // What `dead_code` is allowed for does not make public what it uses.
        for (x, root) in s.items.iter_mut().zip(roots) {
            (x.live, x.idle, x.root) = (false, false, root);
        }
        s.reach(|_| false);
        let public: HashSet<u32> = s.items.iter().filter(|x| x.public).map(|x| x.tok).collect();
        let mut more = s.report(&vec![false; seeds.len()]);
        more.retain(|x| public.contains(&x.at) && !known.contains(&x.at));
        found.extend(together(more).into_iter().map(|(q, m)| (q, m, true)));
    }
    found
}

/// Something that is dead: where, and how that is said.
struct Dead {
    at: u32,
    what: &'static str,
    name: String,
    how: &'static str,
    /// The struct, variant, enum or impl that it is a part of.
    of: Option<u32>,
}
/// The messages for `dead`, one for all parts of the same.
fn together(dead: Vec<Dead>) -> Vec<(u32, String)> {
    let mut groups: Vec<Vec<Dead>> = vec![];
    let mut of: HashMap<(u32, &str), usize> = HashMap::default();
    for x in dead {
        let group = x.of.map(|of_item| *of.entry((of_item, x.how)).or_insert(groups.len()));
        match group.filter(|i| *i < groups.len()) {
            Some(i) => groups[i].push(x),
            None => groups.push(vec![x]),
        }
    }
    let message = |group: Vec<Dead>| {
        let Dead { at, what, how, .. } = group[0];
        let names: Vec<String> = group.iter().map(|x| format!("`{}`", x.name)).collect();
        let what = if group.iter().all(|x| x.what == what) {
            what
        } else {
            "associated item"
        };
        let text = match &names[..] {
            [name] => format!("{what} {name} is never {how}"),
            [first, second] => format!("{what}s {first} and {second} are never {how}"),
            [.., _] if names.len() > 6 => format!("multiple {what}s are never {how}"),
            [first @ .., last] => format!("{what}s {}, and {last} are never {how}", first.join(", ")),
            [] => String::new(),
        };
        (at, text)
    };
    groups.into_iter().map(message).collect()
}

impl Scan<'_> {
    fn add(&mut self, kind: Kind, name: u32, at: u32, up: u32, module: ModId) -> u32 {
        self.items.push(Item {
            kind,
            name,
            tok: at,
            up,
            module,
            public: false,
            root: false,
            uses: vec![],
            calls: vec![],
            parts: vec![],
            live: false,
            idle: false,
        });
        let i = self.items.len() - 1;
        // In the text or the arguments of a macro it may be anything.
        if self.groups.iter().any(|x| x.what == In::Macro) {
            self.items[i].root = true;
            // Also a name for something else.
            if name != NONE && !matches!(kind, Kind::Place | Kind::Impl) {
                self.items[0].uses.push(name);
                self.made.insert(name);
                self.read.insert(name);
            }
        }
        i as u32
    }
    fn group(&self) -> &Group {
        self.groups.last().unwrap()
    }
    fn push(&mut self, end: u32, what: In, owner: u32, module: ModId) {
        self.groups.push(Group { end, what, owner, module });
    }

    fn file(&mut self, a: u32, b: u32) {
        // The module is known when all files are read; until then it is the place of its `mod x;`.
        let at = self.g.cut(a).map_or(0, |c| self.g.srcpos(c.file.at));
        let module = if at == 0 { 0 } else { NONE - at };
        self.groups.clear();
        self.push(b + 1, In::Mod, 0, module);
        (self.pattern, self.bar) = (0, 0);
        let mut q = a;
        while q < b {
            while self.groups.len() > 1 && self.group().end <= q {
                self.groups.pop();
            }
            q = self.token(q, b).max(q + 1);
        }
    }
    /// Reads the token at `q`. Returns where to go on.
    fn token(&mut self, q: u32, end: u32) -> u32 {
        let g = self.g;
        let (t, n) = (g.tok(q), g.tok(q + 1));
        let (what, owner, module) = {
            let x = self.group();
            (x.what, x.owner, x.module)
        };
        match t.kind() {
            k::HASH if n.kind() == k::LB => {
                // In the arguments of a macro it need not be before an item.
                if what != In::Macro {
                    if let Some(e) = cut_out(g, q, self.group().end) {
                        return e.max(q + 1);
                    }
                }
                return close(g, q + 1) + 1;
            }
            k::HASH if n == k::BANG && g.tok(q + 2).kind() == k::LB => return close(g, q + 2) + 1,
            k::MACID if n == k::BANG => {
                let p = collect::call_group(g, q);
                if g.tok(p).kind() != k::LP && g.tok(p).kind() != k::LB && g.tok(p).kind() != k::LC {
                    return p;
                }
                self.name(t.payload(), q);
                if t.payload() == s::MACRO_RULES
                    && n == k::BANG
                    && g.tok(q + 2).kind() == k::IDENT
                    && collect::item_attr(g, q, "macro_export").is_some()
                {
                    let i = self.add(Kind::Macro, g.tok(q + 2).payload(), q + 2, 0, ModId::TOP);
                    (self.items[i as usize].root, self.items[i as usize].public) = (true, true);
                }
                // What a macro writes may be used anywhere.
                let owner = if t.payload() == s::MACRO_RULES { 0 } else { owner };
                if g.name(t.payload()) == "offset_of" {
                    for i in p..close(g, p) {
                        if g.tok(i).kind() == k::INT {
                            self.numbers.insert(g.tok(i).payload());
                        }
                    }
                }
                self.push(close(g, p), In::Macro, owner, module);
                return p + 1;
            }
            // Such a fn is not there, so that nothing is said of it.
            k::LC if what != In::Macro && hollow(g, q) => {
                self.items[owner as usize].root = true;
                return close(g, q) + 1;
            }
            k::LP | k::LB | k::LC => {
                let e = close(g, q);
                // The parts of a pattern are patterns; a block in one is not looked at closer.
                self.push(e, if what == In::Macro { In::Macro } else { In::Else }, owner, module);
                return q + 1;
            }
            k::STR if what == In::Macro => {
                self.text(t);
                return q + 1;
            }
            k::OR
                if self.pattern <= q
                    && self.bar != q
                    && what != In::Macro
                    && !matches!(g.tok(q - 1).kind(), k::IDENT | k::INT | k::STR | k::RP | k::RB | k::RC) =>
            {
                self.closure(q);
                return q + 1;
            }
            _ => {}
        }
        match what {
            In::Fields(of) if t.kind() == k::IDENT && n == k::COLON => return self.field(q, of),
            In::Places(of) => return self.place(q, of, end),
            In::Variants(of) if t.kind() == k::IDENT => return self.variant(q, of),
            In::Arms if self.pattern <= q && self.arm_begins(q) => self.arm(q),
            _ => {}
        }
        if t == UNI && n.kind() == k::IDENT && g.item_at(q) {
            return self.adt(q, Kind::Union);
        }
        if t.kind() == k::IDENT {
            self.name(t.payload(), q);
            return q + 1;
        }
        if t.kind() == k::INT && g.tok(q - 1) == k::DOT {
            self.reads_number(t.payload(), q);
        }
        // `x.0.1` has the token `0.1`.
        if t.kind() == k::FLOAT && g.tok(q - 1) == k::DOT {
            let numbers: Vec<u32> = g.tok_text(t).split('.').filter_map(|i| i.parse().ok()).collect();
            match self.typed.get(&q) {
                // The body has told of both, in their order.
                Some(l) if l.len() == numbers.len() => {
                    for (i, adt) in numbers.into_iter().zip(l) {
                        self.read_of.entry(i).or_default().insert(*adt);
                    }
                }
                _ => {
                    for i in numbers {
                        self.reads_number(i, q);
                    }
                }
            }
        }
        if t.kind() != k::KW {
            return q + 1;
        }
        match t.payload() {
            s::FN if n.kind() == k::IDENT => self.function(q),
            s::STRUCT if n.kind() == k::IDENT => self.adt(q, Kind::Struct),
            s::ENUM if n.kind() == k::IDENT => self.adt(q, Kind::Enum),
            s::TRAIT if n.kind() == k::IDENT => self.trait_(q),
            s::IMPL if self.is_impl(q) => self.impl_(q),
            s::MOD if n.kind() == k::IDENT => self.module(q),
            s::TYPE if n.kind() == k::IDENT => self.simple(q, q + 1, Kind::Alias),
            s::STATIC if n.kind() == k::IDENT || n == kw(s::MUT) => {
                self.simple(q, q + 1 + (n == kw(s::MUT)) as u32, Kind::Static)
            }
            // Not a parameter of something generic.
            s::CONST
                if !matches!(g.tok(q - 1).kind(), k::LT | k::COMMA)
                    && (n.kind() == k::IDENT || n == kw(s::UNDERSCORE))
                    && g.tok(q + 2) == k::COLON =>
            {
                self.simple(q, q + 1, Kind::Const)
            }
            s::MACRO if n.kind() == k::IDENT => {
                let i = self.item(q, q + 1, Kind::Macro);
                self.items[i as usize].root = true;
                q + 2
            }
            s::USE if g.item_at(q) => self.import(q),
            s::MATCH if what != In::Macro => {
                let mut p = q + 1;
                while !matches!(g.tok(p).kind(), k::LC | k::EOF | k::RC) {
                    p = if matches!(g.tok(p).kind(), k::LP | k::LB) {
                        close(g, p)
                    } else {
                        p
                    } + 1;
                }
                self.head(q + 1, p, end);
                if g.tok(p).kind() != k::LC {
                    return p;
                }
                self.push(close(g, p), In::Arms, owner, module);
                p + 1
            }
            s::SELFTY => {
                // Which type that is says the impl around it.
                let of = self
                    .groups
                    .iter()
                    .rev()
                    .map(|x| &self.items[x.owner as usize])
                    .find(|x| x.kind == Kind::Impl)
                    .map(|x| x.name);
                if let Some(of) = of {
                    self.shape(of, q);
                }
                q + 1
            }
            s::LET => {
                self.pattern = self.pattern_end(q + 1);
                q + 1
            }
            s::FOR if n.kind() != k::LT => {
                self.pattern = self.until(q + 1, |t| t == kw(s::IN) || t.kind() == k::LC);
                q + 1
            }
            _ => q + 1,
        }
    }
    /// Reads `a..b` on its own.
    fn head(&mut self, a: u32, b: u32, end: u32) {
        let depth = self.groups.len();
        let mut q = a;
        while q < b {
            while self.groups.len() > depth && self.group().end <= q {
                self.groups.pop();
            }
            q = self.token(q, end).max(q + 1);
        }
        self.groups.truncate(depth);
    }
    /// The first token from `q` on, outside of brackets, that ends something; or `;`.
    fn until(&self, mut q: u32, ends: impl Fn(u32) -> bool) -> u32 {
        loop {
            let t = self.g.tok(q);
            if ends(t) || matches!(t.kind(), k::SEMI | k::EOF | k::RP | k::RB | k::RC) {
                return q;
            }
            if matches!(t.kind(), k::LP | k::LB | k::LC) {
                q = close(self.g, q);
            }
            q += 1;
        }
    }
    fn pattern_end(&self, q: u32) -> u32 {
        self.until(q, |t| t.kind() == k::EQ || t == k::COLON)
    }
    /// Is a pattern due at `q`, in the body of a `match`?
    fn arm_begins(&self, q: u32) -> bool {
        let g = self.g;
        matches!(g.tok(q - 1).kind(), k::LC | k::COMMA | k::RB | k::RC)
            && g.tok(self.until(q, |t| t == k::FATARROW || t == k::COMMA)) == k::FATARROW
    }
    fn arm(&mut self, q: u32) {
        self.pattern = self.until(q, |t| t == k::FATARROW || t == kw(s::IF));
    }
    /// The parameters of a closure are patterns.
    fn closure(&mut self, q: u32) {
        self.bar = self.until(q + 1, |t| t == k::OR);
        self.pattern = self.until(q + 1, |t| t == k::OR || t == k::COLON);
    }

    /// Is the occurrence at `q` in a pattern?
    fn in_pattern(&self, q: u32) -> bool {
        q < self.pattern
    }
    /// The name `n` occurs at `q`.
    fn name(&mut self, n: u32, q: u32) {
        let g = self.g;
        let owner = self.group().owner as usize;
        // What a macro of the program does with a name nobody knows here.
        let known = self
            .known
            .get(&q)
            .filter(|_| self.group().what != In::Macro || self.in_plain_macro());
        match known.cloned() {
            Some(l) => self.items[owner].calls.extend(l),
            None if self.of_field(q) => {}
            None => self.items[owner].uses.push(n),
        }
        if g.tok(q).kind() == k::MACID && matches!(g.name(n), "write" | "writeln") {
            if let Some(f) = g.syms.find("write_fmt") {
                self.items[owner].uses.push(f);
            }
        }
        self.named.insert(n);
        if self.with_paths {
            self.note_path(q);
        }
        let (prev, next) = (g.tok(q - 1), g.tok(q + 1));
        let (macro_, pattern) = (self.group().what == In::Macro, self.in_pattern(q));
        if macro_ || !pattern {
            self.made.insert(n);
        }
        if prev == k::DOT {
            // Also in `x.f = 1`, as in rustc.
            self.reads(n, q);
        } else if macro_ && prev.kind() != k::PATH {
            self.reads(n, q);
        } else if pattern
            && g.tok(self.group().end).kind() == k::RC // and no parameter of a fn
            && matches!(prev.kind(), k::LC | k::COMMA | k::KW | k::RB)
            && !(next == k::COLON && g.tok(q + 2) == kw(s::UNDERSCORE)
                && matches!(g.tok(q + 3).kind(), k::COMMA | k::RC))
        {
            self.read.insert(n);
        }
        self.shape(n, q);
    }
    /// Is the name at `q` that of a field, `x.f` or `f: x`, and so of no item?
    fn of_field(&self, q: u32) -> bool {
        let g = self.g;
        let (prev, next) = (g.tok(q - 1), g.tok(q + 1));
        if prev == k::DOT {
            return !matches!(next, k::PATH) && next.kind() != k::LP;
        }
        self.group().what != In::Macro && next == k::COLON && matches!(prev.kind(), k::LC | k::COMMA)
    }
    /// The field `n` is read at `q`: that of a struct, or if a body does not say which, of any.
    fn reads(&mut self, n: u32, q: u32) {
        match self.typed.get(&q) {
            Some(l) => self.read_of.entry(n).or_default().extend(l),
            None => {
                self.read.insert(n);
            }
        }
    }
    /// The same for the field `i` of a tuple or a struct like one.
    fn reads_number(&mut self, i: u32, q: u32) {
        match self.typed.get(&q) {
            Some(l) => self.read_of.entry(i).or_default().extend(l),
            None => {
                self.numbers.insert(i);
            }
        }
    }
    /// Is the field `x` of the struct or union `up` read somewhere?
    fn is_read(&self, x: &Item, up: &Item) -> bool {
        self.read.contains(&x.name) || self.is_read_of(x, up)
    }
    /// Does a body read it that says of which struct it is?
    fn is_read_of(&self, x: &Item, up: &Item) -> bool {
        let g = self.g;
        // `Adt::tok` is behind the name and the parameters.
        let of = |adt: u32| {
            up.kind != Kind::Variant
                && adt > up.tok
                && (up.tok + 1..adt).all(|q| !matches!(g.tok(q).kind(), k::SEMI | k::RC))
        };
        self.read_of.get(&x.name).is_some_and(|l| l.iter().any(|adt| of(*adt)))
    }
    /// What the group behind the type or variant `n` at `q` says of its fields.
    fn shape(&mut self, n: u32, q: u32) {
        let (next, macro_, pattern) = (self.g.tok(q + 1).kind(), self.group().what == In::Macro, self.in_pattern(q));
        if next == k::LP && (pattern || macro_) {
            self.look(self.named(n, q), q + 1);
        }
        if next == k::LC && (pattern || macro_) {
            self.look_by_number(self.named(n, q), q + 1);
        }
        if next == k::LC && !pattern {
            self.taken_over(q + 1);
        }
    }
    /// The name `n` at `q`, and what is before it in its path, or `NONE`.
    fn named(&self, n: u32, q: u32) -> (u32, u32) {
        (n, self.path_before(q).unwrap_or(NONE))
    }
    /// The pattern `n(..)`: which places does it look at?
    fn look(&mut self, n: (u32, u32), at: u32) {
        let g = self.g;
        let (mut q, e, mut i) = (at + 1, close(g, at), 0);
        while q < e {
            if g.tok(q) == k::DOT2 {
                // How many are left out is not known here.
                let more = q + 2 < e;
                for i in if more { i..32 } else { 0..0 } {
                    self.places.insert((n, i));
                }
                return;
            }
            let z = self.until(q, |t| t == k::COMMA);
            if !(z == q + 1 && g.tok(q) == kw(s::UNDERSCORE)) {
                self.places.insert((n, i));
            }
            (q, i) = (z + 1, i + 1);
        }
    }
    /// The same for `n { 0: x }`.
    fn look_by_number(&mut self, n: (u32, u32), at: u32) {
        let g = self.g;
        let (mut q, e) = (at + 1, close(g, at));
        while q < e {
            let ignored = g.tok(q + 2) == kw(s::UNDERSCORE) && q + 3 >= self.until(q, |t| t == k::COMMA);
            if g.tok(q).kind() == k::INT && g.tok(q + 1) == k::COLON && !ignored {
                self.places.insert((n, g.tok(q).payload()));
            }
            q = self.until(q, |t| t == k::COMMA) + 1;
        }
    }
    /// `S { a: 1, ..x }` reads fields without naming them.
    fn taken_over(&mut self, at: u32) {
        let (mut q, e) = (at + 1, close(self.g, at));
        while q < e {
            if self.g.tok(q) == k::DOT2 && self.g.tok(q + 1).kind() != k::RC {
                self.whole = true;
                return;
            }
            q = self.until(q, |t| t == k::COMMA) + 1;
        }
    }
    /// What `{x}` names in a text that a macro reads.
    fn text(&mut self, t: u32) {
        let g = self.g;
        let b = crate::lex::str_bytes(g.lit(t.payload()), 0);
        for (i, _) in b.iter().enumerate().filter(|x| *x.1 == b'{') {
            let n = b[i + 1..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_')
                .count();
            let Some(sym) = std::str::from_utf8(&b[i + 1..i + 1 + n])
                .ok()
                .filter(|x| !x.is_empty())
                .and_then(|x| g.syms.find(x))
            else {
                continue;
            };
            let owner = self.group().owner as usize;
            self.items[owner].uses.push(sym);
        }
    }

    /// An item whose keyword is at `q` and whose name is at `at`.
    fn item(&mut self, q: u32, at: u32, kind: Kind) -> u32 {
        let g = self.g;
        let (owner, module) = {
            let x = self.group();
            (x.owner, x.module)
        };
        let i = self.add(kind, g.tok(at).payload(), at, owner, module);
        let public = self.visible(q);
        let x = &mut self.items[i as usize];
        x.public = public;
        i
    }
    /// Is `pub` before the item whose keyword is at `q`?
    fn visible(&self, mut q: u32) -> bool {
        let g = self.g;
        while matches!(g.tok(q - 1).kind(), k::STR)
            || g.tok(q - 1).kind() == k::KW
                && matches!(g.tok(q - 1).payload(), s::UNSAFE | s::CONST | s::ASYNC | s::EXTERN)
            || g.tok(q - 1) == crate::lex::GENI
        {
            q -= 1;
        }
        g.tok(q - 1) == kw(s::PUB)
    }
    /// The end of the item at `q`, whose body is read as `what`.
    fn enter(&mut self, q: u32, i: u32, what: In) -> u32 {
        let g = self.g;
        let module = self.group().module;
        self.push(extent(g, q, self.group().end), In::Else, i, module);
        // Up to its body, the head is a part of the item.
        if what != In::Else {
            let mut p = q;
            while !matches!(g.tok(p).kind(), k::LC | k::SEMI | k::EOF)
                && !(matches!(what, In::Places(_)) && g.tok(p).kind() == k::LP)
            {
                p += 1;
            }
            self.head(q, p, u32::MAX);
            if matches!(g.tok(p).kind(), k::LC | k::LP) {
                self.push(close(g, p), what, i, module);
                return p + 1;
            }
            return p;
        }
        q
    }
    fn function(&mut self, q: u32) -> u32 {
        let g = self.g;
        let (up, what) = (self.group().owner, self.group().what);
        // Parts of a trait or of the impl of one are used with it.
        if matches!(what, In::Members(_)) {
            self.items[up as usize].parts.push(g.tok(q + 1).payload());
            self.member(q, q + 1, Kind::Fn);
            let module = self.group().module;
            self.push(extent(g, q, self.group().end), In::Else, up, module);
        } else {
            let i = self.item(q, q + 1, Kind::Fn);
            self.enter(q, i, In::Else);
        }
        // The patterns before the types of the parameters.
        let list = if g.tok(q + 2) == k::LT { angles(g, q + 2) } else { q + 2 };
        if g.tok(list).kind() == k::LP {
            let (mut p, e) = (list + 1, close(g, list));
            while p < e {
                self.pattern = self.until(p, |t| t == k::COLON || t == k::COMMA);
                // A plain name uses nothing, and is no field behind the comma before it.
                let name = if g.tok(p) == kw(s::MUT) { p + 1 } else { p };
                if name + 1 != self.pattern || g.tok(name).kind() != k::IDENT {
                    self.head(p, self.pattern, u32::MAX);
                }
                p = g.skip_field(p, e);
            }
        }
        q + 2
    }
    /// A fn or constant of a trait, or of an impl of one: what is in it is used with that.
    fn member(&mut self, q: u32, at: u32, kind: Kind) {
        let up = self.group().owner;
        if self.items[up as usize].kind == Kind::Trait {
            let i = self.item(q, at, kind);
            self.items[i as usize].public = self.items[up as usize].public;
        }
    }
    fn adt(&mut self, q: u32, kind: Kind) -> u32 {
        let g = self.g;
        let i = self.item(q, q + 1, kind);
        let mut p = if g.tok(q + 2) == k::LT { angles(g, q + 2) } else { q + 2 };
        let bounds = g.tok(p) == kw(s::WHERE);
        while !matches!(g.tok(p).kind(), k::LC | k::SEMI | k::EOF) && (bounds || g.tok(p).kind() != k::LP) {
            p = if matches!(g.tok(p).kind(), k::LP | k::LB) {
                close(g, p)
            } else {
                p
            } + 1;
        }
        let what = if kind == Kind::Enum {
            In::Variants(i)
        } else if g.tok(p).kind() == k::LP && g.tok(q + 2) != kw(s::WHERE) {
            In::Places(i)
        } else {
            In::Fields(i)
        };
        self.enter(q + 2, i, what)
    }
    fn trait_(&mut self, q: u32) -> u32 {
        let i = self.item(q, q + 1, Kind::Trait);
        self.enter(q + 2, i, In::Members(i))
    }
    fn is_impl(&self, q: u32) -> bool {
        let mut a = q;
        while self.g.tok(a - 1) == kw(s::UNSAFE) || self.g.tok(a - 1) == kw(s::CONST) {
            a -= 1;
        }
        self.g.item_at(q) && matches!(self.g.tok(a - 1).kind(), k::SEMI | k::LC | k::RC | k::RB | k::EOF | k::NTC)
    }
    fn impl_(&mut self, q: u32) -> u32 {
        let g = self.g;
        let start = if g.tok(q + 1) == k::LT { angles(g, q + 1) } else { q + 1 };
        let mut brace = self.until(start, |t| t.kind() == k::LC);
        // `Tr<{ N }>`
        while g.tok(brace).kind() == k::LC
            && matches!(g.tok(brace - 1).kind(), k::LT | k::COMMA)
            && matches!(g.tok(close(g, brace) + 1).kind(), k::COMMA | k::GT | k::SHR)
        {
            brace = self.until(close(g, brace) + 1, |t| t.kind() == k::LC);
        }
        // `impl Tr for S`, but `for<'a>` is a part of a type.
        let mut of = 0;
        let mut p = start;
        while p < brace {
            if g.tok(p) == kw(s::FOR) && g.tok(p + 1) != k::LT {
                of = p;
            }
            if g.tok(p) == kw(s::WHERE) {
                break;
            }
            if matches!(g.tok(p).kind(), k::LP | k::LB) {
                p = close(g, p);
            }
            p += 1;
        }
        let ty = self.last_name(if of != 0 { of + 1 } else { start });
        let i = self.add(Kind::Impl, ty, q, self.group().owner, self.group().module);
        if of != 0 {
            let tr = self.last_name(start + (g.tok(start) == k::BANG) as u32);
            self.items[i as usize].parts.push(tr);
        }
        if g.tok(brace).kind() != k::LC {
            return brace;
        }
        let module = self.group().module;
        // What stands in the head is used with it, but the type and the trait themselves are not.
        for p in q + 1..brace {
            let n = g.tok(p).payload();
            if g.tok(p).kind() != k::IDENT {
                continue;
            }
            self.made.insert(n);
            self.note_path(p);
            if n != ty && !self.items[i as usize].parts.contains(&n) {
                self.items[i as usize].uses.push(n);
            }
        }
        self.push(close(g, brace), if of != 0 { In::Members(i) } else { In::Methods(i) }, i, module);
        brace + 1
    }
    /// The last name of the path at `q`, or `NONE` if there is something else.
    fn last_name(&self, mut q: u32) -> u32 {
        let g = self.g;
        while matches!(g.tok(q).kind(), k::AND | k::LIFE | k::PATH)
            || matches!(g.tok(q), x if x == kw(s::MUT) || x == kw(s::DYN) || x == kw(s::CRATE) || x == kw(s::SELF)
                || x == kw(s::SUPER))
        {
            q += 1;
        }
        if g.tok(q).kind() != k::IDENT {
            return NONE;
        }
        while g.tok(q + 1) == k::PATH && g.tok(q + 2).kind() == k::IDENT {
            q += 2;
        }
        g.tok(q).payload()
    }
    fn module(&mut self, q: u32) -> u32 {
        let i = self.item(q, q + 1, Kind::Mod);
        // Its tokens are in no item.
        if self.g.tok(q + 2).kind() != k::LC {
            return q + 2;
        }
        self.push(close(self.g, q + 2), In::Mod, 0, i);
        q + 3
    }
    fn simple(&mut self, q: u32, at: u32, kind: Kind) -> u32 {
        let g = self.g;
        let up = self.group().owner;
        if matches!(self.group().what, In::Members(_)) {
            self.items[up as usize].parts.push(g.tok(at).payload());
            if kind == Kind::Const {
                self.member(q, at, kind);
            }
            return at + 1;
        }
        let i = self.item(q, at, kind);
        self.enter(q, i, In::Else);
        at + 1
    }
    /// A `use` is an item like others, which has the names that it gives.
    fn import(&mut self, q: u32) -> u32 {
        let g = self.g;
        let e = self.until(q, |_| false);
        let public = self.visible(q);
        let mut renamed = vec![];
        let root = self.group().what == In::Mod && self.group().module == ModId::TOP;
        for p in q + 1..e {
            let (t, n) = (g.tok(p), g.tok(p + 1));
            // The `main` of a program may come from elsewhere.
            if root && self.main.is_some_and(|m| t == tok(k::IDENT, m) || t == k::STAR) {
                let old = if g.tok(p - 1) == kw(s::AS) {
                    g.tok(p - 2).payload()
                } else {
                    self.main.unwrap()
                };
                self.items[0].uses.push(old);
            }
            if t == k::STAR && public {
                self.everything(p);
            }
            // The variants of an enum.
            if t == k::STAR {
                if let Some(n) = self.path_before(p) {
                    let owner = self.group().owner as usize;
                    self.items[owner].uses.push(n);
                }
            }
            if t.kind() != k::IDENT {
                continue;
            }
            if n == kw(s::AS) && g.tok(p + 2).kind() == k::IDENT {
                renamed.push((g.tok(p + 2).payload(), t.payload()));
            }
            // `use Enum::Variant` alone does not use the enum, but then each use of the variant does.
            if n != kw(s::AS)
                && g.tok(p - 1) == k::PATH
                && g.tok(p - 2).kind() == k::IDENT
                && g.name(g.tok(p - 2).payload()).starts_with(char::is_uppercase)
            {
                renamed.push((t.payload(), g.tok(p - 2).payload()));
            }
            if public {
                // `pub use m::X` gives `X` and not all of `m`, but for `m::{self, X}`.
                let (list, is_way) = (p + 2, n == k::PATH);
                let itself = || g.tok(list).kind() == k::LC && (list..close(g, list)).any(|i| g.tok(i) == kw(s::SELF));
                let how = if is_way && !itself() { Given::Way } else { Given::Itself };
                self.exports.push((t.payload(), self.group().module, how));
            }
        }
        for (new, old) in renamed {
            let i = self.item(q, q, Kind::Use);
            let x = &mut self.items[i as usize];
            x.name = new;
            x.uses.push(old);
        }
        e
    }
    fn path_before(&self, p: u32) -> Option<u32> {
        (self.g.tok(p - 1) == k::PATH && self.g.tok(p - 2).kind() == k::IDENT).then(|| self.g.tok(p - 2).payload())
    }
    /// `pub use m::*`: all that is public in `m`, or in any module of that name.
    fn everything(&mut self, p: u32) {
        if let Some(n) = self.path_before(p) {
            self.exports.push((n, self.group().module, Given::All));
        }
    }

    fn field(&mut self, q: u32, of: u32) -> u32 {
        let g = self.g;
        self.part(q, of, Kind::Field, g.tok(q).payload());
        // A `PhantomData` holds nothing to read.
        if (q + 2..self.until(q + 2, |t| t == k::COMMA || t == k::LT))
            .any(|i| g.tok(i).kind() == k::IDENT && g.name(g.tok(i).payload()) == "PhantomData")
        {
            self.read.insert(g.tok(q).payload());
        }
        q + 2
    }
    /// Is the name at `q` that of a type parameter in the list between `a` and `b`?
    fn is_parameter(&self, q: u32, a: u32, b: u32) -> bool {
        let g = self.g;
        g.tok(q).kind() == k::IDENT
            && g.tok(q - 1) != k::PATH
            && (a..b).any(|i| g.tok(i) == g.tok(q) && matches!(g.tok(i - 1), k::LT | k::COMMA))
    }
    fn part(&mut self, q: u32, of: u32, kind: Kind, name: u32) -> u32 {
        let module = self.group().module;
        let i = self.add(kind, name, q, of, module);
        // All of an enum can be seen where it can.
        self.items[i as usize].public =
            kind == Kind::Variant || self.items[of as usize].kind == Kind::Variant || self.visible(q);
        i
    }
    /// The next field of a tuple struct or variant.
    fn place(&mut self, q: u32, of: u32, _end: u32) -> u32 {
        let g = self.g;
        // The end of a tuple with a comma before it, `S((u8,),)`, is no place.
        if matches!(g.tok(q).kind(), k::RP | k::RB) {
            return q + 1;
        }
        let first = self.group().end;
        let from = open(g, first);
        if q != from + 1 && g.tok(q - 1) != k::COMMA && g.tok(q - 1).kind() != k::RB {
            if g.tok(q).kind() == k::IDENT {
                self.name(g.tok(q).payload(), q);
            }
            return q + 1;
        }
        let n = self.items[of as usize..]
            .iter()
            .filter(|x| x.kind == Kind::Place && x.up == of)
            .count() as u32;
        let mut p = q;
        while g.tok(p) == kw(s::PUB)
            || g.tok(p).kind() == k::LP
                && g.tok(p - 1) == kw(s::PUB)
                && matches!(g.tok(p + 1), x if x == kw(s::CRATE) || x == kw(s::SUPER) || x == kw(s::IN)
                    || x == kw(s::SELF))
        {
            p = if g.tok(p).kind() == k::LP { close(g, p) } else { p } + 1;
        }
        // `()`, `PhantomData` and `PhantomPinned` hold nothing.
        let of_tok = self.items[of as usize].tok;
        let end = self.until(p, |t| t == k::COMMA);
        let nothing = g.tok(p).kind() == k::LP && g.tok(p + 1).kind() == k::RP
            || (p..self.until(p, |t| t == k::COMMA || t == k::LT) + 1).any(|i| matches!(g.name_at(i),
                Some("PhantomData" | "PhantomPinned")))
            // A parameter of the struct may stand for such a type.
            // What it is made of may have no size, too.
            || !matches!(g.tok(p).kind(), k::AND | k::STAR) && !matches!(g.name_at(p), Some("Vec" | "Box"))
                && (p..end).any(|q| self.is_parameter(q, of_tok, from))
            // Of a pointer to one without a size the layout is open, and rustc says nothing.
            || (of_tok..from).any(|i| {
                let relaxed = g.tok(i) == k::COLON && g.tok(i + 1) == crate::lex::odd::QUEST;
                relaxed && (p..end).any(|q| g.tok(q) == g.tok(i - 1))
            });
        let i = self.part(p, of, Kind::Place, n);
        self.items[i as usize].public |= p > q && g.tok(p - 1) == kw(s::PUB);
        if nothing {
            self.places.insert(((self.items[of as usize].name, NONE), n));
        }
        // The type itself is read with the next tokens.
        let e = self.until_type(p);
        self.head_of_type(p, e);
        for q in p..e {
            self.note_path(q);
        }
        e
    }
    /// The `,` behind the type at `p`, or what closes the group.
    fn until_type(&self, mut p: u32) -> u32 {
        loop {
            let t = self.g.tok(p);
            match t.kind() {
                k::LT => {
                    p = angles(self.g, p);
                    continue;
                }
                k::COMMA => return p + 1,
                k::RP | k::EOF => return p,
                k::LP | k::LB | k::LC => p = close(self.g, p),
                _ => {}
            }
            p += 1;
        }
    }
    fn head_of_type(&mut self, a: u32, b: u32) {
        for q in a..b {
            if self.g.tok(q).kind() == k::IDENT {
                let owner = self.group().owner as usize;
                self.items[owner].uses.push(self.g.tok(q).payload());
            }
        }
    }
    fn variant(&mut self, q: u32, of: u32) -> u32 {
        let g = self.g;
        let i = self.part(q, of, Kind::Variant, g.tok(q).payload());
        let module = self.group().module;
        let default = collect::item_attr(g, q, "default").is_some();
        if default {
            self.items[i as usize].root = true;
        }
        let n = g.tok(q + 1).kind();
        if n == k::LC || n == k::LP {
            // Its types are used with the enum.
            let e = close(g, q + 1);
            self.push(e, if n == k::LC { In::Fields(i) } else { In::Places(i) }, of, module);
            return q + 2;
        }
        let e = self.until(q + 1, |t| t == k::COMMA);
        // The names in its value are no variants.
        self.push(e, In::Else, of, module);
        self.head(q + 1, e, u32::MAX);
        self.groups.pop();
        e
    }

    /// Modules in other files are found by the place of their name.
    fn settle_modules(&mut self) {
        let by: HashMap<u32, u32> = self
            .items
            .iter()
            .enumerate()
            .filter(|x| x.1.kind == Kind::Mod)
            .map(|(i, x)| (x.tok, i as u32))
            .collect();
        let settle = |m: &mut u32| {
            if *m != NONE && *m > NONE / 2 {
                *m = by.get(&(NONE - *m)).copied().unwrap_or(0);
            }
        };
        for x in &mut self.items {
            settle(&mut x.module);
        }
        for x in &mut self.paths {
            settle(&mut x.1);
        }
        for x in &mut self.exports {
            settle(&mut x.1);
        }
        self.settle_exports();
    }
    /// A `pub use` gives something to other crates if they can get to its module, which one in another module may give.
    fn settle_exports(&mut self) {
        let mut left = std::mem::take(&mut self.exports);
        loop {
            let before = left.len();
            for (name, module, how) in std::mem::take(&mut left) {
                if !self.outside(module) {
                    left.push((name, module, how));
                    continue;
                }
                self.items[0].uses.push(name);
                match how {
                    Given::All => self.items[0].parts.push(name),
                    Given::Itself => {
                        self.made.insert(name);
                        self.given.insert(name);
                    }
                    Given::Way => {}
                }
            }
            if left.len() == before {
                return;
            }
        }
    }
    /// Can other crates name item `i`, if it is `pub`?
    fn seen_outside(&self, i: usize) -> bool {
        let x = &self.items[i];
        if matches!(x.kind, Kind::Field | Kind::Place | Kind::Variant)
            || x.up != 0 && matches!(self.items[x.up as usize].kind, Kind::Impl | Kind::Trait)
        {
            if self.items[x.up as usize].kind != Kind::Impl {
                return self.items[x.up as usize].public && self.seen_outside(x.up as usize);
            }
            // Several may have the name, in other modules or in the arguments of macros.
            let name = self.items[x.up as usize].name;
            let mut types = self
                .items
                .iter()
                .enumerate()
                .filter(|y| {
                    y.1.name == name && matches!(y.1.kind, Kind::Struct | Kind::Enum | Kind::Union | Kind::Trait)
                })
                .peekable();
            return types.peek().is_none() || types.any(|y| y.1.public && self.seen_outside(y.0));
        }
        if x.up != 0 {
            return false;
        }
        self.outside(x.module) || self.open.contains(&x.name)
    }
    /// Finds what other crates can get from a `pub use` or a public item that names it.
    fn find_open(&mut self) {
        self.open.extend(&self.given);
        loop {
            let before = self.open.len();
            for x in &self.items {
                if x.public
                    && x.up == 0
                    && x.kind != Kind::Mod
                    && (self.open.contains(&x.name) || self.outside(x.module))
                {
                    self.open.extend(&x.uses);
                }
            }
            if self.open.len() == before {
                return;
            }
        }
    }
    /// Can other crates name what is in module `m`?
    fn outside(&self, mut m: ModId) -> bool {
        while m != ModId::TOP && m != NONE {
            let y = &self.items[m as usize];
            // Everything in it is given on.
            if self.items[0].parts.contains(&y.name) || self.given.contains(&y.name) {
                return true;
            }
            if !y.public {
                return false;
            }
            m = y.module;
        }
        true
    }
    fn roots(&mut self, allowed: &dyn Fn(u32) -> bool) {
        let g = self.g;
        for i in 1..self.items.len() {
            let x = &self.items[i];
            let n = if matches!(x.name, NONE) {
                ""
            } else if x.kind == Kind::Place {
                ""
            } else {
                g.name(x.name)
            };
            let main = x.kind == Kind::Fn && x.module == ModId::TOP && n == "main" && x.up == 0;
            // What is in a fn that is `_` is quiet with it.
            let inside = x.up != 0
                && self.items[x.up as usize].kind == Kind::Fn
                && g.name(self.items[x.up as usize].name).starts_with('_');
            let quiet = inside
                || n.starts_with('_') && !n.is_empty()
                || matches!(x.kind, Kind::Const) && x.name == s::UNDERSCORE;
            let whole = matches!(
                x.kind,
                Kind::Struct
                    | Kind::Union
                    | Kind::Enum
                    | Kind::Variant
                    | Kind::Fn
                    | Kind::Static
                    | Kind::Const
                    | Kind::Trait
            ) && self.marked(i);
            let used = x.root || main || quiet || whole;
            let only_allowed = !used && !matches!(x.kind, Kind::Impl | Kind::Use | Kind::Mod) && allowed(x.tok);
            let x = &mut self.items[i];
            x.root = used || only_allowed;
            x.idle = only_allowed && matches!(x.kind, Kind::Struct | Kind::Enum | Kind::Union);
        }
    }
    /// Does an attribute say that something else uses it?
    fn marked(&self, i: usize) -> bool {
        let g = self.g;
        let x = &self.items[i];
        let mut q = x.tok;
        if x.kind != Kind::Variant {
            q -= 1;
            if g.tok(q) == kw(s::MUT) {
                q -= 1;
            }
        }
        [
            "no_mangle",
            "export_name",
            "used",
            "test",
            "bench",
            "panic_handler",
            "global_allocator",
            "lang",
            "proc_macro",
            "proc_macro_derive",
            "proc_macro_attribute",
            "rustc_main",
            "unsafe",
            "start",
            "link_section",
        ]
        .iter()
        .any(|n| collect::item_attr_path(g, q, n).is_some())
    }
    /// Are all fields of item `i` read by what `derive` makes, or by others that know how it lies in memory?
    fn all_read(&self, i: u32) -> bool {
        let g = self.g;
        let x = &self.items[i as usize];
        if x.kind == Kind::Variant {
            return self.all_read(x.up);
        }
        let names = |n: &str| {
            collect::item_attr_path(g, x.tok - 1, n).map_or(vec![], |(a, e)| {
                (a + 1..e)
                    .filter(|q| matches!(g.tok(*q).kind(), k::IDENT | k::MACID) && g.tok(*q + 1) != k::PATH)
                    .map(|q| g.name(g.tok(q).payload()))
                    .collect()
            })
        };
        names("derive")
            .iter()
            .any(|n| !matches!(*n, "Clone" | "Copy" | "Debug" | "Default" | "Eq"))
            || names("repr").iter().any(|n| matches!(*n, "C" | "simd" | "transparent"))
    }

    /// Marks all that is used from the roots, and from those that `seed` names.
    fn reach(&mut self, seed: impl Fn(usize) -> bool) {
        let mut by: HashMap<u32, Vec<u32>> = HashMap::default();
        for (i, x) in self.items.iter().enumerate() {
            if matches!(x.kind, Kind::Field | Kind::Place | Kind::Variant | Kind::Mod) && i != 0 {
                continue;
            }
            if x.kind != Kind::Impl {
                by.entry(x.name).or_default().push(i as u32);
            }
            if x.kind == Kind::Trait {
                for n in &x.parts {
                    by.entry(*n).or_default().push(i as u32);
                }
            }
        }
        let at: HashMap<u32, u32> = self.items.iter().enumerate().map(|(i, x)| (x.tok, i as u32)).collect();
        let one = |s: &Self, i: u32| {
            let x = &s.items[i as usize];
            x.live
                || x.kind == Kind::Alias
                    && x.uses
                        .iter()
                        .any(|n| by.get(n).is_some_and(|l| l.iter().any(|j| s.items[*j as usize].live)))
        };
        let known = |s: &Self, n: u32, tr: bool| {
            by.get(&n).is_none_or(|l| {
                let mut l = l
                    .iter()
                    .filter(|i| {
                        (s.items[**i as usize].kind == Kind::Trait) == tr
                            && !matches!(s.items[**i as usize].kind, Kind::Fn | Kind::Const | Kind::Static)
                    })
                    .peekable();
                l.peek().is_none() || l.any(|i| one(s, *i) && !s.items[*i as usize].idle)
            })
        };
        let mut todo: Vec<u32> = (0..self.items.len() as u32)
            .filter(|i| self.items[*i as usize].root || seed(*i as usize))
            .collect();
        loop {
            while let Some(i) = todo.pop() {
                let x = &mut self.items[i as usize];
                if std::mem::replace(&mut x.live, true) {
                    continue;
                }
                let uses = std::mem::take(&mut self.items[i as usize].uses);
                let calls = self.items[i as usize].calls.clone();
                let called = calls.iter().filter_map(|q| at.get(q));
                for j in uses.iter().filter_map(|n| by.get(n)).flatten().chain(called) {
                    let y = &mut self.items[*j as usize];
                    y.idle = false;
                    if !y.live {
                        todo.push(*j);
                    }
                }
                self.items[i as usize].uses = uses;
            }
            // An impl is used if the type is and the trait is, as far as they are of this crate.
            for i in 0..self.items.len() {
                let x = &self.items[i];
                if x.kind == Kind::Impl
                    && !x.live
                    && known(self, x.name, false)
                    && x.parts.first().is_none_or(|t| known(self, *t, true))
                {
                    todo.push(i as u32);
                    if let Some(l) = by.get(&x.name) {
                        todo.extend(l.iter().filter(|j| self.items[**j as usize].kind == Kind::Alias));
                    }
                }
            }
            if todo.is_empty() {
                break;
            }
        }
    }
    fn report(&self, seeds: &[bool]) -> Vec<Dead> {
        let g = self.g;
        let others = self.other_names();
        let mut out = vec![];
        for (i, x) in self.items.iter().enumerate() {
            if x.live || x.root || seeds[i] || i == 0 || mac::in_prelude(x.tok) {
                continue;
            }
            let up = &self.items[x.up.min(self.items.len() as u32 - 1) as usize];
            let n = if x.name == NONE || x.kind == Kind::Place {
                ""
            } else {
                g.name(x.name)
            };
            // What is in something dead is not told again.
            if x.up != 0
                && matches!(x.kind, Kind::Field | Kind::Place | Kind::Variant)
                && !up.live
                && up.kind != Kind::Variant
            {
                continue;
            }
            // Nor is an item in the body of something dead.
            let is_item = !matches!(x.kind, Kind::Field | Kind::Place | Kind::Variant | Kind::Impl);
            if x.up != 0 && is_item && !up.live && matches!(up.kind, Kind::Fn | Kind::Const | Kind::Static) {
                continue;
            }
            // Of a variant that is never made, only that is told.
            if matches!(x.kind, Kind::Field | Kind::Place)
                && up.kind == Kind::Variant
                && (!self.items[up.up as usize].live || !self.made.contains(&up.name))
            {
                continue;
            }
            let what = match x.kind {
                Kind::Fn if matches!(up.kind, Kind::Impl | Kind::Trait) => {
                    if has_self(g, x.tok) {
                        "method"
                    } else {
                        "associated function"
                    }
                }
                Kind::Const if matches!(up.kind, Kind::Impl | Kind::Trait) => "associated constant",
                Kind::Fn => "function",
                Kind::Const => "constant",
                Kind::Static => "static",
                Kind::Alias => "type alias",
                Kind::Trait => "trait",
                Kind::Struct => "struct",
                Kind::Enum => "enum",
                Kind::Union => "union",
                Kind::Variant if !self.made.contains(&x.name) => "variant",
                Kind::Field if !self.is_read(x, up) && !self.whole && !self.all_read(x.up) => "field",
                Kind::Place if self.unread_place(x, &others) => {
                    out.push(Dead { at: x.tok, what: "field", name: x.name.to_string(), how: "read", of: Some(x.up) });
                    continue;
                }
                _ => continue,
            };
            if x.kind == Kind::Variant && !up.live {
                continue;
            }
            // With a trait all that is in it is dead; the methods of a type that is never made are told.
            if x.up != 0 && up.kind == Kind::Trait && !up.live {
                continue;
            }
            let how = match x.kind {
                Kind::Struct | Kind::Variant => "constructed",
                Kind::Field => "read",
                _ => "used",
            };
            let in_group = matches!(x.kind, Kind::Field | Kind::Variant) || matches!(up.kind, Kind::Impl | Kind::Trait);
            out.push(Dead { at: x.tok, what, name: n.into(), how, of: in_group.then_some(x.up) });
        }
        out
    }
    /// The names that a pattern may have for a type or variant beside its own, by that: a `type`, `use m::S as Other`.
    fn other_names(&self) -> HashMap<u32, Vec<u32>> {
        let mut others: HashMap<u32, Vec<u32>> = HashMap::default();
        for y in self.items.iter().filter(|y| matches!(y.kind, Kind::Alias | Kind::Use)) {
            for n in y.uses.iter().filter(|n| **n != y.name) {
                others.entry(*n).or_default().push(y.name);
            }
        }
        others
    }
    /// A place of a tuple struct or variant is read by its number, or by a pattern.
    fn unread_place(&self, x: &Item, others: &HashMap<u32, Vec<u32>>) -> bool {
        let up = &self.items[x.up as usize];
        let is_variant = up.kind == Kind::Variant;
        // Only a pattern reads that of a variant.
        if self.whole
            || !is_variant && (self.numbers.contains(&x.name) || self.is_read_of(x, up))
            || self.all_read(x.up)
        {
            return false;
        }
        // Another name may have others too.
        let mut names = vec![up.name];
        let mut i = 0;
        while let Some(n) = names.get(i) {
            let more = others.get(n).into_iter().flatten().filter(|n| !names.contains(n));
            let more: Vec<u32> = more.copied().collect();
            names.extend(more);
            i += 1;
        }
        // `B::One(x)` says nothing of `A::One`.
        let own_enum = is_variant.then(|| self.items[up.up as usize].name);
        let of_another = |before: u32| {
            own_enum.is_some_and(|own| own != before)
                && self.items.iter().any(|y| y.name == before && y.kind == Kind::Enum)
        };
        !self.places.iter().any(|((name, before), i)| {
            *i == x.name && names.contains(name) && !(*name == up.name && of_another(*before))
        })
    }
}
/// Is the first parameter of the fn whose name is at `q` a `self`?
fn has_self(g: &G, q: u32) -> bool {
    let p = if g.tok(q + 1) == k::LT { angles(g, q + 1) } else { q + 1 };
    (p + 1..p + 5)
        .take_while(|q| !matches!(g.tok(*q).kind(), k::COMMA | k::RP | k::COLON))
        .any(|q| g.tok(q) == kw(s::SELF))
}
