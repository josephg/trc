#![allow(warnings)]
pub struct Q<'a> { r: &'a mut u32 } impl Drop for Q<'_> { fn drop(&mut self) {} } fn sub(v: &mut u32) -> Q<'_> { Q { r: v } } fn submit(v: &mut u32) {} fn new() -> bool { true }
pub fn around(i: &mut u32, n: bool) { let mut q = sub(i); loop { if new() { drop(q); submit(i); q = sub(i); } if new() { break } } }
pub fn twice(i: &mut u32, n: bool) { let q = sub(i); if new() { drop(q); if new() { submit(i); } else { while new() { submit(i) } } submit(i); } }
pub fn arms(i: &mut u32, n: u8) { let q = sub(i); match n { 0 => drop(q), 1 => { drop(q); submit(i) } 2 => { let p = q; drop(p); submit(i) } _ => {} } }
pub fn right(n: u8) { let mut x = 1; let q = sub(&mut x); match n { 0 => drop(q), 1 => { drop(q); x = 2 } _ => {} } }
pub fn param<'a>(q: Q<'a>, n: bool) { let mut x = 1; let q2 = sub(&mut x); if n { drop(q2); x = 2; } else if new() { drop(q2); } if new() { x = 3; } }
fn main() {}
