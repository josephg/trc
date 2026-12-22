// `cfg_attr`: none, one, several attributes, nested, with a trailing comma, making derives and cfgs, in front of and behind others.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[cfg_attr(all(), derive(Clone, Copy))] struct A { v: i64 }
#[cfg_attr(all(), derive(Clone),)] #[cfg_attr(all(), derive(Copy))] struct B { v: i64 }
#[cfg_attr(all(), cfg_attr(all(), derive(Clone, Copy), allow(dead_code)), allow(unused))] struct C { v: i64 }
#[cfg_attr(any(), derive(Clone, Copy))] #[derive(Clone)] struct D { v: i64 }
#[cfg_attr(any(), no::such(attribute, = 1), other)] #[cfg_attr(all(),)] #[allow(dead_code)] struct E { v: i64 }
impl Drop for D { fn drop(&mut self) { p(self.v); } }
#[cfg_attr(all(), cfg(any()))] fn f() -> i64 { 0 }
#[cfg_attr(any(), cfg(any()))] fn f() -> i64 { 5 }
#[cfg_attr(all(), cfg(all()), cfg(any()))] fn f() -> i64 { 1 }
#[cfg_attr(all(), macro_use)] mod m { #[cfg_attr(all(), allow(unused_macros))] macro_rules! mm { () => { 6 } } }
struct S { #[cfg_attr(all(), cfg(any()))] a: Missing, #[cfg_attr(any(), cfg(any()))] a: i64 }
fn main() {
    let a = A { v: 1 }; let b = a; p(a.v + b.v); let a = B { v: 2 }; let b = a; p(a.v + b.v); let a = C { v: 3 }; let b = a; p(a.v + b.v);
    let d = D { v: 9 }; let e = D { v: d.v + 1 }; p(e.v); p(E { v: 4 }.v); p(f()); p(mm!()); p(S { a: 7 }.a);
    #[cfg_attr(all(), cfg(any()))] p(100);
    #[cfg_attr(all(), allow(unused_variables))] let z = 8; #[cfg_attr(any(), cfg(any()))] p(z);
    p(match 1 { #[cfg_attr(all(), cfg(any()))] 1 => 100, #[cfg_attr(any(), cfg(any()))] 1 => 11, _ => 12 });
}
