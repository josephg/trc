// `assert_eq!` and its like borrow their operands: nothing is moved, copied or dropped before its time.
use std::cell::Cell;
extern "C" { fn putchar(c: i32) -> i32; }
fn out(c: u8) { unsafe { putchar(c as i32); } }
#[derive(Debug)] struct D(u8, [u32; 4]); impl Drop for D { fn drop(&mut self) { out(self.0); } } impl PartialEq for D { fn eq(&self, o: &D) -> bool { out(b'='); self.1 == o.1 } } impl PartialEq<u32> for D { fn eq(&self, o: &u32) -> bool { self.1[0] == *o } } impl PartialEq<[u32]> for D { fn eq(&self, o: &[u32]) -> bool { self.1 == *o } }
fn d(c: u8) -> D { out(c + 32); D(c, [1, 2, 3, 4]) }
#[derive(Debug, PartialEq)] enum E { A(D), B { x: Option<D> }, C } #[derive(Debug, PartialEq, Clone, Copy)] struct P { x: i32, y: f64 }
#[derive(Debug)] struct Big([u8; 100], Cell<u32>); impl PartialEq for Big { fn eq(&self, o: &Big) -> bool { self.1.set(self.1.get() + 1); o.1.set(o.1.get() + 1); self.0 == o.0 } }
fn generic<T: PartialEq + std::fmt::Debug>(a: T, b: T) -> (T, T) { assert_eq!(a, b); debug_assert_eq!(b, a, "with {}", 1); assert_eq!(&a, &b); (a, b) }
fn never(x: Option<u8>) -> u8 { assert_ne!(x, None); assert_eq!(match x { Some(n) => n, None => return 9 }, 7); 1 }
macro_rules! both { ($a:expr, $b:expr) => { assert_eq!($a, $b); assert_eq!($b, $a,); } }
fn main() {
    let a = d(b'A'); let b = d(b'B'); assert_eq!(a, b); out(b'.'); assert_eq!(a, b, "again"); out(b'.'); assert_eq!(a, d(b'C')); out(b'.'); assert_eq!(d(b'E'), d(b'F'), "both"); out(b'.'); debug_assert_eq!(a, b); assert_eq!(a, 1u32); assert_ne!(b, 2u32); assert_eq!(a, [1, 2, 3, 4][..]);
    let l = d(b'G'); let r = D(b'H', [0; 4]); assert_ne!(l, r); debug_assert_ne!(l, r, "x {}", 2); out(b'\n'); drop(l); drop(r);
    let e = E::A(d(b'I')); let f = E::B { x: Some(d(b'J')) }; assert_ne!(e, f); assert_ne!(f, E::C); assert_eq!(e, e); assert_eq!(f, E::B { x: Some(d(b'K')) }); let E::A(i) = e else { panic!() }; assert_eq!(i, a); let v = (i, f); assert_eq!(v.0, a); assert_eq!((&v.0, 1), (&a, 1)); out(b'\n');
    let g = Big([1; 100], Cell::new(0)); let h = Big([1; 100], Cell::new(5)); assert_eq!(g, h); assert_eq!(h, g); assert_eq!(g.1.get(), 2); assert_eq!(h.1, Cell::new(7)); let m = [d(b'L'), d(b'M')]; assert_eq!(m[0], m[1]); assert_eq!(m[..1], m[1..]); let k = &m; assert_eq!(k[1], *&m[0]); assert_eq!(*k, m); out(b'\n');
    let (a, _b) = generic(a, b); let (s, _) = generic("abc", "abc"); assert_eq!(*s, *"abc"); assert_eq!(never(Some(7)) + never(Some(7)), 2); let mut n = 0; assert_eq!({ n += 1; n }, 1); assert_eq!(n, 1); both!({ n += 1; 5 }, 2 + 3); assert_eq!(n, 3); assert_eq!(P { x: 1, y: 0.5 }, P { x: n - 2, y: 0.5 }); assert_eq!(None, None::<P>); assert_eq!(1 + 2 == 3, true || false); assert_eq!(if n == 3 { 1u64 } else { 2 }, 1);
    match n { 3 => assert_eq!(n, 3), _ => assert_ne!(n, 3) } let u = assert_eq!(n, 3); assert_eq!(u, ()); let c = || assert_eq!(a, D(b'N', [1, 2, 3, 4])); c(); c(); const { assert!(1 + 1 == 2) } out(b'\n');
}
