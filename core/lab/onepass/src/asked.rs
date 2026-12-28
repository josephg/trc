//! What a body asked of the tables, each question once, in order.

use common::world::Question;
use rustc_hash::FxHashSet;

/// Marks numbers that were seen in this round. A new round forgets all at once.
#[derive(Default)]
struct Seen { round: u32, when: Vec<u32> }

impl Seen {
    /// True the first time.
    fn first(&mut self, n: usize) -> bool {
        if n >= self.when.len() { self.when.resize(n + 1, 0) }
        std::mem::replace(&mut self.when[n], self.round) != self.round
    }
    fn next_round(&mut self) {
        self.round = self.round.checked_add(1).unwrap_or_else(|| { self.when.clear(); 1 });
    }
}

/// Most questions are for something that has a number, so no hash is needed to know them again.
#[derive(Default)]
pub struct Asked {
    list: Vec<Question>,
    fns: Seen,
    adts: Seen,
    traits: Seen,
    impls: Seen,
    consts: Seen,
    macros: Seen,
    others: FxHashSet<Question>,
}

impl Asked {
    pub fn clear(&mut self) {
        let Asked { list, fns, adts, traits, impls, consts, macros, others } = self;
        list.clear();
        for seen in [fns, adts, traits, impls, consts, macros] { seen.next_round() }
        others.clear();
    }
    pub fn note(&mut self, question: Question) {
        let first = match question {
            Question::Fn(id) => self.fns.first(id.index()),
            Question::Adt(id) => self.adts.first(id.index()),
            Question::Trait(id) => self.traits.first(id.index()),
            Question::Impl(id) => self.impls.first(id.index()),
            Question::Const(id) => self.consts.first(id.index()),
            Question::Macro(id) => self.macros.first(id.index()),
            Question::Name(..) | Question::BlockScope(..) | Question::Bounds(_) | Question::Inherent(..) | Question::TraitFns(..) | Question::Impls(..) => self.others.insert(question),
        };
        if first { self.list.push(question) }
    }
    pub fn list(&self) -> Vec<Question> { self.list.clone() }
}
