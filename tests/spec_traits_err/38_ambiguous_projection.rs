// E0221: `T::Out` is in two of the bounds
trait A {
    type Out;
}
trait B {
    type Out;
}
fn f<T: A + B>(t: T::Out) {}
fn main() {}
