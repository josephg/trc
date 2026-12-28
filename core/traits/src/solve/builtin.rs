//! What the compiler knows about types without any impl: sizes, copies, auto traits, callables, coroutines.
use super::{
    assoc::Projected,
    confirm::{Candidate, How},
    select::BuiltIn,
    Asker, Gap, Own, Pending,
};
use crate::{heads::*, ids::*, items::*, known::*, term::*};

/// What a type can be called with, as a tuple, and what that gives.
struct Callable {
    input: Term,
    output: Term,
}

/// The last children of a closure's type: how it may be called, its signature as a function pointer, and its captures
/// as a tuple.
pub(super) struct ClosureParts {
    kind: Term,
    signature: Term,
    pub captures: Term,
}

/// Those of an `async` closure: another one stands behind its captures.
fn async_closure_captures(children: &[Term]) -> Term {
    children[children.len() - 2]
}

pub(super) fn closure_parts(children: &[Term]) -> ClosureParts {
    let [.., kind, signature, captures] = *children else {
        unreachable!("a closure has three parts")
    };
    ClosureParts { kind, signature, captures }
}

/// The last children of a coroutine's type.
pub(super) struct CoroutineParts<'a> {
    /// Those of what it stands in.
    outer: &'a [Term],
    resume: Term,
    yields: Term,
    returns: Term,
    captures: Term,
}

fn coroutine_parts(children: &[Term]) -> CoroutineParts<'_> {
    let [outer @ .., _kind, resume, yields, returns, captures] = children else {
        unreachable!("a coroutine has five parts")
    };
    CoroutineParts { outer, resume: *resume, yields: *yields, returns: *returns, captures: *captures }
}

fn nothing() -> BuiltIn {
    BuiltIn::Candidates(vec![])
}
fn one(candidate: Candidate) -> BuiltIn {
    BuiltIn::Candidates(vec![candidate])
}
fn surely() -> BuiltIn {
    one(Candidate::if_all(vec![]))
}

