//! Waiting for a fact that another thread makes, and finding out when two wait for each other.
use crate::{
    ids::FactId,
    state::{Stage, State, Worker},
};
use std::sync::{Condvar, Mutex};

/// Most facts take a few microseconds. To fall asleep and be woken takes longer, so one looks this often first.
const LOOKS: usize = 300;

/// The lock is for sleeping only.
pub(crate) struct Waits {
    /// What each thread sleeps for.
    on: Mutex<Vec<Option<FactId>>>,
    wake: Condvar,
}
/// How waiting has ended.
#[derive(PartialEq, Eq)]
pub(crate) enum Waited {
    Finished,
    /// Whoever makes it waits, in the end, for us.
    Ring,
}
impl Waits {
    pub fn new(threads: usize) -> Self {
        Waits { on: Mutex::new(vec![None; threads]), wake: Condvar::new() }
    }
    /// Waits until nobody is busy with `fact` any more.
    pub fn wait<'s>(&self, me: Worker, fact: FactId, state: impl Fn(FactId) -> &'s State) -> Waited {
        for _ in 0..LOOKS {
            if !matches!(state(fact).load(), Stage::Busy(_)) {
                return Waited::Finished;
            }
            std::hint::spin_loop();
        }
        let mut on = self.on.lock().unwrap();
        on[me.0 as usize] = Some(fact);
        let waited = loop {
            // Asked under the lock, so whoever finishes it comes to wake us after we have fallen asleep.
            let Some(maker) = state(fact).ask_to_wake() else {
                break Waited::Finished;
            };
            if leads_to(me, maker, &on, &state) {
                break Waited::Ring;
            }
            on = self.wake.wait(on).unwrap();
        };
        on[me.0 as usize] = None;
        waited
    }
    /// The thread that was busy with it is done. Wakes those who sleep for it.
    pub fn finish(&self, state: &State, stage: Stage) {
        if state.finish(stage) {
            drop(self.on.lock().unwrap());
            self.wake.notify_all();
        }
    }
}
/// Does `other` wait for `me`, or for somebody who does?
fn leads_to<'s>(me: Worker, mut other: Worker, on: &[Option<FactId>], state: &impl Fn(FactId) -> &'s State) -> bool {
    while other != me {
        let Some(fact) = on[other.0 as usize] else {
            return false;
        };
        let Stage::Busy(next) = state(fact).load_strictly() else {
            return false;
        };
        other = next;
    }
    true
}
