//! What must hold whatever is asked, tried on real questions.
use super::{speed::*, *};
use derust_traits::{
    heads::Head,
    items::Scheme,
    lifetimes::*,
    reads::{Read, ReadKind},
    solve,
};
use derust_traits_world::asked::{RelationKind as Said, Said as Answer};
use rustc_hash::{FxHashMap, FxHashSet};

/// Random enough, and the same in each run.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
    fn shuffle<X>(&mut self, all: &mut [X]) {
        for i in (1..all.len()).rev() {
            all.swap(i, self.below(i + 1));
        }
    }
}

/// All answers of a table.
type Table = FxHashMap<(Term, EnvId), Found>;

fn found_of(answer: &derust_traits::known::Answer) -> Found {
    answer.found().expect("no edit has emptied it")
}
fn table(world: &World, rules: Rules) -> Table {
    let mut table = Table::default();
    world.known(rules, Mode::Check).each(|_, answer| {
        table.insert((answer.goal, answer.env), found_of(answer));
    });
    table
}
/// But for the height.
fn is_same(a: &Found, b: &Found) -> bool {
    (a.verdict, a.value, a.by) == (b.verdict, b.value, b.by)
}

/// What one test found: how many were compared, how many are wrong, and an example.
#[derive(Default)]
struct Result {
    compared: usize,
    wrong: usize,
    example: String,
}

impl Result {
    fn compare(&mut self, holds: bool, example: impl FnOnce() -> String) {
        self.compared += 1;
        if !holds {
            self.wrong += 1;
            if self.example.is_empty() {
                self.example = example();
            }
        }
    }
    fn join(&mut self, other: Result) {
        self.compared += other.compared;
        self.wrong += other.wrong;
        if self.example.is_empty() {
            self.example = other.example;
        }
    }
    /// How many are wrong.
    fn print(&self, name: &str) -> u64 {
        let verdict = if self.wrong == 0 { "ok" } else { "WRONG" };
        println!("{verdict:5} {name}: {} of {} {}", self.wrong, self.compared, self.example);
        self.wrong as u64
    }
}

/// Whether all holds.
pub fn all(options: &Options) -> bool {
    let (mut world, asked) = load_with_questions(options);
    let wants = |name: &str| options.just.as_ref().is_none_or(|just| just == name);
    let parts = portions(&asked, 64);
    let mut wrong = 0;
    for rules in crate::BOTH_RULES {
        println!("-- rules of the {} solver", name_of(rules));
        world.forget();
        settle(&world, &parts, 1, rules);
        let base = table(&world, rules);
        if wants("order") {
            wrong += other_order(&mut world, &parts, rules, &base);
        }
        if wants("alone") {
            wrong += asked_alone(&world, rules, &base);
        }
        if wants("few-bounds") {
            wrong += few_bounds(&mut world, &parts, rules);
        }
        if wants("short-ways") {
            wrong += short_ways(&mut world, &parts, rules);
        }
        if wants("crates") {
            wrong += from_each_crate(&mut world, &asked, &parts, rules);
        }
        world.forget();
    }
    println!("-- once");
    if wants("overlap") {
        wrong += pairs::together(options, &mut world, 4);
    }
    if wants("edits") {
        wrong += edits(&mut world, &asked);
    }
    if wants("lifetimes") {
        wrong += lifetimes(&world, &asked);
    }
    if wrong == 0 {
        println!("all hold");
    } else {
        println!("{wrong} do not hold");
    }
    wrong == 0
}

/// The answers do not hang on what was asked before, nor on the number of threads.
fn other_order(world: &mut World, parts: &[Portion], rules: Rules, base: &Table) -> u64 {
    let mut wrong = 0;
    for (threads, seed) in [(1, 7), (8, 11), (8, 13)] {
        let mut parts = parts.to_vec();
        Random(seed).shuffle(&mut parts);
        world.forget();
        settle(world, &parts, threads, rules);
        let now = table(world, rules);
        let (mut result, mut heights) = (Result::default(), 0);
        for (key, was) in base {
            let Some(is) = now.get(key) else { continue };
            result.compare(is_same(was, is), || format!("{} {was:?} {is:?}", show(world, key.0)));
            heights += usize::from(is_same(was, is) && was.height != is.height);
        }
        wrong += result.print(&format!("other order, {threads} threads, same answer"));
        println!("      height differs for {heights}");
    }
    wrong
}

