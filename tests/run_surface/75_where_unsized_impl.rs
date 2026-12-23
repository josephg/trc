// `?Sized` in the `where` clause of an inherent impl, seen from an impl of a trait.
struct R<'a, W: ?Sized, C> { w: &'a W, c: &'a C }
trait Q { fn q(&self) -> usize; }
impl<'a, W, C> R<'a, W, C> where W: AsRef<[u8]> + ?Sized { fn m(&self) -> usize { self.w.as_ref().len() } }
impl<'a, W, C: Copy + Into<usize>> Q for R<'a, W, C> where W: AsRef<[u8]> + ?Sized { fn q(&self) -> usize { self.m() + (*self.c).into() } }
fn main() { assert!(R { w: "four", c: &3u8 }.q() == 7); assert!(R { w: &[1u8, 2], c: &1usize }.q() == 3); }
