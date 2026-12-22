extern "C" { fn putchar(c: i32) -> i32; }
struct T(i32, u8); #[derive(Clone, Copy)] enum E { A(i32), B }
const F: fn(i32, u8) -> T = T; const G: fn(i32) -> E = E::A;
const fn mk(x: i32) -> T { T(x, 1) }
const Y: T = { let c = T; c(6, 1) }; const X: T = mk(4);
fn main() { let t = F(1, 2); if let E::A(3) = G(3) { if t.0 == 1 && X.0 == 4 && Y.0 == 6 { unsafe { putchar(65); } } } }
