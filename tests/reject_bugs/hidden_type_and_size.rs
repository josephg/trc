use std::fmt::Debug;
fn param<T: Debug + ?Sized>(x: &T) -> &impl Debug { //~ ERROR the size for values of type `T` cannot be known
    x
}
fn said<T: Debug + ?Sized>(x: &T) -> &(impl Debug + Sized) { //~ ERROR the size for values of type `T` cannot be known
    x
}
fn text(x: &str) -> &impl Debug { //~ ERROR the size for values of type `str` cannot be known
    x
}
fn main() {
    println!("{:?} {:?} {:?}", param("abc"), said("x"), text("y"));
}
