trait T { fn a(&self, f: impl Copy); } impl T for i32 { fn a<X: Copy>(&self, f: X) {} } fn main() { }