/// Each question alone says the same without a table. A sample, but for those that take too long.
fn asked_alone(world: &World, rules: Rules, base: &Table) -> u64 {
    const ONE_IN: usize = 97;
    const FUEL: u64 = 200_000;
    let mut result = Result::default();
    let mut keys: Vec<&(Term, EnvId)> = base.keys().collect();
    keys.sort();
    for &(goal, env) in keys.into_iter().step_by(ONE_IN) {
        let mut a = Asker::new(world, rules, Mode::Check);
        a.settings = Settings { use_known: false, fuel: FUEL, ..Settings::default() };
        let found = a.ask(solve::Question::new(&a.terms, goal).expect("it was answered"), env);
        if a.counts.steps >= FUEL {
            continue;
        }
        let was = &base[&(goal, env)];
        result.compare(is_same(was, &found), || format!("{} alone {found:?} table {was:?}", show(world, goal)));
    }
    result.print("asked alone, no table")
}

/// The question that finished code asked, without its lifetimes, if it is about a trait and has no variables.
fn finished_question(a: &mut Asker<World>, question: &Question) -> Option<solve::Question> {
    let goal = a.terms.erase(question.goal);
    let is_wanted = question.asker == asked::Asker::Finished
        && matches!(a.terms.kind(goal), Kind::Trait(_))
        && !a.terms.global.has(goal, Flags::VAR);
    solve::Question::new(&a.terms, goal).filter(|_| is_wanted)
}

/// The bounds that a goal can come to are enough.
fn few_bounds(world: &mut World, parts: &[Portion], rules: Rules) -> u64 {
    const FUEL: u64 = 100_000;
    world.forget();
    settle(world, parts, 4, rules);
    let world = &*world;
    // A bound by what it says, as its place differs.
    let bound_or_source = |env: EnvId, by: Option<Source>| match by {
        Some(Source::Env(place)) => Err::<Option<Source>, Scheme>(world.envs().get(env).clauses()[place as usize]),
        by => Ok(by),
    };
    let results = on_threads(4, parts, |(asked, questions)| {
        let mut result = Result::default();
        for question in questions.iter() {
            let env = env_of(world, question);
            let mut a = asker(world, asked, question, rules);
            let Some(wanted) = finished_question(&mut a, question) else {
                continue;
            };
            let cut = a.cut_env(wanted.goal(), env);
            if cut == env {
                continue;
            }
            let few = a.ask(wanted, env);
            let mut b = asker(world, asked, question, rules);
            b.settings = Settings { cut_bounds: false, use_known: false, fuel: FUEL, ..Settings::default() };
            let all = b.ask(wanted, env);
            if b.counts.steps >= FUEL {
                continue;
            }
            let same = few.verdict == all.verdict && bound_or_source(cut, few.by) == bound_or_source(env, all.by);
            result.compare(same, || format!("{} {few:?} full {all:?}", show(world, wanted.goal())));
        }
        result
    });
    let mut all = Result::default();
    results.into_iter().for_each(|result| all.join(result));
    all.print("few bounds as good as all")
}

