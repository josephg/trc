trait T { fn a(&self, f: impl Copy); } impl T for i32 { fn a(&self, f: impl PartialEq) {} } fn main() { }
