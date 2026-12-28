use lab::*; fn twice(f: &mut dyn T) -> u8 { f.go() + f.go() }
trait T { fn go(&mut self) -> u8; }
impl<F: FnMut() -> u8> T for F { fn go(&mut self) -> u8 { self() } }
fn main() { let mut n = 0; let mut f = || { n += 1; n }; show!(twice(&mut f)); show!(n); }
