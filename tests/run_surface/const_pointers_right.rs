// What constants may do with pointers.
use std::cell::{Cell, UnsafeCell};
const WRITTEN: i32 = unsafe {
    let x = UnsafeCell::new(1);
    *(&x as *const _ as *mut i32) = 5;
    let mut y = 2;
    *(&raw const y as *mut i32) = 6;
    let shared = &y;
    let _ = *shared;
    y += 1;
    x.into_inner() + y
};
const INNER: &[u8] = {
    let all: &'static [u8] = &[1, 2, 3, 4];
    let (_, end) = all.split_at(1);
    unsafe { std::slice::from_raw_parts(end.as_ptr().add(1), 2) }
};
const END: usize = unsafe {
    let all = [0u16; 4];
    let from = all.as_ptr();
    let to = from.offset(4);
    to.offset_from(from) as usize
};
static KEPT: &&str = &{ let word = "kept"; word };
const EMPTY: &() = &();
const NAMED_EMPTY: () = { let unit = (); let by = &unit; *by };
const fn swapped<T: Copy>(a: &mut [T; 2]) { let first = a[0]; a[0] = a[1]; a[1] = first; }
const SWAPPED: [Cell<u8>; 0] = [];
fn main() {
    const S: [u8; 2] = { let mut a = [1, 2]; swapped(&mut a); a };
    println!("{WRITTEN} {INNER:?} {END} {KEPT} {EMPTY:?} {NAMED_EMPTY:?} {S:?} {}", SWAPPED.len());
}
