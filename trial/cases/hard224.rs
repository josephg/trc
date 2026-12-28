use lab::*; fn main() { let s = String::from("xy"); let n = 1; let r: &str = match n { 0 => "zero", 1 => &s, _ => "many" }; show!(r.len()); let k = if n == 1 { &s[..1] } else { "" }; show!(k); }
