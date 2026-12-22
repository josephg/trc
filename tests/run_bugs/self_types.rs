extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
struct F<'a>(&'a isize, isize); impl<'a> F<'a> { fn f<'b>(self: &'b F<'a>) -> isize { *self.0 } fn g(self: Self) -> isize { *self.0 } fn h(self: &Self, x: isize) -> isize { x + self.1 } fn m(self: &mut Self, x: isize) -> isize { self.1 += x; 2 } fn n(mut self: F<'a>) -> isize { self.1 += 1; self.1 } fn o(mut self) -> isize { self.1 += 2; self.1 } }
struct G<T>(T); impl<T: Copy> G<T> { fn a(self: &G<T>) -> T { self.0 } fn b(self: G<T>, _: isize) -> T { self.0 } } trait T { fn t(self: &Self) -> isize; fn u(self: Self) -> isize where Self: Sized; fn v(self: &mut Self) { p(8) } } impl T for isize { fn t(&self) -> isize { *self } fn u(self) -> isize { self + 1 } }
fn main() { let mut x = F(&3, 4); p(x.f()); p(x.h(1)); p(x.m(5)); p(x.1); p(F::h(&x, 2)); p(x.g()); p(F(&1, 2).n()); p(F(&1, 2).o()); p(G(5isize).a()); p(G(6isize).b(1)); p(9isize.t()); p(9isize.u()); 1isize.v(); }
