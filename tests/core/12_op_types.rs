// Operators whose result has another type than what they start with, in all places that expect something.
use std::ops::*;
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: u8) { unsafe { putchar(c as i32); } }
#[derive(Clone, Copy, PartialEq, PartialOrd)] struct Big { x: i64, y: i64, z: i64 }
#[derive(Clone, Copy, PartialEq, PartialOrd)] struct S(u8);
struct G<T>(T);
fn big(n: i64) -> Big { Big { x: n, y: n + 1, z: n + 2 } }
impl Mul<Big> for Big { type Output = S; fn mul(self, r: Big) -> S { S((self.x * r.z + self.y) as u8) } }
impl Mul<S> for S { type Output = Big; fn mul(self, r: S) -> Big { big(self.0 as i64 * r.0 as i64) } }
impl Mul<i32> for G<u8> { type Output = G<i64>; fn mul(self, r: i32) -> G<i64> { G(self.0 as i64 * r as i64) } }
impl Neg for S { type Output = Big; fn neg(self) -> Big { big(9) } }
impl Not for Big { type Output = S; fn not(self) -> S { S(self.z as u8) } }
impl Shl<u8> for S { type Output = [i64; 3]; fn shl(self, r: u8) -> [i64; 3] { [self.0 as i64, r as i64, 7] } }
fn id<T>(x: T) -> T { x }
fn ok(b: bool) { p(if b { b'.' } else { b'!' }); }
fn sum(b: Big) -> i64 { b.x + b.y + b.z }
fn ret() -> Big { S(3) * S(4) }
fn ret2() -> S { Big { x: 1, y: 2, z: 3 } * big(1) }
struct H { b: Big, s: S, g: G<i64> }
fn main() {
    let s = big(2) * big(1); ok(s.0 == 9);
    let s: S = big(2) * big(1); ok(s.0 == 9);
    let b: Big = S(3) * S(4); ok(b.x == 12);
    let b = S(3) * S(4); ok(b.z == 14);
    let b = id(S(3) * S(4)); ok(b.z == 14);
    let b = -S(3); ok(b.z == 11);
    let b = !big(3); ok(b.0 == 5);
    let b = !(-S(1)); ok(b.0 == 11);
    let g: G<i64> = G(3) * 4; ok(g.0 == 12);
    let g = id(G(3) * 4); ok(g.0 == 12);
    let g: G<i64> = G::<u8>(3) * 4; ok(g.0 == 12);
    let a = S(4) << 3; ok(a[0] + a[1] + a[2] == 14);
    let a: [i64; 3] = S(4) << 3; ok(a[0] + a[1] + a[2] == 14);
    let e = big(1) == big(2); ok(!e); let e: bool = big(1) < big(2); ok(e); let e = S(1) != S(2); ok(e); let e = (S(1), 2u8) == (S(1), 2); ok(e);
    let h = H { b: S(3) * S(4), s: big(2) * big(1), g: G(3) * 4 }; ok(h.b.y == 13 && h.s.0 == 9 && h.g.0 == 12);
    ok(ret().x == 12 && ret2().0 == 5);
    let t = (S(3) * S(4), big(2) * big(1)); ok(sum(t.0) == 39 && (t.1).0 == 9);
    let o = Some(S(3) * S(4)); ok(match o { Some(b) => b.x == 12, None => false });
    let x = [S(3) * S(4), S(1) * S(2)]; ok(x[1].x == 2);
    let c = if e { S(3) * S(4) } else { big(1) }; ok(c.x == 12);
    let c = S(3) * S(4) * (S(1) * S(1)); ok(c.0 == 49);
    let mut v = big(0); v = S(v.z as u8) * S(2); ok(v.x == 4);
    let f = |a: S| a * S(2); ok(f(S(4)).x == 8);
}
