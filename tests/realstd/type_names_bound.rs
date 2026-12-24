// `type_name` shows lifetimes of traits, and those left out in the parentheses of fn pointers and `dyn Fn`.
use std::{any::type_name as n, borrow::Cow, fmt::Debug};
trait L<'a> {} trait LA<'a> { type A; } trait LT<'a, T> {} trait LTA<'a, T> { type A; } trait L2<'a, 'b> {}
struct Bar<'a>(#[allow(unused)] &'a u8);
macro_rules! p { ($($t:ty,)*) => { $(println!("{:60} {}", stringify!($t), n::<$t>());)* } }
fn main() {
    p! { dyn L<'static>, dyn LA<'static, A = u32>, dyn LT<'static, Cow<'static, ()>>, dyn LTA<'static, u32, A = Cow<'static, ()>>, dyn for<'a> L<'a>, dyn for<'a> L2<'a, 'static>,
        fn(&u32) -> &u32, fn(fn(&u32)), fn(Bar), fn(&Bar), fn(&mut u8), fn((&u8, u8)), fn(&dyn Debug), fn(&mut (dyn Debug + Send)), fn() -> &'static str, fn(u8) -> &'static [&'static str],
        dyn Fn(&u8), dyn Fn(&u8) -> &u8, &dyn Fn(&str), Box<dyn Fn(Bar)>, dyn Fn() -> &'static u8, dyn FnMut(&dyn Debug) -> u8, dyn Debug + Send, Option<&'static u8>, }
}
