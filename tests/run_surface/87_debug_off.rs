// flags: -C debug-assertions=off
// Without debug assertions: `cfg`, the macros, whose operands are checked but not run, and the checks for overflow, which follow.
use std::cell::Cell;
#[cfg(debug_assertions)] fn which() -> &'static str { "on" }
#[cfg(not(debug_assertions))] fn which() -> &'static str { "off" }
fn main() {
    let n = Cell::new(0);
    let tick = |r: bool| { n.set(n.get() + 1); r };
    debug_assert!(tick(false));
    debug_assert!(tick(false), "with {}", n.get());
    debug_assert_eq!(tick(true), tick(false));
    debug_assert_ne!(1, 1, "never {}", tick(true));
    assert!(tick(true));
    println!("{} {} {}", which(), cfg!(debug_assertions), n.get());
    let (a, s) = (std::hint::black_box(250u8), std::hint::black_box(9u32));
    println!("{} {}", a + 10, a << s);
}
