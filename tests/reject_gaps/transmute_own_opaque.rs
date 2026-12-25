use std::fmt::Debug;
fn f(b: bool) -> impl Debug {
    if b { return 1u8; }
    let x = f(true);
    let _: u16 = unsafe { std::mem::transmute(x) }; //~ ERROR
    2u8
}
fn main() { f(true); }
