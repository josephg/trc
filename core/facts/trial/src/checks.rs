//! Everything that must be right.
use crate::{
    language::front::{Disk, NameWay},
    oracle, print,
    project::*,
    random,
    steps::{self, Input, Step, Stop},
    world::Slip,
};
use derust_facts::{Mistake, Trial};
use std::{
    ops::Range,
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Mutex,
    },
    time::Instant,
};

type Checked<T> = Result<T, String>;

/// How many edits a made project gets.
const STEPS: usize = 40;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Planted {
    InFacts(Mistake),
    InWorld(Slip),
}
use Planted::*;
const PLANTED: [(Planted, &str); 12] = [
    (InWorld(Slip::NotFound), "names that were not found are not recorded"),
    (InFacts(Mistake::ReadersNotTold), "readers of a changed result are not told"),
    (InFacts(Mistake::RingIsKept), "what a ring said in a cancelled build is kept"),
    (InWorld(Slip::MacrosInForce), "macro definitions in force are not recorded"),
    (InFacts(Mistake::NumbersAtOnce), "numbers are used again at once"),
    (InWorld(Slip::Boxes), "boxes of implementations are not recorded"),
    (InFacts(Mistake::KeepsItselfAlive), "an instance may keep itself alive"),
    (InWorld(Slip::Lines), "a line is not recorded"),
    (InWorld(Slip::Support), "in tables, an entry stays while something still supports it"),
    (InFacts(Mistake::NewReadsUnknown), "what a fact newly reads is not known to later edits"),
    (InWorld(Slip::Rings), "that a header is in a ring is not recorded"),
    (InWorld(Slip::Levels), "a header is looked at before those that it asks about"),
];
fn with(mut options: Options, planted: Option<Planted>) -> Options {
    match planted {
        Some(InFacts(mistake)) => options.facts.trial.mistake = Some(mistake),
        Some(InWorld(slip)) => options.slip = Some(slip),
        None => {}
    }
    options
}

fn options(threads: usize, names: NameWay, begins_early: bool) -> Options {
    let trial = Trial { mistake: None, shakes: false };
    let facts = derust_facts::Options { threads, alone_below: 1, trial, ..Default::default() };
    Options { facts, names, begins_early, slip: None }
}
/// How many ways there are to go through one project.
const WAYS: usize = 24;
/// Names in three ways, counts made early or late, and one or many threads.
fn way(number: usize) -> Options {
    let names = [NameWay::Patch, NameWay::Lazy, NameWay::Whole][number % 3];
    let threads = [1, 3, 1, 8][number / 6 % 4];
    let mut way = options(threads, names, number / 3 % 2 == 1);
    way.facts.trial.shakes = threads > 1;
    way
}

/// How much was compared.
#[derive(Clone, Copy, Default)]
struct Tally {
    builds: usize,
    /// Of those that are not complete, how many a panic has ended.
    panics: usize,
}
impl std::ops::AddAssign for Tally {
    fn add_assign(&mut self, other: Tally) {
        self.builds += other.builds;
        self.panics += other.panics;
    }
}
impl std::fmt::Display for Tally {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} ended by a panic, {} builds compared", self.panics, self.builds)
    }
}

