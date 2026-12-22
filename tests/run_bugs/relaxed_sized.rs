trait A { fn a(&self) -> i32; } impl A for i32 { fn a(&self) -> i32 { *self } } impl A for str { fn a(&self) -> i32 { self.len() as i32 } }
struct S<T: ?Sized, U: A = i32>(*const T, U);
struct Q<T, U = S<S<T>>>(U, *const T) where T: ?Sized, U: ?Sized + Copy, i32: A;
type X = [u8]; type Y = str; type F = fn(&X, &Y) -> i32;
fn f<T: ?Sized, U: A>(_: &T, u: U) -> i32 where T: A { u.a() }
fn g(x: &X, y: &Y) -> i32 { x.len() as i32 + y.len() as i32 }
extern "C" { fn putchar(c: i32) -> i32; }
fn main() { let x: &[u8] = &[1, 2]; let s: S<str, i32> = S("abc", 65); let h: F = g; let p: *const [u8] = x; let r: S<[u8], u8x> = S(p, u8x);
  unsafe { putchar(s.1 + (&*s.0).a()); putchar(64 + h(b"ab", "c")); putchar(f(&1, 70)); putchar(65 + (&*r.0).len() as i32); putchar(65 + <str as A>::a("abcd")); } }
#[allow(non_camel_case_types)] struct u8x; impl A for u8x { fn a(&self) -> i32 { 0 } }
