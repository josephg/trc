// `impl Trait` as the type of an argument.
trait Area { fn area(&self) -> i32; fn scaled(&self, by: impl Fn(i32) -> i32) -> i32 { by(self.area()) } }
struct Sq(i32); impl Area for Sq { fn area(&self) -> i32 { self.0 * self.0 } }
struct Re(i32, i32); impl Area for Re { fn area(&self) -> i32 { self.0 * self.1 } fn scaled(&self, by: impl Fn(i32) -> i32) -> i32 { by(self.area()) + 1 } }
fn two(a: &impl Area, b: impl Area) -> i32 { a.area() * 100 + b.area() }
fn sum(x: impl IntoIterator<Item = impl IntoIterator<Item = i32>>) -> i32 { let mut s = 0; for a in x { for b in a { s += b; } } s }
fn twice<T: Copy>(x: T, g: impl Fn(T) -> T) -> T { g(g(x)) }
fn len<const N: usize>(_: [impl Copy; N], g: impl Fn(usize) -> usize) -> usize { g(N) }
struct S(i32);
impl S { fn with(&mut self, mut f: impl FnMut(&mut i32)) -> &mut Self { f(&mut self.0); self } }
struct P<T>(T);
impl<T: Copy> P<T> { fn map<U>(&self, g: impl Fn(T) -> U) -> P<U> { P(g(self.0)) } }
fn borrow<'a>(x: impl Fn() -> &'a i32 + 'a, y: impl for<'b> Fn(&'b i32) -> &'b i32) -> i32 { *x() + *y(&3) }
fn count(n: usize, x: impl Copy) -> usize { if n == 0 { 0 } else { 1 + count(n - 1, x) } }
fn dbl(x: i32) -> i32 { x * 2 }
static mut N: i32 = 0;
struct D; impl Drop for D { fn drop(&mut self) { unsafe { N += 1; } } } trait Mark {} impl Mark for D {}
fn eat(_x: impl Mark) {}
fn main() {
    assert_eq!(two(&Sq(3), Re(2, 5)), 910);
    assert_eq!(Sq(2).scaled(|a| a + 1), 5);
    assert_eq!(Re(2, 2).scaled(dbl), 9);
    assert_eq!(sum([[1, 2], [3, 4]]), 10);
    assert_eq!(twice::<u8>(1, |x| x + 1), 3);
    assert_eq!(twice(1i64, |x| x + 5), 11);
    assert_eq!(len([1, 2], dbl_u) + len::<3>([0u8; 3], |x| x), 7);
    let mut s = S(1); s.with(|x| *x += 1).with(|x| *x *= 10);
    assert_eq!(s.0, 20);
    assert!(P(3).map(|x| x == 3).0);
    let v = 5;
    assert_eq!(borrow(|| &v, |x| x), 8);
    assert_eq!(count(5, 'a'), 5);
    let f: fn(i32) -> i32 = |x| x + 7;
    assert_eq!(twice(1, f), 15);
    eat(D); eat(D);
    assert_eq!(unsafe { N }, 2);
}
fn dbl_u(x: usize) -> usize { x * 2 }
