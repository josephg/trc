// -: an unknown attribute that `cfg_attr` brings
#[cfg_attr(all(), nope)] fn f() {} //~
fn main() {}
