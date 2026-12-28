use lab::*; fn f(s: &str) -> u8 { match s { "a" => 1, "bc" => 2, _ => 0 } }
fn main() { show!(f("a"), f("bc"), f("d")); }
