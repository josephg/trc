//! Is the edited project what a fresh start would have made of the same recipes? Compared are what every body was told,
//! every answer in the tables, and how much there is. Numbers differ between the two, so terms are compared by what
//! they say.
use crate::{lab::*, project::*, template::*};
use derust_facts::Options;
use derust_traits::{
    ids::*,
    items::{Items, Scheme},
    known::*,
    lifetimes::{Rule, Side},
    overlap::Overlap,
    reads::{Read, ReadKind},
    solve::{Asker, Choice, Question},
    term::*,
    terms::Terms,
};
use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};
use std::{
    hash::{BuildHasher, Hash},
    sync::Arc,
};

/// What a term says, as a number: with items by their numbers in the template and texts as they are written.
pub struct Meaning<'a> {
    lab: &'a Lab,
    done: FxHashMap<Term, u64>,
    /// Not for large worlds.
    compares_reads: bool,
}
fn hash(what: impl Hash) -> u64 {
    FxBuildHasher.hash_one(what)
}
impl<'a> Meaning<'a> {
    pub fn new(lab: &'a Lab) -> Self {
        Meaning {
            lab,
            done: FxHashMap::default(),
            compares_reads: lab.template.rows.len() < 1000 || lab.is_in_order,
        }
    }
    pub fn term(&mut self, term: Term) -> u64 {
        if let Some(&done) = self.done.get(&term) {
            return done;
        }
        let terms = &self.lab.tables.terms;
        let mut kind = terms.kind(term);
        if let Some(item) = item_of(kind) {
            kind = with_item(kind, self.lab.items.back(item));
        }
        let own = match kind {
            Kind::Value(text) => hash((1, terms.text_of(text))),
            Kind::Pattern(text) => hash((2, terms.text_of(text))),
            Kind::FnPointer(header, n) => hash((3, terms.text_of(header.abi), header.safe, header.variadic, n)),
            kind => hash((4, kind)),
        };
        let children: Vec<u64> = terms.children(term).iter().map(|&t| self.term(t)).collect();
        let meaning = hash((own, children));
        self.done.insert(term, meaning);
        meaning
    }
    fn schemes(&mut self, all: &[Scheme]) -> Vec<(u64, u64)> {
        all.iter().map(|s| (self.term(s.erased), self.term(s.written))).collect()
    }
    fn source(&self, by: Source) -> Source {
        match by {
            Source::Impl(id) => Source::Impl(ImplId(self.lab.impl_of_template(id))),
            other => other,
        }
    }
    fn rules(&mut self, rules: &[Rule]) -> Vec<(u64, u64)> {
        let mut side = |side: Side| match side {
            Side::Type(term) => hash((1, self.term(term))),
            other => hash((2, other)),
        };
        let mut all: Vec<_> = rules.iter().map(|&Rule(a, b)| (side(a), side(b))).collect();
        all.sort();
        all
    }
    fn end(&mut self, end: &End) -> Option<(Verdict, u64, Option<u64>, Option<Vec<(u64, u64)>>)> {
        let told = end.as_ref()?;
        let choice = match told.choice {
            Choice::Undecided => 0,
            Choice::Nothing => 1,
            Choice::Is(by) => hash(self.source(by)),
        };
        let rules = told.rules.as_ref().map(|rules| self.rules(rules));
        Some((told.verdict, choice, told.bindings.map(|t| self.term(t)), rules))
    }
    fn all_terms(&mut self) -> Vec<u64> {
        let all: Vec<Term> = self.lab.tables.terms.all().collect();
        all.into_iter().map(|t| self.term(t)).collect()
    }
    /// All that an answer has read, itself and through other answers. Which answers lie between hangs on where somebody
    /// came into a ring.
    fn reads(&mut self, answer: &derust_traits::known::Answer) -> Vec<(ReadKind, u64)> {
        let terms = Terms::new(&self.lab.tables.terms);
        let (mut all, mut seen) = (vec![], FxHashSet::default());
        let mut todo: Vec<Read> = answer.each_read(&terms).collect();
        while let Some(read) = todo.pop() {
            if !seen.insert(read) {
                continue;
            }
            match read.kind() {
                ReadKind::Answer => {
                    let (table, id) = read.place_of_answer();
                    todo.extend(self.lab.tables.known[table].get(id).each_read(&terms));
                }
                // Whether a mark is there hangs on who asked first, and a list is read by a hash of numbers.
                ReadKind::Mark | ReadKind::MarksOf | ReadKind::Late | ReadKind::Bucket | ReadKind::Lifetimes => {}
                ReadKind::Impl => all.push((read.kind(), self.lab.impl_of_template(ImplId(read.number())))),
                kind => all.push((kind, self.lab.items.back(read.number()))),
            }
        }
        all.sort_by_key(|(kind, what)| (*kind as u8, *what));
        all.into_iter().map(|(kind, what)| (kind, u64::from(what))).collect()
    }
    /// All answers of a table, by what was asked.
    fn answers(&mut self, table: usize) -> FxHashMap<u64, Said> {
        let mut all = FxHashMap::default();
        let known = &self.lab.tables.known[table];
        known.each(|_, answer| {
            let env = self.lab.envs().get(answer.env).clauses();
            let key = hash((self.term(answer.goal), self.schemes(env)));
            let found = answer.found().expect("after a complete build none is empty");
            let said = Said {
                verdict: found.verdict,
                by: found.by.map(|by| self.source(by)),
                value: found.value.map(|t| self.term(t)),
                goal: answer.goal,
                env: answer.env,
                reads: if self.compares_reads {
                    self.reads(answer)
                } else {
                    vec![]
                },
            };
            all.insert(key, said);
        });
        all
    }
}
struct Said {
    verdict: Verdict,
    by: Option<Source>,
    value: Option<u64>,
    goal: Term,
    env: EnvId,
    /// What it has read, but for marks: whether one is there hangs on who asked first.
    reads: Vec<(ReadKind, u64)>,
}
impl Said {
    fn is_like(&self, other: &Said) -> bool {
        (self.verdict, self.by, self.value) == (other.verdict, other.by, other.value)
    }
}

