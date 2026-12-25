//! Question 1: until where is anything used that a loan may get into?
//!  Nearly always it is enough to know that all of it is used for the last time before the first conflict: `all_before`
//! looks at each region once for the whole body. Only for the loans that are left `of` finds the last place itself.
use super::log::*;

/// The last place at which a region is used, or may be alive: in a loop until the loop ends, if its variable was there
/// before.
#[inline]
fn last_use(log: &Log, region: &Region) -> u32 {
    if region.flags & UNIVERSAL as u32 != 0 {
        return u32::MAX;
    }
    let mut end = 0;
    for v in region.vars.iter().take_while(|v| **v != NONE).chain(log.more_of(region)) {
        let x = &log.vars[*v as usize];
        let around = log.loop_around(x.last_use, |l| l.0 > x.declared || x.declared == 0);
        end = end.max(around.map_or(x.last_use, |l| l.1));
    }
    end
}

/// A place that nothing may be used at or after, made so that one comparison is enough for most variables.
struct Limit {
    place: u32,
    /// Where the outermost loop around the place begins, or the place: what is used for the last time before this is
    /// not used later either.
    early: u32,
    /// The innermost loop around it, or NONE.
    around: u32,
}

impl Limit {
    fn new(log: &Log, place: u32) -> Limit {
        if log.loops.is_empty() {
            return Limit { place, early: place, around: NONE };
        }
        let around = log.innermost_loop(place).map_or(NONE, |l| l as u32);
        Limit { place, early: log.loop_around(place, |_| true).map_or(place, |l| l.0), around }
    }

    /// Is region `r` out of use before the place?
    #[inline(always)]
    fn after(&self, log: &Log, region: &Region) -> bool {
        let before = |v: u32| {
            let x = &log.vars[v as usize];
            x.last_use < self.early || self.after_loops(log, x)
        };
        region.flags & UNIVERSAL as u32 == 0
            && (region.vars[0] == NONE
                || before(region.vars[0])
                    && (region.vars[1] == NONE || before(region.vars[1]))
                    && log.more_of(region).iter().all(|v| before(*v)))
    }

    /// The same for a variable that a loop may carry on to the place: one that begins after it is declared and before
    /// its last use. Out of line, so that nothing has to be saved for it on the usual way.
    #[cold]
    #[inline(never)]
    fn after_loops(&self, log: &Log, x: &Var) -> bool {
        let mut at = self.around;
        while let Some(l) = log.loops.get(at as usize) {
            if l.0 <= x.last_use && (l.0 > x.declared || x.declared == 0) {
                return false;
            }
            at = log.outer[at as usize];
        }
        x.last_use < self.place
    }
}

#[derive(Clone, Copy, Default)]
struct Node {
    /// Order in which the search came here; not in this body if it is not above `Ends::base`.
    number: u32,
    low: u32,
    /// The last place at which anything is used that is reached from here.
    end: u32,
    done: bool,
}

/// The last use of all that a region may flow into, for each region asked for: strongly connected components after
/// Tarjan, so that a body takes no more than one look at each relation, however many loans it has.
#[derive(Default)]
pub struct Ends {
    nodes: Vec<Node>,
    base: u32,
    count: u32,
    stack: Vec<u32>,
    calls: Vec<(u32, u32)>, // region, next relation
    /// Of each region: the last body in which `all_before` was there.
    seen: Vec<u32>,
    body: u32,
    /// All that is reached from regions seen in this body is used for the last time before this.
    bound: u32,
    /// How often it was forgotten in this body.
    fresh: u32,
    /// Relations where `all_before` has to go on.
    todo: Vec<u32>,
}

impl Ends {
    pub fn begin(&mut self, log: &Log) {
        if self.nodes.len() < log.regions.len() {
            self.nodes.resize(log.regions.len(), Node::default());
            self.seen.resize(log.regions.len(), 0);
        }
        self.forget();
        self.fresh = 0;
        if self.count > u32::MAX / 2 {
            self.nodes.fill(Node::default());
            self.count = 0;
        }
        self.base = self.count;
    }

