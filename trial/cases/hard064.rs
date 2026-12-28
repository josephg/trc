use lab::*; fn main() { let mut t = (String::new(), String::from("b")); let r = &t.1; let mut f = || { t.0.push('a'); }; f(); show!(r, t.0); }
