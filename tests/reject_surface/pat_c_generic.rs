trait T { const K: u8; }
fn f<X: T>(x: u8) -> i32 { match x { X::K => 1, _ => 2 } }
fn main() {}
