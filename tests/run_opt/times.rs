// Products with constants, and elements of all kinds of sizes: `lea` and shifts instead of a multiplication.
macro_rules! times { ($t:ty: $($v:literal)*) => {{ #[inline(never)] fn f(x: $t, s: &mut u64) { let mut y = x; $(*s = s.rotate_left(5) ^ x.wrapping_mul($v) as u64; y = y.wrapping_mul($v).wrapping_add(1); *s = s.rotate_left(3) ^ (y as i64 as u64);)* }
    let mut s = 0; for i in 0..200u64 { f((i.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 7) as $t, &mut s); } println!("{} {s}", stringify!($t)); }} }
#[inline(never)] fn at<T: Copy>(v: &[T], i: usize) -> T { v[i] }
#[inline(never)] fn put<T: Copy>(v: &mut [T], i: usize, j: usize) { v[i] = v[j]; }
macro_rules! sizes { ($($n:literal)*) => { $({ let mut v = [[0u8; $n]; 9]; for i in 0..9 { for j in 0..$n { v[i][j] = (i * 31 + j) as u8; } } put(&mut v, 2, 7); let mut s = 0u32; for i in 0..9 { for b in at(&v, i) { s = s.wrapping_mul(33) ^ b as u32; } } print!("{s} "); })* println!(); } }
macro_rules! words { ($($n:literal)*) => { $({ let mut v = [[0u32; $n]; 9]; for i in 0..9 { for j in 0..$n { v[i][j] = (i * 31 + j) as u32; } } put(&mut v, 3, 6); let mut s = 0u32; for i in 0..9 { for b in at(&v, i) { s = s.wrapping_mul(33) ^ b; } } print!("{s} "); })* println!(); } }
fn main() {
    times!(u8: 2 3 4 5 6 7 8 9 10 12 16 18 20 24 36 40 64 72 80 96 100);
    times!(i8: 2 3 4 5 6 7 8 9 10 12 16 18 20 24 36 40 64 72 80 96 100);
    times!(u16: 2 3 4 5 6 7 8 9 10 12 16 18 20 24 36 40 64 72 80 96 100);
    times!(i16: 2 3 4 5 6 7 8 9 10 12 16 18 20 24 36 40 64 72 80 96 100);
    times!(u32: 2 3 4 5 6 7 8 9 10 12 16 18 20 24 36 40 64 72 80 96 100);
    times!(i32: 2 3 4 5 6 7 8 9 10 12 16 18 20 24 36 40 64 72 80 96 100);
    times!(u64: 2 3 4 5 6 7 8 9 10 12 16 18 20 24 36 40 64 72 80 96 100);
    times!(i64: 2 3 4 5 6 7 8 9 10 12 16 18 20 24 36 40 64 72 80 96 100);
    times!(usize: 2 3 4 5 6 7 8 9 10 12 16 18 20 24 36 40 64 72 80 96 100);
    times!(u32: 65536 196608 1073741824 2147483648 3221225472);
    times!(u64: 4294967296 12884901888 4611686018427387904 9223372036854775808);
    sizes!(1 2 3 4 5 6 7 8 9 10 11 12 15 16 18 20 24 32 36 40 48 64 72 80 96 128 144 160 192 288);
    words!(1 2 3 4 5 6 7 8 9 10 12 16 18 20 24 32 36 48 72);
}
