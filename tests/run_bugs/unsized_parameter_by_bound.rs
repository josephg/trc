// A parameter of an impl that only a bound settles may be a type without a size, if the impl says so (`StatefulWidgetRef` of ratatui).
trait Widget { type State: ?Sized; fn render(self, s: &mut Self::State); }
trait ByRef { type State: ?Sized; fn render_ref(&self, s: &mut Self::State); }
impl<T, S: ?Sized> ByRef for &T where for<'a> &'a T: Widget<State = S> { type State = S; fn render_ref(&self, s: &mut S) { self.render(s) } }
trait Named { fn name(&self) -> usize; }
impl<T, S: ?Sized> Named for (T,) where T: std::ops::Deref<Target = S>, S: AsRef<[u8]> { fn name(&self) -> usize { (*self.0).as_ref().len() } }
struct Bytes;
impl Widget for &Bytes { type State = [u8]; fn render(self, s: &mut [u8]) { s.reverse() } }
fn main() {
    let (w, mut s) = (&Bytes, [1u8, 2]);
    w.render_ref(&mut s);
    ByRef::render_ref(&w, &mut s[..1]);
    println!("{s:?} {} {}", ("abc".to_string(),).name(), (vec![1u8],).name());
}
