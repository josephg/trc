//! A map that mostly has few entries, for which it asks no memory and makes no hash.
use rustc_hash::FxHashMap;
use std::hash::Hash;

pub(crate) struct FewMap<K, V, const FEW: usize> {
    /// Filled from the front.
    few: [Option<(K, V)>; FEW],
    many: FxHashMap<K, V>,
}

impl<K: Copy + Eq + Hash, V: Copy, const FEW: usize> Default for FewMap<K, V, FEW> {
    fn default() -> Self {
        FewMap { few: [None; FEW], many: FxHashMap::default() }
    }
}

impl<K: Copy + Eq + Hash, V: Copy, const FEW: usize> FewMap<K, V, FEW> {
    pub fn get(&self, key: K) -> Option<V> {
        for place in &self.few {
            match place {
                Some((there, value)) if *there == key => return Some(*value),
                Some(_) => {}
                None => return None,
            }
        }
        self.many.get(&key).copied()
    }
    /// For a key that is not there yet.
    pub fn insert(&mut self, key: K, value: V) {
        debug_assert!(self.get(key).is_none(), "entered twice");
        match self.few.iter_mut().find(|place| place.is_none()) {
            Some(place) => *place = Some((key, value)),
            None => {
                self.many.insert(key, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_was_entered_beyond_the_few_too() {
        let mut map = FewMap::<u32, u32, 3>::default();
        for i in 0..10 {
            assert_eq!(map.get(i), None);
            map.insert(i, i * 2);
            assert!((0..=i).all(|i| map.get(i) == Some(i * 2)));
        }
    }
}
