mod m { pub struct U; #[derive(Clone, Copy)] pub struct S { pub a: u32, pub(crate) b: u32 } impl S { pub const Z: S = S { a: 0, b: 0 }; } }
fn main() { let _u = m::U; let s = m::S { a: 1, ..m::S::Z }; let _x = s.b; }
