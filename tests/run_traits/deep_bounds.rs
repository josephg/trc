// Bounds of nested types that ask the same three questions at each level: 3^24 if nothing is remembered.
use std::marker::PhantomData;
struct End;
struct Bit<U>(PhantomData<U>);
trait Number { const N: u32; }
trait Same<T> {}
trait Pick<T, R> { fn pick(&self) -> R; }
struct By<T>(PhantomData<T>);
impl<T: Number + Same<u8> + Same<u16>> Pick<Of<T>, u32> for By<T> { fn pick(&self) -> u32 { T::N } }
impl<T: Clone> Pick<T, u64> for By<T> { fn pick(&self) -> u64 { 0 } }
impl Number for End { const N: u32 = 0; }
impl<T> Same<T> for End {}
impl<U: Number + Same<u8> + Same<u16>> Number for Bit<U> { const N: u32 = U::N + 1; }
impl<U: Number + Same<u16>, T> Same<T> for Bit<U> where U: Same<T> {}
type B4<U> = Bit<Bit<Bit<Bit<U>>>>;
type B24 = B4<B4<B4<B4<B4<B4<End>>>>>>;
struct Of<T>(T);
impl<T: Number + Same<u8>> Of<T> { fn n(&self) -> u32 { T::N } }
fn value<T: Number + Same<u16>>(_: &Of<T>) -> u32 { T::N }
fn main() { let x = Of(Bit(PhantomData::<Bit<B24>>)); println!("{} {}", x.n(), value(&x)); let y = By(PhantomData::<Bit<B24>>).pick(); println!("{y}"); }
