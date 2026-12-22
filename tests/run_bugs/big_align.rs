// Alignment above that of the stack: locals, arguments, results, statics, fns with many parameters.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn num__(n: i128) { if n < 0 { unsafe { putchar(45); } return num__(-n); } if n >= 10 { num__(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
macro_rules! println { ($s:literal) => { unsafe { putchar(46); } }; ($s:literal, $($e:expr),+) => {{ $( { let v__ = $e; num__(v__ as i128); unsafe { putchar(32); } } )+ unsafe { putchar(10); } }}; }
mod t0 { use super::*;
#[repr(align(64))] #[derive(Clone, Copy, PartialEq)] struct A(u8); #[repr(align(128))] #[derive(Clone)] struct Big([u16; 5], i32); #[repr(C, align(32))] struct Cc { a: u8, b: A } #[repr(align(32))] enum E { X(u8), Y(u64, u8) }
struct D(i32, A); impl Drop for D { fn drop(&mut self) { println!("", 1000 + self.0, at(self, 64)); } }
#[inline(never)] fn at<T>(x: &T, n: usize) -> i32 { (x as *const T as usize % n) as i32 }
#[inline(never)] fn many(a: i64, b: i64, c: i64, d: i64, e: i64, f: i64, g: i64, h: i64, i: i64, x: A, j: i64, k: u8, y: Big) -> i64 { let l = A(k); let m = y.clone(); println!("", at(&l, 64), at(&m, 128), at(&x, 64), at(&y, 128)); a + b * 2 + c * 3 + d * 4 + e * 5 + f * 6 + g * 7 + h * 8 + i * 9 + j * 10 + l.0 as i64 + x.0 as i64 + m.1 as i64 }
extern "C" fn cm(a: i64, b: i64, c: i64, d: i64, e: i64, f: i64, g: i64, h: i64, i: i64, j: i32, k: u8) -> i64 { let l = A(k); println!("", at(&l, 64)); a + b * 2 + c * 3 + d * 4 + e * 5 + f * 6 + g * 7 + h * 8 + i * 9 + j as i64 * 10 + l.0 as i64 }
#[inline(never)] fn rec(n: i32, p: usize) -> i32 { let a = A(n as u8); let s = [A(1), a]; if &a as *const A as usize == p || at(&s, 64) != 0 { return -1; } if n == 0 { 0 } else { a.0 as i32 + rec(n - 1, &a as *const A as usize) + s[1].0 as i32 } }
#[inline(never)] fn mk(n: i32) -> Big { Big([n as u16; 5], n) } #[inline(never)] fn leaf(n: u8) -> usize { let a = A(n); let p = &a as *const A as usize; p % 64 + a.0 as usize }
#[inline(never)] fn gen<T: Clone>(t: &T) -> (u8, T) { (1, t.clone()) } #[inline(never)] fn small(a: u8) -> u8 { let x = [A(a), A(a + 1), A(a + 2)]; x[(a & 1) as usize].0 }
static S: A = A(9); static T: [Big; 2] = [Big([1; 5], 2), Big([3; 5], 4)]; const K: Cc = Cc { a: 1, b: A(2) }; static mut Z: Big = Big([0; 5], 0);
pub fn main() { println!("", std::mem::size_of::<A>(), std::mem::size_of::<Big>(), std::mem::size_of::<Cc>(), std::mem::size_of::<E>(), std::mem::size_of::<Option<A>>(), std::mem::align_of::<Cc>());
    println!("", many(1, 2, 3, 4, 5, 6, 7, 8, 9, A(3), 10, 200, mk(5)), cm(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 77)); println!("", rec(20, 0), leaf(4), small(3), small(4));
    println!("", at(&S, 64), at(&T, 128), at(&K, 64), at(unsafe { &*(&raw const Z) }, 128)); let g = gen(&A(5)); println!("", at(&g.1, 64), g.1 .0); let g = gen(&mk(6)); println!("", at(&g.1, 128), g.1 .1);
    let f = |x: i32| { let a = A(x as u8); at(&a, 64) + a.0 as i32 }; println!("", f(3)); for i in 0..3 { let d = D(i, A(1)); if i == 1 { continue; } let e = Some(D(i + 10, A(2))); }
    match E::Y(3, 4) { E::X(a) => println!("", a), E::Y(a, b) => println!("", a, b) } let e = E::X(1); println!("", at(&e, 32)); }
}
fn main() { t0::main(); }
