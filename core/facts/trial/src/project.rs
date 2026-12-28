//! A project of the pretended language that is kept up to date: what the front of a crate changed goes to the facts.
use crate::{
    language::{front::*, model::*, plan::*, solve::Notes, solve::Solver, syntax::*, types::*, units::*},
    steps::Stop,
    world::*,
};
use derust_facts::{Build, FactId, Facts, Holds, Question};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::Instant,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Options {
    pub facts: derust_facts::Options,
    pub names: NameWay,
    /// Counts and readers are made as soon as the first build is complete, and not when the first edit comes.
    pub begins_early: bool,
    pub slip: Option<Slip>,
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Times {
    pub first_edit: u32,
    pub front: u32,
    pub mark: u32,
    pub headers: u32,
    pub build: u32,
    pub close: u32,
}
impl Times {
    pub fn total(&self) -> u32 {
        self.first_edit + self.front + self.mark + self.headers + self.build + self.close
    }
}
#[derive(Default, Clone, Debug)]
pub struct Report {
    pub facts: derust_facts::Counts,
    /// As it was told to.
    pub has_panicked: bool,
    /// By the edit and between the rounds.
    pub marked: usize,
    pub calls_solved: usize,
    pub cells_solved: usize,
    /// In microseconds.
    pub times: Times,
}

/// What the edit of the texts comes to, for all crates together.
#[derive(Default)]
struct Changes {
    questions: Set<Ask32>,
    cells: Set<Key>,
    must: Vec<FactId>,
    born: Vec<FactId>,
    gone_facts: Vec<FactId>,
    gone_items: Vec<ItemId>,
    gone_impls: Vec<ItemId>,
    /// Functions that may have become or stopped being places where code begins.
    roots: Vec<ItemId>,
    old_syms: Vec<Box<[Sym]>>,
    new_syms: Vec<Box<[Sym]>>,
}
#[derive(Clone, Copy, Default)]
struct News {
    cfg: bool,
    externs: bool,
}
type LexedFiles = Mutex<Map<Arc<str>, Lexed>>;

pub struct Project {
    pub options: Options,
    facts: Facts<Lab>,
    lab: Lab,
    by_name: Map<Arc<str>, usize>,
    plan: Plan,
    plan_syms: Vec<Sym>,
    /// Crates by level, those below first.
    order: Vec<Vec<usize>>,
    changed: Set<Arc<str>>,
    changed_variables: Set<Ask32>,
    broken: BTreeMap<Arc<str>, u32>,
    /// Numbers that wait until no old result is left.
    gone_items: Vec<ItemId>,
    gone_crates: Vec<usize>,
    was_built: bool,
}

impl Project {
    pub fn new(options: Options) -> Project {
        Project {
            options,
            facts: Facts::new(options.facts),
            lab: Lab::new(options.names, options.slip),
            by_name: Map::default(),
            plan: Plan::default(),
            plan_syms: vec![],
            order: vec![],
            changed: Set::default(),
            changed_variables: Set::default(),
            broken: BTreeMap::default(),
            gone_items: vec![],
            gone_crates: vec![],
            was_built: false,
        }
    }
    pub fn world(&self) -> &Lab {
        &self.lab
    }
    pub fn facts(&self) -> &Facts<Lab> {
        &self.facts
    }
    /// Files whose brackets do not match, with the line.
    pub fn broken(&self) -> &BTreeMap<Arc<str>, u32> {
        &self.broken
    }

    /// Takes in what changed on the disk (paths, `env:NAME`), and brings everything up to date. `stop`: end the
    /// build too early.
    pub fn update(&mut self, disk: &Disk, changed: &[Arc<str>], stop: Option<Stop>) -> Report {
        let mut report = Report::default();
        self.take_in(disk, changed);
        if self.was_built && !self.facts.has_edits() {
            report.times.first_edit = timed(|| self.begin_edits()).1;
        }
        let (changes, us) = timed(|| self.front(&mut report));
        report.times.front = us;
        let Some(changes) = changes else {
            return report;
        };
        report.times.mark = timed(|| self.mark(changes, &mut report)).1;
        self.was_built = true;
        self.build(stop, &mut report);
        if report.facts.is_complete && self.options.begins_early && !self.facts.has_edits() {
            self.begin_edits();
        }
        report
    }
    fn take_in(&mut self, disk: &Disk, changed: &[Arc<str>]) {
        for name in changed {
            if let Some(variable) = name.strip_prefix("env:") {
                self.changed_variables.insert(q::env(variable));
                match disk.env.get(variable) {
                    Some(value) => self.lab.disk.env.insert(variable.into(), value.clone()),
                    None => self.lab.disk.env.remove(variable),
                };
            } else {
                self.changed.insert(name.clone());
                match disk.files.get(name) {
                    Some(text) => self.lab.disk.files.insert(name.clone(), text.clone()),
                    None => self.lab.disk.files.remove(name),
                };
            }
        }
    }

    // ---- the edit
    /// Reads changed files, and brings crates up to date from the bottom up. `None`: some file has bad brackets.
    fn front(&mut self, report: &mut Report) -> Option<Changes> {
        let mut files: Vec<_> = self.changed.iter().filter(|f| f.ends_with(".rs")).cloned().collect();
        files.sort();
        let lexed = self.lex(&files)?;
        let is_first = self.lab.crates.is_empty();
        let changed = std::mem::take(&mut self.changed);
        let mut all = Changes { questions: std::mem::take(&mut self.changed_variables), ..Changes::default() };
        all.questions.extend(changed.iter().map(|f| q::file(f)));
        let news = if is_first || changed.contains(PLAN) {
            self.new_plan(&mut all)
        } else {
            Map::default()
        };
        for level in self.order.clone() {
            self.bring_level(level, &news, &files, &lexed, is_first, &mut all, report);
        }
        for syms in &all.new_syms {
            self.lab.syms.hold(syms);
        }
        for syms in &all.old_syms {
            self.lab.syms.release(syms);
        }
        self.forget_unused(lexed);
        if is_first {
            // Nobody has asked anything yet.
            all.questions.clear();
            all.cells.clear();
        }
        Some(all)
    }
    /// The tokens of all changed files. `None`: some file of the project has brackets that do not match. Nothing else
    /// is said about such a project, so nothing else is touched, and the mended file finds everything in place.
    fn lex(&mut self, files: &[Arc<str>]) -> Option<LexedFiles> {
        let (lexed, bad) = (LexedFiles::default(), Mutex::new(vec![]));
        let counts_symbols = self.facts.has_edits();
        each(self.options.facts.threads, files, |f| {
            let Some(text) = self.lab.disk.files.get(f) else {
                return;
            };
            match lex_file(text, &self.lab.syms, counts_symbols) {
                Ok(l) => drop(lexed.lock().unwrap().insert(f.clone(), l)),
                Err(line) => bad.lock().unwrap().push((f.clone(), line)),
            }
        });
        for f in files {
            self.broken.remove(f);
        }
        self.broken.extend(bad.into_inner().unwrap());
        if self.broken.is_empty() {
            return Some(lexed);
        }
        self.forget_unused(lexed);
        None
    }
    /// Symbols of these files that nobody took over can go.
    fn forget_unused(&mut self, lexed: LexedFiles) {
        for l in lexed.into_inner().unwrap().into_values() {
            self.lab.syms.hold(&l.syms);
            self.lab.syms.release(&l.syms);
        }
    }
    /// Crates of one level do not know each other.
    #[allow(clippy::too_many_arguments)]
    fn bring_level(
        &mut self,
        level: Vec<usize>,
        news: &Map<usize, News>,
        files: &[Arc<str>],
        lexed: &LexedFiles,
        is_first: bool,
        all: &mut Changes,
        report: &mut Report,
    ) {
        let concerned = |i: &usize| {
            let krate = self.lab.crates[*i].as_ref().unwrap();
            news.contains_key(i) || krate.concerned(files, &all.questions, &all.cells)
        };
        let level: Vec<usize> = level.into_iter().filter(concerned).collect();
        let mut work = vec![];
        for i in level {
            work.push(Mutex::new((self.lab.crates[i].take().unwrap(), None)));
        }
        let size = |file: &Arc<str>| self.lab.disk.files.get(file).map_or(0, |t| t.len());
        work.sort_by_key(|w| std::cmp::Reverse(size(&w.lock().unwrap().0.root_file)));
        let facts = &self.facts;
        let new_fact = |i: ItemId, k: u8| facts.add(FactKey::Item(i, k));
        let cx = Cx {
            syms: &self.lab.syms,
            lexed,
            disk: &self.lab.disk,
            way: self.options.names,
            count: facts.has_edits(),
            edits: true,
            new_fact: &new_fact,
            support: self.options.slip == Some(Slip::Support),
        };
        let threads = if is_first { self.options.facts.threads } else { 1 };
        each(threads, &work, |w| {
            let mut w = w.lock().unwrap();
            let is_new = w.0.items.is_empty();
            let news = news.get(&w.0.id).copied().unwrap_or_default();
            let front = Front {
                lower: &self.lab.crates,
                cx: &cx,
                d: Delta::default(),
                first: is_new,
                cfg_changed: news.cfg && !is_new,
                externs_changed: news.externs && !is_new,
                c: &mut w.0,
            };
            let delta = front.run(files, (&all.questions, &all.cells));
            w.1 = Some(delta);
        });
        for w in work {
            let (krate, delta) = w.into_inner().unwrap();
            let id = krate.id;
            self.lab.crates[id] = Some(krate);
            all.add(delta.unwrap(), is_first, report);
        }
    }
    /// Crates that come and go, and what is new for the others.
    fn new_plan(&mut self, all: &mut Changes) -> Map<usize, News> {
        let plan = Plan::read(self.lab.disk.files.get(PLAN).map_or("", |t| t));
        let old = std::mem::take(&mut self.plan);
        for c in &old.crates {
            if !plan.crates.iter().any(|d| c.name == d.name && c.root == d.root) {
                self.remove_crate(&c.name, all);
            }
        }
        let (mut levels, mut news) = (Map::<&str, usize>::default(), Map::default());
        let mut held = vec![];
        self.order.clear();
        for c in &plan.crates {
            let id = self.crate_number(c);
            held.push(self.lab.crates[id].as_ref().unwrap().name);
            let below = c.deps.iter().filter_map(|d| levels.get(d.1.as_deref()?));
            let level = below.map(|l| l + 1).max().unwrap_or(0);
            levels.insert(&c.name, level);
            if self.order.len() <= level {
                self.order.resize(level + 1, vec![]);
            }
            self.order[level].push(id);
            if let Some(new) = self.new_setting(id, c, &mut held, all) {
                news.insert(id, new);
            }
        }
        self.lab.syms.hold(&held);
        let old_syms = std::mem::replace(&mut self.plan_syms, held);
        self.lab.syms.release(&old_syms);
        self.plan = plan;
        news
    }
    fn crate_number(&mut self, c: &PlanCrate) -> usize {
        if let Some(id) = self.by_name.get(c.name.as_str()) {
            return *id;
        }
        let crates = &mut self.lab.crates;
        let is_free = |(i, c): (usize, &Option<Box<Crate>>)| c.is_none() && !self.gone_crates.contains(&i);
        let id = crates.iter().enumerate().position(is_free).unwrap_or(crates.len());
        if id == crates.len() {
            crates.push(None);
        }
        let name = self.lab.syms.intern(&c.name);
        crates[id] = Some(Box::new(Crate::new(id, name, c.root.as_str().into())));
        self.by_name.insert(c.name.as_str().into(), id);
        id
    }
    /// Gives a crate its `cfg`s and dependencies. `None`: they are the old ones, and so is the crate.
    fn new_setting(&mut self, id: usize, c: &PlanCrate, held: &mut Vec<Sym>, all: &mut Changes) -> Option<News> {
        let syms = &self.lab.syms;
        let word = |(k, v): &(String, Option<String>)| (syms.intern(k), v.as_ref().map(|v| syms.intern(v)));
        let cfg = Cfg(c.cfg.iter().map(word).collect(), false);
        let root = |name: &String| {
            let id = self.by_name.get(name.as_str())?;
            Some(self.lab.crates[*id].as_ref().unwrap().root)
        };
        let externs: Map<Sym, Option<ItemId>> = c
            .deps
            .iter()
            .map(|(alias, of)| (syms.intern(alias), of.as_ref().and_then(root)))
            .collect();
        held.extend(
            cfg.0
                .iter()
                .flat_map(|c| [Some(c.0), c.1])
                .flatten()
                .chain(externs.keys().copied()),
        );
        let krate = self.lab.crates[id].as_mut().unwrap();
        for name in externs.keys().chain(krate.externs.keys()) {
            if krate.externs.get(name) != externs.get(name) {
                all.questions.insert(q::extern_(id, *name));
            }
        }
        let news = News { cfg: krate.cfg != cfg, externs: krate.externs != externs };
        let is_new = news.cfg || news.externs || krate.items.is_empty();
        (krate.cfg, krate.externs) = (cfg, externs);
        is_new.then_some(news)
    }
    fn remove_crate(&mut self, name: &str, all: &mut Changes) {
        let id = self.by_name.remove(name).unwrap();
        let krate = self.lab.crates[id].take().unwrap();
        for (at, item) in krate.items.iter().enumerate() {
            let Some(item) = item else {
                continue;
            };
            let i = ItemId::new(id, at);
            if item.kind == Kind::Impl {
                all.gone_impls.push(i);
            }
            all.questions.extend([q::text(i), q::globs(i), q::decls(i), q::place(i)]);
            if let Some(n) = &item.names {
                all.questions
                    .extend(n.raw.keys().chain(n.table.keys()).map(|k| q::cell((i, k.0, k.1))));
            }
            for fact in item.facts.iter().flatten() {
                self.facts.forget(&mut self.lab, *fact);
            }
        }
        all.questions.extend(krate.defs.keys().map(|n| q::defs(id, *n)));
        for src in krate.srcs.into_iter().flatten() {
            self.lab.syms.release(&src.syms);
        }
        let roots: Vec<FactKey> = krate.roots.iter().map(|i| instance_of(*i)).collect();
        self.facts.change_roots(&mut self.lab, roots, []);
        self.gone_crates.push(id);
    }
    /// Tells the facts what changed.
    fn mark(&mut self, changes: Changes, report: &mut Report) {
        self.facts.make(changes.born);
        self.gone_items.extend(changes.gone_items);
        if !self.facts.has_edits() {
            // The first build, or one after it was cancelled before anything was counted.
            let roots: Vec<FactId> = self.roots().map(|i| self.facts.find_or_add(&instance_of(i))).collect();
            self.facts.make(roots);
            return;
        }
        let mut questions = changes.questions;
        questions.extend(changes.cells.iter().map(|k| q::cell(*k)));
        // What an implementation offers by itself changed.
        for (scope, _, name) in &changes.cells {
            if let Some(Placed { own: Some(own), .. }) = self.lab.boxes.placed.get(scope) {
                questions.insert(q::inherent(*own, *name));
            }
        }
        for i in changes.gone_impls {
            if let Some(open) = self.lab.open.remove(&i) {
                report.marked += self.facts.forget(&mut self.lab, open.fact);
            }
            self.lab.take_out(i, &mut questions);
        }
        for fact in changes.gone_facts {
            report.marked += self.facts.forget(&mut self.lab, fact);
        }
        for question in questions {
            report.marked += self.facts.changed(question);
        }
        for fact in changes.must {
            report.marked += self.facts.make_again(fact);
        }
        let is_root = |i: &ItemId| self.lab.crates[i.krate()].as_ref().is_some_and(|c| c.roots.contains(i));
        let (new, gone): (Vec<ItemId>, Vec<ItemId>) = changes.roots.into_iter().partition(is_root);
        let keys = |v: Vec<ItemId>| v.into_iter().map(instance_of).collect::<Vec<_>>();
        self.facts.change_roots(&mut self.lab, keys(gone), keys(new));
    }
    /// Functions where code begins, as the crates say.
    fn roots(&self) -> impl Iterator<Item = ItemId> + '_ {
        let all = self.lab.crates.iter().flatten().flat_map(|c| c.roots.iter().copied());
        all.filter(|i| self.lab.view().get(*i).is_some())
    }

    // ---- the build
    /// Headers of implementations first, as nobody may look into the boxes while they are filled. Then those that do
    /// not say themselves where they stand. Then all the rest.
    fn build(&mut self, stop: Option<Stop>, report: &mut Report) {
        let limit = match stop {
            Some(Stop::Cancel(after)) => Some(after),
            _ => None,
        };
        self.lab.panic_after = match stop {
            Some(Stop::Panic(after)) => Some(AtomicUsize::new(after)),
            _ => None,
        };
        let start = Instant::now();
        let has_edits = self.facts.has_edits();
        let mut build = self.facts.build(limit);
        let (mut headers, mut others) = (vec![], vec![]);
        for (fact, key) in build.due() {
            let is_header = matches!(key, FactKey::Item(i, 0) if self.lab.view().item(*i).kind == Kind::Impl);
            if is_header { &mut headers } else { &mut others }.push(fact);
        }
        let made = build.round(&self.lab, headers);
        self.lab.fill_boxes(&made, &mut build, has_edits);
        self.lab.place_open(&made, &mut build, has_edits);
        report.times.headers = micros(start);
        let start = Instant::now();
        if has_edits {
            // Filling the boxes has marked more.
            others = build.due().map(|(fact, _)| fact).collect();
        }
        build.round(&self.lab, others);
        report.times.build = micros(start);
        let start = Instant::now();
        let mut ended = build.finish(&mut self.lab);
        assert!(ended.panics.is_empty() || !ended.counts.is_complete, "a panic, and all is said to be made");
        let all = ended.panics.len();
        ended.panics.retain(|panicked| !panicked.with.is::<Planned>());
        report.has_panicked = ended.panics.len() < all;
        report.facts = ended.or_panic();
        report.marked += report.facts.marked;
        if report.facts.may_reuse_numbers {
            self.reuse_numbers();
        }
        report.times.close = micros(start);
    }
    fn reuse_numbers(&mut self) {
        for i in std::mem::take(&mut self.gone_items) {
            if let Some(krate) = &mut self.lab.crates[i.krate()] {
                krate.free.push(i.ix() as u32);
            }
        }
        self.gone_crates.clear();
        self.lab.syms.sweep();
    }
    fn begin_edits(&mut self) {
        let lab = &mut self.lab;
        for src in lab.crates.iter_mut().flatten().flat_map(|c| c.srcs.iter_mut().flatten()) {
            // What macros made has no symbols of its own.
            if !src.lines.is_empty() {
                src.syms = symbols_of(&src.toks[..src.plain as usize]);
                lab.syms.hold(&src.syms);
            }
        }
        lab.syms.find_unused();
        let types: Vec<Ty> = lab.types.iter().map(|t| t.0).collect();
        for t in &types {
            lab.types.born(*t);
        }
        let roots: Vec<FactKey> = self.roots().map(instance_of).collect();
        let placed = self
            .facts
            .iter()
            .filter_map(|(_, key, value)| self.lab.place(key, value?))
            .collect();
        self.lab.boxes.placed = placed;
        self.facts.begin_edits(&mut self.lab, roots);
        for t in types {
            self.lab.types.sweep(t);
        }
    }

    // ---- to be looked at from outside
    pub fn item_out(&self, i: ItemId, which: usize) -> Option<&Out> {
        self.facts.value(self.lab.view().item(i).facts[which]?)
    }
    pub fn stands_at(&self, i: ItemId) -> Option<&Out> {
        self.facts.value(self.lab.open.get(&i)?.fact)
    }
    /// All that the roots reach.
    pub fn instances(&self) -> Vec<(FactId, ItemId, Vec<Ty>, &Out)> {
        let roots = self
            .roots()
            .map(|i| self.facts.find(&instance_of(i)).expect("a root without a fact"));
        let of = |id: FactId| match self.facts.key(id) {
            Some(FactKey::Instance(i, args)) => (id, *i, args.to_vec(), self.facts.value(id).unwrap()),
            _ => unreachable!(),
        };
        self.facts.reached_from(roots.collect()).into_iter().map(of).collect()
    }
    /// How much there is of everything.
    pub fn sizes(&self) -> Sizes {
        let crates = self.lab.crates.iter().flatten();
        Sizes {
            items: crates.map(|c| c.items.iter().flatten().count()).sum(),
            facts: self.facts.len(),
            types: self.lab.types.live(),
            symbols: self.lab.syms.live(),
        }
    }
    /// What must hold after a complete build, looked at from scratch. Slow.
    pub fn check(&self) {
        self.facts.check();
        if self.options.names != NameWay::Lazy {
            self.check_names();
        }
        self.check_boxes();
        if self.facts.has_edits() {
            self.check_types();
        }
    }
    /// Every name of every scope, solved without tables.
    fn check_names(&self) {
        struct Silent;
        impl Notes for Silent {}
        let v = self.lab.view();
        for i in v.all_items() {
            if !matches!(v.item(i).kind, Kind::Mod | Kind::Block | Kind::Enum) || v.names(i).is_none() {
                continue;
            }
            let here = v.names(i).unwrap();
            let mut solver = Solver::new(v, &self.lab.syms, Silent);
            let mut names: Set<Sym> = here.raw.keys().chain(here.table.keys()).map(|k| k.1).collect();
            for glob in &here.globs {
                for scope in solver.settle(|s| s.glob(*glob)) {
                    let there = v.names(scope).unwrap();
                    names.extend(there.raw.keys().chain(there.table.keys()).map(|k| k.1));
                }
            }
            for name in names {
                for ns in [Ns::T, Ns::V, Ns::M] {
                    let key = (i, ns, name);
                    let text = self.lab.syms.text(name);
                    assert_eq!(table(v, key), solver.settle(|s| s.cell(key)), "table of {key:?} {text}");
                }
            }
        }
    }
    /// Every implementation in its box, and nothing else.
    fn check_boxes(&self) {
        let (v, boxes) = (self.lab.view(), &self.lab.boxes);
        let mut count = 0;
        for i in v.all_items().filter(|i| v.item(*i).kind == Kind::Impl) {
            let is_open = matches!(self.item_out(i, 0).unwrap().val, Val::Header(_, _, Some(_)));
            assert_eq!(is_open, self.lab.open.contains_key(&i), "{i:?} has an open header");
            let place = if is_open {
                self.lab.place(&FactKey::Stands(i), self.stands_at(i).unwrap())
            } else {
                self.lab.place(&FactKey::Item(i, 0), self.item_out(i, 0).unwrap())
            };
            let Some((_, place)) = place else {
                continue;
            };
            if let Some(of) = place.of {
                count += 1;
                assert!(boxes.of[&(of, place.head)].contains(&i));
            }
            if let Some(own) = place.own {
                count += 1;
                assert!(boxes.own[&own].contains(&i));
            }
        }
        let there: usize = boxes.of.values().chain(boxes.own.values()).map(|v| v.len()).sum();
        assert_eq!(count, there, "boxes hold what is gone");
    }
    fn check_types(&self) {
        let v = self.lab.view();
        let mut uses: Map<Ty, u32> = Map::default();
        for (_, kind, _) in self.lab.types.iter() {
            kind.each_held(&mut |part| *uses.entry(part).or_default() += 1);
            if let TyKind::Adt(d, _) = kind
                && let Some(i) = d.as_item()
            {
                v.item(i);
            }
        }
        self.facts.each_held(&mut |t| *uses.entry(t).or_default() += 1);
        for (id, key, _) in self.facts.iter() {
            match key {
                FactKey::Instance(i, _) => {
                    v.item(*i);
                }
                FactKey::Item(i, which) => assert_eq!(v.item(*i).facts[*which as usize], Some(id)),
                _ => {}
            }
        }
        for (t, kind, counted) in self.lab.types.iter() {
            assert_eq!(counted, uses.get(&t).copied().unwrap_or(0), "count of type {kind:?}");
            assert!(counted > 0, "nobody holds {kind:?}");
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sizes {
    pub items: usize,
    pub facts: usize,
    pub types: usize,
    pub symbols: usize,
}
fn instance_of(i: ItemId) -> FactKey {
    FactKey::Instance(i, Box::default())
}

impl Changes {
    fn add(&mut self, delta: Delta, is_first: bool, report: &mut Report) {
        report.calls_solved += delta.calls_solved;
        report.cells_solved += delta.cells_solved;
        if !is_first {
            self.questions.extend(delta.asks);
            self.cells.extend(delta.cells);
        }
        self.must.extend(delta.must);
        self.born.extend(delta.born);
        self.gone_facts.extend(delta.gone_facts);
        self.gone_items.extend(delta.gone);
        self.gone_impls.extend(delta.gone_impls);
        self.roots.extend(delta.roots);
        self.old_syms.extend(delta.old_syms);
        self.new_syms.extend(delta.new_syms);
    }
}

impl Lab {
    /// Where the implementation with this header belongs.
    fn place(&self, key: &FactKey, header: &Out) -> Option<(ItemId, Placed)> {
        let (i, of, at) = match (key, &header.val) {
            (FactKey::Item(i, 0), Val::Header(sig, of, None)) => (i, *of, sig.output),
            (FactKey::Stands(i), Val::Stands(Some(at))) => (i, self.open[i].of, Some(*at)),
            _ => return None,
        };
        let kind = at.map(|t| self.types.kind(t));
        let own = match kind {
            Some(TyKind::Adt(d, _)) if of.is_none() => Some(*d),
            _ => None,
        };
        let head = kind.and_then(|k| k.head()).unwrap_or(BLANKET);
        Some((*i, Placed { of: of.filter(|_| at.is_some()), head, own }))
    }
    /// Takes an implementation out of its box. `questions` gets those that may have another answer.
    fn take_out(&mut self, i: ItemId, questions: &mut Set<Question>) {
        let Some(place) = self.boxes.placed.remove(&i) else {
            return;
        };
        if let Some(of) = place.of {
            remove_from(&mut self.boxes.of, &(of, place.head), i);
            questions.insert(q::impls(of, place.head));
        }
        if let Some(own) = place.own {
            remove_from(&mut self.boxes.own, &own, i);
            // If it is gone, the names it had are among the changed cells.
            if let Some(names) = self.crates[i.krate()].as_ref().and_then(|_| self.view().get(i)?.names.as_ref()) {
                questions.extend(names.raw.keys().map(|k| q::inherent(own, k.1)));
            }
        }
    }
    /// Between the rounds: the implementations with these headers go into their boxes, and whoever looked into a box
    /// that changes is marked.
    fn fill_boxes(&mut self, headers: &[FactId], build: &mut Build<Lab>, has_edits: bool) {
        let mut new = vec![];
        let mut questions = Set::default();
        for id in headers {
            let facts = build.facts();
            let (key, value) = (facts.key(*id).unwrap(), facts.value(*id).unwrap());
            let place = self.place(key, value);
            let gives_way = match (key, &value.val) {
                // It was open before, too, and where it stands comes later, if that changes at all.
                (FactKey::Item(i, 0), Val::Header(_, _, Some(_))) => (!self.open.contains_key(i)).then_some(*i),
                (FactKey::Item(i, 0) | FactKey::Stands(i), _) => place.is_none().then_some(*i),
                _ => None,
            };
            if let Some(i) = gives_way {
                self.take_out(i, &mut questions);
            }
            new.extend(place.filter(|(i, place)| !has_edits || self.boxes.placed.get(i) != Some(place)));
        }
        for (i, place) in new {
            if has_edits {
                self.take_out(i, &mut questions);
                self.boxes.placed.insert(i, place);
            }
            if let Some(of) = place.of {
                self.boxes.of.entry((of, place.head)).or_default().push(i);
                questions.insert(q::impls(of, place.head));
            }
            if let Some(own) = place.own {
                self.boxes.own.entry(own).or_default().push(i);
                let names = self.view().names(i).unwrap();
                questions.extend(names.raw.keys().map(|k| q::inherent(own, k.1)));
            }
        }
        for question in questions {
            build.changed(question);
        }
    }
}
/// Headers that ask about implementations. An implementation of T for `<A as B>::C` needs all implementations of B in
/// their boxes, those of B included that are open themselves. So traits have an order, and where they have none, the
/// header is wrong. rustc sees it so too: as long as it is not known where an implementation of B stands, it could be
/// the one for A.
impl Lab {
    /// Finds out where the open implementations stand, and puts them into their boxes. `made`: headers of this build.
    fn place_open(&mut self, made: &[FactId], build: &mut Build<Lab>, has_edits: bool) {
        self.note_open(made, build);
        if build.is_cancelled() || self.open.is_empty() && self.rings.is_empty() {
            return;
        }
        let levels = self.levels(build);
        let last = levels.values().copied().max().unwrap_or(0);
        for level in 0..=last {
            let is_now = |key: &FactKey| match key {
                FactKey::Stands(i) => self.open[i].of.map_or(0, |of| levels[&of]) == level,
                _ => false,
            };
            let list = build.due().filter(|(_, key)| is_now(key)).map(|(fact, _)| fact).collect();
            let made = build.round(self, list);
            self.fill_boxes(&made, build, has_edits);
        }
    }
    /// Which headers are open now, and which no longer.
    fn note_open(&mut self, made: &[FactId], build: &mut Build<Lab>) {
        for header in made {
            let facts = build.facts();
            let (Some(FactKey::Item(i, 0)), Some(Val::Header(_, of, open))) =
                (facts.key(*header).cloned(), facts.value(*header).map(|out| out.val.clone()))
            else {
                continue;
            };
            let old = self.open.remove(&i);
            match (open, old) {
                (Some(open), old) => {
                    let fact = old.map_or_else(|| build.add(FactKey::Stands(i)), |old| old.fact);
                    self.open.insert(i, OpenHeader { fact, of, asks: Def::item(open.asks) });
                }
                (None, Some(old)) => build.forget(self, old.fact),
                (None, None) => {}
            }
        }
    }
    /// For each trait with open implementations when it is its turn, so that all traits that they ask about come
    /// before. Notes which traits are in a ring; for these it does not matter.
    fn levels(&mut self, build: &mut Build<Lab>) -> Map<Def, usize> {
        let mut asks: Map<Def, Vec<Def>> = Map::default();
        for open in self.open.values() {
            if let Some(of) = open.of {
                asks.entry(of).or_default().push(open.asks);
            }
        }
        let is_in_ring = |of: &Def| {
            let (mut todo, mut seen) = (asks[of].clone(), Set::default());
            while let Some(next) = todo.pop() {
                if next == *of {
                    return true;
                }
                if seen.insert(next) {
                    todo.extend(asks.get(&next).into_iter().flatten());
                }
            }
            false
        };
        let rings: Set<Def> = asks.keys().copied().filter(is_in_ring).collect();
        for changed in rings.symmetric_difference(&self.rings) {
            build.changed(q::ring(*changed));
        }
        let mut levels: Map<Def, usize> = rings.iter().map(|of| (*of, 0)).collect();
        while levels.len() < asks.len() {
            for (of, asked) in &asks {
                // One without open implementations is ready from the start.
                let below = |asked: &Def| {
                    if asks.contains_key(asked) {
                        levels.get(asked).map(|l| l + 1)
                    } else {
                        Some(0)
                    }
                };
                let level = asked.iter().map(below).collect::<Option<Vec<_>>>();
                if let Some(level) = level.filter(|_| !levels.contains_key(of)) {
                    levels.insert(*of, level.into_iter().max().unwrap_or(0));
                }
            }
        }
        if self.slip == Some(Slip::Levels) {
            levels.values_mut().for_each(|level| *level = 0);
        }
        self.rings = rings;
        levels
    }
}
fn remove_from<K: Eq + std::hash::Hash>(boxes: &mut Map<K, Vec<ItemId>>, key: &K, i: ItemId) {
    let list = boxes.get_mut(key).unwrap();
    list.retain(|x| *x != i);
    if list.is_empty() {
        boxes.remove(key);
    }
}

fn micros(start: Instant) -> u32 {
    start.elapsed().as_micros() as u32
}
fn timed<R>(f: impl FnOnce() -> R) -> (R, u32) {
    let start = Instant::now();
    let result = f();
    (result, micros(start))
}
/// `f` for each, on several threads.
pub fn each<T: Sync>(threads: usize, list: &[T], f: impl Fn(&T) + Sync) {
    if threads == 1 || list.len() < 2 {
        list.iter().for_each(f);
        return;
    }
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(list.len()) {
            let work = || {
                while let Some(x) = list.get(next.fetch_add(1, Relaxed)) {
                    f(x)
                }
            };
            let builder = std::thread::Builder::new().stack_size(derust_facts::Options::default().stack);
            builder.spawn_scoped(scope, work).expect("no thread could be started");
        }
    });
}
