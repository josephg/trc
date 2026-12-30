struct S<T>(T);
impl<T> S<T> { const C: () = assert!(std::mem::size_of::<T>() == 4, "size"); fn go() { if false { let _ = Self::C; } } }
fn main() { S::<u32>::go(); S::<u8>::go(); }
