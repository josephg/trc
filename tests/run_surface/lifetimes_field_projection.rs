// What a field asks for that is written as an associated type is known of the struct, though not with which lifetimes; a part of a tuple that is a reference.
#![allow(dead_code)]
#[derive(Debug, Clone)]
struct Map<K, V> { inner: Vec<(K, V)> }
#[derive(Debug, Clone)]
struct MapIter<'a, K, V> { inner: std::slice::Iter<'a, (K, V)> }
impl<'a, K, V> IntoIterator for &'a Map<K, V> { type Item = &'a (K, V); type IntoIter = MapIter<'a, K, V>; fn into_iter(self) -> Self::IntoIter { MapIter { inner: self.inner.iter() } } }
impl<'a, K, V> Iterator for MapIter<'a, K, V> { type Item = &'a (K, V); fn next(&mut self) -> Option<Self::Item> { self.inner.next() } }
#[derive(Debug, Clone)]
struct Iter<'a, T> { inner: <&'a Map<T, ()> as IntoIterator>::IntoIter }
impl<'a, T> Iterator for Iter<'a, T> { type Item = &'a T; fn next(&mut self) -> Option<Self::Item> { self.inner.next().map(|(k, _)| k) } }

fn main() {
    let m = Map { inner: vec![(3, ()), (4, ())] };
    println!("{:?}", Iter { inner: (&m).into_iter() }.collect::<Vec<_>>());
    let w = (String::from("a,b"), String::new());
    let x = &w.0;
    let l = ((x, 1).0, 1).0.split_once(',');
    drop(w.1);
    println!("{l:?}");
}
