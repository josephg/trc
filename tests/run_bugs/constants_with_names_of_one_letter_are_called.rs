struct S; impl S { const D: fn(u32) -> u32 = |x| x; } trait T { const E: fn(u32) -> u32; const F: u8; } impl T for S { const E: fn(u32) -> u32 = |x| x; const F: u8 = 3; }
fn main() { println!("{}", S::F); let r = S::D(1); println!("{}", r); let r = <S as T>::E(1); println!("{}", r); let r = S::E; println!("{}", r(1)); let r = S::E(1); println!("{}", r); }
