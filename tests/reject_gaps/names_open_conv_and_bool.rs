// rustc: error[E0284]: type annotations needed
trait Conv<T> { fn conv(&self) -> T; } impl Conv<bool> for i64 { fn conv(&self) -> bool { true } } impl Conv<u16> for i64 { fn conv(&self) -> u16 { 2 } } fn main() { let x = 3i64; let y = true & x.conv(); }
