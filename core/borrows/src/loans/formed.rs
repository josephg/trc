//! What a type says of lifetimes by being there: in `&'a &'b T` the second one lives longer. And of a type that nobody
//! looks behind, which of its lifetimes may matter as long as there is a value.
use super::regions::{Region, Regions, Why};
use derust_body::door::Door;
use derust_traits::ids::{AdtId, TraitId};
use derust_traits::items::{Items, Scheme};
use derust_traits::term::{Flags, Kind, Term};
use std::rc::Rc;

/// Everything in the first one, a type or a lifetime, lives as long as the second.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Implied(Term, Term);

impl<W: Door> Regions<'_, W> {
    /// What must hold for the type to make sense. rustc: `implied_outlives_bounds`.
    pub fn formed(&mut self, ty: Term) -> Vec<[Region; 2]> {
        let mut implied = vec![];
        self.add_implied(ty, &mut implied);
        let mut found = vec![];
        for Implied(longer, shorter) in implied {
            // By what the associated types in it are.
            let before = self.edges.len();
            let longer = self.normal(longer, None, Why::Other);
            for edge in &self.edges[before..] {
                found.push([edge.longer, edge.shorter])
            }
            let shorter_term = shorter;
            let Some(shorter) = self.region(shorter) else { continue };
            for part in self.asker.parts_that_outlive(longer) {
                // Of a type that nobody looks behind: `known_outlives` has it.
                if let Kind::Assoc(_) | Kind::Opaque(_) = self.asker.terms.kind(part) {
                    self.known_outlives.push(Implied(part, shorter_term));
                    continue;
                }
                found.extend(self.region(part).map(|longer| [longer, shorter]))
            }
        }
        found
    }
    fn add_implied(&mut self, ty: Term, to: &mut Vec<Implied>) {
        // `T: 'static` may be said of a parameter alone.
        if !self.has_lifetimes(ty) && !self.asker.terms.has(ty, Flags::PARAM) {
            return;
        }
        let children = self.asker.terms.children(ty).to_vec();
        let mut said = |r: &mut Self, all: &[Implied]| {
            for Implied(longer, shorter) in all {
                let [longer, shorter] = [longer, shorter]
                    .map(|term| r.asker.written_with(Scheme { erased: *term, written: *term }, &children));
                to.push(Implied(longer, shorter))
            }
        };
        match self.asker.terms.kind(ty) {
            Kind::Ref(_) => to.push(Implied(children[1], children[0])),
            Kind::Adt(id) => {
                let of_it = self.implied_by_type(id);
                said(self, &of_it)
            }
            Kind::Assoc(id) => {
                let row = self.items.assoc(id);
                let mut clauses = row.map_or(vec![], |row| row.clauses.clone());
                let of_trait = row.and_then(|row| Items::trait_(self.items, row.of));
                clauses.extend(of_trait.into_iter().flat_map(|row| &row.clauses));
                let of_it = self.implied_among(&clauses);
                said(self, &of_it)
            }
            Kind::Closure(_) => return,
            // `dyn A<'a> + 'b` with `trait A<'a>: 'a` says that `'b: 'a`.
            Kind::Dyn => {
                for part in &children {
                    let Kind::DynTrait(id, 0) = self.asker.terms.kind(*part) else { continue };
                    let mut goal = vec![ty];
                    goal.extend_from_slice(self.asker.terms.children(*part));
                    let goal = self.asker.terms.make(Kind::Trait(id), &goal);
                    let shorter = self.demanded_by(id, goal);
                    to.extend(shorter.into_iter().map(|shorter| Implied(children[0], shorter)));
                    // `trait A<'a, T>: B<Item = &'a T>`: the object is what it says of `Item`, too.
                    if self.objects_around.contains(&ty) || self.objects_around.len() > 8 {
                        continue;
                    }
                    self.objects_around.push(ty);
                    for goal in self.with_all_above(goal) {
                        let Kind::Trait(id) = self.asker.terms.kind(goal) else { continue };
                        let args = self.asker.terms.children(goal).to_vec();
                        for clause in Items::trait_(self.items, id).map_or(vec![], |row| row.clauses.clone()) {
                            if self.asker.terms.kind(clause.written) == Kind::Equal {
                                let said = self.asker.written_with(clause, &args);
                                self.add_implied(self.asker.terms.child(said, 1), to)
                            }
                        }
                    }
                    self.objects_around.pop();
                }
            }
            // What these bind has no name out here, but `dyn Fn(&'a T)` says that `T: 'a`.
            Kind::FnPointer(..) | Kind::DynTrait(..) | Kind::DynAssoc(..) | Kind::UnsafeBinder(_) => {
                let before = to.len();
                children.into_iter().for_each(|child| self.add_implied(child, to));
                let within = to.split_off(before);
                let terms = &self.asker.terms;
                let has_name = |Implied(longer, shorter): &Implied| !terms.is_open(*longer) && !terms.is_open(*shorter);
                return to.extend(within.into_iter().filter(has_name));
            }
            _ => {}
        }
        children.into_iter().for_each(|child| self.add_implied(child, to))
    }
    fn outlives_among(&self, clauses: &[Scheme]) -> Vec<Implied> {
        let terms = &self.asker.terms;
        let is_it = |term: &Term| matches!(terms.kind(*term), Kind::Outlives | Kind::TypeOutlives);
        let all = clauses.iter().map(|clause| clause.written).filter(is_it);
        all.map(|clause| Implied(terms.child(clause, 0), terms.child(clause, 1)))
            .collect()
    }
    /// The same with what the traits among them demand of their own parameters.
    fn implied_among(&mut self, clauses: &[Scheme]) -> Vec<Implied> {
        let mut all = self.outlives_among(clauses);
        for clause in clauses {
            let Kind::Trait(id) = self.asker.terms.kind(clause.written) else {
                continue;
            };
            let args = self.asker.terms.children(clause.written).to_vec();
            let of_trait = Items::trait_(self.items, id).map_or(vec![], |row| self.outlives_among(&row.clauses));
            for Implied(longer, shorter) in of_trait {
                let [longer, shorter] = [longer, shorter]
                    .map(|term| self.asker.written_with(Scheme { erased: term, written: term }, &args));
                all.push(Implied(longer, shorter))
            }
        }
        all
    }
    /// What its declaration demands, and what its fields do without anybody saying so. rustc: `inferred_outlives_of`.
    fn implied_by_type(&mut self, id: AdtId) -> Rc<[Implied]> {
        if let Some(known) = self.of_adts.get(&id) {
            return known.clone();
        }
        let Some(row) = Items::adt(self.items, id) else {
            return Rc::new([]);
        };
        const MOST_ROUNDS: usize = 8;
        let own = self.implied_among(&row.clauses);
        let mut all: Rc<[Implied]> = own.clone().into();
        // A type that has itself in it is asked again with what is known by then.
        for _ in 0..MOST_ROUNDS {
            self.of_adts.insert(id, all.clone());
            let mut found = own.clone();
            for field in &row.fields {
                self.add_implied(field.written, &mut found)
            }
            let mut each: Vec<Implied> = vec![];
            for one in found {
                if one.0 != one.1 && !each.contains(&one) {
                    each.push(one)
                }
            }
            let is_done = each.len() == all.len();
            all = each.into();
            if is_done {
                break;
            }
        }
        self.of_adts.insert(id, all.clone());
        all
    }

    /// The parts of a type whose lifetimes must be there as long as a value of it is. Of an associated or opaque type
    /// that lives at least as long as something it is only that. rustc: `FreeRegionsVisitor`.
    pub fn alive_in(&mut self, ty: Term) -> Vec<Term> {
        if !self.asker.terms.has(ty, Flags::ASSOC.or(Flags::OPAQUE)) {
            return vec![ty];
        }
        let mut parts = vec![];
        self.add_alive(ty, &mut parts);
        parts
    }
    fn add_alive(&mut self, ty: Term, to: &mut Vec<Term>) {
        if !self.has_lifetimes(ty) {
            return;
        }
        let children = self.asker.terms.children(ty).to_vec();
        match self.asker.terms.kind(ty) {
            Kind::Assoc(_) | Kind::Opaque(_) => {}
            kind if kind.is_lifetime() => return to.push(ty),
            _ => return children.into_iter().for_each(|child| self.add_alive(child, to)),
        }
        let mut shorter = self.lives_at_least(ty);
        if shorter.iter().any(|than| self.asker.terms.kind(*than) == Kind::Static) {
            return;
        }
        shorter.dedup();
        match shorter[..] {
            [only] => to.push(only),
            _ => children.into_iter().for_each(|child| self.add_alive(child, to)),
        }
    }
    /// The lifetimes for which an associated or opaque type is there for sure: by its own bounds, those of the traits
    /// that they name, and those in scope.
    fn lives_at_least(&mut self, ty: Term) -> Vec<Term> {
        let mut shorter = self.declared_to_last(ty);
        shorter.extend(self.known_to_last(ty));
        shorter
    }
    /// Those in scope.
    pub fn known_to_last(&mut self, ty: Term) -> Vec<Term> {
        let mut shorter = vec![];
        for Implied(of, than) in self.known_outlives.clone() {
            shorter.extend(self.fits(of, ty).then_some(than))
        }
        shorter
    }
    /// Those of the type itself and of the traits that they name.
    pub fn declared_to_last(&mut self, ty: Term) -> Vec<Term> {
        let bounds = match self.asker.terms.kind(ty) {
            Kind::Assoc(id) => self.items.assoc(id).map_or(vec![], |row| row.bounds.clone()),
            Kind::Opaque(id) => self.items.opaque(id).map_or(vec![], |row| row.bounds.clone()),
            _ => return vec![],
        };
        let children = self.asker.terms.children(ty).to_vec();
        let mut shorter = vec![];
        for bound in bounds {
            let bound = self.asker.written_with(bound, &children);
            let terms = &self.asker.terms;
            let inside = terms.inside_for(bound);
            match terms.kind(inside) {
                Kind::TypeOutlives => {
                    // Its own row says nothing of others here.
                    let (of, than) = (terms.child(inside, 0), terms.child(inside, 1));
                    shorter.extend((terms.kind(of) == terms.kind(ty)).then_some(than))
                }
                Kind::Trait(id) if terms.kind(terms.child(inside, 0)) == terms.kind(ty) => {
                    shorter.extend(self.demanded_by(id, inside))
                }
                _ => {}
            }
        }
        shorter
    }
    /// How long the trait says that whatever has it lives, for these arguments: `trait A<'a>: 'a`, or by one above it.
    fn demanded_by(&mut self, id: TraitId, goal: Term) -> Vec<Term> {
        if self.is_for_ever(id, 0) {
            return vec![self.asker.terms.make(Kind::Static, &[])];
        }
        let me = self.asker.terms.child(goal, 0);
        let mut found = vec![];
        for goal in self.with_all_above(goal) {
            let terms = &self.asker.terms;
            let Kind::Trait(id) = terms.kind(goal) else { continue };
            // `trait A where Self::B: 'a` is another matter.
            if terms.child(goal, 0) != me {
                continue;
            }
            let args = terms.children(goal).to_vec();
            for above in Items::trait_(self.items, id).map_or(vec![], |row| row.supers.clone()) {
                if self.asker.terms.kind(above.written) != Kind::TypeOutlives {
                    continue;
                }
                let above = self.asker.written_with(above, &args);
                let (of, than) = (self.asker.terms.child(above, 0), self.asker.terms.child(above, 1));
                if of != me {
                    continue;
                }
                // `for<'a> A<'a>`: as long as any lifetime.
                let is_any = matches!(self.asker.terms.kind(than), Kind::Bound(..));
                found.push(if is_any {
                    self.asker.terms.make(Kind::Static, &[])
                } else {
                    than
                })
            }
        }
        found
    }
    /// `T: A<'a>` and what the traits above say of `T`, with their lifetimes, which `Asker::supertraits` leaves out.
    pub fn with_all_above(&mut self, goal: Term) -> Vec<Term> {
        let mut all = vec![goal];
        let mut next = 0;
        while let Some(&goal) = all.get(next) {
            next += 1;
            let Kind::Trait(id) = self.asker.terms.kind(goal) else {
                continue;
            };
            let args = self.asker.terms.children(goal).to_vec();
            for above in Items::trait_(self.items, id).map_or(vec![], |row| row.supers.clone()) {
                if let Kind::Trait(_) = self.asker.terms.kind(self.asker.terms.inside_for(above.erased)) {
                    let above = self.asker.written_with(above, &args);
                    let above = self.for_static(above);
                    if !all.contains(&above) {
                        all.push(above)
                    }
                }
            }
        }
        all
    }
    /// What holds `for<'a>` holds for `'static`: `T: for<'a> A<'a>` with `trait A<'a>: 'a` lives for ever.
    pub fn for_static(&mut self, clause: Term) -> Term {
        let Kind::ForAll(count) = self.asker.terms.kind(clause) else {
            return clause;
        };
        let for_ever = self.asker.terms.make(Kind::Static, &[]);
        let inside = self.asker.terms.child(clause, 0);
        self.asker.terms.open(inside, &vec![for_ever; count.into()])
    }
    /// `trait A: 'static`, or by a trait above it.
    pub fn is_for_ever(&self, id: TraitId, depth: usize) -> bool {
        const DEEP: usize = 16;
        let terms = &self.asker.terms;
        let Some(row) = Items::trait_(self.items, id).filter(|_| depth < DEEP) else {
            return false;
        };
        row.supers.iter().any(|above| match terms.kind(above.written) {
            Kind::TypeOutlives => terms.kind(terms.child(above.written, 1)) == Kind::Static,
            Kind::Trait(above) => above != id && self.is_for_ever(above, depth + 1),
            _ => false,
        })
    }
    /// Whether the two are the same but for their lifetimes, whatever a `for<..>` around the first one binds.
    fn fits(&mut self, of: Term, ty: Term) -> bool {
        let any = self.asker.terms.global.erased();
        let mut plain = |term: Term| {
            self.asker
                .terms
                .map(term, &mut |terms, part, _| terms.kind(part).is_lifetime().then_some(any))
        };
        plain(of) == plain(ty)
    }
    /// The bounds in scope that say of a type how long it lives.
    pub fn knows(&mut self, clause: Term) {
        self.add_known(clause);
        self.known_by_bounds = self.known_outlives.len()
    }
    fn add_known(&mut self, clause: Term) {
        let inside = match self.asker.terms.kind(clause) {
            Kind::ForAll(count) => {
                let some: Vec<Term> = (0..count).map(|_| self.new_lifetime()).collect();
                let inside = self.asker.terms.child(clause, 0);
                self.asker.terms.open(inside, &some)
            }
            _ => clause,
        };
        let terms = &self.asker.terms;
        if let Kind::Trait(id) = terms.kind(inside) {
            // `T::Item: A` where `trait A: 'static`.
            let me = terms.child(inside, 0);
            let shorter = self.demanded_by(id, inside);
            self.known_outlives
                .extend(shorter.into_iter().map(|shorter| Implied(me, shorter)));
            return;
        }
        if terms.kind(inside) != Kind::TypeOutlives {
            return;
        }
        let (longer, shorter) = (terms.child(inside, 0), terms.child(inside, 1));
        self.known_outlives.push(Implied(longer, shorter));
        // `<T::As<'a> as Id>::S`, which is something else.
        let is = self.normal(longer, None, Why::Other);
        if is != longer {
            self.known_outlives.push(Implied(is, shorter))
        }
    }
}
