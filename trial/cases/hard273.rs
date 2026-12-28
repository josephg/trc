use lab::*; struct S { a: Option<(String, u8)>, b: u8 }
fn f(s: &mut S) -> usize { match s { S { a: Some((t, n)), b } if *n > 1 => { *b += *n; t.push('!'); t.len() } S { a, b: 0 } => { *a = None; 0 } S { b, .. } => *b as usize } }
fn main() { let mut s = S { a: Some((String::from("x"), 2)), b: 1 }; show!(f(&mut s), s.b); s.a = Some((String::new(), 0)); show!(f(&mut s)); s.b = 0; show!(f(&mut s), s.a.is_none()); }
