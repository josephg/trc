// What an impl has may bind a lifetime where the trait has a free one, and the other way round in parameters.
trait Tr {
    const C: fn(&'static u32) -> u32;
    fn f(&self, g: for<'a> fn(&'a u32) -> u32) -> fn(&'static u32) -> u32;
    fn h(&self, _: &dyn for<'a> Fn(&'a u32) -> u32) -> Box<dyn Fn(&'static u32) -> u32> { Box::new(|x| *x) }
}
struct S;
impl Tr for S {
    const C: for<'a> fn(&'a u32) -> u32 = |x| *x + 1;
    fn f(&self, g: fn(&'static u32) -> u32) -> for<'a> fn(&'a u32) -> u32 { println!("{}", g(&2)); |x| *x + 3 }
    fn h(&self, _: &dyn Fn(&'static u32) -> u32) -> Box<dyn for<'a> Fn(&'a u32) -> u32> { Box::new(|x| *x + 5) }
}
fn main() {
    println!("{}", S::C(&1));
    println!("{}", <S as Tr>::C(&1));
    println!("{}", S.f(|x| *x)(&3));
    println!("{}", S.h(&|x| *x)(&4));
    let d: &dyn Fn(&u32) -> u32 = &|x| *x;
    println!("{}", S.h(d)(&4));
}
