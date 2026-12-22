// -: macros of a file end with it, without `#[macro_use]`
mod a;
fn main() {
    let _x = m!(); //~
}
