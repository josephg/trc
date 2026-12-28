//! Which instances live. They may call each other in rings, so counting who calls them would never free those. Each has
//! a reason instead: a caller through which a root leads to it. Only who lost its reason is looked at.
use crate::{fact::Made, ids::*, trial::Mistake, Facts, Set, World};

#[derive(Default)]
pub(crate) struct Life {
    /// Who leads to it, as often as it does.
    pub callers: Vec<FactId>,
    /// One of them. None for roots, and for what is new.
    pub reason: Option<FactId>,
}

impl<W: World> Facts<W> {
    /// Where it leads to.
    pub(crate) fn callees(&self, id: FactId) -> Vec<FactId> {
        match self.table.get(id).and_then(|fact| fact.made()) {
            Some(made) => W::leads_to(&made.value).to_vec(),
            None => vec![],
        }
    }
    /// All that the roots lead to, each once, the roots included.
    pub fn alive(&self) -> Vec<FactId> {
        let roots = self.edits.iter().flat_map(|edits| edits.roots.values().copied());
        self.reached_from(roots.collect())
    }
    /// All that these lead to, each once, with them.
    pub fn reached_from(&self, mut todo: Vec<FactId>) -> Vec<FactId> {
        let mut seen: Set<FactId> = todo.iter().copied().collect();
        let mut all = vec![];
        while let Some(id) = todo.pop() {
            all.push(id);
            todo.extend(self.callees(id).into_iter().filter(|callee| seen.insert(*callee)));
        }
        all
    }
    fn life(&mut self, id: FactId) -> &mut Life {
        let edits = self.edits.as_mut().expect("lives are kept once there are edits");
        edits.lives.get_mut(&id).expect("only what roots keep has callers")
    }
    /// A new fact that roots keep.
    pub(crate) fn begin_life(&mut self, world: &mut W, id: FactId) {
        world.hold_key(&self.table.fact(id).key);
        self.edits.as_mut().unwrap().lives.insert(id, Life::default());
    }
    pub(crate) fn add_calls(&mut self, caller: FactId, made: &Made<W>) {
        for &callee in W::leads_to(&made.value) {
            self.table.fact(callee).uses += 1;
            self.life(callee).callers.push(caller);
        }
    }
    pub(crate) fn remove_calls(&mut self, caller: FactId, made: &Made<W>) {
        for &callee in W::leads_to(&made.value) {
            let Some(fact) = self.table.get_mut(callee) else {
                continue;
            };
            fact.uses -= 1;
            let life = self.life(callee);
            let at = life
                .callers
                .iter()
                .position(|c| *c == caller)
                .expect("a caller that nobody knew of");
            life.callers.swap_remove(at);
            if life.reason == Some(caller) && !life.callers.contains(&caller) {
                life.reason = None;
            }
            self.edits.as_mut().unwrap().suspects.insert(callee);
        }
    }
    /// A reason for everything that the roots lead to. Whoever has none after it is a suspect.
    pub(crate) fn give_reasons(&mut self) {
        let edits = self.edits.as_ref().unwrap();
        let mut todo: Vec<FactId> = edits.roots.values().copied().collect();
        let mut seen: Set<FactId> = todo.iter().copied().collect();
        while let Some(caller) = todo.pop() {
            for callee in self.callees(caller) {
                if seen.insert(callee) {
                    self.life(callee).reason = Some(caller);
                    todo.push(callee);
                }
            }
        }
        let edits = self.edits.as_mut().unwrap();
        let has_none =
            |(id, life): (&FactId, &Life)| (life.reason.is_none() && !edits.root_facts.contains(id)).then_some(*id);
        edits.suspects = edits.lives.iter().filter_map(has_none).collect();
    }

    /// Frees those among the suspects to which no root leads any more, with all that lived only because of them. How
    /// many it looked at.
    pub(crate) fn free_dead(&mut self, world: &mut W) -> usize {
        let mut walked = 0;
        loop {
            let edits = self.edits.as_mut().unwrap();
            let mut start: Vec<FactId> = std::mem::take(&mut edits.suspects).into_iter().collect();
            start.retain(|id| {
                !edits.root_facts.contains(id) && edits.lives.get(id).is_some_and(|life| life.reason.is_none())
            });
            if start.is_empty() {
                return walked;
            }
            let mut doubtful = self.living_only_by(start);
            walked += doubtful.len();
            self.save(&mut doubtful);
            // What only they called is a suspect now, so there is another turn.
            self.free_together(world, doubtful.into_iter().collect());
        }
    }
    /// These, and all that have their reason from them.
    fn living_only_by(&self, mut todo: Vec<FactId>) -> Set<FactId> {
        let edits = self.edits.as_ref().unwrap();
        let mut found = Set::default();
        while let Some(id) = todo.pop() {
            if !found.insert(id) {
                continue;
            }
            let because =
                |callee: &FactId| !edits.root_facts.contains(callee) && edits.lives[callee].reason == Some(id);
            todo.extend(self.callees(id).into_iter().filter(because));
        }
        found
    }
    /// Takes out of them whoever has a caller outside, and what those call.
    fn save(&mut self, doubtful: &mut Set<FactId>) {
        let any_will_do = self.options.trial.has(Mistake::KeepsItselfAlive);
        let mut saved = vec![];
        for &id in doubtful.iter() {
            let life = self.life(id);
            if let Some(caller) = life.callers.iter().find(|c| !doubtful.contains(c) || any_will_do) {
                life.reason = Some(*caller);
                saved.push(id);
            }
        }
        for id in &saved {
            doubtful.remove(id);
        }
        while let Some(caller) = saved.pop() {
            for callee in self.callees(caller) {
                if doubtful.remove(&callee) {
                    self.life(callee).reason = Some(caller);
                    saved.push(callee);
                }
            }
        }
    }
    /// They may call each other, so first all let go, then all are freed.
    fn free_together(&mut self, world: &mut W, dead: Vec<FactId>) {
        for &id in &dead {
            if let Some(made) = self.table.fact(id).take_made() {
                self.let_go(world, id, &made);
            }
        }
        for id in dead {
            debug_assert_eq!(self.table.fact(id).uses, 0);
            self.free(world, id);
        }
    }
}
