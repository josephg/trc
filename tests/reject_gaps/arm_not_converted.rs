fn p() -> (u8, &'static [u8]) { (1, &[2]) } fn main() { let _x = if true { p() } else { (1, &[]) }; }
