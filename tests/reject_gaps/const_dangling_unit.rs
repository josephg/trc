union F<'a> { y: &'a (), z: &'static () }
const C: &() = { let y = (); unsafe { F { y: &y }.z } };
fn main() {}
