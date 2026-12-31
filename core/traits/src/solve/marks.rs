//! What can be read off a type alone: that it is `Sized` and makes sense whenever its parameters are `Sized`, which a
//! set of bounds knows of itself. Worked out once for each type and kept in it. These are over half of all questions.
//!
//! They rest on declarations of types only. Who relies on one has read the mark, and not each declaration.
use super::{builtin::closure_parts, formed::demands, Asker, Pending};
use crate::{
    ids::*,
    items::*,
    known::*,
    reads::{Read, ReadKind},
    term::*,
    terms::Noted,
};

impl<'w, I: Items> Asker<'w, I> {
    fn uses_marks(&self) -> bool {
        !self.relates_lifetimes() && self.mode != Mode::Overlap
    }
    /// Whether all parameters of a type are `Sized` by bounds in scope.
    fn has_sized_parameters(&self, term: Term, env: EnvId) -> bool {
        self.terms.node(term).params.within(self.items.envs().get(env).sized())
    }
    fn is_the_trait_sized(&self, kind: Kind) -> bool {
        matches!(kind, Kind::Trait(id) if Some(id) == self.items.lang().sized)
    }

    /// Whether the type of a goal `T: Sized` or "T makes sense" surely has it. `false`: it must be asked in the common
    /// way.
    pub fn holds_plainly(&mut self, goal: Term, env: EnvId) -> bool {
        let is_sized = |t: &Trait| matches!(t.lang, Some(LangTrait::Sized | LangTrait::MetaSized));
        let mark = match self.terms.kind(goal) {
            Kind::Trait(id) if self.items.trait_(id).is_some_and(is_sized) => Noted::Sized,
            Kind::WellFormed => Noted::Formed,
            _ => return false,
        };
        self.has_plainly(self.terms.child(goal, 0), mark, env)
    }
    /// Whether a type of a declaration surely has a size and makes sense, by what it is itself, and has nothing in it
    /// that somebody else looks at: objects, associated and opaque types. `are_sized`: all parameters are.
    pub fn asks_nothing(&mut self, term: Term, are_sized: bool) -> bool {
        const OTHERS: Flags = Flags::OBJECT.or(Flags::ASSOC).or(Flags::OPAQUE).or(Flags::ERROR).or(Flags::VAR);
        self.uses_marks()
            && !self.terms.has(term, OTHERS)
            && (are_sized || !self.terms.has(term, Flags::PARAM))
            && self.may_rely_on(term, Noted::Sized)
            && self.may_rely_on(term, Noted::Formed)
    }
    /// Whether a type is `Sized` by what it is itself and the bounds in scope. `false`: it must be asked in the common
    /// way.
    pub fn is_plainly_sized(&mut self, term: Term, env: EnvId) -> bool {
        self.has_plainly(term, Noted::Sized, env)
    }
    /// Whether a bound of an impl is only that one of its arguments is `Sized`, and that surely holds.
    pub fn is_plainly_sized_clause(&mut self, clause: Scheme, arguments: &[Term], env: EnvId) -> bool {
        if !self.uses_marks() || !self.is_the_trait_sized(self.terms.kind(clause.erased)) {
            return false;
        }
        let Kind::Param(i) = self.terms.kind(self.terms.child(clause.erased, 0)) else {
            return false;
        };
        self.has_plainly(self.shallow(arguments[i as usize]), Noted::Sized, env)
    }
    fn has_plainly(&mut self, term: Term, mark: Noted, env: EnvId) -> bool {
        let holds = self.uses_marks() && self.has_sized_parameters(term, env) && self.may_rely_on(term, mark);
        self.counts.marked += u64::from(holds);
        holds
    }

