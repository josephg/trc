struct L<F> { f: F }
impl<F: Copy> Copy for L<F> {} impl<F: Clone> Clone for L<F> { fn clone(&self) -> Self { L { f: self.f.clone() } } }
#[derive(Clone, Copy)] struct M<F> { f: F }
fn copy<T: Copy>(t: T) -> (T, T) { (t, t) }
fn a() { let n = 5; let x = L { f: M { f: move || n } }; let (y, z) = copy(x); println!("{} {}", (y.f.f)(), (z.f.f)()); let w = x; println!("{}", (x.f.f)() + (w.f.f)()); }
fn g<I: Copy + std::fmt::Debug>(n: I) { let x = L { f: M { f: L { f: move || n } } }; let (y, z) = copy(x); println!("{:?} {:?}", (y.f.f.f)(), (z.f.f.f)()); }
fn r<I: Copy + std::fmt::Debug>(n: I) -> impl Fn() -> I + Copy { let x = L { f: move || n }; move || (x.f)() }
fn main() { a(); g(3); let c = r(8); let d = c; println!("{} {}", c(), d()); }
