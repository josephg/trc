// Structs that end in an associated type lose their size like others, by the parameters that only the last field has.
use std::fmt::Debug;
trait Noop { type Assoc: ?Sized; }
impl<T: ?Sized> Noop for T { type Assoc = T; }
struct New<T: ?Sized + Noop>(u8, T::Assoc);
fn to_dyn<T: Debug>(x: &New<T>) -> &New<dyn Debug + '_> { x }
fn to_slice<T, const N: usize>(x: Box<New<[T; N]>>) -> Box<New<[T]>> { x }
trait Storage { type Buffer: ?Sized; }
struct Array<const N: usize>;
impl<const N: usize> Storage for Array<N> { type Buffer = [u16; N]; }
struct Slice;
impl Storage for Slice { type Buffer = [u16]; }
struct Wrap<S: Storage> { n: u64, b: S::Buffer }
fn coerce<const N: usize>(this: &Wrap<Array<N>>) -> &Wrap<Slice> { this }
struct Two<T, U> where (T, U): Pair { f: <(T, U) as Pair>::Out }
trait Pair { type Out: ?Sized; }
struct Count<const N: usize>;
impl<const N: usize> Pair for (i32, Count<N>) { type Out = [i8; N]; }
impl Pair for (u32, ()) { type Out = [i8]; }
fn both<const N: usize>(x: &Two<i32, Count<N>>) -> &Two<u32, ()> { x }
// A default may have no size where the parameter allows that.
struct Arena<U: std::ops::Deref, V = <U as std::ops::Deref>::Target>(U, &'static V) where V: ?Sized + 'static;
fn arena() -> Arena<Vec<u8>> { Arena(vec![1], &[2, 3]) }
fn main() {
    let a = arena(); println!("{:?} {:?}", a.0, a.1);
    let d = to_dyn::<&str>(&New(7, "text")); println!("{} {:?} {}", d.0, &d.1, std::mem::size_of_val(d));
    let s = to_slice::<u32, 3>(Box::new(New(1, [1, 2, 3]))); println!("{} {:?} {}", s.0, &s.1, std::mem::size_of_val(&*s));
    let w = Wrap { n: 9, b: [4, 5, 6] }; let w: &Wrap<Slice> = coerce::<3>(&w); println!("{} {:?} {}", w.n, &w.b, w.b.len());
    println!("{:?}", &both::<4>(&Two { f: [1, 2, 3, 4] }).f);
}
