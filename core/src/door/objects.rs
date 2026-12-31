//! What a type `dyn Trait` has to say: each associated type of the trait and of those above it, but for those that their
//! bounds tell and those that need a size. rustc: E0191, `check_for_required_assoc_items`.
use super::*;

impl G {
    /// The objects in a type.
    pub(super) fn objects_in(&self, ty: Term) -> Vec<Term> {
        let w = &self.terms;
        let mut found = vec![];
        if !ty.is_local() {
            Terms::new(w).visit(ty, &mut |part| {
                if w.kind(part) == Kind::Dyn {
                    found.push(part)
                }
                true
            });
        }
        found
    }
    /// The error of an object that leaves something out.
    pub(super) fn untold_in_object(&self, object: Term, at: u32) -> Option<CompileError> {
        let w = &self.terms;
        let parts = w.children(object);
        let of = parts.iter().find_map(|part| match w.kind(*part) {
            Kind::DynTrait(id, _) => Some(id),
            _ => None,
        })?;
        let asked = &self.items_of_object(of).0;
        if asked.is_empty() {
            return None;
        }
        let is_told = |id: &ids::AssocId| parts.iter().any(|part| matches!(w.kind(*part), Kind::DynAssoc(told, _) if told == *id));
        let left: Vec<ids::AssocId> = asked.iter().filter(|id| !is_told(id)).copied().collect();
        let of = self.trait_of(ATyId::at(left.first()?.0));
        let names: Vec<String> = left.iter().map(|id| format!("`{}`", self.name(self.atys[ATyId::at(id.0)].name))).collect();
        let what = match &names[..] {
            [one] => format!("associated type {one}"),
            [firsts @ .., last] => format!("associated types {} and {last}", firsts.join(", ")),
            [] => unreachable!("there is a first one"),
        };
        let msg = format!("the value of the {what} in `{}` must be specified", self.name(self.traits[of].name));
        Some(CompileError::new(at, msg).with_code(191))
    }
    /// What an object of this trait has to say, and what its bounds say already.
    pub(super) fn items_of_object(&self, of: ids::TraitId) -> &(Vec<ids::AssocId>, Vec<(ids::AssocId, Term)>) {
        self.answers().asked_of_objects.get(of.0, || {
            let w = &self.terms;
            let itself = self.header_of_trait(TraitId::at(of.0)).of.expect("a trait has one").1;
            let above = self.elaborated(vec![self.as_written(itself)]);
            let (mut asked, mut told) = (vec![], Vec::<(ids::AssocId, Term)>::new());
            // `where Self: Other` is what no object has if `Other` is of types with a size.
            let me = w.make(Kind::Param(0), &[]);
            let needs_more = |it: ATyId| {
                let row = si::Items::assoc(self, ids::AssocId(it.bits()));
                let is_of_sized = |clause: &Scheme| match w.kind(clause.erased) {
                    Kind::Trait(id) => self.self_sized(TraitId::at(id.0)),
                    _ => false,
                };
                row.is_some_and(|row| {
                    row.clauses.iter().any(|clause| self.subject(clause.erased) == me && is_of_sized(clause))
                })
            };
            for clause in above {
                let inside = Terms::new(w).inside_for(clause.erased);
                match w.kind(inside) {
                    Kind::Equal => {
                        if let Kind::Assoc(id) = w.kind(w.children(inside)[0]) {
                            told.push((id, w.children(inside)[1]))
                        }
                    }
                    Kind::Trait(id) => {
                        let x = &self.traits[TraitId::at(id.0)];
                        let is_asked = |it: &ATyId| {
                            let item = &self.atys[*it];
                            item.name != s::IMPL && !item.sized && item.np == 0 && self.own_life_count(*it) == 0 && !needs_more(*it)
                        };
                        let items = x.t0.run(x.nt).filter(is_asked).map(|it| ids::AssocId(it.bits()));
                        asked.extend(items.filter(|id| !asked.contains(id)).collect::<Vec<_>>())
                    }
                    _ => {}
                }
            }
            asked.retain(|id| !told.iter().any(|told| told.0 == *id));
            (asked, told)
        })
    }
}
