#[rustc_allow_const_fn_unstable()] //~ ERROR
const fn f() {}
fn main() { f(); }
