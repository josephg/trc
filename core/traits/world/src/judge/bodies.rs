//! Plays the bodies as rustc's type checker went through them, with open questions waiting in `Open`.
use super::*;
use derust_traits::open::{Open, QuestionId};
use derust_traits::solve;
use derust_traits_world::asked::{Body, Event};
use rustc_hash::FxHashMap;
use std::time::Duration;

#[derive(Default, Clone, Debug)]
pub struct Cost {
    questions: u64,
    bindings: u64,
    tries: u64,
    steps: u64,
    fit: u64,
    remembered: u64,
    time: Duration,
    waiting: u64,
    clashes: u64,
    missed: u64,
    /// What the bodies themselves have read, each thing once for each body.
    reads: u64,
}

impl std::ops::AddAssign for Cost {
    fn add_assign(&mut self, other: Cost) {
        self.questions += other.questions;
        self.bindings += other.bindings;
        self.tries += other.tries;
        self.steps += other.steps;
        self.fit += other.fit;
        self.remembered += other.remembered;
        self.time += other.time;
        self.waiting += other.waiting;
        self.clashes += other.clashes;
        self.missed += other.missed;
        self.reads += other.reads;
    }
}

/// How a question of a body ended.
struct End {
    verdict: Verdict,
    choice: Choice,
    goal: Term,
    /// What rustc said last.
    said: Option<Answered>,
}

/// `watched`: after each run all waiting questions are tried, to see whether one moves without having been woken.
fn play(world: &World, asked: &Asked, body: &Body, rules: Rules, watched: bool) -> (Vec<End>, Cost) {
    play_with(&mut one_asker(world, rules), world, asked, body, watched)
}
/// For one body after the other.
fn one_asker(world: &World, rules: Rules) -> Asker<'_, World> {
    const FUEL: u64 = 3_000_000;
    let mut a = Asker::new(world, rules, Mode::Check);
    a.settings.fuel = FUEL;
    a.note_reads(world.note_reads);
    a
}
fn play_with<'w>(
    a: &mut Asker<'w, World>,
    world: &'w World,
    asked: &Asked,
    body: &Body,
    watched: bool,
) -> (Vec<End>, Cost) {
    a.next_body();
    a.sees = world.seen_from(&asked.name);
    a.own = own(&body.own);
    let env = world.env_of(body.item);
    let mut open = Open::default();
    let mut cost = Cost::default();
    let mut variables = Entered::new();
    let mut said: Vec<Option<Answered>> = vec![];
    let mut asked_before: FxHashMap<Term, usize> = FxHashMap::default();
    let mut ids: Vec<QuestionId> = vec![];
    let run = |open: &mut Open, a: &mut Asker<World>, cost: &mut Cost| {
        let start = Instant::now();
        open.run(a);
        cost.time += start.elapsed();
        if watched {
            cost.missed += open.count_missed(a);
        }
    };
    let mut take_in = |a: &mut Asker<World>, term: Term| {
        let term = a.terms.erase(term);
        let term = enter(a, &mut variables, term);
        a.resolve(term)
    };
    for event in &body.events {
        match *event {
            Event::Bind(x, y) => {
                cost.bindings += 1;
                let (x, y) = (take_in(a, x), take_in(a, y));
                let (x, y) = (a.resolve(x), a.resolve(y));
                if !a.settle(x, y) && !a.is_stuck() {
                    cost.clashes += 1;
                }
            }
            Event::Ask { is_trial: true, .. } => {}
            Event::Ask { goal, said: now, .. } => {
                run(&mut open, a, &mut cost);
                let goal = take_in(a, goal);
                let known = asked_before.get(&goal).copied();
                let i = known.or_else(|| same_open(&open, a, &ids, goal)).unwrap_or_else(|| {
                    let start = Instant::now();
                    ids.push(open.add(a, goal, env));
                    cost.time += start.elapsed();
                    said.push(None);
                    ids.len() - 1
                });
                asked_before.insert(goal, i);
                said[i] = Some(now);
                run(&mut open, a, &mut cost);
            }
        }
    }
    run(&mut open, a, &mut cost);
    cost.questions = ids.len() as u64;
    cost.tries = open.tries;
    cost.waiting = open.count_open() as u64;
    cost.steps = a.counts.steps;
    cost.fit = a.counts.fit;
    cost.remembered = a.counts.remembered;
    if world.note_reads {
        let start = Instant::now();
        cost.reads = a.take_reads().len() as u64;
        cost.time += start.elapsed();
    }
    if !a.counts.gaps.is_empty() {
        eprintln!("{} {:?}", world.path(body.item), a.counts.gaps);
    }
    let ends = ids.iter().zip(said).map(|(&id, said)| {
        let question = open.get(id);
        End {
            verdict: question.verdict,
            choice: question.choice,
            goal: plain(a, question.goal),
            said,
        }
    });
    (ends.collect(), cost)
}
/// The last question that waits and has become this one.
fn same_open(open: &Open, a: &mut Asker<World>, ids: &[QuestionId], goal: Term) -> Option<usize> {
    if !goal.is_local() {
        return None;
    }
    ids.iter().rposition(|&id| {
        let question = open.get(id);
        let may_be = question.verdict == Verdict::Maybe && a.terms.kind(question.goal) == a.terms.kind(goal);
        may_be && a.resolve(question.goal) == goal
    })
}

fn row(name: &str, cost: &Cost) {
    let Cost { questions, bindings, tries, steps, fit, remembered, waiting, clashes, .. } = cost;
    println!(
        "{name:22} {questions:>10} {bindings:>10} {tries:>10} {steps:>10} {fit:>10} {remembered:>10} \
        {waiting:>10} {clashes:>10}"
    );
}

