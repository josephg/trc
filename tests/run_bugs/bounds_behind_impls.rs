// What a bound asks for behind an impl counts as if it stood there: `Into<f32>` comes to `f32: From<_>`, so a number with
// a point is an `f32`, and `Wrap<T>: Foo` comes to `T: Fn(i32)`, which tells the closure what it gets.
trait Foo {}
struct Wrap<T>(T);
impl<T: Fn(i32) -> String> Foo for Wrap<T> {}
fn call<T: Fn(i32) -> String>(f: T) -> String
where
    Wrap<T>: Foo,
{
    f(5)
}
fn only<T>(_: T)
where
    Wrap<T>: Foo,
{
}
fn size<T: Into<f32>>(x: T) -> (usize, f32) {
    (std::mem::size_of::<T>(), x.into())
}
fn main() {
    println!("{:?} {:?} {:?}", size(1.5), size(-(2.5)), size(1e5));
    let x = -4.0;
    println!("{:?} {:?}", size(x), std::mem::size_of_val(&x));
    println!("{}", call(|x| x.to_string()));
    only(|x| x.pow(2).to_string());
}
