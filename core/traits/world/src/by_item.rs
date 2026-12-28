//! Rows by the number of the item that they describe.
use derust_traits::ids::*;

pub trait Number: Copy {
    fn number(self) -> usize;
}
macro_rules! numbers {
    ($($name:ident)*) => { $(impl Number for $name { fn number(self) -> usize { self.0 as usize } })* };
}
numbers! { TraitId AssocId AdtId OpaqueId FnId CoroutineId }

pub struct ByItem<Id, Row> {
    /// Where in `all` the row of an item is.
    places: Vec<Option<u32>>,
    all: Vec<(Id, Row)>,
}

impl<Id, Row> Default for ByItem<Id, Row> {
    fn default() -> Self {
        ByItem { places: vec![], all: vec![] }
    }
}

impl<Id: Number, Row> ByItem<Id, Row> {
    #[inline]
    pub fn get(&self, id: Id) -> Option<&Row> {
        let place = (*self.places.get(id.number())?)?;
        Some(&self.all[place as usize].1)
    }
    pub fn contains(&self, id: Id) -> bool {
        self.get(id).is_some()
    }
    /// Enters the row of an item that has none.
    pub fn insert(&mut self, id: Id, row: Row) {
        assert!(!self.contains(id), "an item has one row");
        self.get_or_insert_with(id, || row);
    }
    pub fn get_or_insert_with(&mut self, id: Id, make: impl FnOnce() -> Row) -> &mut Row {
        let i = id.number();
        if self.places.len() <= i {
            self.places.resize(i + 1, None);
        }
        let place = *self.places[i].get_or_insert_with(|| {
            self.all.push((id, make()));
            self.all.len() as u32 - 1
        });
        &mut self.all[place as usize].1
    }
    pub fn iter(&self) -> impl Iterator<Item = (Id, &Row)> {
        self.all.iter().map(|(id, row)| (*id, row))
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Id, &mut Row)> {
        self.all.iter_mut().map(|(id, row)| (*id, row))
    }
    pub fn len(&self) -> usize {
        self.all.len()
    }
}