/// All bodies once under each set of rules, on one thread and without tests: to measure the solver. What it takes to
/// read the files is measured with `--just read`.
pub fn once(options: &Options) {
    let (world, asked) = load_with_bodies(options);
    if options.just.is_some() {
        return;
    }
    for rules in crate::BOTH_RULES {
        let (mut sum, mut too_deep) = (Cost::default(), 0);
        let mut a = one_asker(&world, rules);
        for asked in &asked {
            for body in &asked.bodies {
                let (ends, cost) = play_with(&mut a, &world, asked, body, false);
                too_deep += u64::from(ends.iter().any(|end| end.verdict == Verdict::TooDeep));
                sum += cost;
            }
        }
        row(name_of(rules), &sum);
        println!("{too_deep} bodies too deep, {:.1} ms in the solver", sum.time.as_secs_f64() * 1e3);
        let (mut answers, mut reads) = (0, 0);
        world.known(rules, Mode::Check).each(|_, answer| {
            answers += 1;
            reads += answer.noted_reads().len();
        });
        println!("{answers} answers with {reads} reads, bodies with {} reads", sum.reads);
    }
}

/// Whether all holds that must: no question moves without being woken, a finished one asked anew says the same, and
/// none is left open that rustc could answer.
pub fn all(options: &Options) -> bool {
    /// Bodies with more events are not watched: that takes the square of their number.
    const WATCHED: usize = 400;
    const THREADS: usize = 6;
    let (mut world, asked) = load_with_bodies(options);
    let (mut open_as_in_rustc, mut only_here, mut other_when_asked_anew, mut asked_anew, mut missed) = (0, 0, 0, 0, 0);
    let mut time = Duration::ZERO;
    for rules in crate::BOTH_RULES {
        world.forget();
        let world = &world;
        println!("rules of the {} solver", name_of(rules));
        println!(
            "{:22} {:>10} {:>10} {:>10} {:>10} {:>10} {:>10} {:>10} {:>10}",
            "bodies of", "questions", "bindings", "tries", "steps", "impls fit", "remembered", "waiting", "clash"
        );
        let mut sum = Cost::default();
        let results = on_threads(THREADS, &asked, |asked| {
            // Once to fill the table of known answers, so that the counts are the same each time.
            for body in &asked.bodies {
                play(world, asked, body, rules, false);
            }
            let mut cost = Cost::default();
            let mut found = Found::default();
            for body in &asked.bodies {
                let (ends, one) = play(world, asked, body, rules, false);
                cost += one;
                found.look_at(world, asked, body, rules, &ends);
                if body.events.len() < WATCHED {
                    found.missed += play(world, asked, body, rules, true).1.missed;
                }
            }
            (cost, found)
        });
        for (asked, (cost, found)) in asked.iter().zip(results) {
            row(&asked.name, &cost);
            sum += cost;
            open_as_in_rustc += found.open_as_in_rustc;
            only_here += found.only_here;
            other_when_asked_anew += found.other_when_asked_anew;
            asked_anew += found.asked_anew;
            missed += found.missed;
            found.examples.iter().for_each(|example| println!("  {example}"));
        }
        row("all", &sum);
        time += sum.time;
    }
    println!("moved without being woken: {missed}");
    println!(
        "asked anew when finished: {other_when_asked_anew} of {asked_anew} by another impl or bound than the \
        body found"
    );
    println!(
        "open: {open_as_in_rustc} questions are not yes at the end, nor were they when rustc last asked; \
        {only_here} only here"
    );
    eprintln!("in the solver, all threads together: {time:.1?}");
    missed + other_when_asked_anew + only_here == 0
}

/// What is wrong with the ends of bodies.
#[derive(Default)]
struct Found {
    open_as_in_rustc: u64,
    only_here: u64,
    asked_anew: u64,
    other_when_asked_anew: u64,
    missed: u64,
    examples: Vec<String>,
}

impl Found {
    const EXAMPLES: usize = 5;

    fn example(&mut self, what: impl FnOnce() -> String) {
        if self.examples.len() < Self::EXAMPLES {
            self.examples.push(what());
        }
    }
    fn look_at(&mut self, world: &World, asked: &Asked, body: &Body, rules: Rules, ends: &[End]) {
        let mut a = Asker::new(world, rules, Mode::Check);
        a.sees = world.seen_from(&asked.name);
        a.own = own(&body.own);
        let env = world.env_of(body.item);
        let within = world.path(body.item);
        for end in ends {
            if end.verdict != Verdict::Yes {
                match end.said {
                    Some(Answered::Yes) => {
                        self.only_here += 1;
                        self.example(|| format!("{:?} only here, in {within}: {}", end.verdict, show(world, end.goal)));
                    }
                    Some(_) => self.open_as_in_rustc += 1,
                    None => {}
                }
                continue;
            }
            // May the borrow checker ask the finished question anew, or must the proof that the body found be kept?
            let is_finished =
                matches!(a.terms.kind(end.goal), Kind::Trait(_)) && !a.terms.global.has(end.goal, Flags::VAR);
            let Some(question) = solve::Question::new(&a.terms, end.goal).filter(|_| is_finished) else {
                continue;
            };
            self.asked_anew += 1;
            let found = a.ask(question, env);
            let same = match (found.by, end.choice) {
                // Their places are in other sets of bounds.
                (Some(Source::Env(_)), Choice::Is(Source::Env(_))) => true,
                (by, choice) => Choice::from(by) == choice,
            };
            if found.verdict != Verdict::Yes || !same {
                self.other_when_asked_anew += 1;
                let (goal, kept) = (show(world, end.goal), end.choice);
                self.example(|| {
                    format!("asked anew, in {within}: {goal} {:?} {:?}, kept {kept:?}", found.verdict, found.by)
                });
            }
        }
    }
}
