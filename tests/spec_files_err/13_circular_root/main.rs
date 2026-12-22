// -: the root as a module of itself
fn f() {}
mod main; //~
fn main() { f(); }
