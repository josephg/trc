//! polab: a laboratory for the last step of the borrow checker.
mod fuzz;
mod input;
mod pack;
mod perf;
mod spoil;
mod worst;
/// The solver is that of the crate `solve`, for the borrow checker to come.
#[path = "../../../../core/solve/src/lib.rs"]
mod solve;
/// These it shares with the solver's own tests.
#[path = "../../../../core/solve/src/tests/body.rs"]
mod body;
#[path = "../../../../core/solve/src/tests/order.rs"]
mod order;
#[path = "../../../../core/solve/src/tests/random.rs"]
mod random;
#[path = "../../../../core/solve/src/tests/reference.rs"]
mod reference;
#[path = "../../../../core/solve/src/tests/write.rs"]
mod write;
use input::*;
use solve::{live, log, Rules};
use write::Writes;

fn load_all(files: &[String]) -> Vec<Body> {
    files.iter().flat_map(|f| load(f)).collect()
}

/// Does the simple reference find what rustc's own sets say?
fn verify(files: &[String]) {
    let (mut n, mut nll_wrong, mut alpha_wrong, mut skipped) = (0, 0, 0, 0);
    for b in load_all(files) {
        if b.points > 5000 {
            skipped += 1;
            continue;
        }
        n += 1;
        let (x, y) = (reference::nll(&b), reference::alpha(&b));
        if x != b.nll {
            nll_wrong += 1;
            println!("nll {} ours {:?} rustc {:?}", b.name, &x[..x.len().min(5)], &b.nll[..b.nll.len().min(5)]);
        }
        if y != b.alpha {
            alpha_wrong += 1;
            println!("alpha {} ours {:?} rustc {:?}", b.name, &y[..y.len().min(5)], &b.alpha[..b.alpha.len().min(5)]);
        }
    }
    println!("{n} bodies, {skipped} too large; differ from rustc's sets: nll {nll_wrong}, alpha {alpha_wrong}");
}

/// The verdict against the errors that rustc printed: by fn, a closure with the fn that it is in, as the lines do not tell them apart.
fn errors(files: &[String]) {
    let all = load_all(files);
    for (i, mode) in ["nll", "alpha"].iter().enumerate() {
        let mut fns: std::collections::BTreeMap<&str, (bool, bool)> = Default::default();
        for b in all.iter().filter(|b| b.errors[i] < 2) {
            let e = fns.entry(b.name.split("-{closure").next().unwrap()).or_default();
            e.0 |= b.errors[i] == 1;
            e.1 |= !(if i == 0 { &b.nll } else { &b.alpha }).is_empty();
        }
        let count = |x| fns.values().filter(|v| **v == x).count();
        println!("{mode}: {} fns: both accept {}, both reject {}, only rustc rejects {}, only the sets reject {}", fns.len(), count((false, false)), count((true, true)), count((true, false)), count((false, true)));
        for (n, v) in fns.iter().filter(|x| x.1 .0 != x.1 .1) {
            println!("   {mode} {n} rustc {} sets {}", v.0, v.1);
        }
    }
}

fn stats(files: &[String]) {
    let all = load_all(files);
    let show = |name: &str, f: &dyn Fn(&Body) -> usize| {
        let mut l: Vec<usize> = all.iter().filter(|b| b.has_conflict()).map(f).collect();
        l.sort();
        let at = |q: usize| l[(l.len() - 1) * q / 1000];
        println!("{name:22} mean {:8.1} median {} 90% {} 99% {} largest {}", l.iter().sum::<usize>() as f64 / l.len() as f64, at(500), at(900), at(990), at(1000));
    };
    println!("{} bodies, {} with a loan, {} with a conflict; of these:", all.len(), all.iter().filter(|b| b.loans > 0).count(), all.iter().filter(|b| b.has_conflict()).count());
    let kind = |k: u32| move |b: &Body| b.events.iter().filter(|e| e.kind == k).count();
    show("points", &|b| b.points as usize);
    show("blocks", &|b| b.blocks.len());
    show("events", &|b| b.events.len());
    show("variables", &|b| b.vars());
    show("regions", &|b| b.regions());
    for (n, k) in [("uses", USE), ("defs", DEF), ("relations", REL), ("loans", LOAN), ("conflicts", CONFLICT), ("kills", KILL)] {
        show(n, &kind(k));
    }
    show("relations everywhere", &|b| b.always.len());
    show("loans with a conflict", &|b| {
        let mut l: Vec<u32> = b.events.iter().filter(|e| e.kind == CONFLICT).map(|e| e.a).collect();
        l.sort();
        l.dedup();
        l.len()
    });
    let back = |b: &Body| (0..b.blocks.len() as u32).map(|x| b.succ_of(x).iter().filter(|y| **y <= x).count()).sum::<usize>();
    show("edges back", &back);
    println!("bodies with an edge back: {}", all.iter().filter(|b| b.has_conflict() && back(b) > 0).count());
    println!("guilty: nll {} bodies, alpha {} bodies", all.iter().filter(|b| !b.nll.is_empty()).count(), all.iter().filter(|b| !b.alpha.is_empty()).count());
}

