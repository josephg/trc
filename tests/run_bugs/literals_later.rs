#![allow(overflowing_literals)]
fn f(x: isize) -> isize { x }
fn main() {
    let y = 3397320717; let z = y; let w: i64 = z; assert!(w > 0 && w / 2 == 1698660358);
    let a = 200; let b: i8 = a; assert!(b == -56);
    let c = 200; assert!(f(c) == 200);
    let mut d = 0; d += 4294967297; let e: u64 = d; assert!(e >> 32 == 1);
}
