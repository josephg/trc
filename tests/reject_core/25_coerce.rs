fn main() { let a = 1u8; let b = if a == 1 { &a } else { &"x" }; }
