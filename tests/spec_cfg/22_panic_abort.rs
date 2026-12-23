// flags: -C panic=abort
// Asked for, it is so on every target; what it is by itself: 03_target.rs, and tests/unwind.sh for the other targets.
fn main() { println!("{} {}", cfg!(panic = "abort"), cfg!(panic = "unwind")); }