impl<I: Items> Asker<'_, I> {
    /// The rule that these types have the trait.
    fn if_all_have(&mut self, id: TraitId, types: &[Term]) -> BuiltIn {
        let goals = types.iter().map(|&t| self.terms.make(Kind::Trait(id), &[t])).collect();
        one(Candidate::if_all(goals))
    }
    /// A coroutine that the body itself defines: what it keeps is not known yet.
    fn is_own_coroutine(&self, me: Term) -> bool {
        matches!(self.terms.kind(me), Kind::Coroutine(id) if self.own.contains(&Own::Coroutine(id)))
    }

    /// Built-in candidates for a goal `me: Trait<..>`.
    pub(super) fn built_in(&mut self, its_trait: &Trait, id: TraitId, goal: Term, me: Term) -> BuiltIn {
        if its_trait.is_alias {
            let arguments = self.children_of(goal);
            let goals = its_trait.supers.iter().map(|&s| self.instantiate(s, &arguments)).collect();
            return one(Candidate::if_all(goals).uncertain());
        }
        let kind = self.terms.kind(me);
        let children = self.children_of(me);
        match (its_trait.lang, kind) {
            (Some(LangTrait::Unpin), Kind::Coroutine(id)) => {
                if self.items.coroutine(id).is_some_and(|c| c.is_movable) {
                    one(Candidate::if_all(vec![]).uncertain())
                } else {
                    nothing()
                }
            }
            (None | Some(LangTrait::Unpin), _) if its_trait.is_auto => self.auto_trait(id, me, &children),
            (None | Some(LangTrait::Unpin), _) => nothing(),
            (Some(lang), _) => self.lang_trait(lang, id, goal, me, &children),
        }
    }
    fn lang_trait(&mut self, lang: LangTrait, id: TraitId, goal: Term, me: Term, children: &[Term]) -> BuiltIn {
        let kind = self.terms.kind(me);
        match lang {
            LangTrait::Sized | LangTrait::MetaSized => self.is_sized(lang == LangTrait::MetaSized, id, me, children),
            LangTrait::Copy | LangTrait::Clone => self.is_copy(id, me, children),
            LangTrait::DiscriminantKind | LangTrait::Pointee | LangTrait::Destruct => surely(),
            LangTrait::Tuple if kind == Kind::Tuple => surely(),
            LangTrait::FnPtr if matches!(kind, Kind::FnPointer(..)) => surely(),
            LangTrait::Tuple | LangTrait::FnPtr => nothing(),
            LangTrait::NoDrop => match kind {
                Kind::Ref(_) => surely(),
                Kind::Adt(adt) if self.items.adt(adt).is_some_and(|a| a.is_manually_drop) => surely(),
                Kind::Tuple => self.if_all_have(id, children),
                Kind::Array => self.if_all_have(id, &children[..1]),
                _ => {
                    let copy = self.items.lang().copy.expect("the trait `Copy`");
                    self.if_all_have(copy, &[me])
                }
            },
            LangTrait::Transmute | LangTrait::Field | LangTrait::TryAsDyn => {
                self.gap(Gap::OddTrait);
                BuiltIn::Unknown
            }
            LangTrait::Fn(wanted) => self.is_fn(wanted, goal, me, children),
            LangTrait::AsyncFn(wanted) => self.is_async_fn(wanted, goal, me, children),
            LangTrait::AsyncFnKindHelper => {
                self.gap(Gap::AsyncClosure);
                BuiltIn::Unknown
            }
            LangTrait::Future => self.is_coroutine(CoroutineKind::Async, goal, me, children),
            LangTrait::Iterator | LangTrait::FusedIterator => self.is_coroutine(CoroutineKind::Gen, goal, me, children),
            LangTrait::AsyncIterator => self.is_coroutine(CoroutineKind::AsyncGen, goal, me, children),
            LangTrait::Coroutine => self.is_coroutine(CoroutineKind::Coroutine, goal, me, children),
            LangTrait::Unsize => {
                let to = self.shallow(self.terms.child(goal, 1));
                self.unsize(id, me, to)
            }
            LangTrait::Unpin => nothing(),
        }
    }

    fn is_sized(&mut self, meta: bool, id: TraitId, me: Term, children: &[Term]) -> BuiltIn {
        match self.terms.kind(me) {
            Kind::Primitive(Primitive::Str) | Kind::Slice | Kind::Dyn => {
                if meta {
                    surely()
                } else {
                    nothing()
                }
            }
            Kind::Foreign(_) | Kind::Param(_) | Kind::Assoc(_) | Kind::Opaque(_) | Kind::Alias(_) | Kind::Error => {
                nothing()
            }
            Kind::Tuple => self.if_all_have(id, children.last().map_or(&[], std::slice::from_ref)),
            Kind::Pattern(_) => self.if_all_have(id, children),
            Kind::Adt(adt) => {
                self.note(Read::Fields(adt));
                let what_counts = self.items.adt(adt).and_then(|a| if meta { a.meta_sized } else { a.sized });
                match what_counts {
                    Some(part) => {
                        let part = self.instantiate(part, children);
                        self.if_all_have(id, &[part])
                    }
                    None => surely(),
                }
            }
            _ => surely(),
        }
    }
    fn is_copy(&mut self, id: TraitId, me: Term, children: &[Term]) -> BuiltIn {
        let captures = match self.terms.kind(me) {
            Kind::Function(_) | Kind::FnPointer(..) => return surely(),
            Kind::Tuple | Kind::Pattern(_) => return self.if_all_have(id, children),
            Kind::Closure(_) => closure_parts(children).captures,
            Kind::AsyncClosure(_) => async_closure_captures(children),
            Kind::Coroutine(_) if self.is_own_coroutine(me) => return BuiltIn::Unknown,
            _ => return nothing(),
        };
        let captures = self.shallow(captures);
        if self.is_type_var(captures) {
            BuiltIn::Unknown
        } else {
            self.if_all_have(id, &[captures])
        }
    }

    // ---- callables

    /// How a closure may be called, once that is known: it is written as an integer type.
    fn closure_kind(&self, kind: Term) -> Option<ClosureKind> {
        match self.terms.kind(self.shallow(kind)) {
            Kind::Primitive(Primitive::I8) => Some(ClosureKind::Fn),
            Kind::Primitive(Primitive::I16) => Some(ClosureKind::FnMut),
            Kind::Primitive(Primitive::I32) => Some(ClosureKind::FnOnce),
            _ => None,
        }
    }
    fn is_fn(&mut self, wanted: ClosureKind, goal: Term, me: Term, children: &[Term]) -> BuiltIn {
        let kind = self.terms.kind(me);
        let gives_sized = match kind {
            Kind::Function(_) | Kind::FnPointer(..) => true,
            Kind::Closure(_) => {
                match self.closure_kind(closure_parts(children).kind) {
                    None if wanted != ClosureKind::FnOnce => return BuiltIn::Unknown,
                    Some(is) if is > wanted => return nothing(),
                    _ => {}
                }
                self.rules == Rules::New
            }
            Kind::AsyncClosure(_) => {
                self.gap(Gap::AsyncClosure);
                return BuiltIn::Unknown;
            }
            _ => return nothing(),
        };
        let Some(Callable { input, output }) = self.callable(me) else {
            // The signature of a closure may still be open.
            return if matches!(kind, Kind::Closure(_)) {
                BuiltIn::Unknown
            } else {
                nothing()
            };
        };
        let goals = if gives_sized {
            vec![self.sized_goal(output)]
        } else {
            vec![]
        };
        one(Candidate::built_in(vec![(self.terms.child(goal, 1), input)], goals))
    }
    fn is_async_fn(&mut self, wanted: ClosureKind, goal: Term, me: Term, children: &[Term]) -> BuiltIn {
        match self.terms.kind(me) {
            Kind::Function(_) | Kind::FnPointer(..) => {}
            Kind::Closure(_) => {
                if self.closure_kind(closure_parts(children).kind).is_some_and(|is| is > wanted) {
                    return nothing();
                }
            }
            Kind::AsyncClosure(_) => {
                self.gap(Gap::AsyncClosure);
                return BuiltIn::Unknown;
            }
            _ => return nothing(),
        }
        let Some(Callable { input, output }) = self.callable(me) else {
            return nothing();
        };
        let future = self.items.lang().future.expect("the trait `Future`");
        let goals = vec![self.sized_goal(output), self.terms.make(Kind::Trait(future), &[output])];
        one(Candidate::built_in(vec![(self.terms.child(goal, 1), input)], goals))
    }
    /// How a function, function pointer or closure can be called, with some lifetimes for its own.
    fn callable(&mut self, me: Term) -> Option<Callable> {
        let children = self.children_of(me);
        let is_closure = matches!(self.terms.kind(me), Kind::Closure(_));
        let signature = match self.terms.kind(me) {
            Kind::Function(id) => {
                let Some(function) = self.items.signature(id) else {
                    self.gap(Gap::UnknownFunction);
                    return None;
                };
                if !function.is_callable {
                    return None;
                }
                self.instantiate(function.signature, &children)
            }
            Kind::FnPointer(..) => me,
            Kind::Closure(_) => self.shallow(closure_parts(&children).signature),
            _ => return None,
        };
        let Kind::FnPointer(header, lifetimes) = self.terms.kind(signature) else {
            return None;
        };
        if !is_closure && (!header.safe || header.variadic) {
            return None;
        }
        let some = self.some_lifetimes(lifetimes);
        let types: Vec<Term> = self.children_of(signature).iter().map(|&t| self.terms.open(t, &some)).collect();
        let (&output, inputs) = types.split_last()?;
        // A closure's signature has them as a tuple already.
        let input = if is_closure {
            inputs[0]
        } else {
            self.terms.make(Kind::Tuple, inputs)
        };
        Some(Callable { input, output })
    }

    fn is_coroutine(&mut self, wanted: CoroutineKind, goal: Term, me: Term, children: &[Term]) -> BuiltIn {
        let Kind::Coroutine(id) = self.terms.kind(me) else {
            return nothing();
        };
        if !self.items.coroutine(id).is_some_and(|c| c.kind == wanted) {
            return nothing();
        }
        if wanted == CoroutineKind::Coroutine {
            let resume = coroutine_parts(children).resume;
            return one(Candidate::built_in(vec![(self.terms.child(goal, 1), resume)], vec![]));
        }
        one(Candidate::if_all(vec![]).uncertain())
    }

    // ---- auto traits

    /// A type has an auto trait if all that it holds has it, unless an impl speaks of the type.
    fn auto_trait(&mut self, id: TraitId, me: Term, children: &[Term]) -> BuiltIn {
        let kind = self.terms.kind(me);
        let mut parts: Vec<Term> = vec![];
        match kind {
            Kind::Dyn | Kind::Param(_) | Kind::Assoc(_) | Kind::Alias(_) | Kind::Foreign(_) => return nothing(),
            Kind::IntVar(_) | Kind::FloatVar(_) => return BuiltIn::Unknown,
            Kind::Coroutine(_) if self.is_own_coroutine(me) => return BuiltIn::Unknown,
            Kind::Opaque(opaque) => {
                if self.own.contains(&Own::Opaque(opaque)) {
                    return BuiltIn::Unknown;
                }
                self.note(Read::Hidden(opaque));
                let Some(hidden) = self.items.opaque(opaque).and_then(|o| o.hidden) else {
                    self.gap(Gap::HiddenTypeUnknown);
                    return BuiltIn::Unknown;
                };
                parts.push(self.instantiate(hidden, children));
            }
            Kind::Witness(coroutine) => {
                let Some(coroutine) = self.items.coroutine(coroutine) else {
                    return BuiltIn::Unknown;
                };
                parts.extend(coroutine.hidden.iter().map(|&h| self.instantiate(h, children)));
            }
            _ => {
                if self.has_impl_for_head(id, me) {
                    return nothing();
                }
                match self.parts_that_count(kind, children, &mut parts) {
                    Ok(()) => {}
                    Err(answer) => return answer,
                }
            }
        }
        let parts: Vec<Term> = parts.into_iter().map(|t| self.without_bound_lifetimes(t)).collect();
        let goals = parts.iter().map(|&t| self.terms.make(Kind::Trait(id), &[t])).collect();
        one(Candidate::if_all(goals).uncertain())
    }
    /// An impl whose head may be this one takes the rule away, whatever its conditions.
    fn has_impl_for_head(&mut self, id: TraitId, me: Term) -> bool {
        if let Some(head) = Head::of(&self.terms, me) {
            self.note(Read::Bucket(id, head));
            if !self.items.impls(id, Some(head)).is_empty() {
                return true;
            }
        }
        self.note(Read::Blanket(id));
        !self.items.impls(id, None).is_empty()
    }
    /// The types that a type holds, or the answer if that does not come from them.
    fn parts_that_count(&mut self, kind: Kind, children: &[Term], parts: &mut Vec<Term>) -> Result<(), BuiltIn> {
        match kind {
            Kind::Primitive(Primitive::Str) => {
                let bytes = self.terms.global.primitive(Primitive::U8);
                parts.push(self.terms.make(Kind::Slice, &[bytes]));
            }
            Kind::Primitive(_) | Kind::Function(_) | Kind::FnPointer(..) => {}
            Kind::Pointer(_) | Kind::Slice | Kind::Pattern(_) | Kind::Array | Kind::UnsafeBinder(_) => {
                parts.push(children[0])
            }
            Kind::Ref(_) => parts.push(children[1]),
            Kind::Tuple => parts.extend(children),
            Kind::Closure(_) => parts.push(closure_parts(children).captures),
            Kind::AsyncClosure(_) => parts.push(async_closure_captures(children)),
            Kind::Coroutine(id) => {
                let CoroutineParts { outer, captures, .. } = coroutine_parts(children);
                parts.push(captures);
                parts.push(self.terms.make(Kind::Witness(id), outer));
            }
            Kind::Adt(id) => {
                self.note(Read::Fields(id));
                let Some(adt) = self.items.adt(id) else {
                    self.gap(Gap::UnknownType);
                    return Err(BuiltIn::Unknown);
                };
                if adt.has_unsafe_fields {
                    return Err(nothing());
                }
                if adt.is_phantom {
                    parts.extend(children.iter().filter(|&&t| !self.terms.kind(t).is_lifetime()));
                } else {
                    for &field in &adt.fields {
                        let field = self.instantiate(field, children);
                        if !parts.contains(&field) {
                            parts.push(field);
                        }
                    }
                }
            }
            _ => {
                self.gap(Gap::AutoTraitOfOddType);
                return Err(BuiltIn::Unknown);
            }
        }
        Ok(())
    }
    /// A type that stood under the binder of a witness is judged with any lifetimes for those.
    fn without_bound_lifetimes(&mut self, term: Term) -> Term {
        if !self.terms.is_open(term) {
            return term;
        }
        self.terms.map(term, &mut |terms, t, depth| {
            let node = terms.node(t);
            if u16::from(node.outer) <= depth {
                return Some(t);
            }
            matches!(node.kind, Kind::Bound(outwards, _) if outwards >= depth).then(|| terms.global.erased())
        })
    }

    // ---- associated types

    pub(super) fn value_built_in(
        &mut self,
        lang: Option<LangAssoc>,
        me: Term,
        goal: Term,
        p: &Pending,
        by: &Candidate,
    ) -> Projected {
        let children = self.children_of(me);
        let kind = self.terms.kind(me);
        let is = |value| Projected::Is(value, vec![]);
        match lang {
            Some(LangAssoc::FnOnceOutput) => {
                let Some(Callable { input, output }) = self.callable(me) else {
                    return Projected::Ambiguous;
                };
                let mut goals = vec![];
                let input = self.normalize(input, p, &mut goals);
                if !self.unify(input, self.terms.child(goal, 1)) {
                    return Projected::No;
                }
                if let How::Goals { goals: more, .. } = &by.how {
                    goals.extend(more.iter().map(|&goal| p.nested(goal)));
                }
                Projected::Is(output, goals)
            }
            Some(LangAssoc::FutureOutput | LangAssoc::CoroutineReturn) => is(coroutine_parts(&children).returns),
            Some(LangAssoc::CoroutineYield) => is(coroutine_parts(&children).yields),
            Some(LangAssoc::Discriminant) => {
                let global = self.terms.global;
                match kind {
                    Kind::Param(_) | Kind::Assoc(_) | Kind::Opaque(_) | Kind::Alias(_) => Projected::Rigid,
                    Kind::Adt(id) => {
                        let own = self.items.adt(id).and_then(|a| a.discriminant);
                        is(own.unwrap_or(global.primitive(Primitive::U8)))
                    }
                    Kind::Coroutine(_) => is(global.primitive(Primitive::U32)),
                    _ => is(global.primitive(Primitive::U8)),
                }
            }
            Some(LangAssoc::Metadata) => self.metadata(me, p),
            Some(LangAssoc::OfAsyncFn) | None => match kind {
                // The item of an iterator.
                Kind::Coroutine(_) => is(coroutine_parts(&children).yields),
                _ => {
                    self.gap(Gap::BuiltInAssocType);
                    Projected::Ambiguous
                }
            },
        }
    }
    /// What a pointer to the type carries: that of its last field.
    fn metadata(&mut self, me: Term, p: &Pending) -> Projected {
        let mut goals = vec![];
        let mut last = self.shallow(me);
        loop {
            let children = self.children_of(last);
            last = match self.terms.kind(last) {
                Kind::Adt(id) => {
                    let Some(field) = self.items.adt(id).and_then(|a| a.last) else {
                        break;
                    };
                    let field = self.instantiate(field, &children);
                    self.normalize(field, p, &mut goals)
                }
                Kind::Tuple if !children.is_empty() => children[children.len() - 1],
                _ => break,
            };
            last = self.shallow(last);
        }
        let global = self.terms.global;
        match self.terms.kind(last) {
            Kind::Primitive(Primitive::Str) | Kind::Slice => Projected::Is(global.primitive(Primitive::Usize), goals),
            Kind::Dyn => match self.items.lang().dyn_metadata {
                Some(id) => Projected::Is(self.terms.make(Kind::Adt(id), &[last]), goals),
                None => Projected::Rigid,
            },
            Kind::TypeVar(_) => Projected::Ambiguous,
            Kind::Param(_) | Kind::Assoc(_) | Kind::Opaque(_) => {
                let sized = self.sized_goal(last);
                if !sized.is_local() && self.answer(sized, p.env, p.depth + 1).verdict == Verdict::Yes {
                    Projected::Is(global.unit(), goals)
                } else {
                    Projected::Rigid
                }
            }
            _ => Projected::Is(global.unit(), goals),
        }
    }
}
