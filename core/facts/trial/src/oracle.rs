//! The right answer, always from scratch, on one thread, without anything of the engine but the text layer: names by
//! passing over everything until nothing changes, types as trees, the rest by recursion.
use crate::language::{
    front::Disk,
    plan::Plan,
    syntax::*,
    units::{std_macro, DEEPEST_TYPE, MOST_MACROS},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap},
    rc::Rc,
};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
enum D {
    Ext(Rc<str>),
    It(usize),
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum N {
    T,
    V,
    M,
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum How {
    Written,
    Import,
    Macro,
    Glob,
}
type C = (How, D, Option<usize>); // the module that may see it, or all
struct Text {
    toks: Vec<Token>,
    lines: Vec<u32>,
}
struct It {
    n: Node,
    text: Rc<Text>,
    scope: usize,
    list: usize,
    pos: usize,
    kids: Vec<usize>,
    krate: usize,
    is_exp: Option<D>,
    trouble: Option<&'static str>,
    file: Option<String>,
    dir: String,
    file_dir: String,
    table: BTreeMap<(N, Sym), BTreeSet<C>>,
    own: BTreeSet<(N, Sym)>,
    claimed: BTreeSet<Sym>,
    copied: HashMap<(usize, usize, usize), usize>,
}
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
enum Ty {
    Named(D, Vec<Rc<Ty>>),
    Prim(Sym),
    Par(usize),
    Ref(bool, Rc<Ty>),
    Ptr(bool, Rc<Ty>),
    Tup(Vec<Rc<Ty>>),
    Slice(Rc<Ty>),
    Arr(Rc<Ty>, Num),
    Fun(Vec<Rc<Ty>>),
    Dyn(Vec<D>),
    Imp(Vec<D>),
    Proj(Rc<Ty>, Sym),
    Lit(Sym),
    Never,
    Infer,
    Opaque,
    Bad,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
enum Num {
    Is(i128),
    Unknown,
    Bad,
}
#[derive(Clone)]
enum Found {
    Def(D),
    Type(Rc<Ty>),
    In(Rc<Ty>, Sym),
    No(usize),
    Two(usize),
}
#[derive(Clone, Default)]
struct Sg {
    params: Vec<Sym>,
    ins: Vec<Rc<Ty>>,
    out: Option<Rc<Ty>>,
    bounds: Vec<D>,
    of: Option<D>,
    bad: bool,
}
#[derive(Clone)]
enum Cl {
    Fun(usize, Vec<Rc<Ty>>),
    Tr(Rc<Ty>, Sym, Vec<usize>),
}
#[derive(Clone, Default)]
struct Bd {
    calls: Vec<Cl>,
    code: u64,
    line: String,
}
/// What it is found from: scope, parameters, what `Self` is.
struct From {
    it: usize,
    scope: usize,
    params: Vec<Sym>,
    me: Option<Rc<Ty>>,
    body: bool,
    fixed: Option<u32>,
    quiet: bool,
    bad: bool,
    rings: Vec<usize>,
    /// macros expanded
    made: u32,
}

pub struct Oracle<'a> {
    disk: &'a Disk,
    syms: Symbols,
    its: Vec<It>,
    roots: Vec<(Sym, usize)>,
    externs: Vec<HashMap<Sym, Option<usize>>>,
    cfgs: Vec<Cfg>,
    sigs: RefCell<HashMap<usize, Option<Sg>>>,
    nums: RefCell<HashMap<usize, Option<Num>>>,
    bodies: RefCell<HashMap<usize, Rc<Bd>>>,
    refs: RefCell<HashMap<usize, Vec<usize>>>,
    boxes: HashMap<(D, Option<Rc<Ty>>), Vec<usize>>,
    own: HashMap<D, Vec<usize>>,
    trait_sets: RefCell<HashMap<usize, Rc<BTreeSet<usize>>>>,
    errors: RefCell<BTreeSet<String>>,
    paths: Vec<String>,
    by_name: HashMap<(usize, N, Sym), Vec<usize>>,
}
const NOWHERE: usize = usize::MAX;

/// The sorted lines that a build of these files must give.
pub fn answer(disk: &Disk) -> Vec<String> {
    let syms = Symbols::new();
    let bad: Vec<String> = disk
        .files
        .iter()
        .filter(|f| f.0.ends_with(".rs"))
        .filter_map(|(f, t)| lex(t, &syms).err().map(|l| format!("error {f}:{l} unbalanced brackets")))
        .collect();
    if !bad.is_empty() {
        return bad;
    }
    let plan = Plan::read(disk.files.get(crate::language::plan::PLAN).map_or("", |t| t));
    let mut o = Oracle {
        disk,
        syms,
        its: vec![],
        roots: vec![],
        externs: vec![],
        cfgs: vec![],
        sigs: Default::default(),
        nums: Default::default(),
        bodies: Default::default(),
        refs: Default::default(),
        boxes: HashMap::new(),
        own: HashMap::new(),
        trait_sets: Default::default(),
        errors: Default::default(),
        paths: vec![],
        by_name: HashMap::new(),
    };
    for c in &plan.crates {
        let k = o.roots.len();
        o.externs.push(
            c.deps
                .iter()
                .map(|(a, d)| {
                    (
                        o.syms.intern(a),
                        d.as_ref().map(|d| {
                            let d = o.syms.intern(d);
                            o.roots.iter().find(|r| r.0 == d).unwrap().1
                        }),
                    )
                })
                .collect(),
        );
        o.cfgs.push(Cfg(
            c.cfg
                .iter()
                .map(|(k, v)| (o.syms.intern(k), v.as_ref().map(|v| o.syms.intern(v))))
                .collect(),
            false,
        ));
        o.krate(k, o.syms.intern(&c.name), &c.root);
    }
    o.meaning()
}
/// Paths into opaque crates have an end, or `use x::x` would grow for ever.
fn longer(p: &str, s: &str) -> Option<D> {
    (p.matches("::").count() < 15).then(|| D::Ext(format!("{p}::{s}").into()))
}
fn up(p: &str) -> String {
    match p.rsplit_once('/') {
        Some((d, _)) => d.into(),
        None => String::new(),
    }
}
fn resolve(dir: &str, p: &str) -> String {
    let mut v: Vec<&str> = dir.split('/').filter(|x| !x.is_empty()).collect();
    for s in p.split('/') {
        if s == ".." {
            v.pop();
        } else if s != "." && !s.is_empty() {
            v.push(s)
        }
    }
    v.join("/")
}
impl Kind {
    fn holds_names(self) -> bool {
        matches!(self, Kind::Mod | Kind::Block | Kind::Enum | Kind::Trait | Kind::Impl)
    }
}

impl Oracle<'_> {
    // ---- reading
    fn krate(&mut self, k: usize, name: Sym, root: &str) {
        let n = Node {
            kind: Kind::Mod,
            name,
            vis: Vis::Pub,
            flags: flag::FILE,
            whole: (0, 0),
            head: (0, 0),
            body: (0, 0),
            kids: vec![],
            leaves: vec![],
            path: None,
        };
        let r = self.its.len();
        self.roots.push((name, r));
        self.its.push(It {
            n,
            text: Rc::new(Text { toks: vec![], lines: vec![] }),
            scope: NOWHERE,
            list: NOWHERE,
            pos: 0,
            kids: vec![],
            krate: k,
            is_exp: None,
            trouble: None,
            file: None,
            dir: up(root),
            file_dir: up(root),
            table: BTreeMap::new(),
            own: BTreeSet::new(),
            claimed: BTreeSet::new(),
            copied: HashMap::new(),
        });
        self.read_file(r, &[root.to_string()]);
        loop {
            self.pass(r);
            let mut new = vec![];
            for i in r..self.its.len() {
                if self.its[i].n.kind == Kind::Call {
                    for d in self.macros_of(i) {
                        if !self.its[i].kids.iter().any(|e| self.its[*e].is_exp.as_ref() == Some(&d)) {
                            new.push((i, d))
                        }
                    }
                }
            }
            if new.is_empty() {
                break;
            }
            for (i, d) in new {
                self.expand(i, d)
            }
        }
    }
    fn read_file(&mut self, m: usize, wanted: &[String]) {
        let Some(f) = wanted.iter().find(|w| self.disk.files.contains_key(w.as_str())).cloned() else {
            self.its[m].trouble = Some("file not found for module");
            return;
        };
        let mut u = self.its[m].scope;
        while u != NOWHERE {
            if self.its[u].file.as_ref() == Some(&f) {
                self.its[m].trouble = Some("circular modules")
            }
            u = self.its[u].scope
        }
        self.its[m].file = Some(f.clone());
        if self.its[m].scope != NOWHERE {
            let is_dir = wanted.len() == 1 || f.ends_with("/mod.rs") || f == "mod.rs";
            self.its[m].dir = if is_dir { up(&f) } else { f[..f.len() - 3].into() };
            self.its[m].file_dir = up(&f);
        }
        if self.its[m].trouble.is_some() {
            return;
        }
        let (mut toks, mut lines) = lex(&self.disk.files[f.as_str()], &self.syms).unwrap();
        let len = toks.len() as u32;
        let nodes = outline(&mut toks, &mut lines, (0, len), &self.cfgs[self.its[m].krate]);
        let t = Rc::new(Text { toks, lines });
        self.children(m, m, nodes, &t);
    }
    fn children(&mut self, list: usize, scope: usize, nodes: Vec<Node>, text: &Rc<Text>) {
        for (pos, mut n) in nodes.into_iter().enumerate() {
            let kids = std::mem::take(&mut n.kids);
            let (kind, name, flags, i) = (n.kind, n.name, n.flags, self.its.len());
            let krate = self.its[scope].krate;
            let mut m = scope;
            while self.its[m].n.kind != Kind::Mod {
                m = self.its[m].scope
            }
            let (dir, file_dir) = (self.its[m].dir.clone(), self.its[m].file_dir.clone());
            let beside = if self.its[m].n.flags & flag::FILE != 0 {
                file_dir.clone()
            } else {
                dir.clone()
            };
            let path = n.path.map(|p| self.syms.text(p).trim_matches('"').to_string());
            self.its.push(It {
                n,
                text: text.clone(),
                scope,
                list,
                pos,
                kids: vec![],
                krate,
                is_exp: None,
                trouble: None,
                file: None,
                dir: dir.clone(),
                file_dir,
                table: BTreeMap::new(),
                own: BTreeSet::new(),
                claimed: BTreeSet::new(),
                copied: HashMap::new(),
            });
            self.its[list].kids.push(i);
            if kind == Kind::Mod {
                let t = self.syms.text(name).to_string();
                if flags & flag::FILE != 0 {
                    let w = match path {
                        Some(p) => vec![resolve(&beside, &p)],
                        None => vec![resolve(&dir, &format!("{t}.rs")), resolve(&dir, &format!("{t}/mod.rs"))],
                    };
                    self.read_file(i, &w);
                } else {
                    let d = resolve(&dir, &path.unwrap_or(t));
                    self.its[i].dir = d.clone();
                    self.its[i].file_dir = d;
                    self.children(i, i, kids, text)
                }
            } else if kind != Kind::Call {
                self.children(i, if kind.holds_names() { i } else { scope }, kids, text)
            }
        }
    }
    fn expand(&mut self, call: usize, d: D) {
        let c = &self.its[call];
        let args = &c.text.toks[c.n.body.0 as usize..c.n.body.1 as usize];
        let (mut depth, mut u) = (0, call);
        while u != NOWHERE {
            if self.its[u].is_exp.is_some() {
                depth += 1
            }
            u = self.its[u].list
        }
        let (mut left, mut u) = (crate::language::model::MOST_EXPANSIONS as usize, call);
        while u != NOWHERE && !(self.its[u].n.kind == Kind::Mod && self.its[u].n.flags & flag::FILE != 0) {
            if self.its[u].is_exp.is_some() {
                left /= self.calls_in(u).max(1)
            }
            u = self.its[u].list
        }
        let mut trouble = None;
        let mut toks = if depth >= crate::language::front::DEEPEST || left == 0 {
            trouble = Some("recursion limit reached while expanding");
            vec![]
        } else {
            match &d {
                D::Ext(_) => args.to_vec(),
                D::It(m) => {
                    let m = &self.its[*m];
                    match rules::expand(
                        &m.text.toks[m.n.body.0 as usize..m.n.body.1 as usize],
                        args,
                        self.roots[m.krate].0,
                    ) {
                        Some(t) => t,
                        None => {
                            trouble = Some("no rules expected these tokens");
                            vec![]
                        }
                    }
                }
            }
        };
        let len = toks.len() as u32;
        let mut nodes = outline(&mut toks, &mut vec![], (0, len), &self.cfgs[c.krate]);
        if matches!(d, D::Ext(_)) && nodes.iter().any(|n| n.kind == Kind::Bad) {
            nodes = vec![]
        }
        let (scope, krate) = (c.scope, c.krate);
        let e = self.its.len();
        let text = Rc::new(Text { toks, lines: vec![] });
        self.its.push(It {
            n: Node {
                kind: Kind::Exp,
                name: kw::NONE,
                vis: Vis::Private,
                flags: 0,
                whole: (0, 0),
                head: (0, 0),
                body: (0, 0),
                kids: vec![],
                leaves: vec![],
                path: None,
            },
            text: text.clone(),
            scope,
            list: call,
            pos: 0,
            kids: vec![],
            krate,
            is_exp: Some(d),
            trouble,
            file: None,
            dir: String::new(),
            file_dir: String::new(),
            table: BTreeMap::new(),
            own: BTreeSet::new(),
            claimed: BTreeSet::new(),
            copied: HashMap::new(),
        });
        self.its[call].kids.push(e);
        let mut order = self.its[call].kids.clone();
        order.sort_by_key(|e| match self.its[*e].is_exp.as_ref().unwrap() {
            d @ D::Ext(_) => (0, self.show(d), vec![]),
            D::It(m) => (1, self.syms.text(self.roots[self.its[*m].krate].0).to_string(), self.place(*m)),
        });
        for (p, e) in order.iter().enumerate() {
            self.its[*e].pos = p
        }
        self.its[call].kids = order;
        self.children(e, scope, nodes, &text);
    }
    fn calls_in(&self, i: usize) -> usize {
        self.its[i]
            .kids
            .iter()
            .map(|k| match self.its[*k].n.kind {
                Kind::Call => 1,
                Kind::Mod if self.its[*k].n.flags & flag::FILE != 0 => 0,
                _ => self.calls_in(*k),
            })
            .sum()
    }
    fn place(&self, mut i: usize) -> Vec<usize> {
        let mut v = vec![];
        while i != NOWHERE {
            v.insert(0, self.its[i].pos);
            i = self.its[i].list
        }
        v
    }

    // ---- names
    fn spaces(&self, i: usize) -> &'static [N] {
        match self.its[i].n.kind {
            Kind::Mod | Kind::Enum | Kind::Union | Kind::Trait | Kind::Type => &[N::T],
            Kind::Struct => {
                if self.its[i].n.flags & flag::VALUE != 0 {
                    &[N::T, N::V]
                } else {
                    &[N::T]
                }
            }
            Kind::Variant => &[N::T, N::V],
            Kind::Fn | Kind::Const | Kind::Static => &[N::V],
            _ => &[],
        }
    }
    fn module(&self, mut i: usize) -> usize {
        while self.its[i].n.kind != Kind::Mod {
            i = self.its[i].scope
        }
        i
    }
    fn above(&self, m: usize) -> Option<usize> {
        let s = self.its[m].scope;
        if s == NOWHERE {
            None
        } else {
            Some(self.module(s))
        }
    }
    fn is_block(&self, i: usize) -> bool {
        matches!(self.its[i].n.kind, Kind::Mod | Kind::Block)
    }
    /// The scopes in which a plain name is looked for, from the inside.
    fn chain(&self, mut s: usize) -> Vec<usize> {
        let mut v = vec![];
        loop {
            if self.is_block(s) {
                v.push(s)
            }
            if self.its[s].n.kind == Kind::Mod {
                return v;
            }
            s = self.its[s].scope
        }
    }
    fn seen_by(&self, i: usize) -> Option<usize> {
        let it = &self.its[i];
        if it.n.kind == Kind::MacroDef || matches!(self.its[it.scope].n.kind, Kind::Enum | Kind::Trait) {
            return None;
        }
        let m = self.module(it.scope);
        match it.n.vis {
            Vis::Pub => None,
            Vis::Crate => Some(self.roots[it.krate].1),
            Vis::Private => Some(m),
            Vis::Super => Some(self.above(m).unwrap_or(m)),
        }
    }
    fn sees(&self, mut from: usize, vis: Option<usize>) -> bool {
        let Some(v) = vis else { return true };
        while from != NOWHERE {
            if from == v {
                return true;
            }
            from = self.its[from].scope
        }
        false
    }
    fn made(&self, mut i: usize) -> bool {
        while i != NOWHERE {
            if self.its[i].is_exp.is_some() {
                return true;
            }
            i = self.its[i].list
        }
        false
    }
    fn add(&mut self, s: usize, n: N, name: Sym, c: C) -> bool {
        let t = &self.its[s];
        if name != kw::UNDERSCORE {
            if c.0 > How::Written && t.own.contains(&(n, name)) || c.0 > How::Import && t.claimed.contains(&name) {
                return false;
            }
        }
        self.its[s].table.entry((n, name)).or_default().insert(c)
    }
    /// Passes over the crate from its root on until no table grows.
    fn pass(&mut self, from: usize) {
        for i in from + 1..self.its.len() {
            let (scope, name) = (self.its[i].scope, self.its[i].n.name);
            let direct = self.its[i].list == scope;
            if self.its[i].n.kind == Kind::MacroDef && self.its[i].n.flags & flag::EXPORT != 0 {
                if !self.made(i) {
                    self.its[from].own.insert((N::M, name));
                }
            }
            for n in self.spaces(i) {
                if direct && name != kw::UNDERSCORE {
                    self.its[scope].own.insert((*n, name));
                }
            }
            if self.its[i].n.kind == Kind::Use && direct {
                let l: Vec<Sym> = self.its[i].n.leaves.iter().filter(|l| !l.glob).map(|l| l.name).collect();
                self.its[scope].claimed.extend(l)
            }
        }
        loop {
            let mut grew = false;
            for i in from + 1..self.its.len() {
                let it = &self.its[i];
                let (scope, name, kind) = (it.scope, it.n.name, it.n.kind);
                let direct = it.list == scope;
                if kind == Kind::MacroDef && it.n.flags & flag::EXPORT != 0 {
                    let h = if self.made(i) { How::Macro } else { How::Written };
                    grew |= self.add(from, N::M, name, (h, D::It(i), None))
                }
                if name != kw::UNDERSCORE {
                    for n in self.spaces(i) {
                        let v = self.seen_by(i);
                        grew |= self.add(scope, *n, name, (if direct { How::Written } else { How::Macro }, D::It(i), v))
                    }
                }
                if kind != Kind::Use {
                    continue;
                }
                let vis = self.seen_by(i);
                for l in 0..self.its[i].n.leaves.len() {
                    if self.its[i].n.leaves[l].glob {
                        for g in self.leads(i, l, N::T) {
                            let D::It(g) = g else { continue };
                            if !matches!(self.its[g].n.kind, Kind::Mod | Kind::Enum) {
                                continue;
                            }
                            let size: usize = self.its[g].table.values().map(|v| v.len()).sum();
                            if self.its[i].copied.insert((l, g, scope), size) == Some(size) {
                                continue;
                            }
                            for ((n, name), cs) in self.its[g].table.clone() {
                                for (_, d, v) in cs {
                                    if !self.sees(scope, v) || self.its[i].n.leaves[l].only_macros && n != N::M {
                                        continue;
                                    }
                                    // the narrower: the one that lies inside the other
                                    let v = match (v, vis) {
                                        (None, w) => w,
                                        (v, None) => v,
                                        (Some(a), Some(b)) => {
                                            if self.sees(a, Some(b)) {
                                                Some(a)
                                            } else {
                                                Some(b)
                                            }
                                        }
                                    };
                                    grew |= self.add(scope, n, name, (How::Glob, d, v));
                                }
                            }
                        }
                    } else {
                        for n in [N::T, N::V, N::M] {
                            for d in self.leads(i, l, n) {
                                let name = self.its[i].n.leaves[l].name;
                                grew |=
                                    self.add(scope, n, name, (if direct { How::Import } else { How::Macro }, d, vis))
                            }
                        }
                    }
                }
            }
            if !grew {
                return;
            }
        }
    }
    /// Macros are also looked for in the root.
    fn chain_for(&self, s: usize, n: N) -> Vec<usize> {
        let mut v = self.chain(s);
        let r = self.roots[self.its[s].krate].1;
        if n == N::M && !v.contains(&r) {
            v.push(r)
        }
        v
    }
    fn at(&self, s: usize, n: N, name: Sym) -> Vec<C> {
        self.its[s]
            .table
            .get(&(n, name))
            .map_or(vec![], |c| c.iter().cloned().collect())
    }
    fn outside(&self, k: usize, n: Sym) -> Option<D> {
        match self.externs[k].get(&n) {
            Some(Some(r)) => Some(D::It(*r)),
            Some(None) => Some(D::Ext(self.syms.text(n).into())),
            None => ["std", "core", "alloc"]
                .contains(&self.syms.text(n))
                .then(|| D::Ext(self.syms.text(n).into())),
        }
    }
    fn leads(&self, i: usize, l: usize, n: N) -> BTreeSet<D> {
        let f = &self.its[i].n.leaves[l];
        if f.only_type && n != N::T {
            return BTreeSet::new();
        }
        self.follow(i, f.start, &f.path, n)
    }
    fn follow(&self, i: usize, start: Start, path: &[Sym], n: N) -> BTreeSet<D> {
        let it = &self.its[i];
        let mut set = BTreeSet::new();
        let chain = self.chain(it.scope);
        let home = chain[0];
        let mut rest = path;
        match start {
            Start::Crate(c) => {
                set.extend(self.roots.iter().find(|r| r.0 == c).map(|r| D::It(r.1)));
                if rest.is_empty() && n != N::T {
                    return BTreeSet::new();
                }
            }
            Start::Global => {
                if path.len() == 1 && n != N::T {
                    return set;
                }
                set.extend(self.outside(it.krate, path[0]));
                rest = &path[1..]
            }
            Start::Plain => {
                let mut m = self.module(home);
                let mut words = 0;
                for s in path {
                    match self.syms.text(*s) {
                        "crate" => m = self.roots[it.krate].1,
                        "super" => match self.above(m) {
                            Some(a) => m = a,
                            None => return set,
                        },
                        "self" => {}
                        _ => break,
                    }
                    words += 1
                }
                rest = &path[words..];
                if words > 0 {
                    set.insert(D::It(m));
                    if rest.is_empty() && n != N::T {
                        return BTreeSet::new();
                    }
                } else {
                    let first = path[0];
                    let one = path.len() == 1;
                    let n1 = if one { n } else { N::T };
                    rest = &path[1..];
                    let mut hidden = false;
                    if n1 == N::M {
                        let (d, s) = self.in_force(it.list, it.pos, first);
                        set.extend(d.into_iter().map(D::It));
                        hidden = s
                    }
                    let out = if n1 == N::T {
                        self.outside(it.krate, first)
                    } else {
                        None
                    };
                    if let Some(d) = out
                        && !chain.iter().any(|s| self.its[*s].own.contains(&(n1, first)))
                    {
                        set.insert(d);
                        hidden = true
                    }
                    for s in self.chain_for(it.scope, n1) {
                        if hidden {
                            break;
                        }
                        set.extend(self.at(s, n1, first).into_iter().map(|c| c.1));
                        hidden = self.its[s].own.contains(&(n1, first))
                    }
                }
            }
        }
        for (k, s) in rest.iter().enumerate() {
            let n1 = if k + 1 == rest.len() { n } else { N::T };
            let mut next = BTreeSet::new();
            for d in set {
                match d {
                    D::Ext(p) => next.extend(longer(&p, self.syms.text(*s))),
                    D::It(m) => {
                        if matches!(self.its[m].n.kind, Kind::Mod | Kind::Enum) {
                            next.extend(self.at(m, n1, *s).into_iter().filter(|c| self.sees(home, c.2)).map(|c| c.1))
                        }
                    }
                }
            }
            set = next;
        }
        set
    }
    /// Reads backwards from a place to find the `macro_rules` of a name.
    fn in_force(&self, mut list: usize, mut pos: usize, n: Sym) -> (Vec<usize>, bool) {
        let mut out = vec![];
        loop {
            if self.back(list, pos, n, &mut out) {
                return (out, true);
            }
            if self.its[list].list == NOWHERE {
                return (out, false);
            }
            pos = self.its[list].pos;
            list = self.its[list].list;
        }
    }
    fn back(&self, list: usize, pos: usize, n: Sym, out: &mut Vec<usize>) -> bool {
        for &k in self.its[list].kids[..pos.min(self.its[list].kids.len())].iter().rev() {
            let it = &self.its[k];
            match it.n.kind {
                Kind::MacroDef if it.n.name == n => {
                    out.push(k);
                    return true;
                }
                Kind::Mod if it.n.flags & flag::MACRO_USE != 0 => {
                    if self.back(k, usize::MAX, n, out) {
                        return true;
                    }
                }
                Kind::Call | Kind::Exp => self.all_within(k, n, out),
                _ => {}
            }
        }
        false
    }
    fn all_within(&self, k: usize, n: Sym, out: &mut Vec<usize>) {
        for &x in &self.its[k].kids {
            let it = &self.its[x];
            match it.n.kind {
                Kind::MacroDef if it.n.name == n => out.push(x),
                Kind::Mod if it.n.flags & flag::MACRO_USE != 0 => self.all_within(x, n, out),
                Kind::Call | Kind::Exp => self.all_within(x, n, out),
                _ => {}
            }
        }
    }
    fn macros_of(&self, call: usize) -> Vec<D> {
        let it = &self.its[call];
        let l = &it.n.leaves[0];
        let mut v = self.follow(call, l.start, &l.path, N::M);
        if l.start == Start::Plain
            && l.path.len() == 1
            && self.syms.text(l.name) == "thread_local"
            && !self.in_force(it.list, it.pos, l.name).1
        {
            v.insert(D::Ext("thread_local".into()));
        }
        v.into_iter()
            .filter(|d| match d {
                D::It(m) => self.its[*m].n.kind == Kind::MacroDef,
                _ => true,
            })
            .collect()
    }
    fn choose(&self, cs: Vec<C>, from: Option<usize>) -> Result<Option<D>, ()> {
        let cs: Vec<C> = cs.into_iter().filter(|c| from.is_none_or(|f| self.sees(f, c.2))).collect();
        let firm: BTreeSet<D> = cs.iter().filter(|c| c.0 != How::Glob).map(|c| c.1.clone()).collect();
        let set = if firm.is_empty() {
            cs.into_iter().map(|c| c.1).collect()
        } else {
            firm
        };
        if set.len() > 1 {
            Err(())
        } else {
            Ok(set.into_iter().next())
        }
    }

