// Lifetimes of associated types that are named or, in the path of a value, found out; and in `use<..>`.
trait F { type A<'a>: New; type B<'a, U: 'a>: New; type Two<'a, 'b>; }
trait New { fn new() -> Self; fn name(&self) -> &'static str; }
struct X;
struct Of<'a, U>(std::marker::PhantomData<&'a U>);
impl<'a, U> New for Of<'a, U> { fn new() -> Self { Of(std::marker::PhantomData) } fn name(&self) -> &'static str { std::any::type_name::<U>() } }
impl F for X { type A<'a> = Of<'a, i8>; type B<'a, U: 'a> = Of<'a, U>; type Two<'a, 'b> = (&'a u8, &'b u8); }
fn found_out<T: F>() -> String {
    let a = T::A::new();
    let b = <T as F>::A::new();
    let c: T::B<'_, u8> = <T as F>::B::<'_, u8>::new();
    let d: Option<T::B<'static, u16>> = Some(T::B::new());
    format!("{} {} {} {}", a.name(), b.name(), c.name(), d.unwrap().name())
}
fn only(x: &u8) -> impl Fn() -> u8 + use<'_> { move || *x }
fn named<'a, 'b, T: Copy>(x: &'a T, _: &'b u8) -> impl Fn() -> T + use<'a, T> { move || *x }
struct S<'s>(&'s u8);
impl<'s> S<'s> {
    fn outer<'a>(&'a self) -> impl Fn() -> u8 + use<'s> { let x = self.0; move || *x }
    fn both(&self) -> impl Fn() -> u8 + use<'_, 's> { move || *self.0 }
}
impl S<'_> { fn short(&self) -> impl Fn() -> u8 + use<'_> { let x = *self.0; move || x } }
fn main() {
    println!("{}", found_out::<X>());
    let two: <X as F>::Two<'_, '_> = (&1, &2);
    println!("{:?} {} {}", two, only(&3)(), named(&'x', &4)());
    let s = S(&5);
    println!("{} {} {}", s.outer()(), s.both()(), s.short()());
}
