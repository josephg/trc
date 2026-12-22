// -: `#[macro_use]` that is off
#[cfg_attr(off, macro_use)] mod a { macro_rules! m { () => { 1 } } pub fn f() -> i32 { m!() } }
fn main() {
    a::f();
    let _x = m!(); //~
}
