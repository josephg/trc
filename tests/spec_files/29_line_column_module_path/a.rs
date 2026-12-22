use crate::p;

pub mod b;
pub fn f() {
    p(line!() as i64); p(column!() as i64);
    here!();
    there!();
    wrap!(line!());
    crate::say(module_path!()); crate::tail(file!(), 4);
}