    /// `false` says only that it must be asked. Only a yes is a read: who gets none looks elsewhere.
    fn may_rely_on(&mut self, term: Term, mark: Noted) -> bool {
        let before = self.items.be_quiet(true);
        let holds = self.is_marked(term, mark, 0);
        self.items.be_quiet(before);
        if holds && self.items.is_on() {
            self.note_mark(term);
        }
        holds
    }
    /// Most types have no declaration in them that could change.
    fn note_mark(&self, term: Term) {
        if !self.terms.has(term, Flags::DECLARED) {
            return;
        }
        if !term.is_local() {
            return self.items.note(Read::mark(term));
        }
        // The number of a type with variables means nothing outside of the body.
        match self.terms.kind(term) {
            Kind::Adt(id) => self.items.note(Read::of(ReadKind::MarksOf, id.0)),
            Kind::Function(id) => self.items.note(Read::of(ReadKind::Function, id.0)),
            Kind::DynTrait(id, _) => self.items.note(Read::of(ReadKind::Trait, id.0)),
            _ => {}
        }
        self.terms.children(term).iter().for_each(|&child| self.note_mark(child));
    }
    fn is_marked(&mut self, term: Term, mark: Noted, depth: u32) -> bool {
        /// Associated and opaque types stand for something else.
        const ODD: Flags = Flags::ASSOC
            .or(Flags::OPAQUE)
            .or(Flags::ERROR)
            .or(Flags::PLACEHOLDER)
            .or(Flags::SLOT);
        const DEEPEST: u32 = 64;
        let node = self.terms.node(term);
        if node.flags.any_of(ODD) {
            return false;
        }
        if let Some(holds) = self.terms.noted(term, mark) {
            return holds;
        }
        let holds = depth < DEEPEST
            && if mark == Noted::Sized {
                self.is_sized_by_itself(term, depth)
            } else {
                self.is_formed_by_itself(term, depth)
            };
        self.terms.note(term, mark, holds);
        holds
    }
    fn is_sized_by_itself(&mut self, term: Term, depth: u32) -> bool {
        let rest = match self.terms.kind(term) {
            Kind::Primitive(Primitive::Str) | Kind::Slice | Kind::Dyn => return false,
            Kind::Foreign(_) | Kind::Alias(_) | Kind::TypeVar(_) => return false,
            Kind::Tuple => match self.terms.children(term).last() {
                Some(&last) => last,
                None => return true,
            },
            Kind::Pattern(_) => self.terms.child(term, 0),
            Kind::Adt(id) => match self.items.inside(id).and_then(|a| a.sized) {
                Some(rest) => {
                    let arguments = self.children_of(term);
                    self.instantiate(rest, &arguments)
                }
                None => return true,
            },
            _ => return true,
        };
        self.is_marked(rest, Noted::Sized, depth + 1)
    }
    /// The same demands as `well_formed` makes, as far as each is about `Sized` or a lifetime.
    fn is_formed_by_itself(&mut self, term: Term, depth: u32) -> bool {
        if self.terms.has(term, Flags::VAR) {
            return false;
        }
        let kind = self.terms.kind(term);
        let children = self.children_of(term);
        // (that of an opaque type is not asked here: it has no marks)
        for &clause in demands(&self.items, kind) {
            let holds = match self.terms.kind(clause.erased) {
                Kind::Outlives | Kind::TypeOutlives => true,
                wanted if self.is_the_trait_sized(wanted) => {
                    let of = Scheme { erased: self.terms.child(clause.erased, 0), ..clause };
                    let of = self.instantiate(of, &children);
                    self.is_sized_or_open(of, depth)
                }
                _ => false,
            };
            if !holds {
                return false;
            }
        }
        match kind {
            Kind::Closure(_) => return self.is_marked(closure_parts(&children).captures, Noted::Formed, depth + 1),
            Kind::AsyncClosure(_) => return self.is_marked(children[children.len() - 2], Noted::Formed, depth + 1),
            _ => {}
        }
        let is_incompatible = |&part: &Term| match self.terms.kind(part) {
            Kind::DynTrait(id, _) => !self.items.allows_objects(id),
            _ => false,
        };
        let is_right = match kind {
            Kind::Array | Kind::Slice | Kind::Pattern(_) => self.is_sized_or_open(children[0], depth),
            Kind::Tuple => children
                .split_last()
                .is_none_or(|(_, first)| first.iter().all(|&t| self.is_sized_or_open(t, depth))),
            Kind::Dyn => !children[1..].iter().any(is_incompatible),
            _ => true,
        };
        is_right && children.iter().all(|&t| self.is_marked(t, Noted::Formed, depth + 1))
    }
    fn is_sized_or_open(&mut self, term: Term, depth: u32) -> bool {
        self.terms.is_open(term) || self.is_marked(term, Noted::Sized, depth + 1)
    }

