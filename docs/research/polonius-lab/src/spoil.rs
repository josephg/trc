//! polab spoil SEED TOP FILE.., spoil-check SEED FILE..: real bodies with conflicts put in, as if their authors had made mistakes. Real bodies are nearly all free of errors,
//! and so say little about what the later questions cost; these say what somebody meets who has just written an error into a large function.
use crate::random::Random;
use crate::input::*;
use crate::{log::Log, write::Writes};
use crate::perf::Counters;
use crate::reference;
use crate::solve::{Rules, Solver};

/// Which conflicts are put in: for how many loans, and whether Polonius finds them guilty or only NLL does.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    AsItIs,
    OneGuilty,
    EighthGuilty,
    AllGuilty,
    OneAccepted,
    AllAccepted,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::AsItIs, Kind::OneGuilty, Kind::EighthGuilty, Kind::AllGuilty, Kind::OneAccepted, Kind::AllAccepted];

    fn name(self) -> &'static str {
        ["as it is", "one guilty", "1/8 of loans guilty", "all loans guilty", "one that only Polonius accepts", "all that only Polonius accepts"][self as usize]
    }
}

/// How many places are tried for each loan.
const TRIES: usize = 16;

/// The body with more conflicts, each in front of its place.
fn with_conflicts(b: &Body, more: &[(u32, u32)]) -> Body {
    let mut out = Body { events: Vec::with_capacity(b.events.len() + more.len()), ..b.clone() };
    let mut more: Vec<(u32, u32)> = more.iter().map(|(l, p)| (*p, *l)).collect();
    more.sort_unstable();
    more.dedup();
    let mut next = more.iter().peekable();
    for (i, block) in b.blocks.iter().enumerate() {
        let start = out.events.len() as u32;
        let past = b.points_of(i).end;
        for e in &b.events[block.start as usize..block.end as usize] {
            while let Some((p, l)) = next.next_if(|x| x.0 <= e.point) {
                out.events.push(Event { point: *p, kind: CONFLICT, a: *l, b: 0 });
            }
            out.events.push(*e);
        }
        while let Some((p, l)) = next.next_if(|x| x.0 < past) {
            out.events.push(Event { point: *p, kind: CONFLICT, a: *l, b: 0 });
        }
        (out.blocks[i].start, out.blocks[i].end) = (start, out.events.len() as u32);
    }
    out
}

/// For each loan at most one place where a conflict would be an error by Polonius, and one where it would be one only by NLL.
struct Places {
    guilty: Vec<(u32, u32)>,
    accepted: Vec<(u32, u32)>,
}

fn places(b: &Body, r: &mut Random, s: &mut Solver) -> Places {
    let mut tried = vec![];
    for l in b.events.iter().filter(|e| e.kind == LOAN) {
        for _ in 0..TRIES {
            // Most loans are short, so half of the places are near.
            let far = 1 << r.below(17);
            tried.push((l.a, r.below(b.points)));
            tried.push((l.a, (l.point + 1 + r.below(far)).min(b.points - 1)));
        }
    }
    let log = Log::new(&with_conflicts(b, &tried));
    let mut found = [Rules::Nll, Rules::Polonius].map(|rules| {
        s.solve(&log, rules);
        s.guilty.sort_unstable();
        s.guilty.clone()
    });
    // What was an error before is none that we put in.
    let old: Vec<(u32, u32)> = b.nll.clone();
    found.iter_mut().for_each(|f| f.retain(|x| old.binary_search(x).is_err()));
    let [mut nll, mut guilty] = found;
    nll.retain(|x| guilty.binary_search(x).is_err());
    for list in [&mut nll, &mut guilty] {
        // Any place of a loan, not the first.
        for i in (1..list.len()).rev() {
            list.swap(i, r.below(i as u32 + 1) as usize);
        }
        list.sort_by_key(|x| x.0);
        list.dedup_by_key(|x| x.0);
    }
    Places { guilty, accepted: nll }
}

