//! Do the lifetimes in a fn or constant of an impl go with those that the trait declares? The types are the same but for
//! these. What the trait promises to whoever calls the fn must be all that the impl takes for granted. rustc finds this
//! in `compare_impl_item.rs` with its borrow checker; here a walk over both types is enough, as there is no body. What
//! can't be compared, as an associated type stands in its way, says nothing.
use super::declared::{Header, Signature};
use super::judge::Judge;
use super::*;

/// "The first lives at least as long as the second."
type Outlives = (Term, Term);

/// What must hold between lifetimes, and what does.
struct Relating<'g> {
    g: &'g G,
    terms: Terms<'g>,
    known: Vec<Outlives>,
    asked: Vec<Outlives>,
    /// Lifetimes of the impl's fn that are found at each call.
    free: Vec<Term>,
}

impl Judge<'_> {
    /// `args`: what the trait's fn gets, with lifetimes, for the parameters of the impl's.
    pub(super) fn lifetimes_of_fn_fit(&mut self, of_impl: &Header, is: &Signature, asked: &Signature, args: &[Term], at: u32) {
        let g = self.g;
        let w = &g.answers().terms;
        let mut relating = Relating::new(g);
        let count = |pointer: Term| match w.kind(pointer) {
            Kind::FnPointer(_, count) => u32::from(count),
            _ => 0,
        };
        // Each caller chooses these for the trait's fn, so nothing is known of them, and those of the impl follow.
        let first = is.header.kinds.len() as u32;
        let chosen: Vec<Term> = (0..count(asked.pointer)).map(|n| w.make(Kind::Named(first + n), &[])).collect();
        let behind = first + chosen.len() as u32;
        relating.free = (0..count(is.pointer)).map(|n| w.make(Kind::Named(behind + n), &[])).collect();
        let free = relating.free.clone();
        let wanted: Vec<Term> = w
            .children(asked.pointer)
            .to_vec()
            .into_iter()
            .map(|part| {
                // The arguments first: what is chosen has numbers of the impl, not of the trait.
                let part = relating.with_args(part, args);
                relating.terms.open(part, &chosen)
            })
            .collect();
        let given: Vec<Term> = w.children(is.pointer).to_vec();
        let given: Vec<Term> = given.into_iter().map(|part| relating.terms.open(part, &free)).collect();
        if wanted == given && is.header.clauses.len() == of_impl.clauses.len() {
            return;
        }
        // What the types of the trait's fn need holds where it is called.
        wanted.iter().for_each(|ty| relating.implied_by(*ty));
        relating.known_by_header(of_impl);
        let own = asked.header.clauses.iter().copied();
        let mut own: Vec<Term> = own.map(|clause| relating.with_args(clause, args)).collect();
        relating.with_those_above(&mut own);
        own.iter().for_each(|clause| relating.known_by_clause(*clause));
        for clause in is.header.clauses.iter().filter(|clause| !of_impl.clauses.contains(clause)) {
            let is_told = match (w.kind(*clause), w.children(*clause)) {
                (Kind::Outlives, [longer, shorter]) => relating.is_known(*longer, *shorter),
                (Kind::TypeOutlives, [ty, lifetime]) if matches!(w.kind(*ty), Kind::Param(_)) => {
                    let says = |own: &Term| match (w.kind(*own), w.children(*own)) {
                        (Kind::TypeOutlives, [other, than]) => {
                            let mut is_in = false;
                            relating.terms.visit(*other, &mut |part| {
                                is_in |= part == *ty;
                                !is_in
                            });
                            is_in && relating.is_known(*than, *lifetime)
                        }
                        _ => false,
                    };
                    own.iter().chain(&of_impl.clauses).any(says) || relating.is_implied_for(&wanted, *ty)
                }
                _ => true,
            };
            if !is_told {
                return self.tell(CompileError::new(at, "impl has stricter requirements than trait").with_code(276));
            }
        }
        let last = given.len().min(wanted.len()).saturating_sub(1);
        for (n, (wanted, given)) in wanted.iter().zip(&given).enumerate() {
            // The impl takes what the trait gets, and gives what the trait promises.
            let (sub, sup) = if n == last { (*given, *wanted) } else { (*wanted, *given) };
            relating.relate(sub, sup, Variance::Covariant);
        }
        if !relating.holds() {
            self.tell(CompileError::new(at, "method not compatible with trait").with_code(308));
        }
    }
    /// The same for the types of a constant.
    pub(super) fn lifetimes_of_const_fit(&mut self, of_impl: &Header, is: Term, asked: Term, args: &[Term], at: u32) {
        let mut relating = Relating::new(self.g);
        let asked = relating.with_args(asked, args);
        if is == asked {
            return;
        }
        relating.known_by_header(of_impl);
        relating.relate(is, asked, Variance::Covariant);
        if !relating.holds() {
            self.tell(CompileError::new(at, "const not compatible with trait").with_code(308));
        }
    }
}

