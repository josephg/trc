extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
const X: usize = { let a = 10usize; let b = &a; *b }; const Y: u8 = { let mut a = 1u8; a = 7; let b = &mut a; *b = *b + 2; a };
const Z: (u8, i16) = { let mut t = 5i16; { let r = &mut t; *r = *r * 3; } t = t + 1; (3, t) }; const W: isize = { let a = -4isize; let b = &a; let c = &b; **c }; static Q: [i8; 2] = { let a = -3i8; let b = &a; [*b, a] };
const B: bool = { let mut i = 0u8; let mut n = 0; while i < 5 { let r = &mut n; *r = *r + i; i = i + 1; } n == 10 };
const S: usize = { let s = "abc"; let r = &s; r.len() }; const F: usize = { let s: &[u8] = &[1, 2, 3]; let r = &s; let k = *r; k.len() };
type A = [(); { let a = 10_usize; let b: &usize = &a; *b }]; type C = [u8; ((1 < 2) == true) as usize + ((1 == 1) as usize)];
fn main() { p(X as isize); p(Y as isize); p(Z.1 as isize); p(W); p(Q[0] as isize + Q[1] as isize); p(B as isize); p(S as isize); p(F as isize); let a: A = [(); 10]; p(a.len() as isize); p(core::mem::size_of::<C>() as isize); }
