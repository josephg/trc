// What stands in the heads of fns and impls: items within constants, and associated types that depend on other impls.
trait Has<T: ?Sized> { fn n(&self) -> u8 { 1 } }
trait Gives<M> { type I: ?Sized; }
trait R {} trait V {} struct Db; struct Ri; struct Vi; struct M;
impl<M> Gives<M> for Db { type I = Db; }
impl<M: Has<Db>> Gives<M> for Ri { type I = dyn R; }
impl<M: Has<dyn R>> Gives<M> for Vi { type I = dyn V; }
// The last one stands on the second, and that on the first.
impl Has<<Vi as Gives<Self>>::I> for M { fn n(&self) -> u8 { 3 } }
impl Has<<Ri as Gives<Self>>::I> for M { fn n(&self) -> u8 { 2 } }
impl Has<<Db as Gives<Self>>::I> for M {}
fn all<T: Has<Db> + Has<dyn R> + Has<dyn V>>(t: T) -> [u8; 3] { [Has::<Db>::n(&t), Has::<dyn R>::n(&t), Has::<dyn V>::n(&t)] }

fn result() -> [u8; { const A: usize = 2; A }] { [9, 8] }
fn opaque<T>(t: T) -> impl Into<[T; { const A: usize = 1; A }]> { [t] }
fn bound<T>(t: T) -> usize where T: Into<[u8; { const A: usize = 3; fn b() {} A }]> { t.into().len() }
trait Len { fn len(&self) -> usize; }
impl Len for [u8; { struct X; impl X { pub const N: usize = 4; } X::N }] { fn len(&self) -> usize { 40 } }
impl Len for u8 where [(); { struct X; impl X { pub const S: Self = Self; } 0 }]: { fn len(&self) -> usize { 50 } }
fn main() {
    println!("{:?} {:?} {:?} {}", all(M), result(), opaque('c').into(), bound([1, 2, 3]));
    println!("{} {}", Len::len(&[0u8; 4]), Len::len(&0u8));
}
