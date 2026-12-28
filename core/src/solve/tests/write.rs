//! Writes the log of a body of the file of facts, as a compiler does while it compiles.
use super::body::*;
use super::log::*;

/// How the lab writes a log.
pub trait Writes {
    fn new(b: &Body) -> Log;
    fn write(&mut self, b: &Body);
    fn event(&mut self, e: &Event);
    fn find_loops(&mut self, b: &Body);
    fn declared(&mut self);
}
impl Writes for Log {
    fn new(b: &Body) -> Log {
        let mut l = Log::default();
        l.write(b);
        l.find_loops(b);
        l.declared();
        l
    }

    /// Writes the body anew, into the memory that is there.
    fn write(&mut self, b: &Body) {
        let l = self;
        l.clear();
        l.regions.extend(
            b.flags
                .iter()
                .map(|f| Region { rel: NONE, vars: [NONE; 2], more: NONE, flags: *f as u32 }),
        );
        l.vars.resize(b.vars(), Var { mention: NONE, last_use: 0, declared: 0 });
        for v in 0..b.vars() as u32 {
            for r in b.regions_of(v) {
                let region = &mut l.regions[*r as usize];
                if let Some(free) = region.vars.iter_mut().find(|x| **x == NONE) {
                    *free = v;
                } else if region.more == NONE {
                    region.more = l.more.len() as u32;
                    l.more.push(vec![v]);
                } else {
                    l.more[region.more as usize].push(v);
                }
            }
        }
        // A compiler finds conflicts when it knows the loans; here they may come first.
        l.loans
            .resize(b.loans as usize, Loan { region: 0, place: NONE, conflict: NONE, kill: NONE, first: NONE });
        for (x, block) in b.blocks.iter().enumerate() {
            l.blocks.push(Start { at: block.first, succ: l.succ.len() as u32 });
            for e in &b.events[block.start as usize..block.end as usize] {
                l.event(e);
            }
            l.succ.extend_from_slice(b.succ_of(x as u32));
        }
        l.blocks.push(Start { at: b.points, succ: l.succ.len() as u32 });
        for (from, to) in &b.always {
            l.relate(*from, *to, EVERYWHERE);
            l.always.push((*from, *to));
        }
    }

    #[inline]
    fn event(&mut self, e: &Event) {
        match e.kind {
            USE | DEF => self.mention(e.a, e.point, e.kind == DEF),
            REL | TEST => self.relate(e.a, e.b, e.point),
            LOAN => {
                let l = &mut self.loans[e.a as usize];
                (l.region, l.place) = (e.b, e.point);
            }
            CONFLICT => self.conflict(e.a, e.point),
            _ => self.kill(e.a, e.point),
        }
    }

    /// A compiler knows where its loops are.
    fn find_loops(&mut self, b: &Body) {
        for x in 0..b.blocks.len() {
            let back = b.succ_of(x as u32).iter().filter(|y| **y <= x as u32);
            self.loops
                .extend(back.map(|y| (b.blocks[*y as usize].first, b.points_of(x).end - 1)));
        }
        self.nest();
    }

    /// A compiler knows where a variable is declared. Here it is the first place that gives it a value, if indeed no
    /// loop around that carries it on.
    fn declared(&mut self) {
        let mut live = super::live::Live::default();
        live.begin(self);
        for v in 0..self.vars.len() as u32 {
            let Some(first) = live.first_mention(self, v).filter(|m| m & 1 != 0) else {
                continue;
            };
            let around: Vec<(u32, u32)> = self
                .loops
                .iter()
                .filter(|l| l.0 <= first / 2 && first / 2 <= l.1)
                .copied()
                .collect();
            if around.iter().all(|l| !live.var_at(self, v, self.block_of(l.0), l.0)) {
                self.vars[v as usize].declared = first / 2;
            }
        }
    }
}
