// What the text of the library was changed for once: an extern type in core, documentation modules, the memory of wasm, arguments before `main`.
use std::fmt::Debug;

struct Loud(&'static str);
impl Drop for Loud {
    fn drop(&mut self) { println!("drop {}", self.0); }
}

fn sizes(x: &dyn Debug) -> (usize, usize) { (size_of_val(x), align_of_val(x)) }

#[cfg(target_arch = "wasm32")]
fn grows() -> bool {
    use std::arch::wasm32::{memory_grow, memory_size};
    let old = memory_size::<0>();
    let was = memory_grow::<0>(2);
    memory_grow::<0>(1);
    was == old && memory_size::<0>() == old + 3
}
#[cfg(not(target_arch = "wasm32"))]
fn grows() -> bool { true }

fn main() {
    println!("{:?} {:?}", sizes(&1u16), sizes(&[1u64; 3]));
    let b: Box<dyn Fn() -> usize> = { let l = Loud("in a box"); Box::new(move || l.0.len()) };
    println!("{}", b());
    drop(b);
    println!("{} {}", grows(), std::env::args().count() < 2);
}
