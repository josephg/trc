extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
trait P { fn to(&self) -> isize { 7 } } impl P for isize {} impl P for &isize {} fn a<T, F: FnMut(T) -> isize>(v: T, f: &mut F) -> isize { f(v) } fn b<T, F>(v: T, f: &F) -> isize where F: Fn(&T) -> isize { f(&v) } fn c<F: Fn(isize) -> isize>(n: isize, f: &&F) -> isize { f(n) }
fn main() { p(a(0isize, &mut |x| x.to())); p(b(0isize, &|x| x.to())); p(c(3, &&|x| x.pow2())); let mut n = 0; a(4isize, &mut |x| { n += x; x.to() }); p(n); p(a(1isize, &mut (|x| x.to()))); } trait Q { fn pow2(self) -> isize; } impl Q for isize { fn pow2(self) -> isize { self * self } }
