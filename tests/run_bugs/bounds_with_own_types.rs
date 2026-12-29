// In an impl, a bound on `Self::Item` is one on what the impl says that this is.
struct Two<A, B>(A, B);
impl<A: Iterator, B: Iterator<Item = A::Item>> Iterator for Two<A, B> {
    type Item = A::Item;
    fn next(&mut self) -> Option<A::Item> { self.0.next().or_else(|| self.1.next()) }
    fn fold<T, F: FnMut(T, Self::Item) -> T>(self, t: T, mut f: F) -> T { let t = self.0.fold(t, &mut f); self.1.fold(t, f) }
    fn for_each<F: FnMut(Self::Item)>(self, mut f: F) { self.0.for_each(&mut f); self.1.for_each(f) }
}
struct Keys<'a, K, V>(std::slice::Iter<'a, (K, V)>);
impl<'a, K, V> Iterator for Keys<'a, K, V> {
    type Item = &'a K;
    fn next(&mut self) -> Option<Self::Item> { self.0.next().map(|x| &x.0) }
    fn position<P>(&mut self, mut p: P) -> Option<usize> where P: FnMut(Self::Item) -> bool, Self: Sized { self.0.position(|x| p(&x.0)) }
    fn fold<B, F>(self, init: B, f: F) -> B where Self: Sized, F: FnMut(B, Self::Item) -> B { self.0.map(|x| &x.0).fold(init, f) }
}
trait Part { type Sub; fn sub(&mut self) -> &mut Self::Sub; fn with(&mut self, f: impl FnMut(&mut Self::Sub) -> u8) -> u8; }
impl Part for u8 { type Sub = Self; fn sub(&mut self) -> &mut u8 { self } fn with(&mut self, mut f: impl FnMut(&mut Self::Sub) -> u8) -> u8 { f(self) } }
trait Super<T> { fn get(&self) -> T; } trait The: Super<<Self as The>::Item> { type Item; }
impl The for i32 { type Item = u32; } impl Super<u32> for i32 { fn get(&self) -> u32 { *self as u32 } }
fn foo<T: The<Item = u32>>(t: &T) -> u32 { t.get() }
fn main() {
    println!("{}", Two([1, 2].iter(), [3].iter()).fold(0, |a, b| a * 10 + b));
    Two("ab".chars(), "c".chars()).for_each(|c| print!("{c}"));
    println!(" {:?} {}", Keys([(1, 'a'), (2, 'b')].iter()).position(|k| *k == 2), Keys([(1, 'a'), (2, 'b')].iter()).fold(0, |a, b| a + b));
    println!("{} {}", 5u8.with(|x| { *x += 1; *x }), foo(&7));
}
