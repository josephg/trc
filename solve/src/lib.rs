//! The solver of a borrow checker: a compiler writes a log of each body (`log`), and this tells which loans are in the
//! way. derust has no borrow checker for now, so nobody uses it but its tests and docs/research/polonius-lab.
//!
//! For each loan that something conflicts with later it asks, and stops at the first "no":
//!
//! 1. Is the conflict before the last use of anything that the loan may have got into? (`ends`)
//! 2. Is any of that alive at the conflict? (`at_conflict`)
//! 3. Is some of it alive all the way from the loan to the conflict, and does nothing kill the loan? (`Follow::go`)
//!    This is the verdict of NLL.
//! 4. Was the loan really there, by the rules of Polonius? (`Flow`, and the way again)
//!
//! In valid programs of today question 1 clears nearly everything and 4 is hardly ever asked.
pub mod ends;
pub mod flow;
pub mod follow;
pub mod live;
pub mod log;
#[cfg(test)]
mod tests;
use ends::Ends;
use flow::Flow;
use follow::Follow;
use live::Live;
use log::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rules {
    /// Stops after question 3.
    Nll,
    Polonius,
    /// Polonius without question 3, to see what that is worth.
    Flow,
}

impl Rules {
    pub const ALL: [Rules; 3] = [Rules::Nll, Rules::Polonius, Rules::Flow];

    pub fn name(self) -> &'static str {
        ["nll", "polonius", "flow"][self as usize]
    }
}

#[derive(Default)]
pub struct Counts {
    /// Conflicts left after questions 1, 2 and 3.
    pub left: [usize; 3],
}

#[derive(Default)]
pub struct Solver {
    pub counts: Counts,
    pub guilty: Vec<(u32, u32)>, // loan, place
    ends: Ends,
    live: Live,
    follow: Follow,
    pub flow: Flow,
    /// Where the loans in `last` start in `flow`.
    starts: Vec<u32>,
    begun: bool,
    /// Loans that question 3 has cleared in this body, and those that it could not.
    cleared: u32,
    failed: u32,
    /// Loans left for question 4, and their conflicts: `kept[first..end]`.
    last: Vec<u32>,
    last_doubt: Vec<(u32, u32)>,
    kept: Vec<u32>,
    /// Conflicts of the loan at hand that are not cleared, in order of place.
    doubt: Vec<u32>,
    seen: Vec<u32>, // regions: the last search that was there
    stamp: u32,
    todo: Vec<u32>,
    /// Variables that the loan at hand may be in.
    pub suspects: Vec<u32>,
}

impl Solver {
    /// Fills `guilty` with the conflicts that are errors.
    pub fn solve(&mut self, log: &Log, rules: Rules) {
        self.guilty.clear();
        self.last.clear();
        self.begun = false;
        let mut begun = false;
        for (i, loan) in log.loans.iter().enumerate() {
            if loan.conflict == NONE || loan.first == NONE && log.loops.is_empty() {
                continue;
            }
            if !std::mem::replace(&mut begun, true) {
                self.ends.begin(log);
            }
            let limit = limit(log, loan);
            if limit == NONE || limit > loan.place && self.ends.all_before(log, loan.region, limit) {
                continue;
            }
            self.left(log, rules, i as u32);
        }
        if !self.last.is_empty() {
            self.by_flow(log);
        }
    }

    /// Makes ready what questions 2 to 4 need. Most bodies never ask them.
    fn begin(&mut self, log: &Log) {
        self.live.begin(log);
        self.follow.begin(log);
        if self.seen.len() < log.regions.len() {
            self.seen.resize(log.regions.len(), 0);
        }
        (self.cleared, self.failed) = (0, 0);
        self.last_doubt.clear();
        self.kept.clear();
    }

    /// A loan that the quick form of question 1 has not cleared.
    #[inline(never)]
    fn left(&mut self, log: &Log, rules: Rules, number: u32) {
        if !std::mem::replace(&mut self.begun, true) {
            self.begin(log);
        }
        let loan = &log.loans[number as usize];
        let end = self.ends.of(log, loan.region);
        // Where it is made a loan is alive. If it lasts to the end of a loop, everything in the loop comes after it.
        let around = log.loop_around(loan.place, |l| l.1 <= end.max(loan.place));
        if loan.first <= end || around.is_some() {
            self.loan(log, rules, number, end.max(loan.place), around);
        }
    }

    /// Question 4 for the loans that are left, with one graph for all of them.
    fn by_flow(&mut self, log: &Log) {
        self.flow.begin(log);
        self.starts.clear();
        for l in &self.last {
            self.starts.push(self.flow.start(log, &mut self.live, &log.loans[*l as usize]));
        }
        for first in (0..self.last.len()).step_by(64) {
            let past = self.last.len().min(first + 64);
            self.flow.pass(self.starts[first..past].iter().copied());
            for i in first..past {
                let (from, to) = self.last_doubt[i];
                let flow = &mut self.flow;
                self.follow.go(
                    log,
                    self.last[i],
                    &self.kept[from as usize..to as usize],
                    false,
                    &mut self.guilty,
                    |b, p| flow.alive_until(log, (i - first) as u32, b, p),
                );
            }
        }
    }

