// What is due does not change between the first panic that is possible and the last one: until there its address has to stay where the first one finds it.
use std::panic::{catch_unwind, AssertUnwindSafe, set_hook};
struct D(i32); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct P { a: D, b: D }
#[inline(never)] fn id<T>(x: T) -> T { x }
#[inline(never)] fn over(mut p: D) { p.0 += 1; let mut i = i32::MAX - 9; loop { i += 1; } }
#[inline(never)] fn two(mut p: P) -> i32 { p.a.0 += 1; let mut i = i32::MAX - 9; loop { i += 1; if i == 5 { return i; } } }
#[inline(never)] fn many(mut p: P, q: &[i32]) -> i32 {
    p.b.0 += q[0];
    let (mut a, mut b, mut c, mut d, mut e, mut f) = (q[1], q[2], q[3], q[1], q[2], q[3]);
    let (mut g, mut h, mut i, mut j, mut k, mut l) = (id(1), id(2), id(3), id(4), id(5), id(6));
    loop { a += b; b += c; c += d; d += e; e += f; f += g; g += h; h += i; i += j; j += k; k += l; l += id(a & 1) + 1; }
}
#[inline(never)] fn index(mut p: D, q: &[usize]) -> usize { p.0 += 1; let mut n = 0; let mut s = 0; loop { s ^= q[n]; n += 1; } }
#[inline(never)] fn calls(p: &mut Option<D>, x: D) { p.as_mut().unwrap().0 += 1; let y = x; let mut n = 5u8; loop { n -= id(1); println!("{n}"); } }
#[inline(never)] fn boxed(mut p: Box<D>, v: Vec<D>) { p.0 += 1; let mut n = id(250u8); loop { n += 1; if n == 0 { drop(v); return; } } }
fn main() {
    set_hook(Box::new(|_| {}));
    let t = |f: &mut dyn FnMut()| println!("{}", catch_unwind(AssertUnwindSafe(f)).is_err());
    t(&mut || over(D(1)));
    t(&mut || { two(P { a: D(1), b: D(2) }); });
    t(&mut || { many(P { a: D(1), b: D(2) }, &[1, 2, 3, 4]); });
    t(&mut || { index(D(5), &[1, 2, 3]); });
    let mut o = Some(D(7)); t(&mut || calls(&mut o, D(8)));
    t(&mut || boxed(Box::new(D(9)), vec![D(10), D(11)]));
}
