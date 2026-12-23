// E0574: in edition 2015 `try` is a name
//@ main.rs:; --edition 2015
#![feature(try_blocks)]
fn main() { let _x: Option<u8> = try { 1 }; } //~
