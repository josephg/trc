//! A project that stays: rows and bodies are facts, and an edit goes through them as it will in the compiler.
//!
//! 1. The rows that the edit touches are made, in a first round.
//! 2. They are put in force, and the solver's tables say which answers may have changed. Those that somebody has read
//!    are
//!    asked again. Whoever read one that came out differently is told.
//! 3. The bodies that are due are made, in a second round.
use crate::{lab::*, template::*};
use derust_facts::{self as facts, Counts, FactId, Facts, Holds, Keeping, Options, Stopped};
use derust_traits::{
    env::Envs,
    heads::{Bucket, Head},
    ids::*,
    items::*,
    known::*,
    lifetimes::Rule,
    overlap::{overlap_with_reads, Observer, Overlap},
    reads::{Read, ReadKind},
    solve::{Asker, Choice, Own, Pending, Question, STACK},
    tables::{Held, Wanted},
    term::*,
    trial::Trial,
};
use rustc_hash::FxHashMap;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

/// A question of a body, in the terms of the template.
#[derive(Clone, Copy, Debug)]
pub struct Goal {
    pub term: Term,
    /// Parameters from this number on are types that the body does not know yet.
    pub open_from: u32,
    pub mode: Mode,
    /// It wants to know as well what the answer says about lifetimes.
    pub lifetimes: bool,
    /// It wants no more than a yes, and looks first whether that stands in the goal, as bodies do.
    pub is_quick: bool,
}
#[derive(Clone, Debug)]
pub struct Body {
    /// Whose bounds are in scope.
    pub within: Option<u32>,
    pub goals: Vec<Goal>,
}

/// An opaque type of which only a body knows what is behind it.
#[derive(Clone, Debug)]
pub struct Hidden {
    pub opaque: u32,
    /// If all of these hold it is what the template says,
    pub goals: Vec<Goal>,
    /// and else this.
    pub otherwise: Term,
}
/// All that is asked.
pub struct Asked {
    pub bodies: Vec<Body>,
    pub hidden: Vec<Hidden>,
    /// Impls of one trait, by their numbers in the template, of which somebody wants to know whether they overlap.
    pub pairs: Vec<Pair>,
}
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub impls: [u32; 2],
    pub negative_counts: bool,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    Row(Place),
    Body(u32),
    /// By the number of the opaque type in the template.
    Hidden(u32),
    Pair(u32),
}
/// What a body was told about one of its questions. `None`: something in it is gone.
pub type End = Option<Told>;
#[derive(Clone, PartialEq, Debug)]
pub struct Told {
    pub verdict: Verdict,
    pub choice: Choice,
    /// What was not known, as a tuple.
    pub bindings: Option<Term>,
    pub rules: Option<Box<[Rule]>>,
}
pub enum Value {
    Row(Option<Arc<Row>>),
    /// `is_shaky`: it hangs on an opaque type that hangs on itself. That is an error in rustc; what comes out here
    /// hangs on who asks first.
    Body {
        ends: Vec<End>,
        reads: Box<[Read]>,
        is_shaky: bool,
    },
    /// The whole row, with what is behind it.
    Pair {
        /// `None`: one of the two is gone.
        overlap: Option<Overlap>,
        reads: Box<[Read]>,
        is_shaky: bool,
    },
    Hidden {
        row: Opaque,
        /// What it was told about its questions.
        ends: Vec<End>,
        reads: Box<[Read]>,
        is_shaky: bool,
    },
}
/// What the tables count: their entries, and that somebody has read something.
pub enum Shared {
    Entry(Held),
    Read(Read),
}
facts::holds! { impl Holds<Shared> for enum Key { Row(place), Body(number), Hidden(item), Pair(number) } }
facts::holds_nothing!(Place);
/// Still by hand: the terms of rows and rules do not say themselves that they are held.
impl Holds<facts::Held<Shared>> for Value {
    fn each_held(&self, found: &mut dyn FnMut(facts::Held<Shared>)) {
        let (held, reads) = held_by(self);
        reads.iter().for_each(|&read| found(Shared::Read(read).into()));
        held.into_iter().for_each(|what| found(Shared::Entry(what).into()));
    }
}
/// What may change and is no row.
#[derive(Hash)]
enum Other {
    Read(Read),
    /// Whether an item of the template is there, and by which number.
    Item(u32),
    Bounds(u32),
    /// The row of an opaque type.
    Row(u32),
    /// Whether an impl is there.
    Impl(Place),
}
fn question(what: Other) -> facts::Question {
    facts::Question::new(what)
}

