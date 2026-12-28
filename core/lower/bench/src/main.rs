//! What `core/lower` costs for the real bodies of a crate, beside the reader that made their code.
//!
//!     derust-lower-bench DIR CRATE count READS LOWERS   for `perf stat`: all bodies read so many times, then lowered
//!     so
//!                                                       many times. The code of each is kept, as it would be in a
//!                                                       project
//!     derust-lower-bench DIR CRATE time ROUNDS          ns a body: reading, the first lowering, each further one
//!     derust-lower-bench DIR CRATE turn FILE            one line of JSON for a comparison with today's compiler: ns by
//!                                                       length of the body; FILE says which bodies the lab has right
//!     derust-lower-bench DIR CRATE shape                what came out, how much memory the code takes, who was refused
mod layouts;
#[path = "../../trial/timed.rs"]
mod timed;

use derust_lower::{Body, Lowerer, Overflow, Wanted};
use derust_run_world::body::code::{Code, Verdict};
use derust_run_world::body::items::BodyId;
use derust_run_world::body::Worker;
use derust_run_world::load::load;
use derust_run_world::world::World;
use layouts::Layouts;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let run = std::thread::Builder::new().stack_size(1 << 30).spawn(move || run(&args));
    run.expect("a thread").join().expect("no panic");
}

struct Read {
    body: BodyId,
    code: Code,
}
fn read_all(world: &World) -> Vec<Read> {
    let mut worker = Worker::new(world);
    let mut out = Vec::new();
    for body in world.bodies() {
        let read = catch_unwind(AssertUnwindSafe(|| match worker.check(body, None).verdict {
            Verdict::Code(code) => Some(code.clone()),
            _ => None,
        }));
        match read {
            Ok(code) => out.extend(code.map(|code| Read { body, code })),
            Err(_) => worker = Worker::new(world),
        }
    }
    out
}
fn wanted<'a>(world: &'a World, read: &'a Read) -> Wanted<'a> {
    let body = &world.bodies[read.body.index()];
    Wanted {
        code: &read.code,
        params: &body.generics.kinds,
        ret: body.ret.erased,
        unwinds: true,
        overflow: Overflow::Checked,
    }
}
/// How many were not refused.
fn lower_all(world: &World, all: &[Read], lowerer: &mut Lowerer<derust_lower::ir::Plain>, layouts: &mut Layouts) -> usize {
    let mut lower = |read| lowerer.lower(layouts, wanted(world, read)).is_ok();
    all.iter()
        .filter(|read| catch_unwind(AssertUnwindSafe(|| lower(read))).unwrap_or(false))
        .count()
}

