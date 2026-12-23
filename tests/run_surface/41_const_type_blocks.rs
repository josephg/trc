struct D(u8); impl Drop for D { fn drop(&mut self) {} }
const A: [u8; { let mut i = 0; let mut s = 0; while i < 4 { s += i; i += 1; } s }] = { let mut a = [1; 6]; let mut k = 0; while k < 6 { a[k] = k as u8; k += 1; } a };
static B: ([u16; { let x = 2usize; x * 2 }], &str) = ([7; 4], "x");
struct G<T>(T); impl<T> G<T> { const Q: [Option<u8>; { let k = 3; if k > 2 { 5 } else { 1 } }] = { let q = Some(3); [q; 5] }; }
fn main() { const L: [i32; { let z = 1; z + 1 }] = { let u = 4; [u, u + 1] }; let _d = D(1); assert!(A[5] == 5 && A.len() == 6 && B.0[3] == 7 && B.1.len() == 1 && G::<u8>::Q[4] == Some(3) && L[1] == 5); }