/// The lab and what it is asked.
pub struct World {
    pub lab: Lab,
    pub asked: Arc<Asked>,
    /// The facts of what is behind opaque types, by the numbers of these in the template.
    pub hidden: FxHashMap<u32, FactId>,
}

/// The items as a fact sees them that asks: all are those of the lab, but what is behind some opaque types is a fact
/// itself, for which it may have to wait.
struct Door<'a, 'r, 'b> {
    world: &'b World,
    /// It is lent to one thread; `Items` wants to be lent to many.
    ask: Mutex<&'a mut facts::Asker<'r, 'b, World>>,
    was_stopped: AtomicBool,
    is_shaky: AtomicBool,
}
impl<'a, 'r, 'b> Door<'a, 'r, 'b> {
    fn new(world: &'b World, ask: &'a mut facts::Asker<'r, 'b, World>) -> Self {
        Door {
            world,
            ask: Mutex::new(ask),
            was_stopped: AtomicBool::new(false),
            is_shaky: AtomicBool::new(false),
        }
    }
    /// Whether something that was seen through it hangs on a ring.
    fn end(self) -> Result<(&'a mut facts::Asker<'r, 'b, World>, bool), Stopped> {
        if self.was_stopped.into_inner() {
            return Err(Stopped);
        }
        Ok((self.ask.into_inner().unwrap(), self.is_shaky.into_inner()))
    }
    fn lab(&self) -> &Lab {
        &self.world.lab
    }
}
impl Items for Door<'_, '_, '_> {
    fn terms(&self) -> &Global {
        self.lab().terms()
    }
    fn envs(&self) -> &Envs {
        self.lab().envs()
    }
    fn known(&self, rules: Rules, mode: Mode) -> &Known {
        self.lab().known(rules, mode)
    }
    fn trait_(&self, id: TraitId) -> Option<&Trait> {
        self.lab().trait_(id)
    }
    fn assoc(&self, id: AssocId) -> Option<&Assoc> {
        self.lab().assoc(id)
    }
    fn adt(&self, id: AdtId) -> Option<&Adt> {
        self.lab().adt(id)
    }
    fn opaque(&self, id: OpaqueId) -> Option<&Opaque> {
        let known = self.lab().opaque(id)?;
        let Some(&fact) = self.world.hidden.get(&self.lab().items.back(id.0)) else {
            return Some(known);
        };
        match self.ask.lock().unwrap().get(fact) {
            Ok(Some(Value::Hidden { row, is_shaky, .. })) => {
                self.is_shaky.fetch_or(*is_shaky, Relaxed);
                Some(row)
            }
            Ok(Some(_)) => unreachable!("the fact of an opaque type"),
            // It waits for whoever asks here. What stands in the lab does not say what is behind it.
            Ok(None) => {
                self.is_shaky.store(true, Relaxed);
                Some(known)
            }
            Err(Stopped) => {
                self.was_stopped.store(true, Relaxed);
                Some(known)
            }
        }
    }
    fn signature(&self, id: FnId) -> Option<&FnItem> {
        self.lab().signature(id)
    }
    fn coroutine(&self, id: CoroutineId) -> Option<&Coroutine> {
        self.lab().coroutine(id)
    }
    fn impl_(&self, id: ImplId) -> &Impl {
        self.lab().impl_(id)
    }
    fn impls(&self, of: TraitId, head: Option<Head>) -> &Bucket {
        self.lab().impls(of, head)
    }
    fn has_special(&self, of: TraitId) -> bool {
        self.lab().has_special(of)
    }
    fn lang(&self) -> &Lang {
        self.lab().lang()
    }
    fn crate_of(&self, item: Item) -> CrateId {
        self.lab().crate_of(item)
    }
}
/// What came of the questions of a fact.
struct Ends {
    ends: Vec<End>,
    reads: Box<[Read]>,
    is_shaky: bool,
}
impl World {
    /// `defines`: the opaque type that the body is about.
    fn ends_of<'b>(
        &'b self,
        within: Option<u32>,
        goals: &[Goal],
        defines: Option<u32>,
        ask: &mut facts::Asker<'_, 'b, World>,
    ) -> Result<Ends, Stopped> {
        let lab = &self.lab;
        let mut items = Default::default();
        goals.iter().for_each(|goal| lab.template.items_in_term(goal.term, &mut items));
        items.extend(defines);
        items.into_iter().for_each(|item| ask.note(question(Other::Item(item))));
        within.into_iter().for_each(|item| ask.note(question(Other::Bounds(item))));
        let env = lab.env_of(within);
        let mut translator = Translator::new(lab);
        let (mut ends, mut reads) = (vec![], vec![]);
        let door = Door::new(self, ask);
        for mode in [Mode::Check, Mode::Code] {
            let mut asker = Asker::new(&door, Rules::Old, mode);
            set_up(&mut asker, lab.tables.trial);
            asker.settings.fuel = lab.template.fuel();
            asker.own = defines
                .and_then(|item| lab.items.get(item))
                .map(|id| Own::Opaque(OpaqueId(id)))
                .into_iter()
                .collect();
            for goal in goals.iter().filter(|goal| goal.mode == mode) {
                ends.push(translator.term(goal.term).map(|term| told(&mut asker, term, goal, env)));
            }
            reads.extend(asker.take_reads());
        }
        let (ask, is_shaky) = door.end()?;
        reads.iter().for_each(|&read| ask.note(question(Other::Read(read))));
        Ok(Ends { ends, reads: reads.into(), is_shaky })
    }
}
fn set_up<I: Items>(asker: &mut Asker<I>, trial: Trial) {
    asker.note_reads(true);
    asker.plant(trial);
}
fn told<I: Items>(a: &mut Asker<I>, term: Term, goal: &Goal, env: EnvId) -> Told {
    let term = a.terms.erase(term);
    let mut open: Vec<(Kind, Term)> = vec![];
    let mut wanted = vec![];
    a.terms.visit(term, &mut |t| {
        let kind = a.terms.kind(t);
        let is_open = matches!(kind, Kind::Param(i) if i >= goal.open_from) || kind.variable().is_some();
        if is_open && !wanted.contains(&kind) {
            wanted.push(kind);
        }
        true
    });
    for kind in wanted {
        let var = match kind {
            Kind::IntVar(_) => VarKind::Integer,
            Kind::FloatVar(_) => VarKind::Float,
            Kind::ConstVar(_) => VarKind::Const,
            _ => VarKind::Type,
        };
        open.push((kind, a.variable(var)));
    }
    let term = a.terms.map(term, &mut |terms, t, _| {
        let kind = terms.kind(t);
        open.iter().find(|(of, _)| *of == kind).map(|(_, variable)| *variable)
    });
    // The reference to a type is noted with the type.
    if let Some(&me) = a.terms.children(term).first() {
        if !a.terms.kind(me).is_lifetime() {
            let made = a.terms.reference(Mutability::Not, me);
            assert_eq!(a.terms.children(made).last(), Some(&me), "a reference to another type");
        }
    }
    if goal.is_quick && !term.is_local() && matches!(a.terms.kind(term), Kind::Trait(_)) {
        let is_yes =
            a.known_yes(term, env).is_some() || a.try_all(vec![Pending::new(term, env)]).verdict == Verdict::Yes;
        let verdict = if is_yes { Verdict::Yes } else { Verdict::No };
        return Told { verdict, choice: Choice::Undecided, bindings: None, rules: None };
    }
    let outcome = a.try_all(vec![Pending::new(term, env)]);
    let bindings = (!open.is_empty() && outcome.verdict != Verdict::No).then(|| {
        let all: Vec<Term> = open.iter().map(|(_, variable)| *variable).collect();
        let all = a.terms.make(Kind::Tuple, &all);
        plain(a, all)
    });
    let question = Question::new(&a.terms, term).filter(|_| goal.lifetimes && outcome.verdict == Verdict::Yes);
    let rules = question.map(|question| a.rules_of(question, env));
    Told { verdict: outcome.verdict, choice: outcome.choice, bindings, rules }
}
/// With variables numbered by first use and lifetimes erased.
fn plain<I: Items>(a: &mut Asker<I>, term: Term) -> Term {
    let term = a.resolve(term);
    let mut variables: Vec<Term> = vec![];
    a.terms.map(term, &mut |terms, t, _| {
        let kind = terms.kind(t);
        if matches!(kind, Kind::LifetimeVar(_) | Kind::Static | Kind::Named(_)) {
            return Some(terms.global.erased());
        }
        kind.variable()?;
        let i = variables.iter().position(|&v| v == t).unwrap_or_else(|| {
            variables.push(t);
            variables.len() - 1
        }) as u32;
        Some(terms.global.make(Kind::TypeVar(i), &[]))
    })
}

