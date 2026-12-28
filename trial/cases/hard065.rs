use lab::*; fn main() { let t = (String::from("a"), String::from("b")); let g = || { let a = &t.0; show!(a); drop(t) }; g(); show!("end"); }
