const M: () = { let x = 15; let p = &x as *const i32; assert!(!p.wrapping_sub(512).is_null()); }; //~ ERROR
fn main() {}
