struct P { a: [u32; 5] }
impl P { const fn first(&mut self) -> *mut u32 { &raw mut self.a[0] } }
const A: *mut u32 = P { a: [1; 5] }.first(); //~ ERROR
fn main() {}
