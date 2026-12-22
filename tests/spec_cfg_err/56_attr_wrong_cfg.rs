// E0539: a wrong predicate that `cfg_attr` brings
#[cfg_attr(all(), cfg(xor(a)))] fn f() {} //~
fn main() {}
