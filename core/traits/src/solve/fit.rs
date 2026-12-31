//! Whether a pattern can fit a type, without binding anything. Impls and bounds are sieved with it before one is tried.
use super::Asker;
use crate::{items::*, known::*, term::*};

/// What of a pattern's parameters can be read off a type.
pub enum Fit {
    /// All of them.
    Args(Vec<Term>),
    /// The pattern does not fit.
    No,
    /// It takes variables to say.
    Unify,
}

/// How many pairs of terms a sieve looks at before it says "maybe".
const PATIENCE: u32 = 500;

/// What `Fit` is made from, part by part.
enum PartFit {
    Yes,
    No,
    Unify,
}

impl<I: Items> Asker<'_, I> {
    /// Whether the kinds of a pattern let it equal a term. Its parameters stand for anything.
    pub fn may_fit(&self, pattern: Term, term: Term) -> bool {
        self.may_fit_in(pattern, term, &mut PATIENCE.clone())
    }
    fn may_fit_in(&self, pattern: Term, term: Term, patience: &mut u32) -> bool {
        if *patience == 0 {
            return true;
        }
        *patience -= 1;
        let term = self.shallow(term);
        if pattern == term {
            return true;
        }
        let kinds = (self.terms.kind(pattern), self.terms.kind(term));
        if kinds.0.is_lifetime() && kinds.1.is_lifetime() {
            return !matches!(kinds, (Kind::Bound(..), _) | (_, Kind::Bound(..)));
        }
        use Kind::*;
        match kinds {
            (Param(_) | Assoc(_) | Unevaluated(_) | Error | TypeVar(_) | ConstVar(_), _) => true,
            (_, TypeVar(_) | ConstVar(_) | Error) => true,
            // When code is made it stands for the type behind it.
            (Opaque(_), _) if self.mode == Mode::Code => true,
            (Primitive(p), IntVar(_)) => p.is_integer(),
            (Primitive(p), FloatVar(_)) => p.is_float(),
            // How many lifetimes it binds may show once an associated type in it is replaced: `for<'a> fn(T::Item<'a>)`.
            (FnPointer(a, _), FnPointer(b, _)) if self.terms.has(pattern, Flags::ASSOC) => {
                a == b && self.all_fit(pattern, term, |x, y| self.may_fit_in(x, y, patience))
            }
            (a, b) => a == b && self.all_fit(pattern, term, |x, y| self.may_fit_in(x, y, patience)),
        }
    }
    fn all_fit(&self, a: Term, b: Term, mut fits: impl FnMut(Term, Term) -> bool) -> bool {
        let (a, b) = (self.terms.children(a), self.terms.children(b));
        a.len() == b.len() && a.iter().zip(b).all(|(&x, &y)| fits(x, y))
    }

    /// Like `may_fit`, for a bound: here a parameter is one particular type.
    pub(super) fn fact_may_fit(&self, fact: Term, term: Term) -> bool {
        self.fact_may_fit_in(fact, term, &mut PATIENCE.clone())
    }
    fn fact_may_fit_in(&self, fact: Term, term: Term, patience: &mut u32) -> bool {
        if *patience == 0 {
            return true;
        }
        *patience -= 1;
        let term = self.shallow(term);
        if fact == term {
            return true;
        }
        let kinds = (self.terms.kind(fact), self.terms.kind(term));
        if kinds.0.is_lifetime() && kinds.1.is_lifetime() {
            // A lifetime that the bound's own `for` binds is any.
            return !matches!(kinds.1, Kind::Bound(..)) || matches!(kinds.0, Kind::Bound(..));
        }
        use Kind::*;
        match kinds {
            (Error | Assoc(_), _) | (_, TypeVar(_) | ConstVar(_) | Error) => true,
            (Primitive(p), IntVar(_)) => p.is_integer(),
            (Primitive(p), FloatVar(_)) => p.is_float(),
            (a, b) => a == b && self.all_fit(fact, term, |x, y| self.fact_may_fit_in(x, y, patience)),
        }
    }

    /// The arguments of an impl read off a goal, if its head has all of them and the goal is known as far as the head
    /// goes: then no variables are needed.
    pub(super) fn fit_goal(&self, an_impl: &Impl, goal: Term) -> Fit {
        let head = an_impl.head.erased;
        self.fit(&an_impl.params, head, goal, self.terms.children(head), self.terms.children(goal))
    }
    /// The same for a type alone: the parameters of an impl from its `Self`.
    pub fn fit_type(&self, pattern: Term, params: &[ParamKind], term: Term) -> Fit {
        self.fit(params, pattern, term, &[pattern], &[term])
    }
    /// `patterns` and `terms` are what is compared, `pattern` and `term` the whole that they are of.
    fn fit(&self, params: &[ParamKind], pattern: Term, term: Term, patterns: &[Term], terms: &[Term]) -> Fit {
        // What stands for another type is replaced before it is compared, and when code is made opaque types are, too.
        let replaced = if self.mode == Mode::Code { Flags::ASSOC.or(Flags::OPAQUE) } else { Flags::ASSOC };
        let is_odd = self.terms.has(pattern, replaced.or(Flags::ERROR)) || self.terms.has(term, Flags::ERROR);
        if is_odd || self.relates_lifetimes() || self.mode == Mode::Overlap {
            return Fit::Unify;
        }
        if patterns.len() != terms.len() {
            return Fit::No;
        }
        let erased = self.terms.global.erased();
        let mut args: Vec<Option<Term>> =
            params.iter().map(|&p| (p == ParamKind::Lifetime).then_some(erased)).collect();
        match self.fit_all(patterns, terms, &mut args) {
            PartFit::Yes => args.into_iter().collect::<Option<_>>().map_or(Fit::Unify, Fit::Args),
            PartFit::No => Fit::No,
            PartFit::Unify => Fit::Unify,
        }
    }
    fn fit_all(&self, patterns: &[Term], terms: &[Term], args: &mut [Option<Term>]) -> PartFit {
        let mut all = PartFit::Yes;
        for (&pattern, &term) in patterns.iter().zip(terms) {
            match self.fit_in(pattern, term, args) {
                PartFit::Yes => {}
                PartFit::No => return PartFit::No,
                PartFit::Unify => all = PartFit::Unify,
            }
        }
        all
    }
    /// Whether the pattern with these arguments is the term.
    fn fit_in(&self, pattern: Term, term: Term, args: &mut [Option<Term>]) -> PartFit {
        const OPEN: Flags = Flags::VAR.or(Flags::PLACEHOLDER).or(Flags::TOLD_LIFETIME);
        let term = self.shallow(term);
        let (of_pattern, in_pattern) = self.terms.node_and_children(pattern);
        let (of_term, in_term) = self.terms.node_and_children(term);
        if let Kind::Param(i) = of_pattern.kind {
            if of_term.outer > 0 {
                return PartFit::No;
            }
            let there = *args[i as usize].get_or_insert(term);
            return if there == term {
                PartFit::Yes
            } else if of_term.flags.or(self.terms.node(there).flags).any_of(OPEN) {
                PartFit::Unify
            } else {
                PartFit::No
            };
        }
        // The parameters of the pattern are the impl's, those of the term are the asking item's: only without any does
        // the same term mean the same.
        if !of_pattern.flags.any_of(Flags::PARAM) {
            if pattern == term {
                return PartFit::Yes;
            }
            if !of_term.flags.any_of(OPEN) {
                return PartFit::No;
            }
        }
        let is_unevaluated = |kind| matches!(kind, Kind::Unevaluated(_));
        if of_term.kind.variable().is_some() || of_term.kind.is_lifetime() {
            return PartFit::Unify;
        }
        if is_unevaluated(of_pattern.kind) || is_unevaluated(of_term.kind) {
            return PartFit::Unify;
        }
        if of_pattern.kind != of_term.kind || in_pattern.len() != in_term.len() {
            return PartFit::No;
        }
        self.fit_all(in_pattern, in_term, args)
    }
}
