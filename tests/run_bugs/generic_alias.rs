extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
mod m { pub struct Pair<A, B> { pub a: A, pub b: B } impl<A: Copy, B> Pair<A, B> { pub const N: usize = core::mem::size_of::<A>(); pub fn new(a: A, b: B) -> Self { Pair { a, b } } pub fn a(&self) -> A { self.a } } pub type Two<T> = Pair<T, T>; }
use m::*; type P8 = Two<u8>; type Fst<X> = Pair<X, u8>; type Ref<'a, T> = &'a T; type Arr<T> = [T; 3]; type F<A, R> = fn(A) -> R; type Rev<A, B> = Pair<B, A>; type Tup<T> = (T, Opt<T>);
enum Opt<T> { N, S(T) } type O<T> = Opt<T>; type It<X> = <X as Tr>::I; trait Tr { type I; const C: usize; } impl Tr for u8 { type I = u16; const C: usize = 9; } type Q<T> = <T as Tr>::I;
struct T1; type TT = T1; struct H<T> { f: Fst<T>, g: It<u8> }
impl<T: Copy> Tr for Two<Opt<T>> { type I = T; const C: usize = 4; }
fn g<T: Tr, U>(x: It<T>, y: Ref<U>, z: U) -> (It<T>, Tup<U>) { let w: It<T> = x; let _a: TT = T1; let _ = y; (w, (z, O::N)) }
fn id<T>(x: T) -> T { let y: Fst<T> = Fst { a: x, b: 1 }; let Fst { a, b: _ } = y; a }
fn sum(a: Arr<i32>) -> i32 { a[0] + a[1] + a[2] }
fn main() {
  let a = P8::new(1, 2); p(a.b as isize); let b = Two::new(300u16, 5); p(b.b as isize + b.a() as isize); p(Two::<u32>::N as isize); p(Fst::<u64>::N as isize); p(m::Two::<u16>::N as isize);
  let c = Rev::<u8, u32> { a: 70000, b: 3 }; p(c.a as isize); let d: Rev<u8, _> = Rev { a: 5u64, b: 1 }; p(core::mem::size_of::<Rev<u8, u64>>() as isize + d.a as isize);
  p(sum([1, 2, 3]) as isize); let f: F<Arr<i32>, i32> = sum; p(f([4, 5, 6]) as isize);
  let (x, (y, z)) = g::<u8, i64>(500, &1, 77); p(x as isize); p(y as isize); match z { O::N => p(1), O::S(v) => p(v as isize) } match O::S(4u8) { O::<u8>::S(v) => p(v as isize), Opt::N => {} }
  p(id(9u8) as isize); let h = H { f: Fst::new(1i8, 2), g: 999 }; p(h.f.a as isize + h.g as isize); let e: Pair<i32, i32>; let s; (e, Two { a: s, .. }) = (Two::new(1, 2), Two::new(3u8, 4)); p(e.a as isize + s as isize);
  p(<Two<Opt<u8>> as Tr>::C as isize); p(<Two<Opt<u8>>>::C as isize);
}
