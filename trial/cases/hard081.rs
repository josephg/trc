use lab::*; fn main() { let s = String::from("ab"); let f = move || s.len(); let g = f.clone(); drop(f); show!(g()); }
