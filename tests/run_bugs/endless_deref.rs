// An impl for all that leads to something with the trait: whether an associated type has it goes on for ever, and is given up.
use std::marker::PhantomData;
use std::ops::Deref;
use std::rc::Rc;
trait Translate { type From; fn at(&self, from: &Self::From) -> i32; fn depth(&self) -> u32 { 1 } }
impl<C: Translate, T: Deref<Target = C>> Translate for T { type From = C::From; fn at(&self, from: &C::From) -> i32 { self.deref().at(from) } fn depth(&self) -> u32 { self.deref().depth() + 1 } }
trait Ranged { type Value; fn map(&self, x: &Self::Value) -> i32; }
struct Numbers;
impl Ranged for Numbers { type Value = i32; fn map(&self, x: &i32) -> i32 { *x } }
struct Flat<X, Y>(X, Y);
impl<X: Ranged, Y: Ranged> Translate for Flat<X, Y> { type From = (X::Value, Y::Value); fn at(&self, from: &Self::From) -> i32 { self.0.map(&from.0) * 100 + self.1.map(&from.1) } }
struct Shift(i32);
impl Translate for Shift { type From = (i32, i32); fn at(&self, from: &(i32, i32)) -> i32 { self.0 + from.0 + from.1 } }
trait Mapper { type Output; fn map<C: Translate>(by: &C, from: &C::From) -> Self::Output; }
struct Plain;
impl Mapper for Plain { type Output = i64; fn map<C: Translate>(by: &C, from: &C::From) -> i64 { by.at(from) as i64 } }
trait Points<'a, C, M = Plain> { type Point: std::borrow::Borrow<C> + 'a; type Iter: IntoIterator<Item = Self::Point>; fn points(self) -> Self::Iter; }
trait Drawn<M: Mapper = Plain> { fn draw<I: Iterator<Item = M::Output>>(&self, at: I) -> usize; }
struct Line<C>(Vec<C>);
impl<'a, C> Points<'a, C> for &'a Line<C> { type Point = &'a C; type Iter = &'a [C]; fn points(self) -> &'a [C] { &self.0 } }
impl<C> Drawn for Line<C> { fn draw<I: Iterator<Item = i64>>(&self, at: I) -> usize { println!("{:?}", at.collect::<Vec<_>>()); self.0.len() } }
struct Area<C: Translate>(C, PhantomData<C>);
impl<C: Translate> Area<C> {
    fn with<R, F: FnOnce(u8) -> R>(&self, f: F) -> R { f(1) }
    fn draw<'a, E, B: Mapper>(&self, element: &'a E) -> usize where &'a E: Points<'a, C::From, B>, E: Drawn<B> {
        let at = element.points().into_iter().map(|p| { let b = std::borrow::Borrow::borrow(&p); B::map(&self.0, b) });
        self.with(move |_| element.draw(at))
    }
}
fn main() {
    println!("{}", Area(Rc::new(Flat(Numbers, Numbers)), PhantomData).draw::<_, Plain>(&Line(vec![(1, 2), (3, 4)])));
    println!("{}", Area(Rc::new(Box::new(Shift(7))), PhantomData).draw::<_, Plain>(&Line(vec![(1, 2)])));
    println!("{}", Rc::new(Box::new(Shift(7))).depth());
}
