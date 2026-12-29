// edition: 2024
// The number of a variant, whatever the layout of its enum is.
enum H { X = 3 }
enum E { V = H::X as isize + 4, W }
fn param<Q>(_: Q) -> u8 { enum R { S } use R::S; 1 + S as u8 }
fn main() { println!("{} {} {}", E::V as i32, E::W as i32, param(1)); let h = H::X; println!("{}", h as u8); }
