//! What is behind `impl Trait` in the results of fns: told by the bodies, and asked by others for auto traits.
use super::*;
use derust_traits::known::Verdict;
use derust_traits::solve::Pending;
use derust_traits::term::Settled;

impl G {
    /// A body whose item has the parameters `kinds` has been read and says what is behind these. An opaque type gets
    /// the parameters of its fn without the lifetimes.
    pub fn tell_hidden(&self, found: &[(ids::OpaqueId, Settled)]) {
        for (id, ty) in found {
            self.answers().hidden.get(id.0, || same(ty.term()));
        }
    }
    /// The same of a coroutine: what it keeps while it rests.
    pub fn tell_resting(&self, id: ids::ClosureId, types: &[Term], at: u32) {
        let answers = self.answers();
        answers.resting.get(id.0, || types.iter().map(|ty| same(*ty)).collect());
        let mut inner = vec![];
        types.iter().for_each(|ty| self.coroutines_in(*ty, &mut inner));
        if !inner.is_empty()
            || types
                .iter()
                .any(|ty| self.terms.has(*ty, derust_traits::term::Flags::OPAQUE))
        {
            answers.nested.lock().unwrap().push((ids::CoroutineId(id.0), at))
        }
    }
    /// The coroutines that a value of this type has in it, and not behind a pointer or in a struct.
    fn coroutines_in(&self, ty: Term, out: &mut Vec<ids::CoroutineId>) {
        let terms = &self.terms;
        match terms.kind(ty) {
            Kind::Coroutine(id) => out.push(id),
            // Those of other crates know nothing of this one. What the body told, and not the row: only there coroutines
            // have the numbers that `resting` goes by.
            Kind::Opaque(id) if ATyId::at(id.0) >= self.base.atys => {
                if let Some(hidden) = self.answers().hidden.there(id.0) {
                    self.coroutines_in(hidden.erased, out)
                }
            }
            Kind::Tuple => terms.children(ty).iter().for_each(|part| self.coroutines_in(*part, out)),
            Kind::Array => self.coroutines_in(terms.children(ty)[0], out),
            _ => {}
        }
    }
    /// A coroutine that keeps itself, or one that keeps it, has no size.
    fn no_endless_coroutines(&self) {
        let mut nested = std::mem::take(&mut *self.answers().nested.lock().unwrap());
        nested.sort_by_key(|(_, at)| *at);
        for (first, at) in nested {
            let (mut todo, mut seen) = (vec![first], vec![]);
            while let Some(id) = todo.pop() {
                let mut inner = vec![];
                for kept in self.answers().resting.there(id.0).into_iter().flatten() {
                    self.coroutines_in(kept.erased, &mut inner)
                }
                if inner.contains(&first) {
                    CompileError::new(at, "recursion in an async fn requires boxing")
                        .with_code(733)
                        .raise()
                }
                inner.retain(|id| !seen.contains(id));
                seen.extend(&inner);
                todo.append(&mut inner)
            }
        }
    }
    pub(super) fn hidden_behind(&self, id: ids::OpaqueId) -> Option<Scheme> {
        let it = ATyId::at(id.0);
        let x = &self.atys[it];
        // The closures in it have rows once its body is written; before that only the body itself knows their numbers.
        if let Some(ty) = x.hid.get().filter(|ty| !self.unread(*ty)) {
            return Some(same(ty.term()));
        }
        if let Some(told) = self.answers().hidden.there(id.0) {
            return Some(*told);
        }
        // That of another crate is found when somebody needs it, but not while bodies are read: they would wait for
        // each other.
        if x.hid.get().is_none() && it < self.base.atys && shown() {
            if let Some(f) = x.of.peek().as_fn() {
                hiding(|| crate::instances::ask_body(self, f))
            }
        }
        x.hid.get().map(|ty| same(ty.term()))
    }
    /// What the opaque type `p` is with nothing opaque in it, `make` says it. `hidden`: what its body said, in the terms of
    /// its parameters; with others it is another question. Types nest deeply, and each names the one within it often.
    pub fn revealed(&self, p: Ty, hidden: Ty, make: impl FnOnce() -> Ty) -> Ty {
        *self.answers().revealed.get((p, hidden), make)
    }
    /// An associated type of an opaque one, or a pointer to an opaque type that may lack a size: nobody can say in how
    /// many registers they go before it is known what they are. So the fn that says it is read at once.
    pub fn told_in_time(&self, ty: Ty) -> Ty {
        if !self.is_known_late(ty) {
            return ty;
        }
        showing(true, || self.known(ty))
    }
    /// For when all bodies are read.
    pub fn ask_later(&self, questions: &[AskLater]) {
        if !questions.is_empty() {
            self.answers().later.lock().unwrap().extend_from_slice(questions)
        }
    }
    /// The demands that hang on auto traits of types behind opaque ones, now that these are known.
    pub fn answer_later(&self) {
        let Some(answers) = self.door_now().get().and_then(|door| door.as_deref()) else {
            return;
        };
        self.no_endless_coroutines();
        let mut questions = std::mem::take(&mut *answers.later.lock().unwrap());
        // Threads have told them in any order.
        questions.sort_by_key(|question| question.at);
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        let mut wrong: Vec<CompileError> = vec![];
        for AskLater { goal, env, at } in questions {
            if asker.try_all(vec![Pending::new(goal, env)]).verdict == Verdict::Yes {
                continue;
            }
            let about = asker.terms.children(goal).first().copied();
            let ty = about.map(|of| crate::door::erased::Eraser::new(self).of(of, &mut |ty| ty));
            let within = about.and_then(|of| asker.coroutine_within(of));
            wrong.push(match (asker.terms.kind(goal), ty) {
                (Kind::Trait(of), _) if let (Some(kind), Some(what)) = (within, Door::between_threads(self, of)) => {
                    let of = if kind == si::CoroutineKind::Async { "future" } else { "coroutine" };
                    let what = if what == derust_body::door::BetweenThreads::Sent { "sent" } else { "shared" };
                    CompileError::new(at, format!("{of} cannot be {what} between threads safely"))
                }
                (Kind::Trait(of), Some(Ok(ty))) => self.unmet(Written::at(at), TraitId::at(of.0), ty),
                _ => CompileError::new(at, "a bound is not met by what is behind an `impl Trait`").with_code(277),
            });
        }
        let mut wrong = wrong.into_iter();
        if let Some(mut first) = wrong.next() {
            first.more.get_or_insert_default().next.extend(wrong);
            first.raise()
        }
    }
}
