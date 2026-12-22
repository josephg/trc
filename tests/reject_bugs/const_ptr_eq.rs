trait T { const X: bool; } struct S; fn f() {} fn g() {} impl T for S { const X: bool = f as fn() as *const u8 == g as fn() as *const u8; } fn main() { let _ = S::X; }
