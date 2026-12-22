//@ a.rs
pub enum V {}
pub enum O<T> { S(T), N }
struct In(V, u8);
pub struct Vis { pub v: V }
pub struct Hid { v: V }
pub fn f() -> O<Vis> { O::N }
pub fn h() -> O<Hid> { O::N }
pub fn own(x: O<Hid>) -> i32 { let O::N = x; 1 }
fn inner(x: O<In>) -> i32 { let O::N = x; 2 }
pub fn g() -> i32 { inner(O::N) }
//@ main.rs: a io
fn main() {
    let a::O::N = a::f();
    match a::h() { a::O::N => io::n(3), a::O::S(_) => io::n(4) }
    io::n(a::own(a::h()) as i64); io::n(a::g() as i64);
}
//@ expected
3
1
2
