unsafe extern "C" { safe static mut environ: *const u8; } fn main() { let x = environ; }
