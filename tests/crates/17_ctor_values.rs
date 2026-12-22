//@ a.rs
pub struct S(pub u8);
pub enum O<T> { S(T), N }
struct Hid(u8);
pub fn s() -> fn(u8) -> S { S }
pub fn o<T>() -> fn(T) -> O<T> { O::S }
pub const C: fn(u8) -> S = S;
pub fn some() -> fn(u8) -> Option<u8> { Some }
pub fn h() -> u8 { let f: fn(u8) -> Hid = Hid; f(3).0 }
//@ b.rs: a
pub fn s() -> fn(u8) -> a::S { a::S }
pub fn o<T>() -> fn(T) -> a::O<T> { a::O::S }
pub fn some() -> fn(u8) -> Option<u8> { Some }
//@ main.rs: a b io
fn main() {
    // (Whether two crates have the same address is up to the compiler.)
    let f: fn(u8) -> a::S = a::S; let g: fn(u8) -> Option<u8> = Some; io::n(f(1).0 as i64 + g(2).unwrap() as i64 + a::some()(3).unwrap() as i64 + b::some()(4).unwrap() as i64 + (a::C)(5).0 as i64 + a::s()(6).0 as i64);
    io::n(b::s()(9).0 as i64); io::n(a::h() as i64); io::n(match b::o()(4) { a::O::S(x) => x, a::O::N => 0 });
}
//@ expected
21
9
3
4
