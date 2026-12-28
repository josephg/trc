// `impl Trait + ?Sized` behind a pointer may stand for a type without a size, any other `impl Trait` not.
use std::fmt::Debug;
fn any<T: Debug + ?Sized>(x: &T) -> &(impl Debug + ?Sized) {
    x
}
fn sized<T: Debug>(x: &T) -> &impl Debug {
    x
}
fn inner<T: ?Sized + AsRef<str>>(x: &T) -> impl Iterator<Item = char> + '_ {
    x.as_ref().chars()
}
fn boxed<T: Debug + ?Sized>(x: Box<T>) -> impl Debug {
    x
}
struct W<T: ?Sized>(u8, T);
fn field<T: ?Sized + Debug>(w: &W<T>) -> (impl Debug + use<T>, &(impl Debug + ?Sized)) {
    (w.0, &w.1)
}
fn main() {
    println!("{:?} {:?} {:?}", any("abc"), any(&[1, 2][..]), any(&5));
    println!("{:?} {:?}", sized(&7u8), sized(&"x"));
    println!("{}", inner("héy").collect::<String>());
    println!("{:?}", boxed::<str>(Box::from("s")));
    let w: &W<[u16]> = &W(1, [2u16, 3]);
    println!("{:?}", field(w));
}