/// How much was compared.
#[derive(Clone, Copy, Default, Debug)]
pub struct Compared {
    pub builds: u64,
    pub ends: u64,
    /// Types behind opaque ones that came from facts.
    pub hidden: u64,
    /// Pairs of impls that may overlap.
    pub pairs: u64,
    pub answers: u64,
    /// One of the two is "too deep" and the other no yes: which it is hangs on who asks first.
    pub too_deep: u64,
    /// Answers that are the same and have read other things: `not decided` if the lists of impls have another order,
    /// and `no` in rings.
    pub other_reads: u64,
    /// Answers that are other ones after a fresh start, but the same if a fresh solver is asked only this.
    pub by_order: u64,
    /// Answers that only one of the two has.
    pub only_one: u64,
    /// Builds after which there is not as much as after a fresh start, and some body was told "too deep": how far it
    /// got hangs on what was known, and so does what it has read.
    pub uneven: u64,
    /// Builds in which an opaque type hangs on itself. Only what does not hang on it is compared.
    pub rings: u64,
}
impl std::ops::AddAssign for Compared {
    fn add_assign(&mut self, other: Compared) {
        self.builds += other.builds;
        self.ends += other.ends;
        self.hidden += other.hidden;
        self.pairs += other.pairs;
        self.answers += other.answers;
        self.too_deep += other.too_deep;
        self.only_one += other.only_one;
        self.by_order += other.by_order;
        self.other_reads += other.other_reads;
        self.uneven += other.uneven;
        self.rings += other.rings;
    }
}
fn is_refused_too_deep(a: Verdict, b: Verdict) -> bool {
    (a == Verdict::TooDeep || b == Verdict::TooDeep) && a != Verdict::Yes && b != Verdict::Yes
}