    // ---- types with variables

    /// Whether a type with variables makes sense, as far as they are known: `Some(false)` if that hangs on variables
    /// only, `None` if there is more to ask.
    pub(super) fn is_formed_so_far(&mut self, term: Term, env: EnvId) -> Option<bool> {
        let can_say = self.uses_marks() && self.mode == Mode::Check && self.rules == Rules::Old;
        if !can_say || !self.has_sized_parameters(term, env) {
            return None;
        }
        self.is_formed_in(term, env, 0)
    }
    fn is_formed_in(&mut self, term: Term, env: EnvId, depth: u32) -> Option<bool> {
        const ODD: Flags = Flags::ERROR.or(Flags::PLACEHOLDER).or(Flags::SLOT);
        const DEEPEST: u32 = 8;
        if !self.terms.has(term, Flags::VAR) {
            let holds = self.may_rely_on(term, Noted::Formed)
                || self.terms.has(term, Flags::ASSOC) && {
                    let goal = self.terms.make(Kind::WellFormed, &[term]);
                    self.surely_holds(goal, env)
                };
            return holds.then_some(true);
        }
        if self.terms.has(term, ODD) || depth > DEEPEST || self.terms.is_open(term) {
            return None;
        }
        let children = self.children_of(term);
        let mut hangs_on_variables = false;
        match self.terms.kind(term) {
            Kind::TypeVar(_) | Kind::ConstVar(_) => return Some(false),
            Kind::IntVar(_) | Kind::FloatVar(_) => return Some(true),
            Kind::Ref(_) | Kind::Pointer(_) | Kind::FnPointer(..) => {}
            Kind::Array | Kind::Slice => hangs_on_variables |= !self.is_sized_so_far(children[0], env)?,
            Kind::Tuple => {
                for &child in &children[..children.len() - 1] {
                    hangs_on_variables |= !self.is_sized_so_far(child, env)?;
                }
            }
            Kind::Adt(id) => {
                for &clause in self.items.adt(id).map_or(&[][..], |a| a.clauses) {
                    hangs_on_variables |= !self.holds_so_far(clause, &children, env)?;
                }
            }
            _ => return None,
        }
        for &child in children.iter() {
            hangs_on_variables |= !self.is_formed_in(child, env, depth + 1)?;
        }
        Some(!hangs_on_variables)
    }
    fn is_sized_so_far(&mut self, term: Term, env: EnvId) -> Option<bool> {
        if self.is_type_var(term) {
            return Some(false);
        }
        let holds = self.may_rely_on(term, Noted::Sized)
            || self.terms.has(term, Flags::ASSOC) && !self.terms.has(term, Flags::VAR) && {
                let goal = self.sized_goal(term);
                self.surely_holds(goal, env)
            };
        holds.then_some(true)
    }
    /// The same for a bound of a declaration.
    fn holds_so_far(&mut self, clause: Scheme, arguments: &[Term], env: EnvId) -> Option<bool> {
        match self.terms.kind(clause.erased) {
            Kind::Outlives | Kind::TypeOutlives => Some(true),
            kind if self.is_the_trait_sized(kind) => match self.terms.kind(self.terms.child(clause.erased, 0)) {
                Kind::Param(i) => self.is_sized_so_far(arguments[i as usize], env),
                _ => None,
            },
            Kind::Trait(_) => {
                let goal = self.instantiate(clause, arguments);
                if self.waits_for(goal).is_some() {
                    return Some(false);
                }
                let known = self.known_at(goal, env, 1);
                known.is_some_and(|k| k.verdict == Verdict::Yes).then_some(true)
            }
            _ => None,
        }
    }
    /// Whether a goal without variables, but with associated types that must be looked at, holds.
    fn surely_holds(&mut self, goal: Term, env: EnvId) -> bool {
        self.probe(Pending::new(goal, env).at_depth(1)) == Verdict::Yes
    }
}
