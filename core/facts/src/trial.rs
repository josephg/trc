//! Mistakes that can be planted, to see that the checks in `trial` find them. Without the feature nothing of it is
//! there.
use crate::state::Worker;
use std::hash::{BuildHasher, Hash};

#[cfg_attr(not(feature = "trial"), allow(dead_code))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mistake {
    /// Readers of a fact that came out differently are not told.
    ReadersNotTold,
    /// What a ring said in a cancelled build is kept.
    RingIsKept,
    /// Numbers are used again before all old results are gone.
    NumbersAtOnce,
    /// An instance may keep itself alive.
    KeepsItselfAlive,
    /// What a fact reads that it did not read before is not known to the edits after it.
    NewReadsUnknown,
    /// What is marked between two rounds waits until somebody asks.
    MarksWait,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Trial {
    pub mistake: Option<Mistake>,
    /// Threads step aside at odd moments, so that they meet more often.
    pub shakes: bool,
}
impl Trial {
    #[inline]
    pub(crate) fn has(self, mistake: Mistake) -> bool {
        cfg!(feature = "trial") && self.mistake == Some(mistake)
    }
    /// Before a fact is made.
    #[inline]
    pub(crate) fn shake(self, fact: impl Hash, worker: Worker) {
        if cfg!(feature = "trial") && self.shakes {
            for _ in 0..rustc_hash::FxBuildHasher.hash_one((fact, worker.0)) % 4 {
                std::thread::yield_now();
            }
        }
    }
}
