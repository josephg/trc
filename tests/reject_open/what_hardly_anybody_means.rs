#![deny(warnings)]
#![allow(dead_code)]
fn limits(x: u8, y: i8, c: char) -> [bool; 4] {
    [
        x >= 0, //~ ERROR comparison is useless due to type limits
        255 < x, //~ ERROR comparison is useless due to type limits
        y > 127, //~ ERROR comparison is useless due to type limits
        c as u32 >= 0, //~ ERROR comparison is useless due to type limits
    ]
}
fn nan(x: f32) -> [bool; 2] {
    [
        x == f32::NAN, //~ ERROR incorrect NaN comparison
        f32::NAN < x, //~ ERROR incorrect NaN comparison
    ]
}
fn null() -> u8 {
    let _x = unsafe { &*(0 as *const u8) }; //~ ERROR dereferencing a null pointer
    unsafe { *std::ptr::null() } //~ ERROR dereferencing a null pointer
}
fn again(x: u8) -> u8 { //~ ERROR function cannot return without recursing
    if x == 0 { again(1) } else { again(2) }
}
struct S;
impl Default for S {
    fn default() -> S { //~ ERROR function cannot return without recursing
        Default::default()
    }
}
fn always(x: u8) {
    if let y = x { let _ = y; } //~ ERROR irrefutable `if let` pattern
    let _z = 1 else { return }; //~ ERROR unreachable `else` clause
    match x {
        1 | 1 => {} //~ ERROR unreachable pattern
        0..=5 | 3 => {} //~ ERROR unreachable pattern
        _ => {}
    }
}
fn pointers() {
    let p = String::from("a").as_ptr(); //~ ERROR this creates a dangling pointer
    let q = vec![1u8].as_mut_ptr(); //~ ERROR this creates a dangling pointer
    println!("{p:?}{q:?}");
}
fn cast(x: [u8; 4]) -> u32 {
    unsafe { std::mem::transmute(x) } //~ ERROR unnecessary transmute
}
fn main() {}
