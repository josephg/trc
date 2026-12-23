// A constant in a bound of a fn is read late; an associated type of the same bound is found once.
trait Space<const N: usize> { type P; fn at() -> Self::P; }
struct Dots;
impl Space<2> for Dots { type P = [u8; 2]; fn at() -> [u8; 2] { [1, 2] } }
struct S;
impl S { fn f<C>(&self) -> C::P where C::P: Copy, C: Space<{ 1 + 1 }> { let p = C::at(); let _q = p; p } }
fn main() { println!("{:?}", S.f::<Dots>()); }
