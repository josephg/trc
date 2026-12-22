const unsafe fn n() -> usize { 3 } struct W<const N: usize>; fn main() { let a = unsafe { W::<{ n() }> }; }
