trait T { extern "C" fn f(); } impl T for u8 { extern "system" fn f() {} } fn main() {}
