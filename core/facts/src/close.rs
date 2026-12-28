//! The end of a build: everything is the caller's own again. Counts, readers, and what nobody needs any more.
use crate::{
    edit::Edits,
    fact::Made,
    ids::*,
    round::{Finished, Panicked},
    state::Stage,
    trial::Mistake,
    Build, Facts, Keeping, Map, World,
};
use derust_holding::Holds;

/// What a build did.
#[derive(Clone, Copy, Default, Debug)]
pub struct Counts {
    /// It was not cancelled.
    pub is_complete: bool,
    /// No old result is left, so every number of the world's that was given up can mean something new.
    pub may_reuse_numbers: bool,
    pub made: usize,
    /// Made, and came out as before.
    pub same: usize,
    /// Marked, looked at, and still right.
    pub kept: usize,
    /// Marked between the rounds. What the edit marks it says itself.
    pub marked: usize,
    /// Looked at, to find out what still lives.
    pub walked: usize,
}

/// How a build has ended.
#[must_use = "facts whose making has panicked are named here"]
pub struct Ended {
    pub counts: Counts,
    /// If there are any, the build was not complete. These facts are still due, so the next build makes them again.
    pub panics: Vec<Panicked>,
}
impl Ended {
    /// For who has no better use for a panic than to go on with it.
    pub fn or_panic(mut self) -> Counts {
        match self.panics.pop() {
            Some(panicked) => std::panic::resume_unwind(panicked.with),
            None => self.counts,
        }
    }
}

impl<W: World> Facts<W> {
    /// Counts and readers of everything there is. From now on they are kept up to date. `roots`: all of them, by the
    /// keys of their facts. The world must have counted what it has itself.
    pub fn begin_edits(&mut self, world: &mut W, roots: impl IntoIterator<Item = W::Key>) {
        assert!(self.edits.is_none(), "edits have begun already");
        self.edits = Some(Edits::default());
        for hint in self.table.hints() {
            if let Some(id) = self.table.hinted(hint)
                && W::keeping(&self.table.fact(id).key) == Keeping::Roots
            {
                self.begin_life(world, id);
            }
        }
        for root in roots {
            self.add_root(world, root);
        }
        for hint in self.table.hints() {
            if let Some(id) = self.table.hinted(hint)
                && let Some(made) = self.table.fact(id).new.take()
            {
                self.hold(world, id, &made);
                self.table.fact(id).old = Some(made);
            }
        }
        self.sort_readers();
        self.give_reasons();
        for hint in self.table.hints() {
            if let Some(id) = self.table.hinted(hint) {
                self.sweep(world, id);
            }
        }
    }

    /// Facts at which it all begins, by their keys: some that are no roots any more, and new ones.
    pub fn change_roots(
        &mut self,
        world: &mut W,
        gone: impl IntoIterator<Item = W::Key>,
        new: impl IntoIterator<Item = W::Key>,
    ) {
        for key in gone {
            let edits = self.edits.as_mut().expect("roots change once there are edits");
            let Some(id) = edits.roots.remove(&key) else {
                continue;
            };
            edits.root_facts.remove(&id);
            edits.suspects.insert(id);
            self.table.fact(id).uses -= 1;
        }
        for key in new {
            self.add_root(world, key);
        }
        self.free_dead(world);
    }
    fn add_root(&mut self, world: &mut W, key: W::Key) {
        debug_assert_eq!(W::keeping(&key), Keeping::Roots);
        if self.edits.as_ref().unwrap().roots.contains_key(&key) {
            return;
        }
        let (id, is_new) = self.table.find_or_add(&key);
        if is_new {
            self.due.push(id.hint());
            self.begin_life(world, id);
        }
        self.table.fact(id).uses += 1;
        let edits = self.edits.as_mut().unwrap();
        if let Some(life) = edits.lives.get_mut(&id) {
            life.reason = None;
        }
        edits.roots.insert(key, id);
        edits.root_facts.insert(id);
    }

    fn sort_readers(&mut self) {
        let each = |f: &mut dyn FnMut(ReadHint, FactHint)| {
            for (id, fact) in self.table.iter() {
                let reads = fact.made().into_iter().flat_map(|made| &made.reads);
                reads.for_each(|read| f(read.hint(), id.hint()));
            }
        };
        let readers = &mut self.edits.as_mut().unwrap().readers;
        let about = match readers.len() {
            0 => self
                .table
                .iter()
                .filter_map(|(_, fact)| fact.made())
                .map(|made| made.reads.len())
                .sum(),
            len => len,
        };
        readers.sort_anew(about, each);
    }

