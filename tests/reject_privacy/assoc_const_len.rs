mod m { pub struct S; impl S { const N: usize = 1; } }
fn main() { let _c = [0u8; m::S::N]; }