/// What is said at once of a question without variables is what working on it comes to, also if it is said again.
fn short_ways(world: &mut World, parts: &[Portion], rules: Rules) -> u64 {
    const FUEL: u64 = 100_000;
    world.forget();
    settle(world, parts, 4, rules);
    let world = &*world;
    let results = on_threads(4, parts, |(asked, questions)| {
        let mut result = Result::default();
        for question in questions.iter() {
            let env = env_of(world, question);
            let mut a = asker(world, asked, question, rules);
            let goal = a.terms.erase(question.goal);
            if a.terms.global.has(goal, Flags::VAR) {
                continue;
            }
            let Some(short) = a.known(goal, env) else {
                continue;
            };
            let again = a.known(goal, env);
            let mut b = asker(world, asked, question, rules);
            b.settings = Settings { use_known: false, fuel: FUEL, ..Settings::default() };
            let long = b.try_all(vec![solve::Pending::new(goal, env)]);
            if b.counts.steps >= FUEL {
                continue;
            }
            let same = again == Some(short) && short.verdict == long.verdict;
            result.compare(same, || format!("{} {short:?} {again:?} long {long:?}", show(world, goal)));
        }
        result
    });
    let mut all = Result::default();
    results.into_iter().for_each(|result| all.join(result));
    all.print("short ways as good as the rules")
}

/// One answer for all crates: each crate alone, with only the impls that it sees.
fn from_each_crate(world: &mut World, asked: &[Asked], parts: &[Portion], rules: Rules) -> u64 {
    world.forget();
    settle(world, parts, 4, rules);
    let base = table(world, rules);
    let mut result = Result::default();
    let mut done = FxHashSet::default();
    for Asked { name, .. } in asked {
        if !done.insert(name) {
            continue;
        }
        world.forget();
        let its: Vec<Portion> = parts.iter().filter(|(asked, _)| asked.name == *name).copied().collect();
        on_threads(4, &its, |(asked, questions)| {
            for question in questions.iter() {
                let mut a = asker(world, asked, question, rules);
                a.settings.strict_view = true;
                answer(&mut a, question, env_of(world, question));
            }
        });
        for (key, own) in table(world, rules) {
            let Some(for_all) = base.get(&key) else { continue };
            result.compare(is_same(&own, for_all), || {
                format!("{}: {name} sees {own:?}, all {for_all:?}", show(world, key.0))
            });
        }
    }
    result.print("same from every crate that asks")
}