impl<'g> Relating<'g> {
    fn new(g: &'g G) -> Self {
        Relating { g, terms: Terms::new(&g.answers().terms), known: vec![], asked: vec![], free: vec![] }
    }
    /// A term for these arguments, with their lifetimes.
    fn with_args(&mut self, term: Term, args: &[Term]) -> Term {
        self.terms.map(term, &mut |terms, part, depth| match terms.kind(part) {
            Kind::Param(n) | Kind::Named(n) => args.get(n as usize).map(|arg| terms.inwards(*arg, depth)),
            _ => None,
        })
    }
    /// Adds what the traits in `clauses` ask of their `Self` themselves: `F: Any` says `F: 'static`.
    fn with_those_above(&mut self, clauses: &mut Vec<Term>) {
        let mut next = 0;
        while let Some(clause) = clauses.get(next).copied() {
            next += 1;
            let Kind::Trait(id) = self.terms.kind(clause) else { continue };
            let args = self.terms.children(clause).to_vec();
            for above in &self.g.header_of_trait(TraitId::at(id.0)).clauses {
                let is_of_self = self.terms.children(*above).first().is_some_and(|ty| self.terms.kind(*ty) == Kind::Param(0));
                if is_of_self {
                    let above = self.with_args(*above, &args);
                    if !clauses.contains(&above) {
                        clauses.push(above)
                    }
                }
            }
        }
    }
    fn lifetimes_in(&self, ty: Term) -> Vec<Term> {
        let mut found = vec![];
        self.terms.visit(ty, &mut |part| {
            if matches!(self.terms.kind(part), Kind::Named(_) | Kind::Static) {
                found.push(part)
            }
            true
        });
        found
    }
    fn known_by_header(&mut self, header: &Header) {
        header.clauses.iter().for_each(|clause| self.known_by_clause(*clause));
        for term in header.me.into_iter().chain(header.of.map(|of| of.1)) {
            self.implied_by(term)
        }
    }
    fn known_by_clause(&mut self, clause: Term) {
        match (self.terms.kind(clause), self.terms.children(clause)) {
            (Kind::Outlives, &[longer, shorter]) => self.known.push((longer, shorter)),
            (Kind::TypeOutlives, &[ty, shorter]) => {
                let longer = self.lifetimes_in(ty);
                self.known.extend(longer.into_iter().map(|longer| (longer, shorter)))
            }
            _ => {}
        }
    }
    /// What holds if this type makes sense: all in `&'a T` lives as long as `'a`.
    fn implied_by(&mut self, ty: Term) {
        let mut parts = vec![];
        self.terms.visit(ty, &mut |part| {
            parts.push(part);
            true
        });
        for part in parts {
            let children = self.terms.children(part).to_vec();
            match self.terms.kind(part) {
                Kind::Ref(_) => {
                    let longer = self.lifetimes_in(children[1]);
                    self.known.extend(longer.into_iter().map(|longer| (longer, children[0])))
                }
                Kind::Adt(id) => {
                    let clauses = &self.g.head_of_type(AdtId::at(id.0)).clauses;
                    for clause in clauses {
                        let clause = self.with_args(*clause, &children);
                        self.known_by_clause(clause)
                    }
                }
                _ => {}
            }
        }
    }
    /// Does one of these types say that `ty` outlives something, as `&'a T` does?
    fn is_implied_for(&self, types: &[Term], ty: Term) -> bool {
        types.iter().any(|whole| {
            let mut is_behind = false;
            self.terms.visit(*whole, &mut |part| {
                let is_around = matches!(self.terms.kind(part), Kind::Ref(_) | Kind::Adt(_));
                if is_around && part != ty {
                    self.terms.visit(part, &mut |inner| {
                        is_behind |= inner == ty;
                        true
                    })
                }
                !is_behind
            });
            is_behind
        })
    }
    /// What must hold for `sub` to be a subtype of `sup`.
    fn relate(&mut self, sub: Term, sup: Term, variance: Variance) {
        if sub == sup || variance == Variance::Bivariant {
            return;
        }
        let (a, b) = (self.terms.kind(sub), self.terms.kind(sup));
        if a.is_lifetime() && b.is_lifetime() {
            let is_free = |kind| matches!(kind, Kind::Named(_) | Kind::Static);
            if is_free(a) && is_free(b) {
                if variance != Variance::Contravariant {
                    self.asked.push((sub, sup))
                }
                if variance != Variance::Covariant {
                    self.asked.push((sup, sub))
                }
            }
            return;
        }
        let (of_sub, of_sup) = (self.terms.children(sub).to_vec(), self.terms.children(sup).to_vec());
        if std::mem::discriminant(&a) != std::mem::discriminant(&b) || of_sub.len() != of_sup.len() {
            return;
        }
        // An associated type of others may be the same one, or not.
        if matches!(a, Kind::Assoc(_) | Kind::Opaque(_) | Kind::Dyn) {
            return;
        }
        let variances = match (a, b) {
            (Kind::Adt(id), Kind::Adt(other)) if id == other => si::Items::variances(self.g, id),
            (Kind::Adt(_), _) => return,
            _ => &[],
        };
        let count = of_sub.len();
        for (n, (sub, sup)) in of_sub.into_iter().zip(of_sup).enumerate() {
            let inside = Variance::of_child(a, n, count, variances);
            self.relate(sub, sup, variance.within(inside))
        }
    }
    fn is_known(&self, longer: Term, shorter: Term) -> bool {
        reaches(&self.known, longer, |term| {
            term == shorter || self.terms.kind(term) == Kind::Static
        })
    }
    /// Does all that was asked follow from what is known? What the impl may choose is chosen so that it does.
    fn holds(&self) -> bool {
        let is_free = |term: &Term| self.free.contains(term);
        let from = self.asked.iter().map(|pair| pair.0).filter(|term| !is_free(term));
        from.into_iter().all(|longer| {
            // Wherever this leads by ways that the impl chooses.
            let mut wrong = false;
            let steps: Vec<Outlives> =
                self.asked.iter().filter(|pair| pair.0 == longer || is_free(&pair.0)).copied().collect();
            reaches(&steps, longer, |term| {
                wrong |= !is_free(&term) && !self.is_known(longer, term);
                false
            });
            !wrong
        })
    }
}

/// Is there a way by these pairs from `from` to something that is wanted? `from` itself counts, too.
fn reaches(pairs: &[Outlives], from: Term, mut is_wanted: impl FnMut(Term) -> bool) -> bool {
    let mut all = vec![from];
    let mut next = 0;
    while let Some(term) = all.get(next).copied() {
        if is_wanted(term) {
            return true;
        }
        next += 1;
        for (_, to) in pairs.iter().filter(|pair| pair.0 == term) {
            if !all.contains(to) {
                all.push(*to)
            }
        }
    }
    false
}
