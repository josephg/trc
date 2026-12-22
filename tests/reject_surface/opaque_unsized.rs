trait L {} impl L for i32 {} fn f() -> impl L + ?Sized { 1 } fn main() { let _x = f(); }
