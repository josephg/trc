// Whoever has a `!` gets no further, also where the value is only named.
#![feature(never_type)]
#![allow(unused, path_statements)]
trait Old {
    fn f(&self, _: u8) -> u8 {
        5
    }
}
impl Old for u8 {}
fn behind(x: &!) {
    *x;
}
fn in_slice(x: &[!]) {
    x[0];
}
fn made(x: u8) -> ! {
    let x: ! = unsafe { std::mem::transmute::<(), !>(()) };
    x
}
trait Zero {
    const ZERO: Self;
}
impl Zero for i32 {
    const ZERO: Self = 0;
}
fn main() {
    let r = match 1 {
        Zero::ZERO..=1 => "small",
        _ => "other",
    };
    println!("{} {r}", 1u8.f(2));
}