    // ---- what things are
    fn head(&self, i: usize) -> &[Token] {
        let it = &self.its[i];
        &it.text.toks[it.n.head.0 as usize..it.n.head.1 as usize]
    }
    fn body(&self, i: usize) -> &[Token] {
        let it = &self.its[i];
        &it.text.toks[it.n.body.0 as usize..it.n.body.1 as usize]
    }
    fn error(&self, i: usize, tok: u32, msg: &str) {
        let (f, l) = self.line(i, tok);
        self.errors.borrow_mut().insert(format!("error {f}:{l} {msg}"));
    }
    fn line(&self, i: usize, tok: u32) -> (String, u32) {
        // out of the outermost macro
        let (mut i, mut tok) = (i, tok);
        loop {
            let mut u = i;
            let mut out = None;
            while u != NOWHERE {
                if self.its[u].is_exp.is_some() {
                    out = Some(self.its[u].list)
                }
                if out.is_some() && self.its[u].file.is_some() {
                    break;
                }
                if out.is_none() && u != i && self.its[u].file.is_some() {
                    break;
                }
                u = self.its[u].list
            }
            match out {
                Some(c) => {
                    i = c;
                    tok = self.its[c].n.whole.0
                }
                None => break,
            }
        }
        let mut u = self.its[i].list;
        while u != NOWHERE && self.its[u].file.is_none() {
            u = self.its[u].list
        }
        let f = if u == NOWHERE {
            self.its[i].file.clone().unwrap_or_default()
        } else {
            self.its[u].file.clone().unwrap()
        };
        (f, self.its[i].text.lines.get(tok as usize).copied().unwrap_or(0))
    }
    fn complain(&self, f: &From, tok: u32, what: &str, name: Sym) {
        if f.quiet {
            return;
        }
        let base = if f.body {
            self.its[f.it].n.body.0
        } else {
            self.its[f.it].n.head.0
        };
        self.error(f.it, base + f.fixed.unwrap_or(tok), &format!("{what} `{}`", self.syms.text(name)))
    }
    fn around(&self, i: usize) -> From {
        let s = self.its[i].scope;
        let mut f = From {
            it: i,
            scope: self.chain(s)[0],
            params: vec![],
            me: None,
            body: false,
            fixed: None,
            quiet: false,
            bad: false,
            rings: vec![],
            made: 0,
        };
        match self.its[s].n.kind {
            Kind::Impl => {
                let h = self.sig(s).unwrap();
                f.params = h.params;
                f.me = h.out
            }
            Kind::Trait => {
                f.params = self.sig(s).unwrap().params;
                f.me = Some(Rc::new(Ty::Par(0)))
            }
            _ => {}
        }
        f
    }
    fn full(&self, i: usize) -> From {
        let mut f = self.around(i);
        if let Some(s) = self.sig(i) {
            f.params = s.params;
            if matches!(self.its[i].n.kind, Kind::Struct | Kind::Enum | Kind::Union) {
                f.me = s.out
            }
        }
        f.body = true;
        f
    }
    /// `None`: asked for while it is being worked out.
    fn sig(&self, i: usize) -> Option<Sg> {
        if let Some(s) = self.sigs.borrow().get(&i) {
            return s.clone();
        }
        self.sigs.borrow_mut().insert(i, None);
        let kind = self.its[i].n.kind;
        let t = self.head(i);
        let h = head(kind, t);
        let mut f = if kind == Kind::Impl {
            From {
                it: i,
                scope: self.chain(self.its[i].scope)[0],
                params: vec![],
                me: None,
                body: false,
                fixed: None,
                quiet: false,
                bad: false,
                rings: vec![],
                made: 0,
            }
        } else {
            self.around(i)
        };
        if kind == Kind::Trait {
            f.params.push(kw::SELF_TY);
            f.me = Some(Rc::new(Ty::Par(0)))
        }
        f.params.extend(&h.params);
        let is_type = matches!(kind, Kind::Struct | Kind::Enum | Kind::Union);
        if is_type {
            f.me = Some(Rc::new(Ty::Named(D::It(i), (0..f.params.len()).map(|k| Rc::new(Ty::Par(k))).collect())))
        }
        let mut s = Sg { ins: h.inputs.iter().map(|x| self.ty(&mut f, t, x)).collect(), ..Sg::default() };
        s.out = match &h.output {
            Some(x) => Some(self.ty(&mut f, t, x)),
            None if is_type => f.me.clone(),
            None => None,
        };
        if kind == Kind::Impl {
            f.me = s.out.clone()
        }
        if let Some(p) = &h.of_trait {
            for x in p.segs.iter().flat_map(|s| &s.args) {
                self.ty(&mut f, t, x);
            }
            match self.path(&mut f, t, p, N::T) {
                Found::Def(d) => s.of = Some(d),
                Found::No(k) => self.complain(&f, p.tok, "cannot find", p.segs.get(k).map_or(kw::NONE, |s| s.name)),
                Found::Two(k) => self.complain(&f, p.tok, "ambiguous name", p.segs[k].name),
                _ => {}
            }
            if s.of.is_none() {
                s.out = None;
                s.bad = true
            }
        }
        if kind == Kind::Type && f.bad {
            s.out = Some(Rc::new(Ty::Bad))
        }
        s.bounds = self.bounds(&mut f, t, &h.bounds);
        if kind == Kind::Type {
            self.refs.borrow_mut().insert(i, f.rings.clone());
        }
        s.params = f.params;
        self.sigs.borrow_mut().insert(i, Some(s.clone()));
        Some(s)
    }
    fn bounds(&self, f: &mut From, t: &[Token], v: &[PathAst]) -> Vec<D> {
        let mut out = BTreeSet::new();
        for p in v {
            for x in p.segs.iter().flat_map(|s| &s.args) {
                self.ty(f, t, x);
            }
            match self.path(f, t, p, N::T) {
                Found::Def(d) => {
                    out.insert(d);
                }
                Found::No(k) => self.complain(f, p.tok, "cannot find", p.segs.get(k).map_or(kw::NONE, |s| s.name)),
                Found::Two(k) => self.complain(f, p.tok, "ambiguous name", p.segs[k].name),
                _ => {}
            }
        }
        out.into_iter().collect()
    }
    fn tys(&self, f: &mut From, t: &[Token], v: &[TyAst]) -> Vec<Rc<Ty>> {
        v.iter().map(|x| self.ty(f, t, x)).collect()
    }
    fn ty(&self, f: &mut From, t: &[Token], x: &TyAst) -> Rc<Ty> {
        Rc::new(match x {
            TyAst::Path(p) => {
                let last = p.segs.last();
                let r = self.path(f, t, p, N::T);
                match r {
                    Found::Type(t) => return t,
                    Found::In(t, n) => Ty::Proj(t, n),
                    Found::Def(d) => {
                        let g = self.tys(f, t, last.map_or(&[], |s| &s.args));
                        match &d {
                            D::Ext(_) => Ty::Named(d, g),
                            D::It(i) => match self.its[*i].n.kind {
                                Kind::Struct | Kind::Enum | Kind::Union => Ty::Named(d, g),
                                Kind::Type => return self.target(f, *i, &g),
                                Kind::Trait => Ty::Dyn(vec![d]),
                                _ => {
                                    self.complain(
                                        f,
                                        p.tok,
                                        "expected a type, found",
                                        last.map_or(kw::NONE, |s| s.name),
                                    );
                                    Ty::Bad
                                }
                            },
                        }
                    }
                    Found::No(k) => {
                        let value = p.segs.len() == 1
                            && p.start == Start::Plain
                            && matches!(self.path(f, t, p, N::V), Found::Def(_));
                        if value {
                            Ty::Opaque
                        } else {
                            self.complain(f, p.tok, "cannot find", p.segs.get(k).map_or(kw::NONE, |s| s.name));
                            Ty::Bad
                        }
                    }
                    Found::Two(k) => {
                        self.complain(f, p.tok, "ambiguous name", p.segs[k].name);
                        Ty::Bad
                    }
                }
            }
            TyAst::Ref(m, x) => Ty::Ref(*m, self.ty(f, t, x)),
            TyAst::Ptr(m, x) => Ty::Ptr(*m, self.ty(f, t, x)),
            TyAst::Slice(x) => Ty::Slice(self.ty(f, t, x)),
            TyAst::Tuple(v) => Ty::Tup(self.tys(f, t, v)),
            TyAst::Fn(v) => Ty::Fun(self.tys(f, t, v)),
            TyAst::Array(x, r) => {
                let e = self.ty(f, t, x);
                let s = &t[r.0 as usize..r.1 as usize];
                match self.eval(f, s, &const_expr(s)) {
                    Num::Bad => Ty::Bad,
                    n => Ty::Arr(e, n),
                }
            }
            TyAst::Dyn(v) => Ty::Dyn(self.bounds(f, t, v)),
            TyAst::Impl(v) => Ty::Imp(self.bounds(f, t, v)),
            TyAst::Lit(s) => Ty::Lit(*s),
            TyAst::Never => Ty::Never,
            TyAst::Infer => Ty::Infer,
            TyAst::Opaque => Ty::Opaque,
        })
    }
    fn target(&self, f: &mut From, i: usize, args: &[Rc<Ty>]) -> Rc<Ty> {
        if matches!(self.its[self.its[i].scope].n.kind, Kind::Trait | Kind::Impl) {
            return Rc::new(Ty::Opaque);
        }
        f.rings.push(i);
        match self.sig(i).and_then(|s| s.out) {
            Some(t) if *t != Ty::Bad => put(&t, args),
            _ => {
                f.bad = true;
                Rc::new(Ty::Bad)
            }
        }
    }
    fn inside(&self, t: &Rc<Ty>, n: Sym) -> Found {
        if let Ty::Named(D::It(e), _) = &**t
            && self.its[*e].n.kind == Kind::Enum
            && let Some(v) = self.member(*e, N::V, n).first()
        {
            return Found::Def(D::It(*v));
        }
        Found::In(t.clone(), n)
    }
    fn member(&self, s: usize, n: N, name: Sym) -> Vec<usize> {
        self.by_name.get(&(s, n, name)).cloned().unwrap_or_default()
    }
    fn path(&self, f: &mut From, t: &[Token], p: &PathAst, n: N) -> Found {
        if let Some((of, k)) = &p.of {
            let of = self.ty(f, t, of);
            return p.segs.get(*k).map_or(Found::No(0), |s| Found::In(of, s.name));
        }
        let krate = self.its[f.it].krate;
        let home = self.module(f.scope);
        let segs = &p.segs;
        let mut k = 0;
        let mut cur = match p.start {
            Start::Crate(c) => match self.roots.iter().find(|r| r.0 == c) {
                Some(r) => D::It(r.1),
                None => return Found::No(0),
            },
            Start::Global => {
                k = 1;
                match segs.first().and_then(|s| self.outside(krate, s.name)) {
                    Some(d) => d,
                    None => return Found::No(0),
                }
            }
            Start::Plain => {
                let mut m = home;
                while k < segs.len() {
                    match self.syms.text(segs[k].name) {
                        "crate" => m = self.roots[krate].1,
                        "self" => {}
                        "super" => match self.above(m) {
                            Some(a) => m = a,
                            None => return Found::No(k),
                        },
                        _ => break,
                    }
                    k += 1
                }
                if k > 0 {
                    D::It(m)
                } else {
                    let Some(first) = segs.first().map(|s| s.name) else {
                        return Found::No(0);
                    };
                    let one = segs.len() == 1;
                    k = 1;
                    let text = self.syms.text(first);
                    if text == "Self" {
                        return match &f.me {
                            None => Found::No(0),
                            Some(m) if one => Found::Type(m.clone()),
                            Some(m) => self.inside(m, segs[1].name),
                        };
                    }
                    let typ = |t: Ty| {
                        if one {
                            Found::Type(Rc::new(t))
                        } else {
                            Found::In(Rc::new(t), segs[1].name)
                        }
                    };
                    if let Some(i) = f.params.iter().rposition(|x| *x == first) {
                        return typ(Ty::Par(i));
                    }
                    let n1 = if one { n } else { N::T };
                    let mut r = None;
                    for s in self.chain(f.scope) {
                        match self.choose(self.at(s, n1, first), None) {
                            Err(()) => return Found::Two(0),
                            Ok(None) => {}
                            Ok(d) => {
                                r = d;
                                break;
                            }
                        }
                    }
                    match r {
                        Some(d) => d,
                        None => {
                            if n1 == N::T
                                && let Some(d) = self.outside(krate, first)
                            {
                                d
                            } else if n1 == N::T
                                && [
                                    "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128",
                                    "isize", "f32", "f64", "bool", "char", "str",
                                ]
                                .contains(&text)
                            {
                                return typ(Ty::Prim(first));
                            } else if match n1 {
                                N::T => {
                                    "Option Result Vec String Box Send Sync Sized Copy Clone Drop Fn FnMut FnOnce \
                                    AsyncFn AsyncFnMut AsyncFnOnce Iterator IntoIterator DoubleEndedIterator \
                                    ExactSizeIterator Extend FromIterator Default PartialEq Eq PartialOrd Ord AsRef \
                                    AsMut Into From TryFrom TryInto ToString ToOwned Unpin Future IntoFuture"
                                }
                                N::V => {
                                    "Some None Ok Err Box Vec String drop size_of size_of_val align_of align_of_val"
                                }
                                N::M => "",
                            }
                            .split(' ')
                            .any(|w| w == text)
                            {
                                D::Ext(format!("std::{text}").into())
                            } else {
                                return Found::No(0);
                            }
                        }
                    }
                }
            }
        };
        while k < segs.len() {
            let name = segs[k].name;
            let n1 = if k + 1 == segs.len() { n } else { N::T };
            let i = match cur {
                D::Ext(p) => match longer(&p, self.syms.text(name)) {
                    Some(d) => {
                        cur = d;
                        k += 1;
                        continue;
                    }
                    None => return Found::No(k),
                },
                D::It(i) => i,
            };
            match self.its[i].n.kind {
                Kind::Mod => match self.choose(self.at(i, n1, name), Some(home)) {
                    Err(()) => return Found::Two(k),
                    Ok(None) => return Found::No(k),
                    Ok(Some(d)) => cur = d,
                },
                Kind::Struct | Kind::Enum | Kind::Union => {
                    if self.its[i].n.kind == Kind::Enum
                        && let Some(v) = self.member(i, n1, name).first()
                    {
                        cur = D::It(*v);
                        k += 1;
                        continue;
                    }
                    let g = self.tys(f, t, &segs[k - 1].args);
                    return Found::In(Rc::new(Ty::Named(D::It(i), g)), name);
                }
                Kind::Trait => {
                    return match self.member(i, n1, name).first() {
                        Some(x) => Found::Def(D::It(*x)),
                        None => Found::In(Rc::new(Ty::Infer), name),
                    }
                }
                Kind::Type => {
                    let g = self.tys(f, t, &segs[k - 1].args);
                    let t = self.target(f, i, &g);
                    return self.inside(&t, name);
                }
                _ => return Found::No(k),
            }
            k += 1;
        }
        Found::Def(cur)
    }
    fn is_const(&self, d: &D) -> Option<usize> {
        match d {
            D::It(i)
                if self.its[*i].n.kind == Kind::Const
                    && !matches!(self.its[self.its[*i].scope].n.kind, Kind::Trait | Kind::Impl) =>
            {
                Some(*i)
            }
            _ => None,
        }
    }
    fn eval(&self, f: &mut From, t: &[Token], e: &Expr) -> Num {
        match e {
            Expr::Opaque => Num::Unknown,
            Expr::Num(k) => number(self.syms.text(Sym(t[*k as usize].val))).map_or(Num::Unknown, Num::Is),
            Expr::Neg(x) => match self.eval(f, t, x) {
                Num::Is(x) => Num::Is(x.wrapping_neg()),
                x => x,
            },
            Expr::Bin(op, a, b) => {
                let (a, b) = (self.eval(f, t, a), self.eval(f, t, b));
                if a == Num::Bad || b == Num::Bad {
                    return Num::Bad;
                }
                let (Num::Is(a), Num::Is(b)) = (a, b) else {
                    return Num::Unknown;
                };
                let small = (0..128).contains(&b);
                let r = match op {
                    b'+' => a.checked_add(b),
                    b'-' => a.checked_sub(b),
                    b'*' => a.checked_mul(b),
                    b'/' => a.checked_div(b),
                    b'%' => a.checked_rem(b),
                    b'&' => Some(a & b),
                    b'|' => Some(a | b),
                    b'<' => small.then(|| a << b),
                    _ => small.then(|| a >> b),
                };
                r.map_or_else(
                    || {
                        self.complain(f, 0, "this operation fails", kw::NONE);
                        Num::Bad
                    },
                    Num::Is,
                )
            }
            Expr::Path(p) => {
                let was = std::mem::replace(&mut f.quiet, true);
                let r = self.path(f, t, p, N::V);
                f.quiet = was;
                if f.bad {
                    return Num::Bad;
                }
                match r {
                    Found::No(_) | Found::Two(_) => Num::Bad,
                    Found::Def(d) => match self.is_const(&d) {
                        Some(i) => {
                            f.rings.push(i);
                            self.num(i).unwrap_or(Num::Bad)
                        }
                        None => Num::Unknown,
                    },
                    _ => Num::Unknown,
                }
            }
        }
    }
    fn num(&self, i: usize) -> Option<Num> {
        if let Some(n) = self.nums.borrow().get(&i) {
            return *n;
        }
        self.nums.borrow_mut().insert(i, None);
        let it = &self.its[i];
        let mut f = From {
            it: i,
            scope: self.chain(it.scope)[0],
            params: vec![],
            me: None,
            body: true,
            fixed: None,
            quiet: false,
            bad: false,
            rings: vec![],
            made: 0,
        };
        let t = self.body(i);
        let r = if it.n.kind == Kind::Static
            || matches!(self.its[it.scope].n.kind, Kind::Trait | Kind::Impl)
            || t.is_empty()
        {
            Num::Unknown
        } else {
            self.eval(&mut f, t, &const_expr(t))
        };
        self.refs.borrow_mut().insert(i, f.rings);
        self.nums.borrow_mut().insert(i, Some(r));
        Some(r)
    }
    fn traits_at(&self, s: usize) -> Rc<BTreeSet<usize>> {
        if let Some(t) = self.trait_sets.borrow().get(&s) {
            return t.clone();
        }
        let mut out = BTreeSet::new();
        for m in self.chain(s) {
            for ((n, name), cs) in &self.its[m].table {
                if *n != N::T {
                    continue;
                }
                let found: Vec<D> = if *name == kw::UNDERSCORE {
                    cs.iter().map(|c| c.1.clone()).collect()
                } else {
                    self.choose(cs.iter().cloned().collect(), None)
                        .ok()
                        .flatten()
                        .into_iter()
                        .collect()
                };
                for d in found {
                    if let D::It(i) = d
                        && self.its[i].n.kind == Kind::Trait
                    {
                        out.insert(i);
                    }
                }
            }
        }
        let out = Rc::new(out);
        self.trait_sets.borrow_mut().insert(s, out.clone());
        out
    }
    fn methods(&self, s: usize, n: Sym) -> Vec<usize> {
        self.traits_at(s).iter().flat_map(|t| self.member(*t, N::V, n)).collect()
    }
    /// For types that no list of implementations can be asked about: `None`.
    fn outermost(&self, t: &Ty) -> Option<Rc<Ty>> {
        let none = || Rc::new(Ty::Never);
        Some(Rc::new(match t {
            Ty::Par(_) => return None,
            Ty::Named(d, _) => Ty::Named(d.clone(), vec![]),
            Ty::Prim(p) => Ty::Prim(*p),
            Ty::Ref(m, _) => Ty::Ref(*m, none()),
            Ty::Ptr(m, _) => Ty::Ptr(*m, none()),
            Ty::Tup(v) => Ty::Tup(vec![none(); v.len()]),
            Ty::Slice(_) => Ty::Slice(none()),
            Ty::Arr(..) => Ty::Arr(none(), Num::Bad),
            Ty::Fun(_) => Ty::Fun(vec![]),
            Ty::Dyn(_) => Ty::Dyn(vec![]),
            Ty::Imp(_) => Ty::Imp(vec![]),
            Ty::Proj(..) => Ty::Proj(none(), kw::NONE),
            Ty::Lit(_) => Ty::Lit(kw::NONE),
            t => t.clone(),
        }))
    }
    fn impls(&self, tr: &D, t: &Ty) -> Vec<usize> {
        let h = self.outermost(t);
        let mut v = self.boxes.get(&(tr.clone(), None)).cloned().unwrap_or_default();
        if h.is_some() {
            v.extend(self.boxes.get(&(tr.clone(), h)).into_iter().flatten())
        }
        v
    }

