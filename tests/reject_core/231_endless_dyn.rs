// reached the recursion limit: two more instances for each, so that memory ends before the depth does
fn num(n: usize) { let _ = n; }
trait T { fn f(&self, n: usize) -> usize;
} impl T for u8 { fn f(&self, n: usize) -> usize { n } } struct W<'a, X, const L: u8>(&'a X);
impl<'a, X: T, const L: u8> T for W<'a, X, L> { fn f(&self, n: usize) -> usize { if n == 0 { return 0;
} let a: &dyn T = &W::<Self, 1>(self);
let b: &dyn T = &W::<Self, 2>(self);
a.f(n - 1) + b.f(n - 1) } } fn main() { num(W::<u8, 0>(&1).f(3));
}