fn run(args: &[String]) {
    let (world, _) = load(Path::new(&args[0]), &args[1]).unwrap_or_else(|why| panic!("{}: {why}", args[1]));
    let quiet = args[2] != "shape";
    std::panic::set_hook(Box::new(move |why| {
        if !quiet {
            println!("{why}")
        }
    }));
    let number = |n: usize| args[n].parse::<usize>().expect("a number");
    match &*args[2] {
        "count" => {
            let mut all = Vec::new();
            for _ in 0..number(3) {
                all = read_all(&world);
            }
            let (mut lowerer, mut layouts) = (Lowerer::default(), Layouts::new(&world));
            let mut done = 0;
            for _ in 0..number(4) {
                done = lower_all(&world, &all, &mut lowerer, &mut layouts);
            }
            println!("{} {done}", all.len());
        }
        "time" => {
            // The answers of the solver are there from the first reading.
            drop(read_all(&world));
            let mut rows: Vec<[f64; 3]> = Vec::new();
            for _ in 0..number(3) {
                let start = Instant::now();
                let all = read_all(&world);
                let read = start.elapsed();
                let (mut lowerer, mut layouts) = (Lowerer::default(), Layouts::new(&world));
                let start = Instant::now();
                lower_all(&world, &all, &mut lowerer, &mut layouts);
                let first = start.elapsed();
                let start = Instant::now();
                let done = lower_all(&world, &all, &mut lowerer, &mut layouts);
                let again = start.elapsed();
                rows.push([
                    read.as_nanos() as f64 / all.len() as f64,
                    first.as_nanos() as f64 / done as f64,
                    again.as_nanos() as f64 / done as f64,
                ]);
            }
            let median = |i: usize| {
                let mut all: Vec<f64> = rows.iter().map(|row| row[i]).collect();
                all.sort_by(f64::total_cmp);
                all[all.len() / 2]
            };
            println!("TIME {} read {:.0} first {:.0} again {:.0}", args[1], median(0), median(1), median(2));
        }
        "one" => {
            // The body of the fn whose path ends so, for a debugger that counts each step: `begin` and `end` are called
            // around a lowering for which all types are known.
            let all = read_all(&world);
            let is_it = |read: &&Read| world.name_of(read.body).ends_with(&*args[3]);
            let read = all.iter().find(is_it).expect("a body of this name");
            let (mut lowerer, mut layouts) = (Lowerer::default(), Layouts::new(&world));
            for _ in 0..3 {
                let _ = lowerer.lower(&mut layouts, wanted(&world, read));
            }
            begin();
            let _ = lowerer.lower(&mut layouts, wanted(&world, read));
            end();
            let insts: Vec<usize> = read.code.fns.iter().map(|f| f.insts.len()).collect();
            println!("ONE {} of {insts:?} instructions", args[3]);
        }
        "turn" => turn(&args[1], &world, Path::new(&args[3])),
        "asked" => {
            // How long the stand-in for the compiler's tables takes for its answers, each kind of question.
            let all = read_all(&world);
            let mut tally = Default::default();
            let mut target = timed::Timed { target: Layouts::new(&world), tally: &mut tally };
            let mut lowerer = Lowerer::default();
            for read in &all {
                let _ = lowerer.lower(&mut target, wanted(&world, read));
            }
            let each = tally.map(|(n, ns)| format!("{n} of {} ns", ns / n.max(1)));
            println!(
                "ASKED {} terms {}, types {}, fields and variants {}, fns {}, others {}",
                args[1], each[0], each[1], each[2], each[3], each[4]
            );
        }
        "each" => {
            // The dearest bodies: ns, the reader's instructions, ns for each of them.
            let all = read_all(&world);
            let (mut lowerer, mut layouts) = (Lowerer::default(), Layouts::new(&world));
            lower_all(&world, &all, &mut lowerer, &mut layouts);
            let mut rows: Vec<(u128, usize, &str)> = Vec::new();
            for read in &all {
                let once = || {
                    let start = Instant::now();
                    let whole = AssertUnwindSafe(|| lowerer.lower(&mut layouts, wanted(&world, read)).is_ok());
                    let _ = catch_unwind(whole);
                    start.elapsed().as_nanos()
                };
                let least = std::iter::repeat_with(once).take(7).min().expect("seven");
                let insts = read.code.fns.iter().map(|f| f.insts.len()).sum();
                rows.push((least, insts, world.name_of(read.body)));
            }
            let sum: u128 = rows.iter().map(|row| row.0).sum();
            println!("EACH {} ns a body {:.0}", args[1], sum as f64 / rows.len() as f64);
            for (from, to) in [(0, 4), (4, 10), (10, 30), (30, 100), (100, 300), (300, usize::MAX)] {
                let some: Vec<_> = rows.iter().filter(|row| (from..to).contains(&row.1)).collect();
                let (ns, insts) = some.iter().fold((0, 0), |all, row| (all.0 + row.0, all.1 + row.1));
                let (n, share) = (some.len().max(1) as f64, 100.0 * ns as f64 / sum as f64);
                println!(
                    "  from {from:4} instructions: {n:5} bodies, {:7.0} ns a body, {:5.1} an instruction, {share:4.1} \
                        % of all",
                    ns as f64 / n,
                    ns as f64 / insts.max(1) as f64
                );
            }
            rows.sort_unstable_by(|a, b| b.cmp(a));
            for (ns, insts, name) in rows.iter().take(number(3)) {
                println!("  {ns:8} {insts:6} {:6.1} {name}", *ns as f64 / *insts as f64);
            }
        }
        "shape" => shape(&args[1], &world),
        other => panic!("{other}: count, time or shape"),
    }
}

