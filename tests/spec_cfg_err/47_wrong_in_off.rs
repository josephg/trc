// E0539: a wrong predicate behind one that decides already
#[cfg(all(any(), xor(a)))] fn f() {} //~
fn main() {}