impl facts::World for World {
    type Key = Key;
    type Value = Value;
    type Shared = Shared;
    type Notes = ();

    fn make<'b>(&'b self, key: &'b Key, ask: &mut facts::Asker<'_, 'b, World>) -> Result<Value, Stopped> {
        Ok(match key {
            Key::Row(place) => Value::Row(Translator::new(&self.lab).row(*place).map(Arc::new)),
            Key::Body(i) => {
                let body = &self.asked.bodies[*i as usize];
                let Ends { ends, reads, is_shaky } = self.ends_of(body.within, &body.goals, None, ask)?;
                Value::Body { ends, reads, is_shaky }
            }
            Key::Pair(i) => {
                let pair = self.asked.pairs[*i as usize];
                let place = |i: usize| Place::Impl(pair.impls[i]);
                (0..2).for_each(|i| ask.note(question(Other::Impl(place(i)))));
                let door = Door::new(self, ask);
                let ids = [0, 1].map(|i| self.lab.row_at(place(i)).and(self.lab.impls.get(pair.impls[i])));
                let found = if let [Some(a), Some(b)] = ids {
                    let here = Observer { here: CrateId(0), sees: None, negative_counts: pair.negative_counts };
                    Some(overlap_with_reads(&door, here, ImplId(a), ImplId(b), self.lab.tables.trial))
                } else {
                    None
                };
                let (ask, is_shaky) = door.end()?;
                let (overlap, reads) = found.map_or((None, Box::default()), |(overlap, reads)| (Some(overlap), reads));
                reads.iter().for_each(|&read| ask.note(question(Other::Read(read))));
                Value::Pair { overlap, reads, is_shaky }
            }
            Key::Hidden(item) => {
                let hidden = self.asked.hidden.iter().find(|h| h.opaque == *item).expect("one of them");
                let Ends { ends, reads, is_shaky } = self.ends_of(None, &hidden.goals, Some(*item), ask)?;
                let does_hold = ends.iter().flatten().all(|told| told.verdict == Verdict::Yes);
                // The row of the lab does not say what is behind it; its own recipe is another question.
                ask.note(question(Other::Row(*item)));
                let mut items = Default::default();
                self.lab.template.items_in_term(hidden.otherwise, &mut items);
                items.into_iter().for_each(|item| ask.note(question(Other::Item(item))));
                let mut translator = Translator::new(&self.lab);
                let row = match self.lab.row_at(Place::Opaque(*item)).map(|row| &**row) {
                    Some(Row::Opaque(row)) => {
                        let as_written = self.lab.hidden_as_written(*item, &mut translator);
                        let otherwise = translator.part(Scheme { erased: hidden.otherwise, written: hidden.otherwise });
                        let behind = as_written.filter(|_| does_hold).unwrap_or(otherwise);
                        let erased = derust_traits::terms::Terms::new(self.lab.terms()).erase(behind.erased);
                        Opaque { hidden: Some(Scheme { erased, ..behind }), ..row.clone() }
                    }
                    // It is gone, and nobody asks.
                    _ => Opaque::default(),
                };
                Value::Hidden { row, ends, reads, is_shaky }
            }
        })
    }
    fn is_same(old: &Value, new: &Value) -> bool {
        match (old, new) {
            (Value::Row(a), Value::Row(b)) => a == b,
            (Value::Body { ends: a, .. }, Value::Body { ends: b, .. }) => a == b,
            (Value::Pair { overlap: a, .. }, Value::Pair { overlap: b, .. }) => a == b,
            (Value::Hidden { row: a, is_shaky: x, .. }, Value::Hidden { row: b, is_shaky: y, .. }) => (a, x) == (b, y),
            _ => false,
        }
    }
    fn has_errors(_: &Value) -> bool {
        false
    }
    fn keeping(_: &Key) -> Keeping {
        Keeping::Owner
    }
    fn hold(&mut self, shared: Shared) {
        match shared {
            Shared::Entry(what) => self.lab.tables.hold(what),
            Shared::Read(read) => self.lab.tables.hold_read(read),
        }
    }
    fn release(&mut self, shared: Shared) {
        match shared {
            Shared::Entry(what) => self.lab.tables.release(what),
            Shared::Read(read) => self.lab.tables.release_read(read),
        }
    }
    fn count_new(&mut self, (): &()) {
        self.lab.tables.absorb();
    }
    fn sweep_new(&mut self, (): ()) {}
}
fn ends_hold(ends: &[End], hold: &mut impl FnMut(Term)) {
    for told in ends.iter().flatten() {
        told.bindings.into_iter().for_each(&mut *hold);
        let rules = told.rules.iter().flat_map(|rules| rules.iter());
        rules.for_each(|rule| rule.each_term(hold));
    }
}
pub fn held_by(value: &Value) -> (Vec<Held>, &[Read]) {
    let mut held = vec![];
    let mut hold = |term| held.push(Held::Term(term));
    match value {
        Value::Row(row) => {
            row.iter().for_each(|row| row.each_term(&mut hold));
            (held, &[])
        }
        Value::Hidden { row, ends, reads, .. } => {
            Row::Opaque(row.clone()).each_term(&mut hold);
            ends_hold(ends, &mut hold);
            (held, reads)
        }
        Value::Pair { reads, .. } => (held, reads),
        Value::Body { ends, reads, .. } => {
            ends_hold(ends, &mut hold);
            (held, reads)
        }
    }
}

