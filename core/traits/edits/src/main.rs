//! Edits of projects, and what they do to the solver's answers.
mod judge;
mod lab;
mod project;
mod random;
mod real;
mod template;

use derust_facts::{Options, Trial};
use derust_traits::{reads::ReadKind, solve::STACK, trial};
use judge::*;
use project::*;
use random::*;
use std::{
    collections::BTreeMap,
    panic::{catch_unwind, AssertUnwindSafe},
    time::{Duration, Instant},
};
use template::Recipes;

const USAGE: &str = "derust-traits-edits COMMAND ..
  random FROM TO [STEPS]     so many random worlds, with so many edits each
  real FOLDER CRATE,.. [EDITS] [EVERY] [THREADS]
                             edits of real crates; every so many builds are compared with a fresh start
  dead FOLDER CRATE,.. [EDITS]
                             which answers an edit makes invalid, by three ways and in truth
  mistakes [WORLDS]          every mistake that can be planted is found";

/// What is tried with a random world.
#[derive(Clone, Copy, Debug)]
struct Plan {
    seed: u64,
    steps: usize,
    mistake: Option<trial::Mistake>,
    in_facts: Option<derust_facts::Mistake>,
}

fn try_world(plan: Plan) -> Result<Compared, String> {
    let mut r = Random(plan.seed ^ 0xABCD_EF01);
    let (template, bodies) = project(plan.seed, 12, plan.seed % 2 == 0);
    let options = Options {
        threads: if plan.seed % 3 == 0 { 8 } else { 1 },
        alone_below: 2,
        trial: Trial { mistake: plan.in_facts, shakes: plan.seed % 3 == 0 },
        ..Options::default()
    };
    let mut project = Project::new(&template, &bodies, Recipes::new(), options, false);
    project.world.lab.tables.trial = trial::Trial(plan.mistake);
    // Then answers must also have read the same.
    project.world.lab.is_in_order |= plan.mistake.is_some();
    project.build(Limit::None);
    project.begin_edits();
    let mut compared = compare_with_fresh(&project).map_err(|e| format!("before any edit: {e}"))?;
    let places = places(&template);
    let mut history = vec![];
    for step in 0..plan.steps {
        let changes: Vec<_> = (0..1 + r.below(2) * r.below(3))
            .map(|_| change(&template, &places, &project.world.lab.recipes, &mut r))
            .collect();
        let limit = match r.below(6) {
            0 => Limit::Facts(r.below(8)),
            1 => Limit::Answers(r.below(4)),
            _ => Limit::None,
        };
        history.push((changes.clone(), limit));
        let did = project.step(&changes, limit);
        if did.is_complete {
            compared += compare_with_fresh(&project).map_err(|e| format!("step {step}, {history:?}: {e}"))?;
        }
    }
    project.build(Limit::None);
    compared += compare_with_fresh(&project).map_err(|e| format!("at the end, {history:?}: {e}"))?;
    Ok(compared)
}
/// A panic is a fault as well.
fn try_safely(plan: Plan) -> Result<Compared, String> {
    catch_unwind(AssertUnwindSafe(|| try_world(plan))).unwrap_or_else(|e| {
        let text = e
            .downcast_ref::<String>()
            .cloned()
            .or(e.downcast_ref::<&str>().map(|s| s.to_string()));
        Err(format!("panic: {}", text.unwrap_or_default()))
    })
}

