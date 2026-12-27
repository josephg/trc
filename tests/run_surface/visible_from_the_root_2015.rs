// edition: 2015
// Until 2018 `::` in front of the path of a visibility is the root of the crate, as in other paths.
mod a {
    pub mod b {
        pub(in ::a) fn f() -> u8 { 1 }
        pub(in a) fn g() -> u8 { 2 }
        pub(in ::a::b) struct S(u8);
        pub(in a::b) fn h() -> S { S(3) }
        pub struct T { pub(in ::a) x: u8, pub(in ::a::b) y: u8 }
        pub fn t() -> T { T { x: h().0, y: 4 } }
        impl T { pub(in ::a) fn y(&self) -> u8 { self.y } }
    }
    pub fn all() -> [u8; 4] { [b::f(), b::g(), b::t().x, b::t().y()] }
}
fn main() { println!("{:?}", a::all()); }
