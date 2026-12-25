// What a supertrait is told by means of a type that has `Self` in it follows from what `where` says of that type.
trait Sig { type Ptr; }
trait Has { type Assoc: ?Sized; }
trait Parent<T: ?Sized> { fn size(&self) -> usize where T: Sized { std::mem::size_of::<T>() } }
trait Lone where (u8, Self): Has, Self: Sized + Parent<<(u8, Self) as Has>::Assoc> { fn lone(&self) -> usize; }
trait Listed where Vec<Self>: Has<Assoc = str>, Self: Sized + Parent<<Vec<Self> as Has>::Assoc> { fn listed(&self) -> u8 { 7 } }
trait Own<A> where (A, Self::Out): Sig, Self: Parent<<(A, Self::Out) as Sig>::Ptr> { type Out; fn own(&self) -> Self::Out; }
struct S;
impl Has for (u8, S) { type Assoc = u32; }
impl Has for Vec<S> { type Assoc = str; }
impl Sig for (u16, i64) { type Ptr = [u8; 3]; }
impl Parent<u32> for S {}
impl Parent<str> for S {}
impl Parent<[u8; 3]> for S {}
impl Lone for S { fn lone(&self) -> usize { <S as Parent<u32>>::size(self) } }
impl Listed for S {}
impl Own<u16> for S { type Out = i64; fn own(&self) -> i64 { <S as Parent<[u8; 3]>>::size(self) as i64 } }
fn all<T: Lone + Listed + Own<u16, Out = i64>>(t: T) where (u8, T): Has, Vec<T>: Has<Assoc = str>, (u16, i64): Sig, T: Parent<<(u8, T) as Has>::Assoc> { println!("{} {} {}", t.lone(), t.listed(), t.own()); }
fn main() { all(S); }
