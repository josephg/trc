// Without a prelude: what is used is imported.
#![feature(no_core)]
#![no_core]
extern crate core;
extern crate std;
use core::prelude::v1::*;
use std::println;

struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }

fn first(l: &[u8]) -> Option<u8> { let x = l.first()?; Some(*x + 1) }

fn main() {
    let _d = D(1);
    for i in 0..3u8 { println!("{} {:?}", i, first(&[i])); }
    println!("{:?}", first(&[]));
}
