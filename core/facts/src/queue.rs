//! Work for many threads: a list, and what turns up on the way.
use crate::ids::FactId;
use std::{
    ops::Range,
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Condvar, Mutex,
    },
};

/// Neighbours in the list go to one thread, so many at most, as they mostly need the same. Given out one by one, the
/// threads would run into each other all the time.
const LONGEST_RUN: usize = 32;

pub(crate) struct Queue {
    list: Vec<FactId>,
    next: AtomicUsize,
    run: usize,
    threads: usize,
    /// How many threads have nothing to do. It changes only under the lock of `shared`.
    idle: AtomicUsize,
    /// What turned up and was given away for those who are idle.
    shared: Mutex<Vec<FactId>>,
    wake: Condvar,
}
/// What one thread has before it.
#[derive(Default)]
pub(crate) struct Mine {
    range: Range<usize>,
    found: Vec<FactId>,
}
impl Mine {
    pub fn push(&mut self, fact: FactId) {
        self.found.push(fact);
    }
}
impl Queue {
    pub fn new(list: Vec<FactId>, threads: usize) -> Self {
        let run = (list.len() / (threads * 32)).clamp(1, LONGEST_RUN);
        Queue {
            list,
            next: AtomicUsize::new(0),
            run,
            threads,
            idle: AtomicUsize::new(0),
            shared: Mutex::default(),
            wake: Condvar::new(),
        }
    }
    /// `None`: all is done, by everybody.
    pub fn pop(&self, mine: &mut Mine) -> Option<FactId> {
        if mine.found.len() > 1 && self.idle.load(Relaxed) > 0 {
            let half = mine.found.len() / 2;
            self.shared.lock().unwrap().extend(mine.found.drain(..half));
            self.wake.notify_all();
        }
        if let Some(fact) = mine.found.pop() {
            return Some(fact);
        }
        if mine.range.is_empty() && self.next.load(Relaxed) < self.list.len() {
            let from = self.next.fetch_add(self.run, Relaxed).min(self.list.len());
            mine.range = from..(from + self.run).min(self.list.len());
        }
        match mine.range.next() {
            Some(at) => Some(self.list[at]),
            None => self.wait(mine),
        }
    }
    fn wait(&self, mine: &mut Mine) -> Option<FactId> {
        let mut shared = self.shared.lock().unwrap();
        // Who is idle has nothing left, so if all are, nothing is left at all.
        self.idle.fetch_add(1, Relaxed);
        loop {
            if !shared.is_empty() {
                self.idle.fetch_sub(1, Relaxed);
                let from = shared.len() - shared.len().div_ceil(self.threads);
                mine.found.extend(shared.drain(from..));
                return mine.found.pop();
            }
            if self.idle.load(Relaxed) == self.threads {
                self.wake.notify_all();
                return None;
            }
            shared = self.wake.wait(shared).unwrap();
        }
    }
}
