use lab::*; struct Up { n: u8 } impl Iterator for Up { type Item = u8; fn next(&mut self) -> Option<u8> { if self.n == 0 { None } else { self.n -= 1; Some(self.n) } } }
fn main() { for x in (Up { n: 3 }) { show!(x); } show!(Up { n: 4 }.map(|x| x + 1).fold(0, |a, b| a * 2 + b)); }
