// What is on the left of an assignment, or before the `:` of a parameter, is not what it could be.
#[derive(Clone, Copy)]
struct Number(u8);
fn assigned() {
    1 += 2;
    if 1 = 2 {}
    Number(1) += Number(2);
}
struct List<T>(T);
fn listed(_list: List(u8)) {}
extern "C" {
    fn foreign((a, b): (u8, u8));
}
type Pointer = fn(&x: &u8);
#[derive(Debug)]
fn no_type() {}
impl<T: Copy> Drop for List<T> {
    fn drop(&mut self) {}
}

trait Trait {}
struct With;
struct Without;
impl Trait for With {}
fn opaque() -> impl Trait {
    if true { Without } else { With }
}

fn main() {}
