// `x as $ty => ..` in a pattern's guard.
macro_rules! m { ($n:ident, $ty:ty, $f:ident, $max:expr) => {
    #[derive(Debug, Clone, Copy)] struct $n($ty);
    impl $n { const unsafe fn new(v: $ty) -> Self { $n(v) } }
    fn $f() -> ($n, usize) { let free = 3usize; (unsafe { $n::new(free as $ty + 1) }, $max) }
    impl std::ops::Shl<$ty> for $n { type Output = u8; fn shl(self, r: $ty) -> u8 { match r { 0 => 0, s if s >= u8::BITS as $ty => 1, s => 2 + s as u8 } } }
} }
m!(A, u8, fa, { u8::MAX as usize - 1 });
fn main() { println!("{:?} {} {} {}", fa(), A(1) << 0, A(1) << 9, A(1) << 3); }
