// flags: -g
// The names of fns in a backtrace, which std reads in the symbol table of the program's file.
use std::{backtrace::Backtrace, hint::black_box};
struct Tree<T>(T);
trait Walk { fn walk(&self) -> String; }
impl<T: Copy> Walk for Tree<T> { #[inline(never)] fn walk(&self) -> String { black_box(inner(1)) } }
#[inline(never)] fn inner(n: u32) -> String { if n == 0 { black_box(Backtrace::force_capture().to_string()) } else { black_box(inner(n - 1)) } }
mod deep { #[inline(never)] pub fn call<T, R>(f: impl Fn(T) -> R, x: T) -> R { std::hint::black_box(f(x)) } }
fn main() {
    let text = deep::call(|x: u8| black_box(Tree(x).walk()), 7);
    // There is no way to walk the stack in wasm.
    let has = |name: &str| cfg!(target_family = "wasm") || text.contains(name);
    println!("{} {} {} {}", has("::inner"), has("Walk>::walk"), has("::deep::call"), has("::main"));
    println!("{}", has("__rust_begin_short_backtrace"));
    let lines: Vec<&str> = text.lines().filter(|l| l.contains("::inner")).collect();
    println!("{}", cfg!(target_family = "wasm") || lines.len() == 2);
    #[cfg(target_family = "wasm")]
    let other = String::new();
    #[cfg(not(target_family = "wasm"))]
    let other = std::thread::spawn(|| inner(0)).join().unwrap();
    println!("{} {}", cfg!(target_family = "wasm") || other.contains("::inner"), other.contains("deep"));
}
