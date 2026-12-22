// Generic types and fns with private parts, instantiated from outside.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a {
    pub struct Buf<T> { v: T, n: i64, pub tag: i64 }
    impl<T: Copy> Buf<T> { pub fn new(v: T) -> Self { Buf { v, n: 0, tag: Self::START } } const START: i64 = 40; fn bump(&mut self) { self.n += 1; } pub fn get(&mut self) -> T { self.bump(); self.v } pub fn count(&self) -> i64 { self.n } }
    impl Buf<bool> { fn only(&self) -> i64 { if self.v { 1 } else { 0 } } pub fn only2(&self) -> i64 { self.only() + 5 } }
    struct Helper<T>(T);
    trait Priv { fn q(&self) -> i64; }
    impl Priv for i64 { fn q(&self) -> i64 { *self + 1 } }
    fn help<T: Priv>(h: &Helper<T>) -> i64 { h.0.q() }
    pub fn go(n: i64) -> i64 { help(&Helper(n)) }
}
fn main() { let mut b = a::Buf::new(7u8); p(b.get() as i64 + b.get() as i64); p(b.count()); p(b.tag); p(a::Buf::new(true).only2()); p(a::go(8)); }
