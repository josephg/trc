#[no_mangle] static X: i32 = 1; mod m { extern "C" { static X: i32; } const C: i32 = unsafe { X }; } fn main() {}
