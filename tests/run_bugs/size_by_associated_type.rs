// flags: --edition 2021
// The size of a value depends on an associated type with parameters, which an impl tells: heapless.
use std::marker::PhantomData;
use std::cell::UnsafeCell;
trait Storage { type Buffer<T>: ?Sized; }
struct Owned<const N: usize>; 
impl<const N: usize> Storage for Owned<N> { type Buffer<T> = [UnsafeCell<Option<T>>; N]; }
struct View; 
impl Storage for View { type Buffer<T> = [UnsafeCell<Option<T>>]; }
struct Inner<T, S: Storage> { head: usize, p: PhantomData<T>, buffer: S::Buffer<T> }
type Queue<T, const N: usize> = Inner<T, Owned<N>>;
impl<T, const N: usize> Queue<T, N> {
    const fn new() -> Self { Inner { head: 0, p: PhantomData, buffer: [const { UnsafeCell::new(None) }; N] } }
}
impl<T, S: Storage> Inner<T, S> { fn len(&self) -> usize { self.head } fn put(&mut self) { self.head += 1; } }
impl<T, const N: usize> Clone for Queue<T, N> where T: Clone {
    fn clone(&self) -> Self {
        let mut new: Self = Self::new();
        for _ in 0..self.len() { new.put(); }
        new
    }
}
fn main() { let mut q: Queue<u8, 4> = Queue::new(); q.put(); println!("{} {}", q.clone().len(), std::mem::size_of_val(&q)); }
