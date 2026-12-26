// What a `let` keeps, if macros of statements make it: the end of a block, also in macros in macros.
macro_rules! seven { () => { &seven() } }
macro_rules! twice { () => { seven!() } }
macro_rules! more { () => { let _z = 1; twice! {} } }
fn seven() -> u32 { 7 }
fn main() {
    let a = { seven! {} };
    let b = { let _x = { seven! {} }; twice!() };
    let c = { more! {} };
    println!("{} {} {}", a, b, c);
}
