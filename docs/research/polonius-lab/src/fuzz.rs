//! polab fuzz SEED COUNT: random bodies, the solver against the reference.
use crate::input::*;
use crate::random::{body, Random};
use crate::reference;
use crate::{log::Log, write::Writes};
use crate::solve::{Rules, Solver};

/// The first rules by which the solver and the reference differ.
fn differs(s: &mut Solver, b: &Body) -> Option<(Rules, Vec<(u32, u32)>, Vec<(u32, u32)>)> {
    let log = Log::new(b);
    for (rules, find_same) in [(Rules::Nll, false), (Rules::Polonius, false), (Rules::Flow, false), (Rules::Flow, true)] {
        s.flow.always_find_same = find_same;
        s.solve(&log, rules);
        s.guilty.sort();
        let right = if rules == Rules::Nll { reference::nll(b) } else { reference::alpha(b) };
        if s.guilty != right {
            return Some((rules, s.guilty.clone(), right));
        }
    }
    None
}

/// Takes away events and relations as long as the two differ.
fn reduce(s: &mut Solver, mut b: Body) -> Body {
    loop {
        let old = b.events.len() + b.always.len();
        for i in (0..b.events.len()).rev() {
            if b.events[i].kind == LOAN {
                continue;
            }
            let mut c = b.clone();
            c.events.remove(i);
            for x in &mut c.blocks {
                x.start -= (x.start as usize > i) as u32;
                x.end -= (x.end as usize > i) as u32;
            }
            if differs(s, &c).is_some() {
                b = c;
            }
        }
        for i in (0..b.always.len()).rev() {
            let mut c = b.clone();
            c.always.remove(i);
            if differs(s, &c).is_some() {
                b = c;
            }
        }
        if old == b.events.len() + b.always.len() {
            return b;
        }
    }
}

fn show(b: &Body) {
    for x in 0..b.blocks.len() {
        println!("block {x} places {:?} to {:?}", b.points_of(x), b.succ_of(x as u32));
        for e in &b.events[b.blocks[x].start as usize..b.blocks[x].end as usize] {
            println!("   {} {} {} {}", e.point, ["use", "def", "rel", "loan", "conflict", "kill"][e.kind as usize], e.a, e.b);
        }
    }
    println!("always {:?}", b.always);
    for v in (0..b.vars() as u32).filter(|v| !b.regions_of(*v).is_empty()) {
        println!("variable {v}: {:?}", b.regions_of(v).iter().map(|r| (*r, b.flags[*r as usize])).collect::<Vec<_>>());
    }
}

pub fn main(seed: u64, count: u64) {
    let mut s = Solver::default();
    let mut found = [0usize; 2];
    for i in 0..count {
        let mut r = Random((seed << 32) + i * 7919 + 1);
        r.next();
        let b = body(&mut r);
        let right = [reference::nll(&b), reference::alpha(&b)];
        assert!(right[1].iter().all(|x| right[0].contains(x)), "polonius finds more than nll in {i}");
        if differs(&mut s, &b).is_some() {
            let b = reduce(&mut s, b);
            show(&b);
            println!("seed {seed} body {i}: {:?}", differs(&mut s, &b).unwrap());
            std::process::exit(1);
        }
        found[0] += right[0].len();
        found[1] += right[1].len();
    }
    println!("seed {seed}: {count} bodies, all the same; guilty conflicts {} nll, {} polonius", found[0], found[1]);
}

/// The same body, but in one respect less is known about it, and the safe side is taken. What was done, and the body.
fn in_doubt(r: &mut Random, b: &Body) -> (&'static str, Body) {
    let mut c = b.clone();
    let place = r.below(b.points);
    let mut add = |kind: u32, x: u32, y: u32| {
        let rank = |e: &Event| (e.point, [1, 5, 3, 2, 0, 4][e.kind as usize]);
        let new = Event { point: place, kind, a: x, b: y };
        let i = c.events.partition_point(|e| rank(e) < rank(&new));
        c.events.insert(i, new);
    };
    let region = r.below(b.regions() as u32);
    let what = match r.below(6) {
        0 => {
            add(USE, r.below(b.vars() as u32), 0);
            "one more use"
        }
        1 => {
            add(REL, region, r.below(b.regions() as u32));
            "one more relation"
        }
        2 => {
            c.flags[region as usize] |= FORWARD | BACKWARD;
            "both directions"
        }
        3 => {
            c.flags[region as usize] |= UNIVERSAL;
            "alive everywhere"
        }
        n => {
            let (kind, what) = if n == 4 { (DEF, "one new value less") } else { (KILL, "one kill less") };
            let list: Vec<usize> = (0..c.events.len()).filter(|i| c.events[*i].kind == kind).collect();
            if !list.is_empty() {
                c.events.remove(list[r.below(list.len() as u32) as usize]);
            }
            what
        }
    };
    for x in 0..c.blocks.len() {
        let places = b.points_of(x);
        c.blocks[x].start = c.events.partition_point(|e| e.point < places.start) as u32;
        c.blocks[x].end = c.events.partition_point(|e| e.point < places.end) as u32;
    }
    (what, c)
}

/// polab doubt SEED COUNT: is it safe to know less? No conflict that is an error may become none.
pub fn doubt(seed: u64, count: u64) {
    let mut s = Solver::default();
    let mut lost = std::collections::BTreeMap::new();
    for i in 0..count {
        let mut r = Random((seed << 32) + i * 7919 + 1);
        r.next();
        let b = body(&mut r);
        let (what, c) = in_doubt(&mut r, &b);
        for (name, rules) in [("nll", Rules::Nll), ("polonius", Rules::Polonius)] {
            s.solve(&Log::new(&b), rules);
            let before = s.guilty.clone();
            s.solve(&Log::new(&c), rules);
            let l = lost.entry((what, name)).or_insert((0, 0, None));
            l.0 += 1;
            if before.iter().any(|x| !s.guilty.contains(x)) {
                l.1 += 1;
                l.2 = l.2.or(Some(i));
            }
        }
    }
    for ((what, name), (all, bad, first)) in lost {
        println!("{what:20} {name:9} {all:7} bodies, {bad} lost an error {first:?}");
    }
}
