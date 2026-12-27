// The type of such an impl is written with aliases, and its bound holds by a derived impl.
trait Shape<const N: usize> { fn size(&self) -> usize { N } }
#[derive(Clone, Copy)]
struct Square;
impl Shape<8> for Square {}
impl Shape<9> for Square {}
struct Pair<A, B>(A, B);
type Byte = u8;
type Both = Pair<u8, i8>;
type Four = [u8; 2 + 2];
impl Pair<Byte, u8> { const fn eight() -> usize { 8 } }
impl Both { const NINE: usize = 9; }
impl<T: Copy> Pair<T, T> { const fn twice(n: usize) -> usize { n * 2 } }
impl Pair<Four, u8> { const fn four() -> usize { 4 } }
trait Early { type A: Shape<{ Pair::<Byte, u8>::eight() }>; type B: Shape<{ Both::NINE }>; type C: Shape<{ Pair::<Square, Square>::twice(4) }>; }
impl Early for u8 { type A = Square; type B = Square; type C = Square; }
fn sum<T: Early>(a: T::A, b: T::B, c: T::C) -> usize { a.size() * 100 + b.size() * 10 + c.size() }
fn main() { println!("{} {}", sum::<u8>(Square, Square, Square), Pair::<Four, u8>::four()); }
