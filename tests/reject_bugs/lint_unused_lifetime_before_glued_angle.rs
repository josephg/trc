// The item ends with its body, though its head has a `>=` in it: the `'a` of the next fn is another one.
#![deny(unused_lifetimes)]
trait Lend {
    type Item<'b>;
}
fn first<'a, T>(_: T) //~ ERROR lifetime parameter `'a` never used
where
    T: for<'b> Lend<Item<'b>=&'b u8>,
{
}
fn second<'a>(x: &'a u8, _: &'a u8) -> &'a u8 {
    x
}
fn main() {
    second(&1, &2);
}
