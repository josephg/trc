//! Sets that keep the order in which things came. That of a hash map, or of the numbers of types and instances, differs
//! from run to run, and nobody may see it.
use rustc_hash::FxHashSet;
use std::hash::Hash;

/// Each once, as they came.
pub struct Ordered<T> {
    pub list: Vec<T>,
    seen: FxHashSet<T>,
}
impl<T> Default for Ordered<T> {
    fn default() -> Self {
        Ordered { list: vec![], seen: FxHashSet::default() }
    }
}
impl<T: Copy + Eq + Hash> Ordered<T> {
    pub fn add(&mut self, new: T) {
        if self.seen.insert(new) {
            self.list.push(new);
        }
    }
}
/// The same for all at once.
pub fn each_once<T: Copy + Eq + Hash>(all: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut found = Ordered::default();
    all.into_iter().for_each(|new| found.add(new));
    found.list
}
