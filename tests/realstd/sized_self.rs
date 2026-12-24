// `Self: Sized` in an impl for all types says it of the parameter that `Self` is.
trait P<B, E> { fn run(&self, b: B) -> E; }
struct And<A, B>(A, B);
impl<A, B> And<A, B> { fn new(a: A, b: B) -> Self { And(a, b) } }
impl<X: Copy, E, A: P<X, E>, B: P<X, E>> P<X, E> for And<A, B> { fn run(&self, b: X) -> E { self.0.run(b); self.1.run(b) } }
trait Ext {
    fn and<Q, B, E>(self, o: Q) -> And<Self, Q> where Self: P<B, E> + Sized, Q: P<B, E>;
    fn some(self) -> Option<Self> where Self: Sized;
}
impl<T> Ext for T where T: ?Sized {
    fn and<Q, B, E>(self, o: Q) -> And<Self, Q> where Self: P<B, E> + Sized, Q: P<B, E> { And::new(self, o) }
    fn some(self) -> Option<Self> where Self: Sized { let x: Option<Self> = Some(self); x }
}
struct K(u8);
impl P<u8, u8> for K { fn run(&self, b: u8) -> u8 { self.0 + b } }
// No other crate may implement `Debug` for a trait object of this one, so the impl for `&T` is not for it.
trait Isa: std::fmt::Display { fn name(&self) -> &'static str; }
struct X;
impl std::fmt::Display for X { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "x") } }
impl Isa for X { fn name(&self) -> &'static str { "name" } }
impl<'a> std::fmt::Debug for &'a dyn Isa { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "Isa {self} {}", self.name()) } }
fn main() {
    println!("{} {:?}", K(1).and::<_, u8, u8>(K(5)).run(3), 5u8.some());
    let i: &dyn Isa = &X;
    println!("{i:?}");
}
