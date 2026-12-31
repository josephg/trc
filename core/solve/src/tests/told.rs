//! What the reader of bodies should tell about some programs (`told.txt`), as it would come to a borrow checker. Here a
//! small one reads it, and has to find what rustc finds. So the file is right when `core/body` is compared with it.
use super::body::{self, Block, Event, CONFLICT, DEF, FORWARD, KILL, LOAN, REL, USE};
use super::write::Writes;
use super::{log::Log, Rules, Solver};
use std::collections::{BTreeMap, BTreeSet};

const TOLD: &str = include_str!("told.txt");

#[derive(Clone, Copy, PartialEq, Debug)]
enum Told<'a> {
    Read(&'a str),
    Move(&'a str),
    Write { place: &'a str, from: Option<&'a str> },
    Lend { by: &'a str, how: Lend, place: &'a str },
    Use(&'a str),
    Drop(&'a str),
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Lend {
    Shared,
    Mut,
    TwoPhase,
}
struct Program<'a> {
    name: &'a str,
    verdict: &'a str,
    blocks: Vec<(Vec<Told<'a>>, Vec<u32>)>,
}

fn event(line: &str) -> Told<'_> {
    let words: Vec<&str> = line.split_whitespace().collect();
    match words[..] {
        ["read", place] => Told::Read(place),
        ["move", place] => Told::Move(place),
        ["drop", place] => Told::Drop(place),
        ["use", loan] => Told::Use(loan),
        ["write", place] => Told::Write { place, from: None },
        ["write", place, "from", from] => Told::Write { place, from: Some(from) },
        [by, "=", "lend", place] => Told::Lend { by, how: Lend::Shared, place },
        [by, "=", "lend", "mut", place] => Told::Lend { by, how: Lend::Mut, place },
        [by, "=", "lend", "two", place] => Told::Lend { by, how: Lend::TwoPhase, place },
        _ => panic!("no event: {line}"),
    }
}
fn programs(text: &str) -> Vec<Program<'_>> {
    let mut all: Vec<Program> = vec![];
    for line in text.lines().filter(|l| !l.is_empty() && !l.starts_with(['#', '|'])) {
        if let Some(head) = line.strip_prefix("= ") {
            let (name, verdict) = head.split_once(": ").unwrap();
            all.push(Program { name, verdict, blocks: vec![] });
            continue;
        }
        let Program { name, blocks, .. } = all.last_mut().unwrap();
        if let Some(number) = line.strip_suffix(':') {
            assert_eq!(number.parse(), Ok(blocks.len()), "{name}: blocks are numbered in order");
            blocks.push((vec![], vec![]));
        } else if let Some(next) = line.strip_prefix("-> ") {
            blocks.last_mut().unwrap().1 = next.split(' ').map(|n| n.parse().unwrap()).collect();
        } else {
            let (events, next) = blocks.last_mut().unwrap();
            assert!(next.is_empty(), "{name}: `->` ends a block");
            events.push(event(line));
        }
    }
    all
}

fn root(place: &str) -> &str {
    place.split('.').next().unwrap()
}
/// What the longer of two places has beyond the shorter; `None`: they lie side by side.
fn beyond<'a>(a: &'a str, b: &'a str) -> Option<&'a str> {
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    let rest = long.strip_prefix(short)?;
    (rest.is_empty() || rest.starts_with('.')).then_some(rest)
}

/// Is something read, moved or lent that is not there, or not any longer? E0381 and E0382.
fn uses_what_is_gone(program: &Program) -> bool {
    let mut names = BTreeSet::new();
    let mut written = BTreeSet::new();
    for told in program.blocks.iter().flat_map(|b| &b.0) {
        match *told {
            Told::Write { place, .. } if place == root(place) => {
                written.insert(place);
            }
            Told::Read(p)
            | Told::Move(p)
            | Told::Drop(p)
            | Told::Write { place: p, .. }
            | Told::Lend { place: p, .. } => {
                names.insert(root(p));
            }
            Told::Use(_) => {}
        }
    }
    // No parameter of these programs is assigned to: what is written has no value at first.
    let mut gone: Vec<Option<BTreeSet<&str>>> = vec![None; program.blocks.len()];
    gone[0] = Some(written);
    let mut found = false;
    let mut todo = vec![0];
    while let Some(at) = todo.pop() {
        let mut now = gone[at].clone().unwrap();
        for told in &program.blocks[at].0 {
            match *told {
                Told::Read(p) | Told::Move(p) | Told::Lend { place: p, .. } => {
                    found |= now.iter().any(|g| beyond(g, p).is_some());
                    if let Told::Move(_) = told {
                        now.insert(p);
                    }
                }
                Told::Write { place, .. } => {
                    found |= now.iter().any(|g| place.len() > g.len() && beyond(g, place).is_some());
                    now.retain(|g| !(g.len() >= place.len() && beyond(g, place).is_some()));
                }
                Told::Use(_) | Told::Drop(_) => {}
            }
        }
        for next in &program.blocks[at].1 {
            let there = &mut gone[*next as usize];
            let all: BTreeSet<&str> = there.iter().flatten().chain(&now).copied().collect();
            if there.as_ref() != Some(&all) {
                *there = Some(all);
                todo.push(*next as usize);
            }
        }
    }
    found
}

#[derive(Clone, Copy, PartialEq)]
enum Access {
    Reads,
    Writes,
    /// Only the place itself, not what a reference in it leads to.
    WritesOver,
}

/// The program as `solve` gets it: each line is a point, and each block has one more at its end. Every variable and
/// loan has one lifetime, with its own number; more is not needed here.
fn body_of(program: &Program) -> body::Body {
    let mut numbers: BTreeMap<&str, u32> = BTreeMap::new();
    let mut loans: Vec<(&str, Lend, &str)> = vec![];
    // Where a two-phase loan is used: from there on it writes.
    let mut used: BTreeMap<&str, u32> = BTreeMap::new();
    let mut point = 0;
    for (events, _) in &program.blocks {
        for told in events {
            let name = match *told {
                Told::Read(p) | Told::Move(p) | Told::Drop(p) | Told::Write { place: p, .. } => root(p),
                Told::Use(loan) => {
                    used.insert(loan, point);
                    loan
                }
                Told::Lend { by, how, place } => {
                    loans.push((by, how, place));
                    let number = numbers.len() as u32;
                    numbers.entry(root(place)).or_insert(number);
                    by
                }
            };
            let from = match *told {
                Told::Write { from, .. } => from,
                _ => None,
            };
            for name in from.into_iter().chain([name]) {
                let number = numbers.len() as u32;
                numbers.entry(name).or_insert(number);
            }
            point += 1;
        }
        point += 1;
    }
    let number = |name: &str| numbers[root(name)];
    let count = numbers.len() as u32;
    let mut b = body::Body {
        name: program.name.into(),
        var_start: (0..=count).collect(),
        var_regions: (0..count).collect(),
        flags: vec![FORWARD; count as usize],
        loans: loans.len() as u32,
        ..Default::default()
    };
    let mut point = 0;
    for (events, next) in &program.blocks {
        let (first, start) = (point, b.events.len() as u32);
        for told in events {
            let mut add = |kind, a, b_| b.events.push(Event { point, kind, a, b: b_ });
            let access = match *told {
                Told::Read(p) => Some((p, Access::Reads)),
                Told::Move(p) | Told::Drop(p) => Some((p, Access::Writes)),
                Told::Write { place, .. } => Some((place, Access::WritesOver)),
                Told::Lend { place, how: Lend::Mut, .. } => Some((place, Access::Writes)),
                Told::Lend { place, .. } => Some((place, Access::Reads)),
                Told::Use(loan) => loans
                    .iter()
                    .find(|l| l.0 == loan && l.1 == Lend::TwoPhase)
                    .map(|l| (l.2, Access::Writes)),
            };
            for (i, (by, how, lent)) in loans.iter().enumerate() {
                let Some((place, access)) = access else { continue };
                if matches!(*told, Told::Use(own) | Told::Lend { by: own, .. } if own == *by) {
                    continue;
                }
                let Some(rest) = beyond(lent, place) else { continue };
                let only_reads =
                    *how == Lend::Shared || *how == Lend::TwoPhase && used.get(by).is_some_and(|u| point < *u);
                let behind = lent.len() > place.len() && rest.contains(".*");
                if !(access == Access::Reads && only_reads || access == Access::WritesOver && behind) {
                    add(CONFLICT, i as u32, 0)
                }
            }
            match *told {
                Told::Read(p) | Told::Move(p) | Told::Drop(p) | Told::Lend { place: p, .. } => add(USE, number(p), 0),
                Told::Use(loan) => add(USE, number(loan), 0),
                Told::Write { place, from } => {
                    if let Some(from) = from {
                        add(USE, number(from), 0)
                    }
                    if place != root(place) {
                        add(USE, number(place), 0)
                    }
                }
            }
            match *told {
                Told::Lend { by, .. } => {
                    let loan = loans.iter().position(|l| l.0 == by).unwrap() as u32;
                    add(LOAN, loan, number(by));
                    add(DEF, number(by), 0);
                }
                Told::Write { place, from } => {
                    if let Some(from) = from {
                        add(REL, number(from), number(place))
                    }
                    for (i, (_, _, lent)) in loans.iter().enumerate() {
                        if lent.len() > place.len() && beyond(lent, place).is_some_and(|rest| rest.contains(".*")) {
                            add(KILL, i as u32, 0)
                        }
                    }
                    if place == root(place) {
                        add(DEF, number(place), 0)
                    }
                }
                _ => {}
            }
            point += 1;
        }
        point += 1;
        let succ_start = b.succ.len() as u32;
        b.succ.extend(next);
        b.blocks.push(Block {
            first,
            start,
            end: b.events.len() as u32,
            succ_start,
            succ_end: b.succ.len() as u32,
        });
    }
    b.points = point;
    b
}

/// What is found by the rules of NLL and of Polonius, which differ in none of these programs.
fn verdict(program: &Program, solver: &mut Solver) -> (bool, bool) {
    let log = Log::new(&body_of(program));
    assert!(log.broken().is_empty(), "{}: {:?}", program.name, log.broken());
    let [nll, polonius] = [Rules::Nll, Rules::Polonius].map(|rules| {
        solver.solve(&log, rules);
        !solver.guilty.is_empty()
    });
    assert_eq!(nll, polonius, "{}", program.name);
    (uses_what_is_gone(program), nll)
}

#[test]
fn what_is_told_has_the_verdict_of_rustc() {
    let all = programs(TOLD);
    assert_eq!(all.len(), 19);
    let mut solver = Solver::default();
    for program in &all {
        let right = match program.verdict {
            "ok" => (false, false),
            "E0381" | "E0382" => (true, false),
            "E0501" | "E0502" | "E0503" | "E0505" | "E0506" => (false, true),
            other => panic!("{}: {other}", program.name),
        };
        assert_eq!(verdict(program, &mut solver), right, "{}: rustc says {}", program.name, program.verdict);
    }
}

/// Else the lines would say nothing: without the ones that the error is made of, there must be none.
#[test]
fn each_error_hangs_on_what_is_told() {
    let mut solver = Solver::default();
    for mut program in programs(TOLD).into_iter().filter(|p| p.verdict != "ok") {
        let mut needed = 0;
        for block in 0..program.blocks.len() {
            for i in 0..program.blocks[block].0.len() {
                let told = program.blocks[block].0.remove(i);
                needed += (verdict(&program, &mut solver) == (false, false)) as u32;
                program.blocks[block].0.insert(i, told);
            }
        }
        assert!(needed > 0, "{}", program.name);
    }
}
