//! Tables whose rows are named by a type of their own, so that the number of a block cannot be taken for that of a value.
use std::{
    marker::PhantomData,
    ops::{Index, IndexMut},
};

pub trait Key: Copy + Eq + 'static {
    fn new(index: usize) -> Self;
    fn index(self) -> usize;
}
macro_rules! keys {
    ($($(#[$doc:meta])* $name:ident $letter:literal;)*) => { $(
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(u32);
        impl $crate::entity::Key for $name {
            fn new(index: usize) -> Self {
                $name(u32::try_from(index).expect("a body that is too large"))
            }
            fn index(self) -> usize {
                self.0 as usize
            }
        }
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, concat!($letter, "{}"), self.0)
            }
        }
    )* };
}
pub(crate) use keys;

#[derive(Clone, Debug)]
pub struct Table<K, V> {
    rows: Vec<V>,
    key: PhantomData<K>,
}
impl<K, V> Default for Table<K, V> {
    fn default() -> Self {
        Table { rows: vec![], key: PhantomData }
    }
}
impl<K: Key, V> Table<K, V> {
    /// A row for each of `n` keys.
    pub fn filled(n: usize, value: V) -> Self
    where
        V: Clone,
    {
        Table { rows: vec![value; n], key: PhantomData }
    }
    pub fn push(&mut self, value: V) -> K {
        self.rows.push(value);
        K::new(self.rows.len() - 1)
    }
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    pub fn keys(&self) -> impl DoubleEndedIterator<Item = K> + ExactSizeIterator + 'static {
        (0..self.rows.len()).map(K::new)
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (K, &V)> {
        self.rows.iter().enumerate().map(|(i, v)| (K::new(i), v))
    }
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.rows.iter_mut()
    }
}
impl<K: Key, V> Index<K> for Table<K, V> {
    type Output = V;
    fn index(&self, key: K) -> &V {
        &self.rows[key.index()]
    }
}
impl<K: Key, V> IndexMut<K> for Table<K, V> {
    fn index_mut(&mut self, key: K) -> &mut V {
        &mut self.rows[key.index()]
    }
}
