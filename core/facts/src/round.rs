//! A round of a build: everything is lent, and many threads work.
use crate::{
    fact::{Fact, Made},
    ids::*,
    queue::{Mine, Queue},
    state::{Stage, Worker},
    trial::Mistake,
    waits::{Waited, Waits},
    Facts, World,
};
use std::{
    any::Any,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        atomic::{
            AtomicBool, AtomicI64,
            Ordering::{Acquire, Relaxed, Release},
        },
        Mutex,
    },
};

/// The build was cancelled. Whoever gets it hands it on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stopped;

/// What one thread has done in a round.
pub(crate) struct Finished<W: World> {
    /// Which round of the build it was.
    pub round: u32,
    pub made: Vec<FactId>,
    /// Those that came out as before.
    pub same: usize,
    /// Marked ones for which nothing that they read had changed.
    pub kept: Vec<FactId>,
    /// Facts that are new, found by a key.
    pub born: Vec<FactId>,
    pub with_errors: Vec<FactId>,
    pub notes: W::Notes,
    mine: Mine,
    /// Of all facts that this thread is making, the innermost last. One buffer, so that no list has to grow.
    reads: Vec<Read>,
}
impl<W: World> Default for Finished<W> {
    fn default() -> Self {
        Finished {
            round: 0,
            made: vec![],
            same: 0,
            kept: vec![],
            born: vec![],
            with_errors: vec![],
            notes: W::Notes::default(),
            mine: Mine::default(),
            reads: vec![],
        }
    }
}
/// How bringing up to date has ended.
#[derive(PartialEq, Eq)]
enum Settled {
    Clean,
    /// It is being made by those who wait for us.
    Ring,
}

