//! The solver against rustc, and against a version of the rules that is slow and simple.
// The lab in docs/research/polonius-lab uses more of these two.
#[allow(dead_code)]
mod body;
mod order;
mod random;
#[allow(dead_code)]
mod reference;
mod told;
mod write;
use super::{live, log, Rules, Solver};
use log::*;
use write::Writes;

/// Logs of real fns, with what rustc says of each fn. The first borrow checker wrote them on 28 December 2026, from
/// tests/loans, tests/polonius and tests/invariants, before it was deleted.
///
/// A line `NAME: NLL POLONIUS` has the verdicts of rustc 1.101.0 and of the nightly one with `-Zpolonius=next`, `fine`
/// or `error`. The logs of the fns in that program follow, one in each line: the fields of `Log` in their order there,
/// but `more` and `always` last, and without `outer`. A list in `more` ends with a comma. `-` is `NONE`.
const REAL: &str = include_str!("logs.txt");

fn numbers<const N: usize>(text: &str) -> Vec<[u32; N]> {
    let number = |x: &str| if x == "-" { NONE } else { x.parse().unwrap() };
    let all: Vec<u32> = text.split_whitespace().map(number).collect();
    assert_eq!(all.len() % N, 0, "{text}");
    all.chunks(N).map(|x| x.try_into().unwrap()).collect()
}
fn single(text: &str) -> Vec<u32> {
    numbers(text).into_iter().map(|[x]| x).collect()
}
fn pairs(text: &str) -> Vec<(u32, u32)> {
    numbers(text).into_iter().map(|[a, b]| (a, b)).collect()
}
fn links(text: &str) -> Vec<Link> {
    numbers(text).into_iter().map(|[place, next]| Link { place, next }).collect()
}

fn parsed(line: &str) -> Log {
    let fields: Vec<&str> = line.split('|').collect();
    let &[regions, vars, rels, mentions, loans, conflicts, kills, blocks, succ, loops, more, always] = &fields[..]
    else {
        panic!("not a log: {line}");
    };
    let mut log = Log {
        regions: numbers(regions)
            .into_iter()
            .map(|[rel, first, second, more, flags]| Region { rel, vars: [first, second], more, flags })
            .collect(),
        vars: numbers(vars)
            .into_iter()
            .map(|[mention, last_use, declared]| Var { mention, last_use, declared })
            .collect(),
        more: more.trim().split_terminator(',').map(single).collect(),
        rels: numbers(rels).into_iter().map(|[to, at, next]| Rel { to, at, next }).collect(),
        always: pairs(always),
        mentions: numbers(mentions)
            .into_iter()
            .map(|[what, next]| Mention { what, next })
            .collect(),
        loans: numbers(loans)
            .into_iter()
            .map(|[region, place, conflict, kill, first]| Loan { region, place, conflict, kill, first })
            .collect(),
        conflicts: links(conflicts),
        kills: links(kills),
        blocks: numbers(blocks).into_iter().map(|[at, succ]| Start { at, succ }).collect(),
        succ: single(succ),
        loops: pairs(loops),
        outer: vec![],
    };
    log.nest();
    log
}

#[test]
fn real_logs_have_the_verdict_of_rustc() {
    let mut programs: Vec<(&str, Vec<Log>)> = vec![];
    for line in REAL.lines() {
        if line.contains('|') {
            programs.last_mut().unwrap().1.push(parsed(line));
        } else {
            programs.push((line, vec![]));
        }
    }
    assert!(programs.len() > 600);
    // One solver for all, as in the compiler: nothing may be left of the body before.
    let mut solver = Solver::default();
    for (head, logs) in &programs {
        let (name, verdicts) = head.split_once(": ").unwrap();
        let (nll, polonius) = verdicts.split_once(' ').unwrap();
        assert!(!logs.is_empty(), "{name}");
        for (rules, verdict) in [(Rules::Nll, nll), (Rules::Polonius, polonius), (Rules::Flow, polonius)] {
            let mut is_guilty = false;
            for log in logs {
                assert!(log.broken().is_empty(), "{name}: {:?}", log.broken());
                solver.solve(log, rules);
                is_guilty |= !solver.guilty.is_empty();
            }
            assert_eq!(is_guilty, verdict == "error", "{name} by the rules of {}: rustc says {verdict}", rules.name());
        }
    }
}

/// `polab fuzz` of docs/research/polonius-lab does the same for longer, and makes what it finds smaller.
#[test]
fn random_bodies_as_by_the_simple_rules() {
    let mut solver = Solver::default();
    let mut random = random::Random(20_261_228);
    let mut errors = [0; 2];
    for i in 0..5000 {
        let body = random::body(&mut random);
        let log = Log::new(&body);
        let right = [reference::nll(&body), reference::alpha(&body)];
        for (rules, right) in [(Rules::Nll, &right[0]), (Rules::Polonius, &right[1]), (Rules::Flow, &right[1])] {
            solver.solve(&log, rules);
            solver.guilty.sort_unstable();
            assert_eq!(&solver.guilty, right, "body {i} by the rules of {}: {body:?}", rules.name());
        }
        (errors[0], errors[1]) = (errors[0] + right[0].len(), errors[1] + right[1].len());
    }
    // Else it would compare nothing with nothing.
    assert!(errors[0] > errors[1] && errors[1] > 1000, "{errors:?}");
}
