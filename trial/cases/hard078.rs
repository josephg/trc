use lab::*; fn main() { let mut o = Some(3); let mut f = || match o { Some(ref mut n) => { *n += 1; *n } None => 0 }; show!(f(), f()); show!(o); }
