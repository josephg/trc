// The temporaries in the argument of `pin!`, which has a `super let`, live as long as if it stood there alone.
use std::pin::pin;
struct D(u32); impl Drop for D { fn drop(&mut self) { print!("d{} ", self.0); } }
fn refs<T>(_: &T, n: u32) -> u32 { print!("r{n} "); n }
fn id<T>(x: T) -> T { x }
struct R<'a>(&'a D); impl<'a> Drop for R<'a> { fn drop(&mut self) { print!("R{} ", self.0.0); } }
fn two(a: u32, b: u32) { print!("two{a}{b} "); }
fn main() {
    two(*pin!(refs(&D(1), 1)), refs(&D(2), 2)); println!("a");
    { let x = pin!(refs(&D(3), 3)); print!("body{} ", *x); } println!("b");
    { let x = pin!(refs(id(&D(4)), 4)); print!("body{} ", *x); } println!("c") ;
    refs(&*pin!(R(id(&D(5)))), 5); println!("d");
    let c = std::env::args().count() == 1;
    let y = if c { *pin!(refs(&D(6), 6)) } else { 0 }; println!("e{y}");
    match *pin!(refs(&D(7), 7)) { n => print!("arm{n} ") } println!("f");
    { let x = if c { pin!(refs(&D(8), 8)) } else { pin!(9) }; print!("body{} ", *x); } println!("g");
    let z = { *pin!(refs(&D(9), 9)) + { print!("in "); 1 } }; println!("h{z}");
    if *pin!(refs(&D(10), 10)) == 10 { print!("then "); } println!("i");
    let n = c && *pin!(refs(&D(11), 11)) == 11 && refs(&0, 12) == 12; println!("j{n}");
    { let v = [pin!(refs(&D(13), 13)), pin!(refs(&D(14), 14))]; print!("body{} ", v.len()); } println!("k");
}
