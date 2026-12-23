trait A { fn mk() -> Self; } trait B { fn mk() -> Self; } impl A for u8 { fn mk() -> u8 { 1 } } impl B for u8 { fn mk() -> u8 { 1 } } fn main() { let x: u8 = <_>::mk(); }
