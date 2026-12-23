extern "C" { fn putchar(c: i32) -> i32; } static mut COUNT: u32 = 0; fn bump() -> u32 { unsafe { COUNT += 1; COUNT } }
fn main() { unsafe { let a = COUNT == bump(); putchar(48 + a as i32); assert_eq!(COUNT, bump()); putchar(65); let mut x = 1; let p = &raw mut x; assert_eq!(x, { *p = 5; 5 }); putchar(66); let c = std::cell::Cell::new(4); assert_eq!(c.get(), { c.set(5); 4 }); putchar(67); } }
