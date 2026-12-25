// A crate without debug assertions calls the library without the checks of `ub_checks()`, also what the program makes of generic fns, and the program itself has them.
//@ a.rs: ; -C debug-assertions=off
use std::hint::black_box;
#[derive(Clone, Copy)] pub struct Own(pub i64);
pub fn all(five: usize, two: usize) {
    unsafe {
        std::mem::forget(Vec::from_raw_parts(8 as *mut u8, five * 2, five));
        std::mem::forget(Vec::from_raw_parts(8 as *mut i64, five * 2, five));
        std::mem::forget(Vec::from_raw_parts(8 as *mut Own, five * 2, five));
        std::mem::forget(String::from_raw_parts(8 as *mut u8, five * 2, five));
        let v = [1u8, 2]; black_box(&raw const *v.get_unchecked(two));
        let v = [Own(1), Own(2)]; black_box(&raw const *v.get_unchecked(two));
        println!("{}", std::slice::from_raw_parts(1 as *const u32, two).len());
        println!("{}", String::from_utf8_unchecked(vec![b'a'; two]).get_unchecked(..two).len());
    }
}
//@ main.rs: a
fn main() {
    a::all(5, 2);
    let mut v = std::mem::ManuallyDrop::new(vec![a::Own(3), a::Own(4)]);
    let w = unsafe { Vec::from_raw_parts(v.as_mut_ptr(), v.len(), v.capacity()) };
    println!("{} {}", unsafe { w.get_unchecked(1) }.0, cfg!(debug_assertions));
}
//@ expected
2
2
4 true
