trait T { const A: u8; }
fn a<const N: u8>(x: u8) -> bool {
    match x {
        N => true, //~ ERROR E0158
        _ => false,
    }
}
fn b<X: T>(x: u8) -> bool {
    match x {
        X::A => true, //~ ERROR E0158
        _ => false,
    }
}
fn main() {}