    // ---- counts
    fn hold(&mut self, world: &mut W, id: FactId, made: &Made<W>) {
        for read in made.reads.iter().filter_map(|read| read.fact()) {
            self.table.fact(read).uses += 1;
        }
        made.value.each_held(&mut |held| match held {
            Held::Shared(shared) => world.hold(shared),
            Held::Fact(callee) => self.add_call(id, callee),
        });
    }
    pub(crate) fn let_go(&mut self, world: &mut W, id: FactId, made: &Made<W>) {
        for read in made.reads.iter().filter_map(|read| read.fact()) {
            if let Some(fact) = self.table.get_mut(read) {
                fact.uses -= 1;
                if fact.uses == 0 {
                    self.sweep(world, read);
                }
            }
        }
        made.value.each_held(&mut |held| match held {
            Held::Shared(shared) => world.release(shared),
            Held::Fact(callee) => self.remove_call(id, callee),
        });
    }
    /// Frees a fact that its readers keep, if there are none.
    fn sweep(&mut self, world: &mut W, id: FactId) {
        let is_unused = |fact: &crate::fact::Fact<W>| fact.uses == 0 && W::keeping(&fact.key) == Keeping::Readers;
        if self.table.get(id).is_some_and(is_unused) {
            self.free(world, id);
        }
    }
    /// Frees a fact that is found by its key.
    pub(crate) fn free(&mut self, world: &mut W, id: FactId) {
        let mut fact = self.table.take_keyed(id).expect("a fact that is gone");
        self.with_errors.remove(&id);
        if let Some(made) = fact.take_made() {
            self.let_go(world, id, &made);
        }
        if W::keeping(&fact.key) == Keeping::Roots {
            fact.key.each_held(&mut |shared| world.release(shared));
            let edits = self.edits.as_mut().unwrap();
            edits.lives.remove(&id);
            edits.suspects.remove(&id);
        }
    }
    /// Those of `ids` that the roots keep.
    fn kept_by_roots(&self, ids: &[FactId]) -> Vec<FactId> {
        let is_kept = |id: &FactId| self.table.get(*id).is_some_and(|f| W::keeping(&f.key) == Keeping::Roots);
        ids.iter().copied().filter(is_kept).collect()
    }
    fn is_clean(&self, id: FactId) -> bool {
        self.table.stage(id) == Some(Stage::Clean)
    }

    /// A clean fact has read only clean facts. In a ring a member took "being made" for an answer; if that other one
    /// was never finished, the answer is worth nothing, and neither is what was built on it.
    fn doubt_rings(&mut self, clean: &[FactId]) {
        loop {
            let has_read_unclean = |id: &FactId| {
                let fact = self.table.get(*id).unwrap();
                let mut reads = fact.made().unwrap().reads.iter().filter_map(|read| read.fact());
                self.is_clean(*id) && reads.any(|read| !self.is_clean(read))
            };
            let bad: Vec<FactId> = clean.iter().copied().filter(has_read_unclean).collect();
            if bad.is_empty() {
                return;
            }
            for id in bad {
                let fact = self.table.fact(id);
                fact.state.set(Stage::Marked);
                *fact.must.get_mut() = true;
            }
        }
    }
    /// What was made in one round must not have read a fact that came out differently in a later one: it would count as
    /// clean and be made of something that is gone. For what a fact asks the world itself, `tell_readers` looks.
    fn look_for_early(&self, finished: &[Finished<W>]) {
        let last = finished.iter().map(|thread| thread.round).max().unwrap_or(0);
        if last == 0 {
            return;
        }
        let mut changed: Map<FactId, u32> = Map::default();
        for thread in finished.iter().filter(|thread| thread.round > 0) {
            for &id in &thread.made {
                let fact = self.table.get(id).expect("it was made");
                let old = fact.old.as_ref().map(|old| &old.value);
                let new = fact.new.get().map(|new| &new.value);
                if let (Some(old), Some(new)) = (old, new)
                    && !W::is_same(old, new)
                {
                    changed.insert(id, thread.round);
                }
            }
        }
        for thread in finished.iter().filter(|thread| thread.round < last && !changed.is_empty()) {
            for &id in &thread.made {
                let fact = self.table.get(id).expect("it was made");
                let reads = fact.new.get().into_iter().flat_map(|made| &made.reads);
                for read in reads.filter_map(|read| read.fact()) {
                    let is_later = changed.get(&read).is_some_and(|round| *round > thread.round);
                    assert!(!is_later, "{:?} has read in this build what changed after it", fact.key);
                }
            }
        }
    }
    /// What the next build has to begin with, after one that was cancelled.
    fn left_over(&mut self, born: &[FactId]) -> Vec<FactHint> {
        let born = self.kept_by_roots(born);
        self.due.extend(born.into_iter().map(FactId::hint));
        let mut due = std::mem::take(&mut self.due);
        due.retain(|hint| {
            let stage = self.table.hinted(*hint).and_then(|id| self.table.stage(id));
            stage.is_some_and(|stage| stage.is_due())
        });
        due.sort_unstable();
        due.dedup();
        due
    }
    /// The new results take the place of the old ones. All is held before anything is let go, so that nothing is freed
    /// that is still needed.
    fn replace(&mut self, world: &mut W, made: &[FactId]) {
        let mut replaced = vec![];
        for &id in made {
            let fact = self.table.fact(id);
            let Some(new) = fact.new.take() else {
                continue;
            };
            let old = fact.old.take();
            self.hold(world, id, &new);
            let are_unknown = self.options.trial.has(Mistake::NewReadsUnknown);
            let readers = &mut self.edits.as_mut().unwrap().readers;
            for read in &new.reads {
                if !are_unknown && !old.as_ref().is_some_and(|old| old.reads.contains(read)) {
                    readers.add(read.hint(), id.hint());
                }
            }
            self.table.fact(id).old = Some(new);
            replaced.extend(old.map(|old| (id, old)));
        }
        for (id, old) in replaced {
            self.let_go(world, id, &old);
        }
    }
    /// After a complete build no old result is left, and every result is made of what is there now. So whatever was
    /// removed is held by nobody, and its number can mean something new.
    fn reuse_numbers(&mut self) {
        for id in std::mem::take(&mut self.forgotten) {
            self.table.take(id);
        }
    }
}

