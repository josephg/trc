fn main() { match (1u8, 2u16) { (x, _) | (_, x) if let 1 = 1 => {} _ => {} } }
