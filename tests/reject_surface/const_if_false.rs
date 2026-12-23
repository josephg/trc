fn plain<T>(_: u8) -> T { loop {} }
const fn f(x: u8) -> u16 { if false { plain(x) } else { x as u16 + 1 } }
fn main() { f(1); }