    fn enter(&mut self, log: &Log, r: u32) {
        let region = &log.regions[r as usize];
        let end = last_use(log, region);
        self.count += 1;
        self.nodes[r as usize] = Node { number: self.count, low: self.count, end, done: false };
        self.stack.push(r);
        self.calls.push((r, region.rel));
        debug_assert!(
            self.stack.len() <= log.regions.len() && self.calls.len() <= log.regions.len(),
            "each region is entered once"
        );
    }

    /// Is all that region `r` may flow into used for the last time before `limit`? If not, `of` has to be asked for the
    /// same region.
    #[inline(never)]
    pub fn all_before(&mut self, log: &Log, r: u32, limit: u32) -> bool {
        // Loans mostly come in the order of their conflicts. Where they do not, it is cheaper to forget what was seen
        // than to ask `of`, if that does not happen again and again.
        if limit < self.bound && self.fresh < 4 {
            self.fresh += 1;
            self.forget();
        }
        let end = Limit::new(log, limit);
        let mut to = r;
        let mut rel = NONE;
        self.todo.clear();
        loop {
            let seen = &mut self.seen[to as usize];
            if *seen != self.body {
                *seen = self.body;
                let region = &log.regions[to as usize];
                if !end.after(log, region) {
                    return false;
                }
                if region.rel != NONE {
                    if rel != NONE {
                        self.todo.push(rel);
                        debug_assert!(self.todo.len() <= log.regions.len(), "once for each region that is new");
                    }
                    rel = region.rel;
                }
            } else if !self.seen_before(to, limit) {
                return false;
            }
            if rel == NONE {
                let Some(next) = self.todo.pop() else { break };
                rel = next;
            }
            let x = &log.rels[rel as usize];
            debug_assert!(x.next == NONE || x.next < rel, "lists of relations go back");
            (to, rel) = (x.to, x.next);
        }
        self.bound = self.bound.max(limit);
        true
    }

    fn forget(&mut self) {
        self.bound = 0;
        self.body += 1;
        if self.body == u32::MAX {
            self.seen.fill(0);
            self.body = 1;
        }
    }

    /// The same for a region that a search was at. False also if it is not known: then `of` finds it out.
    #[inline]
    fn seen_before(&self, r: u32, limit: u32) -> bool {
        limit >= self.bound || {
            let node = &self.nodes[r as usize];
            node.number > self.base && node.end < limit
        }
    }

    /// What `of` has found for a region that the one asked for flows into.
    #[inline]
    pub fn known(&self, r: u32) -> u32 {
        self.nodes[r as usize].end
    }

    /// The last use of all that `r` may flow into.
    pub fn of(&mut self, log: &Log, r: u32) -> u32 {
        let end = self.find(log, r);
        // `all_before` may have stopped on the way: all that it saw is reached from `r`.
        self.bound = self.bound.max(end.saturating_add(1));
        end
    }

    fn find(&mut self, log: &Log, r: u32) -> u32 {
        let node = self.nodes[r as usize];
        if node.number > self.base {
            return node.end;
        }
        self.enter(log, r);
        while let Some((r, rel)) = self.calls.last_mut() {
            let r = *r as usize;
            if *rel != NONE {
                let x = &log.rels[*rel as usize];
                debug_assert!(x.next == NONE || x.next < *rel, "lists of relations go back");
                *rel = x.next;
                let to = self.nodes[x.to as usize];
                if to.number <= self.base {
                    self.enter(log, x.to);
                } else if to.done {
                    self.nodes[r].end = self.nodes[r].end.max(to.end);
                } else {
                    self.nodes[r].low = self.nodes[r].low.min(to.number);
                }
                continue;
            }
            self.calls.pop();
            let node = self.nodes[r];
            if node.low == node.number {
                loop {
                    let x = self.stack.pop().unwrap() as usize;
                    self.nodes[x].end = node.end;
                    self.nodes[x].done = true;
                    if x == r {
                        break;
                    }
                }
            }
            if let Some((parent, _)) = self.calls.last() {
                let parent = &mut self.nodes[*parent as usize];
                parent.low = parent.low.min(node.low);
                parent.end = parent.end.max(node.end);
            }
        }
        self.nodes[r as usize].end
    }
}
