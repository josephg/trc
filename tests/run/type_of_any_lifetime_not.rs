// `T::A` through bounds with `for<..>` that say which one is meant.
trait Foo<T> { type A; fn get(&self, t: T) -> Self::A; }
trait Plain { type B; fn b(&self) -> Self::B; }
struct Named<'a, I: for<'x> Foo<&'x u8>> { field: <I as Foo<&'a u8>>::A }
struct Other<I: for<'x> Foo<&'x u8> + Plain> { field: I::B }
struct Unused<I: for<'x> Foo<u8>> { field: I::A }
struct M;
impl<'x> Foo<&'x u8> for M { type A = &'x u8; fn get(&self, t: &'x u8) -> &'x u8 { t } }
impl Foo<u8> for M { type A = u16; fn get(&self, t: u8) -> u16 { t as u16 } }
impl Plain for M { type B = i32; fn b(&self) -> i32 { 7 } }
fn sum<I: for<'x> Foo<&'x u8, A = &'x u8>>(i: I) -> u8 { *i.get(&5) }
fn in_body<I: Foo<u8>>(i: I) -> I::A { let x: I::A = i.get(3); x }
fn call<F>(f: F) -> F::Output where F: FnOnce(u8) -> u16 { f(1) }
fn main() {
    println!("{} {}", Named::<M> { field: &2 }.field, Other::<M> { field: M.b() }.field);
    println!("{} {} {} {}", Unused::<M> { field: 9 }.field, sum(M), in_body(M), call(|x| x as u16 + 1));
}
