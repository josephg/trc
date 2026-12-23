// `global_asm!` without symbols: operands and options are read and checked, and the code is for nobody.
#[cfg(not(target_family = "wasm"))]
use std::arch::global_asm;
const N: u32 = 3;
fn f<T>() {}
static S: u8 = 1;
#[cfg(not(target_family = "wasm"))]
global_asm!("");
#[cfg(not(target_family = "wasm"))]
global_asm!("/* {} {x} {} */ nop", const N + 1, sym f::<&'static ()>, x = sym S);
#[cfg(not(target_family = "wasm"))]
global_asm!("/* {} */", options(raw));
#[cfg(not(target_family = "wasm"))]
mod m { macro_rules! two { ($($t:tt)*) => { core::arch::global_asm!($($t)*); core::arch::global_asm!($($t)*); } } two!(".byte {n}, 1, 2, 3", n = const super::N); }
fn main() {
    f::<u8>();
    println!("{} {S}", N);
}