impl<W: World> Build<'_, W> {
    /// The end of the build.
    pub fn finish(self, world: &mut W) -> Ended {
        let is_cancelled = self.is_cancelled();
        let Build { facts, finished, mut counts, panics, .. } = self;
        let has_edits = facts.edits.is_some();
        if has_edits && !is_cancelled {
            facts.look_for_early(&finished);
        }
        let mut all = Finished::<W>::default();
        let mut notes = vec![];
        for thread in finished {
            counts.made += thread.made.len();
            counts.kept += thread.kept.len();
            counts.same += thread.same;
            all.with_errors.extend(thread.with_errors);
            // Before there are edits nobody asks what was made, if the build was complete.
            if is_cancelled || has_edits {
                all.made.extend(thread.made);
                all.kept.extend(thread.kept);
                all.born.extend(thread.born);
                notes.push(thread.notes);
            }
        }
        if is_cancelled && !facts.options.trial.has(Mistake::RingIsKept) {
            let clean: Vec<FactId> = all.made.iter().chain(&all.kept).copied().collect();
            facts.doubt_rings(&clean);
        }
        if !facts.with_errors.is_empty() {
            for id in &all.made {
                facts.with_errors.remove(id);
            }
        }
        facts.with_errors.extend(all.with_errors);
        facts.due = if is_cancelled {
            facts.left_over(&all.born)
        } else {
            vec![]
        };
        if has_edits {
            facts.close(world, &all.made, &all.born, notes, &mut counts);
        }
        counts.is_complete = !is_cancelled;
        counts.may_reuse_numbers = !is_cancelled || facts.options.trial.has(Mistake::NumbersAtOnce);
        if counts.may_reuse_numbers {
            facts.reuse_numbers();
        }
        Ended { counts, panics }
    }
}
impl<W: World> Facts<W> {
    fn close(&mut self, world: &mut W, made: &[FactId], born: &[FactId], notes: Vec<W::Notes>, counts: &mut Counts) {
        for notes in &notes {
            world.count_new(notes);
        }
        for id in self.kept_by_roots(born) {
            self.begin_life(world, id);
        }
        self.replace(world, made);
        // A new one has a caller, but no reason yet.
        let suspects = self.kept_by_roots(born);
        self.edits.as_mut().unwrap().suspects.extend(suspects);
        counts.walked = self.free_dead(world);
        for id in born {
            self.sweep(world, *id);
        }
        for notes in notes {
            world.sweep_new(notes);
        }
        if self.edits.as_ref().unwrap().readers.is_untidy() {
            self.sort_readers();
        }
    }

    /// What must hold after a complete build, looked at from scratch. Slow. Panics if something does not.
    pub fn check(&self) {
        let mut uses: crate::Map<FactId, u32> = crate::Map::default();
        let roots = self.edits.iter().flat_map(|edits| edits.roots.values());
        roots.for_each(|root| *uses.entry(*root).or_default() += 1);
        for (id, fact) in self.table.iter() {
            assert_eq!(fact.state.load(), Stage::Clean, "{id:?} {:?}", fact.key);
            let made = fact.made().unwrap();
            for read in &made.reads {
                if let Some(read) = read.fact() {
                    assert!(self.table.get(read).is_some(), "{:?} has read a fact that is gone", fact.key);
                    *uses.entry(read).or_default() += 1;
                }
                if let Some(edits) = &self.edits {
                    let is_known = edits.readers.of(read.hint()).any(|reader| reader == id.hint());
                    assert!(is_known, "nobody knows that {:?} has read {read:?}", fact.key);
                }
            }
            for callee in made.leads_to() {
                *uses.entry(callee).or_default() += 1;
            }
        }
        if self.edits.is_none() {
            return;
        }
        for (id, fact) in self.table.iter() {
            if W::keeping(&fact.key) != Keeping::Owner {
                let counted = uses.get(&id).copied().unwrap_or(0);
                assert_eq!(fact.uses, counted, "the count of {:?}", fact.key);
                assert!(fact.uses > 0, "nobody needs {:?}", fact.key);
            }
        }
        let alive = self.alive().len();
        assert_eq!(alive, self.edits.as_ref().unwrap().lives.len(), "roots lead to fewer than there are");
    }
}
