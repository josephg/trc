// Until 2018 the only argument of `panic!` is any value, and not a format string.
//@ a.rs: io ; --edition 2018
pub struct A(pub u8);
pub fn f(x: u32) -> u32 {
    if x == 10 { panic!(A(1)) } if x == 11 { panic!("{}") } if x == 12 { panic!("{") } if x == 13 { std::panic!(x + 1); } if x == 14 { panic!("}",) } if x == 15 { panic!("{} {x}", 1, x = x) }
    assert!(x < 16, "{}"); assert!(x < 17, A(2)); if x == 9 { panic!(concat!("{", 1)) } x
}
//@ main.rs: a io
fn main() { io::n(a::f(1) as i64); io::n(a::f(9 + (a::f(2) == 3) as u32 * 2 - 1) as i64); }
//@ expected
1
8
