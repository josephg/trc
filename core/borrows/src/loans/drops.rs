//! Which lifetimes must still be there when a value is dropped. rustc: `dropck_outlives`.
use super::regions::Regions;
use derust_body::door::Door;
use derust_traits::heads::Head;
use derust_traits::ids::AdtId;
use derust_traits::term::{Flags, Kind, Term};
use rustc_hash::FxHashSet;

/// One that grows with each step inwards ends here. All others end by themselves, as each type is looked at once.
const DEEP: usize = 256;

impl<W: Door> Regions<'_, W> {
    /// The lifetimes themselves, and types of which nothing is known.
    pub fn needed_by_drop(&mut self, ty: Term) -> Vec<Term> {
        let mut needed = vec![];
        if self.has_lifetimes(ty) {
            self.add_needed(ty, &mut needed, &mut FxHashSet::default(), 0);
        }
        needed
    }
    /// Does the type have a `Drop` of its own?
    pub fn has_drop(&self, id: AdtId) -> bool {
        !self.items.impls(Door::lang(self.items).drop, Some(Head::Adt(id))).is_empty()
    }
    pub fn is_empty_array(&self, ty: Term) -> bool {
        let terms = &self.asker.terms;
        terms.kind(ty) == Kind::Array && {
            let len = terms.child(ty, 1);
            !len.is_local() && derust_body::types::length_of(self.items.terms(), len) == Some(0)
        }
    }
    fn add_needed(&mut self, ty: Term, needed: &mut Vec<Term>, seen: &mut FxHashSet<Term>, depth: usize) {
        if !self.has_lifetimes(ty) || !seen.insert(ty) {
            return;
        }
        let children = self.asker.terms.children(ty).to_vec();
        match self.asker.terms.kind(ty) {
            Kind::Ref(_) | Kind::Pointer(_) | Kind::FnPointer(..) | Kind::Function(_) | Kind::Primitive(_) => {}
            Kind::Tuple => children.iter().for_each(|of| self.add_needed(*of, needed, seen, depth + 1)),
            // `[T; 0]`
            Kind::Array if self.is_empty_array(ty) => {}
            Kind::Array | Kind::Slice | Kind::Pattern => self.add_needed(children[0], needed, seen, depth + 1),
            Kind::Closure(_) => self.add_needed(*children.last().expect("its captures"), needed, seen, depth + 1),
            // While it rests it may have something of its own to drop, which may refer to all that it holds.
            Kind::Coroutine(id) if self.resting.contains(&id) => needed.extend(children),
            Kind::Coroutine(_) => self.add_needed(*children.last().expect("its captures"), needed, seen, depth + 1),
            Kind::AsyncClosure(_) => self.add_needed(children[children.len() - 2], needed, seen, depth + 1),
            // All lifetimes in it, each part looked at once: such a type may have more parts than anybody can count.
            Kind::Adt(_) if depth >= DEEP => {
                let terms = &self.asker.terms;
                terms.visit(ty, &mut |part| {
                    if terms.kind(part).is_lifetime() && !needed.contains(&part) {
                        needed.push(part)
                    }
                    terms.has(part, Flags::LIFETIME.or(Flags::PLACEHOLDER))
                })
            }
            Kind::Adt(id) => {
                let Some(row) = derust_traits::items::Items::adt(self.items, id) else {
                    return needed.push(ty);
                };
                if row.is_manually_drop {
                    return;
                }
                if row.is_phantom {
                    return self.add_needed(children[0], needed, seen, depth + 1);
                }
                let drop = Door::lang(self.items).drop;
                let its_drop = self.items.impls(drop, Some(Head::Adt(id))).all().next();
                if let Some(its_drop) = its_drop {
                    let may_dangle = self.items.may_dangle(its_drop);
                    for (n, child) in children.iter().enumerate() {
                        if !may_dangle.contains(&(n as u32)) {
                            needed.push(*child)
                        }
                    }
                }
                let fields: Vec<_> = row.fields.clone();
                for field in fields {
                    let field = self.asker.written_with(field, &children);
                    let field = self.normal_in_its_own(field);
                    self.add_needed(field, needed, seen, depth + 1)
                }
            }
            _ => {
                let alive = self.alive_in(ty);
                needed.extend(alive)
            }
        }
    }
}
