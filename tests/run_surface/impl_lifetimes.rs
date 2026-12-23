// Lifetimes of an impl that its associated types name, and what says what they are.
trait Q { type O; fn q(&self) -> Self::O; }
struct H<'a>(&'a str);
impl<'a> Q for H<'a> { type O = &'a str; fn q(&self) -> &'a str { self.0 } }
impl<'a> Q for &'a u8 { type O = Option<&'a u8>; fn q(&self) -> Option<&'a u8> { Some(self) } }
trait R<X> { type O; fn r(x: X) -> Self::O; }
impl<'a, 'b: 'a> R<(&'a u8, &'b u8)> for u8 { type O = (&'b u8, &'a u8); fn r(x: (&'a u8, &'b u8)) -> Self::O { (x.1, x.0) } }
// By a bound on an iterator, and one that no type names.
struct I<T>(T);
impl<'a, T: Clone + Iterator<Item = &'a u32>> Q for I<T> { type O = Vec<&'a u32>; fn q(&self) -> Vec<&'a u32> { self.0.clone().collect() } }
impl<'a> Q for u16 { type O = u16; fn q(&self) -> u16 { let x: &'a str = "abc"; x.len() as u16 + self } }
trait G { type O<'x> where Self: 'x; fn g<'x>(&'x self) -> Self::O<'x>; }
impl<'a> G for H<'a> { type O<'x> = (&'x H<'a>, &'x str) where Self: 'x; fn g<'x>(&'x self) -> Self::O<'x> { (self, self.0) } }
fn main() {
    println!("{} {:?} {:?}", H("h").q(), (&3u8).q(), <u8 as R<_>>::r((&1, &2)));
    println!("{:?} {} {}", I([4u32, 5].iter()).q(), 6u16.q(), H("g").g().1);
}
