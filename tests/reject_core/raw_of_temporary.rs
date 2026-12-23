const fn f() -> i32 { 3 } const C: *const i32 = std::ptr::addr_of!(f()); fn main() { let _ = C; }