pub struct Project {
    pub world: World,
    pub facts: Facts<World>,
    rows: Vec<(Place, FactId)>,
    pub bodies: Vec<FactId>,
    pub pairs: Vec<FactId>,
    /// Rows that were made or are to be, and that are not in force yet.
    pending: Vec<Place>,
    /// The order in which the bodies are made in the next build, if it is not theirs.
    body_order: Vec<FactId>,
}
/// What one build did, for measurements.
#[derive(Clone, Copy, Default, Debug)]
pub struct Did {
    pub is_complete: bool,
    pub rows: usize,
    pub emptied: usize,
    pub asked_again: usize,
    pub came_out_different: usize,
    pub bodies: usize,
    pub bodies_same: usize,
    /// See `Study`. How many answers changed among those that were emptied, and how many of these no goal would have
    /// told by itself.
    pub by_lists: usize,
    pub by_goals: usize,
    pub changed: usize,
    pub not_by_goals: usize,
    pub for_marks: Option<Duration>,
    /// In the solver's tables: hearing of the change, asking again, giving up. Without the making of facts.
    pub in_tables: Duration,
}
impl std::ops::AddAssign for Did {
    fn add_assign(&mut self, other: Did) {
        self.is_complete |= other.is_complete;
        self.rows += other.rows;
        self.emptied += other.emptied;
        self.asked_again += other.asked_again;
        self.came_out_different += other.came_out_different;
        self.bodies += other.bodies;
        self.bodies_same += other.bodies_same;
        self.by_lists += other.by_lists;
        self.by_goals += other.by_goals;
        self.changed += other.changed;
        self.not_by_goals += other.not_by_goals;
    }
}
/// Where a build is cancelled.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Limit {
    None,
    /// After so many facts.
    Facts(usize),
    /// After so many answers were asked again.
    Answers(usize),
}

