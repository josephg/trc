//! The way of a loan through the body: is it alive all the way from where it is made to a conflict?
use super::{list, log::*};

#[derive(Default)]
pub struct Follow {
    walk: Vec<(u32, u32)>, // block, from
    seen: Vec<u32>,        // of each block: the last walk that was there
    stamp: u32,
    kills: Vec<u32>,
}

impl Follow {
    pub fn begin(&mut self, log: &Log) {
        if self.seen.len() < log.blocks.len() {
            self.seen.resize(log.blocks.len(), 0);
        }
        if self.stamp > u32::MAX / 2 {
            self.seen.fill(0);
            self.stamp = 0;
        }
    }

    /// From the loan as long as it is alive and not killed: adds the conflicts in `doubt` that it meets to `guilty`.
    /// `dead(block, from)`: the first place from there on where it is not alive. `one`: one conflict is enough.
    pub fn go(
        &mut self,
        log: &Log,
        number: u32,
        doubt: &[u32],
        one: bool,
        guilty: &mut Vec<(u32, u32)>,
        mut dead: impl FnMut(u32, u32) -> u32,
    ) {
        let loan = &log.loans[number as usize];
        let start = loan.place;
        let old = guilty.len();
        self.kills.clear();
        self.kills.extend(list(&log.kills, loan.kill));
        self.kills.reverse();
        self.stamp += 1;
        self.walk.clear();
        self.walk.push((log.block_of(start), start));
        let mut begin = true;
        while let Some((b, from)) = self.walk.pop() {
            if !begin && std::mem::replace(&mut self.seen[b as usize], self.stamp) == self.stamp {
                continue;
            }
            let past = log.places(b).1 + 1;
            // Conflicts at its own place are for those who come back.
            let first = from + begin as u32;
            begin = false;
            // It need not be alive after it is killed.
            let killed = self
                .kills
                .get(self.kills.partition_point(|k| *k < from))
                .copied()
                .filter(|k| *k < past);
            let mut end = first;
            while end < past && killed.is_none_or(|k| end <= k) {
                let next = if end == start { end + 1 } else { dead(b, end).min(past) };
                if next == end {
                    break;
                }
                end = next;
            }
            let killed = killed.filter(|k| *k < end);
            let to = killed.map_or(end, |k| k + 1);
            let i = doubt.partition_point(|d| *d < first);
            guilty.extend(doubt[i..].iter().take_while(|d| **d < to).map(|d| (number, *d)));
            if one && guilty.len() > old {
                return;
            }
            if killed.is_none() && end >= past {
                // What comes next in the body is looked at first: conflicts are mostly near.
                self.walk
                    .extend(log.succ_of(b).iter().rev().map(|y| (*y, log.blocks[*y as usize].at)));
            }
        }
        // The first block may have been seen twice.
        guilty[old..].sort_unstable();
        let mut kept = old;
        for i in old..guilty.len() {
            if i == old || guilty[i] != guilty[kept - 1] {
                guilty[kept] = guilty[i];
                kept += 1;
            }
        }
        guilty.truncate(kept);
    }
}
