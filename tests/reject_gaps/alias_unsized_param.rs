type Any = dyn std::any::Any;
fn f(_: Any) {} //~ ERROR
fn main() {}
