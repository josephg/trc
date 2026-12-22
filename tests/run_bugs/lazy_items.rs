extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
mod m1 { use super::p;
enum B { X = B::Y as isize * 2, Y = 9 } pub fn main() { p(B::X as isize); p(B::Y as isize); }
}
mod m2 { use super::p;
enum B { X = C::Y as isize, Z } enum C { Y = 9 } pub fn main() { p(B::X as isize); p(B::Z as isize); p(C::Y as isize); }
}
mod m3 { use super::p;
enum B { X = 1, Z = B::X as isize + 5 } pub fn main() { p(B::Z as isize); }
}
mod m4 { use super::p;
struct S { a: [u8; N] } struct R([u8; C::Y as usize]); const N: usize = C::Z as usize; enum C { Y = 9, Z } pub fn main() { p(core::mem::size_of::<S>() as isize); p(core::mem::size_of::<R>() as isize); }
}
mod m5 { use super::p;
struct A { x: [u8; core::mem::size_of::<B>()] } struct B { a: u32, b: u32 } enum E { X = core::mem::size_of::<F>() as isize } enum F { A(u64), B } enum G { X = core::mem::size_of::<H>() as isize, Y } enum H { P = 300, Q } 
pub fn main() { p(core::mem::size_of::<A>() as isize); p(E::X as isize); p(G::Y as isize); }
}
mod m6 { use super::p;
const K: isize = B::Y as isize + 1; const J: B = B::Y; enum B { X = K, Y = 9 } enum D { V = J as isize } pub fn main() { p(B::X as isize); p(D::V as isize); }
}
mod m7 { use super::p;
type T = [u8; C::Y as usize]; fn f(a: &[u8; C::Z as usize]) -> usize { a.len() } static S: [u8; C::Y as usize + 1] = [3; C::Y as usize + 1]; enum C { Y = 9, Z } pub fn main() { p(core::mem::size_of::<T>() as isize); p(f(&S) as isize); }
}
mod m8 { use super::p;
#[derive(Clone, Copy)] struct Cfg { n: usize, k: K, t: (u8, u16) } #[derive(Clone, Copy)] struct K { a: [usize; 2] } const C: Cfg = Cfg { n: 3, k: K { a: [4, 5] }, t: (7, 8) };
struct S { a: [u8; C.n], b: [u8; C.k.a[1]], c: [u8; [1, 2, 6][2]], d: [u8; C.t.0 as usize] } enum E { A = C.t.1 as isize, B = [1, 2][1] }
fn f(x: [u8; C.n]) -> usize { let y = [0u8; C.k.a[0]]; x.len() + y.len() }
pub fn main() { p(core::mem::size_of::<S>() as isize); p(E::A as isize); p(E::B as isize); p(f([1; C.n]) as isize); }
}
mod m9 { use super::p;
fn inc(a: u8) -> u8 { a + 1 } struct Cfg { n: usize, f: fn(u8) -> u8 } const C: Cfg = Cfg { n: 3, f: inc }; struct S([u8; C.n]); pub fn main() { p(core::mem::size_of::<S>() as isize); p((C.f)(3) as isize); }
}
mod m10 { use super::p;
trait T { const N: usize; } impl T for u8 { const N: usize = E::B as usize; } struct W<X>(X); impl<X> W<X> { const M: usize = core::mem::size_of::<X>() + E::B as usize; } enum E { A = W::<u16>::M as isize + 10, B = 5 } struct S([u8; <u8 as T>::N], [u8; W::<S2>::M]); struct S2 { a: u32, b: G<u8> } enum G<T> { X(T), Y }
pub fn main() { p(core::mem::size_of::<S>() as isize - core::mem::size_of::<S2>() as isize); p(E::A as isize);  }
}
mod m11 { use super::p;
#[derive(Clone, Copy)] enum E { A(), B {}, C } const N: usize = E::C as usize; struct S([u8; N]); struct D([E; 2]); const Z: [E; 2] = [E::C, E::B {}]; const Y: (E, u8) = (E::C, 3); struct Q([u8; Y.1 as usize]);  pub fn main() { p(core::mem::size_of::<S>() as isize); p(core::mem::size_of::<Q>() as isize); p(Z[0] as isize); }
}
fn main() { m1::main(); m2::main(); m3::main(); m4::main(); m5::main(); m6::main(); m7::main(); m8::main(); m9::main(); m10::main(); m11::main(); }
