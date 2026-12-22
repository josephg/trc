// E0277: an impl that is off
trait T {}
#[cfg(off)] impl T for i32 {}
fn f<X: T>(_x: X) {}
fn main() {
    f(1i32); //~
}
