// E0428: two fns of one name, both on
#[cfg(all())] fn f() {}
#[cfg(not(off))] fn f() {} //~
fn main() {}
