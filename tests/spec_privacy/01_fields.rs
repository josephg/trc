// Private fields in their own module and everything below it; public ones everywhere.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a {
    pub struct S { x: i64, pub y: i64, pub(crate) z: i64 }
    impl S { pub fn new() -> S { S { x: 1, y: 2, z: 3 } } pub fn x(&self) -> i64 { self.x } pub fn set(&mut self, x: i64) { self.x = x; } }
    pub mod b {
        use super::S;
        pub fn sum(s: &S) -> i64 { s.x + s.y + s.z }
        pub mod c { pub fn change(s: &mut crate::a::S) { s.x += 10; let super::S { x, .. } = s; *x *= 2; } pub fn make() -> super::S { super::S { x: 5, y: 6, z: 7 } } }
    }
}
fn main() {
    let mut s = a::S::new();
    s.y = 20; s.z += 1;
    p(s.x()); p(s.y); p(s.z); p(a::b::sum(&s));
    s.set(3); a::b::c::change(&mut s); p(s.x());
    p(a::b::sum(&a::b::c::make()));
}
