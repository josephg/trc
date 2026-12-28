//! The reference: both rules point by point, as rustc writes them down, without any thought for speed.
use super::body::*;
use std::collections::HashSet;

/// The graph with a node for each point.
pub struct Points {
    pub succ: Vec<Vec<u32>>,
    pub pred: Vec<Vec<u32>>,
    /// Events of each point.
    events: Vec<(u32, u32)>,
}

impl Points {
    pub fn new(b: &Body) -> Points {
        let n = b.points as usize;
        let (mut succ, mut pred) = (vec![vec![]; n], vec![vec![]; n]);
        for x in 0..b.blocks.len() {
            let range = b.points_of(x);
            for p in range.start..range.end - 1 {
                succ[p as usize].push(p + 1);
            }
            for y in b.succ_of(x as u32) {
                succ[range.end as usize - 1].push(b.blocks[*y as usize].first);
            }
        }
        for p in 0..n {
            for q in &succ[p] {
                pred[*q as usize].push(p as u32);
            }
        }
        let find = |p| b.events.partition_point(|e| e.point < p) as u32;
        let events = (0..n as u32).map(|p| (find(p), find(p + 1))).collect();
        Points { succ, pred, events }
    }

    pub fn at<'a>(&self, b: &'a Body, p: u32) -> &'a [Event] {
        let (lo, hi) = self.events[p as usize];
        &b.events[lo as usize..hi as usize]
    }

    /// The walk from a loan as long as it is alive and not killed: the conflicts that it meets.
    pub fn walk(&self, b: &Body, loan: u32, start: u32, alive: &dyn Fn(u32) -> bool) -> Vec<(u32, u32)> {
        let mut seen = HashSet::new();
        let mut found = vec![];
        // `p = &mut (*p).next` ends the loan that it makes.
        if self.at(b, start).iter().any(|e| e.kind == KILL && e.a == loan) {
            return found;
        }
        let mut todo = self.succ[start as usize].clone();
        while let Some(p) = todo.pop() {
            if !seen.insert(p) || (p != start && !alive(p)) {
                continue;
            }
            let here = self.at(b, p);
            if here.iter().any(|e| e.kind == CONFLICT && e.a == loan) {
                found.push((loan, p));
            }
            if !here.iter().any(|e| e.kind == KILL && e.a == loan) {
                todo.extend(&self.succ[p as usize]);
            }
        }
        found
    }
}

/// [region][point]: is it live there?
pub fn region_live(b: &Body, g: &Points) -> Vec<Vec<bool>> {
    let n = b.points as usize;
    let mut out: Vec<Vec<bool>> = b.flags.iter().map(|f| vec![f & UNIVERSAL != 0; n]).collect();
    let mut uses = vec![vec![]; b.vars()];
    let mut defs = vec![HashSet::new(); b.vars()];
    for e in &b.events {
        match e.kind {
            USE => uses[e.a as usize].push(e.point),
            DEF => {
                defs[e.a as usize].insert(e.point);
            }
            _ => {}
        }
    }
    for v in 0..b.vars() {
        let mut live = vec![false; n];
        let mut todo = uses[v].clone();
        while let Some(p) = todo.pop() {
            if !std::mem::replace(&mut live[p as usize], true) {
                todo.extend(g.pred[p as usize].iter().filter(|q| !defs[v].contains(q)));
            }
        }
        for o in b.regions_of(v as u32) {
            for p in 0..n {
                out[*o as usize][p] |= live[p];
            }
        }
    }
    out
}

fn loans(b: &Body) -> impl Iterator<Item = &Event> {
    b.events.iter().filter(|e| e.kind == LOAN)
}

/// Of each loan: the regions that it can get into, wherever that may be.
pub fn flows(b: &Body) -> Vec<HashSet<u32>> {
    let mut out = vec![HashSet::new(); b.loans as usize];
    for l in loans(b) {
        out[l.a as usize] = flow(b, l.b);
    }
    out
}

fn flow(b: &Body, from: u32) -> HashSet<u32> {
    let mut reached = HashSet::from([from]);
    loop {
        let old = reached.len();
        for e in b.events.iter().filter(|e| e.kind == REL) {
            if reached.contains(&e.a) {
                reached.insert(e.b);
            }
        }
        for (x, y) in &b.always {
            if reached.contains(x) {
                reached.insert(*y);
            }
        }
        if old == reached.len() {
            return reached;
        }
    }
}

/// Conflicts by the rules of NLL.
pub fn nll(b: &Body) -> Vec<(u32, u32)> {
    let g = Points::new(b);
    let live = region_live(b, &g);
    let mut found = vec![];
    for l in loans(b) {
        let reached = flow(b, l.b);
        found.extend(g.walk(b, l.a, l.point, &|p| reached.iter().any(|o| live[*o as usize][p as usize])));
    }
    found.sort();
    found
}

/// Conflicts by the rules of Polonius, `-Zpolonius=next`.
pub fn alpha(b: &Body) -> Vec<(u32, u32)> {
    let g = Points::new(b);
    let live = region_live(b, &g);
    let mut always = vec![vec![]; b.regions()];
    b.always.iter().for_each(|x| always[x.0 as usize].push(x.1));
    let mut found = vec![];
    for l in loans(b) {
        let mut seen = HashSet::new();
        let mut alive = vec![false; b.points as usize];
        let mut todo = vec![(l.b, l.point)];
        while let Some((o, p)) = todo.pop() {
            if !seen.insert((o, p)) {
                continue;
            }
            let (here, flags) = (&live[o as usize], b.flags[o as usize]);
            todo.extend(
                g.at(b, p)
                    .iter()
                    .filter(|e| (e.kind == REL || e.kind == TEST) && e.a == o)
                    .map(|e| (e.b, p)),
            );
            todo.extend(always[o as usize].iter().map(|t| (*t, p)));
            if flags & FORWARD != 0 {
                todo.extend(g.succ[p as usize].iter().filter(|q| here[**q as usize]).map(|q| (o, *q)));
            }
            if here[p as usize] {
                alive[p as usize] = true;
                if flags & BACKWARD != 0 {
                    todo.extend(g.pred[p as usize].iter().map(|q| (o, *q)));
                }
            }
        }
        found.extend(g.walk(b, l.a, l.point, &|p| alive[p as usize]));
    }
    found.sort();
    found
}
