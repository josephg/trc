//! Items, macros and names of one crate, brought up to date by its only owner. A clean build is the edit of an
//! empty crate. What changed is said in `Delta`, as questions whose answer may differ now.
use super::{model::*, solve::*, syntax::*};
use derust_facts::FactId;
use std::{collections::BTreeMap, sync::Arc};

/// The files as they are now, and the variables. It stands for the disk and belongs to nobody here.
#[derive(Default, Clone)]
pub struct Disk {
    pub files: BTreeMap<Arc<str>, Arc<str>>,
    pub env: BTreeMap<String, String>,
}
pub struct Lexed {
    pub toks: Vec<Token>,
    pub lines: Vec<u32>,
    pub syms: Box<[Sym]>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum NameWay {
    /// solved in the edit, for every name of every module; after an edit only what may have changed
    Patch,
    /// the same, but the whole crate again
    Whole,
    /// when somebody asks, as facts
    Lazy,
}
pub struct Cx<'a> {
    pub syms: &'a Symbols,
    pub lexed: &'a std::sync::Mutex<Map<Arc<str>, Lexed>>,
    pub disk: &'a Disk,
    pub way: NameWay,
    /// whether edits will come, so that it pays to write down what was read
    pub edits: bool,
    /// whether symbols are counted already, so that a file must say which it has
    pub count: bool,
    pub new_fact: &'a (dyn Fn(ItemId, u8) -> FactId + Sync),
    /// A planted mistake: names that still have some support are not looked at again.
    pub support: bool,
}
#[derive(Default)]
pub struct Delta {
    /// Answers that may differ now.
    pub asks: Set<Ask32>,
    /// Cells whose texts changed; with tables also those whose solution did.
    pub cells: Set<Key>,
    /// Facts whose own text changed, facts that are new, facts whose item is gone.
    pub must: Vec<FactId>,
    pub born: Vec<FactId>,
    pub gone_facts: Vec<FactId>,
    pub gone: Vec<ItemId>,
    pub old_syms: Vec<Box<[Sym]>>,
    pub new_syms: Vec<Box<[Sym]>>,
    pub gone_impls: Vec<ItemId>,
    /// functions that may have become roots, or no longer are
    pub roots: Vec<ItemId>,
    calls: bool,
    texts: Set<ItemId>,
    reordered: bool,
    globs: Set<ItemId>,
    /// of macros, whose definitions or places changed
    names: Set<Sym>,
    scopes_gone: Vec<ItemId>,
    gone_leaves: Vec<LeafId>,
    pub calls_solved: usize,
    pub cells_solved: usize,
}
pub fn fact_kinds(k: Kind) -> usize {
    match k {
        Kind::Fn | Kind::Struct | Kind::Enum | Kind::Union => 2,
        Kind::Const | Kind::Static => 3,
        Kind::Type | Kind::Trait | Kind::Impl | Kind::Use => 1,
        _ => 0,
    }
}
/// Low, because a call that is ambiguous at every level doubles at every level.
pub const DEEPEST: usize = 10;

pub struct Front<'a> {
    pub c: &'a mut Crate,
    pub lower: &'a [Option<Box<Crate>>],
    pub cx: &'a Cx<'a>,
    pub d: Delta,
    /// nothing was known before
    pub first: bool,
    pub cfg_changed: bool,
    pub externs_changed: bool,
}

fn meet(a: &Set<Ask32>, b: &Set<Ask32>) -> bool {
    if a.len() < b.len() {
        a.iter().any(|x| b.contains(x))
    } else {
        b.iter().any(|x| a.contains(x))
    }
}
impl Crate {
    /// Can such changes elsewhere mean anything to its items, macros and names?
    pub fn concerned(&self, files: &[Arc<str>], asks: &Set<Ask32>, cells: &Set<Key>) -> bool {
        files.iter().any(|f| self.files.contains_key(f))
            || meet(&self.calls_read, asks)
            || cells
                .iter()
                .any(|k| self.watch.contains_key(k) || self.globbers.contains_key(&k.0))
    }
    pub fn new(id: usize, name: Sym, root_file: Arc<str>) -> Crate {
        Crate {
            id,
            name,
            root_file,
            root: ItemId::new(id, 0),
            items: vec![],
            free: vec![],
            srcs: vec![],
            free_srcs: vec![],
            cfg: Cfg::default(),
            externs: Map::default(),
            files: Map::default(),
            defs: Map::default(),
            calls: Set::default(),
            roots: Set::default(),
            calls_read: Set::default(),
            solving: false,
            globbers: Map::default(),
            watch: Map::default(),
            watched: Map::default(),
            glob_targets: Map::default(),
        }
    }
}
fn dirname(p: &str) -> &str {
    p.rfind('/').map_or("", |i| &p[..i])
}
fn join(d: &str, f: &str) -> String {
    let mut v: Vec<&str> = d.split('/').filter(|s| !s.is_empty()).collect();
    for s in f.split('/') {
        match s {
            "" | "." => {}
            ".." => {
                v.pop();
            }
            s => v.push(s),
        }
    }
    v.join("/")
}
/// Notes for solving macro calls: what was read decides whether they are solved again.
struct CallNotes<'x> {
    read: &'x mut Set<Ask32>,
    on: bool,
    lower: Option<View<'x>>,
    me: usize,
}
impl Notes for CallNotes<'_> {
    fn note(&mut self, a: Ask32) {
        if self.on {
            self.read.insert(a);
        }
    }
    fn known(&mut self, k: Key) -> Option<Vec<Cand>> {
        let v = self.lower?;
        if k.0.krate() == self.me {
            return None;
        }
        self.note(q::cell(k));
        Some(table(v, k))
    }
}
/// A cell from the solved tables.
pub fn table(v: View, k: Key) -> Vec<Cand> {
    let own = v.raw(k);
    if k.2 != kw::UNDERSCORE && own.iter().any(|(i, _)| written(&v, *i, k.0)) {
        let mut o: Vec<Cand> = own
            .iter()
            .filter(|(i, _)| written(&v, *i, k.0))
            .map(|&(i, _)| Cand { tag: Tag::Own, def: Def::item(i), vis: v.vis(i) })
            .collect();
        o.sort();
        return o;
    }
    v.names(k.0)
        .and_then(|n| n.table.get(&(k.1, k.2)))
        .map_or(vec![], |c| c.to_vec())
}
struct TableNotes<'x> {
    v: View<'x>,
    dirty: &'x Set<Key>,
    open: &'x Set<LeafId>,
    watch: Vec<(Key, LeafId)>,
    on: bool,
}
impl Notes for TableNotes<'_> {
    fn known(&mut self, k: Key) -> Option<Vec<Cand>> {
        (!self.dirty.contains(&k)).then(|| table(self.v, k))
    }
    fn watch(&mut self, k: Key, l: LeafId) {
        if self.on {
            self.watch.push((k, l))
        }
    }
    fn targets(&mut self, l: LeafId) -> Option<Vec<ItemId>> {
        let me = self.v.me.unwrap();
        if l.0.krate() != me.id {
            return self.v.krate(l.0.krate()).glob_targets.get(&l).cloned();
        }
        if self.open.contains(&l) {
            None
        } else {
            me.glob_targets.get(&l).cloned()
        }
    }
}

