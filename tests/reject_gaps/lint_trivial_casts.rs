#![deny(trivial_casts, trivial_numeric_casts)]
#![allow(unused)]
trait A { fn name(&self) -> u8 { 1 } }
trait B: A {}
struct S;
impl A for S {}
impl B for S {}
enum E { One = 1 }
fn f() {}
fn generic<X>(x: X) {
    let _ = &x as *const X; //~ ERROR trivial cast
    let _ = x as X; //~ ERROR trivial cast
}
fn numbers() {
    let _ = 1 as u8; //~ ERROR trivial numeric cast
    let _ = 1.0 as f64; //~ ERROR trivial numeric cast
    let _ = 1u8 as u16;
    let _ = 1 as f64;
    let _ = 'a' as u32;
    let _ = true as u8;
    let _ = 1u8 as char;
    let _ = E::One as u8;
    let later = 5;
    let _ = later as u64; //~ ERROR trivial numeric cast
    let _: u64 = later;
}
fn pointers() {
    let mut z = 1u8;
    let p = &z as *const u8; //~ ERROR trivial cast
    let _ = p as *const u8;
    let _ = p as *mut u8;
    let _ = p as usize;
    let _ = &mut z as &u8; //~ ERROR trivial cast
    let _ = &[1u8, 2] as &[u8]; //~ ERROR trivial cast
    let _ = &[1u8, 2] as *const [u8]; //~ ERROR trivial cast
    let _ = &[1u8, 2] as *const u8;
    let _ = 0 as *const u8;
}
fn objects() {
    let b: &dyn B = &S;
    let _ = &S as &dyn A; //~ ERROR trivial cast
    let _ = b as &dyn A; //~ ERROR trivial cast
    (b as &dyn A).name();
    let _ = Box::new(S) as Box<dyn A>; //~ ERROR trivial cast
}
fn functions() {
    let _ = f as fn(); //~ ERROR trivial cast
    let _ = (|| ()) as fn(); //~ ERROR trivial cast
    let _ = f as fn() as usize; //~ ERROR trivial cast
}
fn main() {}