/// Which answers an edit makes invalid, by kind of edit: one change of the crate as it is, and back again.
fn dead(folder: &std::path::Path, crates: &[String], edits: u64) -> bool {
    let (template, asked) = real::project(folder, crates);
    let mut project = Project::new(&template, &asked, Recipes::new(), Options::default(), false);
    project.build(Limit::None);
    project.begin_edits();
    project.world.lab.is_studied = true;
    println!("{:?}", project.world.lab.tables.sizes());
    let places = real::places_in_use(&project);
    let mut r = Random(1234);
    let mut kinds: BTreeMap<String, Vec<Did>> = BTreeMap::new();
    for _ in 0..edits {
        let (place, recipe) = change(&template, &places, &Recipes::new(), &mut r);
        let row = format!("{place:?}");
        let row = row.split('(').next().unwrap_or("").to_string();
        let what = match recipe {
            template::Recipe { is_gone: true, .. } => ["removed", "new"],
            template::Recipe { is_flipped: true, .. } => ["other flags", "other flags"],
            template::Recipe { like: Some(_), .. } => ["other types in it", "other types in it"],
            _ => ["a bound or field less", "a bound or field more"],
        };
        for (what, recipe) in what.into_iter().zip([recipe, template::Recipe::default()]) {
            let did = project.step(&[(place, recipe)], Limit::None);
            kinds.entry(format!("{row}, {what}")).or_default().push(did);
        }
    }
    println!(
        "{:38} {:>5} | {:>18} | {:>18} | {:>18} | {:>8}",
        "average / most", "edits", "by lists", "emptied", "changed", "no goal"
    );
    let mut all = Did::default();
    for (kind, dids) in &kinds {
        let show = |of: fn(&Did) -> usize| {
            let sum: usize = dids.iter().map(of).sum();
            format!("{:.1} / {}", sum as f64 / dids.len() as f64, dids.iter().map(of).max().unwrap_or(0))
        };
        let missed: usize = dids.iter().map(|did| did.not_by_goals).sum();
        let (lists, emptied, changed) = (show(|d| d.by_lists), show(|d| d.emptied), show(|d| d.changed));
        println!("{kind:38} {:>5} | {lists:>18} | {emptied:>18} | {changed:>18} | {missed:>8}", dids.len());
        dids.iter().for_each(|did| all += *did);
    }
    println!("no goal: changed answers that no goal would have told by itself, all together");
    println!("{all:?}");
    true
}
fn take_back(project: &mut Project) {
    let recipes = project.world.lab.recipes.keys();
    let back: Vec<_> = recipes.map(|&place| (place, template::Recipe::default())).collect();
    project.step(&back, Limit::None);
}
/// What this process has in memory, in megabytes, if the system says so.
fn memory() -> usize {
    let pages = std::fs::read_to_string("/proc/self/statm").ok();
    pages
        .and_then(|text| text.split(' ').nth(1)?.parse::<usize>().ok())
        .map_or(0, |pages| pages * 4096 >> 20)
}
/// Edits of a real crate, there and back. Every `every`-th build is compared with a fresh one.
fn real(folder: &std::path::Path, crates: &[String], steps: u64, every: u64, threads: usize) -> bool {
    let (template, bodies) = real::project(folder, crates);
    let options = Options { threads, ..Options::default() };
    let start = Instant::now();
    let mut project = Project::new(&template, &bodies, Recipes::new(), options, false);
    project.build(Limit::None);
    println!("{} rows, {} bodies, built in {:.1?}", template.rows.len(), bodies.bodies.len(), start.elapsed());
    println!("{:?} before the first edit", project.world.lab.tables.sizes());
    let parts = project.begin_edits();
    let begun: Duration = parts.iter().sum();
    let at_start = project.world.lab.tables.sizes();
    println!("{at_start:?} at the first edit, which cost {begun:.1?}");
    println!("  of it for tables and rows, for facts and what they hold, and for giving up: {parts:.1?}");
    let mut r = Random(77);
    let places = real::places_in_use(&project);
    println!("{} rows in use", places.len());
    let mut compared = Compared::default();
    let (mut times, mut all) = (vec![], Did::default());
    let (mut for_marks, mut in_tables) = (vec![], vec![]);
    let mut history = vec![];
    let mut homes = vec![];
    for step in 0..steps {
        if step % 500 == 499 {
            // Back to where it began: there must be as much as then.
            take_back(&mut project);
            homes.push((project.world.lab.tables.sizes(), memory()));
        }
        let changes = vec![change(&template, &places, &project.world.lab.recipes, &mut r)];
        let limit = match r.below(8) {
            0 => Limit::Facts(r.below(20)),
            1 => Limit::Answers(r.below(10)),
            _ => Limit::None,
        };
        history.push((changes.clone(), limit));
        let start = Instant::now();
        let did = project.step(&changes, limit);
        times.push(start.elapsed());
        for_marks.extend(did.for_marks);
        in_tables.push(did.in_tables);
        all += did;
        if did.is_complete && step % every == 0 {
            match compare(&project, &fresh(&project)) {
                Ok(more) => compared += more,
                Err(e) => {
                    let last = &history[history.len().saturating_sub(6)..];
                    println!("WRONG after step {step}, {last:?}: {}", e.chars().take(3000).collect::<String>());
                    return false;
                }
            }
        }
    }
    take_back(&mut project);
    for (sizes, memory) in homes {
        println!("  every 500 edits, all taken back: {sizes:?}, {memory} MB");
    }
    let end = project.world.lab.tables.sizes();
    println!("{end:?} after all edits were taken back");
    let new = fresh(&project);
    show_only_one(&project, &new);
    let last = compare(&project, &new);
    times.sort();
    let at = |share: usize| times[(times.len() - 1) * share / 100];
    println!("an edit: median {:.1?}, 90 % {:.1?}, 99 % {:.1?}, most {:.1?}", at(50), at(90), at(99), at(100));
    in_tables.sort();
    let at = |share: usize| in_tables[(in_tables.len() - 1) * share / 100];
    println!(
        "  of it in the solver's tables: median {:.1?}, 90 % {:.1?}, 99 % {:.1?}, most {:.1?}",
        at(50),
        at(90),
        at(99),
        at(100)
    );
    for_marks.sort();
    if let (Some(median), Some(most)) = (for_marks.get(for_marks.len() / 2), for_marks.last()) {
        println!("  of it to take marks back, in {} edits: median {median:.1?}, most {most:.1?}", for_marks.len());
    }
    println!("in all {steps} edits: {all:?}");
    println!("{compared:?}");
    match last {
        Ok(_) => true,
        Err(e) => {
            println!("WRONG at the end: {}", e.chars().take(3000).collect::<String>());
            false
        }
    }
}

