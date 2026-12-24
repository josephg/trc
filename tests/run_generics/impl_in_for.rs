// An `impl Trait` in a type with a lifetime of its own, which it does not have: that of the fn, or one of `for<..>` within it.
trait Foo<'a> { type Assoc; fn get(&self) -> Self::Assoc; }
impl Foo<'_> for u8 { type Assoc = u16; fn get(&self) -> u16 { *self as u16 + 1 } }
trait Qux<'a> { fn qux(&self) -> &'static str { "qux" } }
impl Qux<'_> for u16 {}
fn of_fn<'b>(_: &'b u8) -> impl for<'a> Foo<'a, Assoc = impl Qux<'b>> { 1 }
fn outlives<'b>(_: &'b u8) -> impl for<'a> Foo<'a, Assoc = impl Sized + 'b> { 2 }
fn own() -> impl for<'a> Foo<'a, Assoc = impl for<'b> Qux<'b>> { 3 }
fn boxed<'b>(x: &'b str) -> Box<dyn Fn() -> Box<dyn Fn(&u8) -> usize + 'b> + 'b> { Box::new(move || Box::new(move |y| x.len() + *y as usize)) }
fn pair(x: &str) -> (impl Fn(&str) -> usize + '_, impl Fn(&u8) -> &u8) { (move |y| x.len() + y.len(), |y| y) }
fn main() {
    println!("{} {}", of_fn(&1).get().qux(), own().get().qux());
    let _ = outlives(&1).get();
    let (a, b) = pair("ab");
    println!("{} {} {}", boxed("abc")()(&4), a("cde"), b(&7));
}
