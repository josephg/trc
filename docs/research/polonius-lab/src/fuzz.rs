//! polab fuzz SEED COUNT: random bodies, the solver against the reference.
use crate::input::*;
use crate::{log::Log, write::Writes};
use crate::reference;
use crate::solve::{Rules, Solver};

pub struct Random(pub u64);
impl Random {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    }
    pub fn below(&mut self, n: u32) -> u32 {
        (self.next() % n.max(1) as u64) as u32
    }
    pub fn chance(&mut self, percent: u32) -> bool {
        self.below(100) < percent
    }
}

pub fn body(r: &mut Random) -> Body {
    let blocks = 1 + r.below(9);
    let mut b = Body { errors: [2, 2], ..Body::default() };
    // Each region belongs to one variable, a few to none or to two.
    let most = [if r.chance(5) { 90 } else { 12 }, if r.chance(5) { 90 } else { 10 }, if r.chance(3) { 100 } else { 5 }];
    let regions = 1 + r.below(most[0]);
    let vars = 1 + r.below(most[1]);
    let mut lists = vec![vec![]; vars as usize];
    let everywhere = if r.chance(15) { 40 } else { 5 };
    for o in 0..regions {
        for _ in 0..[1, 1, 1, 1, 0, 2][r.below(6) as usize] {
            let l: &mut Vec<u32> = &mut lists[r.below(vars) as usize];
            if !l.contains(&o) {
                l.push(o);
            }
        }
        let way = [FORWARD, FORWARD, FORWARD | BACKWARD, FORWARD | BACKWARD, BACKWARD][r.below(5) as usize];
        b.flags.push(if r.chance(everywhere) { way | UNIVERSAL } else { way });
    }
    b.var_start.push(0);
    for l in &lists {
        b.var_regions.extend(l);
        b.var_start.push(b.var_regions.len() as u32);
    }
    for _ in 0..if r.chance(30) { r.below(6) } else { 0 } {
        let x = (r.below(regions), r.below(regions));
        if x.0 != x.1 && !b.always.contains(&x) {
            b.always.push(x);
            // Most of these are equal lifetimes.
            let back = (x.1, x.0);
            if r.chance(60) && !b.always.contains(&back) {
                b.always.push(back);
            }
        }
    }
    b.loans = 1 + r.below(most[2]);
    let len: Vec<u32> = (0..blocks).map(|_| 1 + r.below(8)).collect();
    b.points = len.iter().sum();
    let mut events = vec![];
    let busy = 20 + r.below(80);
    for p in 0..b.points {
        for kind in [CONFLICT, USE, REL, REL, KILL, DEF, DEF] {
            if !r.chance(busy) {
                continue;
            }
            let (x, y) = match kind {
                CONFLICT => (r.below(b.loans), 0),
                KILL if r.chance(70) => continue,
                KILL => (r.below(b.loans), 0),
                REL => (r.below(regions), r.below(regions)),
                _ => (r.below(vars), 0),
            };
            if kind != REL || x != y {
                events.push(Event { point: p, kind, a: x, b: y });
            }
        }
    }
    for l in 0..b.loans {
        events.push(Event { point: r.below(b.points), kind: LOAN, a: l, b: r.below(regions) });
    }
    let order = |k: u32| [1, 5, 3, 2, 0, 4][k as usize];
    events.sort_by_key(|e| (e.point, order(e.kind)));
    let mut seen = std::collections::HashSet::new();
    events.retain(|e| seen.insert((e.point, e.kind, e.a, e.b)));
    b.events = events;
    let mut first = 0;
    for x in 0..blocks {
        let end = first + len[x as usize];
        let (start, stop) = (b.events.partition_point(|e| e.point < first) as u32, b.events.partition_point(|e| e.point < end) as u32);
        let s = b.succ.len() as u32;
        let mut next = vec![];
        // Mostly ahead, as in a program; now and then back.
        for _ in 0..[1, 1, 2, 2, 3, 0][r.below(6) as usize] {
            next.push(if r.chance(20) { r.below(blocks) } else { (x + 1 + r.below(3)).min(blocks - 1) });
        }
        next.sort();
        next.dedup();
        b.succ.extend(next);
        b.blocks.push(Block { first, start, end: stop, succ_start: s, succ_end: b.succ.len() as u32 });
        first = end;
    }
    crate::order::reorder(&b)
}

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
