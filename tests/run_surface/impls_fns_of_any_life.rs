#![allow(dead_code)]
#![deny(coherence_leak_check)]
// Pointers to fns that bind other lifetimes, for types with nothing in common.
trait T {}
impl T for fn(&u8) {}
impl T for fn(&u16) {}
impl<'a> T for fn(&'a u8, &'a u16) {}
fn main() {}
