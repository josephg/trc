use lab::*; struct S { a: (u8, String), b: Box<(u8, u8)> }
fn main() { let mut s = S { a: (1, String::from("x")), b: Box::new((3, 4)) }; { let r = &mut s; let mut f = || { r.a.0 += 1; r.b.1 += r.a.0; r.a.1.push('y'); }; f(); f(); } show!(s.a.0, s.a.1, s.b.0, s.b.1); let g = move || s.a.1.len() + s.b.0 as usize; show!(g()); }
