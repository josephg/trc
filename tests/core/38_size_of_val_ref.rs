// size_of_val of what is a reference itself: it looked in the table of types for it, outside of the table.
extern "C" { fn putchar(c: i32) -> i32; }
fn w<T>(t: &T) -> usize { (std::mem::size_of_val(t) + std::mem::align_of_val(t)) / std::mem::size_of::<usize>() }
fn f<T>(t: &T) -> usize { (std::mem::size_of_val(&t) + std::mem::align_of_val(&&t)) / std::mem::size_of::<usize>() }
fn main() { let x = 5u8; let y = &x; let z = "abc"; for n in [std::mem::size_of_val(&y) / std::mem::size_of::<usize>(), std::mem::size_of_val(&z) / std::mem::size_of::<usize>(), std::mem::size_of_val(z), w(&y), w(&z), f(&y), f(&z)] { unsafe { putchar(48 + n as i32); } } }