/// Is what the solver says what rustc's sets say, with each set of rules?
fn check(files: &[String]) {
    let mut s = solve::Solver::default();
    let mut wrong = 0;
    let all = load_all(files);
    for b in &all {
        let (log, for_nll) = (log::Log::new(b), log::Log::new(&b.for_nll()));
        for rules in Rules::ALL {
            s.solve(if rules == Rules::Nll { &for_nll } else { &log }, rules);
            s.guilty.sort();
            let right = if rules == Rules::Nll { &b.nll } else { &b.alpha };
            if s.guilty != *right {
                wrong += 1;
                println!("{rules:?} {}: {:?} but rustc {:?}", b.name, &s.guilty[..s.guilty.len().min(4)], &right[..right.len().min(4)]);
            }
        }
    }
    println!("{} bodies with each set of rules: {wrong} wrong", all.len());
}


/// polab bench ROUNDS FILE..: what only the solver costs, body by body: each is solved ROUNDS times between two looks at the counters.
/// The bodies of all files together, then those that cost most.
fn bench(rounds: u64, files: &[String]) {
    let counters = perf::Counters::new();
    let bodies = load_all(files);
    let logs: Vec<log::Log> = bodies.iter().map(log::Log::new).collect();
    let mut s = solve::Solver::default();
    logs.iter().for_each(|l| s.solve(l, Rules::Polonius));
    println!("{} bodies, {} with a conflict; conflicts left after questions 1, 2, 3: {:?}", logs.len(), logs.iter().filter(|l| !l.conflicts.is_empty()).count(), s.counts.left);
    println!("{:10} {:>8} | {:>8} {:>8} {:>8} {:>8} {:>9} | {:>7} {:>7} {:>7}", "", "mean", "mean*", "median*", "90 %*", "99 %*", "largest", "cycles", "br.miss", "L1 miss");
    let mut costs = vec![];
    for rules in Rules::ALL {
        costs.push(row(&counters, rules.name(), rounds, &logs, |s, l| s.solve(l, rules)));
    }
    write_cost(&counters, rounds, &bodies);
    let mut order: Vec<usize> = (0..logs.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(costs[1][*i]));
    for i in order.into_iter().take(8) {
        let l = &logs[i];
        let cost: String = Rules::ALL.iter().zip(&costs).map(|(r, c)| format!("{} {:9} ", r.name(), c[i])).collect();
        println!("   {cost} {} blocks {} rels {} loans {} conflicts  {}", l.blocks.len(), l.rels.len(), l.loans.len(), l.conflicts.len(), bodies[i].name);
    }
}

/// polab guilty FILE..: bodies with errors. In crates that compile there should be none.
fn guilty(files: &[String]) {
    let mut s = solve::Solver::default();
    for b in load_all(files) {
        let l = log::Log::new(&b);
        let found = [Rules::Nll, Rules::Polonius].map(|rules| {
            s.solve(&l, rules);
            s.guilty.len()
        });
        if found[0] > 0 {
            println!("{:4} nll {:4} polonius  {}  loan,place: {:?}", found[0], found[1], b.name, &b.nll[..b.nll.len().min(8)]);
        }
    }
}

/// polab compare OLD NEW: the same programs by two versions of rustc: bodies whose verdict (is anything guilty?) is not the same, by NLL and by Polonius.
fn compare(old: &str, new: &str) {
    let index = |file: &str| {
        let mut names: std::collections::BTreeMap<(String, usize), Body> = Default::default();
        for b in load(file) {
            let n = (0..).find(|n| !names.contains_key(&(b.name.clone(), *n))).unwrap();
            names.insert((b.name.clone(), n), b);
        }
        names
    };
    let (old, new) = (index(old), index(new));
    let (mut both, mut same_log, mut same_sets, mut differ) = (0, 0, 0, [0, 0]);
    for (name, y) in &new {
        let Some(x) = old.get(name) else { continue };
        both += 1;
        same_log += (x.events == y.events && x.always == y.always) as u32;
        same_sets += (x.nll == y.nll && x.alpha == y.alpha) as u32;
        for (i, (rules, x, y)) in [("NLL", &x.nll, &y.nll), ("Polonius", &x.alpha, &y.alpha)].into_iter().enumerate() {
            if x.is_empty() != y.is_empty() {
                differ[i] += 1;
                println!("{rules}: {} old {} new {} guilty", name.0, x.len(), y.len());
            }
        }
    }
    println!("{both} bodies in both, only old {}, only new {}; the same log {same_log}, the same sets {same_sets}; other verdict: NLL {}, Polonius {}", old.len() - both, new.len() - both, differ[0], differ[1]);
}

