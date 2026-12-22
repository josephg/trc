//@ a.rs
pub struct Id(pub i64);
pub static mut MADE: i64 = 0;
pub fn id() -> Id { unsafe { MADE += 1; Id(MADE) } }
#[macro_export] macro_rules! id { () => { $crate::id().0 } }
//@ b.rs: a
pub fn make() -> a::Id { a::id() }
pub fn mac() -> i64 { a::id!() }
pub mod only_b { pub enum E { X, Y(i64) } pub static TABLE: [i64; 2] = [5, 6]; }
//@ c.rs: a io
pub fn take(x: a::Id) -> i64 { x.0 * 10 }
pub fn show(x: &a::Id) { io::n(x.0); }
pub fn gen<T, F: Fn(T) -> i64>(x: T, f: F) -> i64 { f(x) + a::id!() }
//@ d.rs: c b
pub fn both() -> i64 { c::take(b::make()) + b::mac() }
//@ e.rs: b io
pub fn sum() -> i64 { b::only_b::TABLE[0] + b::only_b::TABLE[1] + b::make().0 }
//@ main.rs: e b c d a io
fn main() {
    io::n(c::take(b::make())); c::show(&a::id()); io::n(b::mac()); io::n(d::both());
    io::n(c::gen(3i64, |x| x + 1)); io::n(e::sum());
    if let b::only_b::E::Y(x) = b::only_b::E::Y(8) { io::n(x); }
    io::n(unsafe { a::MADE });
}
//@ expected
10
2
3
45
10
18
8
7
