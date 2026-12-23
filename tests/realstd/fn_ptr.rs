#![feature(fn_static)]
use std::ops::FnPtr;
fn f1(x: u8) -> u8 { x + 1 } 
#[inline(never)] fn ad<F: FnPtr>(f: F) -> usize { let a = f.addr(); a as usize }
fn main() { let f = f1 as fn(u8) -> u8; assert!(ad(f) == f as usize); }