/// A new project by the same recipes, which has begun to take in edits as well, so that nothing is left that nobody
/// holds.
pub fn fresh(of: &Project) -> Project {
    fresh_from(of, 0)
}
/// The same, but the bodies begin with this one.
pub fn fresh_from(of: &Project, first: usize) -> Project {
    let lab = &of.world.lab;
    let mut fresh = Project::new(
        &lab.template,
        &of.world.asked,
        lab.recipes.clone(),
        Options { threads: 1, ..Options::default() },
        true,
    );
    fresh.world.lab.is_in_order = lab.is_in_order;
    fresh.begin_with(first);
    let did = fresh.build(Limit::None);
    assert!(did.is_complete);
    fresh.begin_edits();
    fresh
}
/// Answers that only one of the two has, and who holds them.
pub fn show_only_one(project: &Project, fresh: &Project) {
    for (a, b, whose) in [(project, fresh, "the edited one"), (fresh, project, "the fresh one")] {
        let whole = (a, b);
        let (a, b) = (&a.world.lab, &b.world.lab);
        let there = Meaning::new(b).answers(0);
        let mut meaning = Meaning::new(a);
        let terms = Terms::new(&a.tables.terms);
        let show = |id| {
            let answer = a.tables.known[0].get(id);
            let found = answer.found().expect("a complete build");
            let env = a.envs().get(answer.env).clauses().len();
            let goal = terms.show(answer.goal, &|item| a.name(item));
            format!("{goal} under {env} bounds: {:?} by {:?}", found.verdict, found.by)
        };
        let mut count = 0;
        a.tables.known[0].each(|id, answer| {
            let env = a.envs().get(answer.env).clauses();
            let key = hash((meaning.term(answer.goal), meaning.schemes(env)));
            if there.contains_key(&key) {
                return;
            }
            count += 1;
            if count % 97 == 1 {
                let (inner, outer) = a.tables.who_reads(0, id);
                let of_lifetimes = a.tables.who_reads_for_lifetimes(0, id);
                let first = of_lifetimes
                    .first()
                    .map(|&id| (show(id), a.tables.who_reads(0, id).1, a.tables.who_reads_for_lifetimes(0, id).len()));
                println!("  {} | read by {outer} outside, {:?}", show(id), inner.first().map(|&id| show(id)));
                // What the first of its readers has read, here and there.
                // Up to one that both have.
                let (mut top, mut steps) = (id, 0);
                while let Some(&up) = a.tables.who_reads(0, top).0.first() {
                    (top, steps) = (up, steps + 1);
                    let answer = a.tables.known[0].get(top);
                    let env = a.envs().get(answer.env).clauses();
                    if there.contains_key(&hash((meaning.term(answer.goal), meaning.schemes(env)))) {
                        break;
                    }
                }
                println!("      {steps} above it: {} read by {} outside", show(top), a.tables.who_reads(0, top).1);
                if let Some(reader) = Some(top).filter(|_| steps > 0) {
                    let of = |p: &Project, goal: u64| {
                        let mut meaning = Meaning::new(&p.world.lab);
                        let known = &p.world.lab.tables.known[0];
                        let terms = Terms::new(&p.world.lab.tables.terms);
                        let mut found = vec![];
                        known.each(|_, answer| {
                            if meaning.term(answer.goal) == goal {
                                found.extend(answer.noted_reads().iter().map(|read| match read.as_answer() {
                                    Some((_, id)) => terms.show(known.get(id).goal, &|item| p.world.lab.name(item)),
                                    None => format!("{read:?}"),
                                }));
                            }
                        });
                        found
                    };
                    let goal = meaning.term(a.tables.known[0].get(reader).goal);
                    println!("      its reader has read here {:?}", of(whole.0, goal));
                    println!("      its reader has read there {:?}", of(whole.1, goal));
                }
                // The bodies that have read the topmost one, and what they have read on the other side.
                let read = derust_traits::reads::Read::answer(0, top);
                for (n, (&x, &y)) in whole.0.bodies.iter().zip(&whole.1.bodies).enumerate() {
                    let (Some(Value::Body { reads: x, .. }), Some(Value::Body { reads: y, ends, .. })) =
                        (whole.0.facts.value(x), whole.1.facts.value(y))
                    else {
                        continue;
                    };
                    if x.contains(&read) && steps < 9 {
                        println!("      body {n} here {x:?}");
                        println!("      body {n} there {y:?} {ends:?}");
                    }
                }
                println!("      for lifetimes by {} {first:?}", of_lifetimes.len());
            }
        });
        println!("{count} answers only in {whose}");
    }
}
/// A term of one world in another by the same recipes.
fn carry(from: &Lab, to: &Lab, term: Term) -> Term {
    let (terms, new) = (from.terms(), to.terms());
    let text = |id| new.text(&terms.text_of(id));
    let kind = match terms.kind(term) {
        Kind::Value(id) => Kind::Value(text(id)),
        Kind::Pattern(id) => Kind::Pattern(text(id)),
        Kind::FnPointer(header, n) => Kind::FnPointer(FnHeader { abi: text(header.abi), ..header }, n),
        kind => match item_of(kind) {
            Some(item) => with_item(kind, to.items.get(from.items.back(item)).expect("the same items")),
            None => kind,
        },
    };
    let children: Vec<Term> = terms.children(term).iter().map(|&t| carry(from, to, t)).collect();
    new.make(kind, &children)
}
/// What a solver says that has not been asked anything before.
fn asked_alone(of: &Project, table: usize, goal: Term, env: EnvId) -> Verdict {
    let lab = &of.world.lab;
    let nobody = Arc::new(Asked { bodies: vec![], hidden: vec![], pairs: vec![] });
    let options = Options { threads: 1, ..Options::default() };
    let mut alone = Project::new(&lab.template, &nobody, lab.recipes.clone(), options, true);
    alone.world.lab.is_in_order = lab.is_in_order;
    alone.build(Limit::None);
    let new = &alone.world.lab;
    let goal = carry(lab, new, goal);
    let bounds = lab.envs().get(env).clauses().iter();
    let bounds = bounds.map(|s| Scheme { erased: carry(lab, new, s.erased), written: carry(lab, new, s.written) });
    let env = new.envs().add(new.terms(), bounds.collect());
    let (rules, mode) = Known::of_index(table);
    let mut asker = Asker::new(new, rules, mode);
    asker.settings.fuel = lab.template.fuel();
    let question = Question::new(&asker.terms, goal).expect("it was asked before");
    asker.ask(question, env).verdict
}

