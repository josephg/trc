extern "C" { static C: i32; } mod m { #[no_mangle] static C: i32 = 6; } fn main() { let x = C; }
