use lab::*; fn f(s: &str) -> u8 { match s { "a" => 1, "bc" | "de" => 2, x if x.len() > 3 => 3, _ => 4 } }
fn main() { show!(f("a"), f("de"), f("long one"), f("z")); let t = String::from("bc"); show!(f(&t)); }
