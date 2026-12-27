#![allow(unused_imports)]
mod server {
    pub fn main() {}
    pub const START: u8 = 1;
}
fn helper() {
    fn main() {}
}
use server::START as main;
// Nothing of this belongs to the crate.
