// E0005: that a private field is empty is not known elsewhere
//@ a.rs
pub enum V {}
pub enum O<T> { S(T), N }
pub struct Hid { v: V }
pub fn h() -> O<Hid> { O::N }
//@ main.rs: a
fn main() { let a::O::N = a::h(); } //~
