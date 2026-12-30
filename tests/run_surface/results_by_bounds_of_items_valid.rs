// An associated type that a bound settles, `Output = [W; N]`, is that type for whoever indexes it; a closure in a constant of a
// trait knows the `Self` of that.
trait Word { fn n(&self) -> usize; }
impl Word for u8 { fn n(&self) -> usize { *self as usize } }
trait Generator { type Output; const WAY: fn() -> usize = || size_of::<Self::Output>(); fn make(&self) -> Self::Output; }
struct Ones;
impl Generator for Ones { type Output = [u8; 3]; fn make(&self) -> [u8; 3] { [1, 2, 3] } }
struct Block<G: Generator> { results: G::Output, core: G }
impl<W: Word, const N: usize, G: Generator<Output = [W; N]>> Block<G> {
    fn index(&self) -> usize { self.results[0].n() + self.results.len() + (G::WAY)() }
    fn again(&mut self) { self.results = self.core.make(); }
}
fn main() { let mut b = Block { results: [4, 5, 6], core: Ones }; print!("{} ", b.index()); b.again(); println!("{}", b.index()); }
