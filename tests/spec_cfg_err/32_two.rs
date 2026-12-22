// E0805: two predicates
#[cfg(all(), any())] fn f() {} //~
fn main() {}