/// Goes through all steps and compares every finished build with the right answer. `seen` gets each answer.
fn compare(input: &Input, options: Options, seen: &mut dyn FnMut(usize, &[String])) -> Checked<Tally> {
    let mut disk = input.start.clone();
    let mut project = Project::new(options);
    let mut compared = Tally::default();
    for (at, step) in input.steps.iter().enumerate() {
        let changed = steps::apply(&mut disk, step);
        let report = project.update(&disk, &changed, step.stop);
        compared.panics += usize::from(report.has_panicked);
        if report.facts.is_complete {
            project.check();
        } else if project.broken().is_empty() {
            continue;
        }
        let ours = print::answer(&project);
        seen(at, &ours);
        is_right(&ours, &oracle::answer(&disk), || format!("step {at} ({}), {options:?}", step.label))?;
        compared.builds += 1;
    }
    Ok(compared)
}
/// The same; a panic is a failure too.
fn compare_safely(input: &Input, options: Options, seen: &mut dyn FnMut(usize, &[String])) -> Checked<Tally> {
    let result = catch_unwind(AssertUnwindSafe(|| compare(input, options, seen)));
    result.unwrap_or_else(|_| Err(format!("a panic, {options:?}")))
}
fn is_right(ours: &[String], right: &[String], what: impl Fn() -> String) -> Checked<()> {
    if ours == right {
        return Ok(());
    }
    let only = |a: &[String], b: &[String]| -> String {
        let lines = a.iter().filter(|line| b.binary_search(line).is_err()).take(8);
        lines
            .map(|line| format!("    {}\n", line.chars().take(400).collect::<String>()))
            .collect()
    };
    let (more, less) = (only(ours, right), only(right, ours));
    Err(format!("{}\n  only in our answer:\n{more}  only in the right answer:\n{less}", what()))
}

/// Every hand-written case in every way, as it stands and with each of its builds cancelled after 0, 1, 2 .. facts, and
/// with a panic there.
pub fn cases(planted: Option<usize>) -> Checked<String> {
    let start = Instant::now();
    let planted = planted.map(|at| PLANTED[at].0);
    let cases = steps::cases(include_str!("../cases.txt"));
    let mut compared = Tally::default();
    for case in &cases {
        for number in 0..WAYS {
            compared += as_expected(case, with(way(number), planted))?;
        }
        // Being cancelled has nothing to do with threads.
        for number in 0..6 {
            compared += cancelled_everywhere(case, with(way(number), planted))?;
        }
    }
    Ok(format!("{} cases, {compared} ({:.0?})", cases.len(), start.elapsed()))
}
fn as_expected(case: &steps::Case, options: Options) -> Checked<Tally> {
    let mut wrong = None;
    let compared = compare_safely(&case.input, options, &mut |at, lines| {
        for (is_there, text) in &case.expect[at] {
            if lines.iter().any(|line| line.contains(text)) != *is_there {
                let no = if *is_there { "" } else { "no " };
                wrong = Some(format!("{}, build {at}: expected {no}{text:?}", case.name));
            }
        }
    })?;
    wrong.map_or(Ok(compared), Err)
}
fn cancelled_everywhere(case: &steps::Case, options: Options) -> Checked<Tally> {
    let mut compared = Tally::default();
    for step in 1..case.input.steps.len() {
        for after in 0..12 {
            for (stop, finishes_first) in [
                (Stop::Cancel(after), false),
                (Stop::Cancel(after), true),
                (Stop::Panic(after), false),
                (Stop::Panic(after), true),
            ] {
                let mut input = case.input.clone();
                input.steps[step].stop = Some(stop);
                if finishes_first {
                    input.steps.insert(step + 1, Step::default());
                }
                compared += compare_safely(&input, options, &mut |_, _| {})?;
            }
        }
    }
    Ok(compared)
}

pub fn random(seeds: Range<usize>, seconds: u64, jobs: usize) -> Checked<String> {
    let start = Instant::now();
    let (compared, projects) = (Mutex::new(Tally::default()), AtomicUsize::new(0));
    let failure = Mutex::new(None);
    let seeds: Vec<usize> = seeds.collect();
    each(jobs, &seeds, |&seed| {
        if start.elapsed().as_secs() >= seconds || failure.lock().unwrap().is_some() {
            return;
        }
        match compare_safely(&random::project(seed as u64, STEPS), way(seed), &mut |_, _| {}) {
            Ok(n) => {
                *compared.lock().unwrap() += n;
                projects.fetch_add(1, Relaxed);
            }
            Err(what) => *failure.lock().unwrap() = Some(format!("seed {seed}: {what}")),
        }
    });
    match failure.into_inner().unwrap() {
        Some(what) => Err(what),
        None => Ok(format!("{} made projects, {}", projects.into_inner(), compared.into_inner().unwrap())),
    }
}

