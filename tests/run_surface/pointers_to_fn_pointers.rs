// What a pointer that is not null, a pointer to a fn and a box of an object are in memory, and behind each other.
#[inline(never)] fn t3(f: &fn(u8) -> u8) -> u8 { f(2) }
#[inline(never)] fn t2(f: fn(u8) -> u8) -> u8 { f(2) }
fn ib(x: u8) -> u8 { x }
fn main() { let f = ib as fn(u8) -> u8; println!("{}", t2(f)); println!("{}", unsafe { *(&f as *const _ as *const usize) } == f as usize); let g: &fn(u8) -> u8 = &(ib as fn(u8) -> u8);  println!("{}", t3(&f)); println!("{}", t3(g)); }
