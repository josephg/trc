// An inherent method that takes `Pin<&mut Self>` comes before a trait's that takes the pin itself.
use std::pin::Pin;
struct T(u32);
impl T { fn take(self: Pin<&mut Self>) -> u32 { self.0 } fn by(self: &Box<Self>) -> u32 { 5 } }
trait Ext { fn take(self) -> u32 where Self: Sized { 2 } fn other(self) -> u32 where Self: Sized { 3 } fn by(self) -> u32 where Self: Sized { 4 } }
impl<X> Ext for X {}
trait Odd { fn other(self: Pin<&mut Self>) -> u32 { 6 } fn odd(self: Pin<&mut Self>) -> u32 { 7 } }
impl Odd for T {}
struct Two(i8);
impl Two { fn take(self) -> u32 { 8 } }
fn main() {
    let mut t = T(1);
    println!("{} {}", Pin::new(&mut t).take(), Pin::new(&mut t).odd());
    println!("{} {}", 1u8.take(), 1u8.other());
    println!("{} {}", Box::new(T(1)).by(), (&Box::new(T(1))).by());
    println!("{} {}", Two(1).take(), (&Two(1)).take());
}
