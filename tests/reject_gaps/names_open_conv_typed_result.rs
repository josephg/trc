// rustc: error[E0284]: type annotations needed
trait Conv<T> { fn conv(&self) -> T; } impl Conv<u8> for i64 { fn conv(&self) -> u8 { 1 } } impl Conv<u16> for i64 { fn conv(&self) -> u16 { 2 } } fn main() { let x = 3i64; let y: u8 = 1u8 + x.conv(); }