    // ---- bodies
    fn check(&self, i: usize) -> Rc<Bd> {
        if let Some(b) = self.bodies.borrow().get(&i) {
            return b.clone();
        }
        let mut b = Bd::default();
        if self.its[i].n.flags & flag::HAS_BODY != 0 {
            let t = self.body(i);
            let base = self.its[i].n.body.0;
            let (mut blocks, mut skip) = (vec![], vec![]);
            let mut todo = self.its[i].kids.clone();
            while let Some(k) = todo.pop() {
                let w = self.its[k].n.whole;
                let r = (w.0 - base, w.1 - base);
                if self.its[k].n.kind == Kind::Block {
                    blocks.push((r, k));
                    todo.extend(&self.its[k].kids)
                } else if r.1 as usize <= t.len() {
                    skip.push(r)
                }
            }
            skip.sort();
            let mut f = self.full(i);
            let mut out = (BTreeSet::new(), vec![], hash_tokens(t, &self.syms), BTreeSet::new());
            let len = t.len() as u32;
            self.walk(&mut f, t, (0, len), &skip, &blocks, &mut out, 0);
            b.line = format!("{:x} [{}]", hash_tokens(t, &self.syms), out.0.into_iter().collect::<Vec<_>>().join("; "));
            (b.calls, b.code) = (out.1, out.2);
        }
        let b = Rc::new(b);
        self.bodies.borrow_mut().insert(i, b.clone());
        b
    }
    #[allow(clippy::type_complexity)]
    fn walk(
        &self,
        f: &mut From,
        t: &[Token],
        r: Range,
        skip: &[Range],
        blocks: &[(Range, usize)],
        out: &mut (BTreeSet<String>, Vec<Cl>, u64, BTreeSet<String>),
        depth: u32,
    ) {
        let mut events = vec![];
        scan(t, r, skip, &mut |e| events.push(e));
        let home = f.scope;
        let base = self.its[f.it].n.body.0;
        for e in events {
            let tok = match &e {
                Event::Path(p, _) | Event::Macro(p, _) => p.tok,
                Event::Method(k, _) => *k,
            };
            let here = f.fixed.unwrap_or(tok);
            let block = blocks
                .iter()
                .filter(|b| b.0 .0 <= here && here < b.0 .1)
                .min_by_key(|b| b.0 .1 - b.0 .0)
                .map(|b| b.1);
            f.scope = block.unwrap_or(home);
            match e {
                Event::Method(_, n) => {
                    let m = self.methods(f.scope, n);
                    if !m.is_empty() {
                        out.0.insert(format!(".{} {}", self.syms.text(n), self.list(&m)));
                    }
                }
                Event::Path(p, after) => self.mention(f, t, &p, after, out),
                Event::Macro(p, inner) => {
                    let name = p.segs.last().map_or(kw::NONE, |s| s.name);
                    let text = self.syms.text(name);
                    let one = p.start == Start::Plain && p.segs.len() == 1;
                    let mut set: BTreeSet<D> = BTreeSet::new();
                    if one {
                        let (list, pos) = match block {
                            None => (self.its[f.it].list, self.its[f.it].pos),
                            Some(b) => (
                                b,
                                self.its[b]
                                    .kids
                                    .iter()
                                    .filter(|k| self.its[**k].n.whole.0 < base + here)
                                    .map(|k| self.its[*k].pos + 1)
                                    .max()
                                    .unwrap_or(0),
                            ),
                        };
                        let (d, mut hidden) = self.in_force(list, pos, name);
                        set.extend(d.into_iter().map(D::It));
                        for s in self.chain_for(f.scope, N::M) {
                            if hidden {
                                break;
                            }
                            set.extend(self.at(s, N::M, name).into_iter().map(|c| c.1));
                            hidden = self.its[s].own.contains(&(N::M, name))
                        }
                    } else {
                        match self.path(f, t, &p, N::M) {
                            Found::Def(d) => {
                                set.insert(d);
                            }
                            Found::Two(_) => {
                                self.complain(f, tok, "ambiguous macro", name);
                                continue;
                            }
                            _ => {}
                        }
                    }
                    let set: Vec<D> = set
                        .into_iter()
                        .filter(|d| !matches!(d, D::It(i) if self.its[*i].n.kind != Kind::MacroDef))
                        .collect();
                    if set.len() > 1 {
                        self.complain(f, tok, "ambiguous macro", name);
                        continue;
                    }
                    let args = &t[inner.0 as usize..inner.1 as usize];
                    match set.first() {
                        None if one && std_macro(text) => {
                            let lit = args.first().filter(|t| t.t == T::Str).map(|t| Sym(t.val));
                            let word = lit.map(|l| self.syms.text(l).trim_matches('"').to_string());
                            match (text, word) {
                                ("line", _) => out.2 = mix(out, self.line(f.it, base + here).1 as u64),
                                ("env", Some(w)) => {
                                    if !self.disk.env.contains_key(&w) {
                                        self.complain(f, tok, "environment variable not defined", lit.unwrap())
                                    }
                                }
                                ("include_str" | "include_bytes", Some(w)) => {
                                    let mut m = self.module(f.scope);
                                    while self.its[m].file.is_none() {
                                        m = self.its[m].scope
                                    }
                                    let p = resolve(&up(self.its[m].file.as_ref().unwrap()), &w);
                                    match self.disk.files.get(p.as_str()) {
                                        Some(x) => out.2 = mix(out, text_hash(0, x)),
                                        None => self.complain(f, tok, "couldn't read", lit.unwrap()),
                                    }
                                }
                                _ => {}
                            }
                            if text != "line" && text != "env" {
                                self.walk(f, t, inner, skip, blocks, out, depth)
                            }
                        }
                        None => self.complain(f, tok, "cannot find macro", name),
                        Some(d) => {
                            out.0.insert(format!("{}!", self.show(d)));
                            let D::It(m) = d else {
                                self.walk(f, t, inner, skip, blocks, out, depth);
                                f.scope = home;
                                continue;
                            };
                            f.made += 1;
                            if depth >= 32 || f.made > MOST_MACROS {
                                self.complain(f, tok, "too deep", name);
                                continue;
                            }
                            match rules::expand(self.body(*m), args, self.roots[self.its[*m].krate].0) {
                                None => self.complain(f, tok, "no rules expected these tokens in", name),
                                Some(x) => {
                                    out.2 = mix(out, hash_tokens(&x, &self.syms));
                                    let was = f.fixed.replace(here);
                                    self.walk(f, &x, (0, x.len() as u32), &[], blocks, out, depth + 1);
                                    f.fixed = was
                                }
                            }
                        }
                    }
                }
            }
        }
        f.scope = home;
    }
    fn mention(
        &self,
        f: &mut From,
        t: &[Token],
        p: &PathAst,
        after: After,
        out: &mut (BTreeSet<String>, Vec<Cl>, u64, BTreeSet<String>),
    ) {
        let first = p.segs[0].name;
        let one = p.segs.len() == 1 && p.start == Start::Plain && p.of.is_none();
        let small = self
            .syms
            .text(first)
            .chars()
            .next()
            .is_some_and(|c| c.is_lowercase() || c == '_');
        if one && small && after != After::Call {
            return;
        }
        let (n1, n2) = if after == After::Struct {
            (N::T, N::V)
        } else {
            (N::V, N::T)
        };
        let mut r = self.path(f, t, p, n1);
        if let Found::No(k) = r
            && k + 1 == p.segs.len()
        {
            let q = self.path(f, t, p, n2);
            if !matches!(q, Found::No(_)) {
                r = q
            }
        }
        let given = self.tys(f, t, &p.segs.last().unwrap().args);
        let mine = f.params.len();
        let fill = |given: &[Rc<Ty>], from: usize, n: usize| -> Vec<Rc<Ty>> {
            if given.len() == n {
                given.to_vec()
            } else {
                (from..from + n)
                    .map(|k| Rc::new(if k < mine { Ty::Par(k) } else { Ty::Tup(vec![]) }))
                    .collect()
            }
        };
        match r {
            Found::No(k) => {
                if !(one && small) {
                    self.complain(f, p.tok, "cannot find", p.segs.get(k).map_or(first, |s| s.name))
                }
            }
            Found::Two(k) => self.complain(f, p.tok, "ambiguous name", p.segs[k].name),
            Found::Type(_) => {}
            Found::Def(d) => {
                out.0.insert(self.show(&d));
                if let Some(c) = self.is_const(&d) {
                    let v = self.num(c).unwrap_or(Num::Bad);
                    if out.3.insert(format!("c{c}"))
                        && let Num::Is(v) = v
                    {
                        out.2 = fx((out.2, v))
                    }
                    out.0.insert(format!("{} = {}", self.show(&d), num(v)));
                    return;
                }
                let D::It(i) = d else { return };
                let of = match self.its[i].n.kind {
                    Kind::Struct | Kind::Union => i,
                    Kind::Variant => self.its[i].scope,
                    Kind::Fn if after == After::Call => {
                        let s = self.its[i].scope;
                        out.1.push(if self.its[s].n.kind == Kind::Trait {
                            Cl::Tr(Rc::new(Ty::Infer), self.its[i].n.name, vec![i])
                        } else {
                            Cl::Fun(i, fill(&given, 0, self.sig(i).unwrap().params.len()))
                        });
                        return;
                    }
                    _ => return,
                };
                if after != After::Nothing {
                    let h = hash_tokens(self.body(of), &self.syms);
                    out.0.insert(format!("{} made of {h:x}", self.paths[of]));
                    if out.3.insert(format!("f{of}")) {
                        out.2 = fx((out.2, h))
                    }
                }
            }
            Found::In(ty, name) => {
                let mut own: Vec<usize> = match &*ty {
                    Ty::Named(d, _) => self
                        .own
                        .get(d)
                        .into_iter()
                        .flatten()
                        .flat_map(|i| self.member(*i, N::V, name).into_iter().chain(self.member(*i, N::T, name)))
                        .collect(),
                    _ => vec![],
                };
                own.sort();
                let any = matches!(&*ty, Ty::Par(_) | Ty::Infer | Ty::Opaque | Ty::Bad | Ty::Proj(..));
                let theirs: Vec<usize> = if own.is_empty() {
                    self.methods(f.scope, name)
                        .into_iter()
                        .filter(|m| any || !self.impls(&D::It(self.its[*m].scope), &ty).is_empty())
                        .collect()
                } else {
                    vec![]
                };
                out.0.insert(format!(
                    "{}::{} {}",
                    self.show_ty(&ty),
                    self.syms.text(name),
                    self.list(if own.is_empty() { &theirs } else { &own })
                ));
                if after != After::Call {
                    return;
                }
                for i in &own {
                    if self.its[*i].n.kind != Kind::Fn {
                        continue;
                    }
                    let outer = self.sig(self.its[*i].scope).unwrap().params.len();
                    let all = self.sig(*i).unwrap().params.len();
                    let Ty::Named(_, g) = &*ty else { continue };
                    let mut a = fill(g, 0, outer);
                    a.extend(fill(&given, outer, all - outer));
                    out.1.push(Cl::Fun(*i, a))
                }
                if own.is_empty() && !theirs.is_empty() {
                    out.1.push(Cl::Tr(ty, name, theirs))
                }
            }
        }
    }
    fn callees(&self, i: usize, args: &[Rc<Ty>]) -> BTreeSet<(usize, Vec<Rc<Ty>>)> {
        let mut out = BTreeSet::new();
        let unit = Rc::new(Ty::Tup(vec![]));
        for c in &self.check(i).calls {
            match c {
                Cl::Fun(j, g) => {
                    out.insert((*j, g.iter().map(|t| put(t, args)).collect()));
                }
                Cl::Tr(t, name, items) => {
                    let t = put(t, args);
                    if matches!(*t, Ty::Par(_)) {
                        continue;
                    }
                    let fit: Vec<(usize, usize)> = items
                        .iter()
                        .flat_map(|m| self.impls(&D::It(self.its[*m].scope), &t).into_iter().map(|x| (*m, x)))
                        .collect();
                    if fit.len() != 1 {
                        continue;
                    }
                    let (m, x) = fit[0];
                    if let Some(g) = self
                        .member(x, N::V, *name)
                        .into_iter()
                        .find(|g| self.its[*g].n.kind == Kind::Fn)
                    {
                        let outer = self.sig(x).unwrap().params.len();
                        let mut a = vec![unit.clone(); self.sig(g).unwrap().params.len()];
                        if let Ty::Named(_, p) = &*t
                            && p.len() == outer
                        {
                            a[..outer].clone_from_slice(p)
                        }
                        out.insert((g, a));
                    } else if self.its[m].n.kind == Kind::Fn && self.its[m].n.flags & flag::HAS_BODY != 0 {
                        let mut a = vec![unit.clone(); self.sig(m).unwrap().params.len()];
                        a[0] = t;
                        out.insert((m, a));
                    }
                }
            }
        }
        out
    }

