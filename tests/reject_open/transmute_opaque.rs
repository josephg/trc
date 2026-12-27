// The type behind `impl Sized` is an `f64`, which is no `u8`.
use std::mem::transmute;
fn made() -> impl Sized {
    1.5
}

fn main() {
    unsafe {
        transmute::<_, u8>(made()); //~ ERROR cannot transmute between types of different sizes
    }
}
