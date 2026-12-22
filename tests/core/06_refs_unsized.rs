extern "C" { fn putchar(c: i32) -> i32; }
fn p(b: bool) { unsafe { putchar(b as i32 + 48); } }
fn same<T: PartialEq>(a: T, b: T) -> bool { a == b }
fn main() { let a = "abc"; let b = "abd"; p(same(a, b)); p(same(a, a)); p(Some(a) == Some(b)); p(Some(a) == Some("abc")); p(a == b); p((a, 1) == (b, 1));
 let x = [1u8, 2]; let y = [1u8, 3]; p(same(&x[..], &y[..])); p(same(&x[..1], &y[..1])); p(Some(&x[..]) == Some(&y[..1])); p(a < b); p(a.max(b) == b); let z = a.clone(); p(z == a); }
