#![allow(static_mut_refs)]
static mut CHANGES: i32 = 0;
const C: &i32 = unsafe { &CHANGES };
extern "C" {
    static OUTSIDE: i8;
}
const D: &i8 = unsafe { &OUTSIDE };
fn main() {
    match &42 {
        C => {} //~ ERROR
        _ => {}
    }
    match &0 {
        D => {} //~ ERROR
        _ => {}
    }
}
