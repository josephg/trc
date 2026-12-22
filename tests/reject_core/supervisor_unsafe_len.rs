const unsafe fn n() -> usize { 3 } fn main() { let a = unsafe { [0u8; n()] }; }
