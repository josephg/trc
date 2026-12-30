#![allow(invalid_reference_casting)]
const W: () = unsafe {
    let x = 0;
    let to = &x as *const i32 as *mut i32;
    *to = 0; //~ ERROR
};
fn main() {}
