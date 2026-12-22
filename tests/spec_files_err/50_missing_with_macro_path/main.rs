// E0583: `cfg_attr` with a predicate that is off gives no path
#[cfg_attr(any(), path = "there.rs")] mod a; //~
fn main() {}
