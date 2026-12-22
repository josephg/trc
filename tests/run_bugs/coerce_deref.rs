extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
static F: &(&'static str, u8) = &(&"foo", 1); const G: &str = &&&"four"; fn l(x: &str) -> isize { x.len() as isize } struct S { a: isize } fn s(x: &S) -> isize { x.a } fn m(x: &mut S) { x.a += 1; } fn i(x: &isize) -> isize { *x }
fn main() { p(l(F.0)); p(l(G)); let x = "abc"; p(l(&x)); p(l(&&x)); let mut a = S { a: 5 }; { let mut b = &mut a; m(&mut b); { let mut c = &mut b; m(&mut c); } p(s(&b)); p(s(&&b)); let r: &S = &&&b; p(r.a); } let y: &isize = &&7; p(*y); p(i(&&a.a)); let v = &[1isize, 2]; let w: &[isize; 2] = &v; p(w[1]); }
