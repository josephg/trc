use std::ptr::NonNull; const H: NonNull<u8> = unsafe { NonNull::new_unchecked(!0 as *mut u8) }; const J: *const u8 = -1isize as *const u8;
fn main() { println!("{} {} {}", H.as_ptr() as usize == usize::MAX, J as usize == usize::MAX, true); let x = 5 + 3; let p = x as *const u8; println!("{:?}", p as usize); }
