// What is wrong in an alias when its constant runs is an error only where the alias is used.
#![allow(dead_code)]
type Never = [(); panic!()];
type Within = Option<Never>;
type Object = dyn Sized;
type Fine = [u8; 1 + 2];
fn main() { let x: Fine = [1; 3]; println!("{x:?}"); }
