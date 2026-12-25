// What an operator or a cast makes is a value of its own: a pointer to it is no loan of the operands.
use std::ops::{Add, BitXor, Neg, Not, Shl};

trait Pick: Sized {
    fn pick(&self) -> &Self { self }
}
impl<T> Pick for T {}

fn second<A, B>(_: A, b: B) -> B { b }

/// The variable `$v` is changed while there is a pointer to the value of each expression.
macro_rules! lent {
    ($v:ident: $ty:ty = $first:expr, $then:expr; $($e:expr),+ $(,)?) => {{
        let mut $v: $ty = $first;
        $(
            let r = &($e);
            let was = *r;
            $v = $then;
            assert!(*r == was);
            assert!(second(&($e), { $v = $first; $v }) == $first);
            assert!(second(($e).pick(), { $v = $then; $v }) == $then);
            $v = $first;
        )+
        let _ = $v;
    }};
}

#[derive(Clone, Copy, PartialEq)]
struct N(i32);
impl Add for N { type Output = N; fn add(self, o: N) -> N { N(self.0 + o.0) } }
impl<'a> Add<&'a N> for &'a N { type Output = N; fn add(self, o: &N) -> N { N(self.0 * o.0) } }
impl BitXor for N { type Output = bool; fn bitxor(self, o: N) -> bool { self.0 != o.0 } }
impl Shl<i32> for N { type Output = N; fn shl(self, o: i32) -> N { N(self.0 << o) } }
impl Neg for N { type Output = N; fn neg(self) -> N { N(-self.0) } }
impl Not for &N { type Output = N; fn not(self) -> N { N(!self.0) } }

fn plain() {
    let mut v = true;
    let r = &(v | v);
    v = false;
    assert!(*r && !v);
    let mut n = 5;
    assert!(second(&(n ^ n), { n = 2; n }) == 2);
    assert!(second((n + n).pick(), { n = 3; n }) == 3);
    assert!(second(&(-n), { n = 4; n }) == 4);
    assert!(second(&(n += 1), { n = 6; n }) == 6);
    assert!(second(&(n <<= 1), { n = 7; n }) == 7);
    // Nor is what was read from behind a pointer, and is only then given a place.
    let r = &((*n.pick()) as u128);
    n = 8;
    assert!(*r == 7);
    let r = &{ (*n.pick()) };
    n = 9;
    assert!(*r == 8 && n == 9);
}

fn in_closures() {
    let mut y = 6;
    let and = |x: i32| 70 & x;
    let r = &and(y);
    y = 1;
    assert!(*r == 6 && and(y) == 0);
    let p = &raw const y;
    let left = |x: i32| 70 & x ^ y;
    let xor = |x: i32| *(unsafe { *p } ^ x).pick();
    assert!(left(2) == 3 && xor(3) == 2);
}

fn main() {
    lent!(v: i32 = 3, 4; v + v, v - 1, 2 * v, v / 2, v % 2, v & 1, 70 & v, v | v, v ^ v, v << 1, 1 << v, v >> 1);
    lent!(v: i32 = 3, 4; -v, -(-v), !v, !!v, -v | v, v + v * v, (v) ^ 0, { v } | 0, v as i32, v as u8, v as i64 as i32, -v as i32);
    lent!(v: i32 = 3, 4; v == v, v != 1, v < v, v <= 3, v == 3 && v > 1, v == 1 || v < 9, !(v == 3));
    lent!(v: u128 = 3, 4; v + v, v & 1, v | v, v ^ v, v << 1, v >> 1, !v, v as u8, v == v);
    lent!(v: f64 = 3.0, 4.0; v + v, 2.0 * v, v - 1.0, v / v, -v, v as i32, v < v);
    lent!(v: bool = true, false; v | v, v & v, v ^ v, !v, v == v, v && v, v || v, v as u8);
    lent!(v: N = N(3), N(4); v + v, &v + &v, v ^ v, v << 1, -v, !&v, v == v);
    plain();
    in_closures();
}
