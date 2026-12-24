// The `main` of a program is a fn of another name, in a module.
#![deny(dead_code)]
mod start {
    pub fn begin() { println!("begin {}", number()); }
    fn number() -> u8 { 3 }
}
use start::begin as main;