/// Takes one impl away at a time: every answer that changes must be among those that their reads call dead.
fn edits(world: &mut World, asked: &[Asked]) -> u64 {
    const IMPLS: usize = 60;
    const ONE_IN: usize = 211;
    const FUEL: u64 = 30_000;
    world.forget();
    for asked in asked {
        for question in &asked.questions {
            let mut a = asker(world, asked, question, Rules::Old);
            a.note_reads(true);
            answer(&mut a, question, env_of(world, question));
        }
    }
    let shared = &*world;
    let known = shared.known(Rules::Old, Mode::Check);
    let mut all = vec![];
    known.each(|id, _| all.push(id));
    all.sort();
    let answers = |ids: &[AnswerId]| ids.iter().map(|&id| (id, known.get(id))).collect::<Vec<_>>();
    let all = answers(&all);
    let reads: usize = all.iter().map(|(_, a)| a.noted_reads().len()).sum();
    let reads_later = |&&(id, a): &&(AnswerId, &derust_traits::known::Answer)| {
        a.noted_reads()
            .iter()
            .any(|r| r.as_answer().is_some_and(|(_, other)| other >= id))
    };
    let later = all.iter().filter(reads_later).count();
    println!(
        "      {} answers read {reads} things; {later} read an answer with a number not below their own",
        all.len()
    );

    let used: FxHashSet<ImplId> = all
        .iter()
        .filter_map(|(_, a)| {
            if let Some(Source::Impl(id)) = found_of(a).by {
                Some(id)
            } else {
                None
            }
        })
        .collect();
    let mut used: Vec<ImplId> = used.into_iter().collect();
    used.sort();
    Random(5).shuffle(&mut used);
    used.truncate(IMPLS);
    let (mut dead_by_list, mut dead_by_head, mut changed, mut missed, mut example) = (0, 0, 0, 0, String::new());
    for &gone in &used {
        let an_impl = shared.impl_(gone);
        let terms = Terms::new(shared.terms());
        let list = match Head::of(&terms, terms.child(an_impl.head.erased, 0)) {
            Some(head) => Read::bucket(an_impl.of, head),
            None => Read::of(ReadKind::Blanket, an_impl.of.0),
        };
        let sieve = Asker::new(shared, Rules::Old, Mode::Check);
        let (mut dead, mut fitting) = (FxHashSet::default(), FxHashSet::default());
        for (id, answer) in &all {
            let reads = |dead: &FxHashSet<AnswerId>, what: Read| {
                answer
                    .each_read(&terms)
                    .any(|read| read == what || read.as_answer().is_some_and(|(_, other)| dead.contains(&other)))
            };
            if reads(&dead, list) {
                dead.insert(*id);
            }
            // Finer: the goal itself says whether the impl could have mattered.
            let is_about = terms.kind(answer.goal) == Kind::Trait(an_impl.of);
            if reads(&fitting, Read::of(ReadKind::Impl, gone.0))
                || is_about && sieve.may_fit(an_impl.head.erased, answer.goal)
            {
                fitting.insert(*id);
            }
        }
        dead_by_list += dead.len();
        dead_by_head += fitting.len();
        let changes = |answer: &derust_traits::known::Answer| {
            let mut a = Asker::new(shared, Rules::Old, Mode::Check);
            a.settings = Settings { use_known: false, without: Some(gone), fuel: FUEL, ..Settings::default() };
            let now = a.ask(solve::Question::new(&a.terms, answer.goal).expect("it was answered"), answer.env);
            a.counts.steps < FUEL && !is_same(&now, &found_of(answer))
        };
        for (id, answer) in all.iter().filter(|(id, _)| dead.contains(id)) {
            if changes(answer) {
                changed += 1;
                missed += u64::from(!fitting.contains(id));
            }
        }
        for (_, answer) in all.iter().step_by(ONE_IN).filter(|(id, _)| !dead.contains(id)) {
            if changes(answer) {
                missed += 1;
                example = format!("{} {:?}", show(shared, answer.goal), found_of(answer).verdict);
            }
        }
    }
    let verdict = if missed == 0 { "ok" } else { "WRONG" };
    println!("{verdict:5} edits: {missed} answers changed that were not called dead {example}");
    let average = |sum: usize| sum / used.len().max(1);
    println!(
        "      on average, for one impl taken away: {} dead by list, {} dead if goal and header are compared, {} \
            changed",
        average(dead_by_list),
        average(dead_by_head),
        average(changed)
    );
    world.forget();
    missed
}

