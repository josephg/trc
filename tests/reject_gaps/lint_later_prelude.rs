//! What the prelude and the unsafe fns of 2024 change.
#![deny(rust_2024_prelude_collisions)]
#![deny(deprecated_safe_2024)]
trait Meow {
    fn poll(&self) {}
    fn into_future(&self) {}
}
impl<T> Meow for T {}
fn main() {
    let mut x = 1;
    std::pin::Pin::new(&mut x).poll(); //~ ERROR trait method `poll` will become ambiguous in Rust 2024
    5u8.poll();
    5u8.into_future(); //~ ERROR trait method `into_future` will become ambiguous in Rust 2024
    Meow::into_future(&5u8);
    std::env::set_var("A", "B"); //~ ERROR call to deprecated safe function
    unsafe { std::env::set_var("A", "B"); }
}
