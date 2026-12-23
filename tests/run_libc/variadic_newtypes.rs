// Newtypes of numbers as arguments behind `...`.
use std::num::NonZero;
#[repr(transparent)] #[derive(Clone, Copy)] struct Fl(In);
#[repr(transparent)] #[derive(Clone, Copy)] struct In(i32);
unsafe extern "C" { fn snprintf(b: *mut u8, n: usize, f: *const i8, ...) -> i32; }
fn main() {
    let mut b = [0u8; 40];
    let n = unsafe { snprintf(b.as_mut_ptr(), 40, c"%d %zu %d".as_ptr() as _, Fl(In(-5)), NonZero::<usize>::new(77).unwrap(), 3) };
    println!("{}", std::str::from_utf8(&b[..n as usize]).unwrap());
}
