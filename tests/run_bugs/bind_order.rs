// What an associated type is, said after the bound whose own associated type depends on it.
trait P { type O; fn g(self) -> Self::O; } trait Q: P<O: Iterator<Item = <Self as Q>::T>> { type T; }
struct S; impl P for S { type O = std::ops::Range<u8>; fn g(self) -> Self::O { 7..9 } } impl Q for S { type T = u8; }
fn h<F: Q<T = u8>>(f: F) -> u8 { f.g().next().unwrap() }
fn w<F>(f: F) -> u8 where F: Q, F: Q<T = u8> { f.g().map(|x| x + 1).sum() }
fn main() { println!("{} {}", h(S), w(S)); }
