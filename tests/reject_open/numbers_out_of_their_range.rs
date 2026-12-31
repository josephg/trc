use std::num::{NonZeroU8, NonZeroI64};
use std::ptr::NonNull;
const A: NonZeroU8 = unsafe { NonZeroU8::new_unchecked(0) }; //~ ERROR
const B: Option<NonZeroI64> = NonZeroI64::new(0);
const C: NonZeroI64 = unsafe { std::mem::transmute(0i64) }; //~ ERROR encountered 0
const D: NonNull<u8> = unsafe { std::mem::transmute(0usize) }; //~ ERROR encountered 0
const E: NonZeroI64 = unsafe { std::mem::transmute(-1i64) };
const F: NonNull<u8> = NonNull::dangling();
const G: NonNull<u16> = unsafe { std::mem::transmute(&7u16) };
const H: std::time::Duration = std::time::Duration::from_millis(1500);
fn main() {}