impl Project {
    pub fn new(
        template: &Arc<Template>,
        asked: &Arc<Asked>,
        recipes: Recipes,
        options: Options,
        is_shuffled: bool,
    ) -> Project {
        let lab = Lab::new(template, recipes, is_shuffled);
        let mut this = Project {
            world: World { lab, asked: asked.clone(), hidden: FxHashMap::default() },
            facts: Facts::new(options),
            rows: vec![],
            bodies: vec![],
            pairs: vec![],
            body_order: vec![],
            pending: template.rows.keys().copied().collect(),
        };
        for &place in template.rows.keys() {
            this.rows.push((place, this.facts.add(Key::Row(place))));
        }
        this.bodies = (0..asked.bodies.len() as u32).map(|i| this.facts.add(Key::Body(i))).collect();
        this.pairs = (0..asked.pairs.len() as u32).map(|i| this.facts.add(Key::Pair(i))).collect();
        for hidden in &asked.hidden {
            let fact = this.facts.add(Key::Hidden(hidden.opaque));
            this.world.hidden.insert(hidden.opaque, fact);
            this.world.lab.late.insert(hidden.opaque);
        }
        let hidden = this.world.hidden.values().copied();
        let all: Vec<FactId> = hidden
            .chain(
                this.rows
                    .iter()
                    .map(|(_, id)| *id)
                    .chain(this.bodies.iter().chain(&this.pairs).copied()),
            )
            .collect();
        this.facts.make(all);
        this
    }
    /// Before the first build: the bodies are made in turn, beginning with this one.
    pub fn begin_with(&mut self, first: usize) {
        let (before, from) = self.bodies.split_at(first);
        let order: Vec<FactId> = from.iter().chain(before).copied().collect();
        self.body_order = order;
    }
    pub fn has_shaky(&self) -> bool {
        self.facts
            .iter()
            .any(|(_, _, value)| matches!(value, Some(Value::Hidden { is_shaky: true, .. })))
    }
    /// For looking into what went wrong.
    pub fn show_hidden(&self) {
        let lab = &self.world.lab;
        let terms = derust_traits::terms::Terms::new(lab.terms());
        println!("-- what is behind opaque types, and the answers that hang on it");
        for (_, key, value) in self.facts.iter() {
            if let Some(Value::Hidden { row, is_shaky, .. }) = value {
                let behind = row.hidden.map(|s| terms.show(s.written, &|item| lab.name(item)));
                println!("{key:?} {behind:?} shaky {is_shaky}");
            }
        }
        for table in 0..Known::TABLES {
            lab.tables.known[table].each(|id, answer| {
                let goal = terms.show(answer.goal, &|item| lab.name(item));
                println!("{table} {id:?} {goal} {:?} {:?}", answer.found().map(|f| f.verdict), answer.noted_reads());
            });
        }
    }
    fn row_fact(&self, place: Place) -> FactId {
        let at = self
            .rows
            .binary_search_by_key(&place, |(place, _)| *place)
            .expect("a row of the template");
        self.rows[at].1
    }
    /// An edit, and the build after it.
    pub fn step(&mut self, changes: &[(Place, Recipe)], limit: Limit) -> Did {
        let (dirty, moved) = self.world.lab.change_recipes(changes);
        for &place in &dirty {
            let id = self.row_fact(place);
            self.facts.make_again(id);
        }
        for item in moved {
            self.facts.changed(question(Other::Item(item)));
        }
        self.pending.extend(dirty);
        self.pending.sort();
        self.pending.dedup();
        self.build(limit)
    }
    pub fn build(&mut self, limit: Limit) -> Did {
        let mut did = Did::default();
        self.world.lab.tables.begin_build();
        let row_facts: Vec<FactId> = self.pending.iter().map(|&place| self.row_fact(place)).collect();
        let Project { world, facts, pending, body_order, .. } = self;
        let mut build = facts.build(if let Limit::Facts(n) = limit { Some(n) } else { None });
        let due: Vec<FactId> = build
            .due()
            .filter(|(_, key)| matches!(key, Key::Row(_)))
            .map(|(id, _)| id)
            .collect();
        did.rows = build.round(world, due).len();
        if !build.is_cancelled() {
            let row_of = |id: &FactId| match build.facts().value(*id) {
                Some(Value::Row(row)) => row.clone(),
                _ => unreachable!("it was made in the first round"),
            };
            let rows: Vec<_> = pending.iter().copied().zip(row_facts.iter().map(row_of)).collect();
            for place in pending.drain(..) {
                if let Place::Impl(_) = place {
                    build.changed(question(Other::Impl(place)));
                }
                if let Place::Opaque(item) = place {
                    build.changed(question(Other::Row(item)));
                }
            }
            let effects = world.lab.put_in_force(rows);
            did.emptied = effects.emptied;
            did.for_marks = effects.for_marks;
            did.in_tables = effects.telling;
            let start = Instant::now();
            let studied = effects.study;
            for read in effects.changed {
                build.changed(question(Other::Read(read)));
            }
            for item in effects.bounds {
                build.changed(question(Other::Bounds(item)));
            }
            let mut wanted = world.lab.tables.wanted();
            if let Some(mut study) = studied {
                let all = world.lab.tables.all_emptied();
                study.by_lists.extend(all.iter().map(|wanted| (wanted.table, wanted.id)));
                ask_again(&world.lab, &all, 1);
                world.lab.tables.absorb();
                let changed = world.lab.tables.take_changed();
                let slots = changed.iter().filter_map(|read| read.as_answer());
                (did.by_lists, did.by_goals) = (study.by_lists.len(), study.by_goals.len());
                did.changed = slots.clone().count();
                did.not_by_goals = slots.filter(|slot| !study.by_goals.contains(slot)).count();
                changed.into_iter().for_each(|read| build.changed(question(Other::Read(read))));
                // What is left of them has no answer for others.
                wanted.retain(|wanted| wanted.lifetimes || is_empty(&world.lab, wanted));
            }
            if let Limit::Answers(n) = limit {
                if n < wanted.len() {
                    wanted.truncate(n);
                    build.cancel();
                }
            }
            did.asked_again = wanted.len();
            ask_again(&world.lab, &wanted, build.facts().options().threads);
            world.lab.tables.were_asked(&wanted);
            let changed = world.lab.tables.take_changed();
            did.came_out_different = changed.len();
            for read in changed {
                build.changed(question(Other::Read(read)));
            }
            world.lab.tables.drop_unwanted();
            did.in_tables += start.elapsed();
            // What is behind an opaque type may come out differently, and that shows only in the round that comes.
            let late: Vec<u32> = build
                .due()
                .filter_map(|(_, key)| if let Key::Hidden(item) = key { Some(*item) } else { None })
                .collect();
            for number in late.into_iter().filter_map(|item| world.lab.items.get(item)) {
                did.emptied += world.lab.tables.doubt(Read::of(ReadKind::Hidden, number));
            }
            let mut due: Vec<FactId> = build.due().map(|(id, _)| id).collect();
            if !body_order.is_empty() {
                due.retain(|id| !body_order.contains(id));
                due = body_order.drain(..).chain(due).collect();
            }
            did.bodies = build.round(world, due).len();
        }
        let Counts { is_complete, may_reuse_numbers, same, .. } = build.finish(world).or_panic();
        did.is_complete = is_complete;
        did.bodies_same = same;
        let start = Instant::now();
        world.lab.tables.sweep(is_complete);
        did.in_tables += start.elapsed();
        if may_reuse_numbers {
            world.lab.items.reuse();
            world.lab.impls.reuse();
        }
        did
    }
    /// How long it took: the tables and rows, the facts with what they hold, and giving up what nobody holds.
    pub fn begin_edits(&mut self) -> [Duration; 3] {
        let start = Instant::now();
        self.world.lab.begin_edits();
        let rows = start.elapsed();
        self.facts.begin_edits(&mut self.world, []);
        let facts = start.elapsed();
        self.world.lab.tables.sweep(true);
        [rows, facts - rows, start.elapsed() - facts]
    }
    /// Everything counted again from scratch.
    pub fn check(&self) -> Result<(), String> {
        self.facts.check();
        let mut held = self.world.lab.held_by_rows();
        let mut reads = vec![];
        for (_, _, value) in self.facts.iter() {
            let (terms, its_reads) = held_by(value.expect("a complete build"));
            held.extend(terms);
            reads.extend_from_slice(its_reads);
        }
        self.world.lab.tables.check(&held, &reads)
    }
}

fn is_empty(lab: &Lab, wanted: &Wanted) -> bool {
    lab.tables.known[wanted.table].get(wanted.id).found().is_none()
}
/// Fills the emptied answers that somebody has read.
fn ask_again(lab: &Lab, wanted: &[Wanted], threads: usize) {
    let work = |wanted: &[Wanted]| {
        for wanted in wanted {
            let (rules, mode) = Known::of_index(wanted.table);
            let mut asker = Asker::new(lab, rules, mode);
            set_up(&mut asker, lab.tables.trial);
            asker.settings.fuel = lab.template.fuel();
            let question = Question::new(&asker.terms, wanted.goal).expect("it was asked before");
            asker.ask(question, wanted.env);
            if wanted.lifetimes {
                asker.rules_of(question, wanted.env);
            }
        }
    };
    if threads == 1 || wanted.len() < 2 {
        return work(wanted);
    }
    let parts = Mutex::new(wanted.chunks(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            let work = || loop {
                let part = parts.lock().unwrap().next();
                let Some(part) = part else { break };
                work(part);
            };
            std::thread::Builder::new()
                .stack_size(STACK)
                .spawn_scoped(scope, work)
                .expect("a thread");
        }
    });
}