impl<'a> Front<'a> {
    fn view(&self) -> View<'_> {
        View { crates: self.lower, me: Some(self.c) }
    }
    fn it(&self, i: ItemId) -> &Item {
        self.c.items[i.ix()].as_ref().unwrap()
    }
    fn mt(&mut self, i: ItemId) -> &mut Item {
        self.c.items[i.ix()].as_mut().unwrap()
    }
    /// The answer to this may differ now. When everything is new there is nobody to be told.
    fn ask(&mut self, a: Ask32) {
        if !self.first {
            self.d.asks.insert(a);
        }
    }
    fn exists(&self, i: ItemId) -> bool {
        self.c.items.get(i.ix()).is_some_and(|x| x.is_some())
    }

    /// `files`: those that changed. `below`: what changed in the crates below.
    pub fn run(mut self, files: &[Arc<str>], below: (&Set<Ask32>, &Set<Key>)) -> Delta {
        let cfg_changed = self.cfg_changed;
        if self.first {
            self.root()
        } else {
            let mut mods: Vec<ItemId> = if cfg_changed {
                self.c.files.values().flatten().copied().collect()
            } else {
                files.iter().filter_map(|f| self.c.files.get(f)).flatten().copied().collect()
            };
            mods.sort();
            mods.dedup();
            for m in mods {
                if self.exists(m) && self.it(m).flags & flag::FILE != 0 {
                    self.load(m, cfg_changed)
                }
            }
            if cfg_changed {
                self.ask(q::cfg(self.c.id));
                self.d.calls = true
            }
        }
        self.say();
        let again = self.d.calls
            || self.d.reordered
            || self.externs_changed
            || meet(&self.c.calls_read, &self.d.asks)
            || meet(&self.c.calls_read, below.0);
        if again {
            self.solve_calls(below.0)
        }
        if self.cx.way != NameWay::Lazy {
            self.tables(below.1)
        }
        self.say();
        self.d
    }
    /// Turns what was touched into questions.
    fn say(&mut self) {
        if self.first {
            return;
        }
        self.d.asks.extend(self.d.cells.iter().map(|k| q::cell(*k)));
        self.d.asks.extend(self.d.globs.iter().map(|g| q::globs(*g)));
        self.d.asks.extend(self.d.texts.iter().map(|t| q::text(*t)));
        if self.d.reordered {
            self.d.names.extend(self.c.defs.keys())
        }
        self.d.asks.extend(self.d.names.iter().map(|n| q::defs(self.c.id, *n)));
    }
    fn root(&mut self) {
        let f = self.c.root_file.clone();
        let dir = dirname(&f).to_string();
        self.c.items.push(Some(Item {
            kind: Kind::Mod,
            name: self.c.name,
            vis: Vis::Pub,
            flags: flag::FILE,
            scope: NO_ITEM,
            list: NO_ITEM,
            pos: 0,
            src: u32::MAX,
            whole: (0, 0),
            head: (0, 0),
            body: (0, 0),
            kids: vec![],
            leaves: vec![],
            path: None,
            names: Some(Box::default()),
            place: Some(Box::new(Place {
                dir: dir.clone(),
                file_dir: dir,
                file: None,
                wanted: vec![f],
                problem: None,
                src: u32::MAX,
            })),
            facts: [None; 3],
            def: Def::item(NO_ITEM),
            live: true,
            problem: None,
            calls: 0,
        }));
        self.load(self.c.root, false);
    }

    // ---- files
    fn add_src(&mut self, s: Src) -> u32 {
        if !s.syms.is_empty() {
            self.d.new_syms.push(s.syms.clone())
        }
        if let Some(i) = self.c.free_srcs.pop() {
            self.c.srcs[i as usize] = Some(s);
            i
        } else {
            self.c.srcs.push(Some(s));
            self.c.srcs.len() as u32 - 1
        }
    }
    fn drop_src(&mut self, i: u32) {
        if i == u32::MAX {
            return;
        }
        let s = self.c.srcs[i as usize].take().unwrap();
        if !s.syms.is_empty() {
            self.d.old_syms.push(s.syms)
        }
        self.c.free_srcs.push(i)
    }
    /// Reads the file of a module, which may be another one than before.
    fn load(&mut self, m: ItemId, cfg_changed: bool) {
        let place = self.it(m).place.as_ref().unwrap();
        let wanted = place.wanted.clone();
        let found = wanted.iter().find(|w| self.cx.disk.files.contains_key(*w)).cloned();
        // a file within itself
        let mut up = self.it(m).scope;
        let mut circle = false;
        while up != NO_ITEM {
            let i = self.it(up);
            if let Some(p) = &i.place
                && p.file.is_some()
                && p.file == found
            {
                circle = true
            }
            up = i.scope
        }
        for w in &wanted {
            let v = self.c.files.entry(w.clone()).or_default();
            if !v.contains(&m) {
                v.push(m)
            }
        }
        let problem = if found.is_none() {
            Some("file not found for module")
        } else if circle {
            Some("circular modules")
        } else {
            None
        };
        let (mut toks, mut lines, syms) = match (&found, circle) {
            (Some(f), false) => {
                let l = self.cx.lexed.lock().unwrap().remove(f);
                let l = l.unwrap_or_else(|| {
                    lex_file(&self.cx.disk.files[f], self.cx.syms, self.cx.count)
                        .expect("a file with bad brackets came through")
                });
                (l.toks, l.lines, l.syms)
            }
            _ => (vec![], vec![], Box::default()),
        };
        let plain = toks.len() as u32;
        let nodes = outline(&mut toks, &mut lines, (0, plain), &self.c.cfg);
        let root = m == self.c.root;
        let src = self.add_src(Src { toks, lines, plain, syms });
        let p = self.mt(m).place.as_mut().unwrap();
        if p.file != found
            && let Some(f) = &found
            && !root
        {
            // `a.rs` has its children in `a/`, `a/mod.rs` beside itself
            let name = f.rsplit('/').next().unwrap();
            p.dir = if name == "mod.rs" || wanted.len() == 1 {
                dirname(f).into()
            } else {
                f.trim_end_matches(".rs").into()
            };
            p.file_dir = dirname(f).into();
        }
        let other = p.file != found;
        (p.file, p.problem) = (found, problem);
        let old_src = std::mem::replace(&mut p.src, src);
        if other {
            self.ask(q::place(m))
        }
        self.replace_kids(m, m, nodes, src, cfg_changed);
        self.drop_src(old_src);
    }

    // ---- items come, stay and go
    fn toks(&self, src: u32, r: Range) -> &[Token] {
        &self.c.srcs[src as usize].as_ref().unwrap().toks[r.0 as usize..r.1 as usize]
    }
    fn replace_kids(&mut self, list: ItemId, scope: ItemId, nodes: Vec<Node>, src: u32, cfg_changed: bool) {
        let old = std::mem::take(&mut self.mt(list).kids);
        let mut to: Vec<Option<ItemId>> = vec![None; nodes.len()];
        let mut equal = vec![false; nodes.len()];
        if !old.is_empty() {
            // first what is equal, in order; then what has the same name, in order
            let mut by_text: Map<(Kind, u64), Vec<ItemId>> = Map::default();
            for &o in old.iter().rev() {
                let i = self.it(o);
                by_text.entry((i.kind, fx(self.toks(i.src, i.whole)))).or_default().push(o)
            }
            let mut used: Set<ItemId> = Set::default();
            for (k, n) in nodes.iter().enumerate() {
                if n.kind == Kind::Bad {
                    continue;
                }
                let t = self.toks(src, n.whole);
                if let Some(v) = by_text.get_mut(&(n.kind, fx(t)))
                    && let Some(&o) = v.last()
                    && {
                        let i = self.it(o);
                        self.toks(i.src, i.whole) == t
                    }
                {
                    v.pop();
                    used.insert(o);
                    to[k] = Some(o);
                    equal[k] = true
                }
            }
            let label =
                |kind: Kind, name: Sym, t: &[Token]| (kind, if kind == Kind::Impl { fx(t) } else { name.0 as u64 });
            let mut by_name: Map<(Kind, u64), Vec<ItemId>> = Map::default();
            for &o in old.iter().rev() {
                if !used.contains(&o) {
                    let i = self.it(o);
                    by_name
                        .entry(label(i.kind, i.name, self.toks(i.src, i.head)))
                        .or_default()
                        .push(o)
                }
            }
            for (k, n) in nodes.iter().enumerate() {
                if to[k].is_none()
                    && n.kind != Kind::Bad
                    && let Some(o) = by_name
                        .get_mut(&label(n.kind, n.name, self.toks(src, n.head)))
                        .and_then(|v| v.pop())
                {
                    used.insert(o);
                    to[k] = Some(o)
                }
            }
            for &o in &old {
                if !used.contains(&o) {
                    self.remove(o)
                }
            }
            let mut last = 0;
            for o in to.iter().flatten() {
                let p = self.it(*o).pos + 1;
                if p < last {
                    self.d.reordered = true
                }
                last = p
            }
        }
        let mut kids = Vec::with_capacity(nodes.len());
        for (k, n) in nodes.into_iter().enumerate() {
            let id = match to[k] {
                Some(o) if equal[k] && !cfg_changed => {
                    self.moved(o, &n, src, false);
                    o
                }
                Some(o) => {
                    self.update(o, n, src, cfg_changed);
                    o
                }
                None => self.add(list, scope, k as u32, n, src),
            };
            self.mt(id).pos = k as u32;
            kids.push(id);
        }
        self.mt(list).kids = kids;
    }
    /// The same tokens in another place.
    fn moved(&mut self, id: ItemId, n: &Node, src: u32, same_lines: bool) {
        let it = self.it(id);
        let lines = |s: u32, r: Range| {
            self.c.srcs[s as usize]
                .as_ref()
                .unwrap()
                .lines
                .get(r.0 as usize..r.1 as usize)
                .unwrap_or(&[])
        };
        let same = same_lines || lines(it.src, it.whole) == lines(src, n.whole);
        let (kids, file) = (it.kids.clone(), it.kind == Kind::Mod && it.flags & flag::FILE != 0);
        if !same {
            self.elsewhere(id)
        }
        let it = self.mt(id);
        (it.src, it.whole, it.head) = (src, n.whole, n.head);
        it.body = n.body;
        if !file && it.kind != Kind::Call {
            debug_assert_eq!(kids.len(), n.kids.len());
            for (k, m) in kids.iter().zip(&n.kids) {
                self.moved(*k, m, src, same)
            }
        }
    }
    /// Its lines are others now. For a call that is true of all that came out of it.
    fn elsewhere(&mut self, id: ItemId) {
        self.ask(q::place(id));
        if self.it(id).kind == Kind::Call {
            let mut todo = self.it(id).kids.clone();
            while let Some(k) = todo.pop() {
                self.ask(q::place(k));
                todo.extend_from_slice(&self.it(k).kids)
            }
        }
    }
    fn update(&mut self, id: ItemId, n: Node, src: u32, cfg_changed: bool) {
        let it = self.it(id);
        let head = self.toks(it.src, it.head) != self.toks(src, n.head);
        let file = it.kind == Kind::Mod && it.flags & flag::FILE != 0;
        let body = !file
            && n.kind != Kind::Mod
            && n.kind != Kind::Impl
            && n.kind != Kind::Trait
            && (self.toks(it.src, it.body) != self.toks(src, n.body)
                // which items are not part of a body depends on cfg
                || cfg_changed && (!it.kids.is_empty() || !n.kids.is_empty()));
        let seen = it.vis != n.vis || it.flags != n.flags || it.leaves != n.leaves;
        let (kind, scope) = (it.kind, it.scope);
        if kind == Kind::Mod
            && (file || n.flags & flag::FILE != 0)
            && (it.path != n.path || (it.flags ^ n.flags) & flag::FILE != 0)
        {
            // now somewhere else entirely: another module
            self.unbind(id);
            self.drop_kids(id);
            let it = self.mt(id);
            (it.src, it.whole, it.head, it.vis, it.flags, it.path) = (src, n.whole, n.head, n.vis, n.flags, n.path);
            self.settle_module(id, n.kids, src);
            self.bind(id);
            return;
        }
        if kind == Kind::Mod && (it.flags ^ n.flags) & flag::MACRO_USE != 0 {
            self.d.reordered = true
        }
        self.elsewhere(id);
        if seen {
            self.unbind(id)
        }
        let f = self.it(id).facts;
        let it = self.mt(id);
        (it.src, it.whole, it.head, it.vis, it.flags, it.path) = (src, n.whole, n.head, n.vis, n.flags, n.path);
        it.body = n.body;
        it.leaves = n.leaves;
        if seen {
            self.bind(id)
        }
        if head || seen && kind == Kind::Use {
            self.d.must.extend(f[0])
        }
        if body {
            self.d.must.extend(f[1..].iter().flatten())
        }
        if kind == Kind::MacroDef && body || kind == Kind::Call && (body || seen) {
            self.d.texts.insert(id);
            self.d.calls = true
        }
        if !file && kind != Kind::Call {
            let inner = if matches!(kind, Kind::Mod | Kind::Enum | Kind::Trait | Kind::Impl | Kind::Block) {
                id
            } else {
                scope
            };
            self.replace_kids(id, inner, n.kids, src, cfg_changed);
        }
    }
    fn add(&mut self, list: ItemId, scope: ItemId, pos: u32, n: Node, src: u32) -> ItemId {
        let ix = self.c.free.pop().map_or(self.c.items.len(), |i| i as usize);
        let id = ItemId::new(self.c.id, ix);
        if ix == self.c.items.len() {
            self.c.items.push(None)
        }
        let mut facts = [None; 3];
        for (k, f) in facts.iter_mut().enumerate().take(fact_kinds(n.kind)) {
            let new = (self.cx.new_fact)(id, k as u8);
            *f = Some(new);
            self.d.born.push(new)
        }
        let scoped = matches!(n.kind, Kind::Mod | Kind::Enum | Kind::Trait | Kind::Impl | Kind::Block);
        self.c.items[ix] = Some(Item {
            kind: n.kind,
            name: n.name,
            vis: n.vis,
            flags: n.flags,
            scope,
            list,
            pos,
            src,
            whole: n.whole,
            head: n.head,
            body: n.body,
            kids: vec![],
            leaves: n.leaves,
            path: n.path,
            names: scoped.then(Box::default),
            place: None,
            facts,
            def: Def::item(NO_ITEM),
            live: true,
            problem: None,
            calls: 0,
        });
        if n.kind == Kind::Mod {
            self.settle_module(id, n.kids, src)
        } else if n.kind != Kind::Call {
            let inner = if scoped { id } else { scope };
            self.replace_kids(id, inner, n.kids, src, false)
        }
        self.bind(id);
        id
    }
    /// Finds out where a new module looks for files, and gives it its children.
    fn settle_module(&mut self, id: ItemId, kids: Vec<Node>, src: u32) {
        let mut s = self.it(id).scope;
        while self.it(s).kind != Kind::Mod {
            s = self.it(s).scope
        }
        let up = self.it(s).place.as_ref().unwrap();
        let (dir, file_dir) = (up.dir.clone(), up.file_dir.clone());
        let in_file = self.it(s).flags & flag::FILE != 0;
        let it = self.it(id);
        let (name, path) = (
            self.cx.syms.text(it.name).to_string(),
            it.path.map(|p| self.cx.syms.text(p).trim_matches('"').to_string()),
        );
        if it.flags & flag::FILE != 0 {
            let wanted: Vec<Arc<str>> = match path {
                Some(p) => vec![join(if in_file { &file_dir } else { &dir }, &p).into()],
                None => vec![join(&dir, &format!("{name}.rs")).into(), join(&dir, &format!("{name}/mod.rs")).into()],
            };
            let it = self.mt(id);
            it.place = Some(Box::new(Place { dir, file_dir, file: None, wanted, problem: None, src: u32::MAX }));
            self.load(id, false);
        } else {
            let dir = join(&dir, &path.unwrap_or(name));
            self.mt(id).place = Some(Box::new(Place {
                file_dir: dir.clone(),
                dir,
                file: None,
                wanted: vec![],
                problem: None,
                src: u32::MAX,
            }));
            self.replace_kids(id, id, kids, src, false);
        }
    }
    fn drop_kids(&mut self, id: ItemId) {
        for k in std::mem::take(&mut self.mt(id).kids) {
            self.remove(k)
        }
        let it = self.mt(id);
        if it.kind == Kind::Mod && it.flags & flag::FILE != 0 {
            let p = it.place.take().unwrap();
            self.drop_src(p.src);
            for w in p.wanted {
                if let Some(v) = self.c.files.get_mut(&w) {
                    v.retain(|x| *x != id);
                    if v.is_empty() {
                        self.c.files.remove(&w);
                    }
                }
            }
        }
    }
    fn remove(&mut self, id: ItemId) {
        self.unbind(id);
        self.drop_kids(id);
        let it = self.c.items[id.ix()].take().unwrap();
        if it.kind == Kind::Exp {
            self.drop_src(it.src)
        }
        if it.kind == Kind::MacroDef {
            self.ask(q::text(id))
        }
        if it.kind == Kind::Impl {
            self.d.gone_impls.push(id)
        }
        if let Some(n) = it.names {
            self.d.scopes_gone.push(id);
            self.d.cells.extend(n.table.keys().map(|k| (id, k.0, k.1)))
        }
        self.d.gone_facts.extend(it.facts.iter().flatten());
        self.d.gone.push(id); // the number stays taken until no old result can hold it
    }
    /// Makes an item known where it stands; `unbind` is the reverse.
    fn bind(&mut self, id: ItemId) {
        self.bound(id, true)
    }
    fn unbind(&mut self, id: ItemId) {
        self.bound(id, false)
    }
    fn bound(&mut self, id: ItemId, on: bool) {
        let it = self.it(id);
        let (kind, name, scope, flags) = (it.kind, it.name, it.scope, it.flags);
        let leaves: Vec<(bool, Sym)> = it.leaves.iter().map(|l| (l.glob, l.name)).collect();
        fn set<K: std::hash::Hash + Eq, X: PartialEq>(m: &mut Map<K, Vec<X>>, k: K, x: X, on: bool) {
            if on {
                m.entry(k).or_default().push(x)
            } else if let Some(v) = m.get_mut(&k) {
                v.retain(|y| *y != x);
                if v.is_empty() {
                    m.remove(&k);
                }
            }
        }
        let touch = |f: &mut Self, s: ItemId, ns: Ns, n: Sym, l: u16| {
            set(&mut f.mt(s).names.as_mut().unwrap().raw, (ns, n), (id, l), on);
            f.d.cells.insert((s, ns, n));
        };
        if name != kw::UNDERSCORE {
            for &ns in spaces(kind, flags) {
                touch(self, scope, ns, name, 0)
            }
        }
        match kind {
            Kind::Use => {
                for (l, (glob, n)) in leaves.into_iter().enumerate() {
                    let l = l as u16;
                    if glob {
                        let g = &mut self.mt(scope).names.as_mut().unwrap().globs;
                        if on {
                            g.push((id, l))
                        } else {
                            g.retain(|x| *x != (id, l))
                        }
                        self.d.globs.insert(scope);
                    } else {
                        touch(self, scope, Ns::Import, n, l)
                    }
                    if !on {
                        self.d.gone_leaves.push((id, l))
                    }
                }
                self.ask(q::decls(scope));
            }
            Kind::Trait => {
                self.ask(q::decls(scope));
            }
            Kind::MacroDef => {
                if flags & flag::EXPORT != 0 {
                    let r = self.c.root;
                    touch(self, r, Ns::M, name, 0)
                }
                set(&mut self.c.defs, name, id, on);
                self.d.names.insert(name);
                self.d.calls = true;
            }
            Kind::Call => {
                if on {
                    self.c.calls.insert(id);
                } else {
                    self.c.calls.remove(&id);
                }
                self.d.calls = true
            }
            Kind::Fn if is_root(&self.view(), id) => {
                if on {
                    self.c.roots.insert(id);
                } else {
                    self.c.roots.remove(&id);
                }
                self.d.roots.push(id)
            }
            _ => {}
        }
    }

    // ---- macros
    /// Which macro each call means: everything again, from what is written, until nothing is added. What a call
    /// became is kept and only counts again when the call is solved, so nothing can hold itself up.
    fn solve_calls(&mut self, below: &Set<Ask32>) {
        let mut read = Set::default();
        self.c.solving = true;
        let mut todo: Vec<ItemId> = self.c.calls.iter().copied().collect();
        todo.sort(); // only so that runs are alike
        for &t in &todo {
            if self.exists(t) && self.it(t).kids.len() > 1 && self.order_exps(t) {
                self.d.reordered = true
            }
            if self.exists(t) {
                for e in self.it(t).kids.clone() {
                    self.mt(e).live = false
                }
            }
        }
        // (a macro of that name came, some cell grew)
        let (mut new_defs, mut any_def, mut cells): (Set<Sym>, bool, bool) = (Set::default(), true, true);
        while any_def || cells || !new_defs.is_empty() {
            let mut found = vec![];
            let mut solved = 0;
            {
                let v = self.view();
                let lower = (self.cx.way != NameWay::Lazy).then_some(v);
                let mut s = Solver::new(
                    v,
                    self.cx.syms,
                    CallNotes { read: &mut read, on: self.cx.edits, lower, me: v.me.unwrap().id },
                );
                for &t in &todo {
                    if v.get(t).is_none() || !v.counts(t, NO_ITEM) {
                        continue;
                    }
                    let l = &v.item(t).leaves[0];
                    let plain = l.path.len() == 1 && l.start == Start::Plain;
                    if !(any_def || cells && !(plain && textual(v, t, None, l.name).1) || new_defs.contains(&l.name)) {
                        continue;
                    }
                    solved += 1;
                    let found_for = s.settle(|s| s.call(t));
                    let several = found_for.len() > 1;
                    for d in found_for {
                        if let Some(m) = d.as_item() {
                            if v.item(m).kind != Kind::MacroDef {
                                continue;
                            }
                            if self.cx.edits {
                                s.n.note(q::text(m));
                                if several {
                                    s.n.note(q::defs(m.krate(), v.item(m).name))
                                }
                            }
                        }
                        let e = v.item(t).kids.iter().copied().find(|e| v.item(*e).def == d);
                        if !e.is_some_and(|e| v.item(e).live) {
                            found.push((t, d, e))
                        }
                    }
                }
            }
            self.d.calls_solved += solved;
            (any_def, cells) = (false, false);
            new_defs.clear();
            for (t, d, e) in found {
                if !self.exists(t) {
                    continue;
                } // it stood in what another call became before
                let cells_before = self.d.cells.len() + self.d.globs.len();
                let e = match e {
                    Some(e) => {
                        if self.cfg_changed
                            || self.d.texts.contains(&t)
                            || d.as_item()
                                .is_some_and(|m| self.d.texts.contains(&m) || below.contains(&q::text(m)))
                        {
                            self.expand(t, d, e)
                        }
                        self.mt(e).live = true;
                        e
                    }
                    None => {
                        let e = self.new_exp(t, d);
                        self.expand(t, d, e);
                        e
                    }
                };
                // what it brings in counts from now on
                let mut kids = self.it(e).kids.clone();
                if cells_before != self.d.cells.len() + self.d.globs.len() {
                    cells = true
                }
                while let Some(k) = kids.pop() {
                    let i = self.it(k);
                    match i.kind {
                        Kind::MacroDef => {
                            new_defs.insert(i.name);
                            cells = true
                        }
                        Kind::Call => {
                            todo.push(k);
                            new_defs.insert(i.name);
                        }
                        Kind::Mod => {
                            cells = true;
                            if i.flags & flag::MACRO_USE != 0 {
                                any_def = true
                            }
                        }
                        Kind::Exp => continue,
                        k if k == Kind::Use || !spaces(k, i.flags).is_empty() => cells = true,
                        _ => {}
                    }
                    if i.kind != Kind::Call {
                        kids.extend_from_slice(&i.kids)
                    }
                }
            }
            todo.sort();
            todo.dedup();
        }
        self.c.solving = false;
        for t in todo {
            if !self.exists(t) {
                continue;
            }
            let kids = self.it(t).kids.clone();
            if kids.iter().all(|e| self.it(*e).live) {
                continue;
            }
            let (keep, drop): (Vec<_>, Vec<_>) = kids.into_iter().partition(|e| self.it(*e).live);
            self.mt(t).kids = keep;
            for e in drop {
                self.remove(e)
            }
        }
        self.c.calls_read = read;
        // a macro made by a macro may have moved while this went on
        let several: Vec<ItemId> = self.c.calls.iter().copied().filter(|t| self.it(*t).kids.len() > 1).collect();
        let mut moved = false;
        for t in several {
            if self.exists(t) {
                moved |= self.order_exps(t)
            }
        }
        if moved {
            self.d.reordered = true;
            self.solve_calls(below)
        }
    }
    /// What several macros made of one ambiguous call stands in the order of those macros. That can change without any
    /// change to call or macro. Says whether it did.
    fn order_exps(&mut self, t: ItemId) -> bool {
        // what a macro made that is gone cannot count again
        let (mut kids, gone): (Vec<_>, Vec<_>) = self
            .it(t)
            .kids
            .iter()
            .copied()
            .partition(|e| self.it(*e).def.as_item().is_none_or(|m| self.view().get(m).is_some()));
        for g in gone {
            self.remove(g)
        }
        let before = kids.clone();
        if kids.len() > 1 {
            let (v, syms) = (self.view(), self.cx.syms);
            let ext = |d: Def| d.as_ext().map(|(s, h)| format!("{}#{h:x}", syms.text(s)));
            kids.sort_by(|a, b| {
                let (a, b) = (v.item(*a).def, v.item(*b).def);
                match (a.as_item(), b.as_item()) {
                    (Some(a), Some(b)) => v.order(a, b, syms),
                    (None, None) => ext(a).cmp(&ext(b)),
                    (a, b) => a.is_some().cmp(&b.is_some()),
                }
            });
        }
        for (p, k) in kids.iter().enumerate() {
            self.mt(*k).pos = p as u32
        }
        let same = kids == before;
        self.mt(t).kids = kids;
        !same
    }
    /// A place for what `d` makes of the call, in the order in which the macros stand in the texts.
    fn new_exp(&mut self, t: ItemId, d: Def) -> ItemId {
        let ix = self.c.free.pop().map_or(self.c.items.len(), |i| i as usize);
        if ix == self.c.items.len() {
            self.c.items.push(None)
        }
        let id = ItemId::new(self.c.id, ix);
        let scope = self.it(t).scope;
        self.c.items[ix] = Some(Item {
            kind: Kind::Exp,
            name: kw::NONE,
            vis: Vis::Private,
            flags: 0,
            scope,
            list: t,
            pos: 0,
            src: u32::MAX,
            whole: (0, 0),
            head: (0, 0),
            body: (0, 0),
            kids: vec![],
            leaves: vec![],
            path: None,
            names: None,
            place: None,
            facts: [None; 3],
            def: d,
            live: true,
            problem: None,
            calls: 0,
        });
        self.mt(t).kids.push(id);
        self.order_exps(t);
        id
    }
    fn expand(&mut self, t: ItemId, d: Def, e: ItemId) {
        let v = self.view();
        let args = v.body(t);
        let deep = v.makers(t, NO_ITEM).count() >= DEEPEST || v.budget(t) == 0;
        let mut problem = None;
        let mut toks = match d.as_item() {
            _ if deep => {
                problem = Some("recursion limit reached while expanding");
                vec![]
            }
            None => args.to_vec(),
            Some(m) => rules::expand(v.body(m), args, v.krate(m.krate()).name).unwrap_or_else(|| {
                problem = Some("no rules expected these tokens");
                vec![]
            }),
        };
        let old = self.it(e).src;
        self.mt(e).problem = problem;
        if old != u32::MAX {
            let s = self.c.srcs[old as usize].as_ref().unwrap();
            if s.toks[..s.plain as usize] == toks[..] && !self.cfg_changed {
                return;
            }
        }
        let plain = toks.len() as u32;
        let mut nodes = outline(&mut toks, &mut vec![], (0, plain), &self.c.cfg);
        // an opaque macro gives back its arguments if these are items
        if d.as_item().is_none() && nodes.iter().any(|n| n.kind == Kind::Bad) {
            nodes.clear()
        }
        let src = self.add_src(Src { toks, lines: vec![], plain, syms: Box::default() });
        self.mt(e).src = src;
        let scope = self.it(e).scope;
        fn calls(n: &[Node]) -> u32 {
            n.iter().map(|n| (n.kind == Kind::Call) as u32 + calls(&n.kids)).sum()
        }
        self.mt(e).calls = calls(&nodes);
        self.replace_kids(e, scope, nodes, src, self.cfg_changed);
        self.drop_src(old);
    }

    // ---- names, solved for all
    fn tables(&mut self, below: &Set<Key>) {
        let mut dirty: Set<Key> = Set::default();
        let mut old: Map<Key, Box<[Cand]>> = Map::default();
        let mut closed: Map<LeafId, Vec<ItemId>> = Map::default(); // where they led before
        let mut open: Set<LeafId> = Set::default(); // globs whose way is not known (again) yet
        if self.externs_changed
            || self.cx.way == NameWay::Whole
                && (!self.first)
                && (!self.d.cells.is_empty()
                    || !self.d.globs.is_empty()
                    || !self.d.names.is_empty()
                    || below
                        .iter()
                        .any(|k| self.c.watch.contains_key(k) || self.c.globbers.contains_key(&k.0)))
        {
            for i in 0..self.c.items.len() {
                if let Some(n) = self.c.items[i].as_mut().and_then(|i| i.names.as_mut()) {
                    let id = ItemId::new(self.c.id, i);
                    for (k, v) in n.table.drain() {
                        dirty.insert((id, k.0, k.1));
                        old.insert((id, k.0, k.1), v);
                    }
                    open.extend(n.globs.iter().copied());
                    for k in n.raw.keys() {
                        if k.0 == Ns::Import {
                            dirty.extend([Ns::T, Ns::V, Ns::M].map(|ns| (id, ns, k.1)))
                        }
                    }
                }
            }
            (self.c.globbers, self.c.watch, self.c.watched) = Default::default();
            closed.extend(self.c.glob_targets.drain());
        }
        // from what changed to all that may follow from it; an old entry is never asked whether it still holds
        let mut todo: Vec<(Key, bool)> = vec![];
        for &(m, ns, n) in &self.d.cells {
            if ns == Ns::Import {
                todo.extend([Ns::T, Ns::V, Ns::M].map(|ns| ((m, ns, n), true)))
            } else {
                todo.push(((m, ns, n), true))
            }
        }
        todo.extend(
            below
                .iter()
                .filter(|k| self.c.watch.contains_key(k) || self.c.globbers.contains_key(&k.0))
                .map(|k| (*k, false)),
        );
        todo.extend(self.d.names.iter().map(|n| ((NO_ITEM, Ns::M, *n), false)));
        for l in std::mem::take(&mut self.d.gone_leaves) {
            self.close_glob(l);
            self.unwatch(l)
        }
        let globs: Vec<ItemId> = self.d.globs.iter().copied().collect();
        for m in globs {
            if !self.exists(m) {
                continue;
            }
            let g = self.it(m).names.as_ref().unwrap().globs.clone();
            for l in g {
                if !self.c.glob_targets.contains_key(&l) {
                    open.insert(l);
                }
            }
            // what a glob brought in that is gone
            let t: Vec<_> = self
                .it(m)
                .names
                .as_ref()
                .unwrap()
                .table
                .keys()
                .map(|k| ((m, k.0, k.1), true))
                .collect();
            todo.extend(t);
        }
        let mut seen: Set<Key> = Set::default(); // of crates below
                                                 // Where the open globs lead can depend on names that they bring in
                                                 // themselves, so all of them are followed again until neither they nor
                                                 // the set of dirty names change any more. Both only grow.
        loop {
            while let Some((k, mine)) = todo.pop() {
                if !(if mine { dirty.insert(k) } else { seen.insert(k) }) && !self.has_entry(k) {
                    continue;
                }
                if mine
                    && self.exists(k.0)
                    && let Some(o) = self.mt(k.0).names.as_mut().unwrap().table.remove(&(k.1, k.2))
                {
                    old.insert(k, o);
                }
                for l in self.c.globbers.get(&k.0).cloned().unwrap_or_default() {
                    if let Some(m) = self.scope_of(l) {
                        let k = (m, k.1, k.2);
                        if !(self.cx.support && self.supported(k)) {
                            todo.push((k, true))
                        }
                    }
                }
                for l in self.c.watch.remove(&k).unwrap_or_default() {
                    self.unwatch(l); // it will be solved again, or is of no use now
                    let Some(m) = self.scope_of(l) else { continue };
                    let f = &self.it(l.0).leaves[l.1 as usize];
                    if f.glob {
                        if let Some(t) = self.close_glob(l) {
                            closed.entry(l).or_insert(t);
                        }
                        if open.insert(l) {
                            todo.extend(self.it(m).names.as_ref().unwrap().table.keys().map(|k| ((m, k.0, k.1), true)))
                        }
                    } else {
                        let n = f.name;
                        todo.extend([Ns::T, Ns::V, Ns::M].map(|ns| ((m, ns, n), true)))
                    }
                }
            }
            open.retain(|l| self.scope_of(*l).is_some());
            let mut list: Vec<LeafId> = open.iter().copied().collect();
            list.sort();
            let (targets, watch) = {
                let v = self.view();
                let mut s = Solver::new(
                    v,
                    self.cx.syms,
                    TableNotes { v, dirty: &dirty, open: &open, watch: vec![], on: self.cx.edits },
                );
                let t: Vec<(LeafId, Vec<ItemId>)> = list.iter().map(|&l| (l, s.settle(|s| s.glob(l)))).collect();
                (t, s.n.watch)
            };
            self.watching(watch);
            let mut same = true;
            for (l, ts) in targets {
                if self.c.glob_targets.get(&l) != Some(&ts) {
                    same = false;
                    self.close_glob(l);
                    for &t in &ts {
                        self.c.globbers.entry(t).or_default().push(l)
                    }
                }
                let m = self.scope_of(l).unwrap();
                for &t in &ts {
                    let v = self.view();
                    let n = v.names(t).unwrap();
                    let mut names: Vec<(Ns, Sym)> = n.raw.keys().chain(n.table.keys()).copied().collect();
                    if t.krate() == self.c.id {
                        names.extend(dirty.iter().filter(|k| k.0 == t).map(|k| (k.1, k.2)))
                    }
                    for (one, n) in names {
                        let three = [Ns::T, Ns::V, Ns::M];
                        for ns in three {
                            if one != Ns::Import && ns != one {
                                continue;
                            }
                            let k = (m, ns, n);
                            if !dirty.contains(&k) {
                                todo.push((k, true))
                            }
                        }
                    }
                }
                self.c.glob_targets.insert(l, ts);
            }
            if same && todo.is_empty() {
                break;
            }
        }
        for s in std::mem::take(&mut self.d.scopes_gone) {
            self.c.globbers.remove(&s);
        }
        // the same way as for an empty crate: fill what is empty
        let mut keys: Vec<Key> = dirty.iter().copied().filter(|k| self.exists(k.0)).collect();
        keys.sort();
        self.d.cells_solved += keys.len();
        let (solved, watch) = {
            let v = self.view();
            let none = Set::default();
            let mut s = Solver::new(
                v,
                self.cx.syms,
                TableNotes { v, dirty: &dirty, open: &none, watch: vec![], on: self.cx.edits },
            );
            let r: Vec<Option<Vec<Cand>>> = keys
                .iter()
                .map(|&k| {
                    if k.2 != kw::UNDERSCORE && v.raw(k).iter().any(|(i, _)| written(&v, *i, k.0)) {
                        None
                    } else {
                        Some(s.settle(|s| s.cell(k)))
                    }
                })
                .collect();
            (r, s.n.watch)
        };
        self.watching(watch);
        for (l, t) in closed {
            if self.c.glob_targets.get(&l) != Some(&t)
                && let Some(m) = self.scope_of(l)
            {
                self.d.globs.insert(m);
            }
        }
        for (k, s) in keys.into_iter().zip(solved) {
            let new = s.unwrap_or_default();
            let was = old.remove(&k);
            if was.as_deref().unwrap_or(&[]) != &new[..] {
                self.d.cells.insert(k);
            }
            if !new.is_empty() {
                self.mt(k.0).names.as_mut().unwrap().table.insert((k.1, k.2), new.into());
            }
        }
    }
    fn watching(&mut self, w: Vec<(Key, LeafId)>) {
        for (k, l) in w {
            let v = self.c.watch.entry(k).or_default();
            if !v.contains(&l) {
                v.push(l);
                self.c.watched.entry(l).or_default().push(k)
            }
        }
    }
    fn unwatch(&mut self, l: LeafId) {
        for k in self.c.watched.remove(&l).unwrap_or_default() {
            if let Some(v) = self.c.watch.get_mut(&k) {
                v.retain(|x| *x != l);
                if v.is_empty() {
                    self.c.watch.remove(&k);
                }
            }
        }
    }
    fn has_entry(&self, k: Key) -> bool {
        self.exists(k.0)
            && k.0.krate() == self.c.id
            && self.it(k.0).names.as_ref().unwrap().table.contains_key(&(k.1, k.2))
    }
    /// The planted mistake: is there still something that gives the same?
    fn supported(&self, k: Key) -> bool {
        let (v, none, dirty) = (self.view(), Set::default(), Set::from_iter([k]));
        let new = Solver::new(v, self.cx.syms, TableNotes { v, dirty: &dirty, open: &none, watch: vec![], on: false })
            .settle(|s| s.cell(k));
        !new.is_empty() && new == table(v, k)
    }
    /// The scope of a leaf that may be gone, or be another one by now: then too much is looked at, never too little.
    fn scope_of(&self, l: LeafId) -> Option<ItemId> {
        let i = self.c.items.get(l.0.ix())?.as_ref()?;
        (i.kind == Kind::Use && (l.1 as usize) < i.leaves.len()).then_some(i.scope)
    }
    fn close_glob(&mut self, l: LeafId) -> Option<Vec<ItemId>> {
        let ts = self.c.glob_targets.remove(&l)?;
        for &t in &ts {
            if let Some(v) = self.c.globbers.get_mut(&t) {
                v.retain(|x| *x != l);
                if v.is_empty() {
                    self.c.globbers.remove(&t);
                }
            }
        }
        Some(ts)
    }
}
pub fn lex_file(text: &str, syms: &Symbols, count: bool) -> Result<Lexed, u32> {
    let (toks, lines) = lex(text, syms)?;
    let syms = if count { symbols_of(&toks) } else { Box::default() };
    Ok(Lexed { toks, lines, syms })
}
/// Each once.
pub fn symbols_of(toks: &[Token]) -> Box<[Sym]> {
    let mut s: Vec<Sym> = toks.iter().filter(|t| t.has_sym()).map(|t| Sym(t.val)).collect();
    s.sort();
    s.dedup();
    s.into()
}