/// Compares the project with a fresh start. In rings the solver itself may say one thing or another by who asks first,
/// also without any edit. So if the two differ, others are tried in which the bodies begin elsewhere; one has to be
/// like it.
pub fn compare_with_fresh(project: &Project) -> Result<Compared, String> {
    let first = match compare(project, &fresh(project)) {
        Err(e) => e,
        compared => return compared,
    };
    for from in 1..project.bodies.len() {
        if let Ok(compared) = compare(project, &fresh_from(project, from)) {
            return Ok(Compared { by_order: compared.by_order + 1, ..compared });
        }
    }
    Err(first)
}
/// After a complete build: compares the project with a fresh one, and what it counts with a count from scratch.
pub fn compare(project: &Project, fresh: &Project) -> Result<Compared, String> {
    project.check()?;
    let mut compared = Compared { builds: 1, ..Compared::default() };
    let (lab, new) = (&project.world.lab, &fresh.world.lab);
    let mut has_too_deep = false;
    // An opaque type hangs on itself: what is behind it is an error, and hangs on who asks first.
    let mut has_ring = [project, fresh].iter().any(|p| p.has_shaky());
    let (mut meaning, mut of_new) = (Meaning::new(lab), Meaning::new(new));
    for (i, (&a, &b)) in project.bodies.iter().zip(&fresh.bodies).enumerate() {
        let (Some(Value::Body { ends: a, is_shaky: x, .. }), Some(Value::Body { ends: b, is_shaky: y, .. })) =
            (project.facts.value(a), fresh.facts.value(b))
        else {
            return Err(format!("body {i} was not made"));
        };
        if *x || *y {
            has_ring = true;
            continue;
        }
        for (n, (a, b)) in a.iter().zip(b).enumerate() {
            compared.ends += 1;
            let is_too_deep = |end: &End| end.as_ref().is_some_and(|told| told.verdict == Verdict::TooDeep);
            has_too_deep |= is_too_deep(a) || is_too_deep(b);
            if meaning.end(a) == of_new.end(b) {
                continue;
            }
            if let (Some(a), Some(b)) = (a, b) {
                if is_refused_too_deep(a.verdict, b.verdict) {
                    compared.too_deep += 1;
                    continue;
                }
            }
            let goal = project.world.asked.bodies[i].goals[n];
            let terms = Terms::new(lab.template.world.terms());
            let goal = lab.template.world.show(&terms, goal.term);
            if std::env::var_os("SHOW").is_some() {
                for project in [project, fresh] {
                    project.show_hidden();
                }
            }
            return Err(format!("body {i} asks {goal}: {a:?}, a fresh start says {b:?}"));
        }
    }
    for (i, (&a, &b)) in project.pairs.iter().zip(&fresh.pairs).enumerate() {
        let (Some(Value::Pair { overlap: a, is_shaky: x, .. }), Some(Value::Pair { overlap: b, is_shaky: y, .. })) =
            (project.facts.value(a), fresh.facts.value(b))
        else {
            return Err(format!("pair {i} was not made"));
        };
        if *x || *y {
            continue;
        }
        compared.pairs += 1;
        let is_apart = |overlap: Option<Overlap>| overlap.map(|overlap| overlap == Overlap::Apart);
        if is_apart(*a) != is_apart(*b) {
            return Err(format!("the impls {:?}: {a:?}, a fresh start says {b:?}", project.world.asked.pairs[i]));
        }
    }
    for (&item, &a) in &project.world.hidden {
        let b = fresh.world.hidden[&item];
        let (Some(Value::Hidden { row: a, ends: x, .. }), Some(Value::Hidden { row: b, ends: y, .. })) =
            (project.facts.value(a), fresh.facts.value(b))
        else {
            return Err(format!("what is behind {item} was not made"));
        };
        if has_ring {
            continue;
        }
        compared.hidden += 1;
        let (a, b) = (a.hidden.map(|s| meaning.term(s.written)), b.hidden.map(|s| of_new.term(s.written)));
        if a != b {
            return Err(format!(
                "behind the opaque type {item} is another type; its questions: {x:?}, a fresh start says {y:?}"
            ));
        }
    }
    if has_ring {
        compared.rings += 1;
        return Ok(compared);
    }
    for table in 0..Known::TABLES {
        let (old, new_ones) = (meaning.answers(table), of_new.answers(table));
        for (key, a) in &old {
            let Some(b) = new_ones.get(key) else {
                compared.only_one += 1;
                continue;
            };
            compared.answers += 1;
            if a.is_like(b) {
                if a.reads != b.reads {
                    compared.other_reads += 1;
                    // For a no one part that fails is enough, and in a ring it hangs on where one came in which is met
                    // first. Any other answer rests on all its parts.
                    if lab.is_in_order && a.verdict != Verdict::No {
                        let goal = Terms::new(&lab.tables.terms).show(a.goal, &|item| lab.name(item));
                        if std::env::var_os("SHOW").is_some() {
                            println!("---- the edited one");
                            project.show_hidden();
                            println!("---- the fresh one");
                            fresh.show_hidden();
                        }
                        return Err(format!(
                            "{goal}: {:?} has read {:?}, a fresh start {:?}",
                            a.verdict, a.reads, b.reads
                        ));
                    }
                }
                continue;
            }
            if is_refused_too_deep(a.verdict, b.verdict) {
                compared.too_deep += 1;
                continue;
            }
            // In a ring it may hang on where one comes in, without any edit.
            if asked_alone(project, table, a.goal, a.env) == a.verdict {
                compared.by_order += 1;
                continue;
            }
            if std::env::var_os("SHOW").is_some() {
                println!("---- the edited one");
                project.show_hidden();
                println!("---- the fresh one");
                fresh.show_hidden();
            }
            let goal = Terms::new(&lab.tables.terms).show(a.goal, &|item| lab.name(item));
            return Err(format!(
                "{goal}: {:?} by {:?}, a fresh start says {:?} by {:?}",
                a.verdict, a.by, b.verdict, b.by
            ));
        }
        compared.only_one += new_ones.keys().filter(|key| !old.contains_key(key)).count() as u64;
    }
    if compared.only_one > 0 && std::env::var_os("ONLY_ONE").is_some() {
        show_only_one(project, fresh);
    }
    let (a, b) = (lab.tables.sizes(), new.tables.sizes());
    // Two impls that fit are enough for "not decided": in another order others are looked at, and other marks.
    if a != b && (has_too_deep || !lab.is_in_order) {
        compared.uneven += 1;
    } else if a != b && compared.only_one == 0 {
        let (here, there): (Vec<u64>, Vec<u64>) = (meaning.all_terms(), of_new.all_terms());
        let show = |lab: &Lab, all: &[u64], other: &[u64]| {
            let terms = Terms::new(&lab.tables.terms);
            let only = lab.tables.terms.all().zip(all).filter(|(_, meaning)| !other.contains(meaning));
            let name = |term| terms.show(term, &|item| lab.name(item));
            let who = |term| lab.tables.readers_of_mark(term).into_iter().map(name).collect::<Vec<_>>();
            only.map(|(term, _)| (name(term), who(term))).collect::<Vec<_>>()
        };
        let (only_here, only_there) = (show(lab, &here, &there), show(new, &there, &here));
        return Err(format!(
            "there is {a:?}, after a fresh start {b:?}; only here {only_here:?}, only there {only_there:?}"
        ));
    }
    Ok(compared)
}
