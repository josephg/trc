#![feature(specialization)]
#![allow(incomplete_features)]
// `default impl`: it implements nothing itself, those that specialize it have its items.
trait Shape { const N: u32; type Out; fn name(&self) -> String; fn twice(&self) -> String; fn out(&self) -> u32; }
default impl<T: Clone> Shape for T {
    const N: u32 = 7;
    fn name(&self) -> String { "any".to_string() }
    // In it `T: Shape` holds.
    fn twice(&self) -> String { format!("{}{}{}", self.name(), T::N, self.clone().name()) }
    fn out(&self) -> u32 { 1 }
}
impl Shape for u8 { type Out = u16; }
impl Shape for i64 { const N: u32 = 9; type Out = i8; fn name(&self) -> String { "i64".to_string() } }
#[derive(Clone)]
struct P<T>(T);
impl<T: Clone> Shape for P<T> { type Out = T; fn out(&self) -> u32 { 2 } }

// One of the same types, for some of them another.
trait Lay { fn egg(&self) -> &'static str; fn bird(&self) -> u8; }
default impl<T> Lay for Vec<T> { fn bird(&self) -> u8 { self.len() as u8 } }
impl<T: Copy> Lay for Vec<T> { default fn egg(&self) -> &'static str { "white" } }
impl Lay for Vec<u8> { fn egg(&self) -> &'static str { "blue" } }

// An `unsafe` one, and one for a trait of the library.
unsafe trait Raw { fn raw(&self) -> usize { 3 } fn more(&self) -> usize; }
default unsafe impl<T> Raw for T { fn more(&self) -> usize { std::mem::size_of::<T>() + self.raw() } }
unsafe impl Raw for u32 {}
unsafe impl Raw for char { fn raw(&self) -> usize { 5 } }

fn show<T: Shape>(t: T) -> String { format!("{} {} {} {}", t.name(), t.twice(), t.out(), std::mem::size_of::<T::Out>()) }
fn main() {
    println!("{}", show(1u8));
    println!("{}", show(1i64));
    println!("{}", show(P([1u32; 3])));
    let b: Vec<Box<dyn Lay>> = vec![Box::new(vec![1u8]), Box::new(vec!['a', 'b'])];
    for b in &b { println!("{} {}", b.egg(), b.bird()); }
    println!("{} {}", 1u32.more(), 'x'.more());
}