/// polab shape FILE NAME: what a body is made of, as question 4 sees it.
fn shape(file: &str, name: &str) {
    for b in load(file).iter().filter(|b| b.name.contains(name)) {
        let log = log::Log::new(b);
        println!("{}: points {} blocks {} edges {} variables {} loans {} conflicts {} relations {}, everywhere {}", b.name, b.points, b.blocks.len(), b.succ.len(), b.vars(), b.loans, log.conflicts.len(), log.rels.len(), b.always.len());
        for way in [FORWARD, BACKWARD, FORWARD | BACKWARD, FORWARD | UNIVERSAL, BACKWARD | UNIVERSAL, FORWARD | BACKWARD | UNIVERSAL] {
            println!("   regions with flags {way}: {}", b.flags.iter().filter(|f| **f == way).count());
        }
        println!("   everywhere, with flags: {:?}", b.always.iter().map(|(x, y)| format!("{x}/{} {y}/{}", b.flags[*x as usize], b.flags[*y as usize])).collect::<Vec<_>>());
        let mut live = live::Live::default();
        live.begin(&log);
        let mut lists = [vec![], vec![]];
        let mut rows: Vec<(usize, u32, usize, usize)> = (0..b.regions() as u32).map(|r| {
            live.runs(&log, r, &mut lists);
            let out = log.rels.iter().enumerate().filter(|x| x.1.to == r).count();
            let mut n = 0;
            let mut at = log.regions[r as usize].rel;
            while at != log::NONE {
                n += 1;
                at = log.rels[at as usize].next;
            }
            (lists[0].len(), r, out, n)
        }).collect();
        rows.sort();
        println!("   pieces in all {}; the regions with most: ", rows.iter().map(|r| r.0).sum::<usize>());
        for (pieces, r, into, out) in rows.iter().rev().take(25) {
            println!("   region {r}: pieces {pieces}, relations in {into} out {out}, flags {}, variables {:?}", b.flags[*r as usize], log.regions[*r as usize].vars);
        }
    }
}

/// polab demands FILE..: do the logs satisfy what the solver relies on?
fn demands(files: &[String]) {
    let mut broken = std::collections::BTreeMap::new();
    let bodies = load_all(files);
    for b in &bodies {
        for what in log::Log::new(b).broken() {
            broken.entry(what).or_insert((0, b.name.clone())).0 += 1;
        }
    }
    println!("{} bodies, demands not met: {broken:?}", bodies.len());
}

/// polab worst N..: bodies made to be hard, of these sizes.
fn worst(sizes: &[String]) {
    each_body(1, worst_bodies(sizes));
}

fn worst_bodies(sizes: &[String]) -> Vec<Body> {
    let mut bodies = vec![];
    for around in [true, false] {
        for (web, both) in [(1, false), (1, true), (4, false), (4, true)] {
            bodies.extend(sizes.iter().map(|n| worst::body(n.parse().unwrap(), web, both, around)));
        }
    }
    bodies
}

/// polab right N..: the solver against the reference on the same bodies, and how large the graph of question 4 becomes.
fn right(sizes: &[String]) {
    println!("{:34} {:>6} | {:>8} {:>8} {:>10} {:>8}", "", "wrong", "pieces", "nodes", "components", "edges");
    for b in worst_bodies(sizes) {
        let log = log::Log::new(&b);
        let (nll, alpha) = (reference::nll(&b), reference::alpha(&b));
        let mut s = solve::Solver::default();
        let mut wrong = 0;
        for rules in Rules::ALL {
            s.solve(&log, rules);
            s.guilty.sort();
            wrong += (s.guilty != *if rules == Rules::Nll { &nll } else { &alpha }) as u32;
        }
        let [pieces, nodes, components, edges] = s.flow.sizes();
        println!("{:34} {wrong:6} | {pieces:8} {nodes:8} {components:10} {edges:8}", b.name);
    }
}

/// polab each ROUNDS FILE..: instructions of each body with each way, to see how they grow.
fn each(rounds: u64, files: &[String]) {
    each_body(rounds, load_all(files));
}

