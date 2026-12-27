// How long a closure is, is known when it is known what it takes along.
use std::mem::transmute;

fn moved() {
    let k = 'c';
    let f = move || k;
    let _: u8 = unsafe { transmute(f) }; //~ ERROR
}
fn main() {
    moved();
    let _: u8 = unsafe { transmute(|| 1) }; //~ ERROR
    let k = 1u8;
    let mut f = move || k;
    f = unsafe { transmute(1u32) }; //~ ERROR
    f();
}
