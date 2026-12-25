#![deny(let_underscore_drop)]
struct Guard;
impl Drop for Guard { fn drop(&mut self) {} }
fn main() {
    let _ = Guard; //~ ERROR non-binding let on a type that has a destructor
    let _ = String::new(); //~ ERROR non-binding let on a type that has a destructor
    let _ = 1;
    let _ = "text";
    let (_, _b) = (Guard, 1);
    let _kept = Guard;
    let _ = &Guard;
    let _ = _kept; //~ ERROR non-binding let on a type that has a destructor
    _ = Guard; //~ ERROR non-binding let on a type that has a destructor
}
