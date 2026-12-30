// The item of a slice that a type derefs to, as `SmallVec<_>`, is told only later.
use std::ops::{Deref, DerefMut};
pub unsafe trait Array { type Item; } unsafe impl<T, const N: usize> Array for [T; N] { type Item = T; }
struct Small<A: Array>(Vec<A::Item>);
impl<A: Array> Deref for Small<A> { type Target = [A::Item]; fn deref(&self) -> &[A::Item] { &self.0 } }
impl<A: Array> DerefMut for Small<A> { fn deref_mut(&mut self) -> &mut [A::Item] { &mut self.0 } }
impl<A: Array> FromIterator<A::Item> for Small<A> { fn from_iter<I: IntoIterator<Item = A::Item>>(i: I) -> Self { Small(i.into_iter().collect()) } }
struct Live { m: std::collections::HashMap<u8, Small<[u32; 4]>>, all: Vec<u32> }
fn main() {
    let v = vec![3u32, 1, 2]; let mut l = Live { m: Default::default(), all: vec![] };
    let mut live = v.iter().copied().collect::<Small<_>>();
    live.sort();
    debug_assert!(live.iter().all(|v| *v != 9));
    l.all.extend(live.iter().copied());
    l.m.insert(1, live); println!("{:?} {:?}", l.all, l.m[&1].0);
}
