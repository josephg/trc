use lab::*; fn main() { let mut t = (Vec::new(), None); t.0.push(1u8); t.1 = Some("a"); let (v, o) = t; show!(v, o); }
