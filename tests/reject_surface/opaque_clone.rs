trait Tr { fn a(&self) -> i32; } struct S(i32); impl S { fn own(&self) -> i32 { 1 } } impl Tr for S { fn a(&self) -> i32 { self.0 } } fn f() -> impl Tr { S(1) } fn main() { let x = f(); x.clone(); }
