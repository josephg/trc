fn a<const N: usize>(x: [u32; N]) -> bool { match x { [1, 2] => true, _ => false } } //~ ERROR E0308
fn b<const N: usize>(x: [u32; N]) -> bool { match x { [1, ..] => true, _ => false } } //~ ERROR E0730
fn c<const N: usize>(x: &[u32; N]) -> bool { let [_a, _b, ..] = x; true } //~ ERROR E0730
fn main() {}
