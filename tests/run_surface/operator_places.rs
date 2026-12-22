// An operator on structs whose result is something else goes to a field or element: the left side must not be made there.
use std::ops::*;
#[derive(PartialEq, Clone, Copy)] struct Small(u16, u16);
impl Add for Small { type Output = u16; fn add(self, o: Small) -> u16 { self.0 * 10 + o.1 } }
#[derive(PartialEq, Clone, Copy)] struct Big(u64, u64, u64, u64);
impl Mul for Big { type Output = u16; fn mul(self, o: Big) -> u16 { (self.0 * 10 + o.3) as u16 } }
impl Sub for Big { type Output = Small; fn sub(self, o: Big) -> Small { Small(self * o, 9) } }
impl Rem for Big { type Output = i128; fn rem(self, o: Big) -> i128 { (self * o) as i128 } }
impl BitAnd for Big { type Output = &'static str; fn bitand(self, o: Big) -> &'static str { if self * o == 18 { "ab" } else { "" } } }
impl BitOr for Big { type Output = f64; fn bitor(self, o: Big) -> f64 { (self * o) as f64 } }
struct Of<T> { b: u8, a: T, c: u8 }
struct Num { b: u64, a: u16, c: u64 }
struct Wide { b: u64, a: i128, c: u64 }
struct Float { b: u64, a: f64, c: u64 }
struct Text { b: u64, a: &'static str, c: u64 }
struct Pair { b: u64, a: Small, c: u64 }
struct Bool { b: u64, a: bool, c: u64 }
fn mk(x: u64) -> Big { Big(x, x, x, x) }
macro_rules! check { ($T:ident $e:expr, $v:expr) => { let x = $T { c: 6, b: 5, a: $e }; assert!(x.a == $v && x.b == 5 && x.c == 6); } }
fn main() {
    check!(Num Big(1, 2, 3, 4) * Big(5, 6, 7, 8), 18);
    let x = Num { c: 6, b: 5, a: Big(1, 2, 3, 4) * Big(5, 6, 7, 8) }; assert!(x.a == 18 && x.b == 5 && x.c == 6);
    let x = Num { c: 6, b: 5, a: mk(1) * mk(2) }; assert!(x.a == 12 && x.b == 5 && x.c == 6);
    let x = Num { c: 6, b: 5, a: if x.a == 12 { mk(1) } else { mk(3) } * mk(2) }; assert!(x.a == 12 && x.b == 5 && x.c == 6);
    let x = Wide { c: 6, b: 5, a: Big(1, 2, 3, 4) % Big(5, 6, 7, 8) }; assert!(x.a == 18 && x.b == 5 && x.c == 6);
    let x = Float { c: 6, b: 5, a: Big(1, 2, 3, 4) | Big(5, 6, 7, 8) }; assert!(x.a == 18.0 && x.b == 5 && x.c == 6);
    let x = Text { c: 6, b: 5, a: Big(1, 2, 3, 4) & Big(5, 6, 7, 8) }; assert!(x.a.len() == 2 && x.b == 5 && x.c == 6);
    let x = Pair { c: 6, b: 5, a: Big(1, 2, 3, 4) - Big(5, 6, 7, 8) }; assert!(x.a == Small(18, 9) && x.b == 5 && x.c == 6);
    let x = Bool { c: 6, b: 5, a: Big(1, 2, 3, 4) == Big(5, 6, 7, 8) }; assert!(!x.a && x.b == 5 && x.c == 6);
    let x = Of { b: 5, c: 6, a: Big(1, 2, 3, 4) * Big(5, 6, 7, 8) }; assert!(x.a == 18 && x.b == 5 && x.c == 6);
    let x = [1, Small(1, 2) + Small(3, 4), 7]; assert!(x[0] == 1 && x[1] == 14 && x[2] == 7);
    let x = [1u16, Small(1, 2) + Small(3, 4), 7]; assert!(x[0] == 1 && x[1] == 14 && x[2] == 7);
    let x = (Small(1, 2) + Small(3, 4), 7u16); assert!(x.0 == 14 && x.1 == 7);
    let mut x = [0u16; 3]; x[1] = Big(1, 2, 3, 4) * Big(5, 6, 7, 8); assert!(x == [0, 18, 0]);
    assert!(Some(Big(1, 2, 3, 4) * Big(5, 6, 7, 8)) == Some(18) && [Small(1, 2) + Small(3, 4); 2] == [14, 14]);
}
