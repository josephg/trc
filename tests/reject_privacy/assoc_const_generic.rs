mod m { pub struct S<T>(pub T); impl<T> S<T> { const C: u32 = 1; } }
fn main() { let _c = m::S::<u8>::C; }
