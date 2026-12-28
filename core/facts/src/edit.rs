//! The edit: everything is the caller's own. Whoever may depend on a change is marked before anything is made.
use crate::{
    close::Counts,
    fact::{Fact, Table},
    ids::*,
    readers::Readers,
    reasons::Life,
    round::{Finished, Panicked},
    state::Stage,
    trial::{Mistake, Trial},
    Keeping, Map, Set, World,
};
use derust_holding::Holds;
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Options {
    pub threads: usize,
    /// The calling thread alone brings fewer facts than this up to date.
    pub alone_below: usize,
    /// For each thread, as facts ask for facts in some depth. Only what is touched is real.
    pub stack: usize,
    pub trial: Trial,
}
impl Default for Options {
    fn default() -> Self {
        Options { threads: 1, alone_below: 64, stack: 512 << 20, trial: Trial::default() }
    }
}

pub struct Facts<W: World> {
    pub(crate) options: Options,
    pub(crate) table: Table<W>,
    /// What has to be brought up to date even if nobody asks for it, and some that are clean again. Some are gone, and
    /// others may have their numbers by now: these cost a look.
    pub(crate) due: Vec<FactHint>,
    pub(crate) with_errors: Set<FactId>,
    /// Forgotten facts, whose numbers wait until no old result is left.
    pub(crate) forgotten: Vec<FactId>,
    pub(crate) edits: Option<Edits<W>>,
}
/// What only edits need.
pub(crate) struct Edits<W: World> {
    pub readers: Readers,
    pub roots: Map<W::Key, FactId>,
    pub root_facts: Set<FactId>,
    /// Of all facts that roots keep.
    pub lives: Map<FactId, Life>,
    /// Some of them that may have lost their reason to live.
    pub suspects: Set<FactId>,
}
impl<W: World> Default for Edits<W> {
    fn default() -> Self {
        Edits {
            readers: Readers::default(),
            roots: Map::default(),
            root_facts: Set::default(),
            lives: Map::default(),
            suspects: Set::default(),
        }
    }
}

impl<W: World> Facts<W> {
    pub fn new(options: Options) -> Self {
        Facts {
            options,
            table: Table::new(),
            due: vec![],
            with_errors: Set::default(),
            forgotten: vec![],
            edits: None,
        }
    }
    pub fn options(&self) -> Options {
        self.options
    }

