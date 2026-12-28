use lab::*; fn main() { let o = Some(4u8); show!(matches!(o, Some(1..=5)), matches!(o, Some(x) if x > 4)); }