/// The relations between the lifetimes of a question, against those that rustc's solvers register.
fn lifetimes(world: &World, asked: &[Asked]) -> u64 {
    const SHOWN: usize = 12;
    let mut wrong = 0;
    for (i, rules) in crate::BOTH_RULES.into_iter().enumerate() {
        let results = on_threads(6, &portions(asked, 64), |(asked, questions)| {
            let (mut compared, mut without, mut tally, mut example) = (0u64, 0u64, Tally::default(), None);
            for question in questions.iter().filter(|q| q.asker == asked::Asker::Finished) {
                let Some(said) = asked.said[i].get(&question.id) else {
                    continue;
                };
                let terms = Terms::new(world.terms());
                let is_trait = matches!(terms.kind(question.goal), Kind::Trait(_) | Kind::ForAll(_));
                if said.answered != Answered::Yes || said.lifetimes.is_empty() || !is_trait {
                    continue;
                }
                let theirs = rules_of_rustc(world, said, rules);
                let ours = our_rules(world, asked, question, rules);
                compared += 1;
                without += u64::from(theirs.is_empty());
                if ours == theirs {
                    continue;
                }
                let what = if theirs.iter().all(|rule| ours.contains(rule)) {
                    "more than rustc"
                } else if ours.iter().all(|rule| theirs.contains(rule)) {
                    "less than rustc"
                } else {
                    "other than rustc"
                };
                tally.add(what);
                example.get_or_insert_with(|| {
                    let (file, id) = (asked.from.suffix(), question.id);
                    let goal = show(world, question.goal);
                    format!("{what}: {}.{file} {id} {goal}\n        lab {ours:?}\n        rustc {theirs:?}", asked.name)
                });
            }
            (compared, without, tally, example)
        });
        let (mut compared, mut without, mut all, mut examples) = (0, 0, Tally::default(), vec![]);
        for (n, none, tally, example) in results {
            compared += n;
            without += none;
            all.join(tally);
            examples.extend(example);
        }
        wrong += all.0.values().sum::<u64>();
        let verdict = if all.0.is_empty() { "ok" } else { "WRONG" };
        println!(
            "{verdict:5} lifetimes, {} solver: {compared} questions, {without} without any relation, differ: {:?}",
            name_of(rules),
            all.0
        );
        examples
            .iter()
            .take(SHOWN)
            .for_each(|e| println!("      {}", e.chars().take(900).collect::<String>()));
    }
    wrong
}
/// Each lifetime at its place in the question, or what it is by itself.
fn rules_between(terms: &Terms, relations: &mut Vec<Relation>, places: &FxHashMap<Term, Vec<Side>>) -> Box<[Rule]> {
    relations.extend(places.keys().map(|&t| Relation::equal(t, t)));
    rules_from(relations, |t| {
        let mut sides = places.get(&t).cloned().unwrap_or_default();
        sides.extend(Side::of(terms, t));
        sides
    })
}
fn rules_of_rustc(world: &World, said: &Answer, rules: Rules) -> Box<[Rule]> {
    let mut a = Asker::new(world, rules, Mode::Check);
    let mut places: FxHashMap<Term, Vec<Side>> = FxHashMap::default();
    for &(number, lifetime) in &said.lifetimes {
        places.entry(lifetime).or_default().push(Side::At(number as u16));
    }
    let mut relations = vec![];
    for &(kind, x, y) in &said.relations {
        match kind {
            Said::Equal => relations.push(Relation::equal(x, y)),
            Said::Outlives => relations.push(Relation::outlives(y, x)),
            Said::TypeOutlives => {
                relations.extend(a.parts_that_outlive(x).into_iter().map(|part| Relation::outlives(part, y)));
            }
        }
    }
    rules_between(&a.terms, &mut relations, &places)
}
fn our_rules(world: &World, asked: &Asked, question: &Question, rules: Rules) -> Box<[Rule]> {
    let mut a = asker(world, asked, question, rules);
    let mut numbers = vec![];
    a.terms.visit_each(question.goal, &mut |t| {
        if let Kind::LifetimeVar(i) = a.terms.kind(t) {
            numbers.push(i);
        }
        true
    });
    let mut own: FxHashMap<u32, Term> = FxHashMap::default();
    let mut places: FxHashMap<Term, Vec<Side>> = FxHashMap::default();
    for number in numbers {
        let lifetime = a.lifetime_variable();
        own.insert(number, lifetime);
        places.entry(lifetime).or_default().push(Side::At(number as u16));
    }
    let goal = a.terms.map(question.goal, &mut |terms, t, _| match terms.kind(t) {
        Kind::LifetimeVar(i) => Some(own[&i]),
        _ => None,
    });
    let mut relations = a.relations_of(goal, env_of(world, question));
    rules_between(&a.terms, &mut relations, &places)
}

/// The test of the order must be able to fail: with an impl missing in one of two runs it does.
pub fn can_fail(options: &Options) -> bool {
    let (mut world, asked) = load_with_questions(options);
    let parts = portions(&asked, 64);
    world.forget();
    settle(&world, &parts, 1, Rules::Old);
    let base = table(&world, Rules::Old);
    let without = world
        .impl_ids()
        .find(|&id| world.name(Item::Impl(id)).starts_with("core::clone::"));
    world.forget();
    for (asked, questions) in &parts {
        for question in questions.iter() {
            let mut a = asker(&world, asked, question, Rules::Old);
            a.settings.without = without;
            answer(&mut a, question, env_of(&world, question));
        }
    }
    let now = table(&world, Rules::Old);
    let differs = base
        .iter()
        .filter(|(key, was)| now.get(key).is_some_and(|is| !is_same(was, is)))
        .count();
    println!("with one impl of `Clone` missing, {differs} answers differ");
    differs > 0
}