    /// `<A as B>::C` as the outermost type of an implementation: B, A and C.
    fn open(&self, i: usize) -> Option<(usize, Rc<Ty>, Sym)> {
        let s = self.sig(i).unwrap();
        let t = self.head(i);
        let h = head(Kind::Impl, t);
        let (Some(TyAst::Path(p)), Some(Ty::Proj(me, name))) = (&h.output, s.out.as_deref()) else {
            return None;
        };
        let n = p.of.as_ref()?.1;
        if n == 0 || p.segs.len() != n + 1 {
            return None;
        }
        let of = PathAst { tok: p.tok, start: p.start, segs: p.segs[..n].to_vec(), of: None };
        let mut f = From {
            it: i,
            scope: self.chain(self.its[i].scope)[0],
            params: s.params.clone(),
            me: s.out.clone(),
            body: false,
            fixed: None,
            quiet: true,
            bad: false,
            rings: vec![],
            made: 0,
        };
        match self.path(&mut f, t, &of, N::T) {
            Found::Def(D::It(b)) if self.its[b].n.kind == Kind::Trait => Some((b, me.clone(), *name)),
            _ => None,
        }
    }
    /// The implementations whose headers ask for others, each when all of the trait that it asks for are placed.
    fn place_open(&mut self, out: &mut BTreeSet<String>) {
        let mut left = vec![];
        for i in 0..self.its.len() {
            if self.its[i].n.kind != Kind::Impl {
                continue;
            }
            let Some((asks, me, name)) = self.open(i) else { continue };
            let what = |what: &str| self.error(i, self.its[i].n.head.0, &format!("{what} `{}`", self.syms.text(name)));
            match self.sig(i).unwrap().of {
                Some(of) => left.push((i, of, asks, me, name)),
                None => what("no nominal type found for"),
            }
        }
        // Which trait leads to which, by all ways.
        let mut leads: BTreeSet<(D, D)> = left.iter().map(|l| (l.1.clone(), D::It(l.2))).collect();
        loop {
            let more: Vec<(D, D)> = leads
                .iter()
                .flat_map(|a| leads.iter().filter(|b| a.1 == b.0).map(|b| (a.0.clone(), b.1.clone())))
                .filter(|x| !leads.contains(x))
                .collect();
            if more.is_empty() {
                break;
            }
            leads.extend(more);
        }
        left.retain(|l| {
            let ring = leads.contains(&(l.1.clone(), l.1.clone()));
            if ring {
                self.error(l.0, self.its[l.0].n.head.0, &format!("cycle for `{}`", self.syms.text(l.4)))
            }
            !ring
        });
        while let Some(k) = (0..left.len()).find(|k| left.iter().all(|other| other.1 != D::It(left[*k].2))) {
            let (i, of, asks, me, name) = left.remove(k);
            let mut found = BTreeSet::new();
            for x in self.impls(&D::It(asks), &me) {
                for m in self.member(x, N::T, name) {
                    if self.its[m].n.kind == Kind::Type
                        && let Some(t) = self.sig(m).and_then(|s| s.out)
                    {
                        found.insert(put(&t, &[]));
                    }
                }
            }
            let what = |what: &str| self.error(i, self.its[i].n.head.0, &format!("{what} `{}`", self.syms.text(name)));
            if found.len() > 1 {
                what("ambiguous name");
                continue;
            }
            let Some(t) = found.pop_first() else {
                what("cannot find");
                continue;
            };
            out.insert(format!("{} stands at {}", self.paths[i], self.show_ty(&t)));
            let h = self.outermost(&t);
            self.boxes.entry((of, h)).or_default().push(i);
        }
        assert!(left.is_empty());
    }

