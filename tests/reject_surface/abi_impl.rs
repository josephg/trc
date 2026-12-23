trait T {} impl T for extern "C" fn() {} fn n<A: T>(_: A) {} extern "system" fn f() {} fn main() { n(f as extern "system" fn()); }