/// The world by hand and its changes.
fn try_by_hand(mistake: Option<trial::Mistake>) -> Result<Compared, String> {
    let edits = || {
        let (template, asked, changes) = by_hand();
        let mut project = Project::new(&template, &asked, Recipes::new(), Options::default(), false);
        project.world.lab.tables.trial = trial::Trial(mistake);
        project.build(Limit::None);
        project.begin_edits();
        let mut compared = Compared::default();
        project.world.lab.is_in_order = true;
        for (step, change) in changes.into_iter().enumerate() {
            project.step(&[change], Limit::None);
            compared += compare(&project, &fresh(&project)).map_err(|e| format!("by hand, step {step}: {e}"))?;
        }
        Ok(compared)
    };
    catch_unwind(AssertUnwindSafe(edits)).unwrap_or_else(|_| Err("panic".to_string()))
}
/// A real crate with a mistake planted, each build compared.
fn try_real(folder: &std::path::Path, name: &str, mistake: trial::Mistake) -> Result<(), String> {
    let edits = || {
        let (template, asked) = real::project(folder, &[name.to_string()]);
        let mut project = Project::new(&template, &asked, Recipes::new(), Options::default(), false);
        project.world.lab.tables.trial = trial::Trial(Some(mistake));
        project.world.lab.is_in_order = true;
        project.build(Limit::None);
        project.begin_edits();
        let places = real::places_in_use(&project);
        let mut r = Random(99);
        for step in 0..400 {
            let change = change(&template, &places, &project.world.lab.recipes, &mut r);
            project.step(&[change], Limit::None);
            if step % 40 == 39 {
                compare(&project, &fresh(&project)).map_err(|e| format!("after edit {step}: {e}"))?;
            }
        }
        Ok(())
    };
    catch_unwind(AssertUnwindSafe(edits)).unwrap_or_else(|_| Err("panic".to_string()))
}
/// Every mistake is planted and has to be found.
fn mistakes(worlds: u64, real: Option<(&std::path::Path, &str)>) -> bool {
    use trial::Mistake::*;
    use ReadKind::*;
    // `Own`, `Late` and `Group` are no things to read, but say how the others are handled.
    let mut all: Vec<trial::Mistake> = ReadKind::ALL.iter().map(|&kind| NotNoted(kind)).collect();
    all.extend([NotHeld(Mark), NotHeld(ReadKind::Answer), NotHeld(Lifetimes)]);
    all.extend([GoalsUnread, CycleForgets, MemoryForgets, IntegersForgotten, BeginningForgotten]);
    all.extend([NewAnswersUnknown, AutoTraitsAreCompared, MarksStay, MarksUnread, ReadersNotEmptied, MissingUntold]);
    all.extend([LateUntouched, LateUnsaid, LateStays, ReferenceStays, CutStays, YesStays, AnswerNoteStays]);
    if std::env::var_os("NAMES").is_some() {
        all.iter().for_each(|mistake| println!("{mistake:?}"));
        return true;
    }
    // For who looks into some of them.
    if let Ok(only) = std::env::var("ONLY") {
        all.retain(|mistake| only.split(',').any(|name| format!("{mistake:?}") == name));
    }
    // With several threads those who wait for a fact of one that panicked would wait for ever. So a process that plants
    // one mistake ends there.
    let only_one = <[trial::Mistake; 1]>::try_from(all.clone()).ok().map(|[mistake]| mistake);
    std::panic::set_hook(Box::new(move |info| {
        if let Some(mistake) = only_one {
            println!("found {mistake:?} by a panic: {}", info.to_string().replace('\n', " "));
            std::process::exit(0);
        }
    }));
    let mut missed = vec![];
    for mistake in all {
        let plan = |seed| Plan { seed, steps: 12, mistake: Some(mistake), in_facts: None };
        match (0..worlds).find_map(|seed| Some((seed, try_safely(plan(seed)).err()?))) {
            Some((seed, how)) => {
                let how = how.rsplit("]: ").next().unwrap_or(&how).chars().take(150).collect::<String>();
                println!("found {mistake:?} in world {seed}: {how}");
            }
            None if try_by_hand(Some(mistake)).is_err() => println!("found {mistake:?} in the world by hand"),
            None => {
                let mut crates = real
                    .into_iter()
                    .flat_map(|(folder, all)| all.split(',').map(move |one| (folder, one)));
                let found = crates.find_map(|(folder, one)| Some((one, try_real(folder, one, mistake).err()?)));
                if let Some((one, how)) = found {
                    println!("found {mistake:?} in {one}: {}", how.chars().take(200).collect::<String>());
                    continue;
                }
                println!("NOT FOUND in {worlds} worlds: {mistake:?}");
                missed.push(mistake);
            }
        }
    }
    println!("{} mistakes not found: {missed:?}", missed.len());
    missed.is_empty()
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, otherwise: u64| arguments.get(i).map_or(otherwise, |n| n.parse().expect("a number"));
    if arguments.first().is_some_and(|command| command != "mistakes") {
        std::panic::set_hook(Box::new(|info| {
            println!("WRONG: {info}");
            std::process::exit(101);
        }));
    }
    let run = || match arguments.first().map(|s| s.as_str()) {
        Some("random") => {
            let (mut all, mut wrong) = (try_by_hand(None).expect("the world by hand"), 0);
            for seed in number(1, 0)..number(2, 100) {
                match try_safely(Plan { seed, steps: number(3, 20) as usize, mistake: None, in_facts: None }) {
                    Ok(compared) => all += compared,
                    Err(e) => {
                        wrong += 1;
                        println!("WRONG {seed}: {}", e.chars().take(1500).collect::<String>());
                        if wrong > 5 {
                            break;
                        }
                    }
                }
            }
            println!("{all:?}, {wrong} worlds wrong");
            wrong == 0
        }
        Some("real") => {
            let folder = std::path::Path::new(&arguments[1]);
            let crates: Vec<String> = arguments[2].split(',').map(String::from).collect();
            real(folder, &crates, number(3, 100), number(4, 1), number(5, 1) as usize)
        }
        Some("dead") => {
            let folder = std::path::Path::new(&arguments[1]);
            let crates: Vec<String> = arguments[2].split(',').map(String::from).collect();
            dead(folder, &crates, number(3, 1000))
        }
        Some("mistakes") => {
            let real = arguments
                .get(3)
                .map(|crates| (std::path::Path::new(&arguments[2]), crates.as_str()));
            mistakes(number(1, 1_000), real)
        }
        _ => {
            eprintln!("{USAGE}");
            false
        }
    };
    let is_right = std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, run)
            .expect("a thread");
        thread.join().unwrap_or(false)
    });
    std::process::exit(i32::from(!is_right));
}
