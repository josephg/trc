// Raw pointers of any width compared, also where the width depends on the instance.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn num__(n: i128) { if n < 0 { unsafe { putchar(45); } return num__(-n); } if n >= 10 { num__(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
macro_rules! println { ($s:literal) => { unsafe { putchar(46); } }; ($s:literal, $($e:expr),+) => {{ $( { let v__ = $e; num__(v__ as i128); unsafe { putchar(32); } } )+ unsafe { putchar(10); } }}; }
fn c<T: ?Sized>(a: *const T, b: *const T) -> i32 { (a == b) as i32 + 2 * (a < b) as i32 + 4 * (a <= b) as i32 + 8 * (a > b) as i32 + 16 * (a >= b) as i32 + 32 * (a != b) as i32 }
fn main() { let a = [1, 2, 3, 4]; let s: *const str = "abcd"; println!("", c(s, s)); println!("", c(&a[0], &a[1]), c(&a[1], &a[0]), c(&a[1], &a[1]), c(&a[..2] as *const [i32], &a[..3]), c(&a[1..] as *const [i32], &a[..3]), c(&a[..2] as *const [i32], &a[..2])); let p = &a[..] as *const [i32]; println!("", (p == p) as i32, (p < &a[..2]) as i32, (p > &a[..2]) as i32); }
