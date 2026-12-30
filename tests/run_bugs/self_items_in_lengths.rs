// `Self::Name` in the length of an array within a constant of an impl.
use std::cell::Cell;
pub const fn same<A, B>() -> bool { size_of::<A>() == size_of::<B>() } pub const fn ok<A>() -> bool { true }
trait St: Sized { type Alias; const A: [(); 1]; const B: [(); 1]; } 
macro_rules! st { ($($b:ty => $s:ty);+) => { $( impl St for $b { type Alias = $s; const A: [(); 1] = [(); ok::<Self>() as usize]; const B: [(); 1] = [(); same::<Self, Self::Alias>() as usize]; } )+ } }
st!(u8 => Cell<u8>; u16 => Cell<u16>);
trait Q { const N: usize; const L: [u8; 2]; } struct S<T>(T); impl<T> Q for S<T> { const N: usize = 2; const L: [u8; 2] = [3; Self::K]; } impl<T> S<T> { const K: usize = 2; }
fn main() { println!("{} {} {:?}", <u8 as St>::B.len(), <u16 as St>::A.len(), S::<u8>::L); }
