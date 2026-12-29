//! What is behind `impl Trait` in the results of fns: told by the bodies, and asked by others for auto traits.
use super::*;
use derust_traits::known::Verdict;
use derust_traits::solve::Pending;

impl G {
    /// A body has been read and says what is behind these.
    pub fn tell_hidden(&self, found: &[(ids::OpaqueId, Term)]) {
        for (id, ty) in found {
            self.answers().hidden.get(id.0, || same(*ty));
        }
    }
    /// The same of a coroutine: what it keeps while it rests.
    pub fn tell_resting(&self, id: ids::ClosureId, types: &[Term]) {
        self.answers().resting.get(id.0, || types.iter().map(|ty| same(*ty)).collect());
    }
    pub(super) fn hidden_behind(&self, id: ids::OpaqueId) -> Option<Scheme> {
        if let Some(told) = self.answers().hidden.there(id.0) {
            return Some(*told);
        }
        let it = ATyId::at(id.0);
        let x = &self.atys[it];
        // That of another crate is found when somebody needs it, but not while bodies are read: they would wait for
        // each other.
        if x.hid.get().is_none() && it < self.base.atys && shown() {
            if let Some(f) = x.of.peek().as_fn() {
                hiding(|| crate::instances::ask_body(self, f))
            }
        }
        x.hid.get().map(|ty| same(self.term(ty)))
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
        let mut questions = std::mem::take(&mut *answers.later.lock().unwrap());
        // Threads have told them in any order.
        questions.sort_by_key(|question| question.at);
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        for AskLater { goal, env, at } in questions {
            if asker.try_all(vec![Pending::new(goal, env)]).verdict == Verdict::Yes {
                continue;
            }
            let about = asker.terms.children(goal).first().copied();
            let ty = about.map(|of| types::Types::new(self).of(of, &mut |ty| ty));
            if let (Kind::Trait(of), Some(Ok(ty))) = (asker.terms.kind(goal), ty) {
                self.unmet(Written::at(at), TraitId::at(of.0), ty).raise()
            }
            CompileError::new(at, "a bound is not met by what is behind an `impl Trait`")
                .with_code(277)
                .raise()
        }
    }
}