    fn loan(&mut self, log: &Log, rules: Rules, number: u32, end: u32, around: Option<(u32, u32)>) {
        let loan = &log.loans[number as usize];
        let from = around.map_or(loan.place + 1, |l| l.0);
        self.doubt.clear();
        self.doubt
            .extend(list(&log.conflicts, loan.conflict).filter(|c| from <= *c && *c <= end));
        if self.doubt.is_empty() {
            return;
        }
        self.doubt.reverse();
        self.counts.left[0] += self.doubt.len();
        if !self.at_conflict(log, loan) {
            return;
        }
        self.counts.left[1] += self.doubt.len();
        // Where question 3 mostly leaves loans to question 4, it is not worth asking: 4 takes 64 loans at once.
        if rules == Rules::Nll || rules == Rules::Polonius && self.failed <= self.cleared + 3 {
            let old = self.guilty.len();
            let everywhere = self.reached(log, loan.region, 0);
            let live = &mut self.live;
            let suspects = &mut self.suspects;
            let one = rules == Rules::Polonius;
            self.follow.go(log, number, &self.doubt, one, &mut self.guilty, |b, p| {
                if everywhere {
                    log.places(b).1 + 1
                } else {
                    covered(log, live, suspects, b, p)
                }
            });
            if rules == Rules::Nll {
                return;
            }
            if self.guilty.len() == old {
                self.cleared += 1;
                return;
            }
            self.failed += 1;
            self.guilty.truncate(old);
        }
        self.counts.left[2] += self.doubt.len();
        self.last.push(number);
        let from = self.kept.len() as u32;
        self.kept.extend_from_slice(&self.doubt);
        self.last_doubt.push((from, self.kept.len() as u32));
    }

    /// Is anything that may hold the loan alive at one of the conflicts in `doubt`?
    fn at_conflict(&mut self, log: &Log, loan: &Loan) -> bool {
        if self.reached(log, loan.region, self.doubt[0].min(loan.place)) {
            return true;
        }
        for c in &self.doubt {
            let b = log.block_of(*c);
            // A loan that comes back to where it was made counts as alive there: it must only have got so far.
            if *c == loan.place && *c == log.blocks[b as usize].at {
                return true;
            }
            let look = c - (*c == loan.place) as u32;
            let live = &mut self.live;
            if self.suspects.iter().any(|v| live.var_at(log, *v, b, look)) {
                return true;
            }
        }
        false
    }

    /// Fills `suspects` with the variables that a loan in region `r` may get into, without those that lead to nothing
    /// at or after `from`. True if it may get into a region that is alive everywhere.
    fn reached(&mut self, log: &Log, r: u32, from: u32) -> bool {
        self.suspects.clear();
        self.stamp += 1;
        if self.stamp == u32::MAX {
            self.seen.fill(0);
            self.stamp = 1;
        }
        self.todo.clear();
        self.todo.push(r);
        self.seen[r as usize] = self.stamp;
        while let Some(r) = self.todo.pop() {
            let region = &log.regions[r as usize];
            if region.flags & UNIVERSAL as u32 != 0 {
                return true;
            }
            self.suspects
                .extend(region.vars.iter().filter(|v| **v != NONE).chain(log.more_of(region)));
            let mut at = region.rel;
            while at != NONE {
                let x = &log.rels[at as usize];
                at = x.next;
                if self.seen[x.to as usize] != self.stamp && self.ends.known(x.to) >= from {
                    self.seen[x.to as usize] = self.stamp;
                    self.todo.push(x.to);
                }
            }
        }
        self.suspects.sort_unstable();
        self.suspects.dedup();
        false
    }
}

/// If nothing that the loan may get into is used here or later, no conflict comes in time: the first conflict after the
/// loan, or where a loop around it goes back.
#[inline]
fn limit(log: &Log, loan: &Loan) -> u32 {
    if log.loops.is_empty() {
        return loan.first;
    }
    log.innermost_loop(loan.place)
        .map_or(loan.first, |l| loan.first.min(log.loops[l].1))
}

/// The places in a linked list, last first.
pub fn list(links: &[Link], first: u32) -> impl Iterator<Item = u32> + '_ {
    let mut at = first;
    std::iter::from_fn(move || {
        let x = links.get(at as usize)?;
        at = x.next;
        Some(x.place)
    })
}

/// The first place in block `b` from `p` on at which none of the variables is alive. The one that lasts longest is put
/// first: it is likely to be alive in the next block as well, and then the others need not be asked.
fn covered(log: &Log, live: &mut Live, vars: &mut [u32], b: u32, mut p: u32) -> u32 {
    let last = log.places(b).1;
    loop {
        let old = p;
        for i in 0..vars.len() {
            if let Some(x) = live.var(log, vars[i], b, p) {
                p = x.1 + 1;
                if p > last {
                    vars.swap(0, i);
                    return p;
                }
            }
        }
        if p == old {
            return p;
        }
    }
}