    // ---- what is there
    pub fn value(&self, id: FactId) -> Option<&W::Value> {
        Some(&self.table.get(id)?.made()?.value)
    }
    pub fn key(&self, id: FactId) -> Option<&W::Key> {
        Some(&self.table.get(id)?.key)
    }
    pub fn find(&self, key: &W::Key) -> Option<FactId> {
        self.table.find(key)
    }
    /// The number for this key, and a new fact if there is none. Before the first edit, for the roots.
    pub fn find_or_add(&self, key: &W::Key) -> FactId {
        self.table.find_or_add(key).0
    }
    pub fn iter(&self) -> impl Iterator<Item = (FactId, &W::Key, Option<&W::Value>)> {
        self.table
            .iter()
            .map(|(id, fact)| (id, &fact.key, fact.made().map(|m| &m.value)))
    }
    /// The facts whose values have errors.
    pub fn with_errors(&self) -> impl Iterator<Item = FactId> + '_ {
        self.with_errors.iter().copied()
    }
    pub fn len(&self) -> usize {
        self.table.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// All that the facts hold of what the world counts, as often as they do: for a world that counts anew, to see
    /// whether its counts are right.
    pub fn each_held(&self, found: &mut dyn FnMut(W::Shared)) {
        for (_, fact) in self.table.iter() {
            if W::keeping(&fact.key) == Keeping::Roots {
                fact.key.each_held(found);
            }
            if let Some(made) = fact.made() {
                made.value.each_held(&mut |held| match held {
                    Held::Shared(shared) => found(shared),
                    Held::Fact(_) => {}
                });
            }
        }
    }
    /// How many reads are written down.
    pub fn read_count(&self) -> usize {
        self.table
            .iter()
            .filter_map(|(_, fact)| fact.made())
            .map(|made| made.reads.len())
            .sum()
    }
    /// Was `begin_edits` called?
    pub fn has_edits(&self) -> bool {
        self.edits.is_some()
    }

    // ---- what the edit changes
    /// A new fact of an owner. It is made in the next build if `make` is told too. Several threads may add at once.
    pub fn add(&self, key: W::Key) -> FactId {
        debug_assert_eq!(W::keeping(&key), Keeping::Owner);
        self.table.add(key)
    }
    /// These have to be made in the next build, whether somebody asks for them or not. It goes by their order.
    pub fn make(&mut self, facts: impl IntoIterator<Item = FactId>) {
        self.due.extend(facts.into_iter().map(FactId::hint));
    }
    /// The text of this one changed.
    pub fn make_again(&mut self, id: FactId) -> usize {
        let Some(fact) = self.table.get_mut(id) else {
            return 0;
        };
        *fact.must.get_mut() = true;
        self.mark(id, When::Edit)
    }
    /// A question to the world may have another answer: whoever asked it must work again. How many were marked.
    pub fn changed(&mut self, question: Question) -> usize {
        self.tell_readers(question.into(), When::Edit)
    }
    /// The owner of this fact is gone. The fact gives up what it holds at once; its number waits.
    pub fn forget(&mut self, world: &mut W, id: FactId) -> usize {
        self.forget_when(world, id, When::Edit)
    }
    fn forget_when(&mut self, world: &mut W, id: FactId, when: When) -> usize {
        let marked = self.tell_readers(id.into(), when);
        self.with_errors.remove(&id);
        let fact = self.table.fact(id);
        let made = fact.take_made();
        fact.state.set(Stage::Forgotten);
        if let Some(made) = made
            && self.edits.is_some()
        {
            self.let_go(world, id, &made);
        }
        self.forgotten.push(id);
        marked
    }

    /// Something else must work again: whoever read this.
    pub(crate) fn tell_readers(&mut self, read: Read, when: When) -> usize {
        let readers: Vec<FactId> = match &self.edits {
            Some(edits) => {
                let readers = edits.readers.of(read.hint());
                readers.filter_map(|reader| self.table.hinted(reader)).collect()
            }
            None => return 0,
        };
        let mut marked = 0;
        for id in readers {
            let Some(fact) = self.table.get_mut(id) else {
                continue;
            };
            if let Some(made) = fact.new.get() {
                // It was made in this build, before the world changed. It cannot have asked for this: the hint is
                // stale.
                assert!(!made.reads.contains(&read), "{:?} has read in this build what changed after it", fact.key);
                continue;
            }
            *fact.must.get_mut() = true;
            marked += self.mark(id, when);
        }
        marked
    }
    /// Whoever read something that is not clean is not clean.
    fn mark(&mut self, id: FactId, when: When) -> usize {
        let Some(edits) = &self.edits else {
            return 0;
        };
        let mut marked = 0;
        let mut todo = vec![id];
        while let Some(id) = todo.pop() {
            let Some(fact) = self.table.get_mut(id) else {
                continue;
            };
            if fact.state.load() != Stage::Clean || fact.new.get().is_some() {
                continue;
            }
            fact.state.set(Stage::Marked);
            marked += 1;
            // What only its readers keep is brought up to date when somebody asks. But not once a round has begun: a
            // result of that round may have read this one, and the readers don't show it yet.
            let is_between = when == When::BetweenRounds && !self.options.trial.has(Mistake::MarksWait);
            if is_between || W::keeping(&fact.key) != Keeping::Readers {
                self.due.push(id.hint());
            }
            let readers = edits.readers.of(Read::from(id).hint());
            todo.extend(readers.filter_map(|reader| self.table.hinted(reader)));
        }
        marked
    }

    /// Now the facts are brought up to date. `limit`: cancel after so many were made.
    pub fn build(&mut self, limit: Option<usize>) -> Build<'_, W> {
        Build {
            left: limit.map(|limit| AtomicI64::new(limit as i64)),
            facts: self,
            finished: vec![],
            counts: Counts::default(),
            panics: vec![],
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum When {
    Edit,
    BetweenRounds,
}

/// A build that goes on. `finish` has to end it, also if it was cancelled.
#[must_use = "a build has to be finished"]
pub struct Build<'f, W: World> {
    pub(crate) facts: &'f mut Facts<W>,
    /// How many facts may still be made. All threads touch it, so it is only there if there is a limit.
    pub(crate) left: Option<AtomicI64>,
    pub(crate) finished: Vec<Finished<W>>,
    pub(crate) counts: Counts,
    pub(crate) panics: Vec<Panicked>,
}
impl<W: World> Build<'_, W> {
    pub fn facts(&self) -> &Facts<W> {
        self.facts
    }
    /// What has to be brought up to date, whoever asks.
    pub fn due(&self) -> impl Iterator<Item = (FactId, &W::Key)> {
        let due = |hint: &FactHint| {
            let id = self.facts.table.hinted(*hint)?;
            let fact: &Fact<W> = self.facts.table.get(id)?;
            fact.state.load().is_due().then_some((id, &fact.key))
        };
        self.facts.due.iter().filter_map(due)
    }
    /// Between two rounds: this build ends here. What is due stays so.
    pub fn cancel(&mut self) {
        self.left = Some(AtomicI64::new(0));
    }
    pub fn is_cancelled(&self) -> bool {
        self.left.as_ref().is_some_and(|left| left.load(Relaxed) <= 0)
    }
    /// Brings these facts up to date, and all that they ask for. Gives those that were made. Whoever could read in it
    /// what a later round changes must wait for that round.
    ///
    /// If the making of a fact panics, the round ends, and so does the build, as if it had been cancelled: see
    /// `Ended::panics`.
    pub fn round(&mut self, world: &W, list: Vec<FactId>) -> Vec<FactId> {
        if list.is_empty() || self.is_cancelled() {
            return vec![];
        }
        let round = self.finished.last().map_or(0, |last| last.round + 1);
        let (mut finished, panics) = self.facts.round(world, list, self.left.as_ref());
        if !panics.is_empty() {
            self.panics.extend(panics);
            self.cancel();
        }
        finished.iter_mut().for_each(|thread| thread.round = round);
        let made = finished.iter().flat_map(|f| f.made.iter().copied()).collect();
        self.finished.extend(finished);
        made
    }
    /// Between two rounds: a new fact of an owner, which is due from now on. What was made shows that it is needed.
    pub fn add(&mut self, key: W::Key) -> FactId {
        let id = self.facts.add(key);
        self.facts.due.push(id.hint());
        id
    }
    /// Between two rounds: the owner of this fact does not need it any more. It cannot be one of this build.
    pub fn forget(&mut self, world: &mut W, id: FactId) {
        self.counts.marked += self.facts.forget_when(world, id, When::BetweenRounds);
    }
    /// Between two rounds: the world has changed, and this question may have another answer.
    pub fn changed(&mut self, question: Question) {
        self.counts.marked += self.facts.tell_readers(question.into(), When::BetweenRounds);
    }
}
