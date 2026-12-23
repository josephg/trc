// `?Sized` by its path, and tuple structs and variants for types without a size as fns.
use std::borrow::Cow;
struct A<'a, T: ?::core::marker::Sized + Two>(&'a T); trait Two {} impl Two for [u8] {}
struct B<'a, T: ?core::marker::Sized>(&'a T);
fn f<T: ?::std::marker::Sized>(x: &T) -> usize { size_of_val(x) }
fn g(x: &(impl ?std::marker::Sized + ToString)) -> String { x.to_string() }
fn a(x: Option<&str>) -> Option<Cow<'_, str>> { x.map(Cow::Borrowed) }
fn b(x: Result<&str, u8>) -> Result<Cow<'_, str>, (u8, Cow<'static, str>)> { x.map(Cow::Borrowed).map_err(|e| (e, Cow::Borrowed("e"))) }
fn main() {
    let x: &[u8] = &[1, 2];
    let y = A(x); let b1 = B(x);
    println!("{:?} {:?} {} {}", y.0, b1.0, f(x), g("st"));
    struct C<'a, U: ?::core::marker::Sized>(&'a U); let c = C("x"); println!("{}", c.0);
    println!("{:?}", ["p", "q"].into_iter().map(B).map(|b| b.0.len()).sum::<usize>());
    println!("{:?} {:?} {:?}", a(Some("x")), b(Err(1)), b(Ok("r")));
}
