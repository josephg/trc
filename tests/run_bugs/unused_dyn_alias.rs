// An alias may name a `dyn` type that is not one, as long as nothing uses it.
#![allow(dead_code)]
trait Base { type A; fn f() -> u8; }
type Not = dyn Base<A = u8>;
type More = Box<Not>;
trait Good { fn g(&self) -> u8; }
type Is = dyn Good;
impl Good for u8 { fn g(&self) -> u8 { *self } }
fn main() { let x: Box<Is> = Box::new(4u8); println!("{}", x.g()); }