/// The body as `kind` says; None if it has no place for such a conflict.
fn spoil(b: &Body, kind: Kind, places: &Places, r: &mut Random) -> Option<Body> {
    let list = match kind {
        Kind::AsItIs => return Some(b.clone()),
        Kind::OneAccepted | Kind::AllAccepted => &places.accepted,
        _ => &places.guilty,
    };
    if list.is_empty() {
        return None;
    }
    let one = r.below(list.len() as u32) as usize;
    let taken: Vec<(u32, u32)> = match kind {
        Kind::OneGuilty | Kind::OneAccepted => vec![list[one]],
        Kind::EighthGuilty => list.iter().skip(one % 8).step_by(8).copied().collect(),
        _ => list.clone(),
    };
    Some(with_conflicts(b, &taken))
}

fn all(seed: u64, files: &[String], mut each: impl FnMut(Kind, Vec<Body>)) {
    let bodies: Vec<Body> = files.iter().flat_map(|f| load(f)).filter(|b| b.loans > 0).collect();
    let mut s = Solver::default();
    let mut r = Random(seed | 1);
    let places: Vec<Places> = bodies.iter().map(|b| places(b, &mut r, &mut s)).collect();
    for kind in Kind::ALL {
        let made = bodies.iter().zip(&places).filter_map(|(b, p)| spoil(b, kind, p, &mut r)).collect();
        each(kind, made);
    }
}

/// What the bodies cost with each set of rules, and the ten dearest.
pub fn main(seed: u64, top: usize, files: &[String]) {
    let counters = Counters::new();
    let nothing = (0..100).map(|_| counters.read()[0]).collect::<Vec<_>>().windows(2).map(|w| w[1] - w[0]).min().unwrap();
    let mut s = Solver::default();
    all(seed, files, |kind, bodies| {
        println!("== {}: {} bodies", kind.name(), bodies.len());
        let logs: Vec<Log> = bodies.iter().map(Log::new).collect();
        for rules in Rules::ALL {
            logs.iter().for_each(|l| s.solve(l, rules));
            let mut cost: Vec<(u64, usize)> = logs.iter().enumerate().map(|(i, l)| {
                let before = counters.read()[0];
                s.solve(l, rules);
                ((counters.read()[0] - before).saturating_sub(nothing), i)
            }).collect();
            let mean = cost.iter().map(|c| c.0).sum::<u64>() / cost.len() as u64;
            cost.sort();
            let at = |q: usize| cost[(cost.len() - 1) * q / 1000].0;
            println!("{:9} mean {mean:8}  50 % {:7}  99 % {:9}  99.9 % {:9}  largest {:10}", rules.name(), at(500), at(990), at(999), at(1000));
            for (n, i) in cost.iter().rev().take(if rules == Rules::Polonius { top } else { 0 }) {
                let (l, b) = (&logs[*i], &bodies[*i]);
                println!("     {n:10}  points {} blocks {} loans {} relations {} regions {} conflicts {}  {}", b.points, l.blocks.len() - 1, l.loans.len(), l.rels.len(), l.regions.len(), l.conflicts.len(), b.name);
            }
        }
    });
}

/// The same bodies, the solver against the reference.
pub fn check(seed: u64, files: &[String]) {
    let mut s = Solver::default();
    all(seed, files, |kind, bodies| {
        let (mut n, mut wrong, mut guilty) = (0, 0, [0, 0]);
        for b in bodies.iter().filter(|b| b.points <= 1500) {
            let (nll, alpha) = (reference::nll(b), reference::alpha(b));
            n += 1;
            guilty[0] += !nll.is_empty() as u32;
            guilty[1] += !alpha.is_empty() as u32;
            let log = Log::new(b);
            for rules in Rules::ALL {
                s.solve(&log, rules);
                s.guilty.sort_unstable();
                if s.guilty != *if rules == Rules::Nll { &nll } else { &alpha } {
                    wrong += 1;
                    println!("wrong: {} {}", rules.name(), b.name);
                }
            }
        }
        println!("{}: {n} bodies up to 1500 places, guilty NLL {} Polonius {}; {wrong} wrong", kind.name(), guilty[0], guilty[1]);
    });
}
