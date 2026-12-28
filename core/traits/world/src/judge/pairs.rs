//! May two impls overlap? Every pair of impls that rustc was asked about, as the asking crate sees it: those of its
//! own, which rustc must find apart for the crate to compile, and a share of all others, many of which are not.
use super::*;
use derust_traits::overlap::{overlap, Observer, Overlap};
use derust_traits_world::asked::{Pair, Pairs};

const REFUSES: &str = "WRONG: lab refuses, rustc accepts";
const ACCEPTS: &str = "WRONG: lab accepts, rustc refuses";
const NOT_THERE: &str = "not in the data";

fn read(options: &Options, world: &mut World) -> Vec<Pairs> {
    let entries = std::fs::read_dir(&options.folder).expect("the folder with the data");
    let mut files: Vec<_> = entries.map(|e| e.expect("a file").path()).collect();
    files.retain(|path| path.extension().is_some_and(|e| e == "pairs"));
    files.retain(|path| options.wants(path.file_stem().and_then(|n| n.to_str()).expect("a name")));
    files.sort();
    let mut all = vec![];
    for file in files {
        match Pairs::read(world, &file).expect("a file of pairs") {
            Some(pairs) => all.push(pairs),
            None => println!("      {}: the crate itself is not in the data", file.display()),
        }
    }
    all
}
fn ask(world: &World, pairs: &Pairs, pair: &Pair) -> Option<([ImplId; 2], Overlap)> {
    let [Some(a), Some(b)] = pair.impls.map(|item| world.impl_id(item)) else {
        return None;
    };
    let from = Observer {
        here: pairs.here,
        sees: world.seen_from(&pairs.name),
        negative_counts: pairs.negative_counts,
    };
    Some(([a, b], overlap(world, from, a, b, None)))
}

/// By whether the pair has an impl of the asking crate, and what came out.
type Results = BTreeMap<(bool, &'static str), u64>;

fn print(results: &Results) {
    for ((is_own, what), n) in results {
        let whose = if *is_own {
            "with an impl of the crate,"
        } else {
            "other pairs,              "
        };
        println!("      {n:>8} {whose} {what}");
    }
}
fn count_wrong(results: &Results) -> u64 {
    results
        .iter()
        .filter(|((_, what), _)| [REFUSES, ACCEPTS].contains(what))
        .map(|(_, n)| n)
        .sum()
}

/// How many are wrong, in one world for all.
pub fn together(options: &Options, world: &mut World, show_most: usize) -> u64 {
    const PORTION: usize = 64;
    let all = read(options, world);
    let world = &*world;
    let portions: Vec<(&Pairs, &[Pair])> = all
        .iter()
        .flat_map(|pairs| pairs.pairs.chunks(PORTION).map(move |c| (pairs, c)))
        .collect();
    let found = on_threads(6, &portions, |(pairs, portion)| {
        let (mut results, mut examples) = (Results::new(), vec![]);
        for pair in portion.iter() {
            let Some((ids, got)) = ask(world, pairs, pair) else {
                *results.entry((pair.is_own, NOT_THERE)).or_default() += 1;
                continue;
            };
            let what = match (pair.said, got) {
                (Answered::GaveUp, _) => "rustc gave up",
                (Answered::No, Overlap::Apart) => "same: apart",
                (Answered::No, _) => REFUSES,
                (Answered::Yes, Overlap::May) => "same: overlap",
                (Answered::TooDeep, Overlap::TooDeep) => "same: too deep",
                (Answered::Yes | Answered::TooDeep, Overlap::May | Overlap::TooDeep) => {
                    "same: overlap, one says too deep"
                }
                _ => ACCEPTS,
            };
            *results.entry((pair.is_own, what)).or_default() += 1;
            if [REFUSES, ACCEPTS].contains(&what) {
                let [a, b] = pair.impls.map(|item| world.path(item));
                let [x, y] = ids.map(|id| show(world, world.impl_(id).head.written));
                examples.push(format!("{what}, seen from {}: {a} {b}\n          {x}\n          {y}", pairs.name));
            }
        }
        (results, examples)
    });
    let mut results = Results::new();
    for (key, n) in found.iter().flat_map(|(results, _)| results) {
        *results.entry(*key).or_default() += n;
    }
    let wrong = count_wrong(&results);
    let verdict = if wrong == 0 { "ok" } else { "WRONG" };
    println!("{verdict:5} overlap, {} pairs from {} crates", results.values().sum::<u64>(), all.len());
    print(&results);
    found
        .iter()
        .flat_map(|(_, examples)| examples)
        .take(show_most)
        .for_each(|example| println!("   {example}"));
    wrong
}

/// Each program in a world of its own.
pub fn apart(options: &Options) {
    const SHOWN: usize = 40;
    let entries = std::fs::read_dir(&options.folder).expect("the folder with the data");
    let mut names: Vec<String> = entries
        .filter_map(|e| Some(e.expect("a file").file_name().to_str()?.strip_suffix(".pairs")?.to_string()))
        .filter(|name| options.wants(name))
        .collect();
    names.sort();
    let found = on_threads(6, &names, |name| {
        let mut world = World::read_one(&options.folder, name).expect("the files of a program");
        world.note_reads = options.reads;
        let file = options.folder.join(format!("{name}.pairs"));
        let Some(pairs) = Pairs::read(&mut world, &file).expect("a file of pairs") else {
            return None;
        };
        let look = |pair: &Pair| {
            let Some((_, got)) = ask(&world, &pairs, pair) else {
                return ((pair.is_own, NOT_THERE), String::new());
            };
            let what = match (pair.said, got) {
                (Answered::GaveUp, _) => "rustc gave up",
                (Answered::No, Overlap::Apart) => "same: apart",
                (Answered::No, _) => REFUSES,
                (_, Overlap::Apart) => ACCEPTS,
                _ => "same: overlap",
            };
            let [a, b] = pair.impls.map(|item| world.path(item));
            ((pair.is_own, what), format!("{what}, {name}: {a} {b}"))
        };
        Some(pairs.pairs.iter().map(look).collect::<Vec<_>>())
    });
    let mut results = Results::new();
    let mut examples = vec![];
    for (name, _) in names.iter().zip(&found).filter(|(_, found)| found.is_none()) {
        println!("      {name}: the crate itself is not in the data");
    }
    for (key, example) in found.into_iter().flatten().flatten() {
        *results.entry(key).or_default() += 1;
        if [REFUSES, ACCEPTS].contains(&key.1) {
            examples.push(example);
        }
    }
    println!("{} programs", names.len());
    print(&results);
    examples.iter().take(SHOWN).for_each(|example| println!("   {example}"));
}

/// Two impls by name, step by step, as a crate sees them.
pub fn one(options: &Options, name: &str, a: &str, b: &str) {
    let world = load(options);
    let find = |path: &str| {
        world
            .impl_ids()
            .find(|&id| world.name(Item::Impl(id)) == path)
            .expect("an impl with this name")
    };
    let (here, file) = world.crate_named(name).expect("a crate with this name");
    let from = Observer { here, sees: world.seen_from(file), negative_counts: false };
    println!("{:?}", overlap(&world, from, find(a), find(b), Some(|line| println!("{line}"))));
}
