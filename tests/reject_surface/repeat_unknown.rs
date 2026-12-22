struct F<T>(T); trait Tr<const N: usize> {} impl Tr<1> for i32 {} impl Tr<2> for u32 {} fn g<const N: usize, T: Tr<N>>(_: &T, _: &[F<T>; N]) {} fn main() { let a = 1; let b = [F(a); _]; g(&a, &b); }
