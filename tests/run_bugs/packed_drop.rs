// What is dropped, compared or hashed in something packed is at an aligned address, as rustc moves it to one.
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
static mut SUM: u64 = 0;
fn see(v: u64, a: usize, al: usize) { assert!(a % al == 0); unsafe { SUM = SUM * 7 + v; } }
fn sum() -> u64 { unsafe { let s = SUM; SUM = 0; s } }
struct D(u64);
impl Drop for D { fn drop(&mut self) { see(self.0, self as *mut D as usize, 8); } }
struct S(u16);
impl Drop for S { fn drop(&mut self) { see(self.0 as u64, self as *mut S as usize, 2); } }
struct Z;
impl Drop for Z { fn drop(&mut self) { see(1, 0, 1); } }
struct W { a: S, z: Z, b: D }
#[repr(packed)] struct P(u8, W);
#[repr(packed)] struct One(u8, D);
#[repr(packed(2))] struct Two(u8, S, D);
#[repr(packed)] struct G<T>(u8, T, u8);
#[repr(packed)] struct Own(u8, D);
impl Drop for Own { fn drop(&mut self) { see(3, 0, 1); } }
enum E { A(D), B(u8, S), C }
#[repr(packed)] struct Arr { x: u8, a: [D; 3], e: E }
struct Out { x: u8, p: One, q: G<Two> }
fn w(n: u64) -> W { W { a: S(n as u16), z: Z, b: D(n + 1) } }
fn moved<T>(t: T) { let m = ([0u64; 0], 1u8, G(1, t, 2)); let G(_, x, _) = m.2; drop(x); }
fn maybe(n: i32) { let m = ([0u64; 0], P(0, w(n as u64))); if n > 1 { let _z = m.1.1.z; } if n > 2 { let _b = m.1.1.b; } }

#[derive(Copy, Clone)] struct A(u64);
fn at(a: &A) { assert!(a as *const A as usize % 8 == 0); }
impl PartialEq for A { fn eq(&self, o: &A) -> bool { at(self); at(o); self.0 == o.0 } }
impl Eq for A {}
impl PartialOrd for A { fn partial_cmp(&self, o: &A) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for A { fn cmp(&self, o: &A) -> Ordering { at(self); at(o); self.0.cmp(&o.0) } }
impl Hash for A { fn hash<H: Hasher>(&self, h: &mut H) { at(self); h.write_u64(self.0); } }
#[repr(packed)] #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)] struct Q(A, u8, A);
#[repr(packed)] #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)] struct R<T> { b: u8, t: T, w: u32 }
#[derive(PartialEq, PartialOrd)] #[repr(C)] struct Dis<T>(u8, T);
struct H(u64);
impl Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for x in b { self.0 = (self.0 * 31 + *x as u64) % 1000003; } } }
fn hash<T: Hash>(t: &T) -> u64 { let mut h = H(1); t.hash(&mut h); h.finish() }

fn main() {
    { let _p = ([0u64; 0], P(0, w(5))); } assert!(sum() == (5 * 7 + 1) * 7 + 6);
    { let _p = ([0u64; 0], One(0, D(9)), 1u8); } assert!(sum() == 9);
    { let _p = ([0u64; 0], 1u8, Two(0, S(3), D(4))); } assert!(sum() == 25);
    { let _p = ([0u64; 0], 1u8, G(0, D(4), 1), G(1, S(5), 1)); } assert!(sum() == 33);
    { let _p = ([0u64; 0], 1u8, Own(0, D(4))); } assert!(sum() == 25);
    { let _p = ([0u64; 0], 1u8, Arr { x: 0, a: [D(1), D(2), D(3)], e: E::B(1, S(4)) }); } assert!(sum() == ((7 + 2) * 7 + 3) * 7 + 4);
    { let _p = [Arr { x: 0, a: [D(0), D(0), D(1)], e: E::A(D(2)) }, Arr { x: 0, a: [D(0), D(0), D(3)], e: E::C }]; } assert!(sum() == (7 + 2) * 7 * 7 * 7 + 3);
    { let _o = Out { x: 1, p: One(1, D(1)), q: G(1, Two(1, S(2), D(3)), 1) }; } assert!(sum() == (7 + 2) * 7 + 3);
    { let mut p = ([0u64; 0], One(0, D(2))); p.1.1 = D(3); assert!(sum() == 2); p.1.0 = 1; } assert!(sum() == 3);
    { let mut p = ([0u64; 0], P(0, w(2))); p.1.1.a = S(7); assert!(sum() == 2); p.1.1.b = D(8); assert!(sum() == 3); p.1.1 = w(1); assert!(sum() == (7 * 7 + 1) * 7 + 8); } assert!(sum() == 7 * 7 + 7 + 2);
    { let mut g = ([0u64; 0], G(0, D(2), 0)); let r = &mut g.1; r.1 = D(5); assert!(sum() == 2); } assert!(sum() == 5);
    { let m = ([0u64; 0], P(0, w(5))); let _x = m.1.1.z; } assert!(sum() == (7 + 5) * 7 + 6);
    moved(D(6)); assert!(sum() == 6); moved(w(1)); assert!(sum() == 7 * 7 + 7 + 2); moved([S(1), S(2)]); assert!(sum() == 9);
    maybe(1); assert!(sum() == 7 * 7 + 7 + 2); maybe(2); assert!(sum() == (7 + 2) * 7 + 3); maybe(3); assert!(sum() == (1 * 7 + 4) * 7 + 3);
    let (a, b) = (Dis(0, Q(A(1), 2, A(3))), Dis(0, Q(A(1), 2, A(4))));
    assert!(a == a && a != b && a < b && a.1.cmp(&b.1) == Ordering::Less);
    let (c, d) = (Dis(0, R { b: 1, t: A(7), w: 9 }), Dis(0, R { b: 1, t: A(6), w: 10 }));
    assert!(c == c && c != d && c > d && c.1.cmp(&c.1) == Ordering::Equal && c.1.clone() == c.1);
    assert!(hash(&a.1) != hash(&b.1) && hash(&c.1) == hash(&c.1.clone()));
}
