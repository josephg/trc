macro_rules! st { ($v:vis $n:ident $w:vis) => { $v struct $n { $w a: u32, $v b: u32 } } }
mod m { st!(pub S pub(crate)); st!(pub(super) T pub); }
fn main() { let s = m::S { a: 1, b: 2 }; let t = m::T { a: s.a, b: s.b }; let _x = t.a; }
