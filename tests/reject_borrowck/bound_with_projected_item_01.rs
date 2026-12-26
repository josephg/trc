// lifetime
trait Ix<'a, T> { type Mut; }
struct Br<'a, T>(&'a mut T);
impl<'a, T: 'a> Ix<'a, T> for usize { type Mut = Br<'a, T>; }
struct Im<'a, T>(Vec<&'a mut T>);
impl<'a, T> Iterator for Im<'a, T> { type Item = <usize as Ix<'a, T>>::Mut; fn next(&mut self) -> Option<Self::Item> { self.0.pop().map(Br) } }
impl<'a, T> DoubleEndedIterator for Im<'a, T> { fn next_back(&mut self) -> Option<Self::Item> { self.0.pop().map(Br) } }
struct Na<'a, T> { i: Im<'a, T> }
fn b<'a, T>(n: &mut Na<'a, T>) -> Option<Br<'static, T>> where Im<'a, T>: DoubleEndedIterator<Item = <usize as Ix<'a, T>>::Mut> { n.i.next_back().map(|x| Br(x.0)) } //~ ERROR
fn main() {}
