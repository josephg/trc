use lab::*; fn bump(n: &mut i32) -> i32 { *n += 1; *n }
fn main() { let mut x = 1; let y = x + bump(&mut x) + x; show!(y); }
