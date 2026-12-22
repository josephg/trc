// -: `#[macro_use]` on the inner module only: the macro ends with a.rs
mod a;
fn main() {
    let _x = m!(); //~
}
