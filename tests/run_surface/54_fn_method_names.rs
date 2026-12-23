// Without `fn_traits` the names of the methods of the `Fn` traits belong to the program.
trait Call { fn call(&self, x: u8) -> u8; fn call_once(self, y: u8) -> u8; }
impl<F: Fn(u8) -> u8> Call for F { fn call(&self, x: u8) -> u8 { self(x) + 1 } fn call_once(self, y: u8) -> u8 { self(y) + 2 } }
fn main() { let f = |x| x; assert!(f.call(1) == 2 && f.call_once(1) == 3); }