/// Is every planted mistake found, and how soon?
pub fn mistakes(most_projects: usize) -> Checked<String> {
    std::panic::set_hook(Box::new(|_| {}));
    let is_found_by = |at: usize, seed: usize| {
        let options = with(way(seed), Some(PLANTED[at].0));
        compare_safely(&random::project(seed as u64, STEPS), options, &mut |_, _| {}).is_err()
    };
    let mut missed = 0;
    for (at, (_, what)) in PLANTED.iter().enumerate() {
        let by = if cases(Some(at)).is_err() {
            "found by the cases".into()
        } else if let Some(seed) = (0..most_projects).find(|seed| is_found_by(at, *seed)) {
            format!("found in project {seed}")
        } else {
            missed += 1;
            "NOT FOUND".into()
        };
        println!("  {what}: {by}");
    }
    let line = format!("{} of {} planted mistakes were found", PLANTED.len() - missed, PLANTED.len());
    if missed == 0 {
        Ok(line)
    } else {
        Err(line)
    }
}

fn side_by_side() -> [Options; 6] {
    use NameWay::*;
    [
        options(1, Patch, false),
        options(8, Patch, true),
        options(1, Lazy, false),
        options(8, Lazy, false),
        options(1, Whole, true),
        options(8, Patch, false),
    ]
}
/// Real commits in several ways at once. Every other way is cancelled somewhere in every third step first.
pub fn commits(folder: &Path, from: usize, count: usize) -> Checked<String> {
    let start = Instant::now();
    let mut input = steps::read(folder);
    if input.steps.is_empty() {
        return Err(format!("{} has no steps", folder.display()));
    }
    for step in input.steps.drain(..from) {
        steps::apply(&mut input.start, &step);
    }
    input.steps.truncate(count);
    let mut disk = input.start.clone();
    let mut projects = side_by_side().map(Project::new);
    let first = Step { label: "start".into(), ..Step::default() };
    let mut compared = 0;
    for (at, step) in std::iter::once(&first).chain(&input.steps).enumerate() {
        let changed = if at == 0 {
            disk.files.keys().cloned().collect()
        } else {
            steps::apply(&mut disk, step)
        };
        let right = oracle::answer(&disk);
        for (number, project) in projects.iter_mut().enumerate() {
            let is_cut = number % 2 == 1 && at % 3 == 1;
            if is_cut {
                project.update(
                    &disk,
                    &changed,
                    Some(if at % 2 == 0 {
                        Stop::Panic(at * 7 % 40)
                    } else {
                        Stop::Cancel(at * 7 % 40)
                    }),
                );
            }
            project.update(&disk, if is_cut { &[] } else { &changed }, None);
            if at % 10 == 0 && project.broken().is_empty() {
                project.check();
            }
            is_right(&print::answer(project), &right, || format!("{}, {:?}", step.label, project.options))?;
            compared += 1;
        }
    }
    let commits = input.steps.len();
    Ok(format!("{}: {commits} commits, {compared} builds compared ({:.0?})", folder.display(), start.elapsed()))
}

/// The project of a failure as it was after a step, and how the answers differ.
pub fn show(seed: usize, step: usize) -> Checked<String> {
    let input = random::project(seed as u64, step + 1);
    let mut disk = Disk::default();
    let mut project = Project::new(way(seed));
    for step in &input.steps {
        let changed = steps::apply(&mut disk, step);
        println!("{:?}, stopped by {:?}", step.changes, step.stop);
        project.update(&disk, &changed, step.stop);
    }
    for (path, text) in &disk.files {
        println!("---- {path}\n{text}");
    }
    let (ours, right) = (print::answer(&project), oracle::answer(&disk));
    right.iter().for_each(|line| println!("{line}"));
    is_right(&ours, &right, || format!("seed {seed}, step {step}")).map(|()| "the answers are the same".into())
}
