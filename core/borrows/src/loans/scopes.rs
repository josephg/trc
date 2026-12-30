//! Which variables end where: on the straight way `Step::End` says so, for a jump it follows from the scopes that it
//! leaves.
use crate::steps::Step;
use derust_body::code::{LabelId, LocalId};
use derust_body::told::LiveScope;

/// What the whole function has told, before anybody needs it: a jump may lead to a label whose scopes come later.
#[derive(Default)]
pub struct Scopes {
    /// By scope: the one around it.
    around: Vec<Option<LiveScope>>,
    /// By label: the innermost scope that is open there.
    labels: Vec<Option<LiveScope>>,
    open: Vec<LiveScope>,
}

impl Scopes {
    pub fn new(labels: usize) -> Scopes {
        Scopes { labels: vec![None; labels], ..Scopes::default() }
    }
    /// The first round.
    pub fn learn(&mut self, step: Step) {
        match step {
            Step::Open(scope) => {
                if self.around.len() <= scope.index() {
                    self.around.resize(scope.index() + 1, None)
                }
                self.around[scope.index()] = self.open.last().copied();
                self.open.push(scope)
            }
            Step::Close => drop(self.open.pop()),
            Step::Label(label) => self.labels[label.index()] = self.open.last().copied(),
            _ => {}
        }
    }
    fn is_within(&self, scope: LiveScope, outer: Option<LiveScope>) -> bool {
        outer.is_some_and(|outer| {
            std::iter::successors(Some(scope), |scope| self.around[scope.index()]).any(|scope| scope == outer)
        })
    }
    /// Whether what belongs to `scope` has ended where the label is.
    pub fn ends_at(&self, scope: LiveScope, label: LabelId) -> bool {
        !self.labels[label.index()].is_some_and(|there| self.is_within(there, Some(scope)))
    }
}

/// The variables that live at the moment, in the order in which they began.
#[derive(Default)]
pub struct Alive {
    now: Vec<(LocalId, LiveScope)>,
    /// All that have begun so far, with the scope that they were last given to.
    begun: Vec<(LocalId, LiveScope)>,
}
impl Alive {
    pub fn begin(&mut self, local: LocalId, scope: LiveScope) {
        for list in [&mut self.now, &mut self.begun] {
            list.retain(|(other, _)| *other != local);
            list.push((local, scope))
        }
    }
    pub fn end(&mut self, local: LocalId) {
        for list in [&mut self.now, &mut self.begun] {
            list.retain(|(other, _)| *other != local)
        }
    }
    /// Those that end on a jump to the label, the last one first.
    pub fn left(&self, scopes: &Scopes, label: LabelId) -> Vec<LocalId> {
        let ends = self.now.iter().rev().filter(|(_, scope)| scopes.ends_at(*scope, label));
        ends.map(|(local, _)| *local).collect()
    }
    /// All, the last one first.
    pub fn all(&self) -> Vec<LocalId> {
        self.now.iter().rev().map(|(local, _)| *local).collect()
    }
    /// The way goes on at the label, whether or not it comes from above.
    pub fn at_label(&mut self, scopes: &Scopes, label: LabelId) {
        self.now = self
            .begun
            .iter()
            .filter(|(_, scope)| !scopes.ends_at(*scope, label))
            .copied()
            .collect()
    }
}
