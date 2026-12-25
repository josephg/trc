//! That something needs `unsafe` is told only if all types are right.
union U { a: u8, b: u32 }
unsafe fn risky() -> u8 { 1 }
fn both(u: U) -> u8 {
    let x = u.a;
    let y: u8 = "no"; //~ ERROR mismatched types
    x + y
}
fn field(u: U) -> u32 {
    u.b //~ ERROR access to union field is unsafe
}
fn call() -> u8 {
    risky() //~ ERROR call to unsafe function
}
fn main() { both(U { a: 1 }); field(U { a: 1 }); call(); }
