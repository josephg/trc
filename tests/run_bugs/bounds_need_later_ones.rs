// What follows from the first bound of a list needs the second.
use std::{marker::PhantomData, ops::Index};
trait Key { type V; }
struct Var<K: Key>(K::V);
struct Del<K>(PhantomData<K>);
trait Svd { type Value; type Undo; }
impl<K: Key> Svd for Del<K> { type Value = Var<K>; type Undo = (); }
trait VecLike<D>: AsRef<[D::Value]> where D: Svd { fn push(&mut self, v: D::Value); }
impl<D: Svd> VecLike<D> for Vec<D::Value> { fn push(&mut self, v: D::Value) { Vec::push(self, v) } }
struct Sv<D: Svd, V: VecLike<D>> { v: V, p: PhantomData<D> }
impl<D: Svd, V: VecLike<D>> Index<usize> for Sv<D, V> { type Output = D::Value; fn index(&self, i: usize) -> &D::Value { &self.v.as_ref()[i] } }
struct InP<K: Key, V: VecLike<Del<K>>> { values: Sv<Del<K>, V> }
impl<K, V> Index<usize> for InP<K, V> where V: VecLike<Del<K>>, K: Key { type Output = Var<K>; fn index(&self, i: usize) -> &Var<K> { &self.values[i] } }
struct U; impl Key for U { type V = u8; }
fn main() { let mut v: Vec<Var<U>> = vec![]; VecLike::<Del<U>>::push(&mut v, Var(7)); let x: InP<U, Vec<Var<U>>> = InP { values: Sv { v, p: PhantomData } }; println!("{}", x[0].0); }
