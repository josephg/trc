const A: &'static mut [usize] = &mut []; //~ ERROR E0764
static B: &'static mut [isize] = &mut []; //~ ERROR E0764
static mut C: &'static mut [u8] = &mut [];
fn main() { let _x: &'static mut [u8] = &mut []; }
