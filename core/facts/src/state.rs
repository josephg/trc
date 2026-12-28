//! How far a fact is. A claim costs one compare-and-swap.
use std::sync::atomic::{
    AtomicU32,
    Ordering::{Acquire, Relaxed, SeqCst},
};

/// One of the threads of a round.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Worker(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Stage {
    /// It was never made.
    New,
    /// Something that it read may have changed.
    Marked,
    Clean,
    /// Its owner has forgotten it, and the number waits.
    Forgotten,
    /// Being made, or looked at, by this thread.
    Busy(Worker),
}

const BUSY: u32 = 1 << 31;
/// Somebody sleeps until it is finished. Only together with `BUSY`.
const AWAITED: u32 = 1 << 30;

impl Stage {
    fn packed(self) -> u32 {
        match self {
            Stage::New => 0,
            Stage::Marked => 1,
            Stage::Clean => 2,
            Stage::Forgotten => 3,
            Stage::Busy(worker) => BUSY | worker.0,
        }
    }
    fn unpacked(bits: u32) -> Stage {
        match bits {
            0 => Stage::New,
            1 => Stage::Marked,
            2 => Stage::Clean,
            3 => Stage::Forgotten,
            _ => Stage::Busy(Worker(bits & !(BUSY | AWAITED))),
        }
    }
    /// Has it to be made or looked at?
    pub fn is_due(self) -> bool {
        matches!(self, Stage::New | Stage::Marked)
    }
}

pub(crate) struct State(AtomicU32);
impl State {
    pub fn new() -> State {
        State(AtomicU32::new(Stage::New.packed()))
    }
    #[inline]
    pub fn load(&self) -> Stage {
        Stage::unpacked(self.0.load(Acquire))
    }
    pub fn load_strictly(&self) -> Stage {
        Stage::unpacked(self.0.load(SeqCst))
    }
    pub fn set(&mut self, stage: Stage) {
        *self.0.get_mut() = stage.packed();
    }
    /// Takes it from `was` for this thread, if nobody was faster.
    pub fn claim(&self, was: Stage, worker: Worker) -> bool {
        self.0
            .compare_exchange(was.packed(), Stage::Busy(worker).packed(), SeqCst, Relaxed)
            .is_ok()
    }
    /// Asks whoever is busy with it to wake those who sleep. Who that is, or `None` if nobody is any more.
    pub fn ask_to_wake(&self) -> Option<Worker> {
        let was = self
            .0
            .try_update(SeqCst, SeqCst, |bits| (bits & BUSY != 0).then_some(bits | AWAITED));
        match Stage::unpacked(was.ok()?) {
            Stage::Busy(worker) => Some(worker),
            _ => None,
        }
    }
    /// The thread that has claimed it is done. Does somebody sleep for it?
    pub fn finish(&self, stage: Stage) -> bool {
        self.0.swap(stage.packed(), SeqCst) & AWAITED != 0
    }
}
