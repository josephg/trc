#![allow(unstable_imports)]
use std::intrinsics::copy_nonoverlapping;
fn main() {
    let mut x = 0;
    unsafe { copy_nonoverlapping(&1, &mut x, 1) }
    println!("{x} {}", unsafe { std::intrinsics::transmute::<u32, i32>(7) });
}
