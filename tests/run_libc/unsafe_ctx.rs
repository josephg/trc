unsafe fn u(x: i32) -> i32 { *(&x as *const i32) + v(1) } unsafe fn v(x: i32) -> i32 { x } fn s(x: i32) -> i32 { x * 2 } static mut M: i32 = 1; static mut A: [i32; 2] = [3, 4];
extern "C" { fn abs(x: i32) -> i32; } unsafe extern "C" { safe fn labs(x: i64) -> i64; unsafe fn atoi(p: *const u8) -> i32; }
unsafe extern "C" fn ce(x: i32) -> i32 { x + 7 } extern "C" fn cs(x: i32) -> i32 { x + 8 }
trait T { unsafe fn t(&self) -> i32; unsafe fn d(&self) -> i32 { self.t() + 1 } } struct S; impl T for S { unsafe fn t(&self) -> i32 { 5 } } impl S { unsafe fn m(&self) -> i32 { 6 } }
struct H { f: unsafe fn(i32) -> i32, g: fn(i32) -> i32 } fn ap(f: unsafe fn(i32) -> i32, x: i32) -> i32 { unsafe { f(x) } } fn call<F: Fn(i32) -> i32>(f: F) -> i32 { f(1) }
fn main() {
  let f: unsafe fn(i32) -> i32 = s; let g: unsafe fn(i32) -> i32 = u; let h: unsafe fn(i32) -> i32 = |x| x + 9; assert!(unsafe { f(1) + g(1) + h(1) } == 14);
  let k: fn(i32) -> i32 = s; let l: unsafe fn(i32) -> i32 = k; assert!(ap(l, 3) + ap(u, 3) + ap(s, 3) + ap(k, 3) + ap(|x| x, 3) == 25);
  let e: unsafe extern "C" fn(i32) -> i32 = abs; let e2: unsafe extern "C" fn(i32) -> i32 = ce; let e3: unsafe extern "C" fn(i32) -> i32 = cs; assert!(unsafe { e(-3) + e2(1) + e3(1) } == 20); assert!(labs(-4) == 4);
  assert!(unsafe { S.t() + S.d() + S.m() + T::t(&S) } == 22); let x = H { f: u, g: s }; assert!((x.g)(2) + unsafe { (x.f)(2) } == 7);
  let p = &raw const M; let q = &raw mut M; unsafe { *q += 1; assert!(*p == 2); M = 4; assert!(M == 4 && A[1] == 4); } let r = &raw const *p; assert!(r == p);
  let c = unsafe { |x: i32| u(x) }; assert!(c(1) == 2); assert!(call(s) == 2); let t = unsafe { let a = |p: *const i32| *p; a(p) }; assert!(t == 4); assert!(unsafe { v(1) + { v(2) } } == 3);
  let fs = [u as unsafe fn(i32) -> i32, s as unsafe fn(i32) -> i32, s]; assert!(unsafe { fs[0](1) + fs[1](1) + fs[2](2) } == 8); let w = s as unsafe fn(i32) -> i32 as usize; assert!(w == s as usize); }
