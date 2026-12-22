// E0539: a wrong predicate in `cfg_attr`
#[cfg_attr(xor(a), inline)] fn f() {} //~
fn main() {}
