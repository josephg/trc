// -: a macro whose definition is off
#[cfg(off)] macro_rules! m { () => { 1 } }
fn main() {
    let _x = m!(); //~
}
