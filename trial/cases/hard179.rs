use lab::*; fn main() { let mut o = Some(3); let t = o.take(); show!(t, o); let r = o.replace(5); show!(r, o); if let Some(x) = o.as_mut() { *x += 1; } show!(o); }
