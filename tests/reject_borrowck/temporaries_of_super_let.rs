// What `pin!` keeps lasts as long as the `let` only if that is all of its value or a part of it, else until the end of
// the statement.
use std::pin::{pin, Pin};
struct Noisy(i32);
impl Drop for Noisy {
    fn drop(&mut self) {}
}
fn same<T>(x: T) -> T {
    x
}
fn argument() -> i32 {
    let p = same(pin!(1)); //~ ERROR temporary value dropped while borrowed
    *p
}
fn argument_with_drop() -> i32 {
    let p = same(pin!(Noisy(1))); //~ ERROR temporary value dropped while borrowed
    p.0
}
fn name_in_block() -> i32 {
    let p = {
        let p = pin!(1); //~ ERROR temporary value dropped while borrowed
        p
    };
    *p
}
fn assigned() -> i32 {
    let p;
    p = pin!(1); //~ ERROR temporary value dropped while borrowed
    *p
}
fn returned() -> Pin<&'static mut i32> {
    pin!(1) //~ ERROR cannot return value referencing temporary value
}
fn main() {
    // These are kept.
    let mut a = pin!(1);
    a.set(2);
    let b = Some(pin!(Noisy(3)));
    let c = { pin!(4) };
    let d = if *a == 2 { pin!(5) } else { pin!(6) };
    println!("{} {} {} {}", a, b.unwrap().0, c, d);
    println!("{}", same(pin!(7)));
    let _ = pin!(Noisy(8));
}
