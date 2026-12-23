// A block ends in a box that drops something and becomes one of an object.
use std::rc::Rc;
trait A { fn n(&self) -> i32; } impl A for i32 { fn n(&self) -> i32 { *self } }
struct D(i32); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } } impl A for D { fn n(&self) -> i32 { self.0 } }
fn boxed(t: i32) -> Box<dyn A> { let b = Box::new(t); b }
fn slice(t: D) -> Box<[D]> { let b = Box::new([t, D(9)]); b }
fn rc(t: D) -> Rc<dyn A> { let b = Rc::new(t); b }
fn some(t: D) -> Option<Box<dyn A>> { let x: Box<dyn A> = { let c = Box::new(t); c }; Some(x) }
fn pick(y: bool) -> Box<dyn A> { if y { let b = Box::new(1); b } else { let b = Box::new(D(2)); { b } } }
fn main() {
    println!("{} {} {} {}", boxed(6).n(), slice(D(1))[1].n(), rc(D(2)).n(), some(D(3)).unwrap().n());
    println!("{} {}", pick(true).n(), pick(false).n());
}
