extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
struct S(&'static S, i32); static A: S = S(&B, 1); static B: S = S(&A, 2); static P: &i32 = &Q; static Q: i32 = *R; static R: &i32 = &Z; static Z: i32 = 40 + T[1] as i32; static T: [u8; 3] = [1, 2, 3]; const U: u8 = T[2]; const V: &[u8] = &T; static W: [u8; U as usize] = T; static mut M: i32 = 5; static N: (i32, &i32) = (*P, &Z);
#[derive(Clone, Copy)] struct Q2 { a: i64, b: &'static i32 } static K: Q2 = Q2 { a: 7, b: &Q }; static L: Q2 = K; static O: [Q2; 2] = [K, L]; static AR: [u8; 3] = [Z as u8, U, 9]; enum E { X = Z as isize, Y } 
const I: i32 = Z + 1; const J: &i32 = &Z; fn main() { p((A.0).1 as isize); p((A.0.0.0).1 as isize); p(*P as isize); p(Q as isize); p(U as isize); p(V[2] as isize); p(W[2] as isize); p((N.0 + *N.1) as isize); p((L.a + O[1].a) as isize); p((*L.b + *O[0].b) as isize); p(AR[0] as isize); p(E::Y as isize + E::X as isize); unsafe { M += 1; p(M as isize); } p((I + *J) as isize); }
