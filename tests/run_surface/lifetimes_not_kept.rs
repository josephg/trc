// What an `impl Trait` says of how long it lives counts, not what it captures; closures that a cast tells their type; closures in closures; a bound that only an impl fulfils.
#![allow(warnings)]
trait Captures<'a> {}
impl<T> Captures<'_> for T {}
trait Outlives<'a>: 'a {}
impl<'a, T: 'a> Outlives<'a> for T {}

fn forever(x: &mut i32) -> impl Sized + Captures<'_> + 'static {}
fn any<'o>(v: &'o Vec<i32>) -> impl Captures<'o> + for<'a> Outlives<'a> {}
fn opaque() {
    let i = &mut 1;
    let x = forever(i);
    let y = forever(i);
    let z;
    {
        let short = &mut 1;
        z = forever(short);
    }
    let a = any(&vec![]);
}

fn cast() -> impl Into<for<'a> fn(&'a ())> { (|_| {}) as for<'a> fn(&'a ()) }

trait Two<'a, 'b> {}
trait One<'b> {}
impl<'a, 'b, T: One<'b>> Two<'a, 'b> for T {}
fn two<'b, T: for<'a> Two<'a, 'b>>() {}
fn other<'a, T: for<'b> Two<'a, 'b> + One<'static>>() { two::<T>(); }

fn main() {
    let x = ();
    || || || || || || || || || || || || || || || || || || || || || || || || || || || || || || || || || || || || || || || || [&(), &x];
    opaque();
    cast().into()(&());
    println!("ok");
}
fn shown<T: std::fmt::Display>(x: T) -> &'static (impl Sized + 'static) { &() }
fn of_a_temporary() { let l = shown(String::from("a").as_str()); let m = l; }
fn first<'a>(x: impl 'a + Fn(&'a str) + Send) -> Box<dyn Send + 'a> { Box::new(x) }
