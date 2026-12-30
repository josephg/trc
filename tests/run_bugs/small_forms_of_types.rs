// Brackets with nothing in them, a `+` at the end, and defaults for the arguments that a value's path leaves out.
use std::fmt::Debug;
struct Here;
struct Two<T, A = Here>(Option<(T, A)>);
enum Kind<T, A = Here> {
    Some(T),
    None(Option<A>),
}
struct Empty<>;
fn none<>() -> i32<> {
    4
}
fn get<T>() -> Result<T, i32> {
    Err(3)
}
fn never() -> Result<(), i32> {
    let one = get()?;
    let _: () = one;
    // Nothing tells what this is, so it is `!`.
    let two = get()?;
    two
}
fn boxed<T>(x: (T, ())) -> Box<T> {
    Box::new(x.0)
}
fn main() {
    let x: Box<dyn Debug+> = Box::new(3) as Box<dyn Debug+>;
    println!("{x:?} {}", none::<>());
    println!("{}", std::mem::size_of_val(&Two::<u8>(None)));
    if let Kind::Some::<u8>(n) = Kind::<u8>::Some(3) {
        println!("{n}");
    }
    println!("{}", matches!(Kind::None::<u8>(None), Kind::None(_)));
    let _ = Empty::<>;
    println!("{:?}", never());
    let _: Box<dyn Send> = boxed((1, ()));
}
