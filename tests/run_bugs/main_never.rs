fn main() -> ! { loop { extern "C" { fn exit(n: i32) -> !; } unsafe { exit(0) } } }