    // ---- the whole answer
    fn meaning(&mut self) -> Vec<String> {
        let n = self.its.len();
        self.paths = vec![String::new(); n];
        for (name, r) in self.roots.clone() {
            self.paths[r] = self.syms.text(name).into();
            self.name_kids(r, &self.paths[r].clone(), &mut HashMap::new())
        }
        for i in 0..n {
            if self.its[i].scope == NOWHERE {
                continue;
            }
            for s in self.spaces(i) {
                if self.its[i].n.name != kw::UNDERSCORE {
                    let k = (self.its[i].scope, *s, self.its[i].n.name);
                    self.by_name.entry(k).or_default().push(i)
                }
            }
        }
        for i in 0..n {
            if self.its[i].n.kind != Kind::Impl || self.open(i).is_some() {
                continue;
            }
            let s = self.sig(i).unwrap();
            let Some(t) = &s.out else { continue };
            match &s.of {
                Some(d) => {
                    let h = self.outermost(t);
                    self.boxes.entry((d.clone(), h)).or_default().push(i)
                }
                None => {
                    if let Ty::Named(d, _) = &**t {
                        self.own.entry(d.clone()).or_default().push(i)
                    }
                }
            }
        }
        let mut out = BTreeSet::new();
        self.place_open(&mut out);
        let mut todo = vec![];
        for i in 0..n {
            let it = &self.its[i];
            let p = &self.paths[i];
            if let Some(w) = it.trouble {
                if it.is_exp.is_some() {
                    self.error(it.list, self.its[it.list].n.whole.0, w)
                } else if it.scope != NOWHERE {
                    self.error(i, it.n.whole.0, w)
                } else {
                    self.errors
                        .borrow_mut()
                        .insert(format!("error {}:0 {w}", crate_root(self.disk, it.krate)));
                }
            }
            if it.is_exp.is_some() || it.scope == NOWHERE {
                continue;
            }
            let (f, l) = self.line(i, it.n.whole.0);
            out.insert(format!("item {p} at {f}:{l}"));
            match it.n.kind {
                Kind::Bad => self.error(i, it.n.whole.0, "expected an item"),
                Kind::Call => match it.kids.len() {
                    0 => self.error(i, it.n.whole.0, &format!("cannot find macro `{}`", self.syms.text(it.n.name))),
                    1 => {}
                    _ => self.error(i, it.n.whole.0, &format!("ambiguous macro `{}`", self.syms.text(it.n.name))),
                },
                Kind::Use => {
                    for (l, leaf) in it.n.leaves.iter().enumerate() {
                        let each: Vec<Vec<D>> = if leaf.glob {
                            vec![self.leads(i, l, N::T).into_iter().collect()]
                        } else {
                            [N::T, N::V, N::M]
                                .iter()
                                .map(|n| self.leads(i, l, *n).into_iter().collect())
                                .collect()
                        };
                        let last = leaf.path.last().copied().unwrap_or(kw::NONE);
                        if each.iter().all(|e| e.is_empty()) {
                            self.error(i, it.n.whole.0, &format!("unresolved import `{}`", self.syms.text(last)))
                        }
                        if each.iter().any(|e| e.len() > 1) {
                            self.error(i, it.n.whole.0, &format!("ambiguous name `{}`", self.syms.text(last)))
                        }
                        out.insert(format!(
                            "{p} {l} is {}",
                            each.iter()
                                .map(|e| {
                                    let mut v: Vec<String> = e.iter().map(|d| self.show(d)).collect();
                                    v.sort();
                                    v.join(",")
                                })
                                .collect::<Vec<_>>()
                                .join("|")
                                .trim_end_matches('|')
                        ));
                    }
                }
                Kind::Fn
                | Kind::Struct
                | Kind::Enum
                | Kind::Union
                | Kind::Trait
                | Kind::Type
                | Kind::Impl
                | Kind::Const
                | Kind::Static => {
                    let s = self.sig(i).unwrap();
                    let mut b: Vec<String> = s.bounds.iter().map(|d| self.show(d)).collect();
                    b.sort();
                    out.insert(format!(
                        "{p} <{}> ({}) -> {} where {}{}",
                        s.params.len(),
                        s.ins.iter().map(|t| self.show_ty(t)).collect::<Vec<_>>().join(", "),
                        s.out.as_ref().map_or("()".into(), |t| self.show_ty(t)),
                        b.join(" + "),
                        s.of.as_ref().map_or(String::new(), |d| format!(" implements {}", self.show(d)))
                    ));
                }
                _ => {}
            }
            match it.n.kind {
                Kind::Struct | Kind::Enum | Kind::Union => {
                    let mut f = self.full(i);
                    let cfg = self.cfgs[it.krate].clone();
                    let off = |a: &[Token]| {
                        let mut a = a.to_vec();
                        let n = a.len() as u32;
                        a.extend([Token::ident(kw::USE), Token::ident(kw::STD), Token::punct(b';', false)]);
                        n > 0 && outline(&mut a, &mut vec![], (0, n + 3), &cfg).is_empty()
                    };
                    let v: Vec<String> = fields(it.n.kind, self.body(i), &off)
                        .iter()
                        .map(|(n, x)| {
                            format!("{}: {}", self.syms.text(*n), {
                                let t = self.ty(&mut f, self.body(i), x);
                                self.show_ty(&t)
                            })
                        })
                        .collect();
                    out.insert(format!("{p} {{{}}}", v.join(", ")));
                }
                Kind::Fn | Kind::Const | Kind::Static => {
                    let b = self.check(i);
                    out.insert(format!("{p} does {}", b.line));
                    if it.n.kind != Kind::Fn {
                        out.insert(format!("{p} = {}", num(self.num(i).unwrap())));
                    } else if {
                        let s = &self.its[it.scope].n;
                        it.n.flags & flag::HAS_BODY != 0
                            && it.n.flags & flag::GENERIC == 0
                            && match s.kind {
                                Kind::Mod => it.n.vis == Vis::Pub || it.n.name == kw::MAIN,
                                Kind::Impl => s.flags & flag::GENERIC == 0,
                                _ => false,
                            }
                    } {
                        todo.push((i, vec![]))
                    }
                }
                _ => {}
            }
        }
        let mut seen: BTreeSet<(usize, Vec<Rc<Ty>>)> = todo.iter().cloned().collect();
        while let Some((i, a)) = todo.pop() {
            let name = |i: usize, a: &[Rc<Ty>]| {
                format!("{}<{}>", self.paths[i], a.iter().map(|t| self.show_ty(t)).collect::<Vec<_>>().join(", "))
            };
            if a.iter().any(|t| depth(t) > DEEPEST_TYPE) {
                self.error(i, self.its[i].n.head.0, &format!("too deep `{}`", self.syms.text(self.its[i].n.name)));
                out.insert(format!("code {} 0 calls ", name(i, &a)));
                continue;
            }
            let c = self.callees(i, &a);
            let mut v: Vec<String> = c.iter().map(|(i, a)| name(*i, a)).collect();
            v.sort();
            out.insert(format!("code {} {:x} calls {}", name(i, &a), self.check(i).code, v.join(" ")));
            for x in c {
                if seen.insert(x.clone()) {
                    todo.push(x)
                }
            }
        }
        let refs = self.refs.borrow();
        for i in refs.keys() {
            let mut seen = BTreeSet::new();
            let mut todo = refs[i].clone();
            while let Some(j) = todo.pop() {
                if seen.insert(j) {
                    todo.extend(refs.get(&j).into_iter().flatten())
                }
            }
            if seen.contains(i) {
                self.error(*i, self.its[*i].n.whole.0, "cycle")
            }
        }
        out.insert(format!("exit {}", !self.errors.borrow().is_empty() as u8));
        out.extend(self.errors.borrow().iter().cloned());
        out.into_iter().collect()
    }
    fn name_kids(&mut self, list: usize, path: &str, seen: &mut HashMap<String, usize>) {
        for k in self.its[list].kids.clone() {
            let kind = self.its[k].n.kind;
            if kind == Kind::Exp {
                self.name_kids(k, path, seen);
                continue;
            }
            let label = format!("{} {}", format!("{kind:?}").to_lowercase(), self.syms.text(self.its[k].n.name));
            let n = seen.entry(label.clone()).or_default();
            self.paths[k] = if *n == 0 {
                format!("{path}::{label}")
            } else {
                format!("{path}::{label}#{n}")
            };
            *n += 1;
            if kind == Kind::Call {
                self.name_kids(k, path, seen)
            } else {
                self.name_kids(k, &self.paths[k].clone(), &mut HashMap::new())
            }
        }
    }
    fn show(&self, d: &D) -> String {
        match d {
            D::It(i) => self.paths[*i].clone(),
            D::Ext(p) => {
                let mut h = 0;
                for (k, s) in p.split("::").enumerate() {
                    h = text_hash(if k == 0 { 0 } else { h >> 37 }, s)
                }
                format!("ext {}#{:x}", p.rsplit("::").next().unwrap(), h >> 37)
            }
        }
    }
    fn list(&self, v: &[usize]) -> String {
        let mut v: Vec<&str> = v.iter().map(|i| &*self.paths[*i]).collect();
        v.sort();
        format!("({})", v.join(", "))
    }
    fn show_ty(&self, t: &Ty) -> String {
        let l = |v: &[Rc<Ty>]| v.iter().map(|t| self.show_ty(t)).collect::<Vec<_>>().join(", ");
        let ds = |v: &[D]| {
            let mut v: Vec<String> = v.iter().map(|d| self.show(d)).collect();
            v.sort();
            v.join(" + ")
        };
        match t {
            Ty::Named(d, a) => format!("{}<{}>", self.show(d), l(a)),
            Ty::Prim(s) => self.syms.text(*s).into(),
            Ty::Par(i) => format!("${i}"),
            Ty::Ref(m, t) => format!("&{}{}", if *m { "mut " } else { "" }, self.show_ty(t)),
            Ty::Ptr(m, t) => format!("*{}{}", if *m { "mut " } else { "" }, self.show_ty(t)),
            Ty::Tup(v) => format!("({})", l(v)),
            Ty::Slice(t) => format!("[{}]", self.show_ty(t)),
            Ty::Arr(t, n) => format!("[{}; {}]", self.show_ty(t), num(*n)),
            Ty::Fun(v) => format!("fn({})", l(v)),
            Ty::Dyn(v) => format!("dyn({})", ds(v)),
            Ty::Imp(v) => format!("impl({})", ds(v)),
            Ty::Proj(t, s) => format!("<{}>::{}", self.show_ty(t), self.syms.text(*s)),
            Ty::Lit(s) => self.syms.text(*s).into(),
            Ty::Never => "!".into(),
            Ty::Infer => "_".into(),
            Ty::Opaque => "?".into(),
            Ty::Bad => "{error}".into(),
        }
    }
}
fn mix(out: &(BTreeSet<String>, Vec<Cl>, u64, BTreeSet<String>), x: u64) -> u64 {
    fx((out.2, x))
}
fn num(n: Num) -> String {
    match n {
        Num::Is(i) => i.to_string(),
        Num::Unknown => "?".into(),
        Num::Bad => "{error}".into(),
    }
}
fn crate_root(disk: &Disk, k: usize) -> String {
    Plan::read(&disk.files[crate::language::plan::PLAN]).crates[k].root.clone()
}
fn depth(t: &Ty) -> u32 {
    1 + match t {
        Ty::Named(_, v) | Ty::Tup(v) | Ty::Fun(v) => v.iter().map(|t| depth(t)).max().unwrap_or(0),
        Ty::Ref(_, t) | Ty::Ptr(_, t) | Ty::Slice(t) | Ty::Arr(t, _) | Ty::Proj(t, _) => depth(t),
        _ => 0,
    }
}
fn put(t: &Rc<Ty>, a: &[Rc<Ty>]) -> Rc<Ty> {
    let all = |v: &[Rc<Ty>]| v.iter().map(|t| put(t, a)).collect();
    Rc::new(match &**t {
        Ty::Par(i) => return a.get(*i).cloned().unwrap_or_else(|| Rc::new(Ty::Infer)),
        Ty::Named(d, v) => Ty::Named(d.clone(), all(v)),
        Ty::Tup(v) => Ty::Tup(all(v)),
        Ty::Fun(v) => Ty::Fun(all(v)),
        Ty::Ref(m, t) => Ty::Ref(*m, put(t, a)),
        Ty::Ptr(m, t) => Ty::Ptr(*m, put(t, a)),
        Ty::Slice(t) => Ty::Slice(put(t, a)),
        Ty::Arr(t, n) => Ty::Arr(put(t, a), *n),
        Ty::Proj(t, s) => Ty::Proj(put(t, a), *s),
        _ => return t.clone(),
    })
}
