#![deny(unconditional_recursion, suspicious_double_ref_op, unnecessary_transmutes)]
#![allow(dead_code)]
use std::io::Write;
struct Plain(u32);

fn forever(n: u32) -> u32 { //~ ERROR
    if n > 1 { forever(n - 1) } else { forever(n) }
}
fn sometimes(n: u32) -> u32 { if n > 1 { sometimes(n - 1) } else { 0 } }
struct Dropped;
impl Drop for Dropped {
    fn drop(&mut self) { //~ ERROR
        let _again = Dropped;
    }
}

fn copied(x: &&Plain) -> u32 {
    let y: &Plain = x.clone(); //~ ERROR
    y.0
}
// The type of the file is found through the reference: only that is cloned.
fn written(file: &std::fs::File) {
    let _ = file.clone().write(&[]); //~ ERROR
}
fn cloned(x: &&String) -> String { (*x).clone() }

fn bytes(x: u32) -> [u8; 4] {
    unsafe { std::mem::transmute(x) } //~ ERROR
}
fn main() {}
