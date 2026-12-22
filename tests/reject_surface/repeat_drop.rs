struct D(u8); impl Drop for D { fn drop(&mut self) {} } fn main() { let _a = [D(1); 3]; }