fn each_body(rounds: u64, bodies: Vec<Body>) {
    let counters = perf::Counters::new();
    println!("{:34} {:>6} {:>6} {:>6} {:>9} | {}", "", "blocks", "rels", "loans", "conflicts", Rules::ALL.map(|r| format!("{:>11}", r.name())).join(" "));
    for b in bodies {
        let l = log::Log::new(&b);
        if l.conflicts.is_empty() {
            continue;
        }
        let mut s = solve::Solver::default();
        let mut cost = vec![];
        for rules in Rules::ALL {
            s.solve(&l, rules);
            let before = counters.read()[0];
            (0..rounds).for_each(|_| s.solve(&l, rules));
            cost.push(format!("{:11}", (counters.read()[0] - before) / rounds));
        }
        println!("{:34} {:6} {:6} {:6} {:9} | {}", b.name, l.blocks.len(), l.rels.len(), l.loans.len(), l.conflicts.len(), cost.join(" "));
    }
}

/// polab repeat ROUNDS PART FILE..: solves the bodies with PART in their names again and again, for `perf record`.
fn repeat(rounds: u64, part: &str, files: &[String]) {
    let logs: Vec<log::Log> = load_all(files).iter().filter(|b| b.name.contains(part)).map(log::Log::new).collect();
    let mut s = solve::Solver::default();
    for _ in 0..rounds {
        for rules in [Rules::Nll, Rules::Polonius] {
            logs.iter().for_each(|l| s.solve(l, rules));
        }
    }
    println!("{} bodies; conflicts left {:?}", logs.len(), s.counts.left);
}

/// What writing the log costs, from events that lie ready in memory. A compiler writes them as it goes.
fn write_cost(counters: &perf::Counters, rounds: u64, bodies: &[Body]) {
    let mut log = log::Log::default();
    bodies.iter().for_each(|b| log.write(b));
    let before = counters.read();
    for _ in 0..rounds {
        bodies.iter().for_each(|b| log.write(b));
    }
    let after = counters.read();
    let n = rounds * bodies.len() as u64;
    let events: usize = bodies.iter().map(|b| b.events.len() + b.always.len()).sum();
    println!("write the log {:5} | {:.1} events a body, {:.1} instructions each | {} cycles", (after[0] - before[0]) / n, events as f64 / bodies.len() as f64, (after[0] - before[0]) as f64 / (rounds * events as u64) as f64, (after[1] - before[1]) / n);
}

/// `*`: only bodies with a conflict; the others cost next to nothing.
fn row(counters: &perf::Counters, name: &str, rounds: u64, logs: &[log::Log], run: impl Fn(&mut solve::Solver, &log::Log)) -> Vec<u64> {
    let mut s = solve::Solver::default();
    logs.iter().for_each(|l| run(&mut s, l)); // its tables have their size now
    let cost: Vec<[u64; 4]> = logs
        .iter()
        .map(|l| {
            let before = counters.read();
            (0..rounds).for_each(|_| run(&mut s, l));
            let after = counters.read();
            std::array::from_fn(|i| (after[i] - before[i]) / rounds)
        })
        .collect();
    let mean = |i: usize| cost.iter().map(|c| c[i]).sum::<u64>() as f64 / cost.len() as f64;
    let all = [mean(0), mean(1), mean(2), mean(3)];
    let mut l: Vec<u64> = cost.iter().zip(logs).filter(|x| !x.1.conflicts.is_empty()).map(|x| x.0[0]).collect();
    l.sort();
    let at = |q: usize| l[(l.len() - 1) * q / 100];
    println!("{name:10} {:8.0} | {:8.0} {:8} {:8} {:8} {:9} | {:7.0} {:7.1} {:7.1}", all[0], l.iter().sum::<u64>() as f64 / l.len() as f64, at(50), at(90), at(99), at(100), all[1], all[2], all[3]);
    cost.iter().map(|c| c[0]).collect()
}

