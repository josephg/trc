// Bounds on lifetimes in impls that follow from what the trait, the type or the signature says.
trait Lend<'q> {
    type Item<'a> where Self: 'a;
    fn a<'x: 'q>(x: &'x u8);
    fn b<'x>(x: &'x &'q u8);
    fn c<'x, T>(x: &'x T);
    fn d<'x>(&self) where Self: 'x;
}
struct Two<'s, X>(&'s X);
impl<'s, 'r, X> Lend<'r> for Two<'s, X> {
    type Item<'b> = &'b X where 's: 'b, X: 'b;
    fn a<'y: 'r>(_: &'y u8) {}
    fn b<'y>(_: &'y &'r u8) {}
    fn c<'y, U>(_: &'y U) {}
    fn d<'x>(&self) where 's: 'x {}
}
struct Ref<'a, T>(&'a T);
impl<'x, U: 'x> Drop for Ref<'x, U> { fn drop(&mut self) {} }
struct Inner<'a, 'b: 'a>(&'a u8, &'b u8);
struct Outer<'a, 'b>(Inner<'a, 'b>);
impl<'a, 'b: 'a> Drop for Outer<'a, 'b> { fn drop(&mut self) {} }
enum Many<'a, 'b, T> where T: 'b { A(&'a &'b u8), B { t: T } }
impl<'a, 'b, T> Drop for Many<'a, 'b, T> where 'b: 'a, T: 'a { fn drop(&mut self) {} }
struct Any<T: std::any::Any>(T);
impl<T: std::any::Any + 'static> Drop for Any<T> { fn drop(&mut self) {} }
fn main() {
    let (x, y) = (1u8, 2u8);
    let t = Two(&x);
    t.d();
    <Two<u8> as Lend>::a(&5);
    <Two<u8> as Lend>::b(&&x);
    <Two<u8> as Lend>::c(&x);
    let _r = Ref(&x);
    let _o = Outer(Inner(&x, &y));
    let _m = [Many::A(&&3), Many::B { t: 4u8 }];
    let _a = Any(1u8);
}