/// It borrows everything, so nothing of it can outlive the round.
struct Round<'b, W: World> {
    facts: &'b Facts<W>,
    world: &'b W,
    queue: Queue,
    waits: Waits,
    left: Option<&'b AtomicI64>,
    panics: Mutex<Vec<Panicked>>,
    has_panicked: AtomicBool,
}
/// The making of a fact has panicked.
#[derive(Debug)]
pub struct Panicked {
    pub fact: FactId,
    /// As `catch_unwind` gives it.
    pub with: Box<dyn Any + Send>,
}
impl<W: World> Facts<W> {
    pub(crate) fn round(
        &self,
        world: &W,
        list: Vec<FactId>,
        left: Option<&AtomicI64>,
    ) -> (Vec<Finished<W>>, Vec<Panicked>) {
        let threads = if list.len() < self.options.alone_below {
            1
        } else {
            self.options.threads
        };
        let round = Round {
            facts: self,
            world,
            queue: Queue::new(list, threads),
            waits: Waits::new(threads),
            left,
            panics: Mutex::default(),
            has_panicked: AtomicBool::new(false),
        };
        if threads == 1 {
            let finished = round.work(Worker(0));
            return (vec![finished], round.panics.into_inner().unwrap());
        }
        let all = Mutex::default();
        std::thread::scope(|scope| {
            for thread in 0..threads as u32 {
                let (round, all) = (&round, &all);
                let work = move || {
                    let finished = round.work(Worker(thread));
                    let mut all: std::sync::MutexGuard<Vec<_>> = all.lock().unwrap();
                    all.push(finished);
                };
                let builder = std::thread::Builder::new().stack_size(self.options.stack);
                builder.spawn_scoped(scope, work).expect("no thread could be started");
            }
        });
        (all.into_inner().unwrap(), round.panics.into_inner().unwrap())
    }
}
impl<'b, W: World> Round<'b, W> {
    fn work(&self, worker: Worker) -> Finished<W> {
        let mut me = Finished::default();
        while let Some(fact) = self.queue.pop(&mut me.mine) {
            // A cancelled build goes through the rest of the list, but makes nothing any more.
            let _ = self.settle(fact, worker, &mut me);
        }
        me
    }
    /// Brings one fact up to date.
    fn settle(&self, id: FactId, worker: Worker, me: &mut Finished<W>) -> Result<Settled, Stopped> {
        let Some(fact) = self.facts.table.get(id) else {
            return Ok(Settled::Clean);
        };
        loop {
            let stage = fact.state.load();
            match stage {
                Stage::Clean => return Ok(Settled::Clean),
                Stage::Busy(other) if other == worker => return Ok(Settled::Ring),
                Stage::Busy(_) => {
                    let state = |id| &self.facts.table.get(id).unwrap().state;
                    if self.waits.wait(worker, id, state) == Waited::Ring {
                        return Ok(Settled::Ring);
                    }
                }
                Stage::Forgotten => panic!("{:?} was forgotten, and somebody still asks for it", fact.key),
                Stage::New | Stage::Marked => {
                    if fact.state.claim(stage, worker) {
                        self.facts.options.trial.shake(id, worker);
                        let from = me.reads.len();
                        let result = self.bring_safely(id, fact, stage, worker, me);
                        me.reads.truncate(from);
                        let now = if result.is_ok() { Stage::Clean } else { stage };
                        self.waits.finish(&fact.state, now);
                        return result.map(|()| Settled::Clean);
                    }
                }
            }
        }
    }
    /// `bring`. If it panics the others hear of it and stop, and whoever waits for this fact finds it as it was.
    fn bring_safely(
        &self,
        id: FactId,
        fact: &'b Fact<W>,
        was: Stage,
        worker: Worker,
        me: &mut Finished<W>,
    ) -> Result<(), Stopped> {
        // What this thread has noted so far stays true, and `bring` enters the fact itself as its last act.
        let result = catch_unwind(AssertUnwindSafe(|| self.bring(id, fact, was, worker, me)));
        result.unwrap_or_else(|with| {
            self.has_panicked.store(true, Relaxed);
            self.panics.lock().unwrap().push(Panicked { fact: id, with });
            Err(Stopped)
        })
    }
    /// Looks whether the old result still holds, and makes the fact again if not.
    fn bring(
        &self,
        id: FactId,
        fact: &'b Fact<W>,
        was: Stage,
        worker: Worker,
        me: &mut Finished<W>,
    ) -> Result<(), Stopped> {
        if was == Stage::Marked && self.still_holds(fact, worker, me)? {
            me.kept.push(id);
            return Ok(());
        }
        if self.has_panicked.load(Relaxed) {
            return Err(Stopped);
        }
        if let Some(left) = self.left
            && left.fetch_sub(1, Relaxed) <= 0
        {
            left.store(0, Relaxed);
            return Err(Stopped);
        }
        let from = me.reads.len();
        let mut ask = Asker { round: self, me, worker, fact: id, seen: [None; SEEN], saw_ring: false };
        let value = self.world.make(&fact.key, &mut ask)?;
        let made = Made { value, saw_ring: ask.saw_ring, reads: me.reads[from..].into() };
        let has_errors = W::has_errors(&made.value);
        let mut is_same = false;
        if let Some(old) = &fact.old {
            if !W::is_same(&old.value, &made.value) {
                // Before this one counts as clean.
                self.tell_readers(id);
            } else {
                is_same = !old.saw_ring && !made.saw_ring;
            }
        }
        fact.must.store(false, Release);
        assert!(fact.new.set(Box::new(made)).is_ok(), "{:?} was made twice in one build", fact.key);
        me.made.push(id);
        me.with_errors.extend(has_errors.then_some(id));
        me.same += usize::from(is_same);
        Ok(())
    }
    /// Has nothing changed that it read? It looks in the order in which it asked: a later question may only make sense
    /// if the earlier answers still hold.
    fn still_holds(&self, fact: &Fact<W>, worker: Worker, me: &mut Finished<W>) -> Result<bool, Stopped> {
        if fact.must.load(Acquire) {
            return Ok(false);
        }
        let old = fact.old.as_ref().expect("a marked fact has a result");
        for id in old.reads.iter().filter_map(|read| read.fact()) {
            if self.settle(id, worker, me)? == Settled::Ring || fact.must.load(Acquire) {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn tell_readers(&self, id: FactId) {
        let Some(edits) = &self.facts.edits else {
            return;
        };
        if self.facts.options.trial.has(Mistake::ReadersNotTold) {
            return;
        }
        for reader in edits.readers.of(Read::from(id).hint()) {
            if let Some(reader) = self.facts.table.hinted(reader).and_then(|id| self.facts.table.get(id))
                && reader.state.load() != Stage::Clean
            {
                reader.must.store(true, Release);
            }
        }
    }
}

/// How many reads an asker remembers, so as not to write them down twice. It forgets, and a repetition that slips
/// through costs four bytes.
const SEEN: usize = 64;

/// The only way from the making of a fact to all other facts and to what may change: whatever it hands out is written
/// down.
pub struct Asker<'r, 'b, W: World> {
    round: &'r Round<'b, W>,
    me: &'r mut Finished<W>,
    worker: Worker,
    /// The one that is being made.
    fact: FactId,
    seen: [Option<Read>; SEEN],
    saw_ring: bool,
}
impl<'b, W: World> Asker<'_, 'b, W> {
    pub fn world(&self) -> &'b W {
        self.round.world
    }
    pub fn facts(&self) -> &'b Facts<W> {
        self.round.facts
    }
    /// For what this thread found first.
    pub fn notes(&mut self) -> &mut W::Notes {
        &mut self.me.notes
    }
    /// The answer to this question goes into the fact. "Nothing found" is an answer too.
    pub fn note(&mut self, question: Question) {
        self.read(question.into());
    }
    #[inline]
    fn read(&mut self, read: Read) {
        let seen = &mut self.seen[read.hint().place(SEEN.ilog2())];
        if *seen != Some(read) {
            *seen = Some(read);
            self.me.reads.push(read);
        }
    }
    /// What a fact comes to. `None`: it is being made by those who wait for this one. A ring.
    pub fn get(&mut self, id: FactId) -> Result<Option<&'b W::Value>, Stopped> {
        self.read(id.into());
        match self.round.settle(id, self.worker, self.me)? {
            Settled::Ring => {
                self.saw_ring = true;
                Ok(None)
            }
            Settled::Clean => Ok(Some(self.round.facts.value(id).expect("a fact that is gone"))),
        }
    }
    /// The same for a fact that is found by its key, and there from now on.
    pub fn get_by_key(&mut self, key: &W::Key) -> Result<Option<&'b W::Value>, Stopped> {
        let (id, is_new) = self.round.facts.table.find_or_add(key);
        if is_new {
            self.me.born.push(id);
        }
        self.get(id)
    }
    /// The value of a fact if it is clean already. Nobody waits here, so no ring can come of it.
    pub fn get_if_clean(&mut self, key: &W::Key) -> Option<&'b W::Value> {
        let facts = self.round.facts;
        let id = facts.table.find(key).filter(|id| *id != self.fact)?;
        if facts.table.stage(id)? != Stage::Clean {
            return None;
        }
        self.read(id.into());
        facts.value(id)
    }
    /// The number of a fact that the one being made leads to (`Held::Fact`). It is made too, but not waited for,
    /// and it is not read.
    pub fn lead_to(&mut self, key: &W::Key) -> FactId {
        let (id, is_new) = self.round.facts.table.find_or_add(key);
        if is_new {
            self.me.born.push(id);
            self.me.mine.push(id);
        }
        id
    }
}