/// In one new process, for the bodies that are right, by their length in tokens: how long a lowering takes
/// - `first`: right behind the reading of the body, with nothing known;
/// - `laid`: the same, but the stand-in for the compiler's layouts has worked them out before;
/// - `known`: the same, with all types and fns known;
/// - `kept`: from the kept code of all bodies, one crate after the other, with all known.
fn turn(name: &str, world: &World, same: &Path) {
    const LONGEST: [usize; 4] = [23, 125, 467, usize::MAX];
    let same = std::fs::read_to_string(same).expect("which bodies are right");
    let same: Vec<Vec<usize>> = same
        .lines()
        .map(|l| l.split(' ').map(|n| n.parse().expect("a number")).collect())
        .collect();
    assert_eq!(same.len(), world.bodies.len());
    let class = |body: BodyId| {
        let [_, _, tokens, right, _] = same[body.index()][..] else {
            panic!("five numbers")
        };
        (right == 1).then(|| LONGEST.iter().position(|most| tokens <= *most).expect("the last is endless"))
    };
    // Only so many of a hundred bodies are wanted, as in a project of many crates: any, but always the same.
    let share: u64 = std::env::var("SHARE").map_or(100, |n| n.parse().expect("a number"));
    let class = |body: BodyId| {
        class(body).filter(|_| (body.0 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32 < (share << 32) / 100)
    };
    let clock = (0..1000)
        .map(|_| Instant::now().elapsed().as_nanos() as u64)
        .min()
        .expect("some");
    let (mut lowerer, mut layouts) = (Lowerer::default(), Layouts::new(world));
    let start = Instant::now();
    let kept = read_all(world);
    let reading = start.elapsed().as_nanos() as u64 / kept.len() as u64;
    let mut line = format!("{{\"crate\": {name:?}, \"read\": {reading}");
    for way in ["first", "laid", "known", "kept"] {
        if way == "laid" {
            lowerer = Lowerer::default();
        }
        let (mut ns, mut done) = ([0u64; 4], [0u64; 4]);
        let mut lower = |body: BodyId, code: &Code| {
            let Some(class) = class(body) else { return };
            let params = &world.bodies[body.index()].generics.kinds;
            let ret = world.bodies[body.index()].ret.erased;
            let start = Instant::now();
            let is_done = lowerer
                .lower(&mut layouts, Wanted { code, params, ret, unwinds: true, overflow: Overflow::Checked })
                .is_ok();
            let took = start.elapsed().as_nanos() as u64;
            if is_done {
                ns[class] += took.saturating_sub(clock);
                done[class] += 1;
            }
        };
        if way == "kept" {
            kept.iter().for_each(|read| lower(read.body, &read.code));
        } else {
            let mut worker = Worker::new(world);
            for body in world.bodies() {
                let read_and_lower = AssertUnwindSafe(|| {
                    if let Verdict::Code(code) = worker.check(body, None).verdict {
                        lower(body, code);
                    }
                });
                if catch_unwind(read_and_lower).is_err() {
                    worker = Worker::new(world);
                }
            }
        }
        line += &format!(", {way:?}: {ns:?}, \"done\": {done:?}");
    }
    println!("{line}}}");
}

#[inline(never)]
fn begin() {
    std::hint::black_box(());
}
#[inline(never)]
fn end() {
    // Not the same as `begin`, or the linker makes one of both.
    std::hint::black_box(1u64);
}

fn shape(name: &str, world: &World) {
    let all = read_all(world);
    let (mut lowerer, mut layouts) = (Lowerer::default(), Layouts::new(world));
    let mut refused: BTreeMap<String, usize> = BTreeMap::new();
    let mut out: BTreeMap<&str, usize> = BTreeMap::new();
    let mut bytes: BTreeMap<&str, usize> = BTreeMap::new();
    let mut done = 0;
    for read in &all {
        memory_of(&read.code, &mut |what, size| *bytes.entry(what).or_default() += size);
        let whole = AssertUnwindSafe(|| lowerer.lower(&mut layouts, wanted(world, read)).map(|_| ()));
        if catch_unwind(whole).is_err() {
            *refused.entry("PANIC".into()).or_default() += 1;
            println!("PANIC in {}", world.name_of(read.body));
            lowerer = Lowerer::default();
            continue;
        }
        match lowerer.lower(&mut layouts, wanted(world, read)) {
            Ok(lowered) => {
                done += 1;
                for body in lowered.bodies.iter() {
                    counts(body, &mut |what, n| *out.entry(what).or_default() += n);
                }
            }
            Err(why) => {
                *refused.entry(format!("{why:?}")).or_default() += 1;
            }
        }
    }
    println!("SHAPE {name} bodies {} lowered {done} refused {refused:?}", all.len());
    println!("  asked for types, lists of fields, enums, terms, fns: {:?}", lowerer.asked());
    println!("  written twice {}, blocks moved {} (each body was lowered twice here)", lowerer.twice, lowerer.moved);
    let show = |all: &BTreeMap<&str, usize>, by: usize| {
        let list: Vec<String> = all
            .iter()
            .map(|(what, n)| format!("{what} {:.2}", *n as f64 / by as f64))
            .collect();
        list.join(", ")
    };
    println!("  a body: {}", show(&out, done));
    println!(
        "  bytes of code a body: {:.0}: {}",
        bytes.values().sum::<usize>() as f64 / all.len() as f64,
        show(&bytes, all.len())
    );
}
fn counts(body: &Body<derust_lower::ir::Plain>, tell: &mut impl FnMut(&'static str, usize)) {
    tell("instructions", body.insts.len());
    tell("locals", body.locals.len());
    tell("labels", body.labels.len() - 1);
    tell("extra", body.extra.len());
    tell("nodes", body.nodes.len());
    tell("due", body.due.len());
    tell("told", body.told.len());
    tell("generic callees", body.gcalls.len());
    tell("loops", body.loops.len() - 1);
    tell(
        "flags",
        body.locals
            .iter()
            .filter(|local| local.flags & derust_lower::ir::local::DROP_FLAG != 0)
            .count(),
    );
}
/// What the lists of a body take, exactly as long as they are, and the heads of the lists.
fn memory_of(code: &Code, tell: &mut impl FnMut(&'static str, usize)) {
    fn of<T>(list: &[T]) -> usize {
        size_of_val(list)
    }
    tell("heads", size_of::<Code>() + size_of_val(&*code.fns));
    tell("locals", of(&code.locals));
    tell("places", of(&code.places));
    tell("steps", of(&code.projs));
    tell("constants", of(&code.consts));
    tell("callees", of(&code.callees));
    tell("joins", of(&code.joins) + code.joins.iter().map(|join| of(&join.changes)).sum::<usize>());
    tell("operands", of(&code.lists));
    tell("cases", of(&code.cases));
    tell("type arguments", of(&code.tys));
    for f in &code.fns {
        tell("instructions", of(&f.insts));
        tell("their tokens", of(&f.at));
        tell("labels", of(&f.labels) + of(&f.order));
        tell("drops", of(&f.drops) + of(&f.parts) + of(&f.unwind));
        tell("closures", of(&f.captures) + of(&f.signature));
    }
}
