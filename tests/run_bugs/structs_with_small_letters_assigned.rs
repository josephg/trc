mod m { pub struct low<'a>(pub &'a mut i32); pub fn place<'a>(x: &'a mut (i32, i32)) -> &'a mut i32 { &mut x.0 } #[derive(Debug)] pub struct pair(pub i32, pub i32); }
struct S; impl S { fn At(x: &mut i32) -> &mut i32 { x } }
fn main() { let (a, b); m::pair(a, b) = m::pair(1, 2); println!("{a} {b}"); let mut t = (1, 2); *m::place(&mut t) = 5; let mut n = 3; *S::At(&mut n) = 9; println!("{t:?} {n}"); println!("{:?}", (m::pair)(3, 4)); let _ = m::low(&mut n); }
