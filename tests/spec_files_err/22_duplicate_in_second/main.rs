// E0428: two fns of one name in the second file; the same name in the root is no trouble
mod a;
fn f() {}
fn main() { f(); }
