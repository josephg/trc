// -: `compile_error!` that is on, beside one that is off
#[cfg(off)] compile_error!("no");
#[cfg(not(off))] compile_error!("yes"); //~
fn main() {}
