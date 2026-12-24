// What the borrow checker has to accept.
struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
struct W<'a>(&'a mut u8); impl<'a> W<'a> { fn g(&self) -> &u8 { self.0 } fn h<'b>(&'b self) -> [&'b u8; 2] { let x: &'b u8 = self.0; [self.0, x] } fn i(&self) -> *const u8 { self.0 } } let mut n = 1; let w = W(&mut n); w.g(); w.h(); w.i();
println!("done");
}
