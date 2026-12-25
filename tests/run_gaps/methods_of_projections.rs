// What bounds say of a parameter goes before what other traits have; methods of associated types that only one trait has.
trait T1 { fn m(&self) {} } trait T2 { fn m(&self) {} }
impl<T: Ot + ?Sized> T2 for T {} trait Ot {}
fn bar(x: impl T1 + Ot) { x.m(); }

mod more {
trait H { type A; }
trait T1 { fn m(&self) {} } impl<T: Clone> T1 for T {}
pub fn foo<T: H>(x: T::A) where T::A: T1 + Clone { x.m(); let _ = x.clone(); }
pub fn f2<T: H>(x: &T::A) where T::A: PartialOrd { x.partial_cmp(x); let _ = x.lt(x); }
pub fn f3<I: Iterator>(x: I) where I::Item: ToString + Clone { for i in x { i.to_string(); i.clone(); } }

}
struct S;
impl T1 for S {}
impl Ot for S {}
fn main() {
    bar(S);
    more::f3([1, 2].into_iter());
    println!("ok");
}
