// E0603: a private type as an argument of a generic fn
mod a { struct S; pub fn g() { let _s = S; } }
fn f<T>() {}
fn main() {
    a::g();
    f::<a::S>(); //~
}
