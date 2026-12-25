// What `for<'a>` rules out when an impl is chosen: the leak check of rustc.
use std::any::type_name;

trait Pair<T, U> {}
impl<'a> Pair<&'a str, &'a str> for () {}
impl<'a> Pair<&'a str, String> for () {}
fn pair<T: for<'a> Pair<&'a str, U>, U>() -> &'static str { type_name::<U>() }

trait Fixed<'a> {}
impl Fixed<'static> for () {}
trait Pick<T> {}
impl Pick<u32> for () where for<'a> (): Fixed<'a> {}
impl Pick<u16> for () {}
fn pick<T: Pick<U>, U>() -> &'static str { type_name::<U>() }

trait Item<'a> { type Out; }
impl Item<'static> for u8 { type Out = u32; }
trait Asks<'a> {}
impl<'a, T: Item<'a, Out = u32>> Asks<'a> for T {}
trait Deep<T> {}
impl<T: for<'a> Asks<'a>> Deep<i64> for T {}
impl<T> Deep<i8> for T {}
fn deep<T: Deep<U>, U>() -> &'static str { type_name::<U>() }

// The two impls do not overlap: `U` cannot be `&'a str` for all `'a`.
struct W<T, U>(T, U);
trait Holds<T> {}
impl<'a> Holds<W<&'a str, &'a str>> for () {}
impl<'a> Holds<W<&'a str, String>> for () {}
trait Short { fn short(&self) -> u8; }
impl Short for &str { fn short(&self) -> u8 { 1 } }
trait Apart<U> { fn which(&self, _: U) -> u8; }
impl<T: for<'a> Holds<W<&'a str, U>>, U> Apart<U> for T { fn which(&self, _: U) -> u8 { 10 } }
impl<U: Short> Apart<U> for () { fn which(&self, u: U) -> u8 { u.short() } }

// A type of the where-clause tells the argument.
trait Has { type Of<T>; }
struct B<T>(#[allow(dead_code)] T);
impl<'a, T> Has for &'a T { type Of<X> = i32; }
fn told<T>() -> i32 where for<'a> &'a T: Has<Of<B<u8>> = i32> { let x: <&T as Has>::Of<B<_>> = 7i32; x }

// Within `for<'a>` the type stays as it is written.
trait Life<'a> { type Assoc; }
impl<'a> Life<'a> for u8 { type Assoc = &'a u8; }
fn give<T: for<'a> Life<'a>>() -> for<'a> fn(<T as Life<'a>>::Assoc) { |_| {} }
fn take<T: for<'a> Life<'a>>() -> usize { let f: for<'a> fn(<_ as Life<'a>>::Assoc) = give::<T>(); size_of_val(&f) }

// What the call has to give tells what the closure gives: a `Box<dyn Name>`.
trait Yokeable<'a>: 'static { type Output: 'a; }
trait Name { fn name(&self) -> String; }
impl Name for &str { fn name(&self) -> String { format!("str {self}") } }
struct Text;
impl<'a> Yokeable<'a> for Text { type Output = &'a str; }
struct Any;
impl<'a> Yokeable<'a> for Any { type Output = Box<dyn Name + 'a>; }
struct Shown<Y>(String, std::marker::PhantomData<Y>);
struct Yoke<Y>(String, std::marker::PhantomData<Y>);
impl Yoke<Text> {
    fn map<Y: for<'a> Yokeable<'a>>(&self, f: for<'a> fn(&'a str, &'a ()) -> <Y as Yokeable<'a>>::Output, show: for<'a> fn(<Y as Yokeable<'a>>::Output) -> String) -> Shown<Y> {
        Shown(show(f(&self.0, &())), std::marker::PhantomData)
    }
}
fn upcast(y: &Yoke<Text>) -> Shown<Any> { y.map(|s, _| { if s.len() > 9 { return Box::new("long"); } Box::new(s) }, |x| x.name()) }

fn main() {
    println!("{}", upcast(&Yoke("abc".to_string(), std::marker::PhantomData)).0);
    println!("{} {} {}", pair::<(), _>(), pick::<(), _>(), deep::<u8, _>());
    println!("{} {}", ().which("a"), ().which(String::new()));
    println!("{} {}", told::<u8>(), take::<u8>());
}
