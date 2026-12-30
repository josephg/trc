const A: [i32; 2] = [1, 2];
const B: i32 = A[2];
const fn h(n: u32) -> u32 { if n == 0 { panic!("zero") } else { 1 } }
static C: u32 = h(0);
fn main() {}
