//! Making two terms equal.
use super::{variables::Value, Asker, Own, Relation};
use crate::{items::*, known::*, term::*};
use rustc_hash::FxHashSet;

impl<I: Items> Asker<'_, I> {
    /// Makes two terms equal, if they can be. A failure leaves what was bound until then: see `trying_to`.
    pub fn unify(&mut self, a: Term, b: Term) -> bool {
        self.unified = (0, FxHashSet::default());
        self.unify_in(a, b)
    }
    fn unify_in(&mut self, a: Term, b: Term) -> bool {
        const FEW: u32 = 64;
        self.unified.0 += 1;
        if self.unified.0 > FEW && !self.unified.1.insert((a, b)) {
            return true;
        }
        let (a, b) = (self.shallow(a), self.shallow(b));
        if a == b {
            return true;
        }
        let (kind_a, kind_b) = (self.terms.kind(a), self.terms.kind(b));
        if kind_a.is_lifetime() && kind_b.is_lifetime() {
            if matches!((kind_a, kind_b), (Kind::Bound(..), _) | (_, Kind::Bound(..))) {
                return false;
            }
            if self.relates_lifetimes() {
                self.for_lifetimes.relations.push(Relation::equal(a, b));
            }
            return true;
        }
        if !self.hidden.is_empty() {
            if let Some(is) = self.unify_hidden(a, b) {
                return is;
            }
        }
        if kind_a == Kind::Error || kind_b == Kind::Error || self.is_nobodys_business(kind_a, kind_b) {
            return true;
        }
        use Kind::*;
        match (kind_a, kind_b) {
            (TypeVar(i), TypeVar(j))
            | (IntVar(i), IntVar(j))
            | (FloatVar(i), FloatVar(j))
            | (ConstVar(i), ConstVar(j)) => {
                if i > j {
                    self.bind(i, b)
                } else {
                    self.bind(j, a)
                }
            }
            (TypeVar(i), _) => self.bind(i, b),
            (_, TypeVar(j)) => self.bind(j, a),
            (IntVar(i), Primitive(p)) if p.is_integer() => self.bind(i, b),
            (Primitive(p), IntVar(j)) if p.is_integer() => self.bind(j, a),
            (FloatVar(i), Primitive(p)) if p.is_float() => self.bind(i, b),
            (Primitive(p), FloatVar(j)) if p.is_float() => self.bind(j, a),
            (ConstVar(i), Value(..) | Param(_) | Assoc(_) | Unevaluated(_) | Placeholder(_)) => self.bind(i, b),
            (Value(..) | Param(_) | Assoc(_) | Unevaluated(_) | Placeholder(_), ConstVar(j)) => self.bind(j, a),
            _ => kind_a == kind_b && self.unify_known(a, b),
        }
    }
    /// The variable for what is behind this opaque type, in the body that says it.
    pub(super) fn hidden_of(&self, opaque: Term) -> Option<Term> {
        self.hidden
            .iter()
            .find(|(own, _)| *own == opaque)
            .map(|(_, hidden)| self.shallow(*hidden))
    }
    /// Whether one of the two is opaque and the other just the variable for what is behind it, which must not become
    /// the opaque type itself.
    pub(super) fn is_opaque_and_hidden(&self, a: Term, b: Term) -> bool {
        !self.hidden.is_empty() && (self.hidden_of(a) == Some(b) || self.hidden_of(b) == Some(a))
    }
    /// A fn that calls itself with what it gives: `f(f(x))` is of the opaque type of an opaque type, whose hidden type
    /// is known here, so it may be the one that `f` has itself.
    fn with_hidden_arguments(&mut self, term: Term) -> Term {
        if !matches!(self.terms.kind(term), Kind::Opaque(_)) || self.hidden.iter().any(|(own, _)| *own == term) {
            return term;
        }
        let term = self.resolve(term);
        let arguments = self.children_of(term);
        if !arguments.iter().any(|argument| self.terms.has(*argument, Flags::OPAQUE)) {
            return term;
        }
        let told: Vec<(Term, Term)> = self.hidden.iter().map(|(own, hidden)| (*own, self.shallow(*hidden))).collect();
        let told: Vec<_> = told.into_iter().filter(|(_, hidden)| !self.is_type_var(*hidden)).collect();
        self.terms.map_children(term, |terms, argument| {
            terms.map(argument, &mut |_, part, _| told.iter().find(|(own, _)| *own == part).map(|(_, hidden)| *hidden))
        })
    }
    /// If one of the two is an opaque type to which this body gives the hidden one. `None`: it is a type like others
    /// here.
    fn unify_hidden(&mut self, a: Term, b: Term) -> Option<bool> {
        let [a, b] = [a, b].map(|side| self.with_hidden_arguments(side));
        if self.is_opaque_and_hidden(a, b) {
            return Some(true);
        }
        if self.is_type_var(a) || self.is_type_var(b) {
            return None;
        }
        let (hidden, other) = match (self.hidden_of(a), self.hidden_of(b)) {
            (Some(hidden), _) => (hidden, b),
            (_, Some(hidden)) => (hidden, a),
            _ => return None,
        };
        let is_told_by_itself = self.hidden_of(hidden).is_some();
        (!is_told_by_itself).then(|| self.unify_in(hidden, other))
    }
    /// Two terms of one kind, neither of them a variable.
    fn unify_known(&mut self, a: Term, b: Term) -> bool {
        // A variable may have been bound to a type with a lifetime of the try that did so.
        const MAY_VARY: Flags = Flags::VAR.or(Flags::PLACEHOLDER).or(Flags::ERROR).or(Flags::TOLD_LIFETIME);
        let len = self.terms.children(a).len();
        if len != self.terms.children(b).len() {
            return false;
        }
        if !self.relates_lifetimes() && !self.terms.has(a, MAY_VARY) && !self.terms.has(b, MAY_VARY) {
            return false;
        }
        (0..len).all(|i| {
            let (x, y) = (self.terms.child(a, i), self.terms.child(b, i));
            self.unify_in(x, y)
        })
    }
    /// When impls are compared, what is behind an opaque type or a constant that is not worked out counts as anything.
    fn is_nobodys_business(&self, a: Kind, b: Kind) -> bool {
        if self.mode != Mode::Overlap {
            return false;
        }
        let one_is = |is: fn(Kind) -> bool| is(a) || is(b);
        one_is(|k| matches!(k, Kind::Unevaluated(_))) && !one_is(|k| matches!(k, Kind::ConstVar(_)))
            || one_is(|k| matches!(k, Kind::Opaque(_))) && !one_is(|k| matches!(k, Kind::TypeVar(_)))
    }

    pub(crate) fn unify_children(&mut self, a: Term, b: Term) -> bool {
        let lens = [a, b].map(|of| self.terms.children(of).len());
        let len = lens[0].min(lens[1]);
        // The lifetimes that an opaque type captures stand behind its types, and only where somebody asks for them.
        (lens[0] == lens[1] || matches!(self.terms.kind(a), Kind::Opaque(_)))
            && (0..len).all(|i| {
                let (x, y) = (self.terms.child(a, i), self.terms.child(b, i));
                self.unify(x, y)
            })
    }

    /// Binds an unbound variable.
    fn bind(&mut self, i: u32, term: Term) -> bool {
        const NAMES: Flags = Flags::VAR.or(Flags::PLACEHOLDER).or(Flags::LIFETIME_VAR);
        let term = self.resolve(term);
        let node = self.terms.node(term);
        if node.outer > 0 {
            return false;
        }
        let level = self.variables.level(i);
        let (mut names_itself, mut names_later, mut younger) = (false, false, vec![]);
        if node.flags.any_of(NAMES) {
            self.terms.visit(term, &mut |t| {
                if let Some(j) = self.terms.kind(t).variable() {
                    names_itself |= j == i;
                    if matches!(self.variables.value(j), Value::Free(other) if other > level) {
                        younger.push(j);
                    }
                } else {
                    names_later |= self.for_lifetimes.is_later(&self.terms, t, level);
                }
                !names_itself && self.terms.has(t, NAMES)
            });
        }
        if names_itself {
            return false;
        }
        for j in younger {
            self.variables.set(j, Value::Free(level));
        }
        let term = if names_later {
            self.without_later(term, level)
        } else {
            term
        };
        self.variables.set(i, Value::Is(term));
        true
    }

    /// Like `unify`, where the body demands it. An opaque type that this body defines is whatever the body makes of it,
    /// which is not for the solver to say: then the two are taken as equal, or, against a variable, as not yet decided
    /// (`is_stuck`).
    pub fn settle(&mut self, a: Term, b: Term) -> bool {
        self.is_stuck = false;
        if !self.own.is_empty() {
            let (a, b) = (self.shallow(a), self.shallow(b));
            let is_known = !self.hidden.is_empty() && (self.hidden_of(a).is_some() || self.hidden_of(b).is_some());
            if a != b && !is_known && (self.is_own_opaque(a) || self.is_own_opaque(b)) {
                let is_open = self.is_type_var(a) || self.is_type_var(b);
                if is_open && self.rules == Rules::Old {
                    return self.unify(a, b);
                }
                self.is_stuck = self.terms.has(a, Flags::VAR) || self.terms.has(b, Flags::VAR);
                return !self.is_stuck;
            }
        }
        self.unify(a, b)
    }
    /// Whether the last `settle` said no only because it is not decided yet.
    pub fn is_stuck(&self) -> bool {
        self.is_stuck
    }
    fn is_own_opaque(&self, term: Term) -> bool {
        let is_own = matches!(self.terms.kind(term), Kind::Opaque(id) if self.own.contains(&Own::Opaque(id)));
        if is_own {
            self.items.note(crate::reads::Read::own());
        }
        is_own
    }
}
