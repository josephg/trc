// -: what is off leaves a bracket open
fn main() {
    let _x = 1;
}
#[cfg(off)] fn f() { ( //~file