/// How much would simple questions clear? In loans with a conflict, conflicts, and bodies that are left.
fn filters(files: &[String]) {
    let mut left = [[0usize; 3]; 5];
    let mut total = [0usize; 3];
    for b in load_all(files).iter().filter(|b| b.has_conflict() && b.points <= 5000) {
        let g = reference::Points::new(b);
        let live = reference::region_live(b, &g);
        let loan: Vec<Event> = (0..b.loans).map(|l| b.events.iter().find(|e| e.kind == LOAN && e.a == l).copied().unwrap_or(Event { point: 0, kind: 9, a: 0, b: 0 })).collect();
        let conflicts: Vec<&Event> = b.events.iter().filter(|e| e.kind == CONFLICT).collect();
        let reached = reference::flows(b);
        let mut loops: Vec<(u32, u32)> = vec![];
        for x in 0..b.blocks.len() as u32 {
            loops.extend(b.succ_of(x).iter().filter(|y| **y <= x).map(|y| (b.blocks[*y as usize].first, b.points_of(x as usize).end - 1)));
        }
        let mut used = vec![0; b.regions()]; // last point where the region is live, in the order of the log
        for o in 0..b.regions() {
            used[o] = (0..b.points).rev().find(|p| live[o][*p as usize]).unwrap_or(0);
        }
        let ends: Vec<u32> = (0..b.loans as usize).map(|l| reached[l].iter().map(|o| used[*o as usize]).max().unwrap_or(0)).collect();
        let suspicious = |e: &Event, k: usize| {
            let l = &loan[e.a as usize];
            if l.kind == 9 {
                return false;
            }
            let after = e.point > l.point || loops.iter().any(|(h, t)| *h <= e.point && l.point <= *t);
            let alive = || reached[e.a as usize].iter().any(|o| live[*o as usize][e.point as usize]);
            match k {
                0 => after,
                1 => after && e.point <= ends[e.a as usize],
                2 => after && alive(),
                3 => b.nll.contains(&(e.a, e.point)),
                _ => b.alpha.contains(&(e.a, e.point)),
            }
        };
        let count = |k: usize| {
            let l: Vec<u32> = conflicts.iter().filter(|e| k == 9 || suspicious(e, k)).map(|e| e.a).collect();
            let mut m = l.clone();
            m.sort();
            m.dedup();
            [m.len(), l.len(), !l.is_empty() as usize]
        };
        let t = count(9);
        (0..3).for_each(|i| total[i] += t[i]);
        for k in 0..5 {
            let t = count(k);
            (0..3).for_each(|i| left[k][i] += t[i]);
        }
    }
    println!("all: loans {} conflicts {} bodies {}", total[0], total[1], total[2]);
    for (k, n) in ["conflict comes later or in a loop", "and before the last use", "and something is alive there (not by place)", "guilty nll", "guilty alpha"].iter().enumerate() {
        println!("{n}: loans {} conflicts {} bodies {}", left[k][0], left[k][1], left[k][2]);
    }
}

/// polab one FILE NAME ROUNDS: solves the bodies whose name contains NAME by the rules `Flow`, for perf. FILE may be the size of a `worst` body.
fn one(file: &str, name: &str, rounds: u32) {
    let mut s = solve::Solver::default();
    let bodies = file.parse().map_or_else(|_| load(file), |n| [true, false].map(|around| worst::body(n, 1, false, around)).to_vec());
    for b in bodies.iter().filter(|b| b.name.contains(name)) {
        let log = log::Log::new(b);
        (0..rounds).for_each(|_| s.solve(&log, Rules::Flow));
        println!("{} left {:?} pieces, nodes, components, edges {:?}", b.name, s.counts.left, s.flow.sizes());
    }
}

fn main() {
    // Some searches call themselves for each block.
    std::thread::Builder::new().stack_size(1 << 30).spawn(run).unwrap().join().unwrap();
}

fn run() {
    let a: Vec<String> = std::env::args().collect();
    match a[1].as_str() {
        "one" => one(&a[2], &a[3], a[4].parse().unwrap()),
        "pack" => pack::main(&a[2], &a[3..]),
        "verify" => verify(&a[2..]),
        "errors" => errors(&a[2..]),
        "filters" => filters(&a[2..]),
        "check" => check(&a[2..]),
        "compare" => compare(&a[2], &a[3]),
        "guilty" => guilty(&a[2..]),
        "doubt" => fuzz::doubt(a[2].parse().unwrap(), a[3].parse().unwrap()),
        "demands" => demands(&a[2..]),
        "right" => right(&a[2..]),
        "worst" => worst(&a[2..]),
        "each" => each(a[2].parse().unwrap(), &a[3..]),
        "bench" => bench(a[2].parse().unwrap(), &a[3..]),
        "repeat" => repeat(a[2].parse().unwrap(), &a[3], &a[4..]),
        "fuzz" => fuzz::main(a[2].parse().unwrap(), a[3].parse().unwrap()),
        "spoil" => spoil::main(a[2].parse().unwrap(), a[3].parse().unwrap(), &a[4..]),
        "spoil-check" => spoil::check(a[2].parse().unwrap(), &a[3..]),
        "shape" => shape(&a[2], &a[3]),
        "stats" => stats(&a[2..]),
        m => panic!("{m}?"),
    }
}
