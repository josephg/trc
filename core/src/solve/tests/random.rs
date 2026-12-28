//! Bodies made at random, of any form that a log can have.
use super::body::*;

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
    let most =
        [if r.chance(5) { 90 } else { 12 }, if r.chance(5) { 90 } else { 10 }, if r.chance(3) { 100 } else { 5 }];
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
        let (start, stop) =
            (b.events.partition_point(|e| e.point < first) as u32, b.events.partition_point(|e| e.point < end) as u32);
        let s = b.succ.len() as u32;
        let mut next = vec![];
        // Mostly ahead, as in a program; now and then back.
        for _ in 0..[1, 1, 2, 2, 3, 0][r.below(6) as usize] {
            next.push(if r.chance(20) {
                r.below(blocks)
            } else {
                (x + 1 + r.below(3)).min(blocks - 1)
            });
        }
        next.sort();
        next.dedup();
        b.succ.extend(next);
        b.blocks
            .push(Block { first, start, end: stop, succ_start: s, succ_end: b.succ.len() as u32 });
        first = end;
    }
    super::order::reorder(&b)
}
