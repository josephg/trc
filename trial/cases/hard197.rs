use lab::*; macro_rules! it { () => { fn inner() -> u8 { 7 } } }
fn f() -> u8 { let r = inner(); it!(); r }
fn main() { show!(f()); }
