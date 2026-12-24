// What a type or an impl asks in vain, but of something with a lifetime, may be used in it.
struct S;
trait Trait { type Type; }
#[allow(dead_code)] enum Enum<'a> where &'a S: Trait { Variant(<&'a S as Trait>::Type) }
type Of<T> = <T as Trait>::Type;
#[allow(dead_code)] struct Rec<'a> where &'a [u8]: Trait { f: Of<&'a [u8]> }
struct R<'a>(#[allow(dead_code)] &'a [u8]);
impl<'a> Trait for R<'a> where &'a [u8]: Trait { type Type = Rec<'a>; }
trait Once { type Error; }
#[allow(dead_code)] trait Reset: Once { fn reset(&mut self) -> Result<(), Self::Error>; }
impl<'a> Reset for &'a str where Self: Once { fn reset(&mut self) -> Result<(), Self::Error> { Ok(()) } }
trait Id<Q> { type T; } impl<Q, T> Id<Q> for T { type T = T; }
trait Holds { type Q; }
struct X(S); struct H; impl Holds for X { type Q = H; }
impl<Q> Clone for X where <S as Id<Q>>::T: Clone, X: Holds<Q = Q> { fn clone(&self) -> Self { Self(self.0.clone()) } }
fn main() { println!("ok"); }
