extern "system" fn f() {} fn main() { let g: extern "C" fn() = f; g(); }
