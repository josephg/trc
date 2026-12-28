//! What a body asked of the tables, each question once, in order.

use crate::world::{Head, Question, ScopeId};
use rustc_hash::FxHashSet;

/// Marks numbers that were seen in this round, in a byte each: they are looked up all over the row, so it should be
/// short.
#[derive(Default)]
struct Seen {
    round: u8,
    when: Vec<u8>,
}

impl Seen {
    /// True the first time.
    #[inline]
    fn first(&mut self, n: u32) -> bool {
        let n = n as usize;
        if n >= self.when.len() {
            self.when.resize(n + 1, 0)
        }
        std::mem::replace(&mut self.when[n], self.round) != self.round
    }
    /// Forgets all at once; every 255th time by wiping the row.
    fn next_round(&mut self) {
        self.round = self.round.checked_add(1).unwrap_or_else(|| {
            self.when.fill(0);
            1
        })
    }
}

/// Items are numbered through the project, whatever they are, so one row of marks does for all of them.
#[derive(Default)]
pub struct Asked {
    /// a process that will end notes nothing
    pub off: bool,
    list: Vec<Question>,
    /// where the body stands: names that are looked up from there are noted by the symbol's number
    scope: Option<ScopeId>,
    names: Seen,
    traits_with: Seen,
    inherents: Seen,
    /// by name: the head it was looked up for first in this round, which is mostly the only one
    heads: Vec<Head>,
    items: Seen,
    impls: Seen,
    answers: Seen,
    others: FxHashSet<Question>,
}

impl Asked {
    /// Ready for a body in this scope.
    pub fn begin(&mut self, from: ScopeId) {
        let Asked {
            off: _,
            list,
            scope,
            names,
            traits_with,
            inherents,
            heads: _,
            items,
            impls,
            answers,
            others,
        } = self;
        *scope = Some(from);
        list.clear();
        for seen in [names, traits_with, inherents, items, impls, answers] {
            seen.next_round()
        }
        others.clear();
    }
    #[inline]
    pub fn note(&mut self, question: Question) {
        if self.off {
            return;
        }
        let first = match question {
            Question::Fn(id) => self.items.first(id.0),
            Question::Adt(id) => self.items.first(id.0),
            Question::Trait(id) => self.items.first(id.0),
            Question::Const(id) => self.items.first(id.0),
            Question::Impls(id) => self.impls.first(id.0),
            Question::Answer(n) => self.answers.first(n),
            Question::Name(scope, space, name) if self.scope == Some(scope) => {
                self.names.first(name.0 * 2 + space as u32)
            }
            Question::TraitsWith(scope, name) if self.scope == Some(scope) => self.traits_with.first(name.0),
            Question::Inherent(head, name) => {
                let n = name.index();
                if self.heads.len() <= n {
                    self.heads.resize(n + 1, Head::Err)
                }
                if self.inherents.first(name.0) {
                    self.heads[n] = head;
                    true
                } else {
                    self.heads[n] != head && self.others.insert(question)
                }
            }
            Question::Name(..) | Question::Within(..) | Question::TraitsWith(..) => self.others.insert(question),
        };
        if first {
            self.list.push(question)
        }
    }
    pub fn list(&self) -> Vec<Question> {
        self.list.clone()
    }
}
