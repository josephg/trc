// An associated type through another one, in an impl that is read before the one that says what that is, as in sha1 0.11.
mod sealed { pub trait Sealed { type Over; } impl Sealed for super::Eager { type Over = u8; } impl Sealed for super::Lazy { type Over = u16; } }
pub struct Eager; pub struct Lazy;
pub trait Kind: sealed::Sealed {} impl Kind for Eager {} impl Kind for Lazy {}
pub trait KindUser { type K: Kind; }
pub trait Add<T> { type Sum; } impl Add<u8> for u32 { type Sum = u64; } impl Add<u16> for u32 { type Sum = i64; } impl Add<u8> for u64 { type Sum = i8; }
pub type Sum<A, B> = <A as Add<B>>::Sum;
pub type Size<B, K> = Sum<B, <K as sealed::Sealed>::Over>;
pub trait Ser { type Len; }
pub struct Core; impl KindUser for Core { type K = Eager; }
impl Ser for Core { type Len = u32; }
pub struct H { c: Core }
impl Ser for H { type Len = Size<<Core as Ser>::Len, <Core as KindUser>::K>; }
fn f(x: <H as Ser>::Len) -> u64 { x }
fn main() { println!("{}", f(3)); }
