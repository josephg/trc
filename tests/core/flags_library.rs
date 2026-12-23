// The library is made without checks for overflow, whatever the program is made with; its fns that say so do as the program does.
use std::hint::black_box as b;
/// Tells a wrong length.
struct Lies<I>(I, usize);
impl<I: Iterator> Iterator for Lies<I> { type Item = I::Item; fn next(&mut self) -> Option<I::Item> { self.0.next() } fn size_hint(&self) -> (usize, Option<usize>) { (self.1, Some(self.1)) } }
impl<I: DoubleEndedIterator> DoubleEndedIterator for Lies<I> { fn next_back(&mut self) -> Option<I::Item> { self.0.next_back() } }
impl<I: Iterator> ExactSizeIterator for Lies<I> { fn len(&self) -> usize { self.1 } }
fn main() {
    println!("{:?}", Lies([1, 2, 3].iter(), 0).rposition(|x| b(*x) == 2));
    let mut e = Lies([1, 2, 3].iter(), usize::MAX).enumerate(); e.next();
    println!("{:?}", e.next_back());
    println!("{}", [1u8, 2, 3].iter().sum::<u8>() + b(2u8).pow(3) + b(-7i8).abs() as u8);
    // A macro of the library in a crate that has debug assertions.
    println!("{}", cfg!(debug_assertions)); let mut n = 0; debug_assert!({ n += 1; true }); println!("{n}");
    println!("{:?} {:?}", u8::MAX.checked_add(b(1)), b(200u8).wrapping_add(100));
}
