// Behind what never ends, a `const fn` may call anything.
fn plain<T>(_: u8) -> T { loop {} }
#[allow(unreachable_code)]
const fn f(x: u8) -> u16 { if false { loop {} plain(x) } else { x as u16 + 1 } }
#[allow(unreachable_code)] const fn g(x: u8) -> u16 { if x > 9 { return 3; plain(x) } else { 4 } }
const C: u16 = f(3); const D: u16 = g(10); fn main() { println!("{} {} {}", C, f(7), D); }
