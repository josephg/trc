//! Which lifetimes must still be there when a value is dropped. rustc: `dropck_outlives`.
use super::regions::Regions;
use derust_body::door::Door;
use derust_traits::heads::Head;
use derust_traits::ids::AdtId;
use derust_traits::term::{Kind, Term};

/// As deep as anybody nests types; one that grows with each step inwards ends here.
const DEEP: usize = 24;

impl<W: Door> Regions<'_, W> {
    /// The lifetimes themselves, and types of which nothing is known.
    pub fn needed_by_drop(&mut self, ty: Term) -> Vec<Term> {
        let mut needed = vec![];
        if self.has_lifetimes(ty) {
            self.add_needed(ty, &mut needed, &mut vec![], 0);
        }
        needed
    }
    /// Does the type have a `Drop` of its own?
    pub fn has_drop(&self, id: AdtId) -> bool {
        !self.items.impls(Door::lang(self.items).drop, Some(Head::Adt(id))).is_empty()
    }
    /// Is there anything to do when a value of this type ends? If nobody knows, there is.
    fn needs_drop(&mut self, ty: Term, depth: usize) -> bool {
        let children = self.asker.terms.children(ty).to_vec();
        match self.asker.terms.kind(ty) {
            _ if depth > DEEP => true,
            Kind::Ref(_) | Kind::Pointer(_) | Kind::FnPointer(..) | Kind::Function(_) | Kind::Primitive(_) => false,
            Kind::Tuple => children.iter().any(|of| self.needs_drop(*of, depth + 1)),
            Kind::Array | Kind::Slice | Kind::Pattern(_) => self.needs_drop(children[0], depth + 1),
            Kind::Closure(_) => children.last().is_some_and(|of| self.needs_drop(*of, depth + 1)),
            Kind::Adt(id) => {
                let Some(row) = derust_traits::items::Items::adt(self.items, id) else {
                    return true;
                };
                if row.is_manually_drop || row.is_phantom {
                    return false;
                }
                self.has_drop(id)
                    || row.fields.iter().any(|field| {
                        let field = self.asker.written_with(*field, &children);
                        let field = self.normal(field, None, super::Why::Other);
                        self.needs_drop(field, depth + 1)
                    })
            }
            _ => true,
        }
    }
    fn add_needed(&mut self, ty: Term, needed: &mut Vec<Term>, seen: &mut Vec<Term>, depth: usize) {
        if !self.has_lifetimes(ty) || seen.contains(&ty) {
            return;
        }
        seen.push(ty);
        let children = self.asker.terms.children(ty).to_vec();
        match self.asker.terms.kind(ty) {
            Kind::Ref(_) | Kind::Pointer(_) | Kind::FnPointer(..) | Kind::Function(_) | Kind::Primitive(_) => {}
            Kind::Tuple => children.iter().for_each(|of| self.add_needed(*of, needed, seen, depth + 1)),
            Kind::Array | Kind::Slice | Kind::Pattern(_) => self.add_needed(children[0], needed, seen, depth + 1),
            Kind::Closure(_) => self.add_needed(*children.last().expect("its captures"), needed, seen, depth + 1),
            // Of one in which nothing is to be dropped nothing is asked, whatever it has made since.
            Kind::Coroutine(_) => {
                let captures = *children.last().expect("its captures");
                if self.needs_drop(captures, 0) {
                    needed.extend(children)
                }
            }
            Kind::AsyncClosure(_) => self.add_needed(children[children.len() - 2], needed, seen, depth + 1),
            Kind::Adt(id) if depth < DEEP => {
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
                    let field = self.normal(field, None, super::Why::Other);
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
