#![deny(coherence_leak_check)]
trait T {}
impl<'a> T for fn(&'a u8) {}
impl T for fn(&u8) {} //~ ERROR
fn main() {}
